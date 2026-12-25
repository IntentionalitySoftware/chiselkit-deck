//! Every accepted character must be measurable, printable and copyable at every size in use.

use chiselkit_deck::text::{face, supported, Block, Misfit, FONT};
use std::collections::BTreeMap;

const SIZES: [i64; 11] = [16, 18, 19, 20, 24, 26, 32, 34, 40, 56, 60];
const WIDE: i64 = 864 * 12700;

#[test]
fn each_character_has_one_glyph_that_means_only_that_character() {
    let mut meaning = BTreeMap::new();
    let mut check = |text: &str| {
        for pt in SIZES {
            // First on its line, where ink may reach left of the origin.
            let block = Block::wrap(&face(), text, pt, true, WIDE);
            let lines = block
                .ok()
                .unwrap()
                .place([0, 0, WIDE, 200 * 12700])
                .unwrap();
            let run = &lines[0].body;
            assert_eq!(run.sources.concat(), text);
            for (glyph, source) in run.glyphs.iter().zip(&run.sources) {
                let known = meaning.entry(glyph.0).or_insert_with(|| source.clone());
                assert_eq!(known, source, "glyph {} has two meanings", glyph.0);
            }
        }
    };
    let characters: Vec<_> = (' '..='\u{ffff}').filter(|&c| supported(c)).collect();
    assert_eq!(characters.len(), 340);
    for c in characters.iter().filter(|c| **c != ' ') {
        check(&c.to_string());
        check(&format!("{c}a{c} 1{c}"));
    }
    for word in [
        "office", "first", "flow", "shuffle", "fjord", "TAVERN", "11/12",
    ] {
        check(word);
    }
}

#[test]
fn the_font_rejects_what_it_cannot_set() {
    assert!(!supported('\u{ad}') && !supported('\u{a0}') && !supported('\u{301}'));
    assert!(!supported('日') && !supported('🚀') && !supported('\n') && !supported('ש'));
    let block = Block::wrap(&face(), "日", 18, false, WIDE);
    assert!(matches!(block, Err(Misfit::Unsupported(r)) if r.code == "UnsupportedText"));
    assert_eq!(FONT.len(), 515_100);
}
