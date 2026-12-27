mod kinetic;
mod magnetic;
mod motion;
mod phone;
mod stack;
use super::*;
use std::f32::consts::{PI, TAU};
use unicode_segmentation::UnicodeSegmentation;
pub const NAMES: [&str; 19] = [
    "Ship",
    "Fisheye",
    "Visual",
    "Fisheye Visual",
    "Codestyle",
    "Codestyle Visual",
    "Branches",
    "Web",
    "Constellation",
    "Native Design",
    "Native Design Money",
    "Native Design Map",
    "Native Design Notifications",
    "Wall",
    "Butter",
    "Slot Machine",
    "Record",
    "Magnetic Rose",
    "Silk",
];
pub const NOTES: [&str; 19] = [
    "Words land one by one on a drifting wall of type.",
    "Three words curve toward you through a moving lens.",
    "Icons appear beside the words as they’re sung.",
    "A curved stack of words and symbols moves into focus.",
    "Watch the line type itself under a blinking cursor.",
    "Live typing pairs each word with a tiny symbol.",
    "A growing branch connects each word to the next.",
    "Each new word spins another strand into the web.",
    "Words trace a path across the stars.",
    "A conversation unfolds one lyric at a time.",
    "Each line arrives as a payment or a wallet card.",
    "Follow the words through San Francisco, one stop at a time.",
    "Lines collect in a stack of lock screen alerts.",
    "The song scrolls upward as each letter grows bolder.",
    "Short phrases glide past in a sweep of light.",
    "Letters drop into place, one phrase at a time.",
    "Move your pointer through a spinning record of dots.",
    "A flower scatters into words. Move through the petals.",
    "The last line softens as the next comes into focus.",
];
pub fn group(i: usize) -> &'static str {
    match i {
        4..=8 => "Motion scenes",
        9..=12 => "iPhone screens",
        16 | 17 => "Magnetic",
        _ => "Kinetic type",
    }
}
pub fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * x * (10. + x * (6. * x - 15.))
}
fn right_to_left(words: &[String]) -> bool {
    words
        .iter()
        .flat_map(|s| s.chars())
        .find(|c| c.is_alphabetic())
        .is_some_and(|c| matches!(c as u32, 0x0590..=0x08ff | 0xfb1d..=0xfefc))
}

// Reflect the placement of each shaped run without reversing the timing or the glyphs.
fn word_left(x: f32, width: f32, center: f32, rtl: bool) -> f32 {
    if rtl { 2. * center - x - width } else { x }
}
fn symbol(p: &Painter, center: Pos2, name: &str, size: f32, color: Color32) {
    if name.is_empty() {
        return;
    }
    let mark = ink::symbol(p, name);
    mark.draw(p, center, size / mark.aspect.max(1.), color, 0.);
}

fn contrast(paper: Color32) -> Color32 {
    let luma = paper.r() as f32 * 0.299 + paper.g() as f32 * 0.587 + paper.b() as f32 * 0.114;
    if luma > 255. * 0.55 { BG } else { W }
}

#[test]
fn highlight_and_symbol_selection() {
    assert_eq!(contrast(unpack(0xffa380)), BG);
    assert_eq!(contrast(unpack(0xb74761)), W);
    assert_eq!(icon("…wait!"), "hourglass");
    assert_eq!(icon("minute"), "clock.fill");
    assert_eq!(icon("पानी।"), "drop.fill");
    assert_eq!(icon("you"), "person.fill");
}

fn icon(word: &str) -> &'static str {
    // Strip punctuation by grapheme so trailing vowel signs remain attached.
    let word = word
        .unicode_words()
        .next()
        .unwrap_or_default()
        .to_lowercase();
    match word.as_str() {
        "alone" | "you" | "your" | "me" => "person.fill",
        "name" => "signature",
        "paper" => "newspaper.fill",
        "lucky" => "clock.arrow.circlepath",
        "together" | "friends" | "people" => "person.2.fill",
        "love" | "loved" | "lover" | "heart" | "hearts" | "kiss" | "दिल" | "प्यार" => {
            "heart.fill"
        }
        "broken" | "heartbreak" => "heart.slash.fill",
        "pencil" | "write" | "writing" | "written" => "pencil",
        "stars" | "तारे" | "shine" | "shining" | "glow" | "spark" | "galaxy" | "universe"
        | "soul" | "heaven" | "spirit" | "bright" => "sparkles",
        "gold" | "golden" | "star" => "star.fill",
        "magic" => "wand.and.stars",
        "wait" | "waiting" | "इंतज़ार" => "hourglass",
        "forever" | "infinity" => "infinity",
        "minute" | "minutes" | "time" | "clock" | "hour" | "hours" | "समय" => "clock.fill",
        "slow" | "slows" | "slowly" => "tortoise.fill",
        "fast" | "faster" => "hare.fill",
        "down" | "fall" | "falling" => "arrow.down.circle.fill",
        "up" | "rise" | "rising" => "arrow.up.circle.fill",
        "away" | "go" | "follow" => "arrow.right.circle.fill",
        "back" | "return" => "arrow.left.circle.fill",
        "road" | "street" | "way" => "road.lanes",
        "night" | "midnight" | "space" | "रात" => "moon.stars.fill",
        "tonight" | "moon" | "evening" | "dark" | "चाँद" => "moon.fill",
        "sky" | "skies" | "आसमान" => "cloud.sun.fill",
        "sun" | "sunshine" | "day" | "sunny" | "light" | "lights" | "summer" | "सूरज" => {
            "sun.max.fill"
        }
        "dawn" | "morning" => "sunrise.fill",
        "dusk" | "sunset" => "sunset.fill",
        "rain" | "raining" | "बारिश" => "cloud.rain.fill",
        "cloud" | "clouds" => "cloud.fill",
        "thunder" | "storm" => "cloud.bolt.rain.fill",
        "wind" | "air" | "breeze" | "breath" | "breathe" | "gone" => "wind",
        "hello" | "goodbye" | "leave" => "hand.wave.fill",
        "rainbow" => "rainbow",
        "mist" | "fog" => "cloud.fog.fill",
        "water" | "tears" | "tear" | "cry" | "crying" | "पानी" => "drop.fill",
        "ocean" | "sea" | "waves" | "river" | "wave" | "lake" | "नदी" => "water.waves",
        "snow" | "winter" | "cold" | "ice" => "snowflake",
        "candle" | "fire" | "flame" | "flames" | "burn" | "burning" | "hot" | "आग" => {
            "flame.fill"
        }
        "lightning" | "power" | "electric" | "energy" | "bolt" => "bolt.fill",
        "world" | "earth" | "planet" | "दुनिया" => "globe.americas.fill",
        "town" | "city" | "streets" => "building.2.fill",
        "home" | "house" | "घर" => "house.fill",
        "eyes" | "eye" | "look" | "see" | "watch" | "seen" | "आँखें" => "eye.fill",
        "hold" | "held" | "hand" | "hands" | "stop" => "hand.raised.fill",
        "touch" | "feel" => "hand.tap.fill",
        "ear" | "hear" | "hearing" | "listen" | "heard" => "ear",
        "call" | "phone" | "calling" => "phone.fill",
        "text" | "message" => "message.fill",
        "letter" => "envelope.fill",
        "picture" | "photo" | "camera" => "camera.fill",
        "loud" | "louder" => "speaker.wave.3.fill",
        "quiet" | "silence" | "silent" => "speaker.slash.fill",
        "sing" | "sings" | "singing" | "voice" | "microphone" | "scream" => "music.mic",
        "bass" | "beat" | "sound" | "vibe" | "vibes" => "waveform",
        "rhythm" => "metronome.fill",
        "guitar" => "guitars.fill",
        "piano" | "keys" => "pianokeys",
        "record" => "record.circle",
        "band" => "music.note.list",
        "radio" => "radio.fill",
        "dance" | "dances" | "dancing" => "figure.dance",
        "run" | "running" | "runs" | "chase" => "figure.run",
        "walk" | "walking" | "walks" => "figure.walk",
        "song" | "music" | "melody" | "songs" | "गीत" => "music.note",
        "headphones" => "headphones",
        "plane" | "flight" | "fly" | "flying" => "airplane",
        "car" | "drive" | "driving" | "ride" => "car.fill",
        "bike" | "bicycle" => "bicycle",
        "bus" => "bus.fill",
        "ship" => "ferry.fill",
        "train" => "tram.fill",
        "boat" | "sail" | "नाव" => "sailboat.fill",
        "garden" | "bloom" => "camera.macro",
        "rose" | "flower" | "flowers" | "spring" | "green" | "leaves" | "leaf" | "grass"
        | "seed" => "leaf.fill",
        "tree" | "trees" | "forest" => "tree.fill",
        "mountain" | "mountains" => "mountain.2.fill",
        "money" | "coin" | "coins" | "dollar" | "dollars" => "dollarsign.circle.fill",
        "cash" => "banknote.fill",
        "card" | "paid" => "creditcard.fill",
        "king" | "queen" | "crown" => "crown.fill",
        "gift" => "gift.fill",
        "bell" => "bell.fill",
        "diamond" | "diamonds" => "diamond.fill",
        "key" => "key.fill",
        "unlock" => "lock.open.fill",
        "anchor" => "anchor",
        "lock" | "locked" => "lock.fill",
        "smile" | "happy" | "smiling" => "face.smiling.fill",
        "dream" | "dreams" | "sleep" | "sleeping" => "moon.zzz.fill",
        "bird" | "birds" => "bird.fill",
        "book" | "story" | "read" => "book.fill",
        "brain" | "mind" | "think" | "thinking" => "brain.fill",
        _ => "",
    }
}
// Derive the layout from the word's start time, never the animation clock.
fn word_value(start: f64, salt: u64) -> f32 {
    let bits = start.to_bits();
    let x = bits.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(salt);
    let x = (x ^ (x >> 31)).wrapping_mul(0x94d049bb133111eb);
    ((x ^ (x >> 29)) % 10000) as f32 / 10000.
}

fn spring(age: f32, response: f32, damping: f32) -> f32 {
    if age >= 2. * response {
        return 1.;
    }
    let phase = TAU * age.max(0.) / response;
    let frequency = (1. - damping * damping).sqrt();
    let (s, c) = (phase * frequency).sin_cos();
    1. - (-damping * phase).exp() * (c + damping / frequency * s)
}

// Metal samples the source at r * (1 + 0.45 * r^2.2). Solve for the screen radius.
fn fisheye(v: Vec2, size: Vec2) -> Vec2 {
    let radius = (v / (size * 0.5).max(Vec2::splat(1.))).length();
    if radius == 0. {
        return v;
    }
    let mut r = radius;
    for _ in 0..4 {
        let power = 0.45 * r.powf(2.2);
        r -= (r * (1. + power) - radius) / (1. + 3.2 * power);
    }
    v * (r / radius)
}

fn wall(id: usize, seconds: f64, size: Vec2) -> impl Fn(Vec2) -> Vec2 {
    let strength = match id {
        0 => 1.,
        2 => 0.5,
        _ => 0.,
    };
    let wave = |rate: f64| (seconds * rate).sin() as f32 * strength;
    let (sy, cy) = (16. * wave(0.35)).to_radians().sin_cos();
    let (sx, cx) = (7. * wave(0.22)).to_radians().sin_cos();
    let zoom = 1. + 0.035 * wave(0.17);
    let perspective = 0.45 / size.x.max(size.y).max(1.);
    move |v| {
        let v = vec2(v.x * cy, v.y) / (1. + v.x * sy * perspective);
        vec2(v.x, v.y * cx) * (zoom / (1. - v.y * sx * perspective))
    }
}

pub struct Scene<'a> {
    pub p: &'a Painter,
    pub r: Rect,
    pub id: usize,
    pub prefs: &'a Prefs,
    pub player: &'a Player,
    pub time: f32,
    pub sample: bool,
    pub capture: bool,
}
impl Scene<'_> {
    fn clock(&self) -> f64 {
        if self.sample || self.capture {
            return self.time as f64;
        }
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64()
            - 978307200.
    }

    pub fn draw(&self) {
        let lines = &self.player.lines;
        if lines.is_empty() {
            return;
        }
        let n = lines
            .partition_point(|l| l.start <= self.time)
            .saturating_sub(1);
        if (self.time < lines[n].start
            && self.id != 12
            && !(self.player.demo && matches!(self.id, 16 | 17)))
            || (self.time >= lines[n].end + 0.8
                && !(matches!(self.id, 9..=12) && n + 1 < lines.len()))
            || self.r.width() <= 1.
            || self.r.height() <= 1.
        {
            return;
        }
        let line = &lines[n];
        let (k, _) = line.progress(self.time);
        let accent = if self.prefs.auto {
            self.player
                .accent
                .map(unpack)
                .unwrap_or(self.prefs.colors[0])
        } else {
            self.prefs.colors[0]
        };
        match self.id {
            0..=3 => self.stack(n, k, accent),
            4..=8 => self.motion(n, accent),
            9..=12 => self.phone(n, self.time - line.start),
            13 => self.wall_text(n, accent),
            14 => self.butter(n, k, accent),
            15 | 18 => self.kinetic(n, k, accent),
            16 | 17 => self.magnetic(n, accent),
            _ => unreachable!(),
        }
    }
}
