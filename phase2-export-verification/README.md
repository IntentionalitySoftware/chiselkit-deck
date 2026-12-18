# Phase 2 · two-layout export verification

Exports the Phase 1 before and edited scenes of both fixed layouts to a real two-slide PPTX and a direct selectable PDF, then checks structure, extracted text and glyph positions, and compares a headless LibreOffice Impress conversion. Fixed English/Roboto fixtures only.

**Result:** all source text, native bullets, line breaks and frame coordinates survived. Both PDF readers extracted every expected line. The direct PDF passed the 0.01 pt glyph-origin check. The headless LibreOfficeKit WASM Impress conversion **failed** the predeclared 1 pt viewer position check at all 75 line and bullet starts, vertically only (text sits lower), without clipping, overlap or font substitution. PowerPoint was not tested. No offsets were fitted to this viewer.

| Layout | Lines | Direct PDF max \|dx\| / \|dy\| (pt) | Impress dy incl. markers, down (pt) | Max Impress interior dx (pt) |
|---|---:|---:|---:|---:|
| KPI before | 14 | 0.000064 / 0.000010 | +1.063 to +3.106 | 0.381 |
| KPI edited | 15 | 0.000269 / 0.000010 | +1.067 to +3.110 | 0.524 |
| Two-column before | 14 | 0.000138 / 0.000010 | +1.053 to +2.275 | 1.198 |
| Two-column edited | 16 | 0.000138 / 0.000010 | +1.078 to +2.275 | 1.198 |

Offsets are measured minus scene, top-left origin, positive right/down. Line and marker starts in Impress were 0.016–0.041 pt left; the 1.198 pt interior drift is on `pilot/summary` line 1, not its start. Impress page width 960.009449 pt (+0.009449), height 540 pt. Per-line and per-marker offsets are in `{before,edited}-{direct,impress}.tsv`; gates in `pdf.json` (`viewerPositionGate`, `outsideGate`). A successful script run is not a passing viewer gate.

- KPI: summary 1 → 2 lines breaking after "the"; both columns' eight boxes moved down exactly 26.5 pt in the PPTX and scene, ~26.503–26.504 pt between Impress renders.
- Two-column: first pilot bullet 1 → 3 lines breaking after "them" and "weekends"; second bullet moved down 47.5 pt (47.509 pt in Impress); right column unchanged.
- Structure: 13 parts, nine internal links, native named text boxes (10 and 9), one paragraph per slot, four native bullets per slide, 24 pt hanging indents, explicit `a:br` breaks, explicit face, size and spacing, no autofit or automatic wrap. The edited package was reopened, `revenue/value` located by name and changed to $13.1M, and resaved independently: 12 of 13 parts byte-identical, the canonical changed slide identical except the number, all IDs and links stable. Flattened title, clipped last bullet, overlap, word/break loss and a broken layout link were all detected.

## Files

- `criteria.md`, `expected.tsv`, `tools.sha256` and `locked.sha256` were fixed before implementation. `input/` is byte-identical to the Phase 1 files of the same names (`trace.json`, `fixtures.json`, `evidence.json`, `font.py`, font and license); the original Phase 1 scene states are the reference, not the PDF or PPTX.
- `seed.py` adapts the Phase 0 blank master/layout/theme seed, adds static relationships, and transcribes the frozen scenes into typed Rust data (`tmp/scene.rs`).
- `export.rs` has no crate dependencies and writes only the two known fixtures: `out/{before,edited}.{pptx,pdf}`. PDF text is Type 0 Identity-H with a `TJ` array per line and the full TTF embedded once. An early fractional `/W` version failed the 0.01 pt direct check (first 18 pt bullet body at x = 75.98355 instead of 76 pt); integer thousandths in `/W` with `TJ` compensation fixed it without changing thresholds or fixtures. No `rpptx` or transitive layout/font bundles are linked. The stored-ZIP encoder, escaping, font metrics and PDF mapping are fixture-specific and trust their input.
- `package_check.py` is the independent ZIP/XML traversal and resave test; it writes `out/resaved.pptx` and prints `package.json` (a result file, not an npm manifest).
- `tools/impress.mjs` converts `out/*.pptx` with LibreOfficeKit in a fresh virtual FS, OS fonts disabled, only the pinned Roboto injected and byte-checked. `out/*-impress.pdf` and `out/impress.log` are the captured conversions (producer LibreOfficeDev 24.8.8.0.0, embedded Roboto subset).
- `pdf_check.py` checks both PDF paths with PDFium and pypdf (character origins from `FPDFText_GetCharOrigin`, not raster pixels), renders all four scenes at 144 dpi into `renders/`, and writes the TSVs and `pdf.json`. Negative controls corrupt a `fi` Unicode mapping and a title text matrix in real PDF bytes.

Not committed: the two direct PDFs (~0.5 MB each, the full font embedded), which `export.rs` regenerates byte-for-byte (`writer.sha256`); the external test tools; renders.

## Reproduce

Structural checks need Python 3 stdlib and `rustc` only, no Cargo or network. `captured.sha256` covers the recorded captures; check it after regenerating the direct PDFs and before running `package_check.py`, which rewrites `out/resaved.pptx` (its ZIP timestamps vary; compare parts, not ZIP metadata).

```sh
set -e
sha256sum -c locked.sha256
mkdir -p tmp home
python3 -B seed.py > tmp/scene.rs
TMPDIR="$PWD/tmp" rustc --edition=2024 export.rs -o tmp/export
tmp/export out
tmp/export tmp/replay
for f in before.pptx before.pdf edited.pptx edited.pdf; do cmp "out/$f" "tmp/replay/$f"; done
sha256sum -c writer.sha256
sha256sum -c captured.sha256
python3 -B package_check.py > tmp/package.json
cmp package.json tmp/package.json
```

Viewer and PDF reader checks (recorded on macOS 27.0.1 arm64 with Node 24.24.0, Python 3.13.11, pypdf 7.4.0, pypdfium2 5.15.2 / PDFium 159.0.8149.0, Pillow 13.0.0; `pdf_check.py` asserts these exact versions). The tools are not included. Retrieve the pinned versions from public registries; the LibreOffice package is about 250 MB unpacked. `tools.sha256` pins the converter files and the macOS arm64 `libpdfium.dylib`; on other platforms that one line will differ.

```sh
set -e
(cd tools && npm ci)
python3 -m pip install --target tools/python -r tools/requirements.txt
sha256sum -c tools.sha256
for d in out tmp/replay; do
  env -i PATH="$PATH" HOME="$PWD/home" TMPDIR="$PWD/tmp" LANG=en_US.UTF-8 LC_ALL=en_US.UTF-8 TZ=UTC DEST="$d" node tools/impress.mjs before edited resaved > "$d/impress.log" 2>&1
done
cmp out/impress.log tmp/replay/impress.log
PYTHONPATH=tools/python python3 -B pdf_check.py > tmp/pdf.json
cmp pdf.json tmp/pdf.json
grep viewerPositionGate tmp/pdf.json
```

Do not substitute a different renderer for this comparison. The external tools run only as local test utilities: `@matbee/libreoffice-converter` 2.7.2 is MPL-2.0 and is not redistributed here.

## Provenance

For publication `criteria.md` replaced an internal tracker label with "Phase 1 handoff archive (phase1.zip)" and dropped a city name after the freeze date; no other byte changed. Its frozen internal digest was `225b5d2ce95fe0687e9e5d966772606bc98e2cc1ec244870d5046af73b956469` and the original `locked.sha256` digest was `6aef438f187a51a922f8af608a6fc63182786e4f079190a9f15e2427b9750b0d`; the published `locked.sha256` (`6d9aa2efd56300a2d56f370b1cb403e53868d5082e89cf4f23bd248dc17b99af`) differs only in that criteria line.

Roboto Regular 2.001047 (2015) © Google Inc., unmodified, fsType 0, Apache-2.0; see `input/FONT-LICENSE`. The PPTX requests Roboto by name and does not embed it; a viewer without the font may substitute.
