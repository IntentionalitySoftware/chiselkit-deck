//! The `review-1` style must reproduce what Phase 1 measured and what Phase 2 wrote. The PDF
//! half of the Phase 2 comparison is in `src/pdf.rs`.

use chiselkit_deck::{apply, measure, pptx, Batch, Deck};
use serde_json::{json, Map, Value};
use std::fs;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

fn load(path: &str) -> Value {
    serde_json::from_slice(&fs::read(format!("{ROOT}/{path}")).unwrap()).unwrap()
}

/// A recorded one-slide draft as a deck. Its slide id is the layout name.
fn deck(states: &[&Value]) -> Deck {
    let slides: Vec<_> = states
        .iter()
        .map(|s| json!({ "id": s["layout"], "layout": s["layout"], "text": s["text"] }))
        .collect();
    let deck = json!({ "profile": "review-1", "slides": slides });
    Deck::parse(deck.to_string().as_bytes()).unwrap()
}

fn batch(state: &Value, edits: &Value) -> Batch {
    let mut edits = edits.clone();
    for edit in edits.as_array_mut().unwrap() {
        edit["slide"] = state["layout"].clone();
    }
    Batch::parse(json!({ "edits": edits }).to_string().as_bytes()).unwrap()
}

/// Our scene in the shape Phase 1 recorded: slot key to rect, size and lines.
fn recorded_shape(scene: &chiselkit_deck::layout::Scene) -> Value {
    let frames = scene.frames.iter().map(|f| {
        let frame = json!({ "rect": f.rect, "pt": f.pt, "lines": f.lines });
        (f.key.to_owned(), frame)
    });
    Value::Object(frames.collect::<Map<_, _>>())
}

#[test]
fn review_style_matches_every_phase_1_reply() {
    let cases = load("phase1-layout-replay/fixtures.json");
    let trace = load("phase1-layout-replay/trace.json");
    let mut replies = 0;
    for (case, steps) in cases["cases"]
        .as_array()
        .unwrap()
        .iter()
        .zip(trace.as_array().unwrap())
    {
        let mut state = case["state"].clone();
        for step in steps.as_array().unwrap() {
            let out = &step["out"];
            let done = apply(&deck(&[&state]), &batch(&state, &step["edits"]));
            if out["ok"] == false {
                let refusal = done.unwrap_err();
                assert_eq!(out["code"], refusal.code);
                for (field, value) in out["details"].as_object().unwrap() {
                    assert_eq!(&refusal.details[field], value, "{field}");
                }
            } else {
                let done = done.unwrap();
                assert_eq!(recorded_shape(&done.scenes[0]), out["scene"]);
                assert_eq!(
                    json!(done.deck.slides[0].text),
                    out["value"]["state"]["text"]
                );
                let mut changes: Vec<_> = done.changes.iter().map(|c| (c.key, c.direct)).collect();
                changes.sort();
                let recorded = out["value"]["changes"].as_array().unwrap().iter();
                let recorded: Vec<_> = recorded
                    .map(|c| (c["key"].as_str().unwrap(), c["direct"].as_bool().unwrap()))
                    .collect();
                assert_eq!(changes, recorded);
                if ["commit", "undo"].contains(&step["name"].as_str().unwrap()) {
                    state = out["value"]["state"].clone();
                }
            }
            replies += 1;
        }
    }
    assert_eq!(replies, 16);
}

#[test]
fn review_style_matches_the_phase_2_packages_byte_for_byte() {
    let trace = load("phase1-layout-replay/trace.json");
    for (name, step) in [("before", 0), ("edited", 2)] {
        let states = [0, 1].map(|case| &trace[case][step]["out"]["value"]["state"]);
        let bytes = pptx::write(&measure(&deck(&states)).unwrap());
        let recorded = fs::read(format!("{ROOT}/phase2-export-verification/out/{name}.pptx"));
        assert!(bytes == recorded.unwrap(), "{name}.pptx differs");
    }
}
