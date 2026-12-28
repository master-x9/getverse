use super::*;
use crate::song::Line;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    sync::Arc,
};

const SENDER: u64 = 0xa5237079a0a8caa1;
const KIND: u64 = 0x980904ffe28abd15;
const TINTS: [i32; 8] = [
    0x0a84ff, 0x30d158, 0xff9f0a, 0xff375f, 0xbf5af2, 0x40c8e0, 0x5e5ce6, 0xff453a,
];
const BLUE: Color32 = Color32::from_rgb(10, 132, 255);

#[derive(PartialEq, Debug, Clone, Copy)]
enum Kind {
    Message,
    Place,
    Cash,
    Island,
    Card,
    Pay,
    Map,
    Banner,
    Siri,
    Widget,
    Glance,
}
use Kind::*;

#[derive(Clone)]
struct Item {
    line: usize,
    words: Range<usize>,
    start: f32,
    kind: Kind,
    right: bool,
    stamp: bool,
    stack: usize,
    tint: usize,
}

fn token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect()
}

// Keep the final word paired, including at the end of a punctuation break.
fn phrases(words: &[String]) -> Vec<Range<usize>> {
    let short = words.iter().all(|word| word.graphemes(true).count() <= 2
        && word.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}'|'\u{3400}'..='\u{9fff}'|'\u{ff00}'..='\u{ffef}')));
    let max = if short { 5 } else { 3 };
    let mut parts = vec![];
    let mut start = 0;
    for (i, word) in words.iter().enumerate() {
        let count = i + 1 - start;
        if count == max
            || (count >= 2
                && word.ends_with([',', ';', '.', ':', '!', '?', '…', '。', '，', '？', '！']))
        {
            parts.push(start..i + 1);
            start = i + 1;
        }
    }
    if start + 1 == words.len()
        && let Some(last) = parts.last_mut()
    {
        if last.len() < max {
            last.end += 1;
            return parts;
        }
        last.end -= 1;
        start -= 1;
    }
    if start < words.len() {
        parts.push(start..words.len());
    }
    parts
}

fn money_kind(
    line: &Line,
    range: Range<usize>,
    opening: bool,
    last_card: f32,
    previous: Option<Kind>,
) -> Kind {
    let t = line.times[range.start];
    let can_card = t as f32 - last_card >= 25.;
    let seed = word_value(t, KIND);
    let finance = line.words[range].iter().any(|w| {
        matches!(
            token(w).as_str(),
            "pay"
                | "paid"
                | "paying"
                | "money"
                | "cash"
                | "rich"
                | "dollar"
                | "dollars"
                | "buy"
                | "bought"
                | "price"
                | "gold"
                | "diamond"
                | "diamonds"
                | "bank"
                | "bands"
                | "racks"
                | "check"
                | "cost"
                | "spend"
                | "spent"
                | "broke"
                | "bill"
                | "bills"
                | "million"
                | "millions"
                | "billion"
                | "card"
                | "credit"
                | "wallet"
                | "tip"
                | "coin"
                | "coins"
                | "debt"
                | "loan"
                | "bag"
                | "bread"
                | "paper"
                | "wealth"
                | "fortune"
                | "rent"
                | "owe"
        )
    });
    let kind = if opening && can_card {
        Card
    } else if finance {
        Pay
    } else if seed < 0.10 {
        Message
    } else if seed < 0.32 {
        Cash
    } else if seed < 0.46 {
        Pay
    } else if seed < 0.54 && can_card {
        Card
    } else if seed < 0.74 {
        Map
    } else {
        Island
    };
    if previous == Some(kind) { Island } else { kind }
}

fn question(words: &[String]) -> bool {
    let word = token(&words[0]);
    matches!(
        word.as_str(),
        "what"
            | "whats"
            | "where"
            | "wheres"
            | "who"
            | "whos"
            | "why"
            | "when"
            | "how"
            | "hey"
            | "siri"
            | "tell"
    ) || (matches!(
        word.as_str(),
        "do" | "does"
            | "did"
            | "can"
            | "could"
            | "would"
            | "will"
            | "should"
            | "are"
            | "is"
            | "was"
            | "have"
            | "has"
    ) && matches!(
        token(&words[1]).as_str(),
        "you" | "it" | "this" | "we" | "i" | "she" | "he" | "they"
    ))
}

// Indices correspond to the seven fixed camera presets in map.m.
const PLACES: [(&str, &str); 7] = [
    ("Marina Bay, Singapore", "building.2.fill"),
    ("Waikiki Beach, Honolulu", "beach.umbrella.fill"),
    ("San Francisco, CA", "house.fill"),
    ("Golden Gate Bridge", "car.fill"),
    ("San Francisco International", "airplane"),
    ("Yosemite Valley", "mountain.2.fill"),
    ("Times Square, New York", "mappin"),
];

fn place(words: &[String]) -> Option<usize> {
    words.iter().find_map(|w| {
        Some(match token(w).as_str() {
            "city" | "sky" | "lights" | "town" | "street" => 0,
            "beach" | "sea" | "coast" | "ocean" | "island" | "sand" => 1,
            "home" | "house" | "door" => 2,
            "road" | "car" | "drive" | "driving" | "highway" => 3,
            "flight" | "airport" | "plane" | "flying" => 4,
            "mountain" | "mountains" | "hill" | "hills" => 5,
            _ => return None,
        })
    })
}

fn place_image(p: &Painter, i: usize) -> Option<TextureHandle> {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        unsafe extern "C" {
            fn verse_place(i: u32) -> *const u8;
        }
        let key = Id::new(("place", i));
        if let Some(image) = p.ctx().data(|data| data.get_temp::<TextureHandle>(key)) {
            return Some(image);
        }
        let ptr = unsafe { verse_place(i as u32) };
        if ptr.is_null() {
            return None;
        }
        let data = unsafe { std::slice::from_raw_parts(ptr, 800 * 320 * 4) };
        let image = ColorImage::from_rgba_premultiplied([800, 320], data);
        let handle = p
            .ctx()
            .load_texture(PLACES[i].0, image, TextureOptions::LINEAR);
        p.ctx()
            .data_mut(|data| data.insert_temp(key, handle.clone()));
        Some(handle)
    }
    #[cfg(any(not(target_os = "macos"), test))]
    {
        let _ = (p, i);
        None
    }
}

// Plan from source timestamps, independent of paint rate, seek order and viewport.
fn plan(id: usize, lines: &[Line]) -> Vec<Item> {
    let mut items: Vec<Item> = vec![];
    let (mut right, mut run) = (false, 0);
    let (mut last_card, mut last_siri, mut last_widget) =
        (f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    let mut tint = 0;
    for (i, line) in lines.iter().enumerate() {
        let count = line.words.len();
        if count == 0 {
            continue;
        }
        let time = line.times[0];
        let gap = if i == 0 {
            line.start
        } else {
            line.start - lines[i - 1].end
        };
        let stamp = i == 0 || gap >= 12.;
        let side = word_value(time, SENDER);
        if i > 0 && (gap >= 0.7 || run >= 3 || side < 0.25) {
            right = !right;
            run = 0;
        }
        run += 1;
        let mut item = Item {
            line: i,
            words: 0..count,
            start: line.start,
            kind: Message,
            right,
            stamp,
            stack: 0,
            tint,
        };
        match id {
            9 => {
                if place(&line.words).is_some() {
                    item.kind = Place;
                }
            }
            10 => {
                for words in phrases(&line.words) {
                    let stamp = stamp && words.start == 0;
                    let start = line.word_start(words.start);
                    let kind = money_kind(
                        line,
                        words.clone(),
                        stamp,
                        last_card,
                        items.last().map(|it| it.kind),
                    );
                    if kind == Card {
                        last_card = start;
                    }
                    items.push(Item {
                        words,
                        start,
                        stamp,
                        kind,
                        ..item
                    });
                }
                continue;
            }
            12 => {
                if gap >= 6. {
                    let start = if i == 0 {
                        (line.start - 14.).max(0.2)
                    } else {
                        lines[i - 1].end + 1.
                    };
                    items.push(Item {
                        start,
                        kind: Glance,
                        ..item.clone()
                    });
                }
                let prev = items.last();
                let seed = word_value(time, KIND);
                let widget = count >= 2
                    && line.start - last_widget >= 16.
                    && prev.is_none_or(|it| it.kind != Widget);
                let siri = count >= 3
                    && line.start - last_siri >= 9.
                    && prev.is_none_or(|it| it.kind != Siri);
                item.kind = if widget && stamp {
                    Widget
                } else if siri && (question(&line.words) || seed < 0.14) {
                    Siri
                } else if widget && seed < 0.24 {
                    Widget
                } else {
                    Banner
                };
                if item.kind == Widget {
                    last_widget = line.start;
                }
                if item.kind == Siri {
                    last_siri = line.start;
                }
                if let Some(top) = prev
                    && top.kind == Banner
                    && item.kind == Banner
                    && gap < 1.6
                    && top.stack < 2
                    && side >= 0.30
                {
                    item.stack = top.stack + 1;
                } else if i == 0 {
                    tint = (word_value(time, 0x141ab18e8fe81f6b) * 8.) as usize;
                } else if item.kind == Banner {
                    tint = (tint + 1 + (word_value(time, 0x23d3ff53da729613) * 3.) as usize)
                        % TINTS.len();
                }
                item.tint = tint;
            }
            _ => {}
        }
        items.push(item);
    }
    items
}

fn pill(p: &Painter, r: Rect, rad: f32, color: Color32) {
    p.rect_filled(r, rad.round() as u8, color);
}

fn glass(p: &Painter, r: Rect, radius: f32, tint: Color32) {
    let u = radius / 20.;
    for d in [3., 7., 12.] {
        pill(
            p,
            r.translate(vec2(0., d * u * 0.55)).expand(d * u * 0.48),
            radius + d * u * 0.48,
            Color32::from_black_alpha(10),
        );
    }
    pill(p, r, radius, tint);
    p.rect_stroke(
        r,
        radius.round() as u8,
        Stroke::new((0.75 * u).max(0.45), alpha(W, 0.13)),
        StrokeKind::Inside,
    );
}

fn luminous_edge(p: &Painter, r: Rect, u: f32, time: f32, strength: f32) {
    let mut mesh = Mesh::default();
    let radius = r.height() / 2.;
    let w = r.width() / 2. - radius;
    let colors = [0x7eedff, 0xc093ff, 0xf075a0, 0xffcd7a, 0xffb7ec, 0x7eedff].map(unpack);
    let mut edge = |x: f32, normal: Vec2| {
        let pos = r.center() + vec2(x, 0.) + normal * radius;
        let phase =
            ((pos.x - r.left()) / r.width() * 2.9 + normal.y * 0.36 + time * 0.76).rem_euclid(5.);
        let i = phase as usize;
        let tint = colors[i].lerp_to_gamma(colors[i + 1], phase.fract());
        let start = mesh.vertices.len() as u32;
        for (dist, alpha_) in [
            (-17., 0.),
            (-1.3, 0.2),
            (-0.55, 0.94),
            (0.55, 0.94),
            (1.3, 0.22),
            (16., 0.),
        ] {
            mesh.colored_vertex(pos + normal * dist * u, alpha(tint, alpha_ * strength));
        }
        if start > 0 {
            for j in start..start + 5 {
                mesh.add_triangle(j - 6, j - 5, j);
                mesh.add_triangle(j, j - 5, j + 1);
            }
        }
    };
    for side in [1., -1.] {
        for i in 0..=24 {
            let f = i as f32 / 24.;
            edge(side * lerp(-w..=w, f), vec2(0., -side));
        }
        for i in 1..=24 {
            edge(side * w, Vec2::angled(PI * (i as f32 / 24. - 0.5)) * side);
        }
    }
    p.add(mesh);
}

fn caption(p: &Painter, c: Pos2, s: &str, em: f32, bold: bool, col: Color32, max: f32) {
    let ink = ink::word(p, s, if bold { 0 } else { 8 });
    ink.draw(p, c, ink.em.y * em.min(max / ink.em.x.max(0.01)), col, 0.);
}

// Word positions are measured once for the complete phrase. Future words reserve
// their final positions while the current word springs independently into place.
struct Lyrics {
    words: Vec<(usize, Vec2, ink::Ink)>,
    size: Vec2,
    em: f32,
    color: Color32,
}
impl Lyrics {
    fn new(p: &Painter, line: &Line, words: Range<usize>, font: usize, em: f32, max: Vec2) -> Self {
        let rtl = right_to_left(&line.words[words.clone()]);
        let mut placed: Vec<_> = words
            .map(|i| (i, Vec2::ZERO, ink::word(p, &line.words[i], font)))
            .collect();
        let mut em = em;
        let (mut ascent, mut descent) = (0.94_f32, 0.24_f32);
        for (_, _, ink) in &placed {
            em = em.min(max.x / ink.advance.max(ink.em.x).max(0.01));
            ascent = ascent.max(ink.em.y * 0.5 - ink.offset.y);
            descent = descent.max(ink.em.y * 0.5 + ink.offset.y);
        }
        loop {
            let mut x = 0.;
            let mut w = 0_f32;
            let mut y = 0.;
            let h = (ascent + descent) * em;
            for (_, at, ink) in &mut placed {
                let advance = ink.advance.max(ink.em.x) * em;
                if x > 0. && x + advance > max.x + 0.01 {
                    y += h;
                    x = 0.;
                }
                let half = ink.em.x * em * 0.5;
                let center = (ink.offset.x * em).clamp(half, (advance - half).max(half));
                *at = vec2(x + center, y + (ascent + ink.offset.y) * em);
                w = w.max(x + advance);
                x += advance + em * 0.245;
            }
            if y + h <= max.y + 0.01 {
                if rtl {
                    for (_, at, _) in &mut placed {
                        at.x = w - at.x;
                    }
                }
                return Self {
                    words: placed,
                    size: vec2(w, y + h),
                    em,
                    color: W,
                };
            }
            em *= (max.y / (y + h)).sqrt().min(0.95);
        }
    }

    fn draw(&self, p: &Painter, origin: Pos2, line: &Line, time: f32, u: f32) {
        for (i, at, ink) in &self.words {
            let age = time - line.word_start(*i);
            if age <= 0. {
                break;
            }
            let residual = (-age / 0.12).exp() * (age * 17.).cos();
            let width = (self.em * ink.em.x).max(0.1);
            let overhang = (10. / width).min(0.18);
            let scale = (1. - 0.50 * residual).min(1. + overhang);
            let lift = (1. - spring(age, 0.32, 0.57)) * (self.em * 0.84).min(14.);
            let c = origin + (*at + vec2(0., lift)) * u;
            ink.draw_rotated(
                p,
                c,
                self.em * ink.em.y * scale * u,
                alpha(self.color, age / 0.06),
                0.,
                residual * 0.14 * (70. / width).min(1.),
            );
        }
    }
}

struct Panel {
    size: Vec2,
    lyric: Lyrics,
    header: Option<Lyrics>,
}

impl Panel {
    fn new(p: &Painter, it: &Item, line: &Line) -> Self {
        let make = |words, font, em, w, h| Lyrics::new(p, line, words, font, em, vec2(w, h));
        let mut header = None;
        let words = it.words.clone();
        let lyric = match it.kind {
            Message => make(words, 8, 17., 272., 172.),
            Place => make(words, 0, 16., 239., 57.),
            Map => make(words, 0, 16., 260., 44.),
            Cash => {
                let mut cash = make(words.clone(), 1, 44., 218., 50.);
                for em in [35., 30., 25.] {
                    if cash.size.y <= em * 1.18 && cash.em >= em {
                        break;
                    }
                    let next = make(
                        words.clone(),
                        1,
                        em,
                        218.,
                        if em == 25. { 89. } else { em * 1.18 },
                    );
                    if next.em >= cash.em {
                        cash = next;
                    }
                }
                cash
            }
            Island => make(words, 0, 19., 266., 76.),
            Card => {
                let mut body = make(words, 8, 18., 274., 48.);
                body.color = unpack(0x323338);
                body
            }
            Pay => make(words, 0, 17., 284., 94.),
            Banner => {
                let split = if words.len() == 1 {
                    words.end
                } else {
                    line.words[..words.end - 1]
                        .iter()
                        .position(|s| s.ends_with([',', ';', '?', '!', '…']))
                        .map_or((words.len() / 2).clamp(1, 4), |i| i + 1)
                };
                header = Some(make(0..split, 0, 15., 227.67, 18.));
                make(split..words.end, 8, 15., 293.67, 117.)
            }
            Siri => make(words, 8, 20., 338., 126.),
            Widget => make(words, 8, 30., 313.67, 86.),
            Glance => make(0..0, 8, 14., 100., 32.),
        };
        let h = lyric.size.y;
        let size = match it.kind {
            Message => vec2((lyric.size.x + 28.).max(40.), h + 20.),
            Place => vec2(270., 111. + h + 36.),
            Map => vec2(342., 150. + h + 40.),
            Cash => vec2(250., h + 66.),
            Island => vec2(374., h.max(44.) + 88.),
            Card => vec2(370., 223.),
            Pay => vec2(374., h + 58.),
            Banner => vec2(370., (h + 43.).max(62.33)),
            Siri => vec2(386., h + 44.),
            Widget => vec2(349.67, 164.33),
            Glance => vec2(342., 72.),
        };
        Self {
            size,
            lyric,
            header,
        }
    }
}

fn tail(p: &Painter, r: Rect, right: bool, u: f32, color: Color32) {
    let dir = if right { 1. } else { -1. };
    let corner = if right {
        r.right_bottom()
    } else {
        r.left_bottom()
    };
    let at = |x, y| corner + vec2(dir * x, y) * u;
    // Tessellate both edges together. Stroking separate narrow wedges leaves
    // seams and causes an unbounded miter at the tip on Retina displays.
    let mut mesh = Mesh::default();
    let aa = 0.65 / p.ctx().pixels_per_point();
    for i in 0..=12 {
        let t = i as f32 / 12.;
        let q = 1. - t;
        let bezier = |a: f32, b: f32, c: f32, d: f32| {
            a * q * q * q + 3. * b * q * q * t + 3. * c * q * t * t + d * t * t * t
        };
        let outer = at(bezier(-0.45, -0.45, -15., -6.), bezier(-18., -5., -3., 6.));
        let inner = at(bezier(-23., -20., -15., -6.), bezier(-18., -3., 3., 6.));
        mesh.colored_vertex(inner + vec2(-dir * 0.4, 0.9) * aa, Color32::TRANSPARENT);
        mesh.colored_vertex(inner, color);
        mesh.colored_vertex(outer, color);
        mesh.colored_vertex(outer + vec2(dir * (1. - t), -t) * aa, Color32::TRANSPARENT);
        if i > 0 {
            for j in 0..3 {
                let a = (i - 1) * 4 + j;
                mesh.add_triangle(a, a + 4, a + 1);
                mesh.add_triangle(a + 1, a + 4, a + 5);
            }
        }
    }
    p.add(mesh);
}

// Interpolate a white base and the album colours across the rounded Wallet card.
fn card_gradient(p: &Painter, r: Rect, accent: Color32, t: f32) {
    let mut mesh = Mesh::default();
    let drift = (t * 0.32).sin() * 0.08;
    let colors = [
        (vec2(0.32 + drift, 0.04), accent),
        (vec2(0.80, 0.33 + drift), unpack(0x8399eb)),
        (vec2(0.42, 0.48 - drift), unpack(0xffc378)),
    ];
    const N: u32 = 32;
    let radius = 22. / 223.;
    for j in 0..=N {
        let y = j as f32 / N as f32;
        let dy = (radius - y.min(1. - y)).max(0.);
        let inset = (radius - (radius * radius - dy * dy).sqrt()) * 223. / 370.;
        for i in 0..=N {
            let x = lerp(inset..=1. - inset, i as f32 / N as f32);
            let uv = vec2(x, y);
            let mut c = Color32::from_gray((254. - 14. * y) as u8);
            for (center, col) in colors {
                let d = (uv - center) * vec2(1.35, 1.);
                c = c.lerp_to_gamma(col, 0.57 * (-4.2 * d.length_sq()).exp());
            }
            mesh.colored_vertex(r.min + uv * r.size(), c);
            let v = j * (N + 1) + i;
            if i > 0 && j > 0 {
                mesh.add_triangle(v - N - 2, v - N - 1, v - 1);
                mesh.add_triangle(v - 1, v - N - 1, v);
            }
        }
    }
    p.add(mesh);
}

fn elapsed(t: f32) -> String {
    let s = t.max(0.) as i32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn clock(after: f32, fixed: bool) -> String {
    if fixed {
        return hour_minute(9 * 60 + 41 + (after / 60.).floor() as i32);
    }
    #[cfg(target_os = "macos")]
    let minutes = {
        unsafe extern "C" {
            fn verse_minutes(after: f32) -> i32;
        }
        unsafe { verse_minutes(after) }
    };
    #[cfg(not(target_os = "macos"))]
    let minutes = {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        ((now.as_secs_f64() + after as f64) / 60.) as i32
    };
    hour_minute(minutes)
}

fn hour_minute(minutes: i32) -> String {
    format!("{}:{:02}", (minutes / 60 + 11) % 12 + 1, minutes % 60)
}

impl Scene<'_> {
    pub(super) fn phone(&self, n: usize, age: f32) {
        if self.r.width() <= 1. || self.r.height() <= 1. {
            return;
        }
        if self.id == 11 {
            self.route(n, age);
            return;
        }
        let Self {
            p,
            r,
            id,
            player,
            time,
            ..
        } = *self;
        let lines = &player.lines;
        let notices = id == 12;
        let height = match id {
            9 => 305.,
            12 => 280.,
            _ => 314.,
        };
        let u = (r.width() * 0.94 / 402.).min(r.height() / height);
        // Reopening an edited LRC can reuse the same title, timing and heap
        // address. Check the words too and keep just one plan per visible feed.
        let mut hash = DefaultHasher::new();
        for line in lines {
            line.words.hash(&mut hash);
            for t in &line.times {
                t.to_bits().hash(&mut hash);
            }
            line.end.to_bits().hash(&mut hash);
        }
        let revision = hash.finish();
        let key = Id::new(("phone", id, self.sample));
        let cached = p
            .ctx()
            .data_mut(|data| data.get_temp::<(u64, Arc<Vec<Item>>)>(key));
        let items = if let Some((saved, items)) = cached
            && revision == saved
        {
            items
        } else {
            let items = Arc::new(plan(id, lines));
            p.ctx()
                .data_mut(|data| data.insert_temp(key, (revision, items.clone())));
            items
        };
        let count = items.partition_point(|it| it.start <= time);
        let padding = match id {
            9 => 65.,
            10 => 60.,
            _ => 52.,
        };
        let mut bottom = r.top()
            + (r.height()
                * if id == 9 {
                    0.75
                } else if id == 10 {
                    0.74
                } else {
                    0.775
                })
            .min(r.height() - padding * u)
            .max(r.height() * 0.55);
        let drift = if id == 9 && !self.sample {
            (self.clock() * 0.33).sin() as f32 * u * 6.
        } else {
            0.
        };
        let x = r.center().x + drift;
        if let Some(next) = items.get(count)
            && next.kind != Glance
            && (!notices || next.kind == Siri)
        {
            let gap = if next.line == 0 {
                next.start
            } else {
                next.start - lines[next.line - 1].end
            };
            let lead = (gap - 0.25).min(2.4);
            let t = time - next.start + lead;
            if gap >= 1. && t > 0. && next.words.start == 0 {
                let rise = spring(t, 0.5, 0.8);
                let w = if notices { 126. } else { 58. };
                let center = pos2(
                    x + if notices {
                        0.
                    } else {
                        (185. - w / 2.) * u * if next.right { 1. } else { -1. }
                    },
                    bottom - 18. * u,
                );
                let ink = if next.right && !notices {
                    BLUE
                } else {
                    unpack(0x252529)
                };
                let mut dots = p.clone();
                dots.multiply_opacity(rise * ease((next.start - time) / 0.13));
                let frame = Rect::from_center_size(center, vec2(w, 36.) * u);
                pill(&dots, frame, 18. * u, ink);
                if !notices {
                    tail(&dots, frame, next.right, u, ink);
                }
                for j in -1..=1 {
                    let phase = (j as f32 * 1.5 - time * 7.).sin();
                    dots.circle_filled(
                        center + vec2(j as f32 * 11., phase * 1.5) * u,
                        3.1 * u,
                        alpha(W, 0.60 - phase * 0.3),
                    );
                }
                bottom -= 46. * u * rise * ease((next.start - time) / 0.20);
            }
        }
        let mut k = count;
        let mut visible = vec![];
        let mut same = false;
        while k > 0 && bottom >= r.top() {
            let it = &items[k - 1];
            let line = &lines[it.line];
            let panel = Panel::new(p, it, line);
            let age = time - it.start;
            let rise = spring(age, 0.50, 0.8);
            let gap = if k > 1
                && !it.stamp
                && it.kind == Message
                && items[k - 2].kind == Message
                && items[k - 2].right == it.right
            {
                2.
            } else if it.kind == Siri {
                23.
            } else {
                10.
            };
            let size = panel.size * u;
            if k == 1 && it.kind == Message {
                // A lone opening message sits around the middle. Once the next
                // item reaches it, both scroll upward as a single thread.
                bottom = bottom.min(r.center().y + (size.y + 20. * u) * 0.5);
            }
            let centered = matches!(
                it.kind,
                Card | Island | Map | Pay | Siri | Widget | Glance | Banner
            );
            let left = if centered {
                x - size.x * 0.5
            } else if it.right {
                x + 185. * u - size.x
            } else {
                x - 185. * u
            };
            let y = bottom - size.y + (size.y + gap * u) * (1. - rise) - it.stack as f32 * 4. * u;
            let frame = Rect::from_min_size(pos2(left, y), size);
            let mut layer = p.clone();
            layer.multiply_opacity(ease(age / 0.16) * ease((bottom - r.top()) / (54. * u)));
            if it.stamp && !notices {
                caption(
                    &layer,
                    pos2(x, frame.top() - 15. * u),
                    &format!(
                        "Today  {}",
                        clock(it.start - time, self.sample || self.capture)
                    ),
                    12. * u,
                    true,
                    alpha(W, 0.54),
                    220. * u,
                );
            }
            if k == count && it.right && !notices && it.kind == Message && time >= line.end {
                let status = if time - line.end >= 1.5 {
                    "Read"
                } else {
                    "Delivered"
                };
                caption(
                    &layer,
                    frame.right_bottom() + vec2(-29., 12.) * u,
                    status,
                    12. * u,
                    true,
                    alpha(W, 0.68),
                    62. * u,
                );
            }
            visible.push((it, panel, layer, frame, !same));
            // A grouped notification replaces the front banner without
            // removing its predecessor's height while the new one is entering.
            if it.stack > 0 && age < 0.45 {
                let prev = &items[k - 2];
                let old = Panel::new(p, prev, &lines[prev.line]);
                let depth = prev.stack as f32 * 4. * u;
                let old_size = old.size * u;
                let old_frame = Rect::from_min_size(
                    pos2(x - old_size.x * 0.5, bottom - old_size.y - depth),
                    old_size,
                );
                let mut old_layer = p.clone();
                old_layer.multiply_opacity(
                    (1. - ease(age / 0.16)) * ease((bottom - r.top()) / (54. * u)),
                );
                visible.push((prev, old, old_layer, old_frame, false));
                bottom -= (old_size.y + 10. * u + depth) * (1. - rise);
            }
            k -= it.stack + 1;
            bottom -= (size.y
                + (gap + it.stack as f32 * 4. + if it.stamp && !notices { 25. } else { 0. }) * u)
                * rise;
            same = gap == 2.;
        }
        for (it, panel, painter, frame, has_tail) in visible.into_iter().rev() {
            let age = time - it.start;
            let scale = if id == 9 && age < 0.46 {
                0.76 + 0.24 * spring(age, 0.34, 0.65)
            } else {
                1.
            };
            let size = frame.size() * scale;
            let frame = Rect::from_center_size(frame.center(), size);
            let paint = |p: &Painter| self.draw_panel(p, frame, u * scale, it, &panel, has_tail);
            // Fade the top of outgoing cards without painting a backdrop over the wallpaper.
            if frame.top() < r.top() + 42. * u && !self.sample {
                for strip in 0..=8 {
                    let top = r.top() + (if id == 9 { 1. } else { 11. } + 3.25 * strip as f32) * u;
                    let bottom = if strip == 8 {
                        r.bottom()
                    } else {
                        top + 3.25 * u
                    };
                    let clip = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), bottom));
                    if !clip.intersects(frame.expand(12. * u)) {
                        continue;
                    }
                    let mut p = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
                    p.multiply_opacity(ease((strip as f32 + 0.5) / 8.));
                    paint(&p);
                }
            } else {
                paint(&painter);
            }
        }
    }

    fn draw_panel(&self, p: &Painter, r: Rect, u: f32, it: &Item, panel: &Panel, has_tail: bool) {
        let time = self.time;
        let line = &self.player.lines[it.line];
        let lyric = &panel.lyric;
        let pos = |x, y| r.min + vec2(x, y) * u;
        let rect = |x, y, w, h| Rect::from_min_size(pos(x, y), vec2(w, h) * u);
        let content = p.with_clip_rect(p.clip_rect().intersect(r));
        let body = |x, y| lyric.draw(&content, pos(x, y), line, time, u);
        let mid = |y| body((panel.size.x - lyric.size.x) / 2., y - lyric.size.y / 2.);
        let icon = |x, y, name, sz, col| symbol(p, pos(x, y), name, sz * u, col);
        let cap =
            |x, y, s: &str, em, bold, col, w| caption(p, pos(x, y), s, em * u, bold, col, w * u);
        let tint = unpack(TINTS[it.tint]);
        let h = panel.size.y;
        let done = time >= line.word_start(it.words.end - 1) + 0.10;
        let green = unpack(0x30d158);
        let progress = ((time - line.start) / (line.end - line.start).max(0.1)).clamp(0., 1.);
        let age = time - it.start;
        let mark = line.marks[it.words.clone()]
            .iter()
            .rev()
            .copied()
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| {
                let symbols = [
                    "bolt.fill",
                    "waveform",
                    "music.note",
                    "sparkles",
                    "headphones",
                ];
                symbols[(it.line + it.words.start) % symbols.len()]
            });
        if matches!(it.kind, Message | Place) && time < line.end {
            let phase = ease((time - line.word_start(it.words.end - 1)) / 0.3);
            let glow = if it.right { BLUE } else { W };
            let distance = (2. + 9. * phase) * u;
            p.rect_stroke(
                r.expand(distance),
                (20. * u + distance).round() as u8,
                Stroke::new(
                    (1.5 * u).max(0.5),
                    alpha(glow.lerp_to_gamma(W, 0.42), 0.76 * (1. - phase)),
                ),
                StrokeKind::Outside,
            );
        }
        match it.kind {
            Message => {
                let color = if it.right {
                    unpack(0x3686f7)
                } else {
                    unpack(0x252529)
                };
                if has_tail {
                    tail(p, r, it.right, u, color);
                }
                pill(p, r, 20. * u, color);
                body((panel.size.x - lyric.size.x) * 0.5, 10.);
            }
            Place | Map => {
                let wallet = it.kind == Map;
                let index = if wallet {
                    6
                } else {
                    place(&line.words[it.words.clone()]).unwrap_or(2)
                };
                let (name, mark) = PLACES[index];
                pill(
                    p,
                    r,
                    20. * u,
                    unpack(if wallet { 0x1c1c1e } else { 0x242428 }),
                );
                let mh = if wallet { 150. } else { 111. };
                let map = rect(0., 0., panel.size.x, mh);
                if !self.sample
                    && !self.capture
                    && let Some(image) = place_image(p, index)
                {
                    let radii = CornerRadius {
                        nw: (20. * u) as u8,
                        ne: (20. * u) as u8,
                        sw: 0,
                        se: 0,
                    };
                    let uv =
                        Rect::from_center_size(pos2(0.5, 0.5), vec2(map.aspect_ratio() / 2.5, 1.));
                    p.add(epaint::RectShape::filled(map, radii, W).with_texture(image.id(), uv));
                } else {
                    city(p, map, 20. * u, vec2(0.49, 0.57), false, !wallet);
                }
                let transit = !wallet && it.line.is_multiple_of(2);
                let color = if transit || wallet {
                    unpack(0xff453a)
                } else {
                    unpack(0x8666f5)
                };
                if transit {
                    let path = [
                        (29., 44.),
                        (46., 51.),
                        (69., 42.),
                        (82., 48.),
                        (98., 30.),
                        (114., 47.),
                        (145., 32.),
                        (163., 35.),
                        (190., 49.),
                        (211., 40.),
                        (243., 38.),
                    ]
                    .map(|(x, y)| pos(x, y));
                    for (w, col) in [(8., unpack(0x193868)), (5., BLUE)] {
                        p.add(Shape::line(path.to_vec(), Stroke::new(w * u, col)));
                    }
                    let t = (age / (line.end - line.start).max(0.25)).clamp(0., 1.)
                        * (path.len() - 1) as f32;
                    let i = (t as usize).min(path.len() - 2);
                    let c = path[i].lerp(path[i + 1], t - i as f32);
                    p.circle_filled(c, 7.5 * u, W);
                    p.circle_filled(c, 5.0 * u, BLUE);
                }
                let pin = if transit {
                    pos(243., 38.)
                } else {
                    pos(panel.size.x / 2., mh * 0.58)
                };
                let pin = pin - vec2(0., (11. + 16. * (1. - spring(age, 0.44, 0.65))) * u);
                let size = if transit { 12. } else { 15. };
                if wallet {
                    p.circle_stroke(
                        pin + vec2(0., 6. * u),
                        13. * u,
                        Stroke::new(0.85 * u, alpha(W, 0.75)),
                    );
                    symbol(p, pin, "mappin", 18. * u, color);
                    p.circle_filled(pin - vec2(0., 5. * u), 3.75 * u, W);
                    p.circle_filled(pin - vec2(0., 5. * u), 2.9 * u, color);
                } else {
                    p.add(Shape::convex_polygon(
                        vec![
                            pin + vec2(-9., 6.) * u,
                            pin + vec2(0., 18.) * u,
                            pin + vec2(9., 6.) * u,
                        ],
                        color,
                        Stroke::NONE,
                    ));
                    p.circle_filled(pin, size * u, color);
                    symbol(
                        p,
                        pin,
                        if transit { "mappin" } else { mark },
                        size * 1.1 * u,
                        W,
                    );
                }
                icon(17., mh - 15., "applelogo", 12., W);
                cap(39., mh - 15., "Maps", 12., true, W, 34.);
                body(14., mh + 9.);
                if wallet {
                    icon(310., h - 29., "applelogo", 14., W);
                    cap(328., h - 29., "Pay", 14., true, W, 27.);
                }
                icon(
                    18.,
                    h - 16.,
                    if wallet {
                        "location.fill"
                    } else {
                        "mappin.and.ellipse"
                    },
                    12.,
                    alpha(W, 0.6),
                );
                let ink = ink::word(p, name, 8);
                cap(
                    29. + (ink.em.x * 6.).min(115.),
                    h - 16.,
                    name,
                    12.,
                    false,
                    alpha(W, 0.60),
                    230.,
                );
            }
            Cash => {
                glass(p, r, 20. * u, unpack(0x19191c));
                icon(24., 22., "applelogo", 17., W);
                cap(55., 22., "Cash", 17., true, W, 48.);
                mid(h * 0.51);
                if done {
                    icon(223., h - 22., "checkmark.circle.fill", 20., green);
                }
            }
            Island => {
                glass(p, r, 48. * u, Color32::BLACK);
                let color = match mark {
                    "cloud.rain.fill" | "heart.fill" => unpack(0xff375f),
                    "sun.max.fill" | "bolt.fill" => unpack(0xffd60a),
                    "person.fill" => BLUE,
                    _ => tint,
                };
                icon(47., 40., mark, 32. * spring(age, 0.42, 0.67), color);
                body(79., 18. + (lyric.size.y.max(44.) - lyric.size.y) * 0.5);
                let duration = (line.word_start(it.words.end) - it.start).max(0.1);
                let done = age >= duration - 0.055;
                let bar = rect(18., h - 62., 338., 44.);
                pill(p, bar, 22. * u, alpha(color, 0.18));
                let mut clip = bar;
                clip.set_width(bar.width() * (age / duration).clamp(0., 1.));
                pill(
                    &p.with_clip_rect(p.clip_rect().intersect(clip)),
                    bar,
                    22. * u,
                    alpha(color, 0.17),
                );
                let label = color.lerp_to_gamma(W, 0.45);
                icon(
                    162.,
                    h - 40.,
                    if done { "checkmark" } else { "waveform" },
                    14.,
                    label,
                );
                cap(
                    193.,
                    h - 40.,
                    &if done {
                        "Done".into()
                    } else {
                        elapsed(time.round())
                    },
                    14.,
                    true,
                    label,
                    62.,
                );
            }
            Card => {
                let accent = self.player.accent().map_or(unpack(0xf593bc), unpack);
                glass(p, r, 22. * u, unpack(0xf7f7f8));
                card_gradient(p, r, accent, (self.clock() % 10000.) as f32);
                let grey = unpack(0x4b4c51);
                icon(39., 43., "applelogo", 35. * spring(age, 0.44, 0.67), grey);
                icon(320., 179., mark, 33. * spring(age, 0.44, 0.67), grey);
                body(26., 159. - lyric.size.y * 0.5);
            }
            Pay => {
                glass(p, r, 22. * u, unpack(0x19191c));
                let pay = if self.player.demo
                    || self.player.title.is_empty()
                    || p.ctx().viewport_id() != ViewportId::ROOT
                {
                    "Pay".to_owned()
                } else {
                    format!("Pay {}", self.player.title)
                };
                let tw = (ink::word(p, &pay, 8).em.x * 15.).min(255.);
                cap(16. + tw / 2., 28., &pay, 15., false, alpha(W, 0.7), 255.);
                body(16., 40.);
                let c = if done { green } else { BLUE };
                p.circle_stroke(
                    pos(337., h / 2.),
                    20. * u,
                    Stroke::new(1.6 * u, alpha(c, 0.75)),
                );
                icon(
                    337.,
                    h / 2.,
                    if done {
                        "checkmark"
                    } else {
                        "arrow.right.to.line"
                    },
                    18.,
                    c,
                );
            }
            Banner => {
                for j in (1..=it.stack).rev() {
                    let d = 4. * j as f32 * u;
                    let behind = r.shrink2(vec2(4. * d, 0.)).translate(vec2(0., d * 1.8));
                    glass(p, behind, 20. * u, alpha(unpack(0x39313c), 0.7));
                }
                glass(
                    p,
                    r,
                    20. * u,
                    Color32::from_rgba_premultiplied(34, 32, 40, 178),
                );
                let c = pos(33.165, h / 2.);
                let app_icon = line
                    .marks
                    .iter()
                    .enumerate()
                    .rev()
                    .filter(|(j, _)| line.word_start(*j) <= time)
                    .map(|(_, &mark)| mark)
                    .find(|s| !s.is_empty())
                    .unwrap_or(
                        [
                            "envelope.fill",
                            "message.fill",
                            "bell.fill",
                            "music.note",
                            "waveform",
                            "paperplane.fill",
                            "moon.stars.fill",
                            "heart.fill",
                        ][it.tint],
                    );
                let badge = Rect::from_center_size(c, Vec2::splat(38.33 * u));
                pill(p, badge, 8.6 * u, tint.lerp_to_gamma(BG, 0.19));
                for j in 0..12 {
                    let mut clip = badge;
                    clip.set_height(badge.height() * (j as f32 + 1.) / 12.);
                    pill(
                        &p.with_clip_rect(clip.intersect(p.clip_rect())),
                        badge,
                        8.6 * u,
                        alpha(W, 0.038),
                    );
                }
                p.rect_stroke(
                    badge,
                    (8.6 * u) as u8,
                    Stroke::new(0.9 * u, alpha(W, 0.42)),
                    StrokeKind::Inside,
                );
                symbol(p, c, app_icon, 21. * u, W);
                if let Some(header) = &panel.header {
                    header.draw(p, pos(62.33, 10.), line, time, u);
                }
                if !lyric.words.is_empty() {
                    body(62.33, 29.);
                }
                let stamp = if age < 50. {
                    "now".into()
                } else {
                    format!("{}m ago", ((age + 10.) / 60.) as u32)
                };
                let width = (ink::word(p, &stamp, 8).em.x * 12.).min(63.);
                cap(
                    356. - width / 2.,
                    18.,
                    &stamp,
                    12.,
                    false,
                    alpha(W, 0.62),
                    63.,
                );
            }
            Siri => {
                glass(
                    p,
                    r,
                    r.height() * 0.5,
                    Color32::from_rgba_premultiplied(29, 27, 35, 176),
                );
                let focus = ease((line.end + 0.7 - time) / 0.8);
                luminous_edge(p, r, u, time, focus);
                let last = line.word_start(line.progress(time).0);
                let pulse = ease((time - last) / 0.39);
                if pulse < 1. {
                    let d = 14. * pulse * u;
                    p.rect_stroke(
                        r.expand(d),
                        (r.height() * 0.5 + d).round() as u8,
                        Stroke::new(1.2 * u, alpha(W, 0.44 * (1. - pulse))),
                        StrokeKind::Outside,
                    );
                }
                body(
                    if right_to_left(&line.words) {
                        panel.size.x - 24. - lyric.size.x
                    } else {
                        24.
                    },
                    (h - lyric.size.y) * 0.5,
                );
            }
            Widget | Glance => {
                let col = self.player.accent().map_or(unpack(0xe5b16c), unpack);
                glass(p, r, 22. * u, unpack(0x19191d));
                pill(p, r, 22. * u, alpha(col, 0.21));
                icon(25., 22., "music.note", 15., W);
                if it.kind == Widget {
                    cap(76., 22., "Now Playing", 13., true, alpha(W, 0.77), 90.);
                    icon(322., 22., "waveform", 16., W);
                    body(18., 94. - lyric.size.y * 0.5);
                    pill(p, rect(18., 143., 313.67, 3.), 1.5 * u, alpha(W, 0.24));
                    pill(p, rect(18., 143., 313.67 * progress, 3.), 1.5 * u, W);
                } else {
                    cap(83., 22., "NOW PLAYING", 11., true, alpha(W, 0.71), 98.);
                    cap(114., 47., &self.player.title, 17., true, W, 200.);
                    icon(245., 37., "waveform", 23., col);
                    cap(301., 36., &elapsed(time), 15., true, W, 48.);
                }
            }
        }
    }
}

// Offline and gallery fallback around Union Square.
const POINTS: [[f64; 2]; 8] = [
    [37.78532, -122.40636],
    [37.78984, -122.40724],
    [37.78941, -122.41038],
    [37.78612, -122.40971],
    [37.78633, -122.40810],
    [37.78798, -122.40843],
    [37.78816, -122.40998],
    [37.78900, -122.41012],
];
const STREETS: [&str; 7] = [
    "Stockton St",
    "Bush St",
    "Mason St",
    "Ellis St",
    "Powell St",
    "Post St",
    "Mason St",
];

#[derive(Clone)]
struct Snapshot {
    texture: TextureHandle,
    #[cfg(all(target_os = "macos", not(test)))]
    course: u32,
    points: Arc<[[f64; 3]]>,
    turns: Arc<[(f32, String)]>,
}

#[cfg(all(target_os = "macos", not(test)))]
fn snapshot(p: &Painter, tilt: bool, course: u32) -> Option<Snapshot> {
    unsafe extern "C" {
        fn verse_guidance(size: *mut usize) -> *const u8;
        fn verse_map(
            tilted: bool,
            course: u32,
            points: *mut [f64; 3],
            count: *mut usize,
        ) -> *const u8;
    }
    let key = Id::new(("route", tilt));
    if let Some(cached) = p.ctx().data_mut(|data| data.get_temp::<Snapshot>(key))
        && cached.course == course
    {
        return Some(cached);
    }
    let mut points = [[0.; 3]; 256];
    let mut count = points.len();
    // The main-thread callback retains the RGBA buffer until this thread's next
    // call. Copy immediately so no borrowed pixels reach a later egui frame.
    let ptr = unsafe { verse_map(tilt, course, points.as_mut_ptr(), &mut count) };
    if ptr.is_null()
        || !(2..=points.len()).contains(&count)
        || points[..count].iter().flatten().any(|x| !x.is_finite())
        || points[count - 1][2] <= 0.
    {
        return None;
    }
    let pixels = unsafe { std::slice::from_raw_parts(ptr, 1800 * 1200 * 4) };
    let image = ColorImage::from_rgba_premultiplied([1800, 1200], pixels);
    let mut bytes = 0;
    let data = unsafe { verse_guidance(&mut bytes) };
    let turns = if data.is_null() || bytes > 1024 * 1024 {
        Vec::new()
    } else {
        serde_json::from_slice::<Vec<(f32, String)>>(unsafe {
            std::slice::from_raw_parts(data, bytes)
        })
        .unwrap_or_default()
    };
    let snapshot = Snapshot {
        texture: p
            .ctx()
            .load_texture("San Francisco", image, TextureOptions::LINEAR),
        course,
        points: Arc::from(&points[..count]),
        turns: turns.into(),
    };
    p.ctx()
        .data_mut(|data| data.insert_temp(key, snapshot.clone()));
    Some(snapshot)
}

// A drawn street plan keeps gallery previews, recording, offline use and the
// first frame independent of the tile service.
fn city(p: &Painter, r: Rect, radius: f32, focus: Vec2, tilt: bool, coast: bool) {
    let h = r.height();
    let u = h / 370.;
    let fill = if coast {
        unpack(0x31423e)
    } else {
        unpack(0x20232c)
    };
    let rad = radius.round() as u8;
    let corners = CornerRadius {
        nw: rad,
        ne: rad,
        sw: if coast { 0 } else { rad },
        se: if coast { 0 } else { rad },
    };
    p.rect_filled(r, corners, fill);
    let p = &p.with_clip_rect(p.clip_rect().intersect(r.shrink(1.)));
    let project = |x: f32, y: f32| {
        let z = if tilt { 1. + (y - focus.y) * 0.24 } else { 1. };
        r.center() + vec2((x - focus.x) * z, y - focus.y) * h
    };
    let road = if coast {
        unpack(0x637477)
    } else {
        unpack(0x3f4654)
    };
    let side = if coast {
        unpack(0x405353)
    } else {
        unpack(0x303441)
    };
    let half = (r.width() / h * 3.3).ceil() as i32 + 3;
    let street = |i: f32, j: f32| project(i * 0.265 - j * 0.024, j * 0.139 + i * 0.041);
    for (i, j) in [(-1, 0), (2, -3), (-4, -1), (1, 2), (4, 0)] {
        let (i, j) = (i as f32, j as f32);
        p.add(Shape::convex_polygon(
            vec![
                street(i, j),
                street(i + 1., j),
                street(i + 1., j + 1.),
                street(i, j + 1.),
            ],
            if coast {
                unpack(0x32694a)
            } else {
                unpack(0x23453b)
            },
            Stroke::NONE,
        ));
    }
    for i in -half..=half {
        let i = i as f32;
        let a = street(i, -9.);
        let b = street(i, 9.);
        for (width, col) in [(9., fill), (5., road)] {
            p.line_segment([a, b], Stroke::new(width * u, col));
        }
        p.line_segment(
            [street(i + 0.45, -9.), street(i + 0.45, 9.)],
            Stroke::new(2. * u, side),
        );
    }
    for j in -9..=9 {
        let w = if j % 3 == 0 { 6. } else { 3.6 };
        let j = j as f32;
        let dx = half as f32;
        p.line_segment([street(-dx, j), street(dx, j)], Stroke::new(w * u, road));
        p.line_segment(
            [street(-dx, j + 0.5), street(dx, j + 0.5)],
            Stroke::new(1.4 * u, side),
        );
    }
    if coast {
        let q = |x, y| r.min + vec2(x * r.width(), y * h);
        p.add(Shape::convex_polygon(
            vec![
                q(0.4, 1.),
                q(0.49, 0.59),
                q(0.67, 0.28),
                q(1., 0.4),
                q(1., 1.),
            ],
            unpack(0x205476),
            Stroke::NONE,
        ));
        p.add(Shape::convex_polygon(
            vec![q(0.85, 1.), q(0.84, 0.67), q(1., 0.44), q(1., 1.)],
            unpack(0x2f614e),
            Stroke::NONE,
        ));
        let bridge = vec![
            q(0., 0.82),
            q(0.32, 0.58),
            q(0.4, 0.6),
            q(0.84, 0.83),
            q(1., 0.74),
        ];
        for (w, c) in [(12., 0x45505d), (7., 0x8b949a)] {
            p.add(Shape::line(bridge.clone(), Stroke::new(w * u, unpack(c))));
        }
    } else {
        for (i, j, label) in [
            (0., 0.6, "Union Square"),
            (-1.65, -1.7, "NOB HILL"),
            (1.45, 2.6, "Market St"),
            (-1.5, 2.5, "Geary St"),
            (1.6, -2.2, "Sutter St"),
        ] {
            let c = street(i, j);
            if r.contains(c) {
                caption(p, c, label, 11. * u, false, alpha(W, 0.5), 132. * u);
            }
        }
    }
}

fn walk_at(points: &[[f64; 3]], progress: f32) -> (usize, f32, f32, f32) {
    let total = points[points.len() - 1][2];
    let distance = progress.clamp(0., 1.) as f64 * total;
    let i = points
        .partition_point(|p| p[2] <= distance)
        .saturating_sub(1)
        .min(points.len() - 2);
    let remaining = points[i + 1][2] - distance;
    let t = 1. - remaining / (points[i + 1][2] - points[i][2]).max(0.001);
    (
        i,
        t.clamp(0., 1.) as f32,
        remaining.max(0.) as f32,
        total as f32,
    )
}

fn instruction(turns: &[(f32, String)], traveled: f32) -> Option<(f32, &str)> {
    let (end, phrase) = turns.iter().find(|(end, _)| *end > traveled)?;
    let street = [" onto ", " on ", " toward "]
        .iter()
        .find_map(|sep| phrase.split_once(sep).map(|(_, name)| name))
        .unwrap_or(phrase);
    Some((end - traveled, street))
}

fn travel(progress: f32) -> (usize, f32, f32, f32) {
    let mut lengths = [0_f32; 7];
    for (d, pair) in lengths.iter_mut().zip(POINTS.windows(2)) {
        let [lat, lon] = pair[0];
        let diff = vec2(
            ((pair[1][1] - lon) * 88000.) as f32,
            ((pair[1][0] - lat) * 111000.) as f32,
        );
        *d = diff.length();
    }
    let total = lengths.iter().sum::<f32>();
    let mut distance = progress.clamp(0., 1.) * total;
    for (i, &d) in lengths.iter().enumerate() {
        if distance < d || i + 1 == lengths.len() {
            return (i, (distance / d).min(1.), (d - distance).max(0.), total);
        }
        distance -= d;
    }
    unreachable!()
}

impl Scene<'_> {
    fn route(&self, n: usize, age: f32) {
        let Self {
            p,
            r,
            prefs,
            player,
            time,
            ..
        } = *self;
        let tilt = prefs.tilt;
        let full = prefs.expanded && !self.sample;
        let h = r.height().min(r.width() * 0.97 / 1.88);
        let map = if full {
            r
        } else {
            Rect::from_center_size(r.center(), vec2(1.88 * h, h))
        };
        let u = (map.height() / 420.).min(map.width() / 780.);
        let rad = if full { 0. } else { 20. * u };
        let start = player.lines[0].start;
        let duration = (player.duration - start).max(0.1);
        let progress = ((time - start) / duration).clamp(0., 1.);
        let line = &player.lines[n];
        let native: Option<Snapshot> = {
            #[cfg(all(target_os = "macos", not(test)))]
            if !self.sample && !self.capture {
                snapshot(
                    p,
                    tilt,
                    if player.demo {
                        8
                    } else {
                        (player.lines.len() % 10) as u32
                    },
                )
            } else {
                None
            }
            #[cfg(any(not(target_os = "macos"), test))]
            None
        };
        let goal = ((line.end - start) / duration).clamp(progress, 1.);
        let (points, seg, t, meters, total, place, finish) = if let Some(snapshot) = &native {
            let path = &snapshot.points;
            let (seg, t, meters, total) = walk_at(path, progress);
            let xy = |v: &[f64; 3]| vec2(v[0] as f32, v[1] as f32);
            let dot = lerp(xy(&path[seg])..=xy(&path[seg + 1]), t);
            let scale = (map.width() / 1.5).max(map.height()) * 2.;
            let size = vec2(1.5, 1.) * scale;
            let span = map.size() / size;
            let origin = (dot - span * vec2(0.60, 0.59)).clamp(Vec2::ZERO, Vec2::splat(1.) - span);
            let uv = Rect::from_min_size(origin.to_pos2(), span);
            p.add(
                epaint::RectShape::filled(map, rad.round() as u8, W)
                    .with_texture(snapshot.texture.id(), uv),
            );
            let pts = path
                .iter()
                .map(|pt| map.min + (xy(pt) - origin) * size)
                .collect::<Vec<_>>();
            let (j, end, ..) = walk_at(path, goal);
            let finish = pts[j].lerp(pts[j + 1], end);
            let (meters, place) =
                instruction(&snapshot.turns, progress * total).unwrap_or((meters, "San Francisco"));
            (pts, seg, t, meters, total, place, finish)
        } else {
            let (seg, t, meters, total) = travel(progress);
            let path = [
                vec2(1., 3.),
                vec2(1., -2.),
                vec2(-1., -2.),
                vec2(-1., 2.),
                vec2(0., 2.),
                vec2(0., 0.),
                vec2(-1., 0.),
                vec2(-1., -1.),
            ]
            .map(|v| vec2(v.x * 0.265 - v.y * 0.024, v.y * 0.139 + v.x * 0.041));
            let focus = lerp(path[seg]..=path[seg + 1], t) - vec2(0.1, 0.10);
            city(p, map, rad, focus, tilt, false);
            let pts = path.map(|v| {
                let d = v - focus;
                map.center()
                    + vec2(d.x * if tilt { 1. + d.y * 0.24 } else { 1. }, d.y) * map.height()
            });
            let (j, end, ..) = travel(goal);
            let finish = pts[j].lerp(pts[j + 1], end);
            (pts.to_vec(), seg, t, meters, total, STREETS[seg], finish)
        };
        let p = &p.with_clip_rect(map.intersect(p.clip_rect()));
        let current = points[seg].lerp(points[seg + 1], t);
        let mut route = vec![current];
        route.extend_from_slice(&points[seg + 1..]);
        let mut past = points[..=seg].to_vec();
        past.push(current);
        p.add(Shape::line(past, Stroke::new(6. * u, unpack(0x537396))));
        for (w, c) in [(10., 0x154d99), (6., 0x2293ff)] {
            p.add(Shape::line(route.clone(), Stroke::new(w * u, unpack(c))));
        }
        let pulse = (time * 0.83).rem_euclid(1.);
        p.circle_filled(
            current,
            (16. + pulse * 28.) * u,
            alpha(BLUE, 0.4 * (1. - pulse)),
        );
        let drop = spring(age, 0.44, 0.63);
        let bounds = map.shrink(18. * u);
        let mut pin = bounds.clamp(finish - vec2(0., (25. + 42. * (1. - drop)) * u));
        if pin.distance(current) < 26. * u {
            let side = if current.x < map.center().x { 1. } else { -1. };
            pin.x = current.x + side * 26. * u;
        }
        let red = unpack(0xff453a);
        p.add(Shape::convex_polygon(
            vec![
                pin + vec2(-9., 8.) * u,
                pin + vec2(0., 24.) * u,
                pin + vec2(9., 8.) * u,
            ],
            red,
            Stroke::NONE,
        ));
        p.circle_filled(pin, 16. * u, red);
        symbol(p, pin, "mappin", 16. * u, W);
        p.circle_filled(current, 10. * u, W);
        p.circle_filled(current, 7.5 * u, BLUE);
        let lyric = Lyrics::new(p, line, 0..line.words.len(), 0, 26., vec2(226., 86.));
        let head = Rect::from_min_size(
            map.min + vec2(14., 14.) * u,
            vec2(296., lyric.size.y + 47.) * u,
        );
        let glass_color = Color32::from_rgba_premultiplied(27, 29, 34, 231);
        glass(p, head, 18. * u, glass_color);
        let turn = if seg + 2 < points.len() {
            (points[seg + 1] - points[seg])
                .normalized()
                .rot90()
                .dot((points[seg + 2] - points[seg + 1]).normalized())
        } else {
            0.
        };
        let dir = if t < 0.65 || turn.abs() < 0.25 {
            "arrow.up"
        } else if turn > 0. {
            "arrow.turn.up.left"
        } else {
            "arrow.turn.up.right"
        };
        symbol(p, head.min + vec2(29., 32.) * u, dir, 32. * u, W);
        lyric.draw(p, head.min + vec2(58., 12.) * u, line, time, u);
        let info = format!("{} m   {}", (meters / 10.).round() as i32 * 10, place);
        let info_ink = ink::word(p, &info, 8);
        caption(
            p,
            head.left_bottom() + vec2(58. + (info_ink.em.x * 8.).min(112.), -20.) * u,
            &info,
            16. * u,
            false,
            alpha(W, 0.77),
            222. * u,
        );
        let remaining = (player.duration - time).max(0.);
        let foot =
            Rect::from_min_size(map.left_bottom() + vec2(16., -80.) * u, vec2(254., 64.) * u);
        glass(p, foot, 18. * u, glass_color);
        for (i, (title, value)) in [
            ("arrival", clock(remaining, self.sample || self.capture)),
            ("min", elapsed(remaining.round())),
            ("km", format!("{:.1}", (1. - progress) * total * 0.001)),
        ]
        .iter()
        .enumerate()
        {
            let c = foot.min + vec2(43. + i as f32 * 84., 34.) * u;
            caption(p, c - vec2(0., 9. * u), value, 21. * u, true, W, 76. * u);
            caption(
                p,
                c + vec2(0., 12. * u),
                title,
                13. * u,
                false,
                alpha(W, 0.65),
                74. * u,
            );
        }
        let brand = map.right_bottom() - vec2(33., 18.) * u;
        symbol(p, brand - vec2(20. * u, 0.), "applelogo", 11. * u, W);
        caption(p, brand, "Maps", 11. * u, true, W, 39. * u);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_keeps_each_word_once_and_avoids_singleton_endings() {
        for (text, ranges) in [
            ("one two three four five six seven", vec![0..3, 3..5, 5..7]),
            ("one two, three", Vec::from_iter(std::iter::once(0..3))),
            ("一 二 三 四 五 六 七 八", vec![0..5, 5..8]),
        ] {
            let line = Line::demo(1., text);
            assert_eq!(phrases(&line.words), ranges);
        }
        let lines = [
            Line::demo(0.8, "one two three"),
            Line::demo(3., "pay my rent"),
            Line::demo(36., "new day"),
        ];
        let kinds: Vec<_> = plan(10, &lines).into_iter().map(|it| it.kind).collect();
        assert_eq!(kinds, [Card, Pay, Card]);
    }

    #[test]
    fn notifications_retain_glances_and_only_stack_neighbouring_banners() {
        let lines = [
            Line::demo(0.8, "some words"),
            Line::demo(2.7, "can you hear"),
            Line::demo(4.4, "one"),
            Line::demo(6.1, "two"),
            Line::demo(31., "some more words"),
        ];
        let items = plan(12, &lines);
        let kinds: Vec<_> = items.iter().map(|it| it.kind).collect();
        assert_eq!(kinds, [Widget, Siri, Banner, Banner, Glance, Widget]);
        assert_eq!(items[2].stack, 0);
        assert!(items[3].stack <= 1);
        assert_eq!(items[4].start, lines[3].end + 1.);
    }

    #[test]
    fn location_cards_use_known_presets() {
        for (index, word) in ["city", "sea", "home", "road", "plane", "mountain"]
            .into_iter()
            .enumerate()
        {
            let words = [word.to_string()];
            assert_eq!(place(&words), Some(index));
            assert!(index < PLACES.len());
        }
        assert_eq!(place(&["blue".to_string()]), None);
    }

    #[test]
    fn arrival_uses_the_local_hour_and_minute() {
        assert_eq!(hour_minute(8), "12:08");
        assert_eq!(hour_minute(13 * 60 + 42), "1:42");
        assert_eq!(hour_minute(23 * 60 + 58), "11:58");
    }

    #[test]
    fn shaped_words_fit_their_boxes_and_reveal_only_at_their_time() {
        let ctx = Context::default();
        let input = RawInput::default();
        let timing = Line::demo(1., "first second third");
        for count in 0..=3 {
            let out = ctx.run(input.clone(), |ctx| {
                let p = ctx.layer_painter(LayerId::background());
                let bounds = vec2(218., 57.);
                for text in [
                    "combining e\u{301} marks नमस्ते",
                    "سطر طويل من الكلمات",
                    &"W".repeat(160),
                    &"word ".repeat(80),
                ] {
                    let line = Line::demo(0., text);
                    let body = Lyrics::new(&p, &line, 0..line.words.len(), 8, 24., bounds);
                    assert!(body.size.x <= bounds.x + 0.01 && body.size.y <= bounds.y + 0.01);
                    for (_, center, run) in &body.words {
                        let ink = Rect::from_center_size(center.to_pos2(), run.em * body.em);
                        assert!(
                            Rect::from_min_size(Pos2::ZERO, bounds)
                                .expand(0.01)
                                .contains_rect(ink)
                        );
                    }
                }
                let body = Lyrics::new(&p, &timing, 0..3, 8, 17., bounds);
                body.draw(&p, pos2(40., 40.), &timing, timing.word_start(count), 1.);
            });
            assert_eq!(out.shapes.len(), count);
        }
    }

    #[test]
    fn notifications_during_intro_and_instrumental_breaks() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, Some("test.png".into()));
        app.player.lines = vec![
            Line::demo(20., "new beginning"),
            Line::demo(40., "second line"),
        ];
        app.player.demo = false;
        app.player.duration = 43.;
        app.prefs.style = 12;
        for t in [8., 26.] {
            app.player.pos = t;
            let out = ctx.run(RawInput::default(), |ctx| {
                app.scene(
                    &ctx.layer_painter(LayerId::background()),
                    center(400., 300., 660., 320.),
                    12,
                    false,
                );
            });
            assert!(out.shapes.len() > 6, "missing notification at {t}");
        }
    }

    #[test]
    fn walking_route_uses_distance_and_handles_duplicate_vertices() {
        let points = [
            [0., 0., 0.],
            [0.1, 0., 25.],
            [0.1, 0., 25.],
            [0.1, 1., 100.],
        ];
        assert_eq!(walk_at(&points, 0.125), (0, 0.5, 12.5, 100.));
        assert_eq!(walk_at(&points, 0.25), (2, 0., 75., 100.));
        assert_eq!(walk_at(&points, 1.), (2, 1., 0., 100.));
    }

    #[test]
    fn map_shows_distance_to_next_turn_instead_of_next_vertex() {
        let turns = [
            (16., "Walk on First Street".to_owned()),
            (80., "Turn left onto Second Street".to_owned()),
        ];
        assert_eq!(instruction(&turns, 12.), Some((4., "First Street")));
        assert_eq!(instruction(&turns, 16.), Some((64., "Second Street")));
        assert_eq!(instruction(&turns, 80.), None);
    }

    #[test]
    fn route_is_continuous_and_reaches_the_destination() {
        let mut prev = 0.;
        for frame in 0..=1000 {
            let (i, t, remaining, total) = travel(frame as f32 / 1000.);
            let pos = i as f32 + t;
            assert!(pos >= prev && pos - prev < 0.025 && remaining >= 0. && total > 1000.);
            prev = pos;
        }
        assert!((prev - STREETS.len() as f32).abs() < 0.001);
    }
}
