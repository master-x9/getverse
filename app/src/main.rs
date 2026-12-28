use eframe::egui::*;
use std::{
    ffi::{CStr, CString},
    path::PathBuf,
    time::Duration,
};
mod ink;
#[cfg(target_os = "macos")]
mod lock;
mod roman;
mod scenes;
mod sky;
mod song;
mod symbols;
use ecolor::Color32;
use scenes::{NAMES, NOTES, Scene, group};
use song::Player;
const W: Color32 = Color32::WHITE;
const BG: Color32 = Color32::BLACK;
const DIM: Color32 = Color32::from_rgb(162, 162, 172);
const FONTS: [&str; 7] = [
    "SF Pro",
    "SF Rounded",
    "New York",
    "Helvetica Neue",
    "Avenir Next",
    "Futura",
    "Didot",
];
const PALETTE: [i32; 4] = [0xffa380, 0xfcd17a, 0x9ebdff, 0xde9efa];
fn unpack(c: i32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
fn alpha(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0., 1.))
}
fn bold(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("Bold".into()))
}
fn fonts(ctx: &Context) {
    let mut d = FontDefinitions::default();
    let base = "/System/Library/Fonts/";
    let read = |name: &str| std::fs::read(format!("{base}{name}"));
    let mut fallback = d.families[&FontFamily::Proportional].clone();
    if let Ok(bytes) = read("SFNS.ttf") {
        d.font_data
            .insert("UI".into(), FontData::from_owned(bytes).into());
        fallback.insert(0, "UI".into());
    }
    for path in ["Apple Symbols.ttf", "Supplemental/Arial Unicode.ttf"] {
        if let Ok(bytes) = read(path) {
            d.font_data
                .insert(path.into(), FontData::from_owned(bytes).into());
            fallback.push(path.into())
        }
    }
    d.families
        .insert(FontFamily::Proportional, fallback.clone());
    if let Ok(bytes) = read("HelveticaNeue.ttc") {
        let mut data = FontData::from_owned(bytes);
        data.index = 1;
        d.font_data.insert("Bold".into(), data.into());
        fallback.insert(0, "Bold".into());
    }
    d.families.insert(FontFamily::Name("Bold".into()), fallback);
    ctx.set_fonts(d);
}
#[derive(serde::Serialize, serde::Deserialize, PartialEq, Clone, Copy, Debug)]
enum Backdrop {
    AlbumArt,
    Black,
    Classic,
}
const BACKDROPS: [(i32, Backdrop, &str); 3] = [
    (8, Backdrop::AlbumArt, "Dimmed Album Art"),
    (9, Backdrop::Black, "Solid Black"),
    (30, Backdrop::Classic, "Classic"),
];

#[derive(serde::Serialize, serde::Deserialize, PartialEq, Clone)]
#[serde(default)]
struct Prefs {
    style: usize,
    pins: [bool; 19],
    colors: [Color32; 3],
    scale: f32,
    font: usize,
    auto: bool,
    keep: bool,
    delay: f32,
    awake: bool,
    desktop: bool,
    lock_screen: bool,
    backdrop: Backdrop,
    lock_displays: Option<Vec<String>>,
    tilt: bool,
    expanded: bool,
    players: [bool; 2],
    online: bool,
    roman: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            style: 0,
            pins: [false; 19],
            colors: [W, unpack(PALETTE[0]), W],
            scale: 1.,
            font: 0,
            auto: false,
            keep: false,
            delay: 0.,
            awake: false,
            desktop: false,
            lock_screen: true,
            backdrop: Backdrop::AlbumArt,
            lock_displays: None,
            tilt: true,
            expanded: false,
            players: [false; 2],
            online: true,
            roman: true,
        }
    }
}
struct App {
    prefs: Prefs,
    browse: usize,
    filter: usize,
    player: Player,
    demo: Player,
    tab: usize,
    full: bool,
    top: bool,
    sky: [std::cell::OnceCell<TextureHandle>; 19],
    shot: Option<PathBuf>,
    frame: usize,
}
fn main() -> eframe::Result {
    let shot = std::env::args_os()
        .skip_while(|x| x != "--screenshot")
        .nth(1)
        .map(PathBuf::from);
    let capture = shot.is_some();
    let v = ViewportBuilder::default()
        .with_title("Verse")
        // Keep the bundle's Verse.icns in the Dock when eframe starts.
        .with_icon(IconData::default())
        // Glow chooses the shared surface's transparency from the main window.
        .with_transparent(true)
        .with_inner_size([1180., 740.])
        .with_min_inner_size([940., 620.])
        .with_fullsize_content_view(true)
        .with_title_shown(false)
        .with_titlebar_shown(false)
        .with_active(!capture);
    #[cfg(target_os = "windows")]
    let v = if capture {
        v.with_window_level(WindowLevel::AlwaysOnBottom)
    } else {
        v
    };
    let opts = eframe::NativeOptions {
        viewport: v,
        centered: true,
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(move |b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            if capture {
                b.with_activate_ignoring_other_apps(false);
            }
        })),
        ..Default::default()
    };
    eframe::run_native(
        "Verse",
        opts,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            let app = App::new(ctx, shot);
            if !capture {
                app.menu()
            }
            Ok(Box::new(app))
        }),
    )
}
fn hit(ui: &Ui, r: Rect, name: &str) -> Response {
    let response = ui
        .interact(r, ui.make_persistent_id(name), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    response
}
fn center(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_center_size(pos2(x, y), vec2(w, h))
}
fn text(p: &Painter, pt: Pos2, s: &str, font: FontId, c: Color32) {
    p.text(pt, Align2::LEFT_CENTER, s, font, c);
}
fn glyph(p: &Painter, c: Pos2, icon: &str, sz: f32, color: Color32) {
    let t = |x, y| c + vec2(x, y) * sz;
    let line = |points: Vec<Pos2>| {
        p.add(Shape::line(
            points,
            Stroke::new((sz * 0.09).max(1.25), color),
        ));
    };
    match icon {
        "wave" => {
            for (i, h) in [0.13, 0.33, 0.5, 0.25, 0.39, 0.15].iter().enumerate() {
                let x = (i as f32 - 2.5) * 0.185;
                p.rect_filled(
                    Rect::from_center_size(t(x, 0.), vec2(sz * 0.103, h * 2. * sz)),
                    3,
                    color,
                );
            }
        }
        "pause" => {
            for x in [-0.18, 0.18] {
                p.rect_filled(
                    Rect::from_center_size(t(x, 0.), vec2(sz * 0.19, sz * 0.74)),
                    2,
                    color,
                );
            }
        }
        "play" => {
            p.add(Shape::convex_polygon(
                vec![t(-0.25, -0.4), t(0.39, 0.), t(-0.25, 0.4)],
                color,
                Stroke::NONE,
            ));
        }
        "plus" => {
            line(vec![t(-0.38, 0.), t(0.38, 0.)]);
            line(vec![t(0., -0.38), t(0., 0.38)])
        }
        "settings" => {
            for (x, y) in [(-0.13, -0.32), (0.2, 0.), (-0.19, 0.32)] {
                line(vec![t(-0.46, y), t(0.46, y)]);
                p.circle_filled(t(x, y), sz * 0.14, color);
                p.circle_filled(t(x, y), sz * 0.057, BG);
            }
        }
        "pin" | "pinned" => {
            let a = vec![
                t(-0.04, -0.45),
                t(0.45, 0.04),
                t(0.31, 0.08),
                t(0.1, 0.27),
                t(0.08, 0.45),
                t(-0.45, -0.08),
                t(-0.27, -0.1),
                t(-0.08, -0.31),
            ];
            if icon == "pinned" {
                p.add(Shape::convex_polygon(a.clone(), color, Stroke::NONE));
            }
            p.add(Shape::closed_line(a, Stroke::new(sz * 0.085, color)));
            line(vec![t(-0.17, 0.17), t(-0.48, 0.48)])
        }
        "left" | "right" => {
            let d = if icon == "right" { 1. } else { -1. };
            line(vec![
                t(-0.15 * d, -0.31),
                t(0.16 * d, 0.),
                t(-0.15 * d, 0.31),
            ])
        }
        "down" => line(vec![t(-0.3, -0.13), t(0., 0.14), t(0.3, -0.13)]),
        "check" => line(vec![t(-0.42, 0.), t(-0.1, 0.3), t(0.43, -0.32)]),
        "display" => {
            p.rect_stroke(
                Rect::from_center_size(t(0., -0.06), vec2(sz, sz * 0.7)),
                3,
                Stroke::new(1.5_f32, color),
                StrokeKind::Middle,
            );
            line(vec![t(0., 0.29), t(0., 0.48)]);
            line(vec![t(-0.27, 0.48), t(0.27, 0.48)])
        }
        "expand" => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    line(vec![
                        t(x * 0.17, y * 0.42),
                        t(x * 0.42, y * 0.42),
                        t(x * 0.42, y * 0.17),
                    ])
                }
            }
        }
        _ => (),
    }
}
fn pill(ui: &Ui, r: Rect, name: &str, icon: &str, label: &str, bright: bool) -> bool {
    let b = hit(ui, r, name);
    let p = ui.painter();
    let col = if bright { BG } else { W };
    p.rect_filled(
        r,
        28,
        if bright {
            if b.hovered() { Color32::LIGHT_GRAY } else { W }
        } else {
            Color32::from_white_alpha(if b.hovered() { 48 } else { 22 })
        },
    );
    p.rect_stroke(
        r,
        28,
        Stroke::new(
            1_f32,
            Color32::from_white_alpha(if b.has_focus() { 180 } else { 31 }),
        ),
        StrokeKind::Inside,
    );
    let c = r.center();
    if !icon.is_empty() {
        glyph(
            p,
            if label.is_empty() {
                c
            } else {
                r.left_center() + vec2(22., 0.)
            },
            icon,
            16.,
            col,
        )
    }
    if !label.is_empty() {
        p.text(
            c + vec2(if icon.is_empty() { 0. } else { 10. }, 0.),
            Align2::CENTER_CENTER,
            label,
            bold(13.5),
            col,
        );
    }
    b.on_hover_text(name).clicked()
}
fn switch(ui: &mut Ui, on: &mut bool, label: &str, tint: Color32) -> bool {
    let (r, mut response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, label));
    let phase = ui.ctx().animate_bool(response.id, *on);
    let p = ui.painter();
    text(p, r.left_center(), label, FontId::proportional(14.5), W);
    let track = center(r.right() - 18., r.center().y, 36., 21.);
    p.rect_filled(track, 11, alpha(W, 0.22).lerp_to_gamma(tint, phase));
    if response.has_focus() || response.hovered() {
        p.rect_stroke(
            track.expand(2.),
            13,
            Stroke::new(1_f32, alpha(W, 0.62)),
            StrokeKind::Outside,
        );
    }
    p.circle_filled(track.center() + vec2(15. * phase - 7.5, 0.), 8.5, W);
    response.on_hover_cursor(CursorIcon::PointingHand).changed()
}
fn status_color(status: &str) -> Color32 {
    unpack(match status {
        "Synced" | "Playing" | "Ready" => 0x69d482,
        "Paused" | "Connecting…" => 0xffcc42,
        "Allow Automation" | "No response" | "Not installed" | "No playback time"
        | "No song title" => 0xff756e,
        _ => 0x999aa0,
    })
}
fn player_icon(p: &Painter, c: Pos2, i: usize, size: f32) {
    p.rect_filled(
        center(c.x, c.y, size, size),
        (size * 0.24) as u8,
        unpack(0x131415),
    );
    if i == 0 {
        p.circle_filled(c, size * 0.406, unpack(0x1ed760));
        for j in 0..3 {
            let y = j as f32 * 0.126 - 0.139;
            let dx = 0.273 - j as f32 * 0.036;
            let points = (0..=12)
                .map(|k| {
                    let u = k as f32 / 6. - 1.;
                    c + vec2(dx * u, y + 0.046 * u * u + 0.036 * u) * size
                })
                .collect();
            p.add(Shape::line(
                points,
                Stroke::new(size * (0.08 - j as f32 * 0.011), BG),
            ));
        }
    } else {
        let pink = unpack(0xff3052);
        for d in [-1., 1.] {
            let pt = c + vec2(d * 0.176 + 0.06, d * (-0.038)) * size;
            p.rect_filled(center(pt.x, pt.y, size * 0.051, size * 0.489), 1, pink);
            p.add(Shape::ellipse_filled(
                pt + vec2(-0.075, 0.208) * size,
                vec2(0.11, 0.086) * size,
                pink,
            ));
        }
        p.add(Shape::convex_polygon(
            [(-0.14, -0.21), (0.26, -0.30), (0.26, -0.17), (-0.14, -0.08)]
                .map(|(x, y)| c + vec2(x, y) * size)
                .to_vec(),
            pink,
            Stroke::NONE,
        ));
    }
}
const PREVIEW_LINES: [usize; 19] = [0, 2, 4, 8, 6, 2, 4, 8, 6, 2, 4, 6, 4, 5, 1, 2, 3, 7, 8];

fn gallery_stage(hero: Rect, id: usize) -> Rect {
    let height = (hero.height() - 318.).max(120.);
    let center = hero.center_top() + vec2(0., 86. + height * 0.5);
    let ratio = match id {
        16 => 1.72,
        17 => 1.82,
        _ => 1.,
    };
    let width = (hero.width() * 0.67).max(320.).min(hero.width() - 64.);
    Rect::from_center_size(center, vec2(width, height / ratio))
}

fn stack_stage(screen: Rect) -> Rect {
    Rect::from_min_size(
        screen.min + vec2(0., screen.height() * 0.28),
        vec2(screen.width(), screen.height() * 0.56),
    )
}
fn change_delay(delay: f32, dir: f32) -> f32 {
    ((delay * 10. + dir).round() / 10.).clamp(-20., 20.)
}
impl App {
    fn new(ctx: &Context, shot: Option<PathBuf>) -> Self {
        let capture = shot.is_some();
        let mut prefs: Prefs = if capture {
            Prefs::default()
        } else {
            serde_json::from_slice(unsafe {
                CStr::from_ptr(song::preferences(std::ptr::null())).to_bytes()
            })
            .unwrap_or_default()
        };
        prefs.style = prefs.style.min(18);
        prefs.font = prefs.font.min(FONTS.len() - 1);
        prefs.scale = prefs.scale.clamp(0.5, 1.6);
        prefs.delay = prefs.delay.clamp(-20., 20.);
        if !prefs.keep {
            prefs.delay = 0.
        }
        let browse = prefs.style;
        fonts(ctx);
        ctx.style_mut(|s| {
            s.visuals = Visuals::dark();
            s.visuals.widgets.noninteractive.fg_stroke.color = W;
            s.visuals.panel_fill = BG;
            s.spacing.item_spacing = vec2(8., 9.);
            s.spacing.button_padding = vec2(12., 7.);
            s.visuals.window_fill = unpack(0x212127);
            s.visuals.window_corner_radius = 16.into();
            s.spacing.window_margin = 18.into();
        });
        let mut player = Player::default();
        player.online = prefs.online;
        player.roman = prefs.roman;
        if prefs.players.contains(&true) {
            player.connect(prefs.players)
        }
        App {
            sky: Default::default(),
            prefs,
            browse,
            filter: 0,
            player,
            demo: Player::default(),
            tab: 0,
            full: false,
            top: false,
            shot,
            frame: 0,
        }
    }

    fn menu_text(&self) -> String {
        let mut menu = String::from("01Open Verse\n02");
        menu.push_str(if self.prefs.desktop {
            "Hide overlay"
        } else {
            "Show overlay"
        });
        menu.push_str("\n03Timing and playback\n04");
        menu.push_str(if self.prefs.awake {
            "✓ Keep screen awake"
        } else {
            "Keep screen awake"
        });
        #[cfg(target_os = "macos")]
        menu.push_str(if self.prefs.lock_screen {
            "\n06✓ Show lyrics on the Lock Screen"
        } else {
            "\n06Show lyrics on the Lock Screen"
        });
        menu.push_str(if self.full {
            "\n07Exit Full Screen"
        } else {
            "\n07Enter Full Screen"
        });
        menu.push_str("\n\n00Full Screen & Lock Screen");
        for (tag, mode, label) in BACKDROPS {
            let check = if self.prefs.backdrop == mode {
                "✓ "
            } else {
                ""
            };
            menu.push_str(&format!("\n{tag:02}{check}{label}"));
        }
        if self.prefs.pins.contains(&true) {
            menu.push('\n');
        }
        for (i, s) in NAMES.iter().enumerate() {
            if self.prefs.pins[i] {
                menu.push_str(&format!(
                    "\n{}{}{}",
                    10 + i,
                    if i == self.prefs.style { "✓ " } else { "" },
                    s
                ))
            }
        }
        menu.push_str("\n\n05Quit Verse");
        menu
    }
    fn menu(&self) {
        unsafe { song::menu_set(CString::new(self.menu_text()).unwrap().as_ptr()) }
    }
    fn wants_art(&self) -> bool {
        self.prefs.auto
            || (self.prefs.backdrop == Backdrop::AlbumArt && (self.full || self.prefs.lock_screen))
    }
    fn handle_menu(&mut self, ctx: &Context, choice: i32) {
        match choice {
            0 => (),
            2 => self.prefs.desktop = !self.prefs.desktop,
            1 | 3 | 7 => {
                if choice == 7 {
                    self.full = !self.full;
                    self.tab = 0;
                } else if choice == 3 {
                    self.tab = 1;
                }
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            4 => self.prefs.awake = !self.prefs.awake,
            5 => ctx.send_viewport_cmd(ViewportCommand::Close),
            6 => self.prefs.lock_screen = !self.prefs.lock_screen,
            n @ 10..=28 => {
                self.prefs.style = (n - 10) as usize;
                self.browse = self.prefs.style;
                self.top = true
            }
            _ => {
                if let Some(&(_, mode, _)) = BACKDROPS.iter().find(|(tag, _, _)| *tag == choice) {
                    self.prefs.backdrop = mode;
                }
            }
        }
    }
    fn advance(&mut self, by: usize) {
        self.browse = (self.browse + by) % 19;
        self.top = true
    }
    fn current(&self) -> f32 {
        let lead = if self.player.demo || self.player.follow {
            0.
        } else {
            0.18
        };
        self.player.pos - self.prefs.delay + lead
    }
    fn preview(&mut self, ui: &Ui, p: &Painter, r: Rect) {
        if self.player.can_retry_lyrics() {
            let panel = Rect::from_center_size(r.center(), vec2(r.width(), 174.));
            let message = Rect::from_min_max(panel.min, panel.max - vec2(0., 56.));
            self.playback(p, message, self.browse, self.full);
            let retry = center(panel.center().x, panel.bottom() - 21., 142., 42.);
            if pill(ui, retry, "Retry lyrics", "", "Retry lyrics", true) {
                self.player.find_lyrics();
            }
            return;
        }
        if self.player.online || self.player.active.is_none() || !self.player.lines.is_empty() {
            self.playback(p, r, self.browse, self.full);
            return;
        }
        let c = r.center();
        let mut message = text::LayoutJob::simple(
            "Share song titles and artists with LRCLIB to get synced lyrics as you listen.".into(),
            FontId::proportional(15.),
            W,
            r.width().min(310.),
        );
        message.halign = Align::Center;
        let message = p.layout_job(message);
        let top = c.y - (message.size().y + 60.) * 0.5;
        let button_y = top + message.size().y + 39.;
        p.galley(pos2(c.x, top), message, W);
        if pill(
            ui,
            center(c.x, button_y, 204., 42.),
            "Allow automatic lyrics",
            "",
            "Allow automatic lyrics",
            true,
        ) {
            self.player.online = true;
            self.player.find_lyrics();
        }
    }
    fn playback(&self, p: &Painter, r: Rect, id: usize, large: bool) {
        if !self.player.demo {
            self.scene_at(p, r, id, false, self.current(), large);
            return;
        }
        let phase = self.current().rem_euclid(song::DEMO_LOOP);
        let mut layer = p.clone();
        layer.multiply_opacity((phase / 0.16).min((song::DEMO_LOOP - phase) / 0.24).min(1.));
        let first = PREVIEW_LINES[id];
        let mut at = self.player.lines[first].start - 0.2 + phase;
        if id < 4 {
            // The preview's lead and tail must not pull in neighbouring stacks.
            if phase < 0.2 {
                return;
            }
            at = at.min(self.player.lines[first + 1].end);
        }
        self.scene_at(&layer, r, id, false, at, large);
    }

    fn scene(&self, p: &Painter, r: Rect, id: usize, sample: bool) {
        self.scene_at(p, r, id, sample, self.current(), false)
    }

    fn scene_at(&self, p: &Painter, r: Rect, id: usize, sample: bool, mut time: f32, large: bool) {
        let mut prefs = self.prefs.clone();
        if large && prefs.backdrop != Backdrop::Classic {
            prefs.scale = (prefs.scale * 1.25).min(1.6);
        }
        let mut who = &self.player;
        let glance = id == 12
            && who
                .lines
                .first()
                .is_some_and(|l| l.start >= 6. && time >= (l.start - 14.).max(0.2));
        let paused_gap = if !sample && !who.demo && !who.playing && !matches!(id, 9..=12) {
            let next = who.lines.partition_point(|line| line.start <= time);
            (next > 0 && time >= who.lines[next - 1].end + 0.8).then_some(next)
        } else {
            None
        };
        if !sample
            && (who.lines.is_empty()
                || (!who.demo && time < who.lines[0].start && !glance)
                || paused_gap.is_some())
        {
            if p.ctx().viewport_id() == ViewportId::ROOT {
                let c = r.center();
                let mut title =
                    text::LayoutJob::simple(who.title.clone(), bold(25.), W, r.width() * 0.75);
                if who.lines.is_empty() {
                    title.wrap.max_rows = 2;
                }
                let heading = p.layout_job(title);
                let note = if who.lines.is_empty() {
                    who.note.clone()
                } else if let Some(next) = paused_gap {
                    who.lines.get(next).map_or_else(
                        || "Paused after the last lyric".to_owned(),
                        |line| format!("Paused · Next line in {:.0} s", (line.start - time).ceil()),
                    )
                } else {
                    format!(
                        "Lyrics start in {:.0} s",
                        (who.lines[0].start - time).ceil()
                    )
                };
                let caption = p.layout(
                    note,
                    FontId::proportional(15.),
                    alpha(W, 0.82),
                    r.width() * 0.94,
                );
                let height = heading.size().y + caption.size().y + 9.;
                let top = c.y - height * 0.5;
                p.galley(pos2(c.x - heading.size().x * 0.5, top), heading, W);
                p.galley(
                    pos2(
                        c.x - caption.size().x * 0.5,
                        top + height - caption.size().y,
                    ),
                    caption,
                    W,
                );
            }
            return;
        }
        if sample {
            // A fixed, settled moment for each card. Hover never advances the demo.
            let n = PREVIEW_LINES[id] + 1;
            who = &self.demo;
            time = who.lines[n].start + 1.23;
            prefs.scale = 1.;
            if prefs.auto
                && let Some(color) = self.player.accent()
            {
                prefs.colors[0] = unpack(color);
            }
            prefs.auto = false;
        } else if !who.demo && time > who.lines.last().unwrap().end + 0.8 {
            return;
        }
        let mut clip = r;
        if !sample && matches!(id, 16 | 17) {
            // The record grooves and rose petals extend above the center of the lettering.
            clip.min.y -= r.height() * 0.13;
        }
        let mut layer = p.with_clip_rect(clip.intersect(p.clip_rect()));
        if !who.demo {
            layer.multiply_opacity(scenes::ease(
                (who.lines.last().unwrap().end + 0.8 - time) / 0.35,
            ));
        }
        Scene {
            p: &layer,
            r,
            id,
            prefs: &prefs,
            player: who,
            time,
            sample,
            capture: self.shot.is_some(),
        }
        .draw()
    }
    fn full_screen(&mut self, ui: &mut Ui) {
        let r = ui.max_rect();
        self.screen_background(ui.painter(), r, false);
        let inset = if self.prefs.backdrop == Backdrop::Classic {
            Vec2::splat(52.)
        } else {
            r.size() * vec2(0.025, 0.045)
        };
        self.preview(ui, ui.painter(), r.shrink2(inset));
        let close = center(r.right() - 75., 55., 100., 36.);
        let show_controls = ui.input(|i| {
            i.pointer.time_since_last_movement() < 2.
                || i.pointer.hover_pos().is_some_and(|p| close.contains(p))
                || i.key_pressed(Key::Tab)
        }) || ui
            .memory(|m| m.has_focus(ui.make_persistent_id("Exit full screen")));
        if show_controls && pill(ui, close, "Exit full screen", "expand", "Close", false) {
            self.full = false
        }
    }
    fn screen_background(&self, p: &Painter, r: Rect, locked: bool) {
        let cover = match self.prefs.backdrop {
            Backdrop::Classic => {
                if !locked {
                    self.background(p, r, self.browse, true);
                }
                return;
            }
            Backdrop::Black => None,
            Backdrop::AlbumArt => self.player.cover_texture(p.ctx()),
        };
        sky::backdrop(p, r, cover, locked);
    }
    fn background(&self, p: &Painter, r: Rect, id: usize, hero: bool) {
        let texture = self.sky[id].get_or_init(|| sky::sky(p.ctx(), id));
        let rect = epaint::RectShape::filled(r, if hero { 0 } else { 21 }, W)
            .with_texture(texture.id(), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)));
        p.add(rect);
        if hero {
            sky::shade(p, r);
        }
    }
    fn gallery(&mut self, ui: &mut Ui) {
        let screen = ui.max_rect();
        let w = screen.width();
        let h = screen.height();
        let pad = (w * 0.038).clamp(35., 76.);
        let hero_h = (h * 0.795).clamp(490., 850.);
        let mut scroll = ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden);
        if self.top {
            scroll = scroll.vertical_scroll_offset(0.);
            self.top = false
        }
        let offset = scroll.show(ui, |ui| {
            let start = ui.cursor().min;
            let y = start.y;
            let hero = Rect::from_min_size(start, vec2(w, hero_h));
            if y < -76. {
                ui.set_clip_rect(
                    ui.clip_rect()
                        .intersect(Rect::from_min_max(pos2(0., 76.), screen.max)),
                );
            }
            let p = ui.painter().clone();
            let id = self.browse;
            if ui.is_rect_visible(hero) {
                self.background(&p, hero, id, true);
                let details = hero.bottom() - 198.;
                let panel = match self.tab {
                    0 => 0.,
                    1 => 410.,
                    _ => 360.,
                };
                let inset = ui
                    .ctx()
                    .animate_value_with_time(ui.id().with("panel"), panel, 0.21);
                let rect =
                    gallery_stage(Rect::from_min_max(hero.min, hero.max - vec2(inset, 0.)), id);
                let mut stage = p.clone();
                let now = ui.input(|i| i.time);
                let start_time = ui.ctx().data_mut(|d| {
                    let entry =
                        d.get_temp_mut_or_insert_with(ui.id().with("stage"), || (id, now - 1.));
                    if entry.0 != id {
                        if self.player.demo {
                            self.player.pos = 0.;
                        }
                        *entry = (id, now)
                    }
                    entry.1
                });
                let motion = scenes::ease(((now - start_time) / 0.32) as f32);
                if motion < 1. {
                    ui.ctx().request_repaint()
                }
                stage.multiply_opacity(motion);
                self.preview(ui, &stage, rect);
                let left = pad + 12.;
                text(
                    &p,
                    pos2(left, details),
                    group(id),
                    bold(13.),
                    alpha(W, 0.68),
                );
                let heading = ink::word(&p, NAMES[id], 2);
                let heading_em =
                    42_f32.min((w - 2. * left - inset).max(120.) / heading.em.x.max(0.1));
                heading.draw(
                    &p,
                    pos2(left + heading.em.x * heading_em * 0.5, details + 36.),
                    heading.em.y * heading_em,
                    W,
                    0.,
                );
                text(
                    &p,
                    pos2(left, details + 77.),
                    NOTES[id],
                    FontId::proportional(14.5),
                    alpha(W, 0.86),
                );
                let row = details + 128.;
                let selected = self.prefs.style == id;
                let width = if selected { 114. } else { 86. };
                if pill(
                    ui,
                    center(left + width * 0.5, row, width, 44.),
                    "Use this style",
                    if selected { "check" } else { "" },
                    if selected { "Selected" } else { "Select" },
                    true,
                ) {
                    self.prefs.style = id;
                }
                let pin = self.prefs.pins[id];
                if pill(
                    ui,
                    center(left + width + 32., row, 44., 44.),
                    if pin {
                        "Unpin from menu bar"
                    } else {
                        "Pin to menu bar"
                    },
                    if pin { "pinned" } else { "pin" },
                    "",
                    true,
                ) {
                    self.prefs.pins[id] = !pin
                }
                if !self.player.follow
                    && pill(
                        ui,
                        center(w - left - 86., row, 172., 42.),
                        "Connect a music app",
                        "wave",
                        "Connect music",
                        false,
                    )
                {
                    self.tab = 1;
                }
                if id == 11 {
                    if pill(
                        ui,
                        center(left + width + 106., row, 78., 36.),
                        "Tilt the map",
                        "",
                        if self.prefs.tilt { "3D" } else { "2D" },
                        false,
                    ) {
                        self.prefs.tilt = !self.prefs.tilt
                    }
                    if pill(
                        ui,
                        center(left + width + 208., row, 106., 36.),
                        "Expand the map",
                        "",
                        if self.prefs.expanded {
                            "Window"
                        } else {
                            "Full map"
                        },
                        false,
                    ) {
                        self.prefs.expanded = !self.prefs.expanded
                    }
                }
                for (i, name) in NAMES.iter().enumerate() {
                    let c = pos2(w * 0.5 + (i as f32 - 9.) * 16., hero.bottom() - 32.);
                    let b = hit(ui, center(c.x, c.y, 16., 26.), &format!("Preview {name}"));
                    let active =
                        ui.ctx()
                            .animate_bool_with_time(b.id, i == id || b.hovered(), 0.18);
                    p.circle_filled(c, 3. + active * 0.35, alpha(W, 0.31 + active * 0.69));
                    if b.on_hover_text(*name).clicked() {
                        self.browse = i
                    }
                }
                for i in 0..2 {
                    let dir = if i == 0 { -1. } else { 1. };
                    let c = pos2(
                        (w - inset) * 0.5 + dir * ((w - inset) * 0.5 - 38.),
                        y + hero_h * 0.46,
                    );
                    let b = hit(
                        ui,
                        center(c.x, c.y, 62., 88.),
                        if i == 0 {
                            "Previous style"
                        } else {
                            "Next style"
                        },
                    );
                    let dx = dir
                        * (if b.hovered() || b.has_focus() {
                            5.
                        } else {
                            3.5
                        });
                    p.add(Shape::line(
                        vec![c + vec2(-dx, -15.), c + vec2(dx, 0.), c + vec2(-dx, 15.)],
                        Stroke::new(2.6_f32, alpha(W, if b.hovered() { 1. } else { 0.8 })),
                    ));
                    if b.clicked() {
                        self.advance(if i == 0 { 18 } else { 1 })
                    }
                }
            }
            let head = hero.bottom() + 42.;
            let filters = [
                "All styles",
                "Kinetic type",
                "Motion scenes",
                "iPhone screens",
                "Magnetic",
                "Pinned",
            ];
            let header = hit(ui, center(pad + 94., head, 196., 38.), "Filter styles");
            text(&p, pos2(pad, head), filters[self.filter], bold(22.), W);
            if header.hovered() || self.filter != 0 {
                let len = p
                    .layout_no_wrap(filters[self.filter].into(), bold(22.), W)
                    .size()
                    .x;
                glyph(&p, pos2(pad + len + 16., head), "down", 16., DIM)
            }
            Popup::menu(&header).show(|ui| {
                for (i, s) in filters.iter().enumerate() {
                    if ui.selectable_value(&mut self.filter, i, *s).clicked() {
                        ui.close()
                    }
                }
            });
            let cols = (((w - pad * 2. + 22.) / 254.).floor() as usize).max(1);
            let cw = ((w - pad * 2. + 22.) / cols as f32 - 22.).min(380.);
            let ch = cw * 0.625;
            let step = ch + 71.;
            let top = head + 31.;
            let mut index = 0;
            for (i, name) in NAMES.iter().enumerate() {
                if self.filter != 0
                    && !(self.filter == 5 && self.prefs.pins[i])
                    && group(i) != filters[self.filter]
                {
                    continue;
                }
                let x = pad + (index % cols) as f32 * (cw + 22.);
                let y = top + (index / cols) as f32 * step;
                let card = Rect::from_min_size(pos2(x, y), vec2(cw, ch));
                index += 1;
                if !ui.is_rect_visible(card.expand(56.)) {
                    continue;
                }
                let button = hit(
                    ui,
                    Rect::from_min_max(card.min, card.max + vec2(0., 46.)),
                    name,
                );
                self.background(&p, card, i, false);
                let hovering = button.hovered() || button.has_focus();
                self.scene(&p, card.shrink(19.), i, true);
                if hovering || self.browse == i {
                    p.rect_stroke(
                        card.expand(3.),
                        24,
                        Stroke::new(2_f32, alpha(W, if self.browse == i { 0.96 } else { 0.4 })),
                        StrokeKind::Outside,
                    );
                }
                if i == self.prefs.style {
                    let c = card.right_top() + vec2(-52., 22.);
                    p.rect_filled(Rect::from_center_size(c, vec2(84., 24.)), 12, W);
                    glyph(&p, c - vec2(29., 0.), "check", 12., BG);
                    p.text(
                        c + vec2(8., 0.),
                        Align2::CENTER_CENTER,
                        "Selected",
                        bold(12.),
                        BG,
                    );
                }
                let c = card.left_top() + vec2(24., 24.);
                let pin = hit(
                    ui,
                    Rect::from_center_size(c, vec2(36., 36.)),
                    &format!("Pin {name}"),
                );
                if pin.hovered() || self.prefs.pins[i] || pin.has_focus() {
                    p.circle_filled(c, 14., W);
                    glyph(
                        &p,
                        c,
                        if self.prefs.pins[i] { "pinned" } else { "pin" },
                        15.,
                        BG,
                    );
                }
                if pin.on_hover_text("Toggle menu bar pin").clicked() {
                    self.prefs.pins[i] = !self.prefs.pins[i]
                } else if button.clicked() {
                    self.browse = i;
                    self.top = true
                }
                text(&p, pos2(x + 1., card.bottom() + 19.), name, bold(13.5), W);
                text(
                    &p,
                    pos2(x + 1., card.bottom() + 38.),
                    group(i),
                    FontId::proportional(12.5),
                    DIM,
                );
                if i >= 13 {
                    let label = p.layout_no_wrap(name.to_string(), bold(13.5), W);
                    let c = pos2(x + label.size().x + 27., card.bottom() + 19.);
                    let color =
                        [0xff523c, 0xffdd62, 0xffb749, 0xff546f, 0xffb4c4, 0xffe0c4][i - 13];
                    p.rect_filled(Rect::from_center_size(c, vec2(37., 16.)), 8, unpack(color));
                    p.text(c, Align2::CENTER_CENTER, "New", bold(11.), BG);
                }
            }
            if index == 0 {
                text(
                    &p,
                    pos2(pad, top + 30.),
                    "Pin a style to see it here and in the menu bar.",
                    FontId::proportional(15.),
                    DIM,
                )
            }
            ui.allocate_space(vec2(
                w,
                top - start.y + step * index.div_ceil(cols) as f32 + 15.,
            ));
        });
        if offset.state.offset.y > 0. {
            let p = ui.painter();
            let shade = alpha(BG, (offset.state.offset.y / 80.).min(1.));
            p.rect_filled(Rect::from_min_size(screen.min, vec2(w, 76.)), 0, shade);
            sky::fade(
                p,
                Rect::from_min_size(pos2(0., 76.), vec2(w, 20.)),
                shade,
                Color32::TRANSPARENT,
            );
        }
        self.toolbar(ui, pad)
    }

    fn toolbar(&mut self, ui: &mut Ui, _pad: f32) {
        let w = ui.max_rect().width();
        let p = ui.painter();
        let glass = |r| {
            p.rect_filled(r, 22, Color32::from_white_alpha(24));
            p.rect_stroke(
                r,
                22,
                Stroke::new(1_f32, Color32::from_white_alpha(42)),
                StrokeKind::Inside,
            );
        };
        let y = 34.;
        let mut x = w * 0.5 - 164.;
        glass(center(w * 0.5, y, 336., 44.));
        for (i, (label, width)) in [
            ("Size", 58.),
            ("Font", 60.),
            ("Lock Screen", 110.),
            ("Aesthetics", 100.),
        ]
        .into_iter()
        .enumerate()
        {
            let r = center(x + width * 0.5, y, width, 36.);
            x += width;
            let b = hit(ui, r, label);
            let a = ui.ctx().animate_bool_with_time(
                b.id,
                self.tab == i + 2 || b.hovered() || b.has_focus(),
                0.15,
            );
            p.rect_filled(r, 18, alpha(W, a * 0.16));
            p.text(r.center(), Align2::CENTER_CENTER, label, bold(14.), W);
            if b.clicked() {
                self.tab = if self.tab == i + 2 { 0 } else { i + 2 }
            }
        }
        glass(center(w - 151., y, 84., 44.));
        for (i, name) in song::PLAYERS.iter().enumerate() {
            let c = pos2(w - 169. + i as f32 * 36., y);
            let b = hit(ui, center(c.x, c.y, 36., 40.), name);
            if b.hovered() || b.has_focus() || self.tab == 6 + i {
                p.circle_filled(c, 17., alpha(W, 0.17));
            }
            let status = self.player.status(i);
            player_icon(p, c, i, 21.);
            let pt = c + vec2(10., 9.);
            p.circle_filled(pt, 6., BG);
            p.circle_filled(pt, 4.5, status_color(status));
            if b.on_hover_text(format!("{name} · {status}")).clicked() {
                self.tab = if self.tab == 6 + i {
                    0
                } else {
                    self.player.open_player(i);
                    6 + i
                }
            }
        }
        glass(center(w - 58., y, 84., 44.));
        for (i, (name, icon)) in [
            ("Playback and lyrics", "wave"),
            ("Full screen preview", "expand"),
        ]
        .into_iter()
        .enumerate()
        {
            let c = pos2(w - 76. + 36. * i as f32, y);
            let b = hit(ui, center(c.x, c.y, 36., 40.), name);
            if b.hovered() || b.has_focus() {
                p.circle_filled(c, 17., alpha(W, 0.17));
            }
            glyph(p, c, icon, 16., W);
            if b.on_hover_text(name).clicked() {
                if i == 0 {
                    self.tab = if self.tab == 1 { 0 } else { 1 }
                } else {
                    self.full = true;
                    self.tab = 0
                }
            }
        }
        if self.player.follow {
            let r = center(164., 46., 286., 32.);
            let b = hit(ui, r, "Now playing");
            let p = p.with_clip_rect(r);
            text(&p, r.left_center(), &self.player.title, bold(13.), W);
            if b.on_hover_text(&self.player.note).clicked() {
                self.tab = self.player.active.map_or(1, |i| 6 + i)
            }
        }
    }

    fn player_panel(&mut self, ui: &mut Ui, i: usize) {
        let player = &mut self.player;
        let name = song::PLAYERS[i];
        let state = match player.status(i) {
            "Synced" => "Playing",
            state => state,
        };
        let active = player.active == Some(i);
        let synced = active && !player.lines.is_empty();
        let tint = if i == 0 {
            unpack(0x50df92)
        } else {
            unpack(0xff8098)
        };
        ui.spacing_mut().item_spacing = vec2(10., 8.);
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
        ui.visuals_mut().widgets.inactive.weak_bg_fill = alpha(W, 0.09);
        ui.visuals_mut().widgets.inactive.corner_radius = 10.into();

        let (_, header) = ui.allocate_space(vec2(ui.available_width(), 34.));
        let p = ui.painter();
        player_icon(p, header.left_center() + vec2(17., 0.), i, 34.);
        text(p, header.left_center() + vec2(45., 0.), name, bold(18.), W);
        let color = status_color(state);
        let label = p.layout_no_wrap(state.into(), bold(12.), color);
        let badge = Rect::from_center_size(
            header.right_center() - vec2(label.size().x * 0.5 + 17., 0.),
            vec2(label.size().x + 34., 24.),
        );
        p.rect_filled(badge, 12, alpha(color, 0.12));
        p.circle_filled(badge.left_center() + vec2(13., 0.), 3.5, color);
        p.galley(
            badge.left_center() + vec2(22., -label.size().y * 0.5),
            label,
            color,
        );
        ui.add_space(5.);

        if active {
            Frame::new()
                .fill(alpha(W, 0.065))
                .corner_radius(15)
                .inner_margin(12.)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (_, art) = ui.allocate_space(Vec2::splat(56.));
                        let p = ui.painter();
                        if let Some(cover) = player.cover_texture(ui.ctx()) {
                            let ratio = cover.size_vec2();
                            let uv = Rect::from_center_size(
                                pos2(0.5, 0.5),
                                Vec2::splat(ratio.min_elem()) / ratio,
                            );
                            p.add(
                                epaint::RectShape::filled(art, 9, W).with_texture(cover.id(), uv),
                            );
                        } else {
                            p.rect_filled(art, 9, alpha(tint, 0.13));
                            glyph(p, art.center(), "wave", 26., tint);
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.;
                            let (song, artist) = player.track_details();
                            ui.add(Label::new(RichText::new(song).font(bold(16.))).truncate());
                            if !artist.is_empty() {
                                ui.add(
                                    Label::new(
                                        RichText::new(artist).size(13.5).color(alpha(W, 0.74)),
                                    )
                                    .truncate(),
                                );
                            }
                            if synced {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.;
                                    let green = status_color("Synced");
                                    let (_, check) = ui.allocate_space(Vec2::splat(13.));
                                    ui.painter().circle_filled(check.center(), 6.5, green);
                                    glyph(ui.painter(), check.center(), "check", 8., BG);
                                    ui.label(RichText::new("Lyrics synced").size(12.).color(green));
                                });
                            }
                        });
                    });
                    if !synced {
                        ui.label(RichText::new(&player.note).size(13.).color(alpha(W, 0.8)));
                        if player.can_retry_lyrics() && ui.link("Retry lyrics").clicked() {
                            player.find_lyrics();
                        }
                    }
                });
        } else {
            let help = match state {
                "Allow Automation" | "No response" => {
                    "Check that Verse can read playback in macOS Automation settings."
                }
                "Not installed" => "Install the desktop app to connect this player.",
                "Connecting…" => "Waiting for the player to respond…",
                "Closed" => "Open the player to follow its lyrics.",
                "No song title" | "No playback time" => {
                    "Waiting for the player to share track details."
                }
                _ => "Play a song in this app to see its synced lyrics.",
            };
            ui.label(RichText::new(help).color(alpha(W, 0.8)));
            if matches!(state, "Allow Automation" | "No response")
                && ui.button("Open Automation settings").clicked()
            {
                let _ = std::process::Command::new("/usr/bin/open")
                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Automation")
                    .spawn();
            }
            if state == "Closed" && ui.button(format!("Open {name}")).clicked() {
                player.open_player(i)
            }
        }

        ui.add_space(2.);
        Self::lyrics_setting(ui, player, tint, false);
        ui.separator();
        let prefs = &mut self.prefs;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Lyric timing").font(bold(15.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        prefs.delay != 0.,
                        Button::new(RichText::new("Reset").size(13.).color(tint)).frame(false),
                    )
                    .clicked()
                {
                    prefs.delay = 0.;
                }
            });
        });
        let (_, row) = ui.allocate_space(vec2(ui.available_width(), 36.));
        let value = if prefs.delay == 0. {
            "0.0 s".into()
        } else {
            format!("{:+.1} s", prefs.delay)
        };
        ui.painter()
            .text(row.center(), Align2::CENTER_CENTER, value, bold(23.), W);
        for (dir, label, hint) in [
            (-1., "− 0.1 s", "Show lyrics earlier"),
            (1., "+ 0.1 s", "Show lyrics later"),
        ] {
            let x = row.center().x + dir * (row.width() * 0.5 - 39.);
            if ui
                .put(
                    center(x, row.center().y, 78., row.height()),
                    Button::new(label),
                )
                .on_hover_text(hint)
                .clicked()
            {
                prefs.delay = change_delay(prefs.delay, dir);
            }
        }
        ui.add_space(2.);
        switch(ui, &mut prefs.keep, "Keep for every song", tint);
        ui.add_space(6.);
        let (_, actions) = ui.allocate_space(vec2(ui.available_width(), 38.));
        let main = Rect::from_min_max(actions.min, actions.right_bottom() - vec2(124., 0.));
        if pill(
            ui,
            main,
            "Playback and files",
            "",
            "Playback and files",
            true,
        ) {
            self.tab = 1;
        }
        let end = Rect::from_min_max(actions.right_top() - vec2(114., 0.), actions.max);
        if pill(ui, end, "Disconnect", "", "Disconnect", false) {
            let mut enabled = player.enabled;
            enabled[i] = false;
            player.connect(enabled);
            self.tab = 0;
        }
    }

    fn lyrics_setting(ui: &mut Ui, player: &mut Player, tint: Color32, playback: bool) {
        if switch(ui, &mut player.online, "Automatic lyrics", tint) {
            player.find_lyrics()
        }
        ui.label(RichText::new("Verse checks local LRC files first. When enabled, it sends the title and artist to LRCLIB.").size(12.5).color(alpha(W, 0.66)));
        if (playback || player.has_alternate_script())
            && switch(ui, &mut player.roman, "Hinglish / Roman script", tint)
        {
            player.switch_script();
        }
        if playback {
            ui.small("Show Hindi, Punjabi and Urdu in English letters for automatic lyrics.");
        }
    }
    fn settings(&mut self, ctx: &Context, previous_tab: usize) {
        let tab = self.tab;
        if tab == 0 {
            return;
        }
        let mut open = true;
        let title = [
            "",
            "Playback",
            "Size",
            "Font",
            "Lock Screen",
            "Aesthetics",
            "Spotify",
            "Apple Music",
        ][tab];
        let (anchor, offset) = (Align2::RIGHT_TOP, vec2(-16., 64.));
        let tone = alpha(
            unpack(sky::PALETTES[self.browse][2]).lerp_to_gamma(unpack(0x1d1d22), 0.71),
            0.97,
        );
        let response = Window::new(title)
            .open(&mut open)
            .title_bar(tab == 1)
            .collapsible(false)
            .resizable(false)
            .frame(
                Frame::window(&ctx.style())
                    .fill(tone)
                    .corner_radius(25)
                    .stroke(Stroke::new(1_f32, alpha(W, 0.16))),
            )
            .anchor(anchor, offset)
            .show(ctx, |ui| {
                let width = match tab {
                    1 => 352.,
                    6 | 7 => 316.,
                    _ => 288.,
                };
                ui.set_width(width);
                ScrollArea::vertical()
                    .max_height(ctx.content_rect().height() - 160.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        self.settings_contents(ui, tab);
                    });
            });
        if !open
            || (previous_tab == tab
                && self.tab == tab
                && response.is_some_and(|r| {
                    r.response.clicked_elsewhere()
                        && ctx.input(|i| i.pointer.interact_pos().is_some_and(|p| p.y > 66.))
                        && !Popup::is_any_open(ctx)
                }))
        {
            self.tab = 0
        }
    }
    fn settings_contents(&mut self, ui: &mut Ui, tab: usize) {
        ui.style_mut()
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.5));
        ui.style_mut()
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        ui.style_mut()
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(12.5));
        ui.visuals_mut().override_text_color = Some(W);
        ui.visuals_mut().weak_text_color = Some(alpha(W, 0.76));
        ui.visuals_mut().widgets.inactive.corner_radius = 7.into();
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1_f32, alpha(W, 0.46));
        ui.visuals_mut().widgets.inactive.weak_bg_fill = alpha(W, 0.11);
        ui.visuals_mut().widgets.inactive.fg_stroke.color = W;
        if tab >= 6 {
            self.player_panel(ui, tab - 6);
            return;
        }

        let prefs = &mut self.prefs;
        let player = &mut self.player;
        if tab == 1 {
            for (i, name) in song::PLAYERS.iter().enumerate() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(28., 28.), Sense::hover());
                    player_icon(ui.painter(), r.center(), i, 27.);
                    ui.label(RichText::new(*name).font(bold(15.)));
                    if player.enabled[i] {
                        ui.colored_label(status_color(player.status(i)), player.status(i));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if player.enabled[i] {
                                "Details"
                            } else {
                                "Connect"
                            })
                            .clicked()
                        {
                            player.open_player(i);
                            self.tab = 6 + i;
                        }
                    });
                });
            }
            if player.states.iter().any(|s| s == "Allow Automation")
                && ui.button("Open Automation settings").clicked()
                && let Err(error) = std::process::Command::new("/usr/bin/open")
                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Automation")
                    .spawn()
            {
                player.note = format!("Could not open Automation settings. {error}");
            }
            Self::lyrics_setting(ui, player, status_color("Synced"), true);
            ui.separator();
            ui.label(RichText::new(&player.title).font(bold(16.)));
            if !player.note.is_empty() {
                ui.label(RichText::new(&player.note).color(unpack(PALETTE[0])));
            }
            if !player.follow || player.active.is_some() {
                ui.horizontal(|ui| {
                    if ui
                        .button(if player.playing { "Pause" } else { "Play" })
                        .clicked()
                    {
                        player.toggle()
                    }
                    let mut t = player.pos;
                    let end = if player.demo {
                        song::DEMO_LOOP
                    } else {
                        player.duration
                    };
                    if player.follow && player.duration > 0. {
                        ui.add(
                            ProgressBar::new((t / player.duration).clamp(0., 1.))
                                .desired_width(146.),
                        );
                    } else if !player.follow
                        && ui
                            .add(Slider::new(&mut t, 0.0..=end).show_value(false))
                            .changed()
                    {
                        player.seek(t)
                    }
                    ui.label(format!("{}:{:02}", t as i32 / 60, t as i32 % 60));
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Open file…").clicked() && player.pick() && !prefs.keep {
                    prefs.delay = 0.;
                }
                if ui.button("Style demo").clicked() {
                    player.reset();
                    if !prefs.keep {
                        prefs.delay = 0.
                    }
                }
                if player.can_retry_lyrics() && ui.button("Retry").clicked() {
                    player.find_lyrics()
                }
            });
            ui.separator();
            ui.strong("Custom sync");
            ui.horizontal(|ui| {
                if ui.button("− 0.1").clicked() {
                    prefs.delay = change_delay(prefs.delay, -1.)
                }
                ui.label(format!("{:+.1} s", prefs.delay));
                if ui.button("+ 0.1").clicked() {
                    prefs.delay = change_delay(prefs.delay, 1.)
                }
                if ui.button("Reset").clicked() {
                    prefs.delay = 0.
                }
            });
            ui.checkbox(&mut prefs.keep, "Keep the timing shift for every song");
            ui.checkbox(&mut prefs.desktop, "Show lyrics while unlocked");
        } else if tab == 4 {
            ui.strong(format!("Selected style    {}", NAMES[prefs.style]));
            ui.separator();
            ui.strong("Full Screen & Lock Screen");
            for (_, mode, label) in BACKDROPS {
                ui.radio_value(&mut prefs.backdrop, mode, label);
            }
            ui.small(match prefs.backdrop {
                Backdrop::AlbumArt => "Uses black if artwork is missing. Spotify covers come from Spotify’s image server.",
                Backdrop::Black => "Show large lyrics on black.",
                Backdrop::Classic => "Keep the style gradient in full screen and the Mac wallpaper when locked.",
            });
            ui.separator();
            #[cfg(target_os = "macos")]
            lock::settings(ui, prefs);
            ui.checkbox(&mut prefs.desktop, "Show lyrics while unlocked");
            ui.checkbox(&mut prefs.awake, "Keep screen awake during playback");
            if ui.button("Full screen preview").clicked() {
                self.tab = 0;
                self.full = true;
            }
        } else if (9..=12).contains(&self.browse) {
            ui.label("iPhone scenes use their own size, type and colors.");
        } else if tab == 2 {
            ui.horizontal(|ui| {
                ui.label(RichText::new("A").font(bold(13.)));
                ui.spacing_mut().slider_width = 232.;
                ui.add(
                    Slider::new(&mut prefs.scale, 0.5..=1.5)
                        .step_by(0.01)
                        .show_value(false),
                );
                ui.label(RichText::new("A").font(bold(23.)));
            });
            ui.horizontal(|ui| {
                ui.label(format!("{:.0}%", prefs.scale * 100.));
                if ui.button("Reset").clicked() {
                    prefs.scale = 1.
                }
            });
        } else if tab == 3 {
            for (i, name) in FONTS.iter().enumerate() {
                let (r, b) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
                let p = ui.painter();
                if prefs.font == i || b.hovered() || b.has_focus() {
                    p.rect_filled(r, 10, alpha(W, 0.14));
                }
                let label = ink::word(p, name, i);
                label.draw(
                    p,
                    r.left_center() + vec2(12. + label.em.x * 8.5, 0.),
                    label.em.y * 17.,
                    W,
                    0.,
                );
                if prefs.font == i {
                    glyph(p, r.right_center() - vec2(16., 0.), "check", 13., W);
                }
                if b.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    prefs.font = i
                }
            }
        } else {
            ui.checkbox(&mut prefs.auto, "Match text color to album art");
            ui.small("Uses local covers or artwork from Music. With Spotify, Verse fetches the cover from Spotify’s image server.");
            ui.separator();
            for (i, s) in ["Lyric text", "Highlight", "Secondary text"]
                .iter()
                .enumerate()
            {
                ui.horizontal(|ui| {
                    ui.label(*s);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.color_edit_button_srgba(&mut prefs.colors[i]);
                    });
                });
            }
            ui.horizontal(|ui| {
                for c in PALETTE {
                    if ui
                        .add(
                            Button::new("")
                                .fill(unpack(c))
                                .min_size(vec2(30., 24.))
                                .corner_radius(12),
                        )
                        .clicked()
                    {
                        prefs.colors[0] = unpack(c);
                        prefs.auto = false
                    }
                }
                if ui.button("Reset colors").clicked() {
                    prefs.colors = Prefs::default().colors;
                    prefs.auto = false
                }
            });
        }
    }
    fn lock_lyrics(&self) -> bool {
        self.prefs.lock_screen
            && self.player.playing
            && !self.player.demo
            && !self.player.lines.is_empty()
    }
    fn draw_overlay(&self, ctx: &Context) {
        let size = ctx.input(|i| i.viewport().monitor_size.unwrap_or(i.content_rect().size()));
        let id = ViewportId::from_hash_of("lyrics");
        let v = ViewportBuilder::default()
            .with_title("Verse overlay")
            .with_inner_size(size)
            .with_position([0., 0.])
            .with_decorations(false)
            .with_transparent(true)
            .with_mouse_passthrough(true)
            .with_has_shadow(false)
            .with_always_on_top()
            .with_active(false);
        ctx.show_viewport_immediate(id, v, |ctx, _| {
            let r = ctx.content_rect();
            let p = ctx.layer_painter(LayerId::background());
            let stage = match self.prefs.style {
                0..=3 => stack_stage(r),
                11 if self.prefs.expanded => r,
                _ => Rect::from_center_size(r.center(), r.size() * 0.75),
            };
            self.playback(&p, stage, self.prefs.style, false);
            ctx.request_repaint();
        });
    }
}
impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let old = self.prefs.clone();
        let wanted_art = self.wants_art();
        let was_full = self.full;
        // The macOS green button and Control-Command-F also change full screen.
        self.full = ctx.input(|i| i.viewport().fullscreen).unwrap_or(self.full);
        let full = self.full;
        if full && !was_full {
            self.tab = 0;
        }
        let previous_tab = self.tab;
        #[cfg(target_os = "macos")]
        let session = if self.shot.is_none() {
            lock::session()
        } else {
            0
        };
        #[cfg(not(target_os = "macos"))]
        let session = 0;
        let new_track = self.shot.is_none() && self.player.tick(session == 0);
        if self.shot.is_none() {
            if new_track && !self.prefs.keep {
                self.prefs.delay = 0.
            }
            unsafe {
                song::awake(
                    self.player.playing && !self.player.demo && self.prefs.awake && session >= 0,
                )
            };
            #[cfg(target_os = "macos")]
            if session != 0 {
                if new_track {
                    self.player.match_artwork(self.wants_art());
                }
                lock::render(self, ctx, session);
                return;
            }
            let mut dropped = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            // Drop order varies in Finder. Load audio before its lyrics and cover.
            dropped.sort_by_key(|path| song::file_kind(path));
            for path in dropped {
                self.tab = 1;
                if self.player.load(&path) && !self.prefs.keep {
                    self.prefs.delay = 0.;
                }
            }
            self.handle_menu(ctx, unsafe { song::selection() });
        } else {
            self.player.pos = self.frame as f32 / 80.
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.tab > 0 {
                self.tab = 0
            } else if self.full {
                self.full = false
            } else {
                self.prefs.desktop = false
            }
        }
        if self.tab == 0 && !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                if i.key_pressed(Key::ArrowRight) {
                    self.advance(1)
                }
                if i.key_pressed(Key::ArrowLeft) {
                    self.advance(18)
                }
                if i.key_pressed(Key::Enter) {
                    self.prefs.style = self.browse
                }
                if i.key_pressed(Key::Space) {
                    self.player.toggle()
                }
            })
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                if !self.full {
                    self.gallery(ui)
                } else {
                    self.full_screen(ui);
                }
            });
        self.settings(ctx, previous_tab);
        if self.shot.is_none() && (new_track || wanted_art != self.wants_art()) {
            self.player.match_artwork(self.wants_art());
        }
        self.prefs.players = self.player.enabled;
        self.prefs.online = self.player.online;
        self.prefs.roman = self.player.roman;
        if full != self.full {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full))
        }
        if self.prefs.desktop
            && !self.full
            && (!self.player.follow || (self.player.playing && !self.player.lines.is_empty()))
        {
            self.draw_overlay(ctx)
        }
        if self.shot.is_none() && (old != self.prefs || was_full != self.full) {
            self.menu();
        }
        if self.shot.is_none() && old != self.prefs {
            let data = CString::new(serde_json::to_string(&self.prefs).unwrap()).unwrap();
            unsafe {
                song::preferences(data.as_ptr());
            }
        }
        if let Some(path) = &self.shot {
            self.frame += 1;
            if self.frame == 120 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            let captured = ctx.input(|i| {
                i.events.iter().find_map(|event| match event {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(image) = captured {
                let bytes: Vec<u8> = image
                    .pixels
                    .iter()
                    .flat_map(|v| v.to_srgba_unmultiplied())
                    .collect();
                image::save_buffer(
                    path,
                    &bytes,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                )
                .expect("save screenshot");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            ctx.request_repaint()
        } else if self.player.playing && !self.player.lines.is_empty() {
            ctx.request_repaint()
        } else {
            ctx.request_repaint_after(Duration::from_millis(150))
        }
    }
}
#[test]
fn lock_lyrics_require_playing_timed_content() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    assert!(!app.lock_lyrics());
    app.player.demo = false;
    assert!(app.lock_lyrics());
    app.player.playing = false;
    assert!(!app.lock_lyrics());
    app.player.playing = true;
    app.prefs.lock_screen = false;
    app.prefs.desktop = true;
    assert!(!app.lock_lyrics());
    app.prefs.lock_screen = true;
    app.player.lines.clear();
    assert!(!app.lock_lyrics());
}
#[test]
fn preview_loops_are_separate_from_song_playback() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    let hero = Rect::from_min_size(Pos2::ZERO, vec2(1180., 740. * 0.795));
    for (id, &n) in PREVIEW_LINES.iter().enumerate() {
        let rect = gallery_stage(hero, id);
        assert!(rect.top() >= 85.99 && rect.bottom() < 357.);
        let l = &app.player.lines;
        assert!((l[n + 1].end + 0.5 - (l[n].start - 0.2) - song::DEMO_LOOP).abs() < 0.0001);
    }
    let mut frame = |at| {
        app.player.pos = at;
        let out = ctx.run(RawInput::default(), |ctx| {
            app.playback(&ctx.layer_painter(LayerId::background()), hero, 3, false);
        });
        stack_words(&app, &ctx, &out.shapes, false).pop().unwrap().0
    };
    assert_eq!(frame(0.29), "A");
    assert_eq!(frame(0.29 + song::DEMO_LOOP), "A");
    assert_eq!(frame(2.04), "Stay");
    for (id, &n) in PREVIEW_LINES[..4].iter().enumerate() {
        for phase in [0.12, 3.78] {
            app.player.pos = phase;
            let out = ctx.run(RawInput::default(), |ctx| {
                app.playback(&ctx.layer_painter(LayerId::background()), hero, id, false);
            });
            let words = stack_words(&app, &ctx, &out.shapes, false);
            if phase < 0.2 {
                assert!(words.is_empty());
            } else {
                assert_eq!(
                    &words.last().unwrap().0,
                    app.player.lines[n + 1].words.last().unwrap()
                );
            }
        }
    }
}

#[test]
fn delay_limits() {
    assert_eq!(change_delay(19.98, 1.), 20.);
    assert_eq!(change_delay(-20., -1.), -20.);
    assert_eq!(change_delay(0.2, 1.), 0.3);
}
#[cfg(test)]
fn stack_words(
    app: &App,
    ctx: &Context,
    shapes: &[epaint::ClippedShape],
    sample: bool,
) -> Vec<(String, Rect)> {
    let p = ctx.layer_painter(LayerId::background());
    let player = if sample { &app.demo } else { &app.player };
    let names: std::collections::HashMap<_, _> = player
        .lines
        .iter()
        .flat_map(|l| &l.words)
        .map(|s| (ink::word(&p, s, app.prefs.font).id(), s))
        .collect();
    shapes
        .iter()
        .filter_map(|s| {
            if let Shape::Mesh(m) = &s.shape {
                let word = names.get(&m.texture_id)?;
                Some((word.to_string(), m.calc_bounds()))
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn kinetic_rows_read_right_to_left_without_reversing_the_song() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    let area = Rect::from_min_size(Pos2::ZERO, vec2(1024., 356.));
    for text in ["نور ليل", "אור יום"] {
        app.player.lines = vec![song::Line::demo(0., text)];
        for id in [13, 14, 15, 18] {
            app.player.pos = 1.46;
            let out = ctx.run(RawInput::default(), |ctx| {
                app.scene(&ctx.layer_painter(LayerId::background()), area, id, false);
            });
            let words = stack_words(&app, &ctx, &out.shapes, false);
            assert_eq!(words.len(), 2, "{} {text}", NAMES[id]);
            assert_eq!(words[0].0, app.player.lines[0].words[0]);
            assert!(
                words[0].1.center().x > words[1].1.center().x,
                "{} {text}",
                NAMES[id]
            );
        }
    }
}

#[test]
fn overlay_highlight_clears_adjacent_marks() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    app.player.lines[0] = song::Line::demo(0.8, "में ही मेरे");
    // Ship highlights the third word at this timestamp.
    app.player.lines[0].times = vec![0.8, 1., 1.26];
    app.player.pos = 1.6;
    ctx.set_pixels_per_point(2.);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1470., 960.));
    let out = ctx.run(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ctx| {
            app.scene(
                &ctx.layer_painter(LayerId::background()),
                stack_stage(screen),
                0,
                false,
            );
        },
    );
    let words = stack_words(&app, &ctx, &out.shapes, false);
    let highlight = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Mesh(m)
                if m.texture_id == TextureId::default() && m.vertices[0].color.r() > 100 =>
            {
                Some(m.calc_bounds())
            }
            _ => None,
        })
        .next()
        .expect("visible highlight");
    assert_eq!(words.len(), 3);
    assert!(
        words[1].1.bottom() < highlight.top(),
        "{words:?} {highlight:?}"
    );
    assert!(highlight.contains_rect(words[2].1));
}
#[test]
fn rendered_words_follow_the_mechanics_sheet() {
    let sheet: serde_json::Value = serde_json::from_str(include_str!("../mechanics.json")).unwrap();
    let rows = sheet["values"].as_array().unwrap();
    let number = |name: &str| {
        rows.iter().find(|r| r["name"] == name).unwrap()["value"]
            .as_f64()
            .unwrap() as f32
    };
    let styles: Vec<_> = rows
        .iter()
        .filter(|r| r["group"] == "Styles")
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(styles, NAMES);
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    let area = center(350., 200., 640., 360.);
    let mut newest_word_is = |id, time, word: &str| {
        app.player.pos = time;
        let out = ctx.run(RawInput::default(), |ctx| {
            app.scene(&ctx.layer_painter(LayerId::background()), area, id, false);
        });
        stack_words(&app, &ctx, &out.shapes, false)
            .last()
            .is_some_and(|(s, _)| s == word)
    };
    for (line, text) in song::DEMO.iter().enumerate() {
        let mut at = number("Initial lead") + number("Line stride") * line as f32;
        let mut weights: Vec<_> = text
            .split_whitespace()
            .map(|s| (s.chars().filter(|c| c.is_alphabetic()).count() + 2) as f32)
            .collect();
        *weights.last_mut().unwrap() *= 1.7;
        let unit = number("Sung interval") / weights.iter().sum::<f32>();
        for (word, weight) in text.split_whitespace().zip(weights) {
            for (id, style) in NAMES.iter().take(4).enumerate() {
                for (delta, expected) in [(-1. / 120., false), (1. / 120., true)] {
                    assert_eq!(
                        newest_word_is(id, at + delta, word),
                        expected,
                        "{style} {word} at {at} {delta:+}"
                    );
                }
            }
            at += weight * unit;
        }
    }
}

#[test]
fn stacks_flow_across_lines_and_clear_after_a_break() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    app.player.demo = false;
    app.player.lines = vec![
        song::Line::demo(0., "One two three four five"),
        song::Line::demo(1.75, "Six"),
        song::Line::demo(3.25, "Seven"),
        song::Line::demo(6., "Eight"),
        song::Line::demo(7.5, "Nine"),
        song::Line::demo(7.56, "Ten"),
        song::Line::demo(7.62, "Eleven"),
    ];
    let frame = |id, at| {
        let out = ctx.run(RawInput::default(), |ctx| {
            app.scene_at(
                &ctx.layer_painter(LayerId::background()),
                center(350., 200., 640., 360.),
                id,
                false,
                at,
                false,
            );
        });
        stack_words(&app, &ctx, &out.shapes, false)
    };
    for (id, limit) in [5, 3, 4, 3].into_iter().enumerate() {
        let before = frame(id, 1.7499);
        let boundary = frame(id, 1.75);
        assert_eq!(before.len(), limit);
        assert_eq!(boundary.len(), limit);
        for ((text, a), (same, b)) in before.iter().zip(&boundary) {
            assert_eq!(text, same);
            assert!(a.center().distance(b.center()) < 0.1);
        }
        let settled = frame(id, 1.95);
        assert_eq!(settled.len(), limit);
        assert_eq!(settled[limit - 2].0, "five");
        assert_eq!(settled[limit - 1].0, "Six");
        let short = frame(id, 3.45);
        assert_eq!(short[limit - 3].0, "five");
        assert_eq!(short[limit - 2].0, "Six");
        assert_eq!(short[limit - 1].0, "Seven");
        assert!(frame(id, 5.6).is_empty());
        let fresh = frame(id, 6.2);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].0, "Eight");
        let fast = frame(id, 7.6199);
        let next = frame(id, 7.62);
        assert_eq!(fast.last().unwrap().0, "Ten");
        assert_eq!(next.len(), fast.len());
        for ((word, a), (same, b)) in fast.iter().zip(next) {
            assert_eq!(*word, same);
            assert!(a.center().distance(b.center()) < 0.1);
        }
        assert_eq!(frame(id, 1.95), settled);
    }
}

#[test]
fn stack_reveals_sung_words_and_ignores_hover() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    let line = &mut app.player.lines[0];
    *line = song::Line::demo(0.8, "aa bb cc dd ee ff");
    line.times = vec![0.8, 1., 1.2, 1.4, 1.6, 1.8];
    let area = center(350., 200., 640., 360.);
    let mut frame = |id, time, sample, pointer| {
        app.player.pos = time;
        let input = RawInput {
            screen_rect: Some(area),
            events: vec![Event::PointerMoved(pointer)],
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            app.scene(&ctx.layer_painter(LayerId::background()), area, id, sample);
        });
        stack_words(&app, &ctx, &out.shapes, sample)
    };
    for (id, count) in [5, 3, 4, 3].into_iter().enumerate() {
        for (time, expected) in [(0.7, 0), (0.97, 1), (1.17, 2), (1.37, 3), (2.41, count)] {
            let rows = frame(id, time, false, Pos2::ZERO);
            assert_eq!(rows.len(), expected, "{} at {time}", NAMES[id]);
            assert!(rows.iter().all(|(_, bounds)| area.contains_rect(*bounds)));
            if time == 2.41 {
                assert_eq!(rows.last().unwrap().0, "ff");
                if matches!(id, 1 | 3) {
                    assert!(rows[1].1.height() > rows[0].1.height());
                    assert_eq!(rows, frame(id, 2.49, false, area.center()));
                }
            }
        }
        assert_eq!(
            frame(id, 3., true, Pos2::ZERO),
            frame(id, 4., true, area.center())
        );
    }
}

#[test]
fn gallery_interactions_and_scenes() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    let size = vec2(1180., 740.);
    let input = |events| RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    app.player.pos = 2.;
    let mut draw = |events| {
        let _ = ctx.run(input(events), |ctx| {
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| app.gallery(ui));
        });
    };
    draw(vec![]);
    draw(vec![]);
    for pos in [pos2(443., 690.), pos2(100., 514.), pos2(203., 514.)] {
        draw(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            draw(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
    }
    assert_eq!(app.browse, 1);
    assert_eq!(app.prefs.style, 1);
    assert!(app.prefs.pins[1]);
    for (id, name) in NAMES.iter().enumerate() {
        for t in [1.1, 1.94, 2.60, 2.72, 8.9] {
            app.player.pos = t;
            let out = ctx.run(input(vec![]), |ctx| {
                app.scene(
                    &ctx.layer_painter(LayerId::background()),
                    center(590., 370., 620., 340.),
                    id,
                    false,
                );
            });
            if id == 0 {
                let drawn = stack_words(&app, &ctx, &out.shapes, false);
                let words: Vec<_> = drawn.iter().map(|(word, _)| word.as_str()).collect();
                if t == 1.1 {
                    assert_eq!(words, ["Chase"]);
                } else if t == 1.94 {
                    assert_eq!(words, ["Chase", "the", "evening", "sun"]);
                } else if t == 2.60 || t == 2.72 {
                    assert_eq!(words, ["Chase", "the", "evening", "sun", "Under"]);
                }
            }
            let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
            assert!(!shapes.is_empty(), "{name} at {t}");
            for shape in shapes {
                if let epaint::Primitive::Mesh(mesh) = shape.primitive {
                    assert!(
                        mesh.is_valid() && mesh.vertices.iter().all(|v| v.pos.is_finite()),
                        "{name}"
                    );
                }
            }
        }
    }
}

#[test]
fn connect_music_at_minimum_size() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(940., 620.));
    let frame = |app: &mut App, events| {
        let input = RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            let previous_tab = app.tab;
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| app.gallery(ui));
            app.settings(ctx, previous_tab);
        })
    };
    let click = |app: &mut App, pos| {
        for pressed in [true, false] {
            frame(app, vec![Event::PointerMoved(pos)]);
            frame(
                app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    };
    assert!(app.player.online);
    app.player.online = serde_json::from_str::<Prefs>(r#"{"online":false}"#)
        .unwrap()
        .online;
    app.player.connect([true, false]);
    app.player.active = Some(0);
    assert!(!app.player.online);
    click(&mut app, pos2(470., 203.));
    assert!(app.player.online && app.player.note.contains("artist"));
    app.player.reset();
    assert!(app.player.online);
    click(&mut app, pos2(806., 419.));
    assert_eq!(app.tab, 1);
    app.player.connect([true, true]);
    app.player.states = ["Allow Automation".into(), "Closed".into()];
    for (tab, title) in [
        (1, "Playback"),
        (2, "Size"),
        (3, "Font"),
        (4, "Lock Screen"),
        (5, "Aesthetics"),
        (6, "Spotify"),
        (7, "Apple Music"),
    ] {
        app.tab = tab;
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        let bounds = ctx.memory(|m| m.area_rect(Id::new(title))).unwrap();
        assert!(
            screen.expand(1.).contains_rect(bounds),
            "{title} {bounds:?}"
        );
    }
}

#[test]
fn every_style_animates_and_restores_the_frame_after_seeking() {
    use std::hash::{DefaultHasher, Hasher};
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    app.player.lines[2] = song::Line::demo(4.3, "मेरे नए सपने साँझ में खिलते हैं");
    for (id, style) in NAMES.iter().enumerate() {
        for (scale, area) in [(0.7, vec2(218., 114.)), (1.6, vec2(910., 310.))] {
            app.prefs.scale = scale;
            app.prefs.font = id % FONTS.len();
            let rect = Rect::from_min_size(Pos2::ZERO, area);
            let mut frame = |at| {
                app.player.seek(at);
                let output = ctx.run(
                    RawInput {
                        screen_rect: Some(rect),
                        ..Default::default()
                    },
                    |ctx| {
                        app.scene(&ctx.layer_painter(LayerId::background()), rect, id, false);
                    },
                );
                let mut hash = DefaultHasher::new();
                let mut visible = false;
                for shape in ctx.tessellate(output.shapes, output.pixels_per_point) {
                    if let epaint::Primitive::Mesh(mesh) = shape.primitive {
                        assert!(mesh.is_valid(), "{style} {at}");
                        visible |= mesh.calc_bounds().intersects(rect)
                            && mesh.vertices.iter().any(|v| v.color.a() > 10);
                        for v in mesh.vertices {
                            assert!(v.pos.is_finite() && v.uv.is_finite(), "{style} {at}");
                            hash.write_u32(v.pos.x.to_bits());
                            hash.write_u32(v.pos.y.to_bits());
                            hash.write(&v.color.to_array());
                        }
                    }
                }
                assert!(visible, "{style} at {at}s, {scale}×");
                hash.finish()
            };
            let before = frame(4.61);
            assert_ne!(before, frame(5.7), "{style} did not animate");
            frame(13.9);
            assert_eq!(before, frame(4.61), "{style} after seeking");
        }
    }
}

#[test]
fn a_paused_gap_shows_when_the_next_line_starts() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    app.player.demo = false;
    app.player.lines = vec![song::Line::demo(0., "First"), song::Line::demo(6., "Next")];
    let mut labels = |at, playing| {
        app.player.playing = playing;
        let out = ctx.run(RawInput::default(), |ctx| {
            app.scene_at(
                &ctx.layer_painter(LayerId::background()),
                center(350., 200., 640., 360.),
                2,
                false,
                at,
                false,
            );
        });
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert!(labels(4.5, false).contains("Next line in 2 s"));
    assert!(!labels(4.5, true).contains("Paused"));
    assert!(!labels(6.1, false).contains("Paused"));
    assert!(labels(9., false).contains("last lyric"));
}

#[test]
fn connected_lyrics_use_the_player_clock_and_respect_custom_delay() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(800., 340.));
    app.player.demo = false;
    app.player.follow = true;
    app.player.lines = vec![song::Line::demo(3., "left right")];
    let mut words = |at, delay| {
        app.player.seek(at);
        app.prefs.delay = delay;
        let out = ctx.run(
            RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                app.scene(&ctx.layer_painter(LayerId::background()), rect, 0, false);
            },
        );
        stack_words(&app, &ctx, &out.shapes, false).len()
    };
    assert_eq!(words(2.99, 0.), 0);
    assert_eq!(words(3.10, 0.), 1);
    assert_eq!(words(3.25, 0.3), 0);
    assert_eq!(words(3.40, 0.3), 1);
    assert_eq!(words(4.25, 0.3), 2);
    assert_eq!(words(5.8, 0.3), 0);
    app.player.follow = false;
    app.prefs.delay = 0.;
    app.player.seek(2.95);
    assert!((app.current() - 3.13).abs() < 0.001);
}

#[test]
fn screen_menu_changes_backdrops_without_changing_lyrics_or_overlay() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    app.prefs = serde_json::from_str(r#"{"style":2,"desktop":true,"scale":0.9}"#).unwrap();
    assert_eq!(app.prefs.backdrop, Backdrop::AlbumArt);
    app.player.pos = 12.3;
    app.handle_menu(&ctx, 7);
    assert!(app.full && app.menu_text().contains("07Exit Full Screen"));
    for (tag, mode, label) in BACKDROPS {
        app.handle_menu(&ctx, tag);
        assert!(app.menu_text().contains(&format!("{tag:02}✓ {label}")));
        let saved = serde_json::to_string(&app.prefs).unwrap();
        let prefs: Prefs = serde_json::from_str(&saved).unwrap();
        assert_eq!(prefs.backdrop, mode);
        assert_eq!(app.wants_art(), mode == Backdrop::AlbumArt);
        assert!(prefs.desktop && prefs.lock_screen && !prefs.auto);
        assert_eq!((prefs.style, prefs.scale, app.player.pos), (2, 0.9, 12.3));
    }
    app.handle_menu(&ctx, 7);
    assert!(!app.full && app.menu_text().contains("07Enter Full Screen"));
    app.handle_menu(&ctx, 8);
    app.handle_menu(&ctx, 6);
    assert!(!app.wants_art());
    app.prefs.auto = true;
    assert!(app.wants_art());
}

#[test]
fn full_screen_and_lock_use_larger_type_without_resizing_the_gallery() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, Some("test.png".into()));
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.));
    app.player.demo = false;
    app.player.lines = vec![song::Line::demo(0., "Home")];
    app.player.pos = 0.5;
    let height = |large| {
        let out = ctx.run(
            RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                app.playback(&ctx.layer_painter(LayerId::background()), screen, 0, large);
            },
        );
        stack_words(&app, &ctx, &out.shapes, false)[0].1.height()
    };
    let standard = height(false);
    assert!(height(true) > standard * 1.2);
    assert_eq!(height(false), standard);
    assert_eq!(app.prefs.scale, 1.);
}
