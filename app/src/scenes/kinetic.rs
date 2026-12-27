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

// Work backwards so the last one or two words influence the previous cut.
fn phrases(p: &Painter, line: &Line, font: usize, slot: bool, capacity: f32) -> Vec<Range<usize>> {
    let n = line.words.len();
    let mut costs = vec![0_f32; n + 1];
    let mut stop = vec![0; n];
    for i in (0..n).rev() {
        let mut best = f32::INFINITY;
        let mut width = 0.;
        let mut has_icon = false;
        for j in i..(i + 3).min(n) {
            let s = &line.words[j];
            width += ink::advance(p, s, font) + if j > i { 0.27 } else { 0. };
            if !icon(s).is_empty() && (!slot || !has_icon) {
                width += if slot { 1.2 } else { 1. };
                has_icon = true;
            }
            let cut = if j + 1 == n || punctuation(s) {
                0.
            } else if matches!(
                s.to_lowercase().as_str(),
                "a" | "an"
                    | "the"
                    | "to"
                    | "of"
                    | "my"
                    | "your"
                    | "our"
                    | "in"
                    | "on"
                    | "and"
                    | "for"
                    | "is"
            ) {
                0.6
            } else {
                0.25
            };
            let penalty = if slot {
                [1.3, 0.55, 0.3][j - i] + 5. * (0.74 - capacity / width).max(0.) + 0.6 * cut
            } else {
                [0.9, 0.35, 0.4][j - i] + 4. * (1. - capacity / width).max(0.) + 0.7 * cut
            };
            let cost = costs[j + 1] + penalty;
            if cost < best {
                best = cost;
                stop[i] = j + 1;
            }
            if punctuation(s) {
                break;
            }
        }
        costs[i] = best;
    }
    let mut parts = Vec::new();
    let mut i = 0;
    while i < n {
        parts.push(i..stop[i]);
        i = stop[i];
    }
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
        let em = r.height() * 0.059 / cap * prefs.scale;
        let pitch = em * cap * 1.74;
        let width = (r.height() * 1.8).min(r.width() * 0.86);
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
            while i < line.words.len() {
                let first = i;
                let mut words = Vec::new();
                let mut len = 0.;
                while i < line.words.len() {
                    let text = line.words[i].to_uppercase();
                    let adv = ink::advance(p, &text, font);
                    if i > first && (len + adv + 0.28) * em > width {
                        break;
                    }
                    if i > first {
                        len += 0.28;
                    }
                    len += adv;
                    let cut = punctuation(&text);
                    words.push((text, adv));
                    i += 1;
                    if cut {
                        break;
                    }
                }
                let start = line.word_start(first);
                if start <= time {
                    let scroll = ease((time - start) / 0.34);
                    cursor = lerp(prev..=y, scroll);
                    prev = y;
                    current = rows.len();
                }
                rows.push((num, part, first, words, len, y));
                part += 1;
                y += pitch;
            }
            if part > 1 || num % 2 == 1 {
                y += pitch * 0.82;
            }
        }
        for (row, (num, part, first, words, len, y)) in rows.into_iter().enumerate() {
            let dy = y - cursor;
            let opacity = ease((0.51 - dy.abs() / r.height()) / 0.15);
            if opacity <= 0. {
                continue;
            }
            let size = em.min(width / len.max(0.1));
            let spare = (width - size * len).max(0.);
            let mode = (num * 2 + part * 2 + 1) % 3;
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
            }
        }
    }

    pub(super) fn kinetic(&self, n: usize, word: usize, accent: Color32) {
        let slot = self.id == 15;
        let line = &self.player.lines[n];
        let em = self.r.height() * self.prefs.scale * if slot { 0.21 } else { 0.155 };
        let capacity = self.r.width() * 0.86 / em;
        let parts = phrases(self.p, line, self.prefs.font, slot, capacity);
        let k = parts.partition_point(|r| r.end <= word);
        let active = &parts[k];
        let age = self.time - line.word_start(active.start);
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
                    self.smooth_row(prev, range, em, accent, Some(age), 0.)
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
        let has_icon = words.iter().any(|s| !icon(s).is_empty());
        let indent = if has_icon { 1.16 } else { 0. };
        let width = phrase_width(p, words, font, false) + indent;
        let size = em.min(r.width() * 0.90 / width);
        let left = r.center().x - size * width * 0.5;
        let top = r.center().y;
        let baseline = top + ink::word(p, "H", font).em.y * size * 0.5;
        let chars = words
            .iter()
            .map(|s| s.graphemes(true).count())
            .sum::<usize>()
            .max(1);
        if has_icon {
            let mut recent = range
                .clone()
                .rev()
                .filter(|&i| time >= line.word_start(i) && !icon(&line.words[i]).is_empty());
            if let Some(now) = recent.next() {
                let shift = ease((time - line.word_start(now)) / 0.19);
                let origin = pos2(
                    word_left(left, size * 0.90, r.center().x, rtl) + size * 0.45,
                    top,
                );
                let travel = if let Some(age) = out {
                    ease(age / 0.2)
                } else {
                    0.
                };
                if shift < 1.
                    && let Some(prev) = recent.next()
                {
                    symbol(
                        p,
                        origin + vec2(0., size * shift),
                        icon(&line.words[prev]),
                        0.81 * size,
                        alpha(prefs.colors[1], 1. - shift),
                    );
                }
                symbol(
                    p,
                    origin + vec2(0., size * (shift - 1. + travel)),
                    icon(&line.words[now]),
                    0.81 * size,
                    alpha(prefs.colors[1], shift * (1. - travel)),
                );
            }
        }
        let mut cursor_x = left + indent * size;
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
                    ease((v + 0.045 - index as f32 * 0.095 / chars as f32) / 0.19)
                });
                index += 1;
                if t < 0. || drop >= 1. {
                    continue;
                }
                let phase = spring(t, 0.34, 0.43);
                let weight = ease(t / 0.09) * (1. - drop);
                let blur = (0.16 * (1. - ease(t / 0.15))).max(0.15 * drop);
                let c = pos2(
                    x + g.x * size,
                    baseline + size * (g.ink.offset.y + (phase - 1.) * 1.08 + drop * 1.32),
                );
                let color = if boxed {
                    contrast(prefs.colors[1])
                } else {
                    accent
                };
                g.ink
                    .draw(p, c, size * g.ink.em.y, alpha(color, weight), blur);
            }
            cursor_x += size * (advance + 0.27);
        }
    }

    pub(super) fn butter(&self, n: usize, k: usize, accent: Color32) {
        let line = &self.player.lines[n];
        let first = k / 12 * 12;
        let age = self.time - line.word_start(first);
        if age < 0.31 && (first > 0 || n > 0) {
            let prev = if first > 0 {
                line
            } else {
                &self.player.lines[n - 1]
            };
            let end = if first > 0 { first } else { prev.words.len() };
            if self.time - prev.end < 0.8 {
                self.butter_rows(prev, (end - 1) / 12 * 12..end, accent, Some(age));
            }
        }
        self.butter_rows(
            line,
            first..(first + 12).min(line.words.len()),
            accent,
            None,
        );
    }

    fn butter_rows(&self, line: &Line, part: Range<usize>, accent: Color32, exit: Option<f32>) {
        let h = self.r.height();
        let width = self.r.width() * 0.92;
        let advances: Vec<_> = part
            .clone()
            .map(|i| phrase_width(self.p, &line.words[i..=i], self.prefs.font, true))
            .collect();
        let em = h * 0.155 * self.prefs.scale;
        let total = advances.iter().sum::<f32>() + part.len().saturating_sub(1) as f32 * 0.27;
        let count = ((total * em / width).ceil() as usize)
            .clamp(1, 3)
            .min(part.len());
        let mut rows = Vec::new();
        let mut i = 0;
        let mut remain = total;
        let mut longest = 0_f32;
        for row in 0..count {
            let target = remain / (count - row) as f32;
            let first = i;
            let mut w = advances[i];
            i += 1;
            while i < part.len() - (count - row - 1) {
                let next = w + 0.27 + advances[i];
                if row + 1 < count && (next - target).abs() > (w - target).abs() {
                    break;
                }
                w = next;
                i += 1;
            }
            rows.push((part.start + first)..(part.start + i));
            longest = longest.max(w);
            remain -= w + 0.27;
        }
        let size = em
            .min(width / longest)
            .min(h * 0.86 / (count as f32 * 1.25));
        for (j, range) in rows.into_iter().enumerate() {
            let y = (j as f32 - 0.5 * (count - 1) as f32) * size * 1.23;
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
            (true, true) => (
                size * (0.39 - shift * 1.13),
                1. - 0.62 * shift,
                0.115 * shift,
            ),
            (true, false) => (size * (0.39 + (1. - shift) * 0.52), 1., 0.),
            (false, true) => (dy - size * 0.55 * shift, 1. - shift, shift * 0.19),
            (false, false) => (dy, 1., 0.),
        };
        let center = r.center() + vec2(0., y);
        let angle = (self.clock() * 0.9).sin() as f32 * if silk { 0.011 } else { 0.016 };
        let rotate = emath::Rot2::from_angle(angle);
        let baseline = ink::word(p, "H", font).em.y * 0.5;
        let mut cursor_x = -width * 0.5;
        let active = line.progress(time).0;
        for i in range {
            let t = time - line.word_start(i);
            if t < 0. {
                break;
            }
            let s = &line.words[i];
            let mut weight = opacity;
            if silk && i < active && out.is_none() {
                weight *= 0.75;
            }
            if let Some(icon) = mark(p, s) {
                let entry = spring(t, 0.3, 0.64);
                let c = center
                    + rotate
                        * vec2(
                            word_left(cursor_x, 0.82, 0., rtl) + 0.41,
                            (1. - entry) * 0.4,
                        )
                        * size;
                let h = 0.82 * size / icon.aspect.max(1.);
                icon.draw_rotated(
                    p,
                    c,
                    h * (0.65 + 0.35 * entry),
                    alpha(prefs.colors[1], weight * ease(t / 0.13)),
                    soften.max(0.15 * (1. - ease(t / 0.18))),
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
            let boxed = !silk && word_value(line.times[i], 0xb23ddbf35ec6d82d) < 0.14;
            if boxed {
                let reveal = ease(t / 0.17);
                let run = ink::word(p, s, font);
                let sz = vec2((advance + 0.14) * reveal, run.em.y.max(0.72) + 0.14);
                let c = center
                    + rotate
                        * vec2(
                            word_left(cursor_x - 0.07, sz.x, 0., rtl) + sz.x * 0.5,
                            baseline + run.offset.y,
                        )
                        * size;
                let rect = Rect::from_center_size(c, sz * size);
                let mut mesh = Mesh::default();
                mesh.add_colored_rect(rect, alpha(prefs.colors[1], weight * reveal));
                mesh.rotate(rotate, c);
                p.add(mesh);
            }
            for (j, g) in list.iter().enumerate() {
                let age = t - step * j as f32;
                if age <= 0. {
                    continue;
                }
                let enter = ease(age / if silk { 0.23 } else { 0.15 });
                let spring = spring(age, 0.32, if silk { 0.82 } else { 0.56 });
                let lift = (1. - spring) * if silk { 0.13 } else { 0.42 };
                let pos = vec2(x + g.x, baseline + g.ink.offset.y + lift);
                let c = center + rotate * pos * size;
                let color = if boxed {
                    contrast(prefs.colors[1])
                } else {
                    accent
                };
                let shine = if !silk && !boxed {
                    0.32 * (-((age - 0.15) * 15.).powi(2)).exp()
                } else {
                    0.
                };
                let color = alpha(color.lerp_to_gamma(W, shine), weight * ease(age / 0.10));
                let blur = soften.max((1. - enter) * 0.19);
                let turn = angle + (1. - spring) * if silk { 0.028 } else { -0.065 };
                g.ink.draw_rotated(
                    p,
                    c,
                    size * g.ink.em.y * (0.94 + spring * 0.06),
                    color,
                    blur,
                    turn,
                );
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
