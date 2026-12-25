//! The two slide layouts, as data, and the integer stacking that places measured text in them.

use crate::text::{Block, Face, Line, Misfit, Rect};
use crate::{Refusal, Slide, EMU};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::json;

const PAGE: [i64; 2] = [960, 540];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Profile {
    /// The presentation style: larger numbers, more space, a rule above each column.
    #[serde(rename = "report-1")]
    Report,
    /// The plain style of the recorded Phase 1 and Phase 2 slides.
    #[serde(rename = "review-1")]
    Review,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Kpi,
    Columns,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub [u8; 3]);

impl Color {
    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("{r:02X}{g:02X}{b:02X}")
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

const NAVY: Color = Color([17, 42, 60]);
const TEAL: Color = Color([13, 112, 104]);
const SLATE: Color = Color([41, 68, 86]);
const MUTED: Color = Color([84, 105, 120]);

struct Slot {
    key: &'static str,
    pt: i64,
    /// Space above, in points. Ignored for the first slot of a stack.
    above: i64,
    color: Color,
    bullet: bool,
}

const fn text(key: &'static str, pt: i64, above: i64, color: Color) -> Slot {
    Slot {
        key,
        pt,
        above,
        color,
        bullet: false,
    }
}

const fn bullet(key: &'static str, pt: i64, above: i64, color: Color) -> Slot {
    Slot {
        key,
        pt,
        above,
        color,
        bullet: true,
    }
}

/// Lengths in points. The first stack spans the page, the other two sit side by side below it.
struct Template {
    margin: [i64; 2],
    gutter: i64,
    row_gap: i64,
    /// Thickness of the rule above each column and the space under it.
    rule: Option<[i64; 2]>,
    stacks: [&'static [Slot]; 3],
}

const REVIEW_KPI: Template = Template {
    margin: [48, 36],
    gutter: 32,
    row_gap: 18,
    rule: None,
    stacks: [
        &[
            text("sales/title", 32, 0, NAVY),
            text("sales/summary", 20, 18, SLATE),
        ],
        &[
            text("revenue/label", 18, 0, SLATE),
            text("revenue/value", 40, 10, TEAL),
            bullet("revenue/won", 18, 10, SLATE),
            bullet("revenue/next", 18, 10, SLATE),
        ],
        &[
            text("pipeline/label", 18, 0, SLATE),
            text("pipeline/value", 40, 10, TEAL),
            bullet("pipeline/open", 18, 10, SLATE),
            bullet("pipeline/next", 18, 10, SLATE),
        ],
    ],
};

const REVIEW_COLUMNS: Template = Template {
    stacks: [
        &[text("launch/title", 32, 0, NAVY)],
        &[
            text("pilot/heading", 24, 0, TEAL),
            text("pilot/summary", 19, 10, SLATE),
            bullet("pilot/first", 18, 10, SLATE),
            bullet("pilot/second", 18, 10, SLATE),
        ],
        &[
            text("national/heading", 24, 0, TEAL),
            text("national/summary", 19, 10, SLATE),
            bullet("national/first", 18, 10, SLATE),
            bullet("national/second", 18, 10, SLATE),
        ],
    ],
    ..REVIEW_KPI
};

const REPORT_KPI: Template = Template {
    margin: [56, 44],
    gutter: 40,
    row_gap: 28,
    rule: Some([2, 12]),
    stacks: [
        &[
            text("sales/title", 34, 0, NAVY),
            text("sales/summary", 20, 4, MUTED),
        ],
        &[
            text("revenue/label", 16, 0, MUTED),
            text("revenue/value", 56, 0, TEAL),
            bullet("revenue/won", 18, 12, SLATE),
            bullet("revenue/next", 18, 6, SLATE),
        ],
        &[
            text("pipeline/label", 16, 0, MUTED),
            text("pipeline/value", 56, 0, TEAL),
            bullet("pipeline/open", 18, 12, SLATE),
            bullet("pipeline/next", 18, 6, SLATE),
        ],
    ],
};

const REPORT_COLUMNS: Template = Template {
    stacks: [
        &[text("launch/title", 34, 0, NAVY)],
        &[
            text("pilot/heading", 26, 0, TEAL),
            text("pilot/summary", 18, 4, MUTED),
            bullet("pilot/first", 18, 16, SLATE),
            bullet("pilot/second", 18, 6, SLATE),
        ],
        &[
            text("national/heading", 26, 0, TEAL),
            text("national/summary", 18, 4, MUTED),
            bullet("national/first", 18, 16, SLATE),
            bullet("national/second", 18, 6, SLATE),
        ],
    ],
    ..REPORT_KPI
};

fn template(profile: Profile, layout: Layout) -> &'static Template {
    match (profile, layout) {
        (Profile::Review, Layout::Kpi) => &REVIEW_KPI,
        (Profile::Review, Layout::Columns) => &REVIEW_COLUMNS,
        (Profile::Report, Layout::Kpi) => &REPORT_KPI,
        (Profile::Report, Layout::Columns) => &REPORT_COLUMNS,
    }
}

impl Layout {
    /// Slot keys in reading order.
    pub fn keys(self) -> impl Iterator<Item = &'static str> {
        let stacks = template(Profile::Report, self).stacks;
        stacks.into_iter().flatten().map(|slot| slot.key)
    }
}

/// One slot's final position. Coordinates are EMU from the slide's upper left corner.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Frame {
    pub key: &'static str,
    pub rect: Rect,
    pub pt: i64,
    pub color: Color,
    pub lines: Vec<Line>,
}

/// A decorative bar above a column.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Rule {
    pub rect: Rect,
    pub color: Color,
}

/// Everything the PPTX and PDF writers need for one slide.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Scene {
    pub id: String,
    pub layout: Layout,
    pub frames: Vec<Frame>,
    pub rules: Vec<Rule>,
}

/// Measures and places one slide. `before` is the slide as it was, if this is an edit.
pub fn place(
    face: &Face,
    profile: Profile,
    slide: &Slide,
    before: Option<&Scene>,
) -> Result<Scene, Refusal> {
    let t = template(profile, slide.layout);
    let [left, top] = t.margin.map(|v| v * EMU);
    let full = PAGE[0] * EMU - 2 * left;
    let column = (full - t.gutter * EMU) / 2;
    let mut frames = vec![];
    let mut rules = vec![];
    let mut row = top;
    // Per stack: its bottom edge, and the slot that most likely pushed it there.
    let mut stacks = vec![];
    for (n, slots) in t.stacks.iter().enumerate() {
        let x = left + if n == 2 { column + t.gutter * EMU } else { 0 };
        let width = if n == 0 { full } else { column };
        let mut y = row;
        if let (true, Some([thick, under])) = (n > 0, t.rule) {
            let inset = 4 * EMU;
            let rect = [x + inset, y, x + width - inset, y + thick * EMU];
            rules.push(Rule { rect, color: TEAL });
            y += (thick + under) * EMU;
        }
        let mut cause = (i64::MIN, "", 1);
        for (i, slot) in slots.iter().enumerate() {
            let block = Block::wrap(face, &slide.text[slot.key], slot.pt, slot.bullet, width)
                .map_err(|e| misfit(slide, slot.key, e))?;
            if i > 0 {
                y += slot.above * EMU;
            }
            let rect = [x, y, x + width, y + block.height()];
            let old = before.and_then(|s| s.frames.iter().find(|f| f.key == slot.key));
            let growth = match old {
                Some(f) => block.height() - (f.rect[3] - f.rect[1]),
                None => block.extra(),
            };
            if growth > cause.0 {
                cause = (growth, slot.key, block.line_height);
            }
            frames.push(Frame {
                key: slot.key,
                rect,
                pt: slot.pt,
                color: slot.color,
                lines: block.place(rect)?,
            });
            y = rect[3];
        }
        stacks.push((y, cause));
        if n == 0 {
            row = y + t.row_gap * EMU;
        }
    }
    let room = PAGE[1] * EMU - 2 * top;
    let deepest = if stacks[2].0 > stacks[1].0 {
        stacks[2]
    } else {
        stacks[1]
    };
    let need = deepest.0 - top;
    if need > room {
        let (header, own) = (stacks[0].1, deepest.1);
        let (_, key, line) = if header.0 >= own.0 { header } else { own };
        let lines = (need - room + line - 1) / line;
        let mut refusal = overflow(slide, key, "height", need, room);
        refusal.details["linesOver"] = json!(lines);
        return Err(refusal);
    }
    Ok(Scene {
        id: slide.id.clone(),
        layout: slide.layout,
        frames,
        rules,
    })
}

fn misfit(slide: &Slide, key: &str, error: Misfit) -> Refusal {
    match error {
        Misfit::Width { word, need, room } => {
            let mut refusal = overflow(slide, key, "width", need, room);
            refusal.details["word"] = json!(word);
            refusal
        }
        Misfit::Unsupported(mut refusal) => {
            refusal.details["slide"] = json!(slide.id);
            refusal.details["key"] = json!(key);
            refusal
        }
    }
}

fn overflow(slide: &Slide, key: &str, axis: &str, need: i64, room: i64) -> Refusal {
    let short = need - room;
    let points = (short as f64 / EMU as f64 * 1000.).ceil() / 1000.;
    Refusal::new(
        "TextOverflow",
        "Shorten the copy or split it across slides",
        json!({
            "slide": slide.id, "key": key, "axis": axis,
            "requiredEmu": need, "availableEmu": room,
            "shortfallEmu": short, "shortfallPt": points,
        }),
    )
}
