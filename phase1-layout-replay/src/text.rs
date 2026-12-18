use rustybuzz::{Face, UnicodeBuffer};
use serde_json::{json, Value};
use ttf_parser::GlyphId;

pub const U: i64 = 12700;
pub const PAD: i64 = 3 * U;
pub const FONT: &[u8] = include_bytes!("../Roboto-Regular.ttf");
pub type Box4 = [i64; 4];

pub fn contains(a: Box4, b: Box4) -> bool {
    b[0] >= a[0] && b[1] >= a[1] && b[2] <= a[2] && b[3] <= a[3] && b[2] >= b[0] && b[3] >= b[1]
}

struct Glyph {
    id: u32,
    x: i64,
    y: i64,
    ink: Option<Box4>,
}
pub struct Run {
    text: String,
    glyphs: Vec<Glyph>,
    advance: i64,
    left: i64,
    right: i64,
}
pub struct Block {
    pub lines: Vec<Run>,
    marker: Option<Run>,
    pt: i64,
    asc: i64,
    line: i64,
    indent: i64,
}

pub fn overflow(key: &str, axis: &str, need: i64, room: i64, proof: Value) -> Value {
    json!({"ok":false,"code":"TextOverflow","message":"Shorten the copy or split it across slides",
        "details":{"key":key,"axis":axis,"requiredEmu":need,"availableEmu":room,"shortfallEmu":need-room},"proof":proof})
}

impl Run {
    fn place(&self, x: i64, y: i64, bounds: Box4) -> Result<Value, Value> {
        let mut glyphs = vec![];
        let bad = || json!({"ok":false,"code":"InkOutsideLine","message":"Glyph outside the approved line"});
        if x + self.advance > bounds[2] || x < bounds[0] {
            return Err(bad());
        }
        for g in &self.glyphs {
            let ink = g.ink.map(|[l, t, r, b]| [x + l, y + t, x + r, y + b]);
            if ink.is_some_and(|rect| !contains(bounds, rect)) {
                return Err(bad());
            }
            glyphs.push(json!([g.id, g.x + x, g.y + y, ink]));
        }
        Ok(json!({"text":self.text,"x":x,"advance":self.advance,"glyphs":glyphs}))
    }
}

impl Block {
    pub fn measure(
        face: &Face,
        key: &str,
        text: &str,
        pt: i64,
        bullet: bool,
        width: i64,
    ) -> Result<Self, Value> {
        let units = i64::from(face.units_per_em());
        let floor = |n: i64| (n * pt * U).div_euclid(units);
        let ceil = |n: i64| -floor(-n);
        let round = |n: i64| (n * pt * U + units / 2).div_euclid(units);
        let asc = ceil(face.ascender() as i64);
        let step = U / 4;
        let line =
            (asc + ceil(-i64::from(face.descender()) + i64::from(face.line_gap()).max(0)) + step
                - 1)
                / step
                * step;
        let indent = if bullet { 24 * U } else { 0 };
        let room = width - 2 * PAD - indent - U;
        let shape = |s: &str| -> Result<Run, Value> {
            let mut buf = UnicodeBuffer::new();
            buf.push_str(s);
            buf.guess_segment_properties();
            let shaped = rustybuzz::shape(face, &[], buf);
            let (mut pen, mut left, mut right) = (0, 0, 0);
            let mut glyphs = vec![];
            for (g, p) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
                if g.glyph_id == 0 {
                    return Err(
                        json!({"ok":false,"code":"MissingGlyph","message":"Unsupported glyph","details":{"key":key}}),
                    );
                }
                let x = round(pen + i64::from(p.x_offset));
                let y = round(-i64::from(p.y_offset));
                let ink = face
                    .glyph_bounding_box(GlyphId(g.glyph_id as u16))
                    .map(|b| {
                        [
                            x + floor(b.x_min.into()),
                            y + floor(-i64::from(b.y_max)),
                            x + ceil(b.x_max.into()),
                            y + ceil(-i64::from(b.y_min)),
                        ]
                    });
                if let Some(b) = ink {
                    left = left.min(b[0]);
                    right = right.max(b[2]);
                }
                glyphs.push(Glyph {
                    id: g.glyph_id,
                    x,
                    y,
                    ink,
                });
                pen += i64::from(p.x_advance);
            }
            let advance = ceil(pen);
            Ok(Run {
                text: s.into(),
                glyphs,
                advance,
                left,
                right: right.max(advance),
            })
        };
        let mut lines = vec![];
        let mut current: Option<Run> = None;
        for word in text.split(' ') {
            if let Some(last) = current.take() {
                let next = shape(&format!("{} {}", last.text, word))?;
                if next.right <= room && next.left >= -U {
                    current = Some(next);
                    continue;
                }
                lines.push(last);
            }
            let one = shape(word)?;
            if one.right > room || one.left < -U {
                let proof = one.place(0, asc, [-U * 1000, 0, one.right, line])?;
                return Err(overflow(
                    key,
                    "width",
                    one.right + (-one.left - U).max(0),
                    room,
                    proof,
                ));
            }
            current = Some(one);
        }
        lines.push(current.unwrap());
        let marker = if bullet { Some(shape("•")?) } else { None };
        Ok(Self {
            lines,
            marker,
            pt,
            asc,
            line,
            indent,
        })
    }

    pub fn height(&self) -> i64 {
        self.lines.len() as i64 * self.line + 2 * PAD
    }

    pub fn place(&self, rect: Box4) -> Result<Value, Value> {
        let [l, t, r, b] = rect;
        let inner = [l + PAD, t + PAD, r - PAD, b - PAD];
        let mut rows = vec![];
        let x = inner[0] + self.indent;
        for (i, run) in self.lines.iter().enumerate() {
            let top = inner[1] + i as i64 * self.line;
            let base = top + self.asc;
            let bounds = [x, top, inner[2], top + self.line];
            if !contains(inner, bounds) {
                return Err(
                    json!({"ok":false,"code":"LineOutsideFrame","message":"Line exceeds rounded frame"}),
                );
            }
            let marker = if i == 0 && self.marker.is_some() {
                self.marker.as_ref().unwrap().place(
                    inner[0] + U,
                    base,
                    [inner[0], top, x - 4 * U, top + self.line],
                )?
            } else {
                Value::Null
            };
            rows.push(json!({"bounds":bounds,"baseline":base,"body":run.place(x+U,base,bounds)?,"marker":marker}));
        }
        Ok(json!({"rect":rect,"pt":self.pt,"lines":rows}))
    }
}
