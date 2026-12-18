use rpptx::{AutofitMode, CT_TextCharacterProperties, Emu, Presentation, TextFont};
use serde_json::{json, Value};
use taffy::prelude::*;

const KEYS: [&str; 3] = ["review/title", "review/revenue", "review/pipeline"];
const FONT: &[u8] = include_bytes!("../Roboto-Regular.ttf");
const EMU: i64 = 12700;

fn measure(text: &str, pt: i64) -> Value {
    let face = rustybuzz::Face::from_slice(FONT, 0).unwrap();
    let mut buf = rustybuzz::UnicodeBuffer::new();
    buf.push_str(text);
    buf.guess_segment_properties();
    let glyphs = rustybuzz::shape(&face, &[], buf);
    let (mut x, mut left, mut right, mut top, mut bottom) = (0, 0, 0, 0, 0);
    for (g, pos) in glyphs.glyph_infos().iter().zip(glyphs.glyph_positions()) {
        assert_ne!(g.glyph_id, 0);
        if let Some(b) = face.glyph_bounding_box(ttf_parser::GlyphId(g.glyph_id as u16)) {
            left = left.min(x + pos.x_offset + b.x_min as i32);
            right = right.max(x + pos.x_offset + b.x_max as i32);
            top = top.max(pos.y_offset + b.y_max as i32);
            bottom = bottom.min(pos.y_offset + b.y_min as i32);
        }
        x += pos.x_advance;
    }
    let upem = face.units_per_em() as i64;
    let ceil = |u: i32| (u as i64 * pt * EMU + upem - 1) / upem;
    let asc = face.ascender() as i32;
    let desc = face.descender() as i32;
    json!({"advance":ceil(x),"glyphs":glyphs.len(),"ink":[-ceil(-left),-ceil(top),ceil(right),ceil(-bottom)],
        "requiredWidth":ceil(right.max(x))+ceil(-left),
        "requiredHeight":ceil(asc.max(top)-desc.min(bottom)+i32::from(face.line_gap()).max(0)),
        "pt":pt})
}

fn layout(state: &Value) -> Result<Vec<Value>, Value> {
    let mut t = TaffyTree::<usize>::new();
    t.disable_rounding();
    let leaf = |t: &mut TaffyTree<usize>, i: usize| {
        t.new_leaf_with_context(
            Style {
                size: Size {
                    width: if i == 0 { percent(1.0) } else { auto() },
                    height: auto(),
                },
                min_size: Size {
                    width: length(0.),
                    height: auto(),
                },
                flex_grow: if i == 0 { 0. } else { 1. },
                flex_basis: if i == 0 { auto() } else { length(0.) },
                ..Default::default()
            },
            i,
        )
        .unwrap()
    };
    let ids = [leaf(&mut t, 0), leaf(&mut t, 1), leaf(&mut t, 2)];
    let row = t
        .new_with_children(
            Style {
                gap: Size {
                    width: length(48.),
                    height: length(0.),
                },
                align_items: AlignItems::START,
                ..Default::default()
            },
            &ids[1..],
        )
        .unwrap();
    let root = t
        .new_with_children(
            Style {
                flex_direction: FlexDirection::Column,
                size: Size {
                    width: length(960.),
                    height: length(540.),
                },
                padding: Rect {
                    left: length(60.),
                    right: length(60.),
                    top: length(90.),
                    bottom: length(60.),
                },
                gap: Size {
                    height: length(105.),
                    width: length(0.),
                },
                ..Default::default()
            },
            &[ids[0], row],
        )
        .unwrap();
    let mut metrics = [Value::Null, Value::Null, Value::Null];
    t.compute_layout_with_measure(root, Size::MAX_CONTENT, |input, _, ctx, style| {
        taffy::compute_leaf_layout(
            input,
            style,
            |_, _| 0.,
            |known, _| {
                let i = *ctx.unwrap();
                if metrics[i].is_null() {
                    metrics[i] = measure(
                        state[KEYS[i]].as_str().unwrap(),
                        if i == 0 { 36 } else { 28 },
                    );
                }
                let dim = |key: &str| {
                    (metrics[i][key].as_i64().unwrap() as f32 / EMU as f32).ceil() + 16.
                };
                Size {
                    width: known.width.unwrap_or(dim("requiredWidth")),
                    height: known.height.unwrap_or(dim("requiredHeight")),
                }
            },
        )
    })
    .unwrap();
    let mut frames = vec![];
    for (i, id) in ids.iter().enumerate() {
        let l = t.layout(*id).unwrap();
        let parent = t.layout(if i == 0 { root } else { row }).unwrap().location;
        let emu = |v: f32| (v * EMU as f32).round() as i64;
        let (x, y, w, h) = (
            emu(parent.x + l.location.x),
            emu(parent.y + l.location.y),
            emu(l.size.width),
            emu(l.size.height),
        );
        let m = &metrics[i];
        let dx = m["requiredWidth"].as_i64().unwrap() - (w - 16 * EMU);
        let dy = m["requiredHeight"].as_i64().unwrap() - (h - 16 * EMU);
        if dx > 0 || dy > 0 {
            return Err(
                json!({"ok":false,"code":"TextOverflow","message":"Shorten the single line","details":{"key":KEYS[i],"widthDeficitEmu":dx.max(0),"heightDeficitEmu":dy.max(0),"measured":m}}),
            );
        }
        frames.push(json!({"key":KEYS[i],"rect":[x,y,w,h],"measured":m}));
    }
    Ok(frames)
}

fn apply(request: &Value) -> Value {
    let mut state = request["state"].clone();
    let mut previous = vec![];
    for e in request["edits"].as_array().unwrap() {
        let key = e["key"].as_str().unwrap();
        assert!(KEYS.contains(&key));
        previous.insert(0, json!({"key":key,"text":state[key]}));
        state[key] = e["text"].clone();
    }
    match layout(&state) {
        Err(error) => error,
        Ok(frames) => {
            json!({"ok":true,"value":{"state":state,"changes":request["edits"],"previous":previous},"frames":frames})
        }
    }
}

fn create(state: &Value) -> Vec<u8> {
    let mut ppt = Presentation::from_bytes(include_bytes!("../seed.pptx")).unwrap();
    ppt.add_slide(0).unwrap();
    let mut slide = ppt.slide_mut(0).unwrap();
    for f in layout(state).unwrap() {
        let key = f["key"].as_str().unwrap();
        let r = |i: usize| Emu(f["rect"][i].as_i64().unwrap());
        let mut shape = slide.add_textbox(r(0), r(1), r(2), r(3)).unwrap();
        shape.set_name(key).unwrap();
        shape.set_text(state[key].as_str().unwrap()).unwrap();
        let mut frame = shape.text_frame().unwrap();
        let pad = Some(Emu(8 * EMU));
        frame.set_insets(pad, pad, pad, pad).unwrap();
        frame.set_word_wrap(Some(false));
        frame.set_autofit_mode(Some(AutofitMode::None));
        let mut props = CT_TextCharacterProperties::default();
        props.font_size = Some((f["measured"]["pt"].as_i64().unwrap() * 100) as i32);
        props.latin = Some(TextFont::new("Roboto").unwrap());
        frame
            .paragraph_mut(0)
            .unwrap()
            .run_mut(0)
            .unwrap()
            .set_properties(props);
    }
    ppt.to_bytes().unwrap()
}

fn read(ppt: &Presentation) -> Value {
    let mut state = json!({});
    assert_eq!(ppt.len(), 1);
    for shape in ppt.slide(0).unwrap().shapes() {
        let key = shape.non_visual_name().unwrap();
        assert!(state.get(&key).is_none());
        state[key] = json!(shape.text().unwrap());
    }
    state
}

pub fn run(op: u32, args: &[u8], package: &[u8]) -> Vec<u8> {
    let mut req: Value = serde_json::from_slice(args).unwrap();
    match op {
        0 => apply(&req).to_string().into_bytes(),
        1 => create(&req["state"]),
        2 => {
            let mut ppt = Presentation::from_bytes(package).unwrap();
            req["state"] = read(&ppt);
            let outcome = apply(&req);
            if outcome["ok"] != true {
                return outcome.to_string().into_bytes();
            }
            for edit in req["edits"].as_array().unwrap() {
                let key = edit["key"].as_str().unwrap();
                let index = ppt
                    .slide(0)
                    .unwrap()
                    .shapes()
                    .position(|s| s.non_visual_name().as_deref() == Some(key))
                    .unwrap();
                ppt.slide_mut(0)
                    .unwrap()
                    .shape_mut(index)
                    .unwrap()
                    .text_frame()
                    .unwrap()
                    .paragraph_mut(0)
                    .unwrap()
                    .run_mut(0)
                    .unwrap()
                    .try_set_text(edit["text"].as_str().unwrap())
                    .unwrap();
            }
            let edited = ppt.to_bytes().unwrap();
            assert_eq!(
                read(&Presentation::from_bytes(&edited).unwrap()),
                outcome["value"]["state"]
            );
            edited
        }
        _ => read(&Presentation::from_bytes(package).unwrap())
            .to_string()
            .into_bytes(),
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    static mut BUFFER: [u8; 65536] = [0; 65536];
    #[no_mangle]
    pub extern "C" fn buffer() -> *mut u8 {
        (&raw mut BUFFER).cast()
    }
    #[no_mangle]
    pub extern "C" fn batch(op: u32, n: usize, m: usize) -> usize {
        assert!(n <= 65536 && m <= 65536 - n);
        let io = unsafe { &mut *(&raw mut BUFFER) };
        let out = super::run(op, &io[..n], &io[n..n + m]);
        io[..out.len()].copy_from_slice(&out);
        out.len()
    }
}
