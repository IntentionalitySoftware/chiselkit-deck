//! `deck export`, `deck edit` and `deck scene`. Every reply is one JSON object on stdout.

use chiselkit_deck::layout::Scene;
use chiselkit_deck::{apply, measure, pdf, pptx, Batch, Deck, Refusal};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  deck export DECK.json --out DIR              measure a deck, write deck.json, deck.pptx, deck.pdf
  deck edit DECK.json EDITS.json --out DIR     apply edits, write the same files plus undo.json
  deck edit DECK.json EDITS.json --dry-run     report what the edits would do, write nothing
  deck scene DECK.json                         print every measured line and glyph position
Use - to read one JSON input from stdin.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (reply, code) = match run(&args) {
        Ok(value) => (json!({ "ok": true, "value": value }), 0),
        Err(refusal) => {
            let mut reply = json!(refusal);
            reply["ok"] = json!(false);
            (reply, if refusal.code == "Usage" { 2 } else { 1 })
        }
    };
    let text = serde_json::to_string_pretty(&reply).expect("JSON values serialize");
    match writeln!(io::stdout(), "{text}") {
        Ok(()) => ExitCode::from(code),
        Err(_) => ExitCode::from(3),
    }
}

fn run(args: &[String]) -> Result<Value, Refusal> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["export", deck, "--out", dir] => {
            let deck = Deck::parse(&read(deck)?)?;
            let scenes = measure(&deck)?;
            let files = save(Path::new(dir), documents(&deck, &scenes))?;
            Ok(json!({ "digest": deck.digest(), "files": files }))
        }
        ["edit", deck, edits, "--out", dir] => edit(deck, edits, Some(Path::new(dir))),
        ["edit", deck, edits, "--dry-run"] => edit(deck, edits, None),
        ["scene", deck] => {
            let deck = Deck::parse(&read(deck)?)?;
            Ok(json!({ "digest": deck.digest(), "slides": measure(&deck)? }))
        }
        _ => Err(Refusal::new("Usage", USAGE, json!({}))),
    }
}

fn edit(deck: &str, edits: &str, out: Option<&Path>) -> Result<Value, Refusal> {
    let deck = Deck::parse(&read(deck)?)?;
    let done = apply(&deck, &Batch::parse(&read(edits)?)?)?;
    let files = match out {
        Some(dir) => {
            let mut files = documents(&done.deck, &done.scenes);
            files.push(("undo.json", pretty(&json!(done.undo))));
            save(dir, files)?
        }
        None => vec![],
    };
    Ok(json!({
        "digest": { "before": deck.digest(), "after": done.undo.base },
        "changes": done.changes,
        "undo": done.undo,
        "files": files,
    }))
}

type Files = Vec<(&'static str, Vec<u8>)>;

fn documents(deck: &Deck, scenes: &[Scene]) -> Files {
    vec![
        ("deck.pptx", pptx::write(scenes)),
        ("deck.pdf", pdf::write(scenes)),
        ("deck.json", pretty(deck)),
    ]
}

fn pretty(value: &impl serde::Serialize) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(value).expect("JSON values serialize");
    bytes.push(b'\n');
    bytes
}

fn file_error(path: &Path, error: io::Error) -> Refusal {
    let details = json!({ "path": path.display().to_string() });
    Refusal::new("FileError", format!("{}: {error}", path.display()), details)
}

fn read(path: &str) -> Result<Vec<u8>, Refusal> {
    let limit = chiselkit_deck::MAX_INPUT_BYTES as u64 + 1;
    let mut bytes = vec![];
    let result = if path == "-" {
        io::stdin().take(limit).read_to_end(&mut bytes)
    } else {
        File::open(path).and_then(|f| f.take(limit).read_to_end(&mut bytes))
    };
    result.map_err(|e| file_error(Path::new(path), e))?;
    Ok(bytes)
}

/// Replaces the files in `dir` as a set. Everything is written beside its target first, and a
/// failed replacement puts the earlier files back.
fn save(dir: &Path, files: Files) -> Result<Vec<String>, Refusal> {
    fs::create_dir_all(dir).map_err(|e| file_error(dir, e))?;
    let mut staged = vec![];
    let result = files
        .iter()
        .try_for_each(|(name, bytes)| {
            let target = dir.join(name);
            if target.is_dir() {
                return Err(file_error(&target, io::ErrorKind::IsADirectory.into()));
            }
            let new = beside(&target, "new");
            staged.push(target);
            let written = File::create(&new).and_then(|mut f| {
                f.write_all(bytes)?;
                f.sync_all()
            });
            written.map_err(|e| file_error(&new, e))
        })
        .and_then(|()| replace(&staged));
    for target in &staged {
        let _ = fs::remove_file(beside(target, "new"));
        if result.is_ok() {
            let _ = fs::remove_file(beside(target, "old"));
        }
    }
    result?;
    Ok(staged.iter().map(|p| p.display().to_string()).collect())
}

fn beside(target: &Path, suffix: &str) -> PathBuf {
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    target.with_file_name(format!(".{name}.{}.{suffix}", std::process::id()))
}

fn replace(targets: &[PathBuf]) -> Result<(), Refusal> {
    for (i, target) in targets.iter().enumerate() {
        let old = beside(target, "old");
        let moved = match fs::rename(target, &old) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
        if let Err(error) = moved.and_then(|()| fs::rename(beside(target, "new"), target)) {
            for done in &targets[..i] {
                let _ = fs::remove_file(done);
            }
            for target in &targets[..=i] {
                let _ = fs::rename(beside(target, "old"), target);
            }
            return Err(file_error(target, error));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_replacement_restores_every_earlier_file() {
        let dir = std::env::temp_dir().join(format!("deck-replace-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let targets: Vec<_> = ["a", "b", "c"].map(|n| dir.join(n)).into();
        for target in &targets {
            fs::write(target, "good").unwrap();
        }
        // The third staged file is missing, so the last step fails after two succeed.
        for target in &targets[..2] {
            fs::write(beside(target, "new"), "next").unwrap();
        }
        assert_eq!(replace(&targets).unwrap_err().code, "FileError");
        for target in &targets {
            assert_eq!(fs::read_to_string(target).unwrap(), "good");
        }
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
        fs::remove_dir_all(&dir).unwrap();
    }
}
