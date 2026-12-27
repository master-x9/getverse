use eframe::egui::*;

pub const PALETTES: [[i32; 4]; 19] = [
    [0x102d50, 0x09192f, 0x326c99, 0xffb269],
    [0x451548, 0x210f2e, 0xa23676, 0xff945b],
    [0x074338, 0x022323, 0x199888, 0xffdf88],
    [0x48204a, 0x1e0b2c, 0xc1575b, 0xffc26a],
    [0x11174a, 0x080c2c, 0x4946a5, 0xff6645],
    [0x3d104c, 0x200b32, 0x853fb7, 0xff62ae],
    [0x03382c, 0x021e1b, 0x118657, 0xa7ffc4],
    [0x57230e, 0x240e0a, 0xb85423, 0xffb356],
    [0x2c2060, 0x100b2d, 0x5956bc, 0xd9a0ff],
    [0x102856, 0x050e21, 0x3268b5, 0x74c6ff],
    [0x063327, 0x031a12, 0x1e7744, 0x99fbae],
    [0x153358, 0x09172d, 0x4776a0, 0xffdc9e],
    [0x521535, 0x220d24, 0xc53f80, 0xff9950],
    [0x3e0d25, 0x190912, 0x921c3a, 0xff4946],
    [0x121730, 0x060a1b, 0x555886, 0xffe9c7],
    [0x3d2011, 0x160d0b, 0xa95919, 0xffca56],
    [0x0c205b, 0x070d22, 0x243e88, 0x889fff],
    [0x430f20, 0x180910, 0x92203b, 0xff9c99],
    [0x2a2340, 0x120f20, 0x6a5c84, 0xeaeaff],
];

// The gallery light runs from the upper left into a bright band on the right.
pub fn sky(ctx: &Context, variant: usize) -> TextureHandle {
    let [left, top, mid, right] =
        PALETTES[variant].map(|v| super::unpack(v).to_array().map(f32::from));
    let (w, h) = (1280, 640);
    let mut pixels = Vec::with_capacity(w * h);
    let mut seed = 42u32;
    for j in 0..h {
        let y = j as f32 / h as f32;
        let fade = 1. - super::scenes::ease((y - 0.38) / 0.57);
        for i in 0..w {
            let x = i as f32 / w as f32;
            let beam = (-((y - 0.55 + 0.15 * x) * 3.1).powi(2)).exp();
            let light = beam * super::scenes::ease((x - 0.37) * 1.48);
            let tint = beam * super::scenes::ease((x + 0.12) * 1.32);
            let edge = (1. - x * 1.9).max(0.);
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let grain = ((seed >> 24) as f32 - 128.) * 0.097;
            let channel = |k: usize| {
                let base = top[k] + (left[k] - top[k]) * edge;
                let c = base + (mid[k] - base) * tint;
                ((c + (right[k] - c) * light + grain) * fade) as u8
            };
            pixels.push(Color32::from_rgb(channel(0), channel(1), channel(2)));
        }
    }
    ctx.load_texture(
        format!("sky{variant}"),
        ColorImage::new([w, h], pixels),
        TextureOptions::LINEAR,
    )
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
