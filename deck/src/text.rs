//! Shapes one slot's text with the pinned font and wraps it into a fixed width.

use crate::{Refusal, EMU};
pub use rustybuzz::Face;
use rustybuzz::UnicodeBuffer;
use serde::Serialize;
use serde_json::json;
use ttf_parser::GlyphId;

pub const FONT: &[u8] = include_bytes!("../../phase1-layout-replay/Roboto-Regular.ttf");
/// Space between a frame edge and its lines.
pub const PAD: i64 = 3 * EMU;
/// Distance from the frame's padded edge to bulleted text.
pub const INDENT: i64 = 24 * EMU;
/// Text starts this far inside its line.
const START: i64 = EMU;
/// Smallest gap between a bullet and its text.
const MARKER_GAP: i64 = 4 * EMU;

/// Left, top, right and bottom in EMU from the slide's upper left corner.
pub type Rect = [i64; 4];

/// Serializes as `[glyph id, origin x, baseline y, ink rect or null]`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Glyph(pub u16, pub i64, pub i64, pub Option<Rect>);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Run {
    pub text: String,
    pub x: i64,
    pub advance: i64,
    pub glyphs: Vec<Glyph>,
    /// The part of `text` each glyph stands for, such as `fi` for one ligature.
    #[serde(skip)]
    pub sources: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub bounds: Rect,
    pub baseline: i64,
    pub body: Run,
    pub marker: Option<Run>,
}

pub struct Block {
    lines: Vec<Run>,
    marker: Option<Run>,
    ascent: i64,
    pub line_height: i64,
}

pub enum Misfit {
    Width { word: String, need: i64, room: i64 },
    Unsupported(Refusal),
}

/// Characters checked one by one against the font tables. Left out: spaces and hyphens that are
/// invisible or do not break, and the lone cedilla, which this font marks as combining.
pub fn supported(c: char) -> bool {
    matches!(c,
        ' '..='~' | '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{b7}' | '\u{b9}'..='\u{17f}'
        | '–' | '—' | '‘' | '’' | '‚' | '“' | '”' | '„' | '†' | '‡' | '•' | '…' | '‰'
        | '′' | '″' | '‹' | '›' | '€' | '™' | '−' | '≈' | '≠' | '≤' | '≥')
}

pub fn face() -> Face<'static> {
    Face::from_slice(FONT, 0).expect("the embedded font parses")
}

fn inside(outer: Rect, r: Rect) -> bool {
    r[0] >= outer[0] && r[1] >= outer[1] && r[2] <= outer[2] && r[3] <= outer[3]
}

fn internal(what: &str) -> Refusal {
    Refusal::new("LayoutError", what, json!({}))
}

/// Shapes `text` with its first glyph origin at (0, 0).
fn shape(face: &Face, text: &str, pt: i64) -> Result<Run, Refusal> {
    let units = i64::from(face.units_per_em());
    let floor = |n: i64| (n * pt * EMU).div_euclid(units);
    let ceil = |n: i64| -floor(-n);
    let round = |n: i64| (n * pt * EMU + units / 2).div_euclid(units);

    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let shaped = rustybuzz::shape(face, &[], buffer);
    let starts: Vec<usize> = shaped
        .glyph_infos()
        .iter()
        .map(|g| g.cluster as usize)
        .collect();
    let mut pen = 0;
    let mut glyphs = vec![];
    let mut sources = vec![];
    for (i, (info, pos)) in shaped
        .glyph_infos()
        .iter()
        .zip(shaped.glyph_positions())
        .enumerate()
    {
        let end = starts.get(i + 1).copied().unwrap_or(text.len());
        let source = text.get(starts[i]..end).unwrap_or("");
        if info.glyph_id == 0 || source.is_empty() || pos.y_offset != 0 {
            return Err(Refusal::new(
                "UnsupportedText",
                "The pinned font cannot set this text one glyph at a time",
                json!({ "text": text }),
            ));
        }
        let id = info.glyph_id as u16;
        let x = round(pen + i64::from(pos.x_offset));
        let ink = face.glyph_bounding_box(GlyphId(id)).map(|b| {
            [
                x + floor(b.x_min.into()),
                floor(-i64::from(b.y_max)),
                x + ceil(b.x_max.into()),
                ceil(-i64::from(b.y_min)),
            ]
        });
        glyphs.push(Glyph(id, x, 0, ink));
        sources.push(source.to_owned());
        pen += i64::from(pos.x_advance);
    }
    Ok(Run {
        text: text.to_owned(),
        x: 0,
        advance: ceil(pen),
        glyphs,
        sources,
    })
}

impl Run {
    /// Rightmost extent of the advance and the ink.
    fn right(&self) -> i64 {
        let ink = self.glyphs.iter().filter_map(|g| g.3.map(|b| b[2]));
        ink.fold(self.advance, i64::max)
    }

    fn at(&self, x: i64, baseline: i64, limits: Rect) -> Result<Run, Refusal> {
        let mut run = self.clone();
        run.x = x;
        for g in &mut run.glyphs {
            g.1 += x;
            g.2 = baseline;
            if let Some(ink) = &mut g.3 {
                *ink = [ink[0] + x, ink[1] + baseline, ink[2] + x, ink[3] + baseline];
                if !inside(limits, *ink) {
                    return Err(internal("A glyph falls outside its line"));
                }
            }
        }
        Ok(run)
    }
}

impl Block {
    pub fn wrap(
        face: &Face,
        text: &str,
        pt: i64,
        bullet: bool,
        width: i64,
    ) -> Result<Self, Misfit> {
        let units = i64::from(face.units_per_em());
        let ceil = |n: i64| -(-n * pt * EMU).div_euclid(units);
        let ascent = ceil(face.ascender().into());
        let descent = ceil(i64::from(face.line_gap()).max(0) - i64::from(face.descender()));
        let quarter = EMU / 4;
        let line_height = (ascent + descent + quarter - 1) / quarter * quarter;
        let room = width - 2 * PAD - if bullet { INDENT } else { 0 } - START;

        let set = |s: &str| shape(face, s, pt).map_err(Misfit::Unsupported);
        let mut lines: Vec<Run> = vec![];
        for word in text.split(' ') {
            if let Some(last) = lines.last_mut() {
                let longer = set(&format!("{} {word}", last.text))?;
                if longer.right() <= room {
                    *last = longer;
                    continue;
                }
            }
            let alone = set(word)?;
            if alone.right() > room {
                return Err(Misfit::Width {
                    word: word.to_owned(),
                    need: alone.right(),
                    room,
                });
            }
            lines.push(alone);
        }
        let marker = if bullet { Some(set("•")?) } else { None };
        Ok(Self {
            lines,
            marker,
            ascent,
            line_height,
        })
    }

    pub fn height(&self) -> i64 {
        self.lines.len() as i64 * self.line_height + 2 * PAD
    }

    /// Height beyond a single line, used to name the slot that caused an overflow.
    pub fn extra(&self) -> i64 {
        (self.lines.len() as i64 - 1) * self.line_height
    }

    pub fn place(&self, rect: Rect) -> Result<Vec<Line>, Refusal> {
        let (left, right) = (rect[0] + PAD, rect[2] - PAD);
        let x = left + if self.marker.is_some() { INDENT } else { 0 };
        let rows = self.lines.iter().enumerate();
        rows.map(|(i, run)| {
            let top = rect[1] + PAD + i as i64 * self.line_height;
            let bottom = top + self.line_height;
            let baseline = top + self.ascent;
            let marker = match &self.marker {
                Some(m) if i == 0 => {
                    let limits = [left, top, x - MARKER_GAP, bottom];
                    Some(m.at(left + START, baseline, limits)?)
                }
                _ => None,
            };
            Ok(Line {
                bounds: [x, top, right, bottom],
                baseline,
                body: run.at(x + START, baseline, [x - PAD, top, right, bottom])?,
                marker,
            })
        })
        .collect()
    }
}
