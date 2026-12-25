//! The README's weekly update, run through the real program on files it has never seen.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("deck-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn join(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_owned()
    }
    fn write(&self, name: &str, value: &Value) -> String {
        fs::write(self.join(name), value.to_string()).unwrap();
        self.join(name)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn deck(args: &[&str]) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_deck"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let reply: Value = serde_json::from_slice(&out.stdout).unwrap();
    let code = out.status.code().unwrap();
    assert_eq!(reply["ok"], code == 0);
    (code, reply)
}

fn ok(args: &[&str]) -> Value {
    let (code, reply) = deck(args);
    assert_eq!(code, 0, "{reply:#}");
    reply["value"].clone()
}

fn refused(args: &[&str], expected: &str) -> Value {
    let (code, reply) = deck(args);
    assert_eq!(reply["code"], expected, "{reply:#}");
    assert_eq!(code, if expected == "Usage" { 2 } else { 1 });
    reply
}

fn example(name: &str) -> String {
    format!("{}/examples/weekly/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// Every file in a folder, including any that were left behind by accident.
fn files(dir: &str) -> BTreeMap<String, Vec<u8>> {
    let entries = fs::read_dir(dir).unwrap().map(|e| e.unwrap());
    entries
        .map(|e| {
            (
                e.file_name().into_string().unwrap(),
                fs::read(e.path()).unwrap(),
            )
        })
        .collect()
}

fn last_week() -> Value {
    serde_json::from_slice(&fs::read(example("last-week.json")).unwrap()).unwrap()
}

#[test]
fn weekly_update_lands_refuses_and_undoes_in_place() {
    let tmp = Dir::new("weekly");
    let out = tmp.join("deck");
    let source = format!("{out}/deck.json");
    ok(&["export", &example("last-week.json"), "--out", &out]);
    let original = files(&out);
    assert_eq!(
        original.keys().collect::<Vec<_>>(),
        ["deck.json", "deck.pdf", "deck.pptx"]
    );

    let preview = ok(&["edit", &source, &example("this-week.json"), "--dry-run"]);
    assert_eq!(files(&out), original);
    let done = ok(&["edit", &source, &example("this-week.json"), "--out", &out]);
    assert_eq!(done["changes"], preview["changes"]);
    let updated = files(&out);
    assert!(["deck.json", "deck.pdf", "deck.pptx"]
        .iter()
        .all(|f| updated[*f] != original[*f]));

    let change = |slide: &str, key: &str| {
        let changes = done["changes"].as_array().unwrap().iter();
        changes
            .clone()
            .find(|c| c["slide"] == slide && c["key"] == key)
            .cloned()
    };
    let top = |c: &Value, side: &str| c[side]["rect"][1].as_i64().unwrap();
    let summary = change("sales", "sales/summary").unwrap();
    assert_eq!(summary["before"]["lines"].as_array().unwrap().len(), 1);
    assert_eq!(summary["after"]["lines"].as_array().unwrap().len(), 2);
    let label = change("sales", "pipeline/label").unwrap();
    assert_eq!(label["direct"], false);
    assert_eq!(top(&label, "after") - top(&label, "before"), 336_550);
    let second = change("onboarding", "pilot/second").unwrap();
    assert_eq!(second["direct"], false);
    assert!(top(&second, "after") > top(&second, "before"));
    assert_eq!(change("onboarding", "national/first"), None);
    assert_eq!(change("onboarding", "launch/title"), None);

    let refusal = refused(
        &["edit", &source, &example("too-long.json"), "--out", &out],
        "TextOverflow",
    );
    let details = &refusal["details"];
    assert_eq!(
        (&details["slide"], &details["key"]),
        (&json!("sales"), &json!("sales/summary"))
    );
    let emu = |k: &str| details[k].as_i64().unwrap();
    assert_eq!(
        emu("requiredEmu") - emu("availableEmu"),
        emu("shortfallEmu")
    );
    assert_eq!(files(&out), updated);

    ok(&["edit", &source, &format!("{out}/undo.json"), "--out", &out]);
    let mut restored = files(&out);
    let redo = restored.remove("undo.json").unwrap();
    assert_eq!(restored, original);
    fs::write(tmp.join("redo.json"), redo).unwrap();
    ok(&["edit", &source, &tmp.join("redo.json"), "--out", &out]);
    assert_eq!(files(&out), updated);
}

#[test]
fn a_stale_undo_is_refused() {
    let tmp = Dir::new("stale");
    let out = tmp.join("deck");
    ok(&[
        "edit",
        &example("last-week.json"),
        &example("this-week.json"),
        "--out",
        &out,
    ]);
    let undo = format!("{out}/undo.json");
    let reply = refused(
        &["edit", &example("last-week.json"), &undo, "--out", &out],
        "Conflict",
    );
    assert_ne!(reply["details"]["base"], reply["details"]["current"]);
}

#[test]
fn any_number_of_slides_and_glyphs_is_exported() {
    let tmp = Dir::new("many");
    let mut deck = last_week();
    let slide = deck["slides"][0].clone();
    let alphabet: Vec<char> = ('!'..='ž')
        .filter(|&c| chiselkit_deck::text::supported(c))
        .collect();
    for (n, letters) in alphabet.chunks(20).enumerate() {
        let mut slide = slide.clone();
        slide["id"] = json!(format!("extra {n}"));
        slide["text"]["revenue/won"] = json!(letters.iter().collect::<String>());
        deck["slides"].as_array_mut().unwrap().push(slide);
    }
    let out = tmp.join("out");
    ok(&["export", &tmp.write("deck.json", &deck), "--out", &out]);
    let pptx = fs::read(format!("{out}/deck.pptx")).unwrap();
    let count = deck["slides"].as_array().unwrap().len();
    let last = format!("ppt/slides/slide{count}.xml");
    assert!(pptx.windows(last.len()).any(|w| w == last.as_bytes()));
}

#[test]
fn unusable_decks_get_a_reason_and_write_nothing() {
    let tmp = Dir::new("decks");
    let out = tmp.join("out");
    let check = |change: &dyn Fn(&mut Value), code: &str| {
        let mut deck = last_week();
        change(&mut deck);
        let reply = refused(
            &["export", &tmp.write("deck.json", &deck), "--out", &out],
            code,
        );
        assert!(!Path::new(&out).exists());
        reply
    };
    check(&|d| d["profile"] = json!("fancy"), "InvalidInput");
    check(&|d| d["theme"] = json!("dark"), "InvalidInput");
    check(
        &|d| d["slides"][0]["layout"] = json!("agenda"),
        "InvalidInput",
    );
    check(&|d| d["slides"] = json!([]), "SlideCount");
    check(&|d| d["slides"][1]["id"] = json!("sales"), "InvalidSlideId");
    check(
        &|d| d["slides"][0]["text"]["revenue/note"] = json!("x"),
        "UnknownKey",
    );
    check(
        &|d| {
            d["slides"][0]["text"]
                .as_object_mut()
                .unwrap()
                .remove("revenue/won");
        },
        "MissingKey",
    );
    let title = |text: &'static str| {
        move |d: &mut Value| d["slides"][0]["text"]["sales/title"] = json!(text)
    };
    for text in [
        "",
        " Weekly",
        "Weekly  sales",
        "Weekly\nsales",
        "週報",
        "Launch 🚀",
        "Cafe\u{301}",
    ] {
        check(&title(text), "UnsupportedText");
    }
    let reply = check(&title("Weekly\u{a0}sales"), "UnsupportedText");
    assert_eq!(reply["details"]["character"], "U+00A0");
    let reply = check(
        &|d| {
            d["slides"][0]["text"]["revenue/next"] =
                json!("See Harbor_Freightways_Signed_Order_Form_And_Amendments_Final.pdf")
        },
        "TextOverflow",
    );
    assert_eq!(reply["details"]["axis"], "width");
    assert_eq!(
        reply["details"]["word"],
        "Harbor_Freightways_Signed_Order_Form_And_Amendments_Final.pdf"
    );

    fs::write(tmp.join("broken.json"), "{\"slides\": [").unwrap();
    let reply = refused(
        &["export", &tmp.join("broken.json"), "--out", &out],
        "InvalidInput",
    );
    assert_eq!(reply["details"]["line"], 1);
    fs::write(tmp.join("huge.json"), vec![b' '; 1024 * 1024 + 1]).unwrap();
    refused(
        &["export", &tmp.join("huge.json"), "--out", &out],
        "InputTooLarge",
    );
    refused(
        &["export", &tmp.join("missing.json"), "--out", &out],
        "FileError",
    );
    refused(&["export"], "Usage");
    assert!(!Path::new(&out).exists());
}

#[test]
fn unusable_edits_get_a_reason_and_change_nothing() {
    let tmp = Dir::new("edits");
    let out = tmp.join("out");
    ok(&["export", &example("last-week.json"), "--out", &out]);
    let good = files(&out);
    let edit =
        |slide: &str, key: &str, text: &str| json!({ "slide": slide, "key": key, "text": text });
    let fine = edit("sales", "revenue/value", "$9.9M");
    for (bad, code) in [
        (edit("finance", "revenue/value", "$1M"), "UnknownSlide"),
        (edit("sales", "pilot/first", "Hello"), "UnknownKey"),
        (edit("sales", "revenue/value", "$1M"), "DuplicateEdit"),
        (edit("sales", "sales/title", ""), "UnsupportedText"),
        (
            json!({ "slide": "sales", "key": "sales/title" }),
            "InvalidInput",
        ),
    ] {
        let edits = tmp.write("edits.json", &json!({ "edits": [fine, bad] }));
        refused(
            &["edit", &format!("{out}/deck.json"), &edits, "--out", &out],
            code,
        );
        assert_eq!(files(&out), good, "{code}");
    }
}

#[test]
fn a_blocked_output_file_leaves_the_others_alone() {
    let tmp = Dir::new("blocked");
    let out = tmp.join("out");
    ok(&["export", &example("last-week.json"), "--out", &out]);
    fs::create_dir(format!("{out}/undo.json")).unwrap();
    let read =
        || ["deck.json", "deck.pdf", "deck.pptx"].map(|f| fs::read(format!("{out}/{f}")).unwrap());
    let good = read();
    refused(
        &[
            "edit",
            &example("last-week.json"),
            &example("this-week.json"),
            "--out",
            &out,
        ],
        "FileError",
    );
    assert_eq!(read(), good);
    assert_eq!(fs::read_dir(&out).unwrap().count(), 4);
}

#[test]
fn large_text_may_start_with_a_letter_that_leans_left() {
    // At 32 pt and up, "j" reaches more than 1 pt left of its origin. Phase 1 refused it.
    let tmp = Dir::new("lean");
    let edits =
        json!({ "edits": [{ "slide": "sales", "key": "revenue/value", "text": "just 4" }] });
    let edits = tmp.write("edits.json", &edits);
    ok(&["edit", &example("last-week.json"), &edits, "--dry-run"]);
}
