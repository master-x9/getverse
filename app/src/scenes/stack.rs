use super::*;
use crate::ink::Ink;

struct Row {
    index: usize,
    text: Ink,
    mark: Option<Ink>,
    pos: Vec2,
    size: f32,
    angle: f32,
    boxed: bool,
}

// Sample the same surface for text, plaque and symbol. A quad per letter
// leaves straight chords through the middle of a fisheye.
fn surface(
    p: &Painter,
    texture: Option<TextureId>,
    size: Vec2,
    color: Color32,
    warp: impl Fn(Vec2) -> Pos2,
) {
    if size.x <= 0. || size.y <= 0. || color.a() == 0 {
        return;
    }
    let mut mesh = Mesh::with_texture(texture.unwrap_or_default());
    let cols = (size.x / 10.).ceil().clamp(3., 32.) as u32;
    let rows = (size.y / 10.).ceil().clamp(2., 12.) as u32;
    mesh.vertices.reserve(((cols + 1) * (rows + 1)) as usize);
    mesh.indices.reserve((6 * cols * rows) as usize);
    for j in 0..=rows {
        let v = j as f32 / rows as f32;
        for i in 0..=cols {
            let u = i as f32 / cols as f32;
            let pos = warp(vec2(u - 0.5, v - 0.5) * size);
            let uv = if texture.is_some() {
                pos2(u, v)
            } else {
                epaint::WHITE_UV
            };
            let tint = if texture.is_none() && color != BG {
                color.lerp_to_gamma(Color32::from_black_alpha(color.a()), v * 0.09)
            } else {
                color
            };
            mesh.vertices.push(epaint::Vertex {
                pos,
                uv,
                color: tint,
            });
            if i > 0 && j > 0 {
                let k = j * (cols + 1) + i;
                mesh.add_triangle(k - cols - 2, k - cols - 1, k - 1);
                mesh.add_triangle(k - 1, k - cols - 1, k);
            }
        }
    }
    p.add(mesh);
}

impl Scene<'_> {
    fn rows(&self, line: &song::Line, end: usize) -> Vec<Row> {
        let id = self.id;
        let lens = matches!(id, 1 | 3);
        let (w, h) = (self.r.width(), self.r.height());
        let start = end.saturating_sub([5, 3, 4, 3][id]);
        let duration = |i| (line.word_start(i + 1) - line.word_start(i)).max(0.01);
        let mean = (start..end).map(duration).sum::<f32>() / (end - start) as f32;
        let cap = ink::word(self.p, "H", self.prefs.font).em.y.max(0.5);
        let base = h * (if lens { 0.147 / 0.56 } else { 0.075 / 0.56 }) / cap * self.prefs.scale;
        let mut rows = Vec::with_capacity(end - start);
        let mut height = 0.;
        let mut widest = 0_f32;
        let mut descender = 0.;
        for i in start..end {
            let t = line.times[i];
            let (factor, width_limit) = if lens {
                match (end - start, i - start) {
                    (3, 0) => (0.68, 0.42 * 0.58),
                    (3, 2) => (0.64, 0.42 * 0.58),
                    (2, 1) => (0.85, 0.42 * 0.72),
                    _ => (1., 0.42),
                }
            } else {
                ((duration(i) / mean).sqrt().clamp(0.75, 1.55), 0.62)
            };
            let s = &line.words[i];
            let text = ink::word(self.p, s, self.prefs.font);
            let name = if id >= 2 { icon(s) } else { "" };
            let mark = (!name.is_empty())
                .then(|| ink::symbol(self.p, name))
                .filter(|g| g.aspect > 0.);
            let boxed = if id == 0 {
                word_value(t, 0xb23ddbf35ec6d82d) < 0.2
            } else {
                i + 1 == end
            };
            let degrees = [4.5, 2.5, 3., 2.5][id] * (2. * word_value(t, 0x3b69f3fbca42480f) - 1.);
            let angle = degrees.to_radians();
            let word_width = text.advance.max(text.em.x).max(0.1);
            let width = word_width + if mark.is_some() { 0.84 } else { 0. };
            let size = (base * factor)
                .min(w * width_limit * if lens && factor < 1. { 1.25 } else { 1. } / word_width)
                .min(w * 0.78 / width);
            let width = width * size;
            widest = widest.max(width);
            // Pad the real glyph path, which includes marks outside the Latin cap height.
            let extent = text.em.y.max(if mark.is_some() { 0.8 } else { 0. })
                + if boxed && id == 0 { 0.24 } else { 0. };
            let pitch = (size * if lens { 1.07 } else { 1.14 })
                .max(size * (extent + 0.04) + width * angle.sin().abs());
            let below = (text.em.y * 0.5 + text.offset.y).clamp(0., 0.22);
            rows.push(Row {
                index: i,
                text,
                mark,
                angle,
                boxed,
                size,
                pos: vec2(width * 0.5, height + pitch * 0.5),
            });
            height += pitch;
            if lens && i + 2 == end {
                descender = size * below;
            }
        }
        let fit = (h * if lens { 1.13 } else { 0.975 } / height.max(1.)).min(1.);
        for row in &mut rows {
            let offset = word_value(line.times[row.index], 0xb77ba08a779faa65);
            row.pos.x = match id {
                0 => row.pos.x - widest * 0.5 + w * 0.14 * (offset - 0.45),
                2 => w * 0.06 * (2. * offset - 1.),
                _ => w * 0.045 * (2. * offset - 1.),
            };
            row.pos.y -= height * 0.5;
            // The baseline sits below the lens center. Preserve descenders during the warp.
            if lens {
                row.pos.y += row.size * (row.text.offset.y + 0.35).clamp(-0.05, 0.27);
                if row.index + 1 == end {
                    row.pos.y += 0.5 * descender;
                }
            }
            row.pos *= fit;
            row.size *= fit;
        }
        rows
    }

    pub(super) fn stack(&self, n: usize, k: usize, accent: Color32) {
        let Self {
            id,
            time,
            p,
            prefs,
            r,
            player,
            ..
        } = *self;
        let line = &player.lines[n];
        let lens = matches!(id, 1 | 3);
        let bounce = |age| {
            if lens {
                spring(age, 0.28, 0.72)
            } else {
                spring(age, 0.25, 0.7)
            }
        };
        let age = time - line.word_start(k);
        let phase = bounce(age);
        let rows = self.rows(line, k + 1);
        let old = if k == 0 || phase == 1. {
            Vec::new()
        } else {
            self.rows(line, k)
        };
        let project = wall(id, if self.sample { 0. } else { self.clock() }, r.size());
        let paper = prefs.colors[1];
        let dark = contrast(paper);
        for (departing, list) in [(true, &old), (false, &rows)] {
            for row in list {
                let i = row.index;
                if departing && (age >= 0.15 || i >= rows[0].index) {
                    continue;
                }
                let t = line.times[i];
                let mut pos = row.pos;
                let mut size = row.size;
                let mut fade = if departing {
                    1. - phase
                } else if k == 0 && age >= 0. {
                    1.
                } else {
                    bounce(time - t as f32)
                };
                if !departing
                    && k > 0
                    && let Some(prev) = old.iter().find(|r| r.index == i)
                {
                    pos = lerp(prev.pos..=pos, phase);
                    size = lerp(prev.size..=size, phase);
                }
                if fade <= 0. {
                    continue;
                }
                size *= lerp((if lens { 0.6 } else { 0.3 })..=1., fade);
                let active = !departing && i == k;
                fade = fade.min(1.) * if !active && row.boxed { 0.7 } else { 1. };
                let rotation = emath::Rot2::from_angle(row.angle);
                let dir = if word_value(t, 0x2bb0a6367fb7d167) < 0.5 {
                    -1.
                } else {
                    1.
                };
                let origin = if row.mark.is_none() {
                    0.
                } else {
                    -dir * size * 0.42
                };
                let warp = |d: Vec2| {
                    let v = pos + rotation * (d + vec2(origin, 0.));
                    r.center()
                        + if lens {
                            fisheye(v, r.size() * vec2(1., 1.14))
                        } else {
                            project(v)
                        }
                };
                let text_size = row.text.em * size;
                if row.boxed {
                    let pad = if id == 0 {
                        vec2(0.28, 0.24)
                    } else {
                        vec2(0.055, 0.014)
                    };
                    let box_size = text_size + size * pad;
                    if !self.sample {
                        for j in 1..=9 {
                            let d = size * j as f32 * 0.035;
                            surface(
                                p,
                                None,
                                box_size + Vec2::splat(d),
                                alpha(BG, (0.105 - 0.01 * j as f32) * fade),
                                |v| warp(v + vec2(0., d * 0.21)),
                            );
                        }
                    }
                    surface(p, None, box_size, alpha(paper, fade), warp);
                }
                let color = if row.boxed {
                    dark
                } else if active && id == 0 {
                    accent
                } else {
                    alpha(prefs.colors[2], 0.8)
                };
                surface(p, Some(row.text.id()), text_size, alpha(color, fade), warp);
                if let Some(mark) = &row.mark {
                    let wiggle = emath::Rot2::from_angle(-0.245 * (1. - bounce(time - t as f32)));
                    let d = vec2(dir * (text_size.x * 0.5 + size * 0.51), 0.);
                    let shape = vec2(mark.aspect, 1.) * (size * 0.66 / mark.aspect.max(1.));
                    surface(p, Some(mark.id()), shape, alpha(paper, fade), |v| {
                        warp(d + wiggle * v)
                    });
                }
            }
        }
    }
}
