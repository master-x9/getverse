use eframe::egui::*;

pub const PALETTES: [[i32; 5]; 19] = [
    [0x142941, 0x1f2749, 0x00333f, 0x094165, 0xaf5d28],
    [0x3e0f42, 0x2c095c, 0x5a0f0a, 0x5f0942, 0xb28145],
    [0x224d39, 0x234445, 0x1c5132, 0x15665a, 0xc6944e],
    [0x4b192f, 0x370842, 0x773c0b, 0x792327, 0xa8a371],
    [0x120c18, 0x0f1f2d, 0x141324, 0x052544, 0x8e1f11],
    [0x1b0f26, 0x081334, 0x40133f, 0x29175d, 0x903139],
    [0x1a3226, 0x00100d, 0x396543, 0x235036, 0x7cab71],
    [0x341a10, 0x0a0000, 0x84472a, 0x6b341f, 0xa68959],
    [0x0c0c2e, 0x000016, 0x251f56, 0x1b174f, 0x7c6a8e],
    [0x1a2e52, 0x091538, 0x305587, 0x294e8d, 0x93a4ae],
    [0x16321c, 0x0e130d, 0x196133, 0x195830, 0xb6bc60],
    [0x19212b, 0x1f253a, 0x001f20, 0x123240, 0xc69e60],
    [0x301446, 0x19184b, 0x5e0e1c, 0x5a1a43, 0xbd9f52],
    [0x39070e, 0x1d090d, 0x52010f, 0x510611, 0xb35344],
    [0x181a21, 0x1f1f22, 0x0e1734, 0x1e2645, 0xd9c05c],
    [0x2a1f0a, 0x1b150f, 0x452e01, 0x462e06, 0xcfc790],
    [0x141234, 0x130822, 0x102c6a, 0x0b277a, 0xbe4246],
    [0x290b18, 0x13020f, 0x470b1d, 0x33000f, 0xc195a0],
    [0x251e30, 0x0c0419, 0x544f62, 0x352c51, 0xccc0a3],
];

// Separable falloff keeps the exponential work out of the pixel loop.
fn glow(t: f32, center: f32, radius: f32) -> f32 {
    (-((t - center) / radius).powi(2)).exp()
}

pub fn sky(ctx: &Context, variant: usize) -> TextureHandle {
    let palette = PALETTES[variant].map(|v| super::unpack(v).to_array().map(f32::from));
    let (w, h) = (1280, 640);
    let mut pixels = Vec::with_capacity(w * h);
    let columns: Vec<_> = (0..w)
        .map(|i| {
            let x = i as f32 / w as f32;
            [
                glow(x, -0.05, 0.296),
                glow(x, 0.443, 0.479),
                glow(x, 0.545, 0.347),
                glow(x, 1.003, 0.28),
                glow(x, 1.026, 0.36),
            ]
        })
        .collect();
    let mut seed = 42u32;
    for j in 0..h {
        let y = j as f32 / h as f32;
        let row = [
            glow(y, 0.079, 0.235),
            glow(y, 0.75, 1.021),
            glow(y, 0.505, 0.326),
            glow(y, 0.045, 0.303),
            glow(y, 0.503, 0.36),
        ];
        let colors: [[f32; 4]; 5] = std::array::from_fn(|i| palette[i].map(|c| c * row[i]));
        for col in &columns {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let grain = ((seed >> 24) as f32 - 128.) * 0.083;
            let channel = |k: usize| (0..5).fold(grain, |v, i| v + col[i] * colors[i][k]) as u8;
            pixels.push(Color32::from_rgb(channel(0), channel(1), channel(2)));
        }
    }
    ctx.load_texture(
        format!("sky{variant}"),
        ColorImage::new([w, h], pixels),
        TextureOptions::LINEAR,
    )
}

// Gallery thumbnails keep their color all the way to the rounded edge.
pub fn shade(p: &Painter, r: Rect) {
    let mut last = r.top();
    let mut color = Color32::from_black_alpha(87);
    for (stop, alpha) in [
        (0.20, 0),
        (0.42, 0),
        (0.56, 58),
        (0.70, 155),
        (0.86, 222),
        (1., 255),
    ] {
        let y = r.top() + stop * r.height();
        let next = Color32::from_black_alpha(alpha);
        if alpha > 0 || color.a() > 0 {
            fade(p, Rect::from_x_y_ranges(r.x_range(), last..=y), color, next);
        }
        last = y;
        color = next;
    }
}

pub fn fade(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    for (pt, c) in [
        (r.left_top(), top),
        (r.right_top(), top),
        (r.right_bottom(), bottom),
        (r.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(pt, c)
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
}

// Fill the screen without stretching the cover. Fade the lock panel into the wallpaper.
pub fn backdrop(p: &Painter, r: Rect, cover: Option<&TextureHandle>, locked: bool) {
    let mut mesh = Mesh::default();
    let uv = if let Some(cover) = cover {
        mesh.texture_id = cover.id();
        let ratio = r.size() / cover.size_vec2();
        Rect::from_center_size(pos2(0.5, 0.5), ratio / ratio.max_elem())
    } else {
        Rect::from_min_max(epaint::WHITE_UV, epaint::WHITE_UV)
    };
    for (row, (y, light)) in [
        (0., 155),
        (0.12, 132),
        (0.4, 94),
        (0.6, 94),
        (0.88, 132),
        (1., 155),
    ]
    .into_iter()
    .enumerate()
    {
        let color = if locked && (y == 0. || y == 1.) {
            Color32::TRANSPARENT
        } else if cover.is_some() {
            Color32::from_gray(light)
        } else {
            Color32::BLACK
        };
        for x in [0., 1.] {
            let t = vec2(x, y);
            mesh.vertices.push(epaint::Vertex {
                pos: r.min + r.size() * t,
                uv: uv.min + uv.size() * t,
                color,
            });
        }
        if row > 0 {
            let i = row as u32 * 2;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i, i - 1, i + 1);
        }
    }
    p.add(mesh);
}
