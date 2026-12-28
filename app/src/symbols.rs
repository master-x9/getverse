use std::{collections::HashMap, sync::LazyLock};
use unicode_segmentation::UnicodeSegmentation;

// Each row lists related SF Symbols and emoji separated by |, then the matching words.
const SYMBOLS: &str = include_str!("scenes/symbols.txt");
fn choices(word: &str) -> &'static str {
    static ICONS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
        let mut icons = HashMap::new();
        for row in SYMBOLS.lines() {
            let mut fields = row.split_whitespace();
            if let Some(symbol) = fields.next() {
                icons.extend(fields.map(|word| (word, symbol)));
            }
        }
        icons
    });
    // Preserve combining marks, and recognize possessives and hyphenated phrases.
    for part in word.unicode_words() {
        let lower = part.to_lowercase();
        let stem = lower.split(['\'', '’']).next().unwrap_or_default();
        let singular = stem.strip_suffix('s').filter(|s| s.len() >= 3);
        if let Some(name) = ICONS.get(stem).or_else(|| ICONS.get(singular?)) {
            return name;
        }
    }
    ""
}

// Some SF Symbols arrived after Monterey. Look up an emoji only on a native cache miss.
#[cfg(target_os = "macos")]
pub fn fallback(name: &str) -> Option<&'static str> {
    SYMBOLS.lines().find_map(|row| {
        let mut group = row.split_whitespace().next()?.split('|');
        if group.clone().any(|item| item == name) {
            group.find(|item| !item.is_ascii())
        } else {
            None
        }
    })
}

// Choose once in song order. Seeking, changing styles and repainting reuse the same marks.
#[derive(Default)]
pub struct Selector {
    last: HashMap<&'static str, usize>,
    previous: &'static str,
    index: usize,
    emoji_run: usize,
}

impl Selector {
    pub fn line(&mut self, words: &[String]) -> Vec<&'static str> {
        let seed = eframe::egui::Id::new(words);
        words
            .iter()
            .map(|word| {
                let group = choices(word);
                if group.is_empty() {
                    return "";
                }
                self.index += 1;
                // Prefer unseen artwork, then reshuffle outside the four most recent marks.
                let cutoff = self.index.saturating_sub(5);
                let mark = group
                    .split('|')
                    .min_by_key(|&name| {
                        let last = self.last.get(name).copied().unwrap_or(0);
                        let silhouette = name.split('.').next().unwrap();
                        (
                            last.saturating_sub(cutoff),
                            last != 0,
                            silhouette == self.previous,
                            self.emoji_run >= 2 && !name.is_ascii(),
                            seed.with((self.index, name)).value(),
                        )
                    })
                    .unwrap();
                self.last.insert(mark, self.index);
                self.previous = mark.split('.').next().unwrap();
                self.emoji_run = if mark.is_ascii() {
                    0
                } else {
                    self.emoji_run + 1
                };
                mark
            })
            .collect()
    }
}

#[test]
fn lyric_word_matching() {
    let primary = |word| choices(word).split('|').next().unwrap();
    assert_eq!(primary("…wait!"), "hourglass");
    assert_eq!(primary("minute"), "clock.fill");
    assert_eq!(primary("पानी।"), "drop.fill");
    assert_eq!(primary("you"), "person.fill");
    assert_eq!(primary("You're"), "person.fill");
    assert_eq!(primary("heart’s"), "heart.fill");
    assert_eq!(primary("…blue-eyed"), primary("blue"));
    assert_eq!(primary("Perfect!"), "sparkles");
    assert_eq!(primary("आँखों"), "eye.fill");
    assert_eq!(primary("ISHQ"), "heart.fill");
    assert_eq!(primary("secrets"), "lock.fill");
    for plain in ["", "the", "and", "a", "is", "as", "…", "❤️"] {
        assert_eq!(primary(plain), "");
    }
}

#[test]
fn repeats_use_distinct_marks_before_recycling() {
    for row in SYMBOLS.lines() {
        let mut fields = row.split_whitespace();
        let group = fields.next().unwrap();
        let variants = group.split('|').count();
        assert!(variants >= 2, "{group}");
        let word = fields.next().unwrap().to_owned();
        let marks = Selector::default().line(&vec![word; variants * 3]);
        let first: std::collections::HashSet<_> = marks[..variants].iter().collect();
        assert_eq!(first.len(), variants, "{group}");
        for (i, mark) in marks.iter().enumerate() {
            let recent = i.saturating_sub(4.min(variants - 1));
            assert!(!marks[recent..i].contains(mark), "{group} {marks:?}");
        }
    }
}

#[test]
fn lyric_symbols_are_unique_and_resolvable() {
    use crate::{ink, *};
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), |ctx| {
        let p = ctx.layer_painter(LayerId::background());
        let mut words = std::collections::HashSet::new();
        let mut seen = std::collections::HashSet::new();
        for row in SYMBOLS.lines() {
            let mut fields = row.split_whitespace();
            let group = fields.next().unwrap();
            let mut variants = std::collections::HashSet::new();
            for name in group.split('|') {
                assert!(!name.is_empty() && variants.insert(name), "{group}");
                if seen.insert(name) {
                    assert!(
                        name.is_ascii() || name.graphemes(true).count() == 1,
                        "{name}"
                    );
                    assert!(ink::symbol(&p, name).aspect > 0., "{name}");
                }
            }
            assert!(fields.clone().next().is_some());
            for word in fields {
                assert!(words.insert(word), "{word}");
                assert_eq!(choices(word), group, "{word}");
            }
        }
    });
}
