use super::*;
use crate::{ink::Ink, song::Line};
use std::ops::Range;

struct Glyph<'a> {
    text: &'a str,
    ink: Ink,
    x: f32,
}

// A cursively joined or Indic run must keep its contextual glyphs. Latin
// accents and emoji move as extended grapheme clusters.
fn glyphs<'a>(p: &Painter, s: &'a str, font: usize) -> Vec<Glyph<'a>> {
    let joined = s.chars().any(|c| {
        matches!(c as u32,
            0x590..=0x10ff | 0x1780..=0x18af | 0x1a00..=0x1cff |
            0xa800..=0xabff | 0xfb1d..=0xfefc | 0x11000..=0x11fff
        )
    });
    if joined || s.len() > 256 {
        let whole = ink::word(p, s, font);
        return vec![Glyph {
            text: s,
            x: whole.offset.x,
            ink: whole,
        }];
    }
    let mut offset = 0.;
    let mut result: Vec<_> = s
        .graphemes(true)
        .map(|text| {
            let ink = ink::word(p, text, font);
            let x = offset + ink.offset.x;
            offset += ink.advance;
            Glyph { text, ink, x }
        })
        .collect();
    let correction =
        (ink::advance(p, s, font) - offset) / (result.len().saturating_sub(1).max(1) as f32);
    for (i, g) in result.iter_mut().enumerate() {
        g.x += i as f32 * correction;
    }
    result
}

fn punctuation(s: &str) -> bool {
    s.ends_with([
        ',', '.', '!', '?', ':', ';', '…', '—', '।', '。', '，', '！', '？',
    ])
}

fn mark(p: &Painter, text: &str) -> Option<Ink> {
    let name = icon(text);
    (!name.is_empty())
        .then(|| ink::symbol(p, name))
        .filter(|v| v.aspect > 0.)
}

fn phrase_width(p: &Painter, words: &[String], font: usize, icons: bool) -> f32 {
    let mut w = 0.;
    for text in words {
        if w > 0. {
            w += 0.27;
        }
        if icons && !icon(text).is_empty() {
            w += 1.;
        }
        w += ink::advance(p, text, font);
    }
    w.max(0.1)
}

pub(super) fn break_cost(words: &[String], i: usize) -> f32 {
    if i == 0 {
        return 0.;
    }
    let before = &words[i - 1];
    let after = &words[i];
    let leading = "a an the my your his her our their its i we they he she i'm you're we're i'll i've \
        to of in on at by for from with into till until like than as and or but if when that's is \
        are was were be that no not don't can't won't gonna wanna so too very every this these those \
        el la los las un una de le les des du der die das ein eine y et und que mi tu";
    let trailing = "it me him them us up down out off away back too is am are was again";
    let mut cost = 0.;
    if leading
        .split_ascii_whitespace()
        .any(|w| w.eq_ignore_ascii_case(before))
    {
        cost += 0.6;
    }
    let next = after.trim_matches(|ch: char| ch.is_ascii_punctuation());
    if trailing
        .split_ascii_whitespace()
        .any(|w| w.eq_ignore_ascii_case(next))
    {
        cost += 0.25;
    }
    if punctuation(before) || before.ends_with(')') || after.starts_with('(') {
        cost -= 0.45;
    }
    cost
}

fn phrases(p: &Painter, line: &Line, font: usize, slot: bool, capacity: f32) -> Vec<Range<usize>> {
    let n = line.words.len();
    let mut cuts = vec![(0., 0); n + 1];
    for end in 1..=n {
        let mut best = f32::INFINITY;
        for start in end.saturating_sub(3)..end {
            let count = end - start;
            let cut = break_cost(&line.words, start);
            let penalty = if slot {
                let words = &line.words[start..end];
                let width = phrase_width(p, words, font, false)
                    + if words.iter().any(|w| !icon(w).is_empty()) {
                        1.2
                    } else {
                        0.
                    };
                [1.3, 0.55, 0.3][count - 1] + 5. * (0.74 - capacity / width).max(0.) + 0.6 * cut
            } else {
                // Silk chooses cuts by sung duration, independent of the viewport.
                let duration = line.word_start(end) - line.word_start(start);
                0.1 + if count == 1 { 0.7 } else { 0. } + 4. * (0.35 - duration).max(0.) + cut
            };
            let cost = cuts[start].0 + penalty;
            if cost < best || (!slot && cost == best) {
                best = cost;
                cuts[end] = (cost, start);
            }
        }
    }
    let mut parts = Vec::new();
    let mut end = n;
    while end > 0 {
        let start = cuts[end].1;
        parts.push(start..end);
        end = start;
    }
    parts.reverse();
    parts
}

impl Scene<'_> {
    pub(super) fn wall_text(&self, n: usize, accent: Color32) {
        let Self {
            p,
            r,
            player,
            prefs,
            time,
            ..
        } = *self;
        let font = prefs.font;
        let cap = ink::word(p, "H", font).em.y.max(0.5);
        let em = r.height() * 0.0565 / cap * prefs.scale;
        let pitch = em * cap * 1.74;
        let width = (r.height() * 1.92).min(r.width() * 0.86);
        let mut rows = Vec::new();
        let mut y = 0.;
        let mut cursor = 0.;
        let mut prev = 0.;
        let mut current = 0;
        let lines = &player.lines;
        for (num, line) in lines
            .iter()
            .enumerate()
            .take((n + 11).min(lines.len()))
            .skip(n.saturating_sub(11))
        {
            let mut i = 0;
            let mut part = 0;
            let wrapped: Vec<_> = line
                .words
                .iter()
                .map(|s| {
                    let text = s.trim_end_matches([',', '，']).to_uppercase();
                    let adv = ink::advance(p, &text, font);
                    (text, adv)
                })
                .collect();
            let limit = width / em;
            while i < line.words.len() {
                let first = i;
                let mut len = 0.;
                while i < wrapped.len() {
                    let adv = wrapped[i].1;
                    let next = len + if i > first { 0.28 } else { 0. } + adv;
                    if i > first && next > limit * 0.8 {
                        break;
                    }
                    len = next;
                    i += 1;
                    if punctuation(&line.words[i - 1]) {
                        break;
                    }
                }
                let pause = i < wrapped.len() && punctuation(&line.words[i - 1]);
                if !pause && i < wrapped.len() && i > first + 2 {
                    let mut best = f32::INFINITY;
                    let mut run = 0.;
                    for (j, (_, adv)) in wrapped[first..i].iter().enumerate() {
                        run += adv + if j > 0 { 0.28 } else { 0. };
                        let at = first + j + 1;
                        let score = (run / limit - 0.33).abs()
                            + break_cost(&line.words, at)
                            + if j == 0 { 0.3 } else { 0. };
                        if score < best {
                            best = score;
                            i = at;
                            len = run;
                        }
                    }
                }
                let count = i - first;
                let mode = if pause || part > 0 && !punctuation(&line.words[first - 1]) {
                    2
                } else if i < wrapped.len() && len > limit * 0.35 && count > 1 {
                    3
                } else if i < wrapped.len() || len > limit * 0.70 {
                    1
                } else {
                    0
                };
                let start = line.word_start(first);
                if start <= time {
                    let scroll = ease((time - start) / if part == 0 { 0.48 } else { 0.34 });
                    cursor = lerp(prev..=y, scroll);
                    prev = y;
                    current = rows.len();
                }
                rows.push((num, mode, first, wrapped[first..i].to_vec(), len, y));
                part += 1;
                y += pitch;
            }
            if part > 1 {
                y += pitch;
            }
        }
        for (row, (num, mode, first, words, len, y)) in rows.into_iter().enumerate() {
            let dy = y - cursor;
            let opacity = ease((0.51 - dy.abs() / r.height()) / 0.15);
            if opacity <= 0. {
                continue;
            }
            let size = em.min(width / len.max(0.1));
            let spare = (width - size * len).max(0.);

            let space = 0.28 * size
                + if mode == 2 && words.len() > 1 {
                    spare / (words.len() - 1) as f32
                } else {
                    0.
                };
            let mut cursor_x = r.center().x - width * 0.5 + if mode == 1 { spare } else { 0. };
            let line = &lines[num];
            let rtl = right_to_left(&line.words);
            let baseline = r.center().y + dy + cap * size * 0.5;
            for (i, (text, adv)) in words.iter().enumerate() {
                let j = i + first;
                let x = word_left(cursor_x, adv * size, r.center().x, rtl);
                let age = time - line.word_start(j);
                let span = (line.word_start(j + 1) - line.word_start(j)).max(0.05);
                let list = glyphs(p, text, font);
                let step = (span * 0.70 / list.len().max(1) as f32).clamp(0.016, 0.045);
                for (k, g) in list.iter().enumerate() {
                    let t = age - step * k as f32;
                    let regular = if t < 0. {
                        Some(ink::word(p, g.text, font + 8))
                    } else {
                        None
                    };
                    let ch = regular.as_ref().unwrap_or(&g.ink);
                    let weight = ease((t - 0.09) / 0.155);
                    let pulse = (PI * (t / 0.25).clamp(0., 1.)).sin();
                    let col = if t < 0. {
                        prefs.colors[2]
                    } else if row < current {
                        accent
                    } else {
                        prefs.colors[1].lerp_to_gamma(accent, weight)
                    };
                    let c = pos2(
                        x + g.x * size,
                        baseline + ch.offset.y * size - size * 0.09 * pulse,
                    );
                    ch.draw(
                        p,
                        c,
                        size * ch.em.y * (1. + 0.15 * pulse),
                        alpha(col, opacity),
                        0.,
                    );
                }
                cursor_x += adv * size + space;
                if mode == 3 && i + 2 == words.len() {
                    cursor_x += spare * 0.67;
                }
            }
        }
    }

    pub(super) fn kinetic(&self, n: usize, word: usize, accent: Color32) {
        let slot = self.id == 15;
        let line = &self.player.lines[n];
        let em = self.r.height() * self.prefs.scale * if slot { 0.197 } else { 0.157 };
        let capacity = self.r.width() * 0.86 / em;
        let parts = phrases(self.p, line, self.prefs.font, slot, capacity);
        let word = if slot {
            line.progress(self.time + 0.058).0
        } else {
            word
        };
        let k = parts.partition_point(|r| r.end <= word);
        let active = &parts[k];
        let age = self.time - line.word_start(active.start) + if slot { 0.058 } else { 0. };
        if !slot || age < 0.42 {
            let previous = if k > 0 {
                Some((line, parts[k - 1].clone()))
            } else if n > 0 && self.time < self.player.lines[n - 1].end + 0.95 {
                let prev = &self.player.lines[n - 1];
                phrases(self.p, prev, self.prefs.font, slot, capacity)
                    .pop()
                    .map(|last| (prev, last))
            } else {
                None
            };
            if let Some((prev, range)) = previous {
                if slot {
                    self.reel(prev, range, em, accent, Some(age))
                } else {
                    // Keep both rows legible through the last sustained word.
                    let fade = if k > 0 && active.end == line.words.len() {
                        let lead = if n + 1 == self.player.lines.len() {
                            0.19
                        } else {
                            0.39
                        };
                        age.min(self.time - line.end + lead)
                    } else {
                        age
                    };
                    self.smooth_row(prev, range, em, accent, Some(fade), 0.)
                }
            }
        }
        if slot {
            self.reel(line, active.clone(), em, accent, None)
        } else {
            self.smooth_row(line, active.clone(), em, accent, None, 0.)
        }
    }

    fn reel(&self, line: &Line, range: Range<usize>, em: f32, accent: Color32, out: Option<f32>) {
        let Self {
            p, r, prefs, time, ..
        } = *self;
        let font = prefs.font;
        let words = &line.words[range.clone()];
        let rtl = right_to_left(words);
        let time = time + 0.058;
        let width = phrase_width(p, words, font, false) + 1.22;
        let size = em
            .min(r.width() * 0.9 / width)
            .min(r.height() * 1.72 / width);
        let left = r.center().x - (r.height() * 0.766).min(r.width() * 0.45);
        let top = r.center().y;
        let baseline = top + ink::word(p, "H", font).em.y * size * 0.5;
        let chars = words
            .iter()
            .map(|s| s.graphemes(true).count())
            .sum::<usize>()
            .max(1);
        // The symbol is a separate reel, so it can stay put through a text cut.
        if out.is_none() {
            let time = self.time;
            let lines = &self.player.lines;
            let mut recent = lines[..lines.partition_point(|l| l.start <= time)]
                .iter()
                .rev()
                .take(2)
                .flat_map(|l| l.words.iter().zip(&l.times).rev())
                .filter(|(s, at)| {
                    **at as f32 <= time && s.chars().count() > 2 && !icon(s).is_empty()
                });
            if let Some((now, at)) = recent.next() {
                let entry = spring(time - *at as f32, 0.18, 0.71);
                let origin = pos2(
                    word_left(left, em * 0.90, r.center().x, rtl) + em * 0.45,
                    top,
                );
                let h = 0.9 * em.min(r.width() * 0.11);
                if entry < 1.
                    && let Some((prev, _)) = recent.next()
                {
                    symbol(
                        p,
                        origin + vec2(0., h * entry),
                        icon(prev),
                        h,
                        alpha(prefs.colors[1], 1. - entry),
                    );
                }
                symbol(
                    p,
                    origin + vec2(0., h * (entry - 1.)),
                    icon(now),
                    h,
                    alpha(prefs.colors[1], entry.min(1.)),
                );
            }
        }
        let mut cursor_x = left + 1.22 * size;
        let mut index = 0;
        for i in range {
            let s = &line.words[i];
            let advance = ink::advance(p, s, font);
            let x = word_left(cursor_x, advance * size, r.center().x, rtl);
            let list = glyphs(p, s, font);
            let start = line.word_start(i);
            let span = line.word_start(i + 1) - start;
            let step = (0.55 * span / list.len().max(1) as f32).clamp(0.005, 0.042);
            let age = time - start;
            let boxed = word_value(line.times[i], 0xb23ddbf35ec6d82d) < 0.12;
            if boxed {
                let amount = ease(age / 0.15) * (1. - ease(out.unwrap_or(0.) / 0.17));
                let box_w = (advance + 0.12) * size * amount;
                p.rect_filled(
                    Rect::from_center_size(
                        pos2(
                            word_left(cursor_x - size * 0.06, box_w, r.center().x, rtl)
                                + box_w * 0.5,
                            top,
                        ),
                        vec2(box_w, size * 1.12),
                    ),
                    0,
                    alpha(prefs.colors[1], amount),
                );
            }
            for (j, g) in list.iter().enumerate() {
                let t = age - step * j as f32;
                let drop = out.map_or(0., |v| {
                    ease((v + 0.028 - index as f32 * 0.105 / chars as f32) / 0.113)
                });
                index += 1;
                if t < 0. || drop >= 1. {
                    continue;
                }
                let phase = spring(t, 0.294, 0.39);
                let weight = ease(t / 0.082) * (1. - drop);
                let blur = (0.07 * (1. - ease(t / 0.13))).max(0.06 * drop);
                let c = pos2(
                    x + g.x * size,
                    baseline + size * (g.ink.offset.y + (phase - 1.) * 1.08 + drop * 1.32),
                );
                let color = if boxed {
                    contrast(prefs.colors[1])
                } else {
                    accent
                };
                g.ink.draw(
                    p,
                    c,
                    size * g.ink.em.y,
                    alpha(
                        color.lerp_to_gamma(W, (-((t - 0.4) * 26.).powi(2)).exp() * 0.85),
                        weight,
                    ),
                    blur,
                );
            }
            cursor_x += size * (advance + 0.27);
        }
    }

    pub(super) fn butter(&self, n: usize, k: usize, accent: Color32) {
        let line = &self.player.lines[n];
        let first = k / 12 * 12;
        let end = (first + 12).min(line.words.len());
        let next = if end < line.words.len() {
            Some(line.word_start(end))
        } else {
            self.player.lines.get(n + 1).map(|next| next.start)
        };
        // Dissolve before the new line so two phrases never share the same baseline.
        let exit = next
            .filter(|at| *at - self.time < 0.18)
            .map(|at| (self.time - at + 0.18) * 1.55);
        self.butter_rows(line, first..end, accent, exit);
    }

    fn butter_rows(&self, line: &Line, part: Range<usize>, accent: Color32, exit: Option<f32>) {
        let h = self.r.height();
        let width = self.r.width() * 0.80;
        let advances: Vec<_> = part
            .clone()
            .map(|i| phrase_width(self.p, &line.words[i..=i], self.prefs.font, true))
            .collect();
        let em = h * 0.174 * self.prefs.scale;
        let mut rows = Vec::new();
        let mut i = 0;
        let mut longest = 0_f32;
        while i < part.len() {
            let first = i;
            let mut w = advances[i];
            i += 1;
            while i < part.len() {
                let next = w + 0.27 + advances[i];
                if rows.len() < 2 && next * em > width {
                    break;
                }
                w = next;
                i += 1;
            }
            rows.push(part.start + first..part.start + i);
            longest = longest.max(w);
        }
        let count = rows.len();
        let size = em
            .min(width / longest)
            .min(h * 0.86 / (count as f32 * 1.25));
        for (j, range) in rows.into_iter().enumerate() {
            let y = (j as f32 - 0.5 * (count - 1) as f32) * size * 1.05;
            self.smooth_row(line, range, size, accent, exit, y);
        }
    }

    fn smooth_row(
        &self,
        line: &Line,
        range: Range<usize>,
        em: f32,
        accent: Color32,
        out: Option<f32>,
        dy: f32,
    ) {
        let Self {
            p, r, prefs, time, ..
        } = *self;
        let silk = self.id == 18;
        let font = prefs.font;
        let rtl = right_to_left(&line.words[range.clone()]);
        let width = phrase_width(p, &line.words[range.clone()], font, true);
        let size = em.min(r.width() * 0.92 / width);
        let age = out.unwrap_or(time - line.word_start(range.start));
        let shift = ease(age / if silk { 0.21 } else { 0.3 });
        let (y, opacity, soften) = match (silk, out.is_some()) {
            (true, true) => {
                let fade = ease((age - 0.275) / 0.23);
                (-size * (0.92 + fade * 0.32), 1. - fade, 0.14 * fade)
            }
            (true, false) => {
                let lift = if range.end == line.words.len() {
                    if self
                        .player
                        .lines
                        .last()
                        .is_some_and(|last| std::ptr::eq(last, line))
                    {
                        0.
                    } else {
                        ease((time - line.end) / 0.23)
                    }
                } else {
                    ease((time - line.word_start(range.end) + 0.16) / 0.14)
                };
                (size * (0.1 - 1.02 * lift), 1., 0.)
            }
            (false, true) => (dy - size * 0.55 * shift, 1. - shift, shift * 0.19),
            (false, false) => (dy, 1., 0.),
        };
        let center = r.center() + vec2(0., y);
        let angle = (self.clock() * 0.9).sin() as f32 * if silk { 0.022 } else { 0.004 };
        let rotate = emath::Rot2::from_angle(angle);
        let baseline = ink::word(p, "H", font).em.y * 0.5;
        let shown = if silk {
            width
        } else {
            range
                .clone()
                .map(|i| {
                    let len = phrase_width(p, &line.words[i..=i], font, true)
                        + if i > range.start { 0.27 } else { 0. };
                    len * ease((time - line.word_start(i) + 0.08) / 0.19)
                })
                .sum()
        };
        let mut cursor_x = -shown * 0.5;
        let active = line.progress(time).0;
        for i in range {
            let t = time - line.word_start(i) - if silk { 0.04 } else { 0. };
            if t < 0. {
                break;
            }
            let s = &line.words[i];
            let mut weight = opacity;
            if silk && i < active {
                weight *= 0.85;
            }
            if let Some(icon) = mark(p, s) {
                let entry = spring(t + 0.035, 0.26, 0.68);
                let c = center
                    + rotate
                        * vec2(
                            word_left(cursor_x, 0.82, 0., rtl) + 0.41,
                            (1. - entry) * 0.4,
                        )
                        * size;
                let h = 0.94 * size / (icon.aspect * 0.83).max(1.);
                icon.draw_rotated(
                    p,
                    c,
                    h * (0.65 + 0.35 * entry),
                    alpha(prefs.colors[1], weight * ease((t + 0.04) / 0.13)),
                    soften.max(0.15 * (1. - ease((t + 0.03) / 0.16))),
                    angle + (1. - entry) * 0.22,
                );
                cursor_x += 1.;
            }
            let advance = ink::advance(p, s, font);
            let x = word_left(cursor_x, advance, 0., rtl);
            let list = glyphs(p, s, font);
            let duration = line.word_start(i + 1) - line.word_start(i);
            let step = (duration * 0.55 / list.len().max(1) as f32)
                .clamp(0.006, if silk { 0.045 } else { 0.036 });
            let boxed = !silk && word_value(line.times[i], 0x38cb11b03dd5def3) > 0.975;
            let wipe = if boxed && t > duration {
                let reveal = ease((t - duration) / 0.28);
                let run = ink::word(p, s, font);
                let sz = vec2((advance + 0.14) * reveal, run.em.y.max(0.72) + 0.44);
                let c = center
                    + rotate
                        * vec2(
                            word_left(cursor_x - 0.07, sz.x, 0., rtl) + sz.x * 0.5,
                            baseline + run.offset.y,
                        )
                        * size;
                let rect = Rect::from_center_size(c, sz * size);
                let mut mesh = Mesh::default();
                mesh.add_colored_rect(rect, alpha(accent, weight * reveal));
                mesh.rotate(rotate, c);
                p.add(mesh);
                Some(p.with_clip_rect(rect.intersect(p.clip_rect())))
            } else {
                None
            };
            for (j, g) in list.iter().enumerate() {
                let age = t - step * j as f32;
                if age <= 0. {
                    continue;
                }
                let enter = ease(age / if silk { 0.275 } else { 0.136 });
                let spring = spring(age, 0.32, if silk { 0.82 } else { 0.56 });
                let lift = (1. - spring) * if silk { 0.13 } else { 0.68 };
                let pos = vec2(x + g.x, baseline + g.ink.offset.y + lift);
                let c = center + rotate * pos * size;
                let shine = if silk {
                    0.55 * (-((age - 0.52) * 24.).powi(2)).exp()
                } else if !boxed {
                    0.22 * (-((age - 0.24) * 19.).powi(2)).exp()
                } else {
                    0.
                };
                let opacity = weight * ease(age / 0.10);
                let blur = soften.max((1. - enter) * 0.19);
                let turn = angle + (1. - spring) * if silk { 0.028 } else { -0.065 };
                let h = size * g.ink.em.y * (0.94 + spring * 0.06);
                g.ink.draw_rotated(
                    p,
                    c,
                    h,
                    alpha(accent.lerp_to_gamma(W, shine), opacity),
                    blur,
                    turn,
                );
                if let Some(mask) = &wipe {
                    g.ink
                        .draw_rotated(mask, c, h, alpha(contrast(accent), opacity), blur, turn);
                }
            }
            cursor_x += advance + 0.27;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stagger_respects_clusters_and_phrases_cover_the_line() {
        let ctx = Context::default();
        let _ = ctx.run(RawInput::default(), |ctx| {
            let p = ctx.layer_painter(LayerId::background());
            assert_eq!(glyphs(&p, "e\u{301}lan", 0).len(), 4);
            for joined in ["मुस्कान", "أصدقاء", "अँधेरा", "👩‍🚀"]
            {
                assert_eq!(glyphs(&p, joined, 0).len(), 1);
            }
            let short = Line::demo(0., "one two three");
            assert_eq!(phrases(&p, &short, 0, true, 20.), vec![0..3]);
            let mut quick = Line::demo(0., "red blue green white gold");
            for (times, cut) in [
                (vec![0., 0.08, 0.16, 0.48, 1.], 3),
                (vec![0., 0.08, 0.39, 1.35, 1.40], 2),
            ] {
                quick.times = times;
                for width in [0.01, 20.] {
                    assert_eq!(phrases(&p, &quick, 0, false, width), vec![0..cut, cut..5]);
                }
            }
            let cadence = Line::demo(0., "sing out, let the light");
            for slot in [false, true] {
                assert_eq!(phrases(&p, &cadence, 0, slot, 20.), vec![0..2, 2..5]);
            }
            for words in [
                "one",
                "two three",
                "hold the light, let the city turn",
                "दूर चले, धूप में मेरे सपने",
            ] {
                let line = Line::demo(0., words);
                for slot in [false, true] {
                    let ranges = phrases(&p, &line, 5, slot, 7.);
                    assert!(ranges.iter().all(|r| (1..=3).contains(&r.len())));
                    assert!(ranges.into_iter().flatten().eq(0..line.words.len()));
                }
            }
        });
    }
}
