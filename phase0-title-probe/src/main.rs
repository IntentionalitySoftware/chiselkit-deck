use deck_probe::run;
use serde_json::{json, Value};
use std::fs;
fn main() {
    let f: Value = serde_json::from_slice(include_bytes!("../fixture.json")).unwrap();
    for (name, edits) in [
        ("base", json!([])),
        ("good", f["edits"].clone()),
        ("bad", f["reject"].clone()),
    ] {
        let args = json!({"state":f["state"],"edits":edits,"inputs":f["inputs"]}).to_string();
        fs::write(format!("native-{name}.json"), run(0, args.as_bytes(), &[])).unwrap();
    }
    let raw = run(1, &fs::read("fixture.json").unwrap(), &[]);
    fs::write("native-base.pptx", &raw).unwrap();
    let edited = run(2, &fs::read("fixture.json").unwrap(), &raw);
    fs::write("native-edited.pptx", edited).unwrap();
}
