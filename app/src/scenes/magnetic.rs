use super::*;
use crate::{ink::Ink, song::Line};
use std::{ops::Range, sync::OnceLock};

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
    let q = (p - vec2(-0.018, -0.31)) / vec2(0.642, 0.544);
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
    for j in -77..=87 {
        for i in -60..=58 {
            let p = vec2(i as f32 + 0.5 * (j & 1) as f32, j as f32) * 0.012;
            let petals = bloom(p);
            let light = petals == 0.;
            let mut strength = petals;
            if light && p.y >= -0.06 {
                let y = p.y;
                let dx = (p.x - stem(y)).abs();
                if dx < 0.029 - 0.011 * y {
                    strength = (1. - dx * 12.) * ease((1.04 - y) / 0.31);
                }
                let left = leaf(p, vec2(stem(0.58), 0.58), vec2(-0.67, 0.045), -0.052, 0.113);
                let right = leaf(p, vec2(stem(0.76), 0.76), vec2(0.50, 0.31), 0.062, 0.121);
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
    light: bool,
}

#[derive(Default)]
struct Lettering {
    dots: Vec<Target>,
    clear: Vec<(Rect, f32)>,
}

impl Lettering {
    fn add(&mut self, text: &Ink, c: Vec2, size: f32, start: f32, light: bool) {
        let pixels = text.pixels();
        let dim = text.em * size;
        if dim.min_elem() <= 0. {
            return;
        }
        let rect = Rect::from_center_size(c.to_pos2(), dim);
        self.clear.push((rect.expand(0.012), start));
        let step = 0.0118;
        let mut y = (rect.top() / step).ceil() * step;
        while y < rect.bottom() {
            let mut x =
                ((rect.left() / step).ceil() + (y / step).round().rem_euclid(2.) * 0.5) * step;
            while x < rect.right() {
                let col = (pixels.width() as f32 * (x - rect.left()) / dim.x) as u32;
                let row = (pixels.height() as f32 * (y - rect.top()) / dim.y) as u32;
                if let Some(pixel) = pixels.get_pixel_checked(col, row)
                    && pixel[0] > 100
                {
                    let delay = 0.049 * (x - rect.left()) / dim.x + 0.035 * random(self.dots.len());
                    self.dots.push(Target {
                        pos: vec2(x, y),
                        start: start + delay,
                        light,
                    });
                }
                x += step;
            }
            y += step;
        }
    }
}

fn group_at(n: usize, k: usize) -> Range<usize> {
    let groups = n.div_ceil(9);
    let part = ((k + 1) * groups - 1) / n;
    part * n / groups..(part + 1) * n / groups
}

fn lettering(
    p: &Painter,
    line: &Line,
    range: Range<usize>,
    prefs: &Prefs,
    flower: bool,
) -> Lettering {
    let width = if flower { 1.34 } else { 1.55 };
    let size = 0.278 * prefs.scale;
    let rtl = right_to_left(&line.words[range.clone()]);
    let parts: Vec<_> = range
        .map(|i| {
            let s = &line.words[i];
            let text = ink::word(p, s, prefs.font);
            let name = icon(s);
            let mark = (!name.is_empty())
                .then(|| ink::symbol(p, name))
                .filter(|m| m.aspect > 0.);
            let adv = text.advance.max(text.em.x) + if mark.is_some() { 0.98 } else { 0. };
            (text, mark, adv, line.word_start(i))
        })
        .collect();
    // Balance whole phrases across up to three rows before the first dot moves.
    let length = |span: Range<usize>| {
        parts[span.clone()].iter().map(|x| x.2).sum::<f32>() + (span.len() - 1) as f32 * 0.25
    };
    let mut rows = Vec::with_capacity(3);
    rows.push(0..parts.len());
    while rows.len() < 3 {
        let Some((i, span)) = rows
            .iter()
            .enumerate()
            .filter(|(_, s)| s.len() > 1)
            .max_by(|(_, a), (_, b)| length((*a).clone()).total_cmp(&length((*b).clone())))
        else {
            break;
        };
        if length(span.clone()) * size <= width {
            break;
        }
        let split = (span.start + 1..span.end)
            .min_by(|&a, &b| {
                let cost = |i| length(span.start..i).max(length(i..span.end));
                cost(a).total_cmp(&cost(b))
            })
            .unwrap();
        let end = span.end;
        rows[i].end = split;
        rows.insert(i + 1, split..end);
    }
    let mut layout = Lettering::default();
    let widest = rows.iter().cloned().map(length).fold(0.1, f32::max);
    let em = size
        .min(width / widest)
        .min(if flower { 0.33 } else { 0.40 });
    let pitch = em * 1.06;
    let center = if flower { vec2(0., -0.35) } else { Vec2::ZERO };
    let count = rows.len();
    for (row, span) in rows.into_iter().enumerate() {
        let total = length(span.clone());
        let y = (row as f32 - (count - 1) as f32 * 0.5) * pitch;
        let mut x = -total * em * 0.5;
        for (run, mark, adv, start) in &parts[span] {
            let mut offset = x;
            if let Some(mark) = mark {
                layout.add(
                    mark,
                    center + vec2(word_left(x, em * 0.80, 0., rtl) + em * 0.40, y),
                    em * 0.83 / mark.em.max_elem(),
                    *start,
                    true,
                );
                offset += em * 0.98;
            }
            layout.add(
                run,
                center
                    + vec2(
                        word_left(offset, run.advance * em, 0., rtl) + run.offset.x * em,
                        y,
                    ),
                em,
                *start,
                false,
            );
            x += em * (adv + 0.25);
        }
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
    pub(super) fn magnetic(&self, n: usize, k: usize, accent: Color32) {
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
        let radius = r.height().min(r.width()) * 0.476;
        let dot_size = (radius * 0.0145).max(1.6 / p.ctx().pixels_per_point());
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
        let range = group_at(line.words.len(), k);
        let first = range.start;
        let age = time - line.word_start(first);
        let current = lettering(p, line, range, prefs, flower);
        let old = if age < 0.25 && (first > 0 || n > 0 && time - player.lines[n - 1].end < 0.8) {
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
            lettering(p, line, group_at(line.words.len(), j), prefs, flower)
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
                bright = bright.powf(0.64);
                bright *= 0.89 + 0.11 * (base.x * 5.1 + base.y * 1.9 + time * 2.4).cos();
            } else {
                base = rotation * base;
                let specular = (base.x * (0.7 + across) + base.y * (0.79 - across)).abs()
                    / base.length().max(0.01);
                bright *= 0.31 + 0.69 * specular.min(1.).powi(4);
            }
            let mut strength = bright;
            for &(bounds, at) in &current.clear {
                if time >= at {
                    let fade = ease((time - at) / 0.17)
                        * ease(1. - bounds.distance_to_pos(base.to_pos2()) / 0.10);
                    strength = strength.min(bright * (1. - 0.92 * fade));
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
                    let weight = ease((time - dt - dest.start) / 0.135);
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
            let light = target
                .filter(|t| time > t.start)
                .or(prior)
                .is_some_and(|t| t.light);
            let tint = |light| if light { prefs.colors[1] } else { accent };
            let col = tint(source.light).lerp_to_gamma(tint(light), mix);
            let a = lerp((strength * density)..=density.sqrt(), mix);
            let length = delta.length() / dot_size;
            let size = dot_size * lerp((if flower { 1.10 } else { 0.70 })..=1.03, mix);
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
        for n in 1..80 {
            let mut first = 0;
            while first < n {
                let group = group_at(n, first);
                assert_eq!(group.start, first);
                assert!((1..=9).contains(&group.len()));
                for i in group.clone() {
                    assert_eq!(group_at(n, i), group);
                }
                first = group.end;
            }
            assert_eq!(first, n);
        }
        for flower in [false, true] {
            let pts = field(flower);
            assert!(pts.len() > 4500);
            assert!(
                pts.iter()
                    .all(|pt| pt.pos.is_finite() && pt.pos.length() < 1.1 && pt.strength > 0.)
            );
            assert!(pts.iter().any(|pt| pt.light));
        }
    }
}
