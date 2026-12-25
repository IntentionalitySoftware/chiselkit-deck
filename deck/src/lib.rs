//! Measured slide edits: text is shaped and placed first, and only a deck that fits is written
//! as editable PPTX and selectable PDF.
//!
//! [`Deck::parse`] and [`Batch::parse`] validate JSON, [`measure`] places a deck, [`apply`] places
//! an edited deck and reports what changed, and [`pptx::write`] and [`pdf::write`] turn the
//! resulting scenes into file bytes. Nothing in the library touches the file system.

pub mod layout;
pub mod pdf;
pub mod pptx;
pub mod text;

/// Compiles the example in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

use layout::{Layout, Profile, Scene};
use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

/// English Metric Units per point.
pub const EMU: i64 = 12700;
pub const MAX_SLIDES: usize = 50;
pub const MAX_INPUT_BYTES: usize = 1024 * 1024;

/// A typed "no". Nothing has changed when one of these is returned.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Refusal {
    pub code: &'static str,
    pub message: String,
    pub details: Value,
}

impl Refusal {
    pub fn new(code: &'static str, message: impl Into<String>, details: Value) -> Self {
        Self {
            code,
            message: message.into(),
            details,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deck {
    pub profile: Profile,
    pub slides: Vec<Slide>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slide {
    pub id: String,
    pub layout: Layout,
    pub text: BTreeMap<String, String>,
}

/// Writes `text` in reading order so that saved decks are easy to read.
impl Serialize for Slide {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        struct Text<'a>(&'a Slide);
        impl Serialize for Text<'_> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_map(self.0.layout.keys().map(|k| (k, self.0.text.get(k))))
            }
        }
        let mut map = s.serialize_map(Some(3))?;
        map.serialize_entry("id", &self.id)?;
        map.serialize_entry("layout", &self.layout)?;
        map.serialize_entry("text", &Text(self))?;
        map.end()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub slide: String,
    pub key: String,
    pub text: String,
}

/// Edits that land together or not at all.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    /// Digest of the deck these edits were written for. If given, any other deck is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    pub edits: Vec<Edit>,
}

fn parse<'a, T: Deserialize<'a>>(json: &'a [u8], what: &str) -> Result<T, Refusal> {
    if json.len() > MAX_INPUT_BYTES {
        return Err(Refusal::new(
            "InputTooLarge",
            format!("The {what} JSON is larger than {MAX_INPUT_BYTES} bytes"),
            json!({ "bytes": json.len(), "limit": MAX_INPUT_BYTES }),
        ));
    }
    serde_json::from_slice(json).map_err(|e| {
        Refusal::new(
            "InvalidInput",
            format!("The {what} JSON is not valid: {e}"),
            json!({ "line": e.line(), "column": e.column() }),
        )
    })
}

impl Batch {
    pub fn parse(json: &[u8]) -> Result<Self, Refusal> {
        parse(json, "edits")
    }
}

impl Deck {
    pub fn parse(json: &[u8]) -> Result<Self, Refusal> {
        parse(json, "deck")
    }

    fn validate(&self) -> Result<(), Refusal> {
        if self.slides.is_empty() || self.slides.len() > MAX_SLIDES {
            return Err(Refusal::new(
                "SlideCount",
                format!("A deck needs 1 to {MAX_SLIDES} slides"),
                json!({ "slides": self.slides.len(), "limit": MAX_SLIDES }),
            ));
        }
        let mut ids = HashSet::new();
        for slide in &self.slides {
            let at = |key: &str| json!({ "slide": slide.id, "key": key });
            if slide.id.is_empty() || !ids.insert(&slide.id) {
                return Err(Refusal::new(
                    "InvalidSlideId",
                    "Every slide needs its own non-empty id",
                    json!({ "slide": slide.id }),
                ));
            }
            for key in slide.layout.keys() {
                let text = slide.text.get(key);
                let text = text
                    .ok_or_else(|| Refusal::new("MissingKey", "This slot has no text", at(key)))?;
                check_text(text, at(key))?;
            }
            if let Some(key) = slide
                .text
                .keys()
                .find(|k| !slide.layout.keys().any(|l| l == *k))
            {
                return Err(unknown_key(slide, key));
            }
        }
        Ok(())
    }

    /// SHA-256 of the deck as compact JSON with sorted keys.
    pub fn digest(&self) -> String {
        let canonical = json!(self).to_string();
        let hash = Sha256::digest(canonical.as_bytes());
        hash.iter().map(|b| format!("{b:02x}")).collect()
    }
}

fn unknown_key(slide: &Slide, key: &str) -> Refusal {
    let keys: Vec<_> = slide.layout.keys().collect();
    Refusal::new(
        "UnknownKey",
        "This layout has no such slot",
        json!({ "slide": slide.id, "key": key, "keys": keys }),
    )
}

fn check_text(text: &str, mut details: Value) -> Result<(), Refusal> {
    if let Some(c) = text.chars().find(|&c| !text::supported(c)) {
        let code = format!("U+{:04X}", c as u32);
        details["character"] = json!(code);
        return Err(Refusal::new(
            "UnsupportedText",
            format!("{code} is outside the supported Latin characters"),
            details,
        ));
    }
    if text.split(' ').any(str::is_empty) {
        return Err(Refusal::new(
            "UnsupportedText",
            "Text must be non-empty words separated by single spaces",
            details,
        ));
    }
    Ok(())
}

/// Places every slide, or refuses with the first one that does not fit.
pub fn measure(deck: &Deck) -> Result<Vec<Scene>, Refusal> {
    deck.validate()?;
    let face = text::face();
    let slides = deck.slides.iter();
    slides
        .map(|slide| layout::place(&face, deck.profile, slide, None))
        .collect()
}

/// Where a slot sits and how its text breaks.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Placement {
    pub rect: text::Rect,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Change {
    pub slide: String,
    pub key: &'static str,
    /// True if the text was edited, false if the slot only moved.
    pub direct: bool,
    pub before: Placement,
    pub after: Placement,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    pub deck: Deck,
    pub scenes: Vec<Scene>,
    pub changes: Vec<Change>,
    /// Edits that restore the original deck, tied to the edited deck's digest.
    pub undo: Batch,
}

/// Applies a batch to a deck that fits. Either every edit lands or the refusal says why not.
pub fn apply(deck: &Deck, batch: &Batch) -> Result<Applied, Refusal> {
    let before = measure(deck).map_err(|mut refusal| {
        refusal.message = format!("The deck itself, before any edit: {}", refusal.message);
        refusal
    })?;
    let digest = deck.digest();
    if let Some(base) = batch.base.as_ref().filter(|b| **b != digest) {
        return Err(Refusal::new(
            "Conflict",
            "These edits were written for a different version of the deck",
            json!({ "base": base, "current": digest }),
        ));
    }
    let mut next = deck.clone();
    let mut undo = vec![];
    let mut seen = HashSet::new();
    for edit in &batch.edits {
        let at = json!({ "slide": edit.slide, "key": edit.key });
        let ids: Vec<_> = deck.slides.iter().map(|s| &s.id).collect();
        let slide = next.slides.iter_mut().find(|s| s.id == edit.slide);
        let slide = slide.ok_or_else(|| {
            let details = json!({ "slide": edit.slide, "slides": ids });
            Refusal::new("UnknownSlide", "The deck has no such slide", details)
        })?;
        if !slide.text.contains_key(&edit.key) {
            return Err(unknown_key(slide, &edit.key));
        }
        if !seen.insert((&edit.slide, &edit.key)) {
            let message = "The batch edits this slot more than once";
            return Err(Refusal::new("DuplicateEdit", message, at));
        }
        check_text(&edit.text, at)?;
        let old = slide.text.insert(edit.key.clone(), edit.text.clone());
        if let Some(text) = old.filter(|old| *old != edit.text) {
            undo.push(Edit {
                text,
                ..edit.clone()
            });
        }
    }
    let face = text::face();
    let pairs = next.slides.iter().zip(&before);
    let scenes: Vec<Scene> = pairs
        .map(|(slide, old)| layout::place(&face, deck.profile, slide, Some(old)))
        .collect::<Result<_, _>>()?;
    let mut changes = vec![];
    for (old, new) in before.iter().zip(&scenes) {
        for (a, b) in old.frames.iter().zip(&new.frames).filter(|(a, b)| a != b) {
            changes.push(Change {
                slide: new.id.clone(),
                key: b.key,
                direct: undo.iter().any(|e| e.slide == new.id && e.key == b.key),
                before: placement(a),
                after: placement(b),
            });
        }
    }
    let base = Some(next.digest());
    Ok(Applied {
        deck: next,
        scenes,
        changes,
        undo: Batch { base, edits: undo },
    })
}

fn placement(frame: &layout::Frame) -> Placement {
    Placement {
        rect: frame.rect,
        lines: frame.lines.iter().map(|l| l.body.text.clone()).collect(),
    }
}
