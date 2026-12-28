use std::{collections::HashMap, sync::LazyLock};

pub fn supported(text: &str) -> bool {
    // Urdu-specific letters distinguish this from most Arabic and Persian text.
    text.contains(['ٹ', 'ڈ', 'ڑ', 'ں', 'ھ', 'ہ', 'ے', 'ۓ']) || text.contains(indic)
}

pub fn latin(text: &str) -> bool {
    text.contains(|c: char| c.is_ascii_alphabetic())
        && !text.contains(|c: char| {
            c.is_alphabetic() && !matches!(c, 'A'..='Z' | 'a'..='z' | 'À'..='ɏ' | 'Ḁ'..='ỿ')
        })
}

fn indic(c: char) -> bool {
    matches!(c, 'ँ'..='ॣ' | 'ॱ'..='ॿ' | 'ਁ'..='ੵ')
}

fn urdu(c: char) -> bool {
    matches!(c, 'ء'..='غ' | 'ـ'..='ٟ' | 'ٱ'..='ۓ')
}

// Limit conversion to the script runs so English, punctuation and LRC marks survive.
pub fn line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(|c| indic(c) || urdu(c)) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let is_indic = rest.starts_with(indic);
        let script = if is_indic { indic } else { urdu };
        let end = rest.find(|c| !script(c)).unwrap_or(rest.len());
        let word = &rest[..end];
        if is_indic {
            indic_word(word, &mut out);
        } else {
            urdu_word(word, &mut out);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn indic_word(word: &str, out: &mut String) {
    let common = match word {
        "ज़िंदगी" | "ज़िंदगी" | "जिंदगी" => "zindagi",
        "मैं" | "ਮੈਂ" => "main",
        "में" => "mein",
        "हूँ" | "हूं" => "hoon",
        "हैं" => "hain",
        "नहीं" | "नही" | "ਨਹੀਂ" => "nahi",
        "यह" => "yeh",
        "वह" => "woh",
        "एक" | "ਇੱਕ" => "ek",
        "और" => "aur",
        "भी" => "bhi",
        "क्यों" => "kyun",
        "क्या" => "kya",
        "मुझे" => "mujhe",
        "प्यार" | "ਪਿਆਰ" => "pyaar",
        "मैंने" => "maine",
        "तुम्हें" => "tumhein",
        "हमें" => "humein",
        "ਨੂੰ" => "nu",
        "ਮੈਨੂੰ" => "mainu",
        "ਤੈਨੂੰ" => "tainu",
        "ਤੂੰ" => "tu",
        "ਹਾਂ" => "haan",
        "ਵਿੱਚ" => "vich",
        "ਤੁਸੀਂ" => "tusi",
        "ਹੈ" => "hai",
        "ਉਹ" => "oh",
        _ => "",
    };
    if !common.is_empty() {
        out.push_str(common);
        return;
    }
    // The consonants in Devanagari and Gurmukhi share the same block offsets.
    const CONSONANTS: [&str; 37] = [
        "k", "kh", "g", "gh", "ng", "ch", "chh", "j", "jh", "ny", "t", "th", "d", "dh", "n", "t",
        "th", "d", "dh", "n", "n", "p", "ph", "b", "bh", "m", "y", "r", "r", "l", "l", "l", "v",
        "sh", "sh", "s", "h",
    ];
    let mut chars = word.chars().peekable();
    let mut double = false;
    let mut vowel = false;
    while let Some(c) = chars.next() {
        let mut next = chars.peek().copied();
        let offset = c as usize % 128;
        if (0x15..=0x39).contains(&offset) || matches!(c, 'क़'..='य़' | 'ਖ਼' | 'ਗ਼' | 'ਜ਼' | 'ੜ' | 'ਫ਼')
        {
            let mut letter = match c {
                'क़' => "q",
                'ख़' | 'ਖ਼' => "kh",
                'ग़' | 'ਗ਼' => "gh",
                'ज़' | 'ਜ਼' => "z",
                'ड़' | 'ੜ' => "r",
                'ढ़' => "rh",
                'फ़' | 'ਫ਼' => "f",
                'य़' => "y",
                _ => CONSONANTS[offset - 0x15],
            };
            if matches!(next, Some('़' | '਼')) {
                chars.next();
                next = chars.peek().copied();
                letter = match c {
                    'ਕ' | 'क' => "q",
                    'ਸ' => "sh",
                    'ग' | 'ਗ' => "gh",
                    'ज' | 'ਜ' => "z",
                    'ड' => "r",
                    'ढ' => "rh",
                    'फ' | 'ਫ' => "f",
                    _ => letter,
                };
            }
            if double {
                out.push(letter.as_bytes()[0] as char);
                double = false;
            }
            out.push_str(letter);
            // Drop the final implicit vowel and the weak vowel before a final syllable.
            if let Some(n) = next {
                let consonant = (0x15..=0x39).contains(&(n as usize % 128));
                let weak = vowel
                    && chars
                        .clone()
                        .nth(1)
                        .is_some_and(|v| matches!(v,'ा'..='ौ'|'ਾ'..='ੌ'));
                if (consonant && !weak) || matches!(n, 'ं' | 'ँ' | 'ੰ' | 'ਂ' | 'ੱ') {
                    out.push('a');
                    vowel = true;
                } else {
                    vowel = false;
                }
            }
            continue;
        }
        let sound = match c {
            'अ' | 'ਅ' => "a",
            'आ' | 'ਆ' => "aa",
            'ा' | 'ਾ' => {
                if next.is_none() {
                    "a"
                } else {
                    "aa"
                }
            }
            'इ' | 'ि' | 'ਇ' | 'ਿ' => "i",
            'ई' | 'ी' | 'ਈ' | 'ੀ' => {
                if next.is_none() {
                    "i"
                } else {
                    "ee"
                }
            }
            'उ' | 'ु' | 'ਉ' | 'ੁ' => "u",
            'ऊ' | 'ू' | 'ਊ' | 'ੂ' => "oo",
            'ऋ' | 'ृ' => "ri",
            'ए' | 'े' | 'ਏ' | 'ੇ' => "e",
            'ऐ' | 'ै' | 'ਐ' | 'ੈ' => "ai",
            'ओ' | 'ो' | 'ਓ' | 'ੋ' => "o",
            'औ' | 'ौ' | 'ਔ' | 'ੌ' => "au",
            'ॉ' | 'ऑ' => "o",
            'ॅ' | 'ऍ' => "e",
            'ं' | 'ँ' | 'ੰ' | 'ਂ' => {
                if matches!(next, Some('प'..='म' | 'ਪ'..='ਮ')) {
                    "m"
                } else {
                    "n"
                }
            }
            'ः' => "h",
            'ੱ' => {
                double = true;
                ""
            }
            '्' | '੍' | '़' | '਼' => "",
            _ => {
                out.push(c);
                ""
            }
        };
        out.push_str(sound);
        vowel = !sound.is_empty();
    }
}

fn urdu_word(word: &str, out: &mut String) {
    // Urdu omits most short vowels. Load the lexicon only for songs that need it.
    static WORDS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
        include_str!("roman/urdu.tsv")
            .lines()
            .filter_map(|s| s.split_once('\t'))
            .collect()
    });
    let key = word
        .replace(['ي', 'ى'], "ی")
        .replace('ك', "ک")
        .replace('ه', "ہ")
        .replace(|c| matches!(c, 'ـ' | 'ً'..='ٟ'), "");
    let known = match key.as_str() {
        "دل" => Some("dil"),
        "آتی" => Some("aati"),
        "ایک" => Some("ek"),
        _ => WORDS.get(key.as_str()).copied(),
    };
    if let Some(s) = known {
        out.push_str(s);
        return;
    }
    // shortcut: uncommon names and Shahmukhi words may need more dictionary entries.
    let mut chars = key.chars().peekable();
    while let Some(c) = chars.next() {
        let sound = match c {
            'ا' | 'أ' | 'ع' => "a",
            'آ' => "aa",
            'ب' => "b",
            'پ' => "p",
            'ت' | 'ٹ' | 'ط' => "t",
            'ث' | 'س' | 'ص' => "s",
            'ج' => "j",
            'چ' => "ch",
            'ح' | 'ھ' | 'ہ' => "h",
            'خ' => "kh",
            'د' | 'ڈ' => "d",
            'ذ' | 'ز' | 'ض' | 'ظ' => "z",
            'ر' | 'ڑ' => "r",
            'ژ' => "zh",
            'ش' => "sh",
            'غ' => "gh",
            'ف' => "f",
            'ق' => "q",
            'ک' => "k",
            'گ' => "g",
            'ل' => "l",
            'م' => "m",
            'ن' | 'ں' => "n",
            'و' | 'ؤ' => "o",
            'ی' | 'ئ' => {
                if chars.peek().is_some() {
                    "y"
                } else {
                    "i"
                }
            }
            'ے' | 'ۓ' => "e",
            'ء' => "",
            _ => {
                out.push(c);
                ""
            }
        };
        out.push_str(sound);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn romanize_script_runs_only() {
        for (input, expected) in [
            ("Morning! आज घर में काम है", "Morning! aaj ghar mein kaam hai"),
            ("एक किताब <00:02.35>मेरी है", "ek kitaab <00:02.35>meri hai"),
            ("ਅੱਜ ਘਰ ਵਿੱਚ ਕੰਮ ਹੈ", "ajj ghar vich kamm hai"),
            ("ਗੱਲ, ਤੁਸੀਂ ਕਿਵੇਂ ਹੋ?", "gall, tusi kiven ho?"),
            ("یہ ایک کتاب ہے", "ye ek kitaab hai"),
            ("آج بارش ہے, OK?", "aaj baarish hai, OK?"),
            ("دِل / دل / ڈیسک", "dil / dil / desk"),
        ] {
            assert!(supported(input));
            assert_eq!(line(input), expected);
            assert!(latin(expected));
        }
        for text in ["Hello 🌧️", "¿Dónde?", "明日", "العربية", "Добрый день"]
        {
            assert!(!supported(text));
        }
    }
}
