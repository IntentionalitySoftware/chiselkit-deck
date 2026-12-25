# Third-party notices

The MIT license in `LICENSE` covers the original code and documentation in this repository. It does not cover the material below, which keeps its own terms.

## Included in this repository

**Roboto Regular 2.001047 (2015)** — Copyright Google Inc. Licensed under the Apache License, Version 2.0. Unmodified copy of `src/hinted/Roboto-Regular.ttf` from [googlefonts/roboto-2 @ 38062f4b4a0be4346d07a928408da21602545e9e](https://github.com/googlefonts/roboto-2/tree/38062f4b4a0be4346d07a928408da21602545e9e), SHA-256 `56a45233d29f11b4dfb86d248e921939d115778f87325e7ae8cc108383d6664d`, OS/2 fsType 0. The upstream license text is kept next to each copy:

- `phase1-layout-replay/Roboto-Regular.ttf` with `phase1-layout-replay/FONT-LICENSE`
- `phase2-export-verification/input/Roboto-Regular.ttf` with `phase2-export-verification/input/FONT-LICENSE`

The captured PDFs `phase2-export-verification/out/*-impress.pdf` were produced by LibreOffice and contain an embedded subset of the same font under the same license. Phase 0's `prepare.py` downloads the same font and license at the pinned revision instead of copying them.

`deck` builds the Phase 1 copy into its program and embeds it, unmodified, in every PDF it writes. Anyone distributing the program must include `phase1-layout-replay/FONT-LICENSE`.

## Retrieved at build or test time, not redistributed

Rust crates are fetched from crates.io at the exact versions and checksums in each `Cargo.lock`. Declared licenses, repositories and notice-file hashes are recorded in `phase0-title-probe/licenses.json` and `phase1-layout-replay/inventory.json`. `deck/Cargo.lock` adds `serde` and its derive macro and uses no Taffy; every crate in it is offered under MIT or Apache-2.0, with additional Unicode-3.0 terms for the data in `unicode-ident` and `unicode-properties`; `phase0-title-probe/screen.md` summarizes the Phase 0 screen. Direct dependencies offer MIT (rpptx and sibling OOXML crates, Taffy, Rustybuzz, ttf-parser, serde_json, sha2). Some transitive dependencies use other permissive terms (Zlib, BSD-2-Clause, BSD-3-Clause, Unicode-3.0); anyone distributing binaries built from this code must collect those notices.

Phase 0's `prepare.py` generates a local, trimmed copy of `oxml-layout` 0.16.0 (MIT, © 2025 tensorbee, with its upstream license) that omits bundled fonts and hyphenation data. That copy is not committed.

Phase 2 test tools, pinned by `tools/package-lock.json`, `tools/requirements.txt` and `tools.sha256`: `@matbee/libreoffice-converter` 2.7.2 (MPL-2.0, a LibreOffice WASM build), zod 4.6.7 (MIT), pypdf 7.4.0 (BSD-3-Clause), pypdfium2 5.15.2 (BSD-3-Clause / Apache-2.0, bundling PDFium and its dependency licenses) and Pillow 13.0.0 (MIT-CMU). They are used only as local test utilities.

These records are a public license screen for a prototype, not legal clearance.
