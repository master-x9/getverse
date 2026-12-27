use super::*;
use image::{GrayImage, imageops};
use std::sync::{Arc, OnceLock};

#[repr(C)]
#[derive(Default)]
struct Metrics {
    width: usize,
    height: usize,
    em: f32,
    advance: f32,
    x: f32,
    y: f32,
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn verse_ink(
        s: *const u8,
        len: usize,
        style: usize,
        measure: bool,
        out: *mut Metrics,
    ) -> *mut u8;
    fn free(ptr: *mut std::ffi::c_void);
}

#[cfg(target_os = "macos")]
fn raster(s: &str, font: usize) -> (Metrics, GrayImage) {
    let mut m = Metrics::default();
    let data = unsafe { verse_ink(s.as_ptr(), s.len(), font, false, &mut m) };
    if data.is_null() {
        return (m, GrayImage::new(1, 1));
    }
    // verse_ink returns one alpha byte for each pixel, allocated by malloc.
    let pixels = unsafe { std::slice::from_raw_parts(data, m.width * m.height).to_vec() };
    unsafe { free(data.cast()) };
    let mask = GrayImage::from_raw(m.width as u32, m.height as u32, pixels).unwrap();
    (m, mask)
}

#[cfg(not(target_os = "macos"))]
fn raster(s: &str, font: usize) -> (Metrics, GrayImage) {
    use ab_glyph::{Font, FontArc, ScaleFont};
    static FALLBACK: OnceLock<FontArc> = OnceLock::new();
    let face = FALLBACK.get_or_init(|| {
        let d = FontDefinitions::default();
        FontArc::try_from_vec(
            d.font_data[&d.families[&FontFamily::Proportional][0]]
                .font
                .to_vec(),
        )
        .unwrap()
    });
    let s = if font == usize::MAX { "•" } else { s };
    let em = (1800. / s.chars().count().max(1) as f32).clamp(1., 160.);
    let f = face.as_scaled(em);
    let mut x = 0.;
    let mut bounds = Rect::NOTHING;
    let glyphs: Vec<_> = s
        .chars()
        .filter_map(|c| {
            let mut g = f.scaled_glyph(c);
            g.position.x = x;
            x += f.h_advance(g.id);
            let g = f.outline_glyph(g)?;
            let b = g.px_bounds();
            bounds = bounds.union(Rect::from_min_max(
                pos2(b.min.x, b.min.y),
                pos2(b.max.x, b.max.y),
            ));
            Some(g)
        })
        .collect();
    if glyphs.is_empty() {
        return (
            Metrics {
                advance: x / em,
                ..Default::default()
            },
            GrayImage::new(1, 1),
        );
    }
    let mut mask = GrayImage::new(bounds.width() as u32, bounds.height() as u32);
    for g in glyphs {
        let v = g.px_bounds().min;
        g.draw(|i, j, a| {
            mask.put_pixel(
                i + (v.x - bounds.left()) as u32,
                j + (v.y - bounds.top()) as u32,
                image::Luma([(a * 255.) as u8]),
            )
        });
    }
    (
        Metrics {
            width: mask.width() as usize,
            height: mask.height() as usize,
            em,
            advance: x / em,
            x: bounds.center().x / em,
            y: bounds.center().y / em,
        },
        mask,
    )
}

struct Mask {
    pixels: GrayImage,
    sharp: TextureHandle,
    soft: [OnceLock<(TextureHandle, Vec2)>; 3],
}

#[derive(Clone)]
pub struct Ink {
    pub aspect: f32,
    pub em: Vec2,
    pub advance: f32,
    pub offset: Vec2,
    mask: Arc<Mask>,
}

fn upload(p: &Painter, pixels: &GrayImage) -> TextureHandle {
    let size = [pixels.width() as usize, pixels.height() as usize];
    let data = pixels
        .iter()
        .copied()
        .map(Color32::from_white_alpha)
        .collect();
    p.ctx().load_texture(
        "ink",
        ColorImage::new(size, data),
        TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
    )
}

#[derive(Default, Clone)]
struct Cache {
    used: usize,
    serial: u64,
    runs: std::collections::HashMap<Id, (u64, Ink)>,
    #[cfg(target_os = "macos")]
    widths: std::collections::HashMap<Id, f32>,
}

// Wall measures neighbouring lines before it knows which will be visible.
#[cfg(target_os = "macos")]
pub fn advance(p: &Painter, s: &str, font: usize) -> f32 {
    let id = Id::new((s, font));
    p.ctx().data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<Cache>(Id::new("type masks"));
        if let Some((_, run)) = cache.runs.get(&id) {
            return run.advance;
        }
        if cache.widths.len() >= 4096 {
            cache.widths.clear();
        }
        *cache.widths.entry(id).or_insert_with(|| {
            let mut m = Metrics::default();
            unsafe { verse_ink(s.as_ptr(), s.len(), font, true, &mut m) };
            m.advance
        })
    })
}

#[cfg(not(target_os = "macos"))]
pub fn advance(p: &Painter, s: &str, font: usize) -> f32 {
    word(p, s, font).advance
}

pub fn word(p: &Painter, s: &str, font: usize) -> Ink {
    let id = Id::new((s, font));
    let cache_id = Id::new("type masks");
    if let Some(existing) = p.ctx().data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<Cache>(cache_id);
        cache.serial += 1;
        let (stamp, run) = cache.runs.get_mut(&id)?;
        *stamp = cache.serial;
        Some(run.clone())
    }) {
        return existing;
    }
    let (m, pixels) = raster(s, font);
    let count = pixels.len();
    let run = Ink {
        aspect: m.width as f32 / m.height.max(1) as f32,
        em: vec2(m.width as f32, m.height as f32) / m.em.max(0.00001),
        advance: m.advance,
        offset: vec2(m.x, m.y),
        mask: Arc::new(Mask {
            sharp: upload(p, &pixels),
            pixels,
            soft: Default::default(),
        }),
    };
    p.ctx().data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<Cache>(cache_id);
        cache.used += count;
        while cache.runs.len() >= 384 || cache.used > 12_000_000 {
            let Some((&key, _)) = cache.runs.iter().min_by_key(|(_, (stamp, _))| stamp) else {
                break;
            };
            cache.used -= cache.runs.remove(&key).unwrap().1.mask.pixels.len();
        }
        cache.runs.insert(id, (cache.serial, run.clone()));
    });
    run
}

pub fn symbol(p: &Painter, name: &str) -> Ink {
    word(p, name, usize::MAX)
}

impl Ink {
    pub fn id(&self) -> TextureId {
        self.mask.sharp.id()
    }

    pub fn pixels(&self) -> &GrayImage {
        &self.mask.pixels
    }

    pub fn draw(&self, p: &Painter, c: Pos2, h: f32, tint: Color32, blur: f32) {
        self.draw_rotated(p, c, h, tint, blur, 0.);
    }

    pub fn draw_rotated(&self, p: &Painter, c: Pos2, h: f32, tint: Color32, blur: f32, angle: f32) {
        if h <= 0. || self.aspect == 0. || tint.a() == 0 {
            return;
        }
        let paint = |id, size: Vec2, color: Color32| {
            if color.a() == 0 {
                return;
            }
            let r = Rect::from_center_size(c, size * h);
            let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
            if angle == 0. {
                p.image(id, r, uv, color);
            } else {
                let mut mesh = Mesh::with_texture(id);
                mesh.add_rect_with_uv(r, uv, color);
                mesh.rotate(emath::Rot2::from_angle(angle), c);
                p.add(mesh);
            }
        };
        let size = vec2(self.aspect, 1.);
        if blur <= 0.001 {
            paint(self.id(), size, tint);
            return;
        }
        // Interpolate cached downsamples, keeping animation cost independent of font size.
        const RADII: [f32; 4] = [0., 0.035, 0.09, 0.19];
        let b = blur.min(RADII[3]);
        let i = RADII.partition_point(|&x| x < b).clamp(1, 3);
        let mix = (b - RADII[i - 1]) / (RADII[i] - RADII[i - 1]);
        for (level, weight) in [(i - 1, 1. - mix), (i, mix)] {
            if weight < 0.001 {
                continue;
            }
            let col = alpha(tint, weight);
            if level == 0 {
                paint(self.id(), size, col);
                continue;
            }
            let (tex, extent) = self.mask.soft[level - 1].get_or_init(|| {
                let h = 48;
                let w = (self.aspect * h as f32).round().clamp(1., 720.) as u32;
                let sigma = RADII[level] * h as f32;
                let pad = (sigma * 3.).ceil() as u32;
                let resized = imageops::thumbnail(self.pixels(), w, h);
                let mut buf = GrayImage::new(w + pad * 2, h + pad * 2);
                imageops::replace(&mut buf, &resized, pad.into(), pad.into());
                let margin = vec2(self.aspect / w as f32, 1. / h as f32) * (pad * 2) as f32;
                (upload(p, &imageops::fast_blur(&buf, sigma)), size + margin)
            });
            paint(tex.id(), *extent, col);
        }
    }
}

#[test]
fn native_text_and_symbols_have_usable_masks() {
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), |ctx| {
        let p = ctx.layer_painter(LayerId::background());
        for s in ["Verse", "में", "मेरे", "café", "موسيقى", "星空", "e\u{301}"]
        {
            let width = advance(&p, s, 0);
            let g = word(&p, s, 0);
            assert_eq!(g.advance, width);
            assert!(g.em.x > 0. && g.em.y > 0. && g.advance > 0., "{s}");
            assert!(g.pixels().iter().any(|&v| v > 128), "{s}");
            assert!(g.offset.is_finite());
            assert_eq!(g.id(), word(&p, s, 0).id());
            g.draw_rotated(&p, pos2(80., 40.), 40., W, 0.1, 0.1);
        }
        assert!(word(&p, "Verse", 0).offset.y < 0.);
        assert!(symbol(&p, "heart.fill").aspect > 0.);
        assert_eq!(word(&p, "", 0).aspect, 0.);
        assert!(word(&p, " ", 0).advance > 0.);
    });
}
