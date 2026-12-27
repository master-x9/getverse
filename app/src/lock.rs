use super::*;

#[derive(serde::Deserialize)]
struct Display {
    id: u32,
    key: String,
    name: String,
    w: f32,
    h: f32,
}

unsafe extern "C" {
    fn verse_session() -> i32;
    fn verse_displays() -> *const std::ffi::c_char;
    fn verse_hide_lyrics();
    fn verse_lock_frame(id: u32, rgba: *const u8, w: u32, h: u32);
}

pub fn session() -> i32 {
    unsafe { verse_session() }
}

fn displays() -> Vec<Display> {
    let data = unsafe { CStr::from_ptr(verse_displays()) };
    serde_json::from_slice(data.to_bytes()).unwrap_or_default()
}

fn enabled(prefs: &Prefs, display: &Display, index: usize) -> bool {
    prefs
        .lock_displays
        .as_ref()
        .map_or(index == 0, |ids| ids.contains(&display.key))
}

pub fn settings(ui: &mut Ui, prefs: &mut Prefs) {
    ui.checkbox(&mut prefs.lock_screen, "Show lyrics on the Lock Screen");
    ui.small("Anyone nearby can see the lyrics and selected background during playback.");
    if prefs.lock_screen {
        let screens = displays();
        ui.separator();
        ui.strong("Lock Screen displays");
        for (index, screen) in screens.iter().enumerate() {
            let mut on = enabled(prefs, screen, index);
            if ui
                .push_id(screen.id, |ui| ui.checkbox(&mut on, &screen.name))
                .inner
                .changed()
            {
                let keys = prefs
                    .lock_displays
                    .get_or_insert_with(|| vec![screens[0].key.clone()]);
                if on {
                    keys.push(screen.key.clone());
                } else {
                    keys.retain(|key| *key != screen.key);
                }
            }
        }
        if !screens
            .iter()
            .enumerate()
            .any(|(i, screen)| enabled(prefs, screen, i))
        {
            ui.small("Choose at least one display to see lyrics when locked.");
        }
    }
    ui.separator();
}

fn stage(w: f32, h: f32) -> Vec2 {
    let height = (h * 0.48).floor();
    let width = w.floor();
    (vec2(width, height) * (1440. / width).min(1.)).round()
}

pub fn render(app: &App, ctx: &Context, session: i32) {
    if session != 1 || !app.lock_lyrics() {
        unsafe { verse_hide_lyrics() };
        ctx.request_repaint_after(Duration::from_millis(150));
        return;
    }
    for (i, display) in displays().iter().enumerate() {
        if !enabled(&app.prefs, display, i) {
            continue;
        }
        let id = display.id;
        let window = ViewportBuilder::default()
            .with_title("Verse lyric renderer")
            .with_inner_size(stage(display.w, display.h))
            .with_visible(false)
            .with_active(false)
            .with_mouse_passthrough(true)
            .with_decorations(false)
            .with_transparent(true);
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of(("locked", id)),
            window,
            |ctx, _| {
                let r = ctx.content_rect();
                let p = ctx.layer_painter(LayerId::background());
                app.screen_background(&p, r, true);
                app.playback(&p, r, app.prefs.style, true);
                // This hidden surface contains only the lyric scene, never the gallery or desktop.
                p.add(PaintCallback {
                    rect: r,
                    callback: std::sync::Arc::new(eframe::egui_glow::CallbackFn::new(
                        move |info, painter| {
                            let [w, h] = info.screen_size_px;
                            if w > 0 && h > 0 {
                                let frame = painter.read_screen_rgba([w, h]);
                                unsafe { verse_lock_frame(id, frame.pixels.as_ptr().cast(), w, h) };
                            }
                        },
                    )),
                });
            },
        );
    }
    ctx.request_repaint_after(Duration::from_millis(16));
}

#[test]
fn lock_settings_preserve_desktop_choices_and_safe_margins() {
    let mut prefs: Prefs = serde_json::from_str(r#"{"style":14,"scale":1.2}"#).unwrap();
    assert!(prefs.lock_screen && !prefs.desktop);
    assert_eq!(prefs.style, 14);
    for (i, (w, h)) in [(1470., 956.), (3840., 2160.), (768., 1366.), (5120., 1440.)]
        .into_iter()
        .enumerate()
    {
        let screen = Display {
            id: i as u32,
            key: i.to_string(),
            name: "Test".into(),
            w,
            h,
        };
        prefs.lock_displays = None;
        assert_eq!(enabled(&prefs, &screen, i), i == 0);
        prefs.lock_displays = Some(vec!["1".into()]);
        assert_eq!(enabled(&prefs, &screen, i), i == 1);
        let rect = stage(w, h);
        assert_eq!(rect.x, w.min(1440.));
        assert!(rect.y <= h * 0.48);
        assert!((rect.y - rect.x * (h * 0.48).floor() / w).abs() <= 0.5);
    }
}
