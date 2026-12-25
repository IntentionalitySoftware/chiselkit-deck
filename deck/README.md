# `deck`: measured slide edits to PPTX and PDF

`deck` takes a deck and a batch of text edits as JSON. It shapes the new text with the real font, places every slot again, and writes an editable PowerPoint file and a PDF with selectable text from those measurements. If anything does not fit, it says by how much and leaves your files alone.

It covers two layouts and one font. It does not open or import existing PowerPoint files.

## Build

Rust 1.99 or later:

```sh
cd deck
cargo build --release --locked
```

The program is `target/release/deck`. It needs no other files at run time.

## Commands

```sh
deck export DECK.json --out DIR             # measure a deck, write deck.json, deck.pptx, deck.pdf
deck edit DECK.json EDITS.json --out DIR    # apply edits, write the same files plus undo.json
deck edit DECK.json EDITS.json --dry-run    # report what the edits would do, write nothing
deck scene DECK.json                        # print every measured line and glyph position
```

Use `-` to read one JSON input from stdin. To update a deck in place, edit `DIR/deck.json` with `--out DIR`.

Every reply is one JSON object on stdout, either `{"ok": true, "value": …}` or `{"ok": false, "code": …, "message": …, "details": …}`. The exit code is 0 for success, 1 for a refusal and 2 for wrong usage.

## Input

[`examples/weekly/last-week.json`](examples/weekly/last-week.json) is a complete deck and [`this-week.json`](examples/weekly/this-week.json) a batch of edits.

A deck has a `profile` and 1 to 50 `slides`. Each slide has its own `id`, a `layout`, and text for every slot of that layout:

| `layout` | Slots, in reading order |
|---|---|
| `kpi` | `sales/title`, `sales/summary`, then `label`, `value`, `won`, `next` under `revenue/` and `label`, `value`, `open`, `next` under `pipeline/` |
| `columns` | `launch/title`, then `heading`, `summary`, `first`, `second` under `pilot/` and the same four under `national/` |

The slot names come from the first prototypes. They are fixed, but the text in them can be about anything. `won`, `open`, `next`, `first` and `second` are bullets.

| `profile` | Style |
|---|---|
| `report-1` | For presenting: larger numbers, more space, a thin rule above each column |
| `review-1` | The plain style of the recorded Phase 1 and Phase 2 slides |

An edit names a `slide`, a `key` and the new `text`. All edits in a batch land together or not at all.

Text is one run of words separated by single spaces, in basic Latin, Latin-1, Latin Extended-A and common typographic marks (340 characters in all, including the space). Emoji, other scripts, line breaks, non-breaking spaces and separately typed accents are refused with the character's code.

## What an edit returns

- `changes` lists every slot that differs, with its frame and line breaks before and after. `direct` is false for slots that only moved.
- `undo` is a batch that restores the previous text. It is also saved as `undo.json`. Applying it brings back `deck.json`, `deck.pptx` and `deck.pdf` byte for byte.
- `digest` identifies the deck before and after. `undo` carries the digest it was made for as `base`, so using it on a deck that has since changed gives `Conflict`. You can add `base` to your own batches for the same protection.

Frames are `[left, top, right, bottom]` in EMU, 12,700 to the point, on a 960 × 540 pt slide.

## When it says no

| `code` | Meaning |
|---|---|
| `TextOverflow` | The text does not fit. `details` has the slide, the slot, the axis, and the required, available and missing size. A height overflow adds `linesOver`, roughly how many lines to cut. A width overflow adds the `word` that is too wide |
| `UnsupportedText` | A character or spacing outside the supported text |
| `UnknownSlide`, `UnknownKey`, `MissingKey`, `InvalidSlideId`, `SlideCount`, `DuplicateEdit` | The deck or batch does not line up with its layouts |
| `Conflict` | The batch was written for another version of the deck |
| `InvalidInput`, `InputTooLarge` | Not valid JSON for this tool, or over 1 MiB |
| `FileError` | A file could not be read or written |

Files are only touched after the whole deck has been measured and built in memory. New files are written next to the old ones and then swapped in. If a swap fails, the earlier files are put back. A crash or power loss in the middle of the swap can still leave a mix of old and new files.

## Use it as a Rust library

The crate does no file or network access of its own:

```rust
use chiselkit_deck::{apply, pdf, pptx, Batch, Deck, Refusal};

fn update(deck: &[u8], edits: &[u8]) -> Result<(Vec<u8>, Vec<u8>, Batch), Refusal> {
    let done = apply(&Deck::parse(deck)?, &Batch::parse(edits)?)?;
    Ok((pptx::write(&done.scenes), pdf::write(&done.scenes), done.undo))
}
```

## Editing the result in PowerPoint

Each slot is a native text box named after its key, with real bullets and no autofit. Line breaks are written explicitly so that they match the measurement. If you type into a box by hand, the text will not wrap again and the boxes below will not move. To get that, edit through `deck`.

The file asks for Roboto by name and does not embed it. Install Roboto wherever you open it, or another font will be used. The PDF embeds the font.

## Checks

```sh
cargo test --release --locked
python3 -m pip install -r ../phase2-export-verification/tools/requirements.txt
python3 -B verify/check.py target/release/deck
```

`cargo test` checks, among other things, that `review-1` gives the scenes, changes and refusals recorded in Phase 1, and the exact bytes of the Phase 2 PPTX and PDF files.

`verify/check.py` shares no code with the program. It runs the weekly example, every accepted character, and 60 decks with generated text. For each it recomputes shaping, line breaks and overflow from the font's own tables, reads the PPTX as ZIP and XML, and reads the PDF text and glyph positions with PDFium and pypdf.

### Viewer positions

`verify/viewer.py` compares a viewer's PDF of `deck.pptx` with the measurement, using the 1 pt tolerance set in Phase 2:

```sh
soffice --headless --convert-to pdf --outdir viewer weekly/deck.pptx
python3 -B verify/viewer.py target/release/deck weekly/deck.json viewer/deck.pdf
```

It exits normally either way and prints `gate`. For the weekly example the gate **fails** in LibreOffice Impress. Every word, line break and frame is the same, but all 71 line and bullet starts sit 1.03 to 4.12 pt low, most at the largest sizes. Desktop Impress 24.2.7 on Linux and the 24.8.8 WebAssembly build that Phase 2 used gave the same numbers. The drift was not corrected, because doing so for one viewer could move the text in another. PowerPoint has not been tested.

## Limits

- Two layouts, one font weight, one text run per slot. No images, charts, tables, themes or speaker notes.
- Slide titles are named text boxes, not PowerPoint title placeholders, so they do not show in outline view.
- Undo goes back one step. History, concurrent writers and hosting are out of scope here.
- The PDF has no document title, tags or outline.
