"""Compares a viewer's PDF of deck.pptx with the measured scene.

Usage: python3 verify/viewer.py target/release/deck DIR/deck.json VIEWER.pdf

The tolerance is Phase 2's: every line and bullet start within 1 pt, both ways.
"""
import json, sys

from check import U, deck, expected_lines, pdfium, pdfium_lines

LIMIT = 1.0


def main():
    _, _, source, converted = sys.argv
    document, scenes = pdfium.PdfDocument(converted), deck("scene", source)["slides"]
    assert len(document) == len(scenes)
    right, down, inside = [], [], True
    for page, scene in zip(document, scenes):
        rows = [[c for c in row if c[0] != " "] for row in pdfium_lines(page)]
        lines = list(expected_lines(scene))
        assert ["".join(c for c, *_ in r) for r in rows] == [t.replace(" ", "") for *_, t in lines], "text or breaks changed"
        for row, (frame, line, _) in zip(rows, lines):
            starts = [(row[0], line["marker"] or line["body"])]
            if line["marker"]:
                starts.append((row[1], line["body"]))
            for (_, x, y), run in starts:
                right.append(x - run["glyphs"][0][1] / U)
                down.append(y - line["baseline"] / U)
            inside &= row[-1][1] < frame["rect"][2] / U and row[0][2] < frame["rect"][3] / U
    late = sum(max(abs(a), abs(b)) > LIMIT for a, b in zip(right, down))
    print(json.dumps({
        "textAndBreaks": "same",
        "startsInsideFrames": inside,
        "starts": len(down),
        "rightPt": [round(min(right), 3), round(max(right), 3)],
        "downPt": [round(min(down), 3), round(max(down), 3)],
        "startsBeyond1pt": late,
        "gate": "FAIL" if late else "PASS",
    }, indent=2))


main()
