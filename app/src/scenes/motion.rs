use super::*;

// A line is one tree, but a web or a constellation can span several lines.
#[derive(Clone, Copy)]
struct Word<'a> {
    text: &'a str,
    mark: &'static str,
    start: f64,
    end: f32,
}

impl<'a> Word<'a> {
    fn at(line: &'a song::Line, i: usize) -> Self {
        Self {
            text: &line.words[i],
            mark: line.marks[i],
            start: line.times[i],
            end: line.word_start(i + 1),
        }
    }

    fn duration(self) -> f32 {
        (self.end - self.start as f32).max(0.01)
    }

    fn progress(self, time: f32) -> f32 {
        ((time - self.start as f32) / self.duration().max(0.08)).clamp(0., 1.)
    }

    fn label(self, time: f32, reveal: f32) -> String {
        const LIMIT: usize = 28;
        let count = self.text.graphemes(true).count();
        if count <= LIMIT {
            return self.text.to_lowercase();
        }
        let phase = ((self.progress(time) - reveal) / (1. - reveal)).clamp(0., 1.);
        let start = (phase * (count - LIMIT) as f32).round() as usize;
        let mut run = self
            .text
            .graphemes(true)
            .skip(start)
            .take(LIMIT)
            .collect::<String>();
        if start > 0 {
            run.insert(0, '…');
        }
        if start + LIMIT < count {
            run.push('…');
        }
        run.to_lowercase()
    }
}

fn page(lines: &[song::Line], time: f32, size: usize) -> Vec<Word<'_>> {
    let (line, older) = lines.split_last().unwrap();
    let count = line.times.partition_point(|&start| start as f32 <= time);
    let total = count + older.iter().map(|l| l.words.len()).sum::<usize>();
    if total == 0 {
        return Vec::new();
    }
    let mut words: Vec<_> = (0..count)
        .rev()
        .map(|i| Word::at(line, i))
        .chain(
            older
                .iter()
                .rev()
                .flat_map(|l| (0..l.words.len()).rev().map(move |i| Word::at(l, i))),
        )
        .take((total - 1) % size + 1)
        .collect();
    words.reverse();
    words
}

fn cubic_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

fn kick(age: f32) -> f32 {
    (-age / 0.16).exp() * (age * 15.).cos()
}

fn direction(v: f32) -> f32 {
    if v < 0.5 { -1. } else { 1. }
}

const IDENTIFIER: Color32 = Color32::from_rgb(140, 166, 255);
const KEYWORD: Color32 = Color32::from_rgb(255, 59, 48);
const VARIABLE: Color32 = Color32::from_rgb(255, 166, 82);
const COMMENT: Color32 = Color32::from_rgb(158, 166, 179);

// Balance each line across rows of up to three words. Seven gives 3, 2, 2.
fn row_range(count: usize, index: usize) -> std::ops::Range<usize> {
    let rows = count.div_ceil(3);
    let boundary = |i: usize| i * (count / rows) + i.min(count % rows);
    boundary(index)..boundary(index + 1)
}

struct Row<'a> {
    words: Vec<Word<'a>>,
    last: bool,
}

fn code_rows(lines: &[song::Line], time: f32) -> Vec<Row<'_>> {
    let mut rows = Vec::with_capacity(3);
    for line in lines.iter().rev() {
        let count = line.words.len();
        let live = line.times.partition_point(|&start| start as f32 <= time);
        for i in (0..count.div_ceil(3).min(live.div_ceil(3) + 1)).rev() {
            let span = row_range(count, i);
            if span.start >= live {
                continue;
            }
            rows.push(Row {
                last: span.end == count,
                words: span.map(|j| Word::at(line, j)).collect(),
            });
            if rows.len() == 3 {
                return rows;
            }
        }
    }
    rows
}

// Keep combining marks with their base, and preserve symbol-only words.
fn identifier(raw: &str) -> String {
    let clean = raw
        .graphemes(true)
        .filter(|g| g.chars().any(char::is_alphanumeric))
        .collect::<String>();
    if clean.is_empty() {
        raw.to_lowercase()
    } else {
        clean.to_lowercase()
    }
}

fn syntax_color(token: &str) -> Color32 {
    match token {
        "i" | "if" | "im" | "ive" | "id" | "ill" => KEYWORD,
        "you" | "youre" | "your" | "youve" | "youll" | "u" | "ur" | "she" | "shes" | "he"
        | "hes" => VARIABLE,
        _ => IDENTIFIER,
    }
}

struct Glyph {
    ink: Option<ink::Ink>,
    x: f32,
    after: f32,
    at: f32,
    tint: Color32,
}

// Positions and advance widths are in ems. Layout includes unrevealed text so
// typing never moves already visible characters back and forth.
fn typeset(p: &Painter, row: &Row<'_>, time: f32) -> (Vec<Glyph>, f32) {
    let seed = row.words[0].start;
    let comment = word_value(seed, 0xa5237079a0a8caa1) < 0.12;
    let call = !comment && row.words.len() > 1 && word_value(seed, 0x23d3ff53da729613) < 0.5;
    let semi = row.last && !comment && word_value(seed, 0x9d46c996fb638f4d) < 0.65;
    let punct = alpha(IDENTIFIER, 0.75);
    let mut x = 0.;
    let mut glyphs = Vec::new();
    for (i, &word) in row.words.iter().enumerate() {
        let last = i + 1 == row.words.len();
        let start = word.start as f32;
        let span = word.duration().min(0.45);
        let text = identifier(word.text);
        let prefix = match (comment, i, call && last) {
            (true, 0, _) => "// ",
            (true, _, _) => " ",
            (_, 0, _) => "",
            (_, _, true) => "(",
            _ => ".",
        };
        let suffix = match (call && last, semi && last) {
            (true, true) => ");",
            (true, _) => ")",
            (_, true) => ";",
            _ => "",
        };
        let tint = if comment {
            alpha(COMMENT, 0.85)
        } else if call && last {
            Color32::WHITE
        } else {
            syntax_color(&text)
        };
        let mark = if comment { tint } else { punct };
        let count = prefix.len() + text.graphemes(true).count() + suffix.len();
        // Extremely long identifiers scroll with the cursor instead of
        // shrinking every line to a fraction of a pixel.
        let live = ((time - start) / span).clamp(0., 1.);
        let skip = ((live * count as f32) as usize).saturating_sub(36);
        let mut j = 0;
        for (part, color) in [(prefix, mark), (&text[..], tint), (suffix, mark)] {
            // Joining scripts need to be shaped as a single run. Reveal a
            // growing prefix and reserve the final width throughout.
            if part
                .chars()
                .any(|c| matches!(c as u32, 0x0590..=0x0dff | 0x1780..=0x17ff))
            {
                let letters: Vec<_> = part
                    .graphemes(true)
                    .skip(skip.saturating_sub(j))
                    .take(36)
                    .collect();
                let lo = j.max(skip);
                let shown = ((live * count as f32) as usize)
                    .saturating_sub(lo)
                    .min(letters.len());
                let width = ink::advance(p, &letters.concat(), 7);
                if shown > 0 {
                    let ink = ink::word(p, &letters[..shown].concat(), 7);
                    let rtl = part.chars().any(|c| matches!(c as u32, 0x0590..=0x08ff));
                    let left = if rtl { x + width - ink.advance } else { x };
                    glyphs.push(Glyph {
                        x: left,
                        after: if rtl { left - 0.78 } else { left + ink.advance },
                        ink: Some(ink),
                        at: start + span * (lo + 1) as f32 / count as f32,
                        tint: color,
                    });
                }
                j += part.graphemes(true).count();
                x += width;
                continue;
            }
            for g in part.graphemes(true) {
                j += 1;
                if j <= skip || j > skip + 36 {
                    continue;
                }
                let separator = matches!(g, "." | "(");
                let ink = (!g.trim().is_empty()).then(|| ink::word(p, g, 7));
                let advance = ink.as_ref().map_or(0.602, |v| v.advance.max(0.2));
                glyphs.push(Glyph {
                    ink,
                    x,
                    after: x + advance,
                    at: start
                        + span
                            * if separator {
                                0.83
                            } else {
                                j as f32 / count as f32
                            },
                    tint: color,
                });
                x += advance;
            }
        }
    }
    (glyphs, x)
}

impl Scene<'_> {
    pub(super) fn motion(&self, n: usize, accent: Color32) {
        let lines = &self.player.lines[..=n];
        if !self.r.is_positive() {
            return;
        }
        match self.id {
            4 | 5 => self.code(lines),
            6 => self.branches(&lines[n], accent),
            7 => self.web(&page(lines, self.time, 48), lines[n].word_start(0), accent),
            8 => self.constellation(&page(lines, self.time, 14), accent),
            _ => unreachable!(),
        }
    }

    fn code(&self, lines: &[song::Line]) {
        let rows = code_rows(lines, self.time);
        let Some(active) = rows.first() else { return };
        let seed = active.words[0].start;
        let age = (self.time - seed as f32).max(0.);
        let h = self.r.height();
        let w = self.r.width();
        let clock = self.clock();
        let line_start = lines.last().unwrap().times.first().copied().unwrap_or(seed);
        let slide = 1. - cubic_out((self.time - line_start as f32) / 0.24);
        let sign = direction(word_value(line_start, 0x980904ffe28abd15));
        let sway = vec2(
            (clock * 0.31).sin() as f32,
            (clock * 0.31 * 0.73 + 1.7).sin() as f32,
        );
        let jitter = |salt| 2. * word_value(seed, salt) - 1.;
        let center = self.r.center()
            + sway * (0.032 * h)
            + vec2(jitter(0x141ab18e8fe81f6b), jitter(0x117bcf43037bb64f)) * (0.045 * h)
            + vec2(0.35 * sign, 1.) * (0.46 * h * slide);
        let angle = (2.8 * (clock * 0.23).sin() as f32
            + 2.6 * jitter(0x902c5e1d3d4581c1)
            + 4. * sign * slide)
            .to_radians();
        let rotation = emath::Rot2::from_angle(angle);
        let base = (h * 0.12 * self.prefs.scale).min(h * 0.17);
        let pitch = base * 1.50;
        let pop = 1. + 0.1 * (-age / 0.32).exp();
        for (depth, row) in rows.iter().enumerate().rev() {
            let (glyphs, width) = typeset(self.p, row, self.time);
            let mark = if self.id == 5 {
                row.words
                    .iter()
                    .rev()
                    .filter(|w| w.start as f32 <= self.time)
                    .map(|w| w.mark)
                    .find(|name| !name.is_empty())
            } else {
                None
            };
            let before = word_value(seed, 0x2bb0a6367fb7d167) < 0.5;
            let icon_width = if mark.is_some() { 1.2 } else { 0. };
            let end_age = self.time - row.words.last().unwrap().end;
            let caption = depth == 0
                && row.last
                && end_age > 0.
                && word_value(seed, 0x21351d084e062cf7) < 0.22;
            let total = width + 0.68 + icon_width;
            let em = (base * [1., 0.8, 0.64][depth]).min(w * 0.8 / total) * pop;
            let y = ((rows.len() - 1) as f32 * 0.5 - depth as f32) * pitch * pop
                - if caption { 0.55 * em } else { 0. };
            let left = if before { icon_width } else { 0. };
            let origin = center + rotation * vec2((-0.5 * total + left) * em, y);
            let point = |v| origin + rotation * (v * em);
            let blur = h * (0.11 * slide + [0., 0.0075, 0.0185][depth]);
            if let Some(name) = mark {
                let icon = ink::symbol(self.p, name);
                let pos = point(vec2(if before { -0.75 } else { width + 1.43 }, 0.));
                let h = em * 0.9 / icon.aspect.max(1.);
                icon.draw_rotated(self.p, pos, h, VARIABLE, blur / h.max(0.01), angle);
            }
            if caption {
                let hour = 1 + (word_value(seed, 0x9d46c996fb638f4d) * 4.) as u32;
                let minute = (word_value(seed, 0x19587625a8c0f1a3) * 60.) as u32;
                let status = ink::word(self.p, &format!("seen {hour}:{minute:02} am"), 7);
                let center = point(vec2(total * 0.5 - left, 1.22));
                status.draw_rotated(
                    self.p,
                    center,
                    em * 0.36 * status.em.y,
                    alpha(COMMENT, 0.8 * (end_age / 0.3).min(1.)),
                    0.,
                    angle,
                );
            }
            let mut cursor = 0_f32;
            for g in glyphs {
                let elapsed = self.time - g.at;
                if depth == 0 && elapsed < 0. {
                    continue;
                }
                cursor = cursor.max(g.after);
                let Some(ink) = g.ink else { continue };
                let bloom = if depth == 0 {
                    (-elapsed / 0.1).exp()
                } else {
                    0.
                };
                let bump = 1. + 0.42 * bloom * (20. * elapsed).cos();
                let pos = point(vec2(g.x, 0.34) + ink.offset);
                let size = (ink.em.y * em * bump).max(0.01);
                if bloom > 0.02 {
                    ink.draw_rotated(self.p, pos, size, alpha(g.tint, 0.35 * bloom), 0.32, angle);
                }
                ink.draw_rotated(
                    self.p,
                    pos,
                    size,
                    alpha(g.tint, [1., 0.8, 0.6][depth]),
                    blur / size,
                    angle,
                );
            }
            if depth == 0 {
                let typing = row.words.iter().any(|word| {
                    let dt = self.time - word.start as f32;
                    (0. ..=word.duration().min(0.45)).contains(&dt)
                });
                let on = typing || (clock * std::f64::consts::TAU * 1.1).sin() > 0.;
                let color = alpha(KEYWORD, (if on { 1. } else { 0.12 }) * (1. - slide));
                let corners = [
                    vec2(0.22, -0.47),
                    vec2(0.22, 0.47),
                    vec2(-0.22, 0.47),
                    vec2(-0.22, -0.47),
                ];
                let path = (0..16)
                    .map(|i| {
                        let u = (i / 4) as f32 + (i % 4) as f32 / 3.;
                        point(
                            vec2(cursor + 0.39, 0.)
                                + corners[i / 4]
                                + Vec2::angled((u - 1.) * PI * 0.5) * 0.07,
                        )
                    })
                    .collect();
                self.p.add(Shape::convex_polygon(path, color, Stroke::NONE));
            }
        }
    }
}

// Keep node markers and strokes proportional when rendering a thumbnail.
fn unit(r: Rect) -> f32 {
    (r.height() / 442.).min(r.width() / 480.).max(0.12)
}

fn wave(time: f64, phase: f32) -> f32 {
    (time + phase as f64).sin() as f32
}

fn quadratic(from: Pos2, control: Pos2, to: Pos2, fraction: f32) -> Vec<Pos2> {
    (0..=14)
        .map(|j| {
            let u = fraction * j as f32 / 14.;
            from.lerp(control, u).lerp(control.lerp(to, u), u)
        })
        .collect()
}

fn ring(p: &Painter, pos: Pos2, radius: f32, age: f32, width: f32, color: Color32, growth: f32) {
    let v = (age * 1.2).fract();
    p.circle_stroke(
        pos,
        radius * (1. + growth * v),
        Stroke::new(width, alpha(color, 0.8 * (1. - v))),
    );
}

struct NodeLabel<'a> {
    word: Word<'a>,
    anchor: Pos2,
    offset: f32,
    size: f32,
    angle: f32,
    tint: Color32,
    symbol: Option<Color32>,
}

impl Scene<'_> {
    fn node_labels(&self, labels: Vec<NodeLabel<'_>>) {
        // Resolve crowded labels from newest to oldest. Keep the latest word
        // pinned to its node and move earlier ones a short distance if needed.
        let mut placed: Vec<Rect> = Vec::with_capacity(labels.len());
        let reveal = match self.id {
            6 => 0.63,
            7 => 0.47,
            _ => 0.,
        };
        for (i, label) in labels.iter().rev().enumerate() {
            let age = self.time - label.word.start as f32;
            let text = label.word.label(self.time, reveal);
            let font = ink::word(self.p, &text, self.prefs.font);
            if font.aspect == 0. {
                continue;
            }
            let icon = label.symbol.map_or("", |_| label.word.mark);
            let pad = if icon.is_empty() { 0. } else { 1.45 };
            let aspect = font.aspect + pad;
            let spring = 1. + 0.3 * (-age / 0.1).exp();
            let max_width = self.r.width() * if i == 0 { 0.82 } else { 0.37 };
            let scale = if self.id == 8 || label.size < self.r.height() * 0.04 {
                font.em.y.clamp(0.52, 1.)
            } else {
                1.
            };
            let h = (label.size * scale * spring)
                .min(max_width / aspect)
                .min(self.r.height() * 0.23);
            let size = vec2(aspect * h, h);
            let margin = self.r.size() * 0.025;
            let axis = Vec2::angled(label.angle);
            let extent = size * axis.x.abs() + vec2(size.y, size.x) * axis.y.abs();
            let bounds = self
                .r
                .shrink2(extent.min(self.r.size() * 0.9) * 0.5 + margin);
            let at = |dy| bounds.clamp(label.anchor + vec2(0., dy));
            let outer = at(label.offset);
            let inner = at(-label.offset);
            let gap = 0.58 * h + 4. * unit(self.r);
            // Turn inward before a clamped label can cover its own dot.
            let center = if (outer.y - label.anchor.y).abs() >= gap {
                outer
            } else {
                inner
            };
            let mut rect = Rect::from_center_size(center, extent);
            let mut visible = 1.;
            if placed.iter().any(|b| b.intersects(rect)) {
                let side = (center.y - label.anchor.y).signum();
                let options = [
                    at(-label.offset),
                    center + vec2(0., side * h * 1.28),
                    center - vec2(h * 1.28, 0.),
                    center + vec2(h * 1.28, 0.),
                ];
                if let Some(candidate) = options
                    .into_iter()
                    .filter(|pos| (pos.y - label.anchor.y).abs() >= gap)
                    .map(|pos| Rect::from_center_size(bounds.clamp(pos), extent))
                    .find(|r| placed.iter().all(|b| !b.intersects(*r)))
                {
                    rect = candidate;
                } else {
                    visible = 0.12;
                }
            }
            if visible > 0.5 {
                placed.push(rect.expand(h * 0.08));
            }
            visible *= (age / 0.1).clamp(0., 1.);
            let center = rect.center() + axis * (0.5 * pad * h);
            if i < 2 {
                let shadow =
                    Color32::from_black_alpha((0.78 * visible * label.tint.a() as f32) as u8);
                font.draw_rotated(
                    self.p,
                    center + vec2(0., h * 0.045),
                    h * 1.035,
                    shadow,
                    0.09,
                    label.angle,
                );
            }
            font.draw_rotated(
                self.p,
                center,
                h,
                alpha(label.tint, visible),
                0.,
                label.angle,
            );
            if let Some(color) = label.symbol {
                let mark = rect.center() - axis * (size.x * 0.5 - h * 0.55);
                symbol(self.p, mark, icon, h * 1.1, alpha(color, visible));
            }
        }
    }

    fn branches(&self, line: &song::Line, accent: Color32) {
        let t = self.time;
        let age = t - line.word_start(0);
        if line.words.is_empty() || age < 0. || t >= line.end + 0.8 {
            return;
        }
        let p = self.p;
        let seed = line.times[0];
        let h = self.r.height();
        let w = self.r.width();
        let u = unit(self.r);
        let clock = self.clock();
        let duration = (line.end - line.word_start(0)).max(0.1);
        let head = 1. - (1. - (age / duration).min(1.)).powi(2);
        let q = ((t - line.end) / 0.8).clamp(0., 1.);
        let fade = q * q * (3. - 2. * q);
        let phase = TAU * word_value(seed, 0x38cb11b03dd5def3);
        let rate = TAU * 2.6 * (0.8 + 0.4 * word_value(seed, 0xb4dcbe3eeb334149));
        let axis = Vec2::angled(TAU * word_value(seed, 0xf9e5da9b13ac0453));
        let center = self.r.center() + axis * (h * 0.014 * kick(age));
        let trunk = |v: f32| {
            let y = (phase + rate * v).sin()
                + 0.45 * wave(-clock * 0.8 * 2.3, 1.9 * phase + TAU * 2.35 * v)
                + 0.2 * wave(clock * 0.8 * 3.1, TAU * 3.65 * v);
            center + vec2(w * 0.78 * (v - 0.5), h * 0.06 * (PI * v).sin() * y)
        };
        let tail = head * fade;
        let path: Vec<_> = (0..=72)
            .map(|i| trunk(lerp(tail..=head, i as f32 / 72.)))
            .collect();
        p.add(Shape::line(path, Stroke::new(2. * u, alpha(accent, 0.85))));
        let tip = trunk(head);
        let radius = 4.5 * u * (1.1 + 0.1 * wave(clock * 3.4, 0.));
        let base = self.prefs.colors[1];
        p.circle_filled(tip, radius * 2., alpha(accent, 0.18 * (1. - fade)));
        p.circle_filled(tip, radius, alpha(base, 1. - fade));
        if age < 0.45 {
            let v = age / 0.45;
            p.circle_stroke(
                tip,
                (4.5 + 31.5 * v) * u,
                Stroke::new(u * 1.6, alpha(base, 0.8 * (1. - v))),
            );
        }

        let mut labels = Vec::new();
        let mean = duration / line.words.len() as f32;
        let shown = line.times.partition_point(|&start| start as f32 <= t);
        for i in shown.saturating_sub(48)..shown {
            let word = Word::at(line, i);
            let age = t - word.start as f32;
            let progress = word.progress(t);
            let fraction = (1. - fade) * cubic_out(progress);
            let recent = t < word.end + 0.15;
            let opacity = if recent { 1. } else { 0.38 };
            let mid = (word.start as f32 + word.end) * 0.5;
            let from = trunk(((mid - line.word_start(0)) / duration).clamp(0.04, 0.96));
            let up = (i % 2 == 0) ^ (word_value(word.start, 0xad00175c45ee05f5) >= 0.7);
            let sign = if up { -1. } else { 1. };
            let dx = 0.1 * w * (word_value(word.start, 0xa5237079a0a8caa1) * 2. - 1.);
            let dy = 0.26
                * h
                * sign
                * (0.75 + 0.5 * word_value(word.start, 0xa7c252c52d1533bd))
                * (1. - 0.35 * kick(age));
            let end = self
                .r
                .shrink2(self.r.size() * 0.025)
                .clamp(from + vec2(dx, dy));
            let curve = quadratic(from, from + vec2(0.9 * dx, 0.65 * dy), end, fraction);
            p.add(Shape::line(
                curve,
                Stroke::new(1.6 * u, alpha(accent, 0.7 * opacity)),
            ));
            if fraction <= 0.91 && !(progress >= 1. && fade < 0.5) {
                continue;
            }
            let dot = alpha(if recent { base } else { accent }, opacity * (1. - fade));
            let radius = 3. * u * (1. + 0.35 * (-age / 0.12).exp());
            p.circle_filled(end, radius, dot);
            if recent {
                ring(p, end, 3. * u, age, 1.8 * u, dot, 4.5);
            }
            let size = h
                * 0.034
                * self.prefs.scale
                * if recent { 1.75 } else { 1. }
                * if word.duration() >= 1.6 * mean {
                    2.9
                } else {
                    1.
                };
            labels.push(NodeLabel {
                word,
                anchor: end,
                offset: sign * (0.9 * size + 9.6 * u),
                size,
                angle: -8_f32.to_radians() * sign * kick(age),
                tint: alpha(if recent { accent } else { base }, opacity * (1. - fade)),
                symbol: Some(dot),
            });
        }
        self.node_labels(labels);
    }
}

// Increment used by the timestamp hash for successive layout decisions.
const HASH_STEP: u64 = 0xbf58476d1ce4e5b9;

fn star_positions(area: Rect, scale: f32, seed: f64) -> [Pos2; 14] {
    const STEPS: [f32; 12] = [
        1., 0.75, 1.25, 0.6, 1.4, 0.85, 1.15, 0.7, 1.3, 0.95, 1.5, 0.65,
    ];
    let h = area.height();
    let mut size = area.size() * (0.72 / scale.max(1.));
    size.x = size.x.min(3.4 * h);
    let rect = Rect::from_center_size(area.center(), size);
    let inner = rect.shrink(4_f32.min(0.2 * size.min_elem()));
    let hash = |i: u64| word_value(seed, HASH_STEP.wrapping_mul(i));
    let mut angle = hash(3) * TAU;
    let mut points = [Pos2::ZERO; 14];
    points[0] = rect.min + size * vec2(0.25 + 0.5 * hash(1), 0.25 + 0.5 * hash(2));
    for i in 0..13 {
        let length = 0.34 * h * (0.8 + 0.55 * hash(1000 + i as u64));
        let start = points[i];
        let clearance = |q: Pos2| {
            points[..=i]
                .iter()
                .map(|p| p.distance(q))
                .fold(f32::MAX, f32::min)
        };
        let mut best = f32::NEG_INFINITY;
        let mut next = start;
        let mut heading = angle;
        for (attempt, step) in STEPS.into_iter().enumerate() {
            let jitter = hash(900 + i as u64 * 13 + attempt as u64) - 0.5;
            let turn = if attempt == 0 {
                jitter * 170_f32.to_radians()
            } else {
                attempt as f32 * 2.399_963 + jitter * 0.6
            };
            let target = start + Vec2::angled(angle + turn) * (step * length);
            let q = inner.clamp(target);
            let distance = clearance(q);
            let score = distance.min(h * 0.33) - if inner.contains(target) { 0. } else { h * 0.22 };
            if score > best {
                best = score;
                next = q;
                heading = angle + turn;
            }
            if distance >= 0.22 * h && inner.contains(target) {
                break;
            }
        }
        // In a crowded viewport, scan the open spaces, favoring nearby ones.
        if clearance(next) < 0.22 * h {
            best = f32::NEG_INFINITY;
            for x in 0..14 {
                for y in 0..7 {
                    let q = inner.min
                        + inner.size() * vec2((x as f32 + 0.5) / 14., (y as f32 + 0.5) / 7.);
                    let score = clearance(q).min(0.352 * h)
                        - (q.distance(start) - 1.8 * length).max(0.) * 0.3;
                    if score > best {
                        best = score;
                        next = q;
                        heading = (q - start).angle();
                    }
                }
            }
        }
        points[i + 1] = next;
        angle = heading;
    }
    points
}

fn star(p: &Painter, center: Pos2, radius: f32, fill: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, fill);
    for i in 0..8 {
        let length = if i % 2 == 0 {
            radius
        } else {
            radius * 0.34 * std::f32::consts::SQRT_2
        };
        mesh.colored_vertex(center + Vec2::angled(i as f32 * PI * 0.25) * length, fill);
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 8);
    }
    p.add(mesh);
}

fn mean_duration(words: &[Word<'_>]) -> f32 {
    words.iter().map(|word| word.duration()).sum::<f32>() / words.len() as f32
}

fn recoil(h: f32, latest: Word<'_>, t: f32) -> Vec2 {
    let angle = word_value(latest.start, 0xf9e5da9b13ac0453) * TAU;
    Vec2::angled(angle) * (h * 0.014 * 0.6 * kick(t - latest.start as f32))
}

impl Scene<'_> {
    fn constellation(&self, words: &[Word<'_>], accent: Color32) {
        let Some(&latest) = words.last() else { return };
        let h = self.r.height();
        let u = unit(self.r);
        let seed = words[0].start;
        let clock = self.clock();
        let p = self.p;
        let base = self.prefs.colors[1];
        let area = self.r.translate(recoil(h, latest, self.time));
        let points = star_positions(area, self.prefs.scale, seed);
        for i in 500..526 {
            let hash = |offset| word_value(seed, HASH_STEP.wrapping_mul(i).wrapping_add(offset));
            let at = area.min + area.size() * vec2(hash(0), hash(0x80731057f2bb0b19));
            let sparkle = 0.6 + 0.4 * wave(clock * 0.8, hash(0x418dd942c8913079) * TAU);
            let radius = u * (1. + 1.2 * hash(0xc12488cce7d1121d)) * 0.5;
            p.circle_filled(at, radius, alpha(base, 0.14 * sparkle));
        }
        let pulse = if words.len() == 14 {
            1. + 0.5 * (PI * ((self.time - latest.end) / 0.8).clamp(0., 1.)).sin()
        } else {
            1.
        };
        let mean = mean_duration(words);
        let mut extra = 0;
        let mut labels = Vec::new();
        for (i, &word) in words.iter().enumerate() {
            let at = points[i];
            let age = self.time - word.start as f32;
            let progress = cubic_out(word.progress(self.time));
            let recent = self.time < word.end + 0.15;
            let held = word.duration() >= mean * 1.6;
            let intensity = (if recent { 1. } else { 0.55 }) * pulse;
            if i > 0 {
                let join = |start: Pos2| {
                    p.line_segment(
                        [start, start.lerp(at, progress)],
                        Stroke::new(1.6 * u, alpha(accent, 0.72 * intensity)),
                    );
                };
                join(points[i - 1]);
                if extra < 3
                    && let Some(&early) = points[..i - 1].iter().find(|q| q.distance(at) < 0.17 * h)
                {
                    join(early);
                    extra += 1;
                }
            }
            let tint = alpha(if recent { base } else { accent }, intensity);
            let twinkle = wave(
                clock * 1.4 * std::f64::consts::TAU,
                TAU * word_value(word.start, 0x2bb0a6367fb7d167),
            );
            let radius = u
                * progress
                * (1. - 0.35 * kick(age))
                * (1. + twinkle * 0.08)
                * if recent { 13.5 } else { 9. }
                * if held { 1.8 } else { 1. };
            if held && age < 0.5 {
                let v = (age / 0.3).min(1.);
                let from = at - vec2(0.8, 0.6) * (h * 0.22);
                p.line_segment(
                    [from, from.lerp(at, v)],
                    Stroke::new(u * 1.6, alpha(tint, 0.9 * (1. - age * 2.))),
                );
            }
            if radius > 0. {
                star(p, at, radius, tint);
                if recent {
                    ring(p, at, radius * 0.5, age, 2. * u, tint, 4.);
                }
            }
            let size = h
                * 0.032
                * self.prefs.scale
                * if recent { 1.8 } else { 1. }
                * if held { 2.4 } else { 1. };
            let side = if at.y < area.center().y { 1. } else { -1. };
            labels.push(NodeLabel {
                word,
                anchor: at,
                offset: side * (0.95 * size + 0.9 * radius),
                size,
                angle: -kick(age) * 8_f32.to_radians(),
                tint: alpha(if recent { accent } else { base }, intensity),
                symbol: None,
            });
        }
        self.node_labels(labels);
    }
}

#[derive(Clone, Copy)]
struct WebPoint {
    spoke: usize,
    ring: usize,
    axis: Vec2,
    offset: Vec2,
}

fn web_positions(seed: f64, radius: f32) -> [WebPoint; 48] {
    let phase = word_value(seed, 0x38cb11b03dd5def3) * TAU;
    let mut points = std::array::from_fn(|i| {
        let spoke = i / 4;
        let ring = i % 4;
        let jitter = word_value(seed, HASH_STEP.wrapping_mul(300 + spoke as u64)) - 0.5;
        let angle = phase + TAU * spoke as f32 / 12. + 0.09 * jitter;
        let axis = Vec2::angled(angle);
        let length = radius * [0.3, 0.55, 0.78, 1.][ring];
        let offset = axis * vec2(1.25, 1.) * length;
        WebPoint {
            spoke,
            ring,
            axis,
            offset,
        }
    });
    points.sort_by(|a, b| a.offset.x.total_cmp(&b.offset.x));
    points
}

// Grow each tapered leg or strand along its centerline, preserving the joints.
fn ribbon(p: &Painter, joints: &[(Pos2, f32)], phase: f32, fill: Color32, outline: Stroke) {
    if phase <= 0. {
        return;
    }
    // One pixel of coverage at each edge keeps the fine threads visible
    // when a gallery tile is smaller than the normal playback view.
    let fringe = 0.5 / p.ctx().pixels_per_point();
    let mut mesh = Mesh::default();
    let mut edge = [Vec::new(), Vec::new()];
    let length = phase.min(1.) * (joints.len() - 1) as f32;
    for j in 0..=length.ceil() as usize {
        let (mut center, mut radius) = joints[j];
        if j > 0 && j as f32 > length {
            let (prev, width) = joints[j - 1];
            let u = length.fract();
            center = prev.lerp(center, u);
            radius = lerp(width..=radius, u);
        }
        let from = joints[j.saturating_sub(1)].0;
        let to = joints[(j + 1).min(joints.len() - 1)].0;
        let normal = (to - from).normalized().rot90();
        let inner = normal * (radius - fringe).max(0.);
        let outer = normal * (radius + fringe);
        let center_fill = alpha(fill, (radius / fringe).min(1.));
        mesh.colored_vertex(center + outer, Color32::TRANSPARENT);
        mesh.colored_vertex(center + inner, center_fill);
        mesh.colored_vertex(center - inner, center_fill);
        mesh.colored_vertex(center - outer, Color32::TRANSPARENT);
        if outline.width > 0. {
            edge[0].push(center + normal * radius);
            edge[1].push(center - normal * radius);
        }
        if j > 0 {
            for k in 0..3 {
                let v = j as u32 * 4 + k;
                mesh.add_triangle(v - 4, v - 3, v);
                mesh.add_triangle(v - 3, v, v + 1);
            }
        }
    }
    p.add(mesh);
    if outline.width > 0. {
        for side in edge {
            p.add(Shape::line(side, outline));
        }
    }
}

fn spider(p: &Painter, center: Pos2, span: f32, angle: f32, fraction: f32, accent: Color32) {
    let body = (fraction / 0.08).min(1.);
    let rotation = emath::Rot2::from_angle(angle);
    let at = |x, y| center + rotation * vec2(x, y) * span;
    let outline = Stroke::new(0.009 * span, alpha(Color32::BLACK, 0.89));
    let fill = alpha(accent, 0.95);
    // Each leg has a narrow base, a sharp elbow and a curved, tapering tip.
    let legs = [
        [
            (0.04, -0.24),
            (0.32, -0.31),
            (0.46, -0.26),
            (0.50, -0.55),
            (0.30, -0.72),
        ],
        [
            (0.045, -0.17),
            (0.35, -0.22),
            (0.54, -0.27),
            (0.60, -0.49),
            (0.46, -0.65),
        ],
        [
            (0.052, -0.12),
            (0.29, -0.05),
            (0.55, 0.09),
            (0.55, 0.4),
            (0.53, 0.57),
        ],
        [
            (0.048, -0.08),
            (0.24, 0.03),
            (0.38, 0.22),
            (0.38, 0.51),
            (0.34, 0.66),
        ],
    ];
    for (i, leg) in legs.iter().enumerate() {
        for (side, sign) in [-1., 1.].into_iter().enumerate() {
            let start = 0.08 + (2 * i + side) as f32 * 0.1;
            let growth = cubic_out((fraction - start) / 0.2);
            if growth <= 0. {
                continue;
            }
            let points: [_; 21] = std::array::from_fn(|j| {
                let joint = if j <= 10 { 0 } else { 2 };
                let t = (j - joint * 5) as f32 * 0.1;
                let v = |k: usize| vec2(leg[k].0, leg[k].1);
                let q = v(joint) * (1. - t).powi(2)
                    + v(joint + 1) * (2. * t * (1. - t))
                    + v(joint + 2) * (t * t);
                let width = if joint == 0 {
                    0.022 - 0.012 * (PI * t).sin()
                } else {
                    0.032 * (1. - t) + 0.003
                };
                (at(sign * q.x, q.y), span * width)
            });
            ribbon(p, &points, growth, fill, outline);
        }
    }
    for sign in [-1., 1.] {
        for (x, y) in [(0.046, -0.38), (0.1, -0.365)] {
            let fang = [
                (at(0.044 * sign, -0.24), span * 0.018),
                (at(x * sign, y), span * 0.003),
            ];
            ribbon(p, &fang, (fraction - 0.05) / 0.08, fill, outline);
        }
    }
    let size = 0.7 + 0.3 * body;
    let torso = [
        (0., -0.25),
        (0.094, -0.175),
        (0.086, -0.02),
        (0., 0.236),
        (-0.084, -0.02),
        (-0.094, -0.175),
    ];
    let head = [
        (-0.085, -0.278),
        (0., -0.298),
        (0.085, -0.278),
        (0.13, -0.205),
        (0.088, -0.164),
        (-0.088, -0.164),
        (-0.13, -0.205),
    ];
    for path in [&torso[..], &head[..]] {
        let points = path.iter().map(|&(x, y)| at(x * size, y * size)).collect();
        p.add(Shape::convex_polygon(points, alpha(fill, body), outline));
    }
}

impl Scene<'_> {
    fn web(&self, words: &[Word<'_>], line_start: f32, accent: Color32) {
        let Some(&latest) = words.last() else { return };
        let h = self.r.height();
        let p = self.p;
        let base = self.prefs.colors[1];
        let u = unit(self.r);
        let radius = (0.46 * h).min(self.r.width() * 0.35);
        let center = self.r.center() + recoil(h, latest, self.time);
        let points = web_positions(words[0].start, radius);
        let mean = mean_duration(words);
        let fraction = (words.len() as f32 - 1. + cubic_out(latest.progress(self.time))) / 48.;
        spider(
            p,
            center,
            radius,
            1.6_f32.to_radians() * wave(self.clock() * 0.9, 0.),
            fraction,
            accent,
        );
        let mut labels = Vec::new();
        for (i, &word) in words.iter().enumerate() {
            let pt = points[i];
            let age = self.time - word.start as f32;
            let progress = cubic_out(word.progress(self.time));
            if progress <= 0. {
                continue;
            }
            let recent = self.time < word.end + 0.15;
            let current = word.start as f32 >= line_start;
            let opacity: f32 = (if recent { 1. } else { 0.50 }) * if current { 1. } else { 0.19 };
            let factor = 1. - 0.21 * kick(age);
            let offset = pt.offset * factor;
            let at = center + offset;
            let sag = pt.axis.rot90()
                * (0.05 * radius * if pt.spoke.is_multiple_of(2) { 1. } else { -1. });
            let spoke: [_; 13] = std::array::from_fn(|j| {
                let t = j as f32 / 12.;
                let pos = center + offset * t + sag * (PI * t).sin();
                (pos, u * 0.5 * (3.4 - 2.9 * t))
            });
            ribbon(
                p,
                &spoke,
                progress,
                alpha(accent, 1.8 * opacity.min(0.36)),
                Stroke::NONE,
            );
            for other in &points[..i] {
                if other.ring != pt.ring || !matches!(other.spoke.abs_diff(pt.spoke), 1 | 11) {
                    continue;
                }
                let to = center + other.offset;
                let mid = at.lerp(to, 0.5);
                let control = mid + (center - mid).normalized() * (0.18 * to.distance(at));
                let arc = quadratic(at, control, to, 1.)
                    .into_iter()
                    .enumerate()
                    .map(|(i, q)| (q, u * 0.5 * (0.5 + 2.22 * (PI * i as f32 / 14.).sin())))
                    .collect::<Vec<_>>();
                ribbon(
                    p,
                    &arc,
                    progress,
                    alpha(accent, 1.42 * opacity.min(0.4)),
                    Stroke::NONE,
                );
            }
            if progress <= 0.85 {
                continue;
            }
            let dot = alpha(if recent { base } else { accent }, opacity);
            p.circle_filled(at, 3.5 * u * (1. - 0.4 * kick(age)), dot);
            if recent {
                ring(p, at, 3.5 * u, age, 2. * u, dot, 5.);
            }
            let size = h
                * 0.032
                * self.prefs.scale
                * if recent { 1.8 } else { 1. }
                * if !current {
                    0.75
                } else if word.duration() >= mean * 1.6 {
                    2.4
                } else {
                    1.
                };
            let sign = if at.y < center.y { -1. } else { 1. };
            labels.push(NodeLabel {
                word,
                anchor: at,
                offset: sign * (0.95 * size + 11.9 * u),
                size,
                angle: -kick(age) * 8_f32.to_radians(),
                tint: alpha(if recent { accent } else { base }, opacity),
                symbol: None,
            });
        }
        self.node_labels(labels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_balance_and_pages_restart_at_word_boundaries() {
        for (count, expected) in [(4usize, vec![2, 2]), (7, vec![3, 2, 2]), (8, vec![3, 3, 2])] {
            let sizes = (0..count.div_ceil(3))
                .map(|i| row_range(count, i).len())
                .collect::<Vec<_>>();
            assert_eq!(sizes, expected);
        }
        let lines = (0..17)
            .map(|i| song::Line::demo(i as f64 * 2., "a b c"))
            .collect::<Vec<_>>();
        let rows = code_rows(&lines[..4], 6.);
        assert_eq!(
            rows.iter().map(|r| r.words[0].start).collect::<Vec<_>>(),
            [6., 4., 2.]
        );
        for size in [14, 48] {
            for count in [size - 1, size, size + 1] {
                let line = (count - 1) / 3;
                let time = lines[line].word_start((count - 1) % 3);
                let words = page(&lines[..=line], time, size);
                assert_eq!(words.len(), (count - 1) % size + 1);
                assert_eq!(words.last().unwrap().start as f32, time);
            }
        }
        assert_eq!(identifier("I’m!"), "im");
        assert_eq!(identifier("मेरे"), "मेरे");
        let text = "e\u{301}".repeat(512);
        let word = Word {
            text: &text,
            mark: "",
            start: 0.,
            end: 1.,
        };
        assert!(word.label(0.8, 0.63).graphemes(true).count() <= 30);
        assert_eq!(identifier("👨‍👩‍👧"), "👨‍👩‍👧");
    }

    #[test]
    fn constellation_keeps_a_four_point_margin_in_the_gallery() {
        let stage = Rect::from_center_size(Pos2::ZERO, vec2(790.6, 270.3));
        for (seed, index, expected) in [
            (10.604945054945052, 9, vec2(247., 46.)),
            (13.77727272727273, 3, vec2(72., 84.)),
        ] {
            let path = star_positions(stage, 1., seed);
            assert!(
                (path[index] - expected.to_pos2()).length() < 9.,
                "{:?}",
                path[index]
            );
        }
    }

    #[test]
    fn layout_is_stable_after_a_seek_and_fits_small_viewports() {
        for size in [vec2(1024., 420.), vec2(145., 200.), vec2(62., 23.)] {
            let r = Rect::from_min_size(pos2(13., 50.), size);
            for seed in [0., 1.22, 302.6] {
                let path = star_positions(r, 1.4, seed);
                assert!(path.iter().all(|p| r.contains(*p)));
                assert!(path.windows(2).all(|w| w[0] != w[1]));
                assert_eq!(path, star_positions(r, 1.4, seed));
                let slots = web_positions(seed, (size.y * 0.46).min(size.x * 0.35));
                assert!(slots.iter().all(|pt| r.contains(r.center() + pt.offset)));
                assert!(slots.windows(2).all(|w| w[0].offset.x <= w[1].offset.x));
            }
        }
    }
}
