//! Writes scenes as a PDF whose text is real, selectable text at the measured glyph positions.

use crate::layout::{Color, Scene};
use crate::text::{face, FONT};
use crate::EMU;
use rustybuzz::Face;
use std::collections::BTreeMap;
use std::fmt::Write;
use ttf_parser::GlyphId;

/// Glyph id to the text it stands for and its width in thousandths of the font size.
type Used = BTreeMap<u16, (String, i64)>;

fn points(emu: i64) -> f64 {
    emu as f64 / EMU as f64
}

fn fill(color: Color) -> String {
    let [r, g, b] = color.0.map(|c| f64::from(c) / 255.);
    format!("{r:.6} {g:.6} {b:.6} rg")
}

fn width(face: &Face, id: u16) -> i64 {
    let units = i64::from(face.glyph_hor_advance(GlyphId(id)).unwrap_or(0));
    let em = i64::from(face.units_per_em());
    (units * 1000 + em / 2) / em
}

fn content(scene: &Scene, face: &Face, used: &mut Used) -> String {
    let mut s = String::new();
    for rule in &scene.rules {
        let [x, y, right, bottom] = rule.rect;
        let (left, base) = (points(x), 540. - points(bottom));
        let (w, h) = (points(right - x), points(bottom - y));
        let color = fill(rule.color);
        writeln!(s, "{color} {left:.6} {base:.6} {w:.6} {h:.6} re f").unwrap();
    }
    for frame in &scene.frames {
        let pt = frame.pt;
        let color = fill(frame.color);
        for line in &frame.lines {
            let runs = || line.marker.iter().chain([&line.body]);
            let glyphs: Vec<_> = runs().flat_map(|run| &run.glyphs).collect();
            let sources = runs().flat_map(|run| &run.sources);
            let x = points(glyphs[0].1);
            let y = 540. - points(line.baseline);
            write!(s, "BT {color} /F {pt} Tf 1 0 0 1 {x:.6} {y:.6} Tm [").unwrap();
            for (i, (glyph, source)) in glyphs.iter().zip(sources).enumerate() {
                let id = glyph.0;
                write!(s, "<{id:04X}>").unwrap();
                let width = width(face, id);
                used.entry(id).or_insert_with(|| (source.clone(), width));
                // PDF widths are rounded, so correct every step to the measured origin.
                if let Some(next) = glyphs.get(i + 1) {
                    let nominal = width as f64 / 1000.;
                    let actual = points(next.1 - glyph.1) / pt as f64;
                    write!(s, " {:.7} ", 1000. * (nominal - actual)).unwrap();
                }
            }
            s.push_str("] TJ ET\n");
        }
    }
    s
}

fn stream(data: &[u8], attributes: &str) -> Vec<u8> {
    let mut b = format!("<< /Length {} {attributes} >>\nstream\n", data.len()).into_bytes();
    b.extend(data);
    b.extend(b"\nendstream");
    b
}

fn unicode_map(used: &Used) -> String {
    let mut map = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Roboto-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<_> = used.iter().collect();
    // The format allows at most 100 entries per block.
    for block in entries.chunks(100) {
        writeln!(map, "{} beginbfchar", block.len()).unwrap();
        for (id, (source, _)) in block {
            let hex: String = source.encode_utf16().map(|u| format!("{u:04X}")).collect();
            writeln!(map, "<{id:04X}> <{hex}>").unwrap();
        }
        map.push_str("endbfchar\n");
    }
    map.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend");
    map
}

/// Returns a complete `.pdf` file. The same scenes always give the same bytes.
pub fn write(scenes: &[Scene]) -> Vec<u8> {
    let face = face();
    let mut used = Used::new();
    let pages: Vec<_> = scenes
        .iter()
        .map(|scene| content(scene, &face, &mut used))
        .collect();
    document(&pages, &used)
}

fn document(pages: &[String], used: &Used) -> Vec<u8> {
    let widths: String = used
        .iter()
        .map(|(id, (_, width))| format!("{id} [{width}] "))
        .collect();
    let kids: Vec<_> = (0..pages.len())
        .map(|i| format!("{} 0 R", 8 + 2 * i))
        .collect();
    let kids = kids.join(" ");
    let count = pages.len();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>").into_bytes(),
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Roboto-Regular /Encoding /Identity-H /DescendantFonts [4 0 R] /ToUnicode 7 0 R >>".to_vec(),
        format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Roboto-Regular /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 5 0 R /CIDToGIDMap /Identity /W [{widths}] >>").into_bytes(),
        b"<< /Type /FontDescriptor /FontName /Roboto-Regular /Flags 4 /FontBBox [-892 -272 2045 1057] /ItalicAngle 0 /Ascent 1048 /Descent -271 /CapHeight 711 /StemV 80 /FontFile2 6 0 R >>".to_vec(),
        stream(FONT, &format!("/Length1 {}", FONT.len())),
        stream(unicode_map(used).as_bytes(), ""),
    ];
    for page in pages {
        let contents = objects.len() + 2;
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 960 540] /Resources << /Font << /F 3 0 R >> >> /Contents {contents} 0 R >>").into_bytes());
        objects.push(stream(page.as_bytes(), ""));
    }

    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let size = objects.len() + 1;
    let mut xref = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for (i, object) in objects.iter().enumerate() {
        writeln!(xref, "{:010} 00000 n ", out.len()).unwrap();
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(object);
        out.extend(b"\nendobj\n");
    }
    let start = out.len();
    out.extend(
        format!("{xref}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{measure, Deck};
    use serde_json::{json, Value};
    use sha2::{Digest, Sha256};

    /// Phase 2 listed the glyphs of all four slides in both of its files, so this does too.
    #[test]
    fn review_style_matches_the_phase_2_pdfs_byte_for_byte() {
        let trace = include_bytes!("../../phase1-layout-replay/trace.json");
        let trace: Value = serde_json::from_slice(trace).unwrap();
        let mut used = Used::new();
        let files = [0, 2].map(|step| {
            let slides = [0, 1].map(|case| {
                let state = &trace[case][step]["out"]["value"]["state"];
                json!({ "id": case.to_string(), "layout": state["layout"], "text": state["text"] })
            });
            let deck = json!({ "profile": "review-1", "slides": slides }).to_string();
            let scenes = measure(&Deck::parse(deck.as_bytes()).unwrap()).unwrap();
            let pages = scenes.iter().map(|s| content(s, &face(), &mut used));
            pages.collect::<Vec<_>>()
        });
        let recorded = include_str!("../../phase2-export-verification/writer.sha256");
        for (pages, name) in files.iter().zip(["before", "edited"]) {
            let hash = Sha256::digest(document(pages, &used));
            let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
            assert!(
                recorded.contains(&format!("{hash}  out/{name}.pdf")),
                "{name}"
            );
        }
    }
}
