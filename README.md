# ChiselKit Deck prototypes

Early feasibility prototypes for editable, agent-authored slides with a fit guarantee checked before commit: an edit either fits measured, shaped text into fixed frames and returns exact changes and an inverse, or it is refused with a typed, measured error and nothing changes. Output is native editable PPTX text plus a directly written PDF.

**Status: prototype evidence, not a library.** Each phase is a fixed-fixture experiment with trusted inputs, deliberate assertions and panics, one English Latin font (Roboto Regular) and no production, security or general import/export claims. PowerPoint has not been checked.

| Folder | What it shows |
|---|---|
| [`phase0-title-probe/`](phase0-title-probe/) | One slide: a fitting title edit through Taffy + Rustybuzz layout and rpptx package I/O, an over-long title refused with `TextOverflow` and a measured shortfall; native and WASM byte parity; dependency and asset license screen. |
| [`phase1-layout-replay/`](phase1-layout-replay/) | Two fixed layouts (KPI review, two-column comparison): wrapping, induced neighbour moves, measured refusal of an overfull batch, exact change sets and undo through the returned inverse; independent font-table checker; four-pass native/WASM replay with byte-identical replies. |
| [`phase2-export-verification/`](phase2-export-verification/) | Both layouts, before and after, exported to two-slide PPTX and direct PDF by a dependency-free Rust writer; independent ZIP/XML, PDFium and pypdf checks; comparison with a headless LibreOffice Impress conversion. |

Each folder has its own README with criteria, recorded results, exact commands and limits. `criteria.md` in each phase was written before implementation.

## Observed viewer drift (Impress, not PowerPoint)

The direct PDF matched the scene to within 0.01 pt for every glyph. A headless LibreOfficeKit WASM build of Impress (LibreOfficeDev 24.8.8.0.0, exact Roboto injected, OS fonts disabled) kept every string, bullet and line break, with no clipping, overlap or font substitution, but placed text **lower by about 1.05–3.11 pt**, failing the predeclared 1 pt line-start tolerance on all 75 line and bullet starts; horizontal interior drift reached 1.198 pt. Frames and typeface were identical in the serialized PPTX, so the drift appears on the viewer path, not in reflow; its cause inside the viewer is not established. No compensation was applied. Desktop Impress, PowerPoint, Keynote and Google Slides were not tested; check a real target viewer before compensating for one.

## Prerequisites

- Python 3 (stdlib only for the structural checks; recorded with 3.13.11)
- Rust 1.100.1 with `wasm32-unknown-unknown` for rebuilding phases 0 and 1; `rustc` alone for the Phase 2 writer
- Node 24 with built-in TypeScript stripping for the `.mts` drivers (recorded with 24.24.0)
- Optional for Phase 2 viewer and PDF reader checks: `@matbee/libreoffice-converter` 2.7.2 (npm) and pypdf 7.4.0, pypdfium2 5.15.2, Pillow 13.0.0 (PyPI). Not included.

Results were recorded on macOS 27.0.1 arm64. Timings and memory are machine-specific.

## Quick checks from a fresh checkout

No Cargo, network or external tools needed:

```sh
(cd phase1-layout-replay && sha256sum -c locked.sha256 && python3 check.py > /tmp/deck-p1.json && cmp evidence.json /tmp/deck-p1.json)
(cd phase2-export-verification && sha256sum -c locked.sha256 && mkdir -p tmp \
  && python3 -B seed.py > tmp/scene.rs && TMPDIR="$PWD/tmp" rustc --edition=2024 export.rs -o tmp/export \
  && tmp/export out && sha256sum -c writer.sha256 && sha256sum -c captured.sha256 \
  && python3 -B package_check.py > tmp/package.json && cmp package.json tmp/package.json)
```

On macOS use `shasum -a 256 -c` in place of `sha256sum -c`. `package_check.py` rewrites `out/resaved.pptx` with new ZIP timestamps; `git checkout -- phase2-export-verification/out/resaved.pptx` restores the capture. Phase 0 needs `prepare.py` (pinned public downloads) and a Cargo build before `check.py` can run; see its README.

## What is not in this repository

Build outputs, Cargo caches, WASM binaries, third-party crate sources (including the locally trimmed `oxml-layout` copy that Phase 0's `prepare.py` generates), the LibreOffice and PDF reader test tools, rendered images and the two direct PDFs that the Phase 2 writer regenerates byte-for-byte. Lockfiles and SHA-256 records pin everything that is retrieved.

## License

Original code and documentation are MIT; see [`LICENSE`](LICENSE). Third-party material keeps its own terms; see [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). The Roboto font files are Apache-2.0 and are not relicensed.
