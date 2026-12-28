use super::*;
use crate::{ink::Ink, song::Line};
use std::sync::OnceLock;

#[derive(Clone, Copy)]
struct Dot {
    pos: Vec2,
    light: bool,
    strength: f32,
}

fn random(i: usize) -> f32 {
    let mut n = (i as u32).wrapping_mul(0x9e3779b9);
    n = (n ^ (n >> 16)).wrapping_mul(0x21f0aaad);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

fn disc() -> Vec<Dot> {
    let mut pts = Vec::new();
    for j in 0..1007 {
        let f = (j as f32 + 0.5) / 1007.;
        let radius = (0.0555_f32.powi(2) + f * (0.3055_f32.powi(2) - 0.0555_f32.powi(2))).sqrt();
        pts.push(Dot {
            pos: Vec2::angled(j as f32 * 2.398401) * radius,
            light: true,
            strength: 0.94,
        });
    }
    let mut ring = |radius: f32, n, light, strength| {
        let turn = random(n) * TAU;
        for j in 0..n {
            let a = turn + TAU * j as f32 / n as f32;
            pts.push(Dot {
                pos: Vec2::angled(a) * radius,
                light,
                strength,
            });
        }
    };
    ring(0.326, 130, true, 0.9);
    ring(0.348, 138, true, 0.76);
    for i in 0..30 {
        let r = 0.425 + 0.0182 * i as f32;
        if [0.5, 0.59, 0.69, 0.765, 0.845]
            .into_iter()
            .any(|cut: f32| (r - cut).abs() < 0.0091)
        {
            continue;
        }
        ring(
            r,
            (TAU * r / 0.017) as usize,
            false,
            0.83 + 0.16 * random(i),
        );
    }
    ring(1., 369, false, 1.);
    pts
}

fn leaf(p: Vec2, root: Vec2, tip: Vec2, bend: f32, width: f32) -> f32 {
    let v = tip - root;
    let t = (p - root).dot(v) / v.length_sq();
    if !(0.0..1.).contains(&t) {
        return 0.;
    }
    let arc = (PI * t).sin();
    let d = (p - root).dot(v.rot90().normalized()) - bend * arc;
    let w = width * arc.powf(0.81) * (1. + 0.045 * (t * TAU * 10.).sin());
    if d.abs() > w {
        return 0.;
    }
    let edge = ease(1. - (w - d.abs()) / 0.035);
    let rib = ease(1. - d.abs() / 0.019);
    let vein = ((t * 6. - d.abs() * 8.).fract().abs() - 0.5).abs();
    (0.39 + 0.50 * edge + 0.52 * rib + 0.18 * ease(1. - vein * 10.) + 0.08 * d.signum()).min(1.)
}

fn stem(y: f32) -> f32 {
    -0.18 - 0.095 * (PI * (y + 0.01)).sin() + 0.082 * y * y
}

// Offset whorls overlap toward the centre. Shading is strongest at the
// rolled edge of each petal and falls away where one folds behind another.
fn bloom(p: Vec2) -> f32 {
    let q = (p - vec2(-0.002, -0.575)) / vec2(0.697, 0.698);
    if q.length_sq() > 1.24 {
        return 0.;
    }
    let v = vec2(q.x + 0.17 * q.y, q.y + 0.12);
    let a = v.angle();
    let r = v.length();
    let mut tone = 0.;
    for (n, outer, turn) in [
        (5., 1., 0.7),
        (4., 0.79, 1.25),
        (4., 0.58, 0.25),
        (3., 0.41, 2.65),
        (2., 0.26, 1.18),
        (1., 0.13, 0.5),
    ] {
        let phase = (a + turn + 0.38 * r) * n / TAU;
        let t = phase.rem_euclid(1.);
        let curl = (PI * t).sin().powf(0.6);
        let radius = outer * (0.81 + 0.21 * curl + 0.09 * (t - 0.5) + 0.04 * (3. * a + turn).sin())
            + 0.12 * q.y * outer;
        let d = radius - r;
        if d < 0. {
            continue;
        }
        let rim = ease(1. - d / 0.076);
        let fold = 0.5 + 0.5 * (PI * d * 4.7 + 2.2 * t).cos();
        let shine = 0.47 - 0.2 * (a + 1.1).sin() + 0.34 * curl;
        tone = (0.19 + 0.5 * fold + 0.62 * rim) * shine;
    }
    tone.clamp(0., 1.)
}

fn rose() -> Vec<Dot> {
    let mut pts = Vec::new();
    for j in -106..=87 {
        for i in -64..=64 {
            let p = vec2(i as f32 + 0.5 * (j & 1) as f32, j as f32) * 0.012;
            let petals = bloom(p);
            let light = petals == 0.;
            let mut strength = petals;
            if light && p.y >= -0.17 {
                let y = p.y;
                let dx = (p.x - stem(y)).abs();
                if dx < 0.029 - 0.011 * y {
                    strength = (1. - dx * 12.) * ease((1.04 - y) / 0.31);
                }
                let left = leaf(p, vec2(stem(0.58), 0.58), vec2(-0.71, -0.13), -0.055, 0.14);
                let right = leaf(p, vec2(stem(0.76), 0.76), vec2(0.56, 0.20), 0.065, 0.138);
                strength = strength.max(left).max(right);
                for (at, side) in [(0.29, 1.), (0.48, 1.), (0.86, -1.)] {
                    let d = (p.x - stem(at)) * side;
                    if (0.0..0.088).contains(&d)
                        && (p.y - at + d * 0.7).abs() < 0.032 * (1. - d / 0.088)
                    {
                        strength = 0.86;
                    }
                }
            }
            if strength > 0. {
                pts.push(Dot {
                    pos: p,
                    light,
                    strength: strength * (0.82 + random(pts.len()) * 0.18),
                });
            }
        }
    }
    pts
}

fn field(flower: bool) -> &'static [Dot] {
    static ROSE: OnceLock<Vec<Dot>> = OnceLock::new();
    static DISC: OnceLock<Vec<Dot>> = OnceLock::new();
    (if flower { &ROSE } else { &DISC }).get_or_init(|| {
        let mut dots = if flower { rose() } else { disc() };
        for j in (1..dots.len()).rev() {
            dots.swap(j, (random(j) * j as f32) as usize);
        }
        dots
    })
}

struct Target {
    pos: Vec2,
    start: f32,
    color: Option<Color32>,
}

#[derive(Default)]
struct Lettering {
    dots: Vec<Target>,
    clear: Vec<(Rect, f32)>,
}

impl Lettering {
    fn add(&mut self, text: &Ink, c: Vec2, size: f32, start: f32, tint: Option<Color32>) {
        let pixels = text.pixels();
        let mask = pixels.as_luma8();
        let emoji = pixels.as_rgba8();
        let dim = text.em * size;
        if dim.min_elem() <= 0. {
            return;
        }
        let rect = Rect::from_center_size(c.to_pos2(), dim);
        self.clear.push((rect.expand(0.012), start));
        let step = 0.0136;
        let mut y = (rect.top() / step).ceil() * step;
        while y < rect.bottom() {
            let mut x =
                ((rect.left() / step).ceil() + (y / step).round().rem_euclid(2.) * 0.5) * step;
            while x < rect.right() {
                let col = (pixels.width() as f32 * (x - rect.left()) / dim.x) as u32;
                let row = (pixels.height() as f32 * (y - rect.top()) / dim.y) as u32;
                let rgba = emoji.and_then(|img| img.get_pixel_checked(col, row));
                if mask
                    .and_then(|img| img.get_pixel_checked(col, row))
                    .is_some_and(|p| p[0] > 100)
                    || rgba.is_some_and(|p| p[3] > 100)
                {
                    let delay = 0.049 * (x - rect.left()) / dim.x + 0.035 * random(self.dots.len());
                    self.dots.push(Target {
                        pos: vec2(x, y),
                        start: start + delay,
                        color: rgba.map(|p| Color32::from_rgb(p[0], p[1], p[2])).or(tint),
                    });
                }
                x += step;
            }
            y += step;
        }
    }
}

const SPACE: f32 = 0.17;

// Each page has one to three rows. Check the far corners of each row
// against the usable circle before charging for a smaller type size.
fn group_at(p: &Painter, line: &Line, font: usize, flower: bool, k: usize) -> [usize; 4] {
    let radius = if flower { 2.35_f32 } else { 2.62 };
    let n = line.words.len();
    let mut widths = vec![0_f32; n + 1];
    let mut letters = vec![0_usize; n + 1];
    let mut pages = vec![(0., [0; 4]); n + 1];
    for end in 1..=n {
        let word = &line.words[end - 1];
        widths[end] = widths[end - 1] + ink::advance(p, word, font) + SPACE;
        letters[end] = letters[end - 1] + word.chars().filter(|c| c.is_alphabetic()).count();
        let mut best = f32::INFINITY;
        for start in end.saturating_sub(8)..end {
            let mut page = [start, end, end, end];
            let mut quality = f32::NEG_INFINITY;
            let mut fit = 0.;
            for rows in 1..=3.min(end - start) {
                let left = if rows == 1 { end } else { start + 1 };
                for a in left..=end + 1 - rows {
                    let mid = if rows == 3 {
                        a + 1..=end - 1
                    } else {
                        end..=end
                    };
                    for b in mid {
                        let bounds = [start, a, b, end];
                        let mut shortest = f32::INFINITY;
                        let mut widest = 0_f32;
                        let mut scale = f32::INFINITY;
                        for j in 0..rows {
                            let w = widths[bounds[j + 1]] - widths[bounds[j]] - SPACE;
                            let h = 1.04 * ((j as f32 - (rows - 1) as f32 * 0.5).abs() + 0.5);
                            shortest = shortest.min(w);
                            widest = widest.max(w);
                            scale = scale.min(radius / (w * 0.5).hypot(h)).min(6.2 / w);
                        }
                        let score = scale - 0.075 * (widest - shortest);
                        if score > quality {
                            (quality, fit, page) = (score, scale, bounds);
                        }
                    }
                }
                if fit >= 1. {
                    break;
                }
            }
            let rows = page.iter().take_while(|&&i| i < end).count();
            let span = line.word_start(end) - line.word_start(start);
            let last = line.word_start(end) - line.word_start(end - 1);
            let cost = pages[start].0
                + kinetic::break_cost(&line.words, start)
                + [0., 0.35, 0.43, 0.73][rows]
                + 5. * (1. - fit).max(0.)
                + 1.4 * (1.1 - span).max(0.)
                + 1.6 * (0.35 - last).max(0.)
                + 0.05 * (letters[end] - letters[start]).saturating_sub(17) as f32
                + if end == start + 1 { 0.3 } else { 0. };
            if cost < best {
                best = cost;
                pages[end] = (cost, page);
            }
        }
    }
    let mut page = pages[n].1;
    while page[0] > k {
        page = pages[page[0]].1;
    }
    page
}

fn lettering(p: &Painter, line: &Line, page: [usize; 4], prefs: &Prefs, flower: bool) -> Lettering {
    let mut layout = Lettering::default();
    let mut rows = Vec::new();
    let mut marked = false;
    let mut widest = 0.1_f32;
    for bounds in page.windows(2).take_while(|b| b[0] < b[1]) {
        let span = bounds[0]..bounds[1];
        let mut parts: Vec<_> = span
            .clone()
            .map(|i| {
                (
                    ink::word(p, &line.words[i], prefs.font),
                    None,
                    line.word_start(i),
                )
            })
            .collect();
        let mut width = (span.len() - 1) as f32 * SPACE
            + parts.iter().map(|(text, _, _)| text.advance).sum::<f32>();
        // Leave room for the type and use at most one symbol per particle group.
        if !marked && width + 1.05 <= 5.6 {
            for (i, (_, mark, _)) in span.zip(&mut parts) {
                if let Some(symbol) = lyric_mark(p, line.marks[i]) {
                    *mark = Some(symbol);
                    width += 1.05;
                    marked = true;
                    break;
                }
            }
        }
        widest = widest.max(width);
        rows.push((parts, width));
    }
    let rtl = right_to_left(&line.words[page[0]..page[3]]);
    let em = (0.362 * prefs.scale).min(if flower { 1.57 } else { 1.66 } / widest);
    let center = if flower {
        vec2(0., -0.51)
    } else {
        vec2(0., -0.15)
    };
    let count = rows.len();
    for (row, (parts, width)) in rows.into_iter().enumerate() {
        let y = (row as f32 - (count - 1) as f32 * 0.5) * em * 1.029;
        let mut x = -width * em * 0.5;
        for (run, mark, start) in parts {
            if let Some(mark) = mark {
                layout.add(
                    &mark,
                    center + vec2(word_left(x, em * 0.95, 0., rtl) + em * 0.475, y),
                    em * 1.03 / mark.em.max_elem(),
                    start,
                    Some(prefs.colors[1]),
                );
                x += em * 1.05;
            }
            layout.add(
                &run,
                center
                    + vec2(
                        word_left(x, run.advance * em, 0., rtl) + run.offset.x * em,
                        y + (run.offset.y + 0.35) * em,
                    ),
                em,
                start,
                None,
            );
            x += em * (run.advance + SPACE);
        }
    }
    // Thin dense masks evenly so the last word gets its share of the field.
    let limit = field(flower).len();
    let needed = layout.dots.len();
    if needed > limit {
        for i in 0..limit {
            layout.dots.swap(i, i * (needed - 1) / (limit - 1));
        }
        layout.dots.truncate(limit);
    }
    layout
}

fn sprite(ctx: &Context) -> TextureHandle {
    let key = Id::new("magnetic dot");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(key)) {
        return t;
    }
    let pixels = (0..256)
        .map(|i| {
            let d = (vec2((i % 16) as f32, (i / 16) as f32) - Vec2::splat(7.5)).length();
            Color32::from_white_alpha((255. * ease((8. - d) / 5.8)) as u8)
        })
        .collect();
    let tex = ctx.load_texture(
        "dot",
        ColorImage::new([16, 16], pixels),
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(key, tex.clone()));
    tex
}

fn deposit(mesh: &mut Mesh, c: Pos2, delta: Vec2, diameter: f32, tint: Color32) {
    if tint.a() < 2 {
        return;
    }
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    if delta.length_sq() < diameter * diameter * 0.12 {
        mesh.add_rect_with_uv(Rect::from_center_size(c, Vec2::splat(diameter)), uv, tint);
        return;
    }
    let across = delta.normalized() * (0.5 * diameter);
    let side = across.rot90();
    let long = across + delta * 0.5;
    let center = c - delta * 0.5;
    let i = mesh.vertices.len() as u32;
    for (shift, uv) in [
        (-long - side, uv.left_top()),
        (long - side, uv.right_top()),
        (long + side, uv.right_bottom()),
        (-long + side, uv.left_bottom()),
    ] {
        mesh.vertices.push(epaint::Vertex {
            pos: center + shift,
            uv,
            color: tint,
        });
    }
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

impl Scene<'_> {
    pub(super) fn magnetic(&self, n: usize, accent: Color32) {
        let Self {
            p,
            r,
            id,
            time,
            prefs,
            player,
            sample,
            ..
        } = *self;
        let flower = id == 17;
        let top = (r.center().y - p.clip_rect().top()).max(0.);
        let radius =
            (r.height().min(r.width()) * 0.476).min(top / if flower { 1.30 } else { 1.19 });
        let dot_size = (radius * 0.0195).max(1.6 / p.ctx().pixels_per_point());
        let cursor = p.ctx().pointer_hover_pos();
        #[cfg(target_os = "macos")]
        let cursor = if p.ctx().viewport_id() == ViewportId::from_hash_of("lyrics") {
            let (mut x, mut y) = (0., 0.);
            unsafe { song::overlay_pointer(&mut x, &mut y) };
            Some(pos2(x, y))
        } else {
            cursor
        };
        let cursor = cursor.filter(|pt| !sample && !self.capture && r.contains(*pt));
        let line = &player.lines[n];
        let time = time - 0.018;
        let k = line.progress(time).0;
        let range = group_at(p, line, prefs.font, flower, k);
        let first = range[0];
        let age = time - line.word_start(first);
        let current = lettering(p, line, range, prefs, flower);
        let old = if age < 0.28 && (first > 0 || n > 0 && time - player.lines[n - 1].end < 0.8) {
            let line = if first == 0 {
                &player.lines[n - 1]
            } else {
                line
            };
            let j = if first == 0 {
                line.words.len() - 1
            } else {
                first - 1
            };
            lettering(
                p,
                line,
                group_at(p, line, prefs.font, flower, j),
                prefs,
                flower,
            )
        } else {
            Lettering::default()
        };
        let field = field(flower);
        let tex = sprite(p.ctx());
        let mut mesh = Mesh::with_texture(tex.id());
        mesh.vertices.reserve(field.len() * 4);
        mesh.indices.reserve(field.len() * 6);
        let rotation = emath::Rot2::from_angle(time * 0.48);
        let sway = (time * 1.5).sin() * 0.022;
        let across = (time * 0.71).sin() * 0.28;
        let device = radius * p.ctx().pixels_per_point();
        let density = (device / 89.).clamp(0.25, 1.);
        for (i, source) in field.iter().enumerate() {
            let mut base = source.pos;
            let mut bright = source.strength;
            if flower {
                base.x += sway * (1. - base.y);
                bright = if source.light { 0.56 } else { 0.83 } * bright.powf(0.86);
                bright *= 0.89 + 0.11 * (base.x * 5.1 + base.y * 1.9 + time * 2.4).cos();
            } else {
                base = rotation * base;
                let specular = (base.x * (0.7 + across) + base.y * (0.79 - across)).abs()
                    / base.length().max(0.01);
                base.y -= 0.17;
                bright *= 0.13 + 0.32 * specular.min(1.).powi(4);
            }
            let mut strength = bright;
            for &(bounds, at) in &current.clear {
                if time >= at {
                    let fade = ease((time - at) / 0.17)
                        * ease(1. - bounds.distance_to_pos(base.to_pos2()) / 0.10);
                    strength = strength.min(bright * (1. - 0.81 * fade));
                }
            }
            let target = current.dots.get(i);
            let prior = old.dots.get(i);
            let seed = random(i);
            let phase = |dt: f32| {
                let mut pos = base;
                let mut mix = 0.;
                if let Some(old) = prior {
                    let weight = 1. - ease((age - dt - 0.064 * seed) / 0.18);
                    pos = lerp(base..=old.pos, weight);
                    mix = weight;
                }
                if let Some(dest) = target {
                    let weight = ease((time - dt - dest.start) / 0.148);
                    pos = lerp(pos..=dest.pos, weight);
                    mix = lerp(mix..=1., weight);
                }
                (
                    pos + (pos - base).rot90() * (0.35 * (seed - 0.5) * (PI * mix).sin()),
                    mix,
                )
            };
            let (pos, mix) = phase(0.);
            let mut pt = r.center() + pos * radius;
            let delta = if mix > 0. && mix < 1. {
                (pos - phase(0.006).0) * radius
            } else {
                Vec2::ZERO
            };
            if let Some(cursor) = cursor {
                let d = pt - cursor;
                let reach = radius * 0.38;
                pt += d.normalized() * reach * 0.56 * ease(1. - d.length() / reach);
            }
            let dest = target
                .filter(|t| time > t.start)
                .or(prior)
                .and_then(|t| t.color)
                .unwrap_or(accent);
            let tint = if source.light {
                prefs.colors[1]
            } else {
                accent
            };
            let col = tint.lerp_to_gamma(dest, mix);
            let a = lerp((strength * density)..=0.78 * density.sqrt(), mix);
            let length = delta.length() / dot_size;
            let size = dot_size * lerp((if flower { 1. } else { 0.76 })..=1.1, mix);
            deposit(
                &mut mesh,
                pt,
                delta,
                size,
                alpha(col, a / (1. + 0.18 * length)),
            );
        }
        p.add(mesh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_groups_use_one_matching_symbol() {
        let ctx = Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(LayerId::background());
            for flower in [false, true] {
                for (text, expected) in
                    [("a sun", Some(1)), ("sun sky", Some(0)), ("and the", None)]
                {
                    let line = Line::demo(0., text);
                    let letters = lettering(&p, &line, [0, 2, 2, 2], &Prefs::default(), flower);
                    assert_eq!(letters.clear.len(), 2 + usize::from(expected.is_some()));
                    let mut marks = letters.dots.iter().filter(|t| t.color.is_some()).peekable();
                    assert_eq!(marks.peek().is_some(), expected.is_some(), "{text}");
                    if let Some(i) = expected {
                        let window = line.word_start(i)..line.word_start(i + 1);
                        assert!(marks.all(|t| window.contains(&t.start)));
                    }
                }
            }
        });
    }

    #[test]
    fn dot_fields_have_room_for_the_end_of_each_phrase() {
        let ctx = Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(LayerId::background());
            for sample in [
                "BOLD BOLD BOLD",
                "a red sun we see in the blue sky",
                "हम चलें दूर कहीं नदियों के पार",
                "███ ███ ███",
            ] {
                let line = Line::demo(0., sample);
                let last = line.words.len() - 1;
                for font in 0..FONTS.len() {
                    for scale in [0.5, 1., 1.5, 1.6] {
                        let prefs = Prefs {
                            scale,
                            font,
                            ..Prefs::default()
                        };
                        for flower in [false, true] {
                            let page = group_at(&p, &line, font, flower, last);
                            let letters = lettering(&p, &line, page, &prefs, flower);
                            assert!(letters.dots.len() <= field(flower).len());
                            let last = line.word_start(last);
                            assert!(
                                letters
                                    .dots
                                    .iter()
                                    .any(|t| t.start >= last && t.color.is_none()),
                                "{sample} font {font} scale {scale} rose {flower}"
                            );
                        }
                    }
                }
            }
        });
    }

    #[test]
    fn pointer_repels_particles_only_in_the_live_view() {
        let ctx = Context::default();
        let player = Player::default();
        let prefs = Prefs::default();
        let r = Rect::from_min_size(Pos2::ZERO, vec2(600., 420.));
        for id in [16, 17] {
            let positions = |pointer, sample| {
                let out = ctx.run(
                    RawInput {
                        screen_rect: Some(r),
                        events: vec![Event::PointerMoved(pointer)],
                        ..Default::default()
                    },
                    |ctx| {
                        Scene {
                            p: &ctx.layer_painter(LayerId::background()),
                            r,
                            id,
                            prefs: &prefs,
                            player: &player,
                            time: 0.4,
                            sample,
                            capture: false,
                        }
                        .draw();
                    },
                );
                let Shape::Mesh(mesh) = &out.shapes[0].shape else {
                    panic!("expected dot field")
                };
                mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()
            };
            let cursor = r.center() - vec2(0., 41.);
            let far = positions(Pos2::ZERO, false);
            let near = positions(cursor, false);
            assert_ne!(near, far);
            assert_eq!(positions(cursor, true), far);
            assert_eq!(positions(Pos2::ZERO, false), far);
        }
    }

    #[test]
    fn phrases_and_dot_fields_cover_every_word() {
        let ctx = Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(LayerId::background());
            for n in [1, 2, 3, 7, 8, 9, 21, 44] {
                let line = Line::demo(0., &"into the sunset ".repeat(n));
                for flower in [false, true] {
                    let mut first = 0;
                    while first < line.words.len() {
                        let page = group_at(&p, &line, 0, flower, first);
                        assert_eq!(page[0], first);
                        assert!(page.is_sorted() && (1..=8).contains(&(page[3] - first)));
                        assert_eq!(group_at(&p, &line, 0, flower, page[3] - 1), page);
                        first = page[3];
                    }
                    assert_eq!(first, line.words.len());
                }
            }
        });
        for flower in [false, true] {
            let pts = field(flower);
            assert!(pts.len() > 4500);
            assert!(pts.iter().all(|pt| pt.pos.is_finite()
                && pt.pos.length() < if flower { 1.32 } else { 1.01 }
                && pt.strength > 0.));
            assert!(pts.iter().any(|pt| pt.light));
        }
    }
}
