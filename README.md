# ChiselKit Deck

**Slide edits that are measured before they land.** This repository holds three early feasibility prototypes and their recorded evidence. It is not a library you can install yet.

## The problem

You ask an agent to update the Monday sales slide: revenue goes from $12.4M to $12.9M, and the one-line summary becomes three sentences about two early renewals and a bank deal that slipped to January. The agent writes the text and reports success.

Then someone opens the deck. The summary has spilled past its box, or the viewer's autofit has quietly shrunk it, or the KPI cards underneath now sit on top of it. Nothing in the edit checked whether the words fit, because a slide file stores text boxes, not a promise that the text inside them fits. Most generators write the string and leave layout to whichever viewer opens the file later.

## The idea

Deck treats fitting as part of the edit. Before anything is committed, the new text is shaped with the actual font (Rustybuzz), wrapped into fixed frames, and the neighbouring boxes are laid out again (Taffy). An edit then has only two outcomes:

- **It fits.** You get the new state, the exact list of slots that changed (directly, or because something moved), and an inverse edit that undoes it.
- **It does not fit.** You get a typed refusal with the measured shortfall, and nothing changes. No silent shrinking, truncation or hyphenation.

Here is that on the Phase 1 KPI slide, from the recorded run:

- **Fits:** the three-sentence summary wraps from 1 to 2 lines, and all eight KPI frames below it move down exactly 26.5 pt. The reply lists 2 direct changes and 7 induced ones; the title is untouched. Applying the returned inverse brings the state digest back to where it started (`0fa84640` → `23e987cc` → `0fa84640`).
- **Refused:** a batch that sets revenue to $13.1M and stretches the same summary to ten sentences comes back as this (from [`phase1-layout-replay/trace.json`](phase1-layout-replay/trace.json), with the diagnostic `proof` field that `kit.mts` strips omitted):

```json
{
  "ok": false,
  "code": "TextOverflow",
  "message": "Shorten the copy or split it across slides",
  "details": {
    "key": "sales/summary",
    "axis": "height",
    "requiredEmu": 7378700,
    "availableEmu": 5943600,
    "shortfallEmu": 1435100
  }
}
```

That is 581 pt needed against 468 pt available, 113 pt too tall (12,700 EMU per pt). For an agent, it is a concrete number to cut toward or a cue to split the slide, instead of a broken slide someone finds later.

Phase 2 then writes both layouts, before and after the edit, as real two-slide PPTX files with native, editable text boxes, bullets and line breaks, plus directly written PDFs with selectable text.

## What works today, honestly

**Status: prototype evidence, not a library.** Each phase is a fixed-fixture experiment with trusted inputs, deliberate assertions and panics, one English Latin font (Roboto Regular) and no production, security or general import/export claims. **PowerPoint has not been checked.**

Shown in the recorded runs:

- Measured fit and typed refusal on one slide (Phase 0) and on two fixed layouts with wrapping, induced neighbour moves and undo (Phase 1).
- Native and WASM builds giving byte-identical replies: entire packages in Phase 0, all 24 replies across four replay passes in Phase 1.
- Independent checkers that do not reuse the engine: a Python-stdlib ZIP/XML checker for the packages, and a font-table reader (Phase 1) that re-checks glyph IDs, advances and line breaks straight from the TTF. Each also catches deliberately corrupted inputs, such as a clipped last bullet, an overlap or a dropped word.
- Editable PPTX and selectable PDF for the fixed scenes (Phase 2). The direct PDF matched the scene to within 0.01 pt for every glyph.

Not there yet:

- No package, API or CLI. The code covers two fixed templates and their fixtures, not arbitrary slides or PPTX import.
- One single-space English Latin run per slot: no rich text, hyphenation, bidirectional text, theme changes or fallback fonts.
- The Phase 2 writer exports only the captured fixture scenes, which `seed.py` transcribes into Rust source that is compiled in; it does not take new input at runtime.
- PowerPoint, Keynote, Google Slides and desktop LibreOffice Impress were not tested. The one viewer that was tested drifts (below).

## The three prototypes

Each folder has its own README with criteria, recorded results, exact commands and limits. `criteria.md` in each phase was written before implementation.

| Folder | The question it answers | What it shows |
|---|---|---|
| [`phase0-title-probe/`](phase0-title-probe/) | Can one title edit be measured with real shaped text and written into an editable PPTX? | A fitting title (528.223 pt in an 824 pt slot) through Taffy + Rustybuzz layout and rpptx package I/O; an over-long title refused with `TextOverflow` and a 1,310.459 pt shortfall; native and WASM byte parity; dependency and asset license screen; an optional [ChiselKit Brain](https://github.com/IntentionalitySoftware/chiselkit-brain) runtime smoke test. |
| [`phase1-layout-replay/`](phase1-layout-replay/) | Does an edit reflow its neighbours correctly, refuse cleanly and undo exactly? | Two fixed layouts (KPI review, two-column launch comparison): wrapping, induced neighbour moves, measured refusal of an overfull batch, exact change sets and undo through the returned inverse; independent font-table checker; four-pass native/WASM replay with byte-identical replies. |
| [`phase2-export-verification/`](phase2-export-verification/) | Do the measured slides survive export to PPTX and PDF? | Both layouts, before and after, exported to two-slide PPTX and direct PDF by a dependency-free Rust writer; independent ZIP/XML, PDFium and pypdf checks; comparison with a headless LibreOffice Impress conversion. |

New here? Read [`phase1-layout-replay/fixtures.json`](phase1-layout-replay/fixtures.json) for the slide text and the edits being tried, then the Phase 1 README for what happened to each one.

## Observed viewer drift (Impress, not PowerPoint)

The direct PDF matched the scene to within 0.01 pt for every glyph. A headless LibreOfficeKit WASM build of Impress (LibreOfficeDev 24.8.8.0.0, exact Roboto injected, OS fonts disabled) kept every string, bullet and line break, with no clipping, overlap or font substitution, but placed text **lower by about 1.05–3.11 pt**, failing the predeclared 1 pt line-start tolerance on all 75 line and bullet starts; horizontal interior drift reached 1.198 pt. Frames and typeface were identical in the serialized PPTX, so the drift appears on the viewer path, not in reflow; its cause inside the viewer is not established. No compensation was applied. Desktop Impress, PowerPoint, Keynote and Google Slides were not tested; check a real target viewer before compensating for one.

## Try it from a fresh checkout

These re-run the independent checkers against the recorded evidence, and rebuild the Phase 2 writer to confirm it regenerates its PPTX and direct PDF output byte-for-byte. No Cargo, network or external tools needed, just Python 3 and `rustc`:

```sh
(cd phase1-layout-replay && sha256sum -c locked.sha256 && python3 check.py > /tmp/deck-p1.json && cmp evidence.json /tmp/deck-p1.json)
(cd phase2-export-verification && sha256sum -c locked.sha256 && mkdir -p tmp \
  && python3 -B seed.py > tmp/scene.rs && TMPDIR="$PWD/tmp" rustc --edition=2024 export.rs -o tmp/export \
  && tmp/export out && sha256sum -c writer.sha256 && sha256sum -c captured.sha256 \
  && python3 -B package_check.py > tmp/package.json && cmp package.json tmp/package.json)
```

Every `sha256sum` line should print `OK` and neither `cmp` should print anything. On macOS use `shasum -a 256 -c` in place of `sha256sum -c`. `package_check.py` rewrites `out/resaved.pptx` with new ZIP timestamps; `git checkout -- phase2-export-verification/out/resaved.pptx` restores the capture. Phase 0 needs `prepare.py` (pinned public downloads) and a Cargo build before `check.py` can run; see its README. Full rebuilds, WASM replay and the viewer comparison are documented in each phase's README.

## Prerequisites

- Python 3 (stdlib only for the structural checks; recorded with 3.13.11)
- Rust 1.100.1 with `wasm32-unknown-unknown` for rebuilding phases 0 and 1; `rustc` alone for the Phase 2 writer
- Node 24 with built-in TypeScript stripping for the `.mts` drivers (recorded with 24.24.0)
- Optional for Phase 2 viewer and PDF reader checks: `@matbee/libreoffice-converter` 2.7.2 (npm) and pypdf 7.4.0, pypdfium2 5.15.2, Pillow 13.0.0 (PyPI). Not included.

Results were recorded on macOS 27.0.1 arm64. The quick checks above also pass on Linux x86_64 with Python 3.14.4 and rustc 1.100.1. Timings and memory are machine-specific.

## What is not in this repository

Build outputs, Cargo caches, WASM binaries, third-party crate sources (including the locally trimmed `oxml-layout` copy that Phase 0's `prepare.py` generates), the LibreOffice and PDF reader test tools, rendered images and the two direct PDFs that the Phase 2 writer regenerates byte-for-byte. Lockfiles and SHA-256 records pin everything that is retrieved.

## License

Original code and documentation are MIT; see [`LICENSE`](LICENSE). Third-party material keeps its own terms; see [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). The Roboto font files are Apache-2.0 and are not relicensed.

---

## ChiselKit

ChiselKit is a family of headless, deterministic document and tool engines built for both AI agents and people:

- [ChiselKit Brain](https://github.com/IntentionalitySoftware/chiselkit-brain) — Optional TypeScript runtime for journals, snapshots, undo, and external jobs.
- [ChiselKit Calendar](https://github.com/IntentionalitySoftware/chiselkit-calendar) — Headless RFC 5545 calendar, recurrence, time-zone, and slot-finding engine.
- [ChiselKit Deck](https://github.com/IntentionalitySoftware/chiselkit-deck) — Early prototypes for measured-fit slide layouts and editable PPTX/PDF export.
- [ChiselKit Diagram](https://github.com/IntentionalitySoftware/chiselkit-diagram) — Feasibility research and plan for semantic graph editing and layout.
- [ChiselKit Doc](https://github.com/IntentionalitySoftware/chiselkit-doc) — Headless Word and Markdown review engine with proposals and replay.
- [ChiselKit Ledger](https://github.com/IntentionalitySoftware/chiselkit-ledger) — Phase 0 contract and verified fixtures for double-entry accounting.
- [ChiselKit Plan](https://github.com/IntentionalitySoftware/chiselkit-plan) — Stage 0 specification and verified reference for project scheduling.
- [ChiselKit Sheet](https://github.com/IntentionalitySoftware/chiselkit-sheet) — Headless Rust/WASM spreadsheet engine compatible with Excel formulas.
- [ChiselKit Video](https://github.com/IntentionalitySoftware/chiselkit-video) — Headless timeline editor prototype with deterministic render planning.
