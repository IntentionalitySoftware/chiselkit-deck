"""Checks `deck` output without using its code: font tables, ZIP and XML, PDFium and pypdf.

Usage: python3 verify/check.py target/release/deck
"""
import ctypes, io, json, os, random, subprocess, sys, tempfile
from itertools import combinations
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import pypdf
import pypdfium2 as pdfium
from pypdfium2 import raw
from PIL import Image, ImageChops, ImageDraw

assert __debug__, "This check needs Python assertions"
HERE = Path(__file__).resolve().parent
PHASE1 = HERE.parent.parent / "phase1-layout-replay"
WEEKLY = HERE.parent / "examples" / "weekly"
sys.path.insert(0, str(PHASE1))
PROGRAM = str(Path(sys.argv[1]).resolve())
start = os.getcwd()
os.chdir(PHASE1)
import font  # reads the pinned font from its own folder

os.chdir(start)
U = font.U
PAD, INDENT = 3 * U, 24 * U
NS = {
    "p": "http://schemas.openxmlformats.org/presentationml/2006/main",
    "a": "http://schemas.openxmlformats.org/drawingml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
}


def deck(*args, ok=True):
    done = subprocess.run([PROGRAM, *map(str, args)], capture_output=True, text=True)
    reply = json.loads(done.stdout)
    assert reply["ok"] is ok and done.returncode == (0 if ok else 1) and not done.stderr, reply
    return reply["value"] if ok else reply


def bulleted(key):
    return key.split("/")[1] in ("won", "next", "open", "first", "second")


def wrap(text, pt, width, bullet):
    """Greedy word wrap from the font's own tables."""
    room = width - 2 * PAD - (INDENT if bullet else 0) - U
    lines = []
    for word in text.split(" "):
        longer = f"{lines[-1]} {word}" if lines else word
        if lines and font.width(font.expect(longer, pt, 0, 0)) <= room:
            lines[-1] = longer
        else:
            assert font.width(font.expect(word, pt, 0, 0)) <= room
            lines.append(word)
    return lines


def same_run(run, pt, x, base):
    """Equal to the font tables. Ink may differ by one font unit where a glyph is built from scaled parts."""
    want = font.expect(run["text"], pt, x, base)
    unit = pt * U // font.em + 2
    for got, exact in zip(run["glyphs"], want["glyphs"], strict=True):
        assert got[:3] == exact[:3] and (got[3] is None) == (exact[3] is None)
        assert all(abs(a - b) <= unit for a, b in zip(got[3] or (), exact[3] or ()))
    assert {**run, "glyphs": 0} == {**want, "glyphs": 0}


def check_scene(slide, scene, gaps):
    """Every glyph, line break and frame, recomputed from the text and the font tables."""
    frames = scene["frames"]
    assert {f["key"]: " ".join(l["body"]["text"] for l in f["lines"]) for f in frames} == slide["text"]
    for frame in frames:
        left, top, right, bottom = frame["rect"]
        key, pt = frame["key"], frame["pt"]
        assert 0 <= left < right <= 960 * U and 0 <= top < bottom <= 540 * U
        bullet = bulleted(key)
        assert [l["body"]["text"] for l in frame["lines"]] == wrap(slide["text"][key], pt, right - left, bullet)
        ascent, step = font.metrics(pt)
        assert bottom - top == len(frame["lines"]) * step + 2 * PAD
        x = left + PAD + (INDENT if bullet else 0) + U
        for n, line in enumerate(frame["lines"]):
            base = top + PAD + n * step + ascent
            assert line["baseline"] == base
            same_run(line["body"], pt, x, base)
            assert (line["marker"] is not None) == (bullet and n == 0)
            if line["marker"]:
                assert line["marker"]["text"] == "•"
                same_run(line["marker"], pt, left + PAD + U, base)
            for run in filter(None, [line["body"], line["marker"]]):
                for _, _, _, ink in run["glyphs"]:
                    assert not ink or left <= ink[0] <= ink[2] <= right and top <= ink[1] <= ink[3] <= bottom
    # Space between neighbours must not depend on the text.
    header = [f for f in frames if f["key"].split("/")[0] in ("sales", "launch")]
    for a, b in zip(frames, frames[1:]):
        if a["rect"][0] == b["rect"][0]:
            gap = b["rect"][1] - a["rect"][3]
            assert gap >= 0 and gaps.setdefault((b["key"], a["key"]), gap) == gap, "spacing changed"
        else:
            assert b["rect"][1] == frames[len(header)]["rect"][1], "columns do not line up"
    boxes = [f["rect"] for f in frames] + [r["rect"] for r in scene["rules"]]
    for a, b in combinations(boxes, 2):
        assert a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1], "overlap"


def parts_of(data):
    with ZipFile(io.BytesIO(data)) as z:
        assert z.testzip() is None and len(set(z.namelist())) == len(z.namelist())
        return {n: z.read(n) for n in z.namelist()}


def links(parts):
    """Every relationship lands on a part, and every part is typed and reachable."""
    typed = {e.get("PartName") for e in ET.fromstring(parts["[Content_Types].xml"]) if e.get("PartName")}
    reached, queue = set(), [""]
    while queue:
        owner = queue.pop()
        folder, _, name = owner.rpartition("/")
        rels = parts.get(f"{folder}/_rels/{name}.rels".lstrip("/"))
        for rel in ET.fromstring(rels) if rels else ():
            target = os.path.normpath(os.path.join("/", folder, rel.get("Target")))
            assert target[1:] in parts and rel.get("TargetMode") is None, "broken link"
            if target not in reached:
                reached.add(target)
                queue.append(target[1:])
    assert reached == typed == {"/" + n for n in parts if n.endswith(".xml")} - {"/[Content_Types].xml"}


def shapes(parts, n):
    root = ET.fromstring(parts[f"ppt/slides/slide{n}.xml"])
    return root.findall("p:cSld/p:spTree/*", NS)[2:]


def check_pptx(data, scenes):
    parts = parts_of(data)
    links(parts)
    show = ET.fromstring(parts["ppt/presentation.xml"])
    assert len(show.findall("p:sldIdLst/p:sldId", NS)) == len(scenes)
    for n, scene in enumerate(scenes, 1):
        found = shapes(parts, n)
        assert all(s.tag == f"{{{NS['p']}}}sp" for s in found), "flattened"
        named = [s.find("p:nvSpPr/p:cNvPr", NS) for s in found]
        assert len({e.get("id") for e in named} | {"1"}) == len(found) + 1
        names = [f["key"] for f in scene["frames"]] + [f"rule/{i + 1}" for i in range(len(scene["rules"]))]
        assert [e.get("name") for e in named] == names
        for shape, item in zip(found, scene["frames"] + scene["rules"]):
            offset, extent = shape.find("p:spPr/a:xfrm", NS)
            x, y = int(offset.get("x")), int(offset.get("y"))
            assert [x, y, x + int(extent.get("cx")), y + int(extent.get("cy"))] == item["rect"]
            if "lines" not in item:
                assert shape.find("p:spPr/a:solidFill/a:srgbClr", NS).get("val") == item["color"]
                assert shape.find("p:txBody", NS) is None
                continue
            assert shape.find("p:nvSpPr/p:cNvSpPr", NS).get("txBox") == "1"
            body = shape.find("p:txBody", NS)
            settings = body.find("a:bodyPr", NS)
            assert settings.get("wrap") == "none" and settings.find("a:noAutofit", NS) is not None
            assert [settings.get(k) for k in ("lIns", "tIns", "rIns", "bIns")] == ["50800", "38100", "38100", "38100"]
            (paragraph,) = body.findall("a:p", NS)
            pieces = [e for e in paragraph if e.tag != f"{{{NS['a']}}}pPr"]
            text = "".join("\n" if e.tag.endswith("}br") else e.find("a:t", NS).text for e in pieces)
            assert text.split("\n") == [l["body"]["text"] for l in item["lines"]], "text or breaks changed"
            for piece in pieces:
                style = piece.find("a:rPr", NS)
                assert style.get("sz") == str(item["pt"] * 100) and style.get("b") == "0"
                assert style.find("a:latin", NS).get("typeface") == "Roboto"
                assert style.find("a:solidFill/a:srgbClr", NS).get("val") == item["color"]
            form = paragraph.find("a:pPr", NS)
            step = item["lines"][0]["bounds"][3] - item["lines"][0]["bounds"][1]
            assert int(form.find("a:lnSpc/a:spcPts", NS).get("val")) * 127 == step
            native = form.find("a:buChar", NS)
            assert (native is not None and native.get("char") == "•") == bulleted(item["key"])
            assert int(form.get("marL")) == -int(form.get("indent")) == (INDENT if bulleted(item["key"]) else 0)
    return parts


def pdfium_lines(page):
    """Lines of (character, x, baseline from the top), as PDFium decodes them."""
    text = page.get_textpage()
    lines, line = [], []
    for i in range(text.count_chars()):
        char = chr(raw.FPDFText_GetUnicode(text, i))
        if raw.FPDFText_IsGenerated(text, i):
            if char != " " and line:
                lines.append(line)
                line = []
            continue
        x, y = ctypes.c_double(), ctypes.c_double()
        assert raw.FPDFText_GetCharOrigin(text, i, x, y)
        line.append((char, x.value, page.get_height() - y.value))
    return lines + [line] if line else lines


def expected_lines(scene):
    for frame in scene["frames"]:
        for line in frame["lines"]:
            yield frame, line, ("• " if line["marker"] else "") + line["body"]["text"]


def check_pdf(data, scenes):
    document, reader = pdfium.PdfDocument(data), pypdf.PdfReader(io.BytesIO(data), strict=True)
    assert len(document) == len(reader.pages) == len(scenes)
    drift = glyphs = 0
    for page, copy, scene in zip(document, reader.pages, scenes):
        labels = [label for *_, label in expected_lines(scene)]
        assert page.get_textpage().get_text_range().splitlines() == labels, "PDFium text changed"
        assert copy.extract_text().splitlines() == labels, "pypdf text changed"
        rows = pdfium_lines(page)
        for row, (_, line, _) in zip(rows, expected_lines(scene), strict=True):
            at = 0
            for run in filter(None, (line["marker"], line["body"])):
                assert "".join(c for c, *_ in row[at:at + len(run["text"])]) == run["text"], "Unicode changed"
                # The characters of a ligature share its origin.
                origins = [(x, y) for i, (_, x, y) in enumerate(row[at:at + len(run["text"])])
                           if i == 0 or (x, y) != row[at + i - 1][1:]]
                for (x, y), (_, gx, gy, _) in zip(origins, run["glyphs"], strict=True):
                    drift = max(drift, abs(x - gx / U), abs(y - gy / U))
                    glyphs += 1
                at += len(run["text"])
            assert at == len(row)
        face = copy["/Resources"]["/Font"]["/F"].get_object()["/DescendantFonts"][0].get_object()
        assert face["/FontDescriptor"]["/FontFile2"].get_data() == font.font, "font changed"
        check_pixels(page, scene)
    assert drift <= 0.01, f"glyph origins moved {drift} pt"
    return drift, glyphs


def check_pixels(page, scene):
    """Every slot and rule has ink, and there is none anywhere else."""
    image = page.render(scale=2).to_pil().convert("RGB")
    ink = ImageChops.invert(image).convert("L").point([0] + [255] * 255)
    draw = ImageDraw.Draw(ink)
    for item in scene["frames"] + scene["rules"]:
        l, t, r, b = (2 * v // U for v in item["rect"])
        box = (l - 1, t - 1, r + 1, b + 1)
        assert ink.crop(box).getbbox(), "nothing was drawn"
        draw.rectangle(box, fill=0)
    assert ink.getbbox() is None, "ink outside every slot"


def check_output(folder, gaps):
    source = json.loads((folder / "deck.json").read_text())
    scene = deck("scene", folder / "deck.json")["slides"]
    for slide, placed in zip(source["slides"], scene, strict=True):
        check_scene(slide, placed, gaps)
    parts = check_pptx((folder / "deck.pptx").read_bytes(), scene)
    return scene, parts, check_pdf((folder / "deck.pdf").read_bytes(), scene)


def check_neighbours(before, after, changes):
    """Only reported slots differ between two packages, and slot ids never do."""
    changed = {(c["slide"], c["key"]) for c in changes}
    for n, (a, b) in enumerate(zip(before[0], after[0]), 1):
        for x, y, frame in zip(shapes(before[1], n), shapes(after[1], n), b["frames"]):
            assert (ET.tostring(x) != ET.tostring(y)) == ((b["id"], frame["key"]) in changed), frame["key"]
            assert x.find("p:nvSpPr/p:cNvPr", NS).attrib == y.find("p:nvSpPr/p:cNvPr", NS).attrib
    slides = {f"ppt/slides/slide{n}.xml" for n in range(1, len(before[0]) + 1)}
    assert all(before[1][k] == after[1][k] for k in before[1].keys() - slides)


def check_refusal(state, edits, reply, gaps):
    """The reported shortfall equals one worked out from the font tables."""
    details = reply["details"]
    text = {s["id"]: dict(s["text"]) for s in state["slides"]}
    for e in edits:
        text[e["slide"]][e["key"]] = e["text"]
    sizes = {(s["id"], f["key"]): f for s in state["scene"] for f in s["frames"]}
    groups = {}
    for key, value in text[details["slide"]].items():
        frame = sizes[details["slide"], key]
        left, _, right, _ = frame["rect"]
        lines = wrap(value, frame["pt"], right - left, bulleted(key))
        groups.setdefault(key.split("/")[0], []).append(
            (key, len(lines) * font.metrics(frame["pt"])[1] + 2 * PAD))
    header, *columns = groups.values()
    deepest = 0
    for column in columns:
        stack = header + column
        spaces = sum(gaps[b[0], a[0]] for part in (header, column) for a, b in zip(part, part[1:]))
        above, below = (sizes[details["slide"], part[i][0]]["rect"] for part, i in ((header, -1), (column, 0)))
        deepest = max(deepest, sum(h for _, h in stack) + spaces + below[1] - above[3])
    assert details["axis"] == "height" and details["requiredEmu"] == deepest, (deepest, details)
    assert details["shortfallEmu"] == deepest - details["availableEmu"] > 0


WORDS = """Zürich Kraków résumé façade jalapeño naïve Ōsaka Škoda €4.2M £310K 18.5% ±3 ½ Q3/Q4 “launch” ‘beta’ AT&T
<draft> it’s — … waffle affinity fjord baffled AVATAR Type 1,204 #7 (net) x² 30° ≥99.9% −2 budget vendor kitchen
quarry lighthouse mixed zebra jigsaw quickly puzzle hydrogen workshop bicycle museum garden violet""".split()


def random_edits(source, rng):
    for _ in range(rng.randint(1, 8)):
        slide = rng.choice(source["slides"])
        key = rng.choice(list(slide["text"]))
        count = {"value": 1, "label": 3, "heading": 3, "title": 5}.get(key.split("/")[1], rng.randint(2, 60))
        yield (slide["id"], key), " ".join(rng.choices(WORDS, k=count))


def main():
    tmp = Path(tempfile.mkdtemp(prefix="deck-check-"))
    gaps, report = {}, {}

    # The weekly example: export, update in place, refuse, undo.
    out = tmp / "weekly"
    deck("export", WEEKLY / "last-week.json", "--out", out)
    before = check_output(out, gaps)
    original = {f.name: f.read_bytes() for f in out.iterdir()}
    done = deck("edit", out / "deck.json", WEEKLY / "this-week.json", "--out", out)
    after = check_output(out, gaps)
    check_neighbours(before, after, done["changes"])
    updated = {f.name: f.read_bytes() for f in out.iterdir()}
    batch = json.loads((WEEKLY / "too-long.json").read_text())["edits"]
    reply = deck("edit", out / "deck.json", WEEKLY / "too-long.json", "--out", out, ok=False)
    check_refusal(json.loads(updated["deck.json"]) | {"scene": after[0]}, batch, reply, gaps)
    assert {f.name: f.read_bytes() for f in out.iterdir()} == updated, "a refusal changed a file"
    deck("edit", out / "deck.json", out / "undo.json", "--out", out)
    assert {k: (out / k).read_bytes() for k in original} == original, "undo did not restore the files"
    used = {w for path in ("last-week.json", "this-week.json")
            for w in (WEEKLY / path).read_text().replace('"', " ").split()}
    captured = set((PHASE1 / "fixtures.json").read_text().replace('"', " ").split())
    report["weekly"] = {
        "direct": sum(c["direct"] for c in done["changes"]),
        "moved": sum(not c["direct"] for c in done["changes"]),
        "refusedPt": reply["details"]["shortfallPt"],
        "maxGlyphDriftPt": round(max(before[2][0], after[2][0]), 6),
        "glyphs": before[2][1] + after[2][1],
        "wordsNotInPhase1": len(used - captured),
    }

    # Every accepted character survives both PDF readers and the PPTX.
    accepted = [chr(c) for c in [*range(0x21, 0x7f), *range(0xa1, 0x180)] if c not in (0xad, 0xb8)]
    accepted += "–—‘’‚“”„†‡•…‰′″‹›€™−≈≠≤≥"
    source = json.loads((WEEKLY / "last-week.json").read_text())
    slots = [(s, k) for s in range(2) for k in source["slides"][s]["text"] if bulleted(k)]
    for (s, key), at in zip(slots, range(0, len(accepted), 50), strict=False):
        source["slides"][s]["text"][key] = " ".join(accepted[at:at + 50])
    (tmp / "all.json").write_text(json.dumps(source))
    deck("export", tmp / "all.json", "--out", tmp / "all")
    check_output(tmp / "all", gaps)
    report["characters"] = len(accepted)

    # Damage must be noticed.
    pdf, pptx = updated["deck.pdf"], updated["deck.pptx"]
    for name, check, data, old, new in [
        ("wrong Unicode map", check_pdf, pdf, b"<072A> <00660069>", b"<072A> <0066006A>"),
        ("moved text", check_pdf, pdf, b" Tf 1 0 0 1 60.000000", b" Tf 1 0 0 1 61.000000"),
        ("lost rule", check_pdf, pdf, b" re f", b" re n"),
    ]:
        assert old in data
        expect_failure(name, lambda: check(data.replace(old, new, 1), after[0]))
    check_pptx(damaged(pptx, b"Tuesday", b"Tuesday"), after[0])
    for name, old, new in [("changed word", b"Tuesday", b"Thursday"), ("broken link", b"theme1.xml", b"theme2.xml"),
                           ("moved box", b'y="558800"', b'y="558801"'), ("lost bullet", b"buChar", b"buNone")]:
        expect_failure(name, lambda: check_pptx(damaged(pptx, old, new), after[0]))
    report["damageNoticed"] = 7

    # Text no fixture contains, from a fixed seed. Half starts from the plain Phase 1 style.
    rng = random.Random(20261225)
    fit = refused = slides = glyphs = 0
    worst = 0
    for case in range(60):
        source = json.loads((WEEKLY / "last-week.json").read_text())
        source["profile"] = ["report-1", "review-1"][case % 2]
        spaces = gaps if case % 2 == 0 else report.setdefault("_review", {})
        edits = [{"slide": s, "key": k, "text": t} for (s, k), t in dict(random_edits(source, rng)).items()]
        paths = [tmp / f"{case}-{n}.json" for n in ("deck", "edits")]
        for path, value in zip(paths, (source, {"edits": edits})):
            path.write_text(json.dumps(value))
        folder = tmp / str(case)
        deck("export", paths[0], "--out", folder)
        base = check_output(folder, spaces)
        good = {f.name: f.read_bytes() for f in folder.iterdir()}
        run = subprocess.run([PROGRAM, "edit", *paths, "--out", folder], capture_output=True, text=True)
        reply = json.loads(run.stdout)
        if reply["ok"]:
            result = check_output(folder, spaces)
            check_neighbours(base, result, reply["value"]["changes"])
            worst, glyphs, slides = max(worst, result[2][0]), glyphs + result[2][1], slides + len(result[0])
            deck("edit", folder / "deck.json", folder / "undo.json", "--out", folder)
            assert {k: (folder / k).read_bytes() for k in good} == good
            fit += 1
        else:
            assert reply["code"] == "TextOverflow", reply
            check_refusal(source | {"scene": base[0]}, edits, reply, spaces)
            assert {f.name: f.read_bytes() for f in folder.iterdir()} == good
            refused += 1
    assert fit >= 10 and refused >= 5, (fit, refused)
    del report["_review"]
    report["random"] = {"fit": fit, "refused": refused, "slides": slides, "glyphs": glyphs,
                        "maxGlyphDriftPt": round(worst, 6)}
    print(json.dumps(report, indent=2))


def damaged(data, old, new):
    parts = parts_of(data)
    name = next(n for n, d in parts.items() if old in d)
    parts[name] = parts[name].replace(old, new, 1)
    out = io.BytesIO()
    with ZipFile(out, "w") as z:
        for n, d in parts.items():
            z.writestr(n, d)
    return out.getvalue()


def expect_failure(name, check):
    try:
        check()
    except (AssertionError, KeyError, ET.ParseError):
        return
    raise SystemExit(f"{name} was not noticed")


if __name__ == "__main__":
    main()
