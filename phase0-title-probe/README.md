# Phase 0 · editable title probe

A controlled feasibility experiment, not a library or a host. One 960 × 540 pt slide: a title above two side-by-side KPIs, Roboto Regular, fixed one-line slots. The question was whether a fitting title edit can be measured with real shaped text before commit, written into a native editable PPTX text box, and an over-long title refused with a typed, measured error and no replacement state.

The test brief `criteria.md` (SHA-256 `ecec6443dd9594f7d92df02a9d1cbb1f22d0ebb0f124449d206eb5371ad8c5d7`) and `fixture.json` (input, accepted edit, rejected edit and deterministic inputs) were written before implementation.

## Files

| File | Role |
|---|---|
| `src/lib.rs`, `src/main.rs` | Taffy 0.16.1 Flexbox layout with a Rustybuzz 0.20.1 / ttf-parser 0.25.1 measure hook; rpptx 0.16.0 (defaults off) creates the slide and three text boxes, then opens, edits the named title run, saves and reopens. Native binary and one-call WASM ABI. |
| `seed.py` | Writes the original zero-slide OPC seed (master, blank layout, theme). Not a PPTX writer; rpptx adds the slide and text. Seed SHA-256 `9ecf60fb6baeccef8845e47d35b9cc0a063792126636f36771e67d939d3c07e9`. |
| `prepare.py` | Pinned retrieval: downloads Roboto Regular and its license, and the `oxml-layout` 0.16.0 crate, verifying SHA-256 of each. Writes `trimmed-layout/` (see below). |
| `probe.mts` | Node driver: native/WASM parity, package edit, sizes, timings and memory samples. Optional Brain check. |
| `check.py` | Independent Python stdlib ZIP/XML checker of the generated packages, with in-memory negative controls. |
| `inventory.py`, `licenses.json`, `screen.md` | Dependency inventory (123 resolved external packages across native and WASM targets) and the license/asset screen. |
| `evidence.json`, `metrics.json` | Recorded outputs of `check.py` and the first Node run. |

`prepare.py` modifies only a local copy of the upstream MIT `oxml-layout` crate: even with rpptx defaults off it pulls in 32 bundled font faces (OFL-1.1 and Apache-2.0) and `hypher` hyphenation tries with separate terms. The script removes the bundled font registry and hyphenation before compiling (no reliance on dead-code elimination). This disables those upstream layout capabilities; it is an experiment, not a maintained fork. The generated directory keeps the upstream MIT license and is not committed.

## Result (recorded run)

- Edited `review/title` to "Weekly sales review: West region": 32 glyphs, 528.223 pt measured within 824 pt available.
- The verbose title needed 2,134.459 pt and returned `TextOverflow` at `review/title` with a 16,642,830 EMU (1,310.459 pt) shortfall, no replacement state or package. No shrinking, wrapping or truncation.
- Native and WASM outcomes, frame metrics and entire packages matched byte-for-byte, including a second process run.
- `check.py`: three `p:sp` text boxes with `txBox=1`, exact text, explicit face, size and insets, no autofit or wrapping, preserved IDs, no intersections or out-of-slide frames, seven valid relationship links; 10 of 11 parts byte-identical after the edit, the slide XML identical except for the title string. Simulated picture replacement, clipped title and broken layout link were rejected.
- WASM including seed and font: 4,352,815 B raw / 1,504,478 B gzip-9 / 1,212,836 B Brotli-6. Warm JS-inclusive median / p95: 0.107 / 0.147 ms per semantic call (500 calls), 1.484 / 1.737 ms per package edit (200 calls), same input each time.
- Native release build 61.50 s; the WASM build first failed on a Taffy `align_items` type after 59.44 s, then linked in 3.62 s cached after the fix (not a clean-build timing).

Limits: fixture-only, single-threaded ABI with a fixed 64 KiB scratch buffer; assertions and panics are deliberate. Six wasm-bindgen imports (including `getRandomValues` via zip → getrandom) are linked and bound to throw; none was invoked. Node memory figures are samples, not an isolate budget. Roboto is used for measurement and is not embedded in the PPTX. No PowerPoint, viewer, PDF, arbitrary import or production claim.

## Reproduce

Recorded on macOS 27.0.1 arm64 (16 GiB), rustc/Cargo 1.100.1 with `wasm32-unknown-unknown`, Node 24.24.0 (built-in TypeScript stripping), Python 3.13.11. `prepare.py` and dependency resolution need public network access; builds use `--frozen` with the committed `Cargo.lock` and at most two jobs. `env.sh` keeps the Cargo registry cache and build output inside this folder (`DECK_CARGO_HOME` reuses an existing Cargo home instead). Keep at least 10 GiB free.

```sh
set -e
. ./env.sh
python3 prepare.py        # once, in a clean checkout
python3 seed.py
sha256sum seed.pptx       # 9ecf60fb…
cargo metadata --locked --format-version 1 --filter-platform wasm32-unknown-unknown > wasm.json
cargo metadata --locked --format-version 1 --filter-platform aarch64-apple-darwin > native.json
python3 inventory.py > reproduced-licenses.json
python3 -c 'import json; assert json.load(open("licenses.json")) == json.load(open("reproduced-licenses.json"))'
cargo build --frozen -j2 --release --target wasm32-unknown-unknown --lib
cargo build --frozen -j2 --release --bin deck-probe
target/release/deck-probe
node probe.mts > reproduced-metrics.json
python3 check.py > reproduced-evidence.json
cmp evidence.json reproduced-evidence.json
```

The original run wrapped the build and native commands in `/usr/bin/time -l` (macOS; use `/usr/bin/time -v` on Linux). Timings and memory in `metrics.json` are machine-specific and are not expected to reproduce exactly. `inventory.py` lists notice files in directory order, so compare its output as parsed JSON; on Linux the bytes differ from the recorded file only in key order.

Optional Brain check: pass the path of `src/index.ts` from a checkout of [chiselkit-brain](https://github.com/IntentionalitySoftware/chiselkit-brain) as the last argument, e.g. `node probe.mts ../../chiselkit-brain/src/index.ts`. `jsonBackend(kit)` must return the same success and propagate the same `TextOverflow` refusal. The recorded run used @chiselkit/brain 0.0.1 whose `src/index.ts`, `src/runtime.ts` and `src/types.ts` (SHA-256 `7bf99b2b…`, `ab9eb848…`, `b425bc72…`) match chiselkit-brain commit `b0dd60a70d5bd4c4f83ca1bebcbf6942bd4964ad`. Runtime smoke test only: no TypeScript typecheck, storage or host integration. Clock, seed and time zone are accepted but not needed by these edits.

## Measurement notes

- Release profile `opt-level = "s"`, `panic = "abort"`, stripped, no wasm-opt. The sole remaining build warning is an upstream deprecated `fetch_update` in `oxml-layout`. Native executable RSS high-water 7,323,648 B for the fixture suite.
- ABI: one `buffer()` lookup per instance and one `batch(op, jsonBytes, packageBytes)` per operation; contiguous JSON then optional binary in the 64 KiB scratch, result length returned. `sizes` counts bytes copied over that boundary, not internal allocations. Op 0 evaluates (with diagnostic frames, stripped by the TypeScript Kit), op 1 creates a PPTX, op 2 opens, checks the named edit, saves and reopens (or refuses), op 3 reads it back. The Kit stores JSON semantic state, not a package.
- `WebAssembly.compile`/`instantiate` timings are engine API latency (V8 may compile lazily). 20 warmups per operation. Linear memory is monotonic; heap, external, ArrayBuffers and RSS samples can miss transient peaks and overlap, so never add them. `process.resourceUsage().maxRSS` is KiB.
- `check.py` uses only Python ZIP and XML libraries, not rpptx or a viewer. It compares measured extents with frames; it does not reshape text independently or simulate PowerPoint. Geometry is EMU, 12,700 per pt.
