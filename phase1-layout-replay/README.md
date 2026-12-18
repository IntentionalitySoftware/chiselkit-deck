# Phase 1 · two fixed layouts, reflow and replay

Local verification probe, not a production engine or host. Two independent one-slide drafts (a KPI review and a two-column launch comparison), fixed English text in pinned Roboto Regular. A fitting edit must reflow its neighbours, a batch that cannot fit must return a measured refusal without changing the draft, and applying the returned inverse must restore the exact original content, geometry and digest. No package adapters, PPTX or PDF in this phase.

`criteria.md` and `fixtures.json` were frozen by SHA-256 in `locked.sha256` before implementation (see [Provenance](#provenance)).

## Result (recorded run)

| Edit | Reflow in final coordinates | Slot changes | Rejected batch: height shortfall |
|---|---|---|---|
| KPI: $12.4M → $12.9M and a longer summary | 1 → 2 lines; all eight KPI frames moved down 26.5 pt | 2 direct, 7 induced; title unchanged | `sales/summary`: 581 pt required vs 468 pt available, 113 pt (1,435,100 EMU) |
| Comparison: expand the first pilot bullet | 1 → 3 lines; second bullet moved down 47.5 pt; right column unchanged | 1 direct, 1 induced | `pilot/first`: 582.5 pt required vs 468 pt available, 114.5 pt (1,454,150 EMU) |

- Each failing batch starts with a valid edit that previews successfully on its own. Long unbreakable tokens returned horizontal `TextOverflow` in 385 pt text lanes: `pipeline/next` short 3,126,569 EMU (246.187 pt), `pilot/first` short 2,670,709 EMU (210.292 pt). No state, changes or inverse in any refusal.
- `check.py` independently checked 59 lines, 1,766 glyphs and 1,530 nonempty ink boxes across the four before/after scenes: glyph IDs, positions, advances, outward-rounded ink, greedy breaks, 24 pt hanging indents, sizes, complete text, padding, gaps and slide edges. On each layout it caught a simulated clipped last bullet, overlap, missing induced change, lost word and a one-EMU ink corruption.
- Two native runs and two fresh WASM instances agreed byte-for-byte on all 24 raw replies per pass (`replay.log`, `parity.json`). The tested WASM has no imports. Preview and commit matched; the harness counter advanced only on commit and undo.
- State digests: KPI `0fa84640` → `23e987cc` → `0fa84640`, comparison `b0c8d5f5` → `8c843b6d` → `b0c8d5f5`. Undo is an actual edit batch built from `previous`, not a reset. Full hashes in `evidence.json`.
- WASM 1,378,793 B raw. Largest diagnostic reply 77,322 B.

## Files

- `src/lib.rs` is a pure state + batch operation; `src/main.rs` reads one request from stdin. Native receives the same JSON as the one-call WASM `batch` ABI (fixed 512 KiB scratch per instance).
- `src/text.rs` shapes each candidate with Rustybuzz using the pinned font, no fallback. Fixed-width greedy word wrap on measured advance and right ink; 1 pt start-bearing allowance inside the inset, 24 pt reserved for hanging bullets, the marker shaped separately with a 4 pt gap. Ascender/descender round outward; line step to a quarter point. `src/layout.rs` feeds those heights to Taffy through its measure hook. Frames are `[left,top,right,bottom]` EMU from the slide's upper left; glyphs are `[gid,originX,baselineY,inkRectOrNull]`.
- `kit.mts` exposes structural `checkpoint`/`restore`/`apply` with explicit `{clockMs,seed,timeZone}` (not needed for these edits). Success is `{ok:true,value:{state,changes,previous}}`; refusal is `{ok:false,code,message,details}`. Scene, digest and refused-candidate proof are diagnostics excluded from `apply`.
- `replay.mts` is the test driver: each pass starts from the fixtures, uses a fresh native process per call or one new WASM instance per pass, and writes `trace.json` and `parity.json`.
- `font.py` reads the font's cmap, hhea, hmtx, loca, glyf, Latin GSUB ligatures and GPOS pair adjustments directly with `struct`, independent of Rustybuzz, Taffy and ttf-parser. It is a font-specific subset, not a general shaper. `check.py` uses it to verify `trace.json` and reconstructs every change and inverse from observed states and scenes.
- `diagnostic.py` (optional, macOS CoreGraphics only) paints resolved glyph IDs and origins to `kpi.png` and `columns.png`. Annotations are not slide objects and raster pixels are not the acceptance oracle.
- `inventory.json` records manifest SPDX, repository, resolved features and notice-file hashes for the 37 external packages in the resolution. `seed-cache.py` optionally seeds this folder's Cargo cache offline from an existing Cargo home.

## Reproduce

Checks against the recorded trace need only Python 3 stdlib (recorded with 3.13.11; also passes on 3.14.4 on Linux x86_64):

```sh
set -e
sha256sum -c locked.sha256
python3 check.py > checked.json
cmp evidence.json checked.json
python3 diagnostic.py   # optional; macOS only
```

Rebuild and replay (recorded on macOS 27.0.1 arm64, rustc/Cargo 1.100.1 with `wasm32-unknown-unknown`, Node 24.24.0). Use the committed lock; do not re-resolve. Serial builds, at most two jobs. `cargo fetch --locked` needs public crates.io access; to stay offline instead, run `python3 seed-cache.py ../phase0-title-probe/.cargo-local` (or any Cargo home with the same crates.io sparse index) in place of the fetch.

```sh
set -e
. ./env.sh
cargo fetch --locked
cargo metadata --frozen --format-version 1 > metadata.json
cargo build --release --bin deck-fit --frozen -j2
cargo build --release --lib --target wasm32-unknown-unknown --frozen -j2
cp trace.json captured.json
cp parity.json captured-parity.json
node replay.mts > replay-again.log
cmp replay.log replay-again.log
cmp captured.json trace.json
cmp captured-parity.json parity.json
python3 check.py > checked.json
cmp evidence.json checked.json
```

## Limits

Two valid fixed templates; one single-space English Latin run per slot; no rich text, hyphenation, bidirectional text, theme changes, fallback fonts or arbitrary inputs. The loader trusts fixture keys, schema and sizes; panics are not caught; output size is not validated. The state digest is SHA-256 of compact key-sorted JSON for these integer/string data only. `tx` is a harness counter, not persistent history. No Brain integration in this phase, no PowerPoint or viewer claim, no host, durability or production-safety claim.

## Provenance

The font is unmodified Roboto Regular 2.001047 (2015), © Google Inc., from [googlefonts/roboto-2 @ 38062f4b](https://github.com/googlefonts/roboto-2/blob/38062f4b4a0be4346d07a928408da21602545e9e/src/hinted/Roboto-Regular.ttf), SHA-256 `56a45233d29f11b4dfb86d248e921939d115778f87325e7ae8cc108383d6664d`, Apache-2.0, OS/2 fsType 0. The upstream license is `FONT-LICENSE` (SHA-256 `c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4`). `font.py` checks both hashes and fsType.

For publication the first line of `criteria.md` dropped an internal tracker label; no other byte changed. Its frozen internal digest was `47da30e5e5f96253ed316555a4e3ee62b43b29460971de84bef72a9189bcbace`; `locked.sha256` lists the published file. `fixtures.json` is unchanged.

Direct dependencies (Taffy 0.16.1, Rustybuzz 0.20.1, ttf-parser 0.25.1, serde_json 1.0.157, sha2 0.11.3) offer MIT. No forks, patches, OOXML dependencies, bundled Office assets or hyphenation dictionaries. Unmodified `slotmap` is Zlib and `unicode-ident`/`unicode-properties` carry Unicode-3.0 terms, so a strict MIT/Apache-only transitive policy is not satisfied. Manifest screen only, not legal clearance.
