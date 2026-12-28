use crate::roman;
use eframe::egui::{Color32, ColorImage, Context, ImageData, TextureHandle, TextureOptions};
use std::{
    ffi::{CStr, CString, c_char},
    io::Read,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};
use unicode_segmentation::UnicodeSegmentation;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    pub fn launch_player(i: i32);
    fn player_json(i: i32, toggle: bool, connecting: bool, buf: *mut u8, len: usize);
    pub fn menu_set(items: *const c_char);
    pub fn selection() -> i32;
    fn choose() -> *const c_char;
    fn open_audio(file: *const c_char) -> f64;
    fn seek_audio(time: f64);
    fn position() -> f64;
    fn play_audio(on: bool);
    pub fn awake(on: bool);
    pub fn overlay_pointer(x: *mut f32, y: *mut f32);
    pub fn preferences(data: *const c_char) -> *const c_char;
    fn artwork(file: *const c_char, out: *mut CoverBuffer) -> i32;
    fn player_artwork(i: i32, url: *mut c_char, capacity: usize, out: *mut CoverBuffer) -> i32;
    fn artwork_bytes(bytes: *const u8, length: usize, out: *mut CoverBuffer) -> i32;
}
#[cfg(not(target_os = "macos"))]
mod fallback {
    use super::*;
    pub unsafe fn launch_player(_: i32) {}
    pub unsafe fn menu_set(_: *const c_char) {}
    pub unsafe fn selection() -> i32 {
        0
    }
    pub unsafe fn choose() -> *const c_char {
        std::ptr::null()
    }
    pub unsafe fn open_audio(_: *const c_char) -> f64 {
        0.
    }
    pub unsafe fn seek_audio(_: f64) {}
    pub unsafe fn position() -> f64 {
        0.
    }
    pub unsafe fn play_audio(_: bool) {}
    pub unsafe fn awake(_: bool) {}
    pub unsafe fn preferences(_: *const c_char) -> *const c_char {
        c"{}".as_ptr()
    }
    pub(super) unsafe fn artwork(_: *const c_char, _: *mut CoverBuffer) -> i32 {
        -1
    }
}
#[cfg(not(target_os = "macos"))]
pub use fallback::*;

#[repr(C)]
struct CoverBuffer {
    pixels: *mut u8,
    width: usize,
    height: usize,
}

struct Artwork {
    color: i32,
    image: ImageData,
    texture: std::sync::OnceLock<TextureHandle>,
}

impl Artwork {
    fn read(decode: impl FnOnce(*mut CoverBuffer) -> i32) -> Option<Self> {
        // ImageIO writes premultiplied sRGB directly into Color32's RGBA storage.
        const SIDE: usize = 1280;
        let mut pixels = vec![Color32::TRANSPARENT; SIDE * SIDE];
        let mut out = CoverBuffer {
            pixels: pixels.as_mut_ptr().cast(),
            width: SIDE,
            height: SIDE,
        };
        let color = decode(&mut out);
        let size = [out.width, out.height];
        if color < 0 || size.iter().any(|n| !(1..=SIDE).contains(n)) {
            return None;
        }
        pixels.truncate(out.width * out.height);
        Some(Self {
            color,
            image: ColorImage::new(size, pixels).into(),
            texture: Default::default(),
        })
    }
}

#[cfg(target_os = "macos")]
fn spotify_image(url: &str) -> bool {
    url.strip_prefix("https://i.scdn.co/image/")
        .is_some_and(|id| id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(target_os = "macos")]
fn live_cover(i: usize) -> Option<Artwork> {
    let mut buf = [0u8; 512];
    let mut read =
        |out| unsafe { player_artwork(i as i32, buf.as_mut_ptr().cast(), buf.len(), out) };
    if i == 1 {
        return Artwork::read(read);
    }
    read(std::ptr::null_mut());
    // Spotify supplies a cover URL. Only its image service is allowed, without redirects.
    let url = CStr::from_bytes_until_nul(&buf).ok()?.to_str().ok()?;
    if !spotify_image(url) {
        return None;
    }
    let response = std::process::Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--silent",
            "--fail",
            "--max-time",
            "7",
            "--max-filesize",
            "8388608",
            url,
        ])
        .output()
        .ok()?;
    if !response.status.success() {
        return None;
    }
    Artwork::read(|out| unsafe {
        artwork_bytes(response.stdout.as_ptr(), response.stdout.len(), out)
    })
}

// Two demo lines with 200 ms of lead and 500 ms of release.
pub const DEMO_LOOP: f32 = 0.2 + 1.75 + 1.5 + 0.5;
pub const DEMO: [&str; 10] = [
    "Chase the evening sun",
    "Under a velvet sky, the trains go by",
    "We follow stars across the river",
    "Take my hand, let the city spin",
    "Every light turns gold as we run",
    "Two coins in my pocket, one for you",
    "Dancing on the bridge in the rain",
    "Leave the world behind, just for tonight",
    "A paper plane sails into the blue",
    "Stay until the sound becomes the dawn",
];
pub struct Line {
    pub start: f32,
    pub words: Vec<String>,
    pub marks: Vec<&'static str>,
    pub times: Vec<f64>,
    pub end: f32,
}
impl Line {
    pub(crate) fn demo(start: f64, text: &str) -> Self {
        let words: Vec<_> = text.split_whitespace().map(str::to_owned).collect();
        let mut weights: Vec<_> = words
            .iter()
            .map(|word| {
                word.graphemes(true)
                    .filter(|g| g.starts_with(char::is_alphabetic))
                    .count() as f64
                    + 2.
            })
            .collect();
        if let Some(last) = weights.last_mut() {
            *last *= 1.7
        }
        let sum = weights.iter().sum::<f64>();
        let mut t = start;
        let times = weights
            .into_iter()
            .map(|weight| {
                let at = t;
                t += 1.5 * weight / sum;
                at
            })
            .collect();
        Self {
            start: start as f32,
            marks: crate::symbols::Selector::default().line(&words),
            words,
            times,
            end: (start + 1.5) as f32,
        }
    }

    fn from_lrc(
        start: f64,
        next: Option<f64>,
        mut text: &str,
        original: f64,
        symbols: &mut crate::symbols::Selector,
    ) -> Option<Self> {
        let mut tokens = Vec::new();
        let mut marks = Vec::new();
        while let Some((part, rest)) = text.split_once('<')
            && let Some((mark, after)) = rest.split_once('>')
            && let Some(at) = timestamp(mark)
        {
            tokens.extend(part.split_whitespace());
            marks.push((tokens.len(), start + (at - original)));
            text = after;
        }
        tokens.extend(text.split_whitespace());
        if tokens.is_empty() {
            return None;
        }
        if marks.first().is_some_and(|m| m.1 < start)
            || marks
                .windows(2)
                .any(|m| m[0].0 == m[1].0 || m[0].1 >= m[1].1)
            || marks
                .last()
                .is_some_and(|m| next.is_some_and(|end| m.1 > end))
        {
            marks.clear();
        }
        if marks.first().is_none_or(|m| m.0 != 0) {
            marks.insert(0, (0, start));
        }
        let weights: Vec<_> = tokens
            .iter()
            .map(|word| {
                word.graphemes(true)
                    .filter(|g| g.starts_with(char::is_alphanumeric))
                    .count()
                    .max(1) as f64
            })
            .collect();
        let mut end = start;
        let mut words = Vec::<String>::with_capacity(tokens.len());
        let mut times = Vec::with_capacity(tokens.len());
        for (i, &(lo, begin)) in marks.iter().enumerate() {
            let following = marks.get(i + 1);
            let hi = following.map_or(tokens.len(), |m| m.0);
            let total = weights[lo..hi].iter().sum::<f64>();
            let span = if let Some(&(_, at)) = following {
                at - begin
            } else {
                // Cap inferred singing time so a long instrumental break stays empty.
                next.map_or(5., |at| at - begin)
                    .clamp(0., 1.2 + 0.18 * total)
            };
            end = begin;
            for j in lo..hi {
                // Punctuation extends the preceding word instead of animating separately.
                if !tokens[j].contains(char::is_alphanumeric)
                    && let Some(last) = words.last_mut()
                {
                    last.push_str(tokens[j]);
                } else {
                    words.push(tokens[j].to_owned());
                    times.push(end);
                }
                end += span * (weights[j] / total);
            }
        }
        Some(Self {
            start: times[0] as f32,
            marks: symbols.line(&words),
            words,
            times,
            end: end as f32,
        })
    }

    pub fn word_start(&self, i: usize) -> f32 {
        self.times.get(i).map_or(self.end, |&t| t as f32)
    }
    pub fn progress(&self, t: f32) -> (usize, f32) {
        let i = self
            .times
            .partition_point(|&x| x as f32 <= t)
            .saturating_sub(1);
        let start = self.word_start(i);
        let end = self.word_start(i + 1);
        (i, ((t - start) / (end - start).max(0.01)).clamp(0., 1.))
    }
    #[cfg(test)]
    fn text(&self) -> String {
        self.words.join(" ")
    }
}
fn timestamp(s: &str) -> Option<f64> {
    let (m, s) = s.split_once(':')?;
    let seconds = s.parse::<f64>().ok()?;
    if !(0.0..60.).contains(&seconds) {
        return None;
    }
    let result = m.parse::<u32>().ok()? as f64 * 60. + seconds;
    (0.0..86400.).contains(&result).then_some(result)
}
const LRC_LIMIT: usize = 4 * 1024 * 1024;
enum Script {
    Local,
    Original,
    Roman,
}
fn parse(input: &str) -> Vec<Line> {
    parse_lrc(input, Script::Local)
}
fn parse_lrc(input: &str, script: Script) -> Vec<Line> {
    if input.len() > LRC_LIMIT {
        return Vec::new();
    }
    let mut remaining = LRC_LIMIT;
    let mut raw = vec![];
    let mut offset = 0.;
    for row in input.trim_start_matches('\u{feff}').lines() {
        let mut s = row.trim();
        if let Some(ms) = s
            .strip_prefix("[offset:")
            .and_then(|x| x.strip_suffix(']'))
            .and_then(|x| x.trim().parse::<i32>().ok())
        {
            offset = ms as f64 / 1000.;
            continue;
        }
        let mut stamps = vec![];
        while let Some((stamp, rest)) = s.strip_prefix('[').and_then(|x| x.split_once(']')) {
            if let Some(t) = timestamp(stamp) {
                stamps.push(t)
            }
            s = rest.trim();
        }
        if let Some(&first) = stamps.first() {
            // A repeated chorus can expand one line into thousands of copies.
            if s.len() > 16_384 || s.len() > remaining / stamps.len() {
                return Vec::new();
            }
            remaining -= stamps.len() * s.len();
            raw.extend(stamps.into_iter().map(|t| (t, s, first)));
        }
    }
    raw.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !matches!(script, Script::Local) {
        // Bilingual files sometimes supply both spellings at the same cue.
        for group in raw.chunk_by_mut(|a, b| a.0 == b.0) {
            if group.len() > 1
                && let Some(native) = group.iter().find(|row| roman::supported(row.1)).copied()
                && let Some(latin) = group.iter().find(|row| roman::latin(row.1)).copied()
            {
                group.fill(if matches!(script, Script::Roman) {
                    latin
                } else {
                    native
                });
            }
        }
        raw.dedup();
    }
    let mut lines = vec![];
    let mut symbols = crate::symbols::Selector::default();
    let mut it = raw.into_iter().peekable();
    while let Some((t, text, first)) = it.next() {
        let next = it.peek().map(|n| n.0 + offset);
        let converted = matches!(script, Script::Roman).then(|| roman::line(text));
        let text = converted.as_deref().unwrap_or(text);
        if let Some(line) = Line::from_lrc(t + offset, next, text, first, &mut symbols) {
            lines.push(line);
        }
    }
    lines
}
pub const PLAYERS: [&str; 2] = ["Spotify", "Apple Music"];

#[derive(serde::Deserialize, Default, Clone)]
#[serde(default)]
struct Track {
    state: String,
    title: String,
    artist: String,
    at: f32,
    duration: f32,
}
fn poll(i: usize, toggle: bool, connecting: bool) -> Track {
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0u8; 16384];
        unsafe { player_json(i as i32, toggle, connecting, buf.as_mut_ptr(), buf.len()) };
        if let Some(n) = buf.iter().position(|b| *b == 0)
            && let Ok(t) = serde_json::from_slice(&buf[..n])
        {
            return t;
        }
    }
    Track {
        state: "No response".into(),
        ..Default::default()
    }
}
fn primary_artist(value: &str) -> &str {
    value
        .split([',', '&'])
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(value)
}
fn song_title(value: &str) -> &str {
    if let Some((name, suffix)) = value.trim().rsplit_once(" (")
        && suffix.ends_with(')')
        && !name.trim().is_empty()
        && let Some((tag, _)) = suffix.split_once(['.', ' '])
        && matches!(
            tag.to_ascii_lowercase().as_str(),
            "feat" | "ft" | "featuring" | "with" | "from"
        )
    {
        return name.trim();
    }
    value.trim()
}
#[derive(Debug, PartialEq)]
enum LyricsError {
    Temporary(&'static str),
    RateLimited(u64),
    Final(&'static str),
}
struct Lyrics {
    original: Vec<Line>,
    roman: Option<Vec<Line>>,
}
type LyricsResult = Result<Lyrics, LyricsError>;

// Dropping this state on a track change cancels both pending retries and late results.
enum Lookup {
    Fetching(usize, mpsc::Receiver<LyricsResult>),
    Waiting(usize, Instant),
}

fn matched_lyrics(data: &[u8], track: &Track) -> LyricsResult {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Match {
        track_name: String,
        artist_name: String,
        duration: f32,
        synced_lyrics: String,
    }
    let list: Vec<serde_json::Value> = serde_json::from_slice(data)
        .map_err(|_| LyricsError::Temporary("Couldn’t read LRCLIB’s response."))?;
    let title = track.title.trim().to_lowercase();
    let artist = track.artist.trim().to_lowercase();
    let mut matches: Vec<_> = list
        .into_iter()
        // Some results have a null duration or no timed lyrics.
        .filter_map(|row| serde_json::from_value::<Match>(row).ok())
        .filter_map(|v| {
            let delta = (v.duration - track.duration).abs();
            let name = v.track_name.trim().to_lowercase();
            let name = [
                " (romanized)",
                " (romanised)",
                " (hinglish)",
                " - romanized",
            ]
            .into_iter()
            .find_map(|tag| name.strip_suffix(tag))
            .unwrap_or(&name);
            let credit = v.artist_name.trim().to_lowercase();
            let exact = name == title && credit == artist;
            // Players and lyric providers can count different amounts of outro silence.
            // Prefer close matches and only relax the duration for identical credits.
            let fallback = track.duration > 0. && delta > 3.;
            if fallback && (!exact || delta > (track.duration * 0.06).min(12.)) {
                return None;
            }
            let alternate = track.duration > 0.
                && song_title(name) == song_title(&title)
                && (credit == artist
                    || primary_artist(&credit) == artist
                    || primary_artist(&artist) == credit);
            // A one-second difference can be rounding. Larger gaps may be another cut.
            let gap = if track.duration > 0. {
                delta.ceil().max(1.) as u32
            } else {
                0
            };
            let word_timed = v.synced_lyrics.split('<').skip(1).any(|part| {
                part.split_once('>')
                    .and_then(|(mark, _)| timestamp(mark))
                    .is_some()
            });
            (exact || alternate).then_some(((gap, !word_timed, !exact), delta, v.synced_lyrics))
        })
        .collect();
    matches.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let timed = |text: &str| {
        let lines = parse_lrc(text, Script::Original);
        let last = lines.last()?;
        if track.duration > 0. && last.start >= track.duration {
            return None;
        }
        Some(lines)
    };
    let mut candidates = matches.into_iter();
    let (timing, text, original) = candidates
        .find_map(|((gap, line_only, _), _, text)| {
            let lines = timed(&text)?;
            Some(((gap, line_only), text, lines))
        })
        .ok_or(LyricsError::Final(
            "No timed match on LRCLIB. Open a matching LRC file.",
        ))?;
    let native = roman::supported(&text);
    if native || roman::latin(&text) {
        // Keep word cues and reject partial or differently timed versions.
        let other = candidates
            .take_while(|((gap, line_only, _), _, _)| (*gap, *line_only) == timing)
            .filter(|(_, _, candidate)| {
                if native {
                    roman::latin(candidate)
                } else {
                    roman::supported(candidate)
                }
            })
            .filter_map(|(_, _, candidate)| timed(&candidate))
            .find(|lines| {
                lines.len().abs_diff(original.len()) * 4 <= original.len().max(lines.len())
                    && (lines[0].start - original[0].start).abs() <= 2.
                    && (lines.last().unwrap().start - original.last().unwrap().start).abs() <= 2.
            });
        if let Some(other) = other {
            let (original, latin) = if native {
                (original, other)
            } else {
                (other, original)
            };
            return Ok(Lyrics {
                original,
                roman: Some(latin),
            });
        }
    }
    let roman = native.then(|| parse_lrc(&text, Script::Roman));
    Ok(Lyrics { original, roman })
}

fn lookup_error(exit: Option<i32>, status: &[u8]) -> LyricsError {
    use LyricsError::*;
    let mut fields = std::str::from_utf8(status)
        .unwrap_or_default()
        .split_whitespace();
    let code = fields.next().and_then(|value| value.parse::<u16>().ok());
    match (exit, code) {
        (_, Some(429)) => RateLimited(
            fields
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(60)
                .clamp(1, 86400),
        ),
        (_, Some(408 | 500..=599)) => Temporary("LRCLIB is temporarily unavailable."),
        (_, Some(400..=499)) => Final("LRCLIB declined the request. You can open an LRC file."),
        (Some(28), _) => Temporary("LRCLIB timed out."),
        (Some(60), _) => Final("Couldn’t verify LRCLIB’s secure connection."),
        (Some(63), _) => Final("The lyrics response was too large. Open an LRC file."),
        _ => Temporary("Couldn’t connect to LRCLIB."),
    }
}

fn lookup(t: &Track, retry: bool) -> LyricsResult {
    let mut curl = std::process::Command::new("/usr/bin/curl");
    curl.arg("-q");
    if retry {
        // A failed HTTP/2 stream can persist across connections on some networks.
        curl.arg("--http1.1");
    }
    let out = curl
        .args([
            "--fail",
            "--silent",
            "--write-out",
            "%{stderr}%{http_code} %header{retry-after}",
            "--connect-timeout",
            "5",
            "--max-time",
            "10",
            "--max-filesize",
            &LRC_LIMIT.to_string(),
            "--get",
            "--user-agent",
            concat!("Verse/", env!("CARGO_PKG_VERSION"), " (macOS timed lyrics)"),
            "--data-urlencode",
            &format!("track_name={}", song_title(&t.title)),
            "--data-urlencode",
            &format!("artist_name={}", primary_artist(&t.artist)),
            "https://lrclib.net/api/search",
        ])
        .output()
        .map_err(|_| LyricsError::Final("Couldn’t start the lyrics request."))?;
    if !out.status.success() {
        return Err(lookup_error(out.status.code(), &out.stderr));
    }
    matched_lyrics(&out.stdout, t)
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub enum FileKind {
    Audio,
    Lyrics,
    Cover,
}
pub fn file_kind(path: &Path) -> FileKind {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    match ext.as_str() {
        "lrc" | "txt" => FileKind::Lyrics,
        "jpg" | "jpeg" | "png" | "heic" | "webp" => FileKind::Cover,
        _ => FileKind::Audio,
    }
}

pub struct Player {
    pub lines: Vec<Line>,
    pub pos: f32,
    pub duration: f32,
    pub playing: bool,
    pub follow: bool,
    pub audio: bool,
    pub demo: bool,
    pub title: String,
    pub note: String,
    art: Option<Artwork>,
    last: Instant,
    drift: f32,
    pub enabled: [bool; 2],
    pub online: bool,
    pub roman: bool,
    alternate: Option<Vec<Line>>,
    pub states: [String; 2],
    pub active: Option<usize>,
    toggle_pending: Option<usize>,
    request: Option<mpsc::Receiver<[(Track, Instant); 2]>>,
    lookup: Option<Lookup>,
    limited_until: Option<Instant>,
    cover: Option<mpsc::Receiver<Option<Artwork>>>,
    polled: Instant,
    rechecking: bool,
    folder: Option<PathBuf>,
    track: Track,
}
impl Default for Player {
    fn default() -> Self {
        let lines = DEMO
            .iter()
            .enumerate()
            .map(|(i, s)| Line::demo(0.8 + i as f64 * 1.75, s))
            .collect();
        let now = Instant::now();
        Self {
            lines,
            pos: 0.,
            duration: 0.8 + DEMO.len() as f32 * 1.75,
            playing: true,
            demo: true,
            follow: false,
            audio: false,
            title: "Style demo".into(),
            note: String::new(),
            last: now,
            drift: 0.,
            request: None,
            polled: now - Duration::from_secs(2),
            rechecking: false,
            folder: None,
            track: Track::default(),
            enabled: [false; 2],
            online: true,
            roman: true,
            alternate: None,
            states: Default::default(),
            active: None,
            toggle_pending: None,
            lookup: None,
            limited_until: None,
            cover: None,
            art: None,
        }
    }
}
impl Player {
    pub fn seek(&mut self, t: f32) {
        self.pos = t.clamp(0., self.duration);
        self.last = Instant::now();
        if self.audio {
            unsafe { seek_audio(self.pos as f64) }
        }
    }
    pub fn toggle(&mut self) {
        if self.follow {
            self.toggle_pending = self.active;
        } else {
            self.playing = !self.playing;
            self.last = Instant::now();
            if self.audio {
                unsafe { play_audio(self.playing) }
            }
        }
    }
    pub fn reset(&mut self) {
        unsafe { play_audio(false) };
        *self = Self {
            folder: self.folder.take(),
            online: self.online,
            roman: self.roman,
            ..Self::default()
        };
    }
    pub fn connect(&mut self, enabled: [bool; 2]) {
        if self.active.is_some_and(|i| enabled[i]) {
            self.enabled = enabled;
            self.request = None;
            self.polled = Instant::now() - Duration::from_secs(1);
            for (i, state) in self.states.iter_mut().enumerate() {
                if !enabled[i] {
                    state.clear()
                }
            }
            return;
        }
        self.reset();
        if !enabled.contains(&true) {
            return;
        }
        self.enabled = enabled;
        self.follow = true;
        self.playing = false;
        self.demo = false;
        self.lines.clear();
        self.pos = 0.;
        self.duration = 0.;
        self.title = "Waiting for playback".into();
        self.note = "Allow Automation when macOS asks, then play a song.".into();
    }
    pub fn open_player(&mut self, i: usize) {
        if !self.enabled[i] {
            let mut enabled = self.enabled;
            enabled[i] = true;
            self.connect(enabled);
        }
        if self.states[i].is_empty() || self.states[i] == "Closed" {
            unsafe { launch_player(i as i32) }
        }
    }
    pub fn track_details(&self) -> (&str, &str) {
        (&self.track.title, &self.track.artist)
    }
    pub fn status(&self, i: usize) -> &str {
        if !self.enabled[i] {
            return "Connect";
        }
        match self.states[i].as_str() {
            "" => "Connecting…",
            "Playing" if self.active == Some(i) && !self.lines.is_empty() => "Synced",
            state => state,
        }
    }
    pub fn accent(&self) -> Option<i32> {
        self.art.as_ref().map(|art| art.color)
    }
    pub fn cover_texture(&self, ctx: &Context) -> Option<&TextureHandle> {
        let art = self.art.as_ref()?;
        Some(art.texture.get_or_init(|| {
            ctx.load_texture("Album cover", art.image.clone(), TextureOptions::LINEAR)
        }))
    }
    pub fn match_artwork(&mut self, enabled: bool) {
        self.cover = None;
        #[cfg(target_os = "macos")]
        if enabled
            && self.art.is_none()
            && let Some(i) = self.active
        {
            let (tx, rx) = mpsc::channel();
            self.cover = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(live_cover(i));
            });
        }
        #[cfg(not(target_os = "macos"))]
        let _ = enabled;
    }
    pub fn can_retry_lyrics(&self) -> bool {
        self.online
            && self.active.is_some()
            && self.lines.is_empty()
            && !self.track.artist.trim().is_empty()
            && !matches!(self.lookup, Some(Lookup::Fetching(..)))
            && self
                .limited_until
                .is_none_or(|until| Instant::now() >= until)
    }
    pub fn has_alternate_script(&self) -> bool {
        self.alternate.is_some()
    }
    pub fn switch_script(&mut self) {
        if let Some(other) = &mut self.alternate {
            std::mem::swap(&mut self.lines, other);
        }
    }
    pub fn find_lyrics(&mut self) {
        self.start_lookup(0);
    }
    fn start_lookup(&mut self, attempt: usize) {
        self.lookup = None;
        if self.active.is_none() || !self.lines.is_empty() {
            return;
        }
        if !self.online {
            self.note = "Automatic lyrics are off.".into();
            return;
        }
        if self.track.artist.trim().is_empty() {
            self.note = "Waiting for the artist name from your music app.".into();
            return;
        }
        if let Some(until) = self.limited_until
            && until > Instant::now()
        {
            self.lookup = Some(Lookup::Waiting(attempt, until));
            self.note = "LRCLIB is limiting requests. Verse will retry automatically.".into();
            return;
        }
        self.note = "Looking for timed lyrics…".into();
        let track = self.track.clone();
        let (tx, rx) = mpsc::channel();
        self.lookup = Some(Lookup::Fetching(attempt, rx));
        std::thread::spawn(move || {
            let _ = tx.send(lookup(&track, attempt > 0));
        });
    }
    fn tick_lyrics(&mut self, now: Instant) {
        let (attempt, result) = match &self.lookup {
            Some(Lookup::Waiting(attempt, until)) if now >= *until => {
                return self.start_lookup(*attempt);
            }
            Some(Lookup::Fetching(attempt, rx)) => match rx.try_recv() {
                Ok(result) => (*attempt, result),
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => (
                    *attempt,
                    Err(LyricsError::Temporary("Lyrics request interrupted.")),
                ),
            },
            _ => return,
        };
        self.lookup = None;
        let delays = [2, 8, 30];
        let (message, delay) = match result {
            Ok(lyrics) => {
                self.lines = lyrics.original;
                self.alternate = lyrics.roman;
                if self.roman {
                    self.switch_script();
                }
                self.note = "Timed lyrics from LRCLIB".into();
                return;
            }
            Err(LyricsError::Final(message)) => {
                self.note = message.into();
                return;
            }
            Err(LyricsError::Temporary(message)) => (message, delays.get(attempt).copied()),
            Err(LyricsError::RateLimited(seconds)) => {
                self.limited_until = Some(now + Duration::from_secs(seconds));
                (
                    "LRCLIB is limiting requests.",
                    (attempt < delays.len()).then_some(seconds),
                )
            }
        };
        if let Some(seconds) = delay {
            self.lookup = Some(Lookup::Waiting(
                attempt + 1,
                now + Duration::from_secs(seconds),
            ));
            self.note = format!("{message} Verse will retry automatically.");
        } else {
            self.note = format!("{message} Try again later or open an LRC file.");
        }
    }
    fn update_track(&mut self, readings: [(Track, Instant); 2]) -> bool {
        // Confirm an isolated zero or failed read before rewinding or dropping live lyrics.
        if !std::mem::take(&mut self.rechecking)
            && self.playing
            && let Some(i) = self.active
        {
            let sample = &readings[i].0;
            let restart = sample.state == "Playing"
                && sample.title == self.track.title
                && sample.artist == self.track.artist
                && sample.at < 1.
                && self.pos > sample.at + 0.25;
            let missing = matches!(
                sample.state.as_str(),
                "No response" | "No playback time" | "No song title"
            ) && readings[1 - i].0.state != "Playing";
            if restart || missing {
                self.rechecking = true;
                self.polled = Instant::now();
                return false;
            }
        }
        self.states = std::array::from_fn(|i| readings[i].0.state.clone());
        let Some((i, (t, read))) = readings
            .into_iter()
            .enumerate()
            .filter(|(_, (t, _))| !t.title.is_empty())
            .min_by_key(|(i, (t, _))| {
                if t.state == "Playing" {
                    0
                } else if self.active == Some(*i) {
                    1
                } else {
                    2
                }
            })
        else {
            self.playing = false;
            if self.active.is_some() {
                self.art = None;
                self.cover = None;
            }
            self.active = None;
            self.pos = 0.;
            self.duration = 0.;
            self.title = "Waiting for playback".into();
            self.lines.clear();
            self.alternate = None;
            self.lookup = None;
            self.note = if self.states.iter().any(|v| v == "Allow Automation") {
                "Allow access in System Settings → Privacy & Security → Automation."
            } else if self.states.iter().any(|v| v == "No response") {
                "Waiting for the music app to respond. Check Automation access."
            } else if self.states.iter().any(|v| v == "Not installed") {
                "Install the desktop player or connect another music app."
            } else {
                "Open your connected music app and play a song."
            }
            .into();
            return false;
        };
        let changed = self.active != Some(i)
            || self.track.title != t.title
            || self.track.artist != t.artist
            || self.track.duration != t.duration;
        let playing = t.state == "Playing";
        let at = t.at
            + if playing {
                read.elapsed().as_secs_f32()
            } else {
                0.
            };
        let error = at - self.pos;
        if changed || !playing || !self.playing || error.abs() > 0.25 {
            self.last = read;
            self.track.at = t.at;
            self.pos = at;
            self.drift = 0.;
        } else {
            self.last = Instant::now();
            self.track.at = self.pos;
            self.drift = if error.abs() < 0.02 { 0. } else { error };
        }
        self.playing = playing;
        if !changed {
            return false;
        }
        self.active = Some(i);
        self.art = None;
        self.cover = None;
        self.duration = t.duration;
        self.title = format!("{} — {}", t.title, t.artist);
        self.lines.clear();
        self.alternate = None;
        self.lookup = None;
        if let Some(dir) = self.folder.clone() {
            for name in [format!("{} - {}", t.artist, t.title), t.title.clone()] {
                let file = dir.join(format!("{name}.lrc"));
                if file.parent() == Some(dir.as_path()) && file.is_file() && self.lyrics(&file) {
                    break;
                }
            }
        }
        self.track = t;
        self.find_lyrics();
        true
    }
    fn live_position(&self, dt: f32) -> f32 {
        // Ease small corrections into playback without replaying a word.
        self.track.at + dt + self.drift.clamp(-0.2 * dt, 0.2 * dt)
    }
    pub fn tick(&mut self, unlocked: bool) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        if self.audio {
            self.pos = unsafe { position() } as f32
        } else if self.playing {
            self.pos = if self.follow {
                self.live_position(dt)
            } else if self.demo {
                (self.pos + dt) % DEMO_LOOP
            } else {
                (self.pos + dt) % self.duration
            };
        }
        if !self.follow {
            self.last = now;
            return false;
        }
        let mut changed = false;
        if let Some(readings) = self.request.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.request = None;
            changed = self.update_track(readings);
        }
        if let Some(art) = self.cover.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.cover = None;
            self.art = art;
        }
        self.tick_lyrics(now);
        let interval = if self.rechecking {
            80
        } else if self.playing {
            250
        } else {
            500
        };
        if self.request.is_none()
            && (self.toggle_pending.is_some()
                || self.polled.elapsed() >= Duration::from_millis(interval))
        {
            self.polled = Instant::now();
            let (tx, rx) = mpsc::channel();
            self.request = Some(rx);
            let enabled = self.enabled;
            let connecting = self
                .states
                .each_ref()
                .map(|s| matches!(s.as_str(), "" | "Closed" | "Not installed"));
            let toggle = self.toggle_pending.take();
            std::thread::spawn(move || {
                let _ = tx.send(std::array::from_fn(|i| {
                    let t = if enabled[i] && (unlocked || !connecting[i]) {
                        poll(i, toggle == Some(i), connecting[i])
                    } else {
                        Track::default()
                    };
                    (t, Instant::now())
                }));
            });
        }
        changed
    }
    fn lyrics(&mut self, path: &Path) -> bool {
        let mut s = String::new();
        if !path.is_file()
            || std::fs::File::open(path)
                .and_then(|file| file.take(LRC_LIMIT as u64 + 1).read_to_string(&mut s))
                .is_err()
        {
            self.note = "Could not read lyrics. Choose a UTF-8 LRC file.".into();
            return false;
        }
        if s.len() > LRC_LIMIT {
            self.note = "Choose a lyric file up to 4 MiB.".into();
            return false;
        }
        let lines = parse(&s);
        if lines.is_empty() {
            self.note = "No usable timed lyrics. Use [00:01.00] before each short line.".into();
            return false;
        }
        // An idle connection has no track to attach the file to.
        if self.follow && self.active.is_none() {
            self.reset();
        }
        self.demo = false;
        self.lookup = None;
        self.lines = lines;
        self.alternate = None;
        self.folder = path.parent().map(Path::to_owned);
        if !self.follow && !self.audio {
            self.title = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into();
            self.duration = (self.lines.last().unwrap().end + 0.25).max(0.1);
            self.seek(0.);
        }
        self.note.clear();
        true
    }
    pub fn pick(&mut self) -> bool {
        let path = unsafe { choose() };
        if path.is_null() {
            return false;
        }
        self.load(Path::new(
            unsafe { CStr::from_ptr(path) }.to_string_lossy().as_ref(),
        ))
    }
    // Return whether a new playback clock replaced the previous one.
    pub fn load(&mut self, path: &Path) -> bool {
        let Ok(file) = CString::new(path.to_string_lossy().as_bytes()) else {
            return false;
        };
        match file_kind(path) {
            FileKind::Lyrics => self.lyrics(path) && !self.follow && !self.audio,
            FileKind::Cover => {
                self.note = if let Some(art) =
                    Artwork::read(|out| unsafe { artwork(file.as_ptr(), out) })
                {
                    self.cover = None;
                    self.art = Some(art);
                    "Album artwork ready".into()
                } else {
                    "Could not read artwork".into()
                };
                false
            }
            FileKind::Audio => {
                let d = unsafe { open_audio(file.as_ptr()) };
                if d <= 0. {
                    self.note = "Choose timed lyrics, audio or a cover image.".into();
                    return false;
                }
                self.duration = d as f32;
                if self.follow {
                    self.enabled = [false; 2];
                    self.request = None;
                    self.active = None;
                    self.lookup = None;
                    self.cover = None;
                    self.toggle_pending = None;
                    self.lines.clear();
                    self.alternate = None;
                }
                self.follow = false;
                self.pos = 0.;
                self.title = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into();
                if self.audio || self.demo {
                    self.lines.clear();
                    self.demo = false;
                }
                self.audio = true;
                self.playing = true;
                self.note.clear();
                self.track = Track::default();
                unsafe { play_audio(true) };
                self.art = Artwork::read(|out| unsafe { artwork(file.as_ptr(), out) });
                let lrc = path.with_extension("lrc");
                if lrc.exists() {
                    self.lyrics(&lrc);
                } else if self.lines.is_empty() {
                    self.note = "Open timed lyrics to go with this audio.".into()
                }
                true
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_choruses_keep_their_timing_but_vary_their_symbols() {
        let input = "[00:05][00:09][00:13][00:17]<00:05>Love <00:06>and <00:07>प्यार";
        let lines = parse(input);
        assert_eq!(lines.len(), 4);
        let mut seen = std::collections::HashSet::new();
        for (i, (line, again)) in lines.iter().zip(parse(input)).enumerate() {
            let start = 5. + i as f64 * 4.;
            assert_eq!(line.times, [start, start + 1., start + 2.]);
            assert_eq!(line.marks, again.marks);
            assert_eq!(line.marks[1], "");
            for j in [0, 2] {
                assert!(!line.marks[j].is_empty() && seen.insert(line.marks[j]));
            }
        }
        assert!(seen.iter().any(|s| !s.is_ascii()));
        assert!(seen.iter().any(|s| s.is_ascii()));
    }
    fn deliver(player: &mut Player, attempt: usize, now: Instant, result: LyricsResult) {
        let (tx, rx) = mpsc::channel();
        player.lookup = Some(Lookup::Fetching(attempt, rx));
        assert!(!player.can_retry_lyrics());
        assert!(tx.send(result).is_ok());
        player.tick_lyrics(now);
    }

    #[test]
    fn temporary_failures_back_off_but_missing_lyrics_do_not_retry() {
        let mut player = Player::default();
        player.connect([true, false]);
        player.active = Some(0);
        player.track.artist = "Verse".into();
        let now = Instant::now();
        for (attempt, delay) in [2, 8, 30].into_iter().enumerate() {
            deliver(
                &mut player,
                attempt,
                now,
                Err(lookup_error(Some(28), b"000 ")),
            );
            assert!(matches!(player.lookup, Some(Lookup::Waiting(n, until))
                if n == attempt + 1 && until == now + Duration::from_secs(delay)));
            assert!(player.can_retry_lyrics());
        }
        deliver(&mut player, 3, now, Err(lookup_error(Some(22), b"503 ")));
        assert!(player.lookup.is_none() && player.note.contains("later"));
        let missing = matched_lyrics(b"[]", &player.track);
        deliver(&mut player, 0, now, missing);
        assert!(player.lookup.is_none() && player.note.contains("No timed match"));
        assert!(matches!(
            lookup_error(Some(60), b"000"),
            LyricsError::Final(_)
        ));
        assert!(matches!(
            lookup_error(Some(22), b"403"),
            LyricsError::Final(_)
        ));
        deliver(
            &mut player,
            0,
            now,
            Ok(Lyrics {
                original: parse("[00:01]recovered"),
                roman: None,
            }),
        );
        assert_eq!(player.lines[0].text(), "recovered");
        assert!(!player.can_retry_lyrics() && player.lookup.is_none());
    }

    #[test]
    fn rate_limits_survive_track_changes_and_local_files_cancel_retries() {
        let mut player = Player::default();
        player.connect([true, false]);
        let now = Instant::now();
        deliver(&mut player, 0, now, Err(lookup_error(Some(22), b"429 37")));
        let track = Track {
            state: "Playing".into(),
            title: "Another track".into(),
            artist: "Verse".into(),
            ..Track::default()
        };
        player.update_track([(track, now), (Track::default(), now)]);
        assert!(!player.can_retry_lyrics());
        assert!(matches!(player.lookup, Some(Lookup::Waiting(0, until))
            if until == now + Duration::from_secs(37)));
        player.online = false;
        player.find_lyrics();
        assert!(player.lookup.is_none());
        player.online = true;
        player.find_lyrics();
        assert!(matches!(player.lookup, Some(Lookup::Waiting(..))));
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/Paper Boats.lrc");
        assert!(player.lyrics(&example));
        player.tick_lyrics(now + Duration::from_secs(40));
        assert!(player.lookup.is_none() && !player.can_retry_lyrics());
        assert_eq!(player.lines.len(), 8);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn cover_colour_prefers_popular_vivid_pixels_and_can_fall_back_to_grey() {
        let sample = |background, swatch, width| {
            let image = image::RgbImage::from_fn(40, 40, |x, _| {
                image::Rgb(if x < width { swatch } else { background })
            });
            let mut png = std::io::Cursor::new(Vec::new());
            image.write_to(&mut png, image::ImageFormat::Png).unwrap();
            let bytes = png.into_inner();
            Artwork::read(|out| unsafe { artwork_bytes(bytes.as_ptr(), bytes.len(), out) })
                .unwrap()
                .color
        };
        assert_eq!(sample([30, 160, 210], [255, 0, 0], 1), 0x1ea0d2);
        assert_eq!(sample([10; 3], [225, 80, 40], 12), 0xe15028);
        assert_eq!(sample([135; 3], [230; 3], 5), 0x878787);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn artwork_is_upright_bounded_and_scoped_to_the_current_track() {
        let image = image::RgbImage::from_fn(2560, 1280, |_, y| {
            image::Rgb(if y < 640 { [255, 0, 0] } else { [0, 0, 255] })
        });
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let decode = |data: &[u8]| {
            Artwork::read(|out| unsafe { artwork_bytes(data.as_ptr(), data.len(), out) })
        };
        assert!(decode(b"not an image").is_none());
        let cover = decode(png.get_ref()).unwrap();
        let ImageData::Color(rgb) = &cover.image;
        assert_eq!(rgb.size, [1280, 640]);
        assert_eq!(rgb[(1, 1)], Color32::RED);
        assert_eq!(rgb[(1, 638)], Color32::BLUE);
        let mut player = Player {
            online: false,
            ..Player::default()
        };
        player.connect([true, false]);
        let sample = |title: &str| {
            let now = Instant::now();
            [
                (
                    Track {
                        state: "Playing".into(),
                        title: title.into(),
                        ..Track::default()
                    },
                    now,
                ),
                (Track::default(), now),
            ]
        };
        player.update_track(sample("First"));
        player.art = Some(cover);
        let ctx = Context::default();
        let id = player.cover_texture(&ctx).unwrap().id();
        player.update_track(sample("First"));
        assert_eq!(id, player.cover_texture(&ctx).unwrap().id());
        let (tx, rx) = mpsc::channel();
        player.cover = Some(rx);
        player.update_track(sample("Second"));
        assert!(tx.send(None).is_err());
        assert!(player.cover_texture(&ctx).is_none() && player.accent().is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn spotify_covers_only_accept_image_ids_on_the_image_host() {
        let id = "a".repeat(40);
        assert!(spotify_image(&format!("https://i.scdn.co/image/{id}")));
        for url in [
            "https://i.scdn.co/image/",
            "https://i.scdn.co/image/../../other",
            "https://i.scdn.co.example.org/image/abc",
            "file:///tmp/cover.png",
        ] {
            assert!(!spotify_image(url));
        }
    }

    #[test]
    fn local_lyrics_take_priority_when_a_matching_track_starts() {
        let mut p = Player::default();
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/Paper Boats.lrc");
        assert!(p.load(&example));
        assert_eq!(p.lines.len(), 8);
        assert_eq!(p.lines[0].word_start(2), 1.24);
        assert_eq!(p.duration, 24.25);
        p.connect([true, false]);
        let track = Track {
            state: "Playing".into(),
            title: "Paper Boats".into(),
            artist: "Verse".into(),
            duration: 25.,
            at: 11.8,
        };
        let now = Instant::now();
        assert!(p.update_track([(track, now), (Track::default(), now)]));
        assert!(p.online && p.lookup.is_none());
        assert_eq!(p.lines.len(), 8);
        assert_eq!(p.duration, 25.);
        assert_eq!(p.status(0), "Synced");
    }

    #[test]
    fn standalone_import_survives_a_missing_player_and_bad_replacements() {
        let path = std::env::temp_dir().join(format!("verse-{}-import.lrc", std::process::id()));
        std::fs::File::create_new(&path).unwrap();
        std::fs::write(&path, "[00:00]एक दो\n[00:02]three <00:03>four").unwrap();
        let mut player = Player::default();
        player.connect([true, false]);
        assert!(player.load(&path));
        assert!(!player.demo && !player.follow);
        player.seek(3.1);
        player.tick(true);
        assert_eq!(player.lines[1].progress(player.pos).0, 1);
        assert_eq!(player.lines[0].text(), "एक दो");
        for bad in [
            b"plain words".as_slice(),
            &[255, 0],
            &vec![b'a'; LRC_LIMIT + 1],
        ] {
            std::fs::write(&path, bad).unwrap();
            assert!(!player.load(&path));
            assert!(!player.note.is_empty());
            assert_eq!(player.lines[1].text(), "three four");
            assert!(player.pos >= 3.1);
        }
        std::fs::remove_file(&path).unwrap();
        assert!(!player.load(&path));
        assert_eq!(player.lines.len(), 2);
    }

    #[test]
    fn repeated_chorus_cannot_expand_past_file_limit() {
        let row = "[00:01]".repeat(1025) + &"x".repeat(4096);
        assert!(parse(&row).is_empty());
    }
    #[test]
    fn lrc_uses_sung_letters_and_leaves_room_for_instrumentals() {
        let lines = parse("[00:01]a! bee 42\n[00:18]one two\n[00:18.05]short");
        assert_eq!(lines[0].end, 3.28);
        assert_eq!(lines[0].word_start(1), 1.38);
        assert_eq!(lines[0].word_start(2), 2.52);
        assert_eq!(lines[0].progress(12.), (2, 1.));
        assert_eq!(lines[1].end, lines[2].start);
        assert_eq!(lines[2].end, 20.15);
        assert_eq!(
            parse("[00:01]a really long phrase with a lot of letters")[0].end,
            6.
        );
        assert_eq!(parse("[00:01]é e\u{0301}\n[00:02]go")[0].word_start(1), 1.5);
    }

    #[test]
    fn enhanced_lrc_keeps_partial_timestamps_repeats_and_terminal_marks() {
        let lines = parse(
            "[offset:+100]\n[00:01][00:11]one <00:02>two three<00:04>\n[00:20]<00:20.1>go<00:20.8>",
        );
        for (line, shift) in lines.iter().zip([0., 10.]) {
            assert_eq!(line.words, ["one", "two", "three"]);
            assert_eq!(line.word_start(0), 1.1 + shift);
            assert_eq!(line.word_start(1), 2.1 + shift);
            assert_eq!(line.word_start(2), 2.85 + shift);
            assert_eq!(line.end, 4.1 + shift);
        }
        assert_eq!(lines[2].start, 20.2);
        assert_eq!(lines[2].end, 20.9);
        let broken = parse("[00:01]<00:09>a <00:02>b\n[00:03]c");
        assert_eq!(broken[0].word_start(0), 1.);
        assert!(broken[0].word_start(1) < 3.);
    }

    #[test]
    fn active_playhead_ignores_jitter_and_snaps_on_pause_or_seek() {
        let mut p = Player {
            online: false,
            ..Player::default()
        };
        let sample = |state: &str, at| {
            [
                (
                    Track {
                        title: "Test".into(),
                        state: state.into(),
                        at,
                        ..Track::default()
                    },
                    Instant::now(),
                ),
                (Track::default(), Instant::now()),
            ]
        };
        assert!(p.update_track(sample("Playing", 5.)));
        let before = p.pos;
        assert!(!p.update_track(sample("Playing", 4.82)));
        assert_eq!(p.pos, before);
        assert!((p.live_position(0.1) - (before + 0.08)).abs() < 0.001);
        assert!((p.live_position(1.) - 5.82).abs() < 0.03);
        assert!(!p.update_track(sample("Playing", 3.)));
        assert!((p.pos - 3.).abs() < 0.05);
        assert!(!p.update_track(sample("Paused", 3.1)));
        assert_eq!(p.pos, 3.1);
        assert!(!p.update_track(sample("Paused", 3.2)));
        assert_eq!(p.pos, 3.2);
        assert!(!p.update_track(sample("Playing", 3.2)));
        assert!(!p.update_track(sample("Playing", 3.35)));
        assert!((p.live_position(1.) - 4.35).abs() < 0.03);
    }

    #[test]
    fn transient_player_readings_do_not_replay_or_clear_lyrics() {
        let mut p = Player {
            online: false,
            ..Player::default()
        };
        p.connect([true, false]);
        let sample = |state: &str, title: &str, at| {
            let now = Instant::now();
            [
                (
                    Track {
                        state: state.into(),
                        title: title.into(),
                        at,
                        ..Track::default()
                    },
                    now,
                ),
                (Track::default(), now),
            ]
        };
        assert!(p.update_track(sample("Playing", "Test", 32.)));
        p.lines.push(Line::demo(32., "Keep going"));
        for bad in [sample("Playing", "Test", 0.), sample("No response", "", 0.)] {
            assert!(!p.update_track(bad));
            assert!(p.playing && p.pos >= 32. && p.rechecking);
            assert_eq!(p.lines.len(), 1);
            assert!(!p.update_track(sample("Playing", "Test", 32.1)));
            assert!(!p.rechecking);
        }
        p.update_track(sample("Playing", "Test", 0.));
        p.update_track(sample("Playing", "Test", 0.1));
        assert!(p.pos < 0.2 && p.playing);
        p.update_track(sample("Playing", "Test", 30.));
        assert!(p.update_track(sample("Playing", "Other", 0.)));
        assert!(p.pos < 0.2 && p.lines.is_empty());
    }
    #[test]
    fn exact_credits_can_recover_a_short_duration_mismatch() {
        let mut track = Track {
            title: "Example".into(),
            artist: "Singer".into(),
            duration: 212.,
            ..Track::default()
        };
        let results = br#"[
            {"trackName":"Example","artistName":"Singer","duration":216,"syncedLyrics":"[00:01]wrong cut\n[03:35]past the end"},
            {"trackName":"Example","artistName":"SINGER","duration":217,"syncedLyrics":"[00:01]matching words"},
            {"trackName":"Example","artistName":"Singer","duration":220,"syncedLyrics":"[00:01]less accurate"}
        ]"#;
        assert_eq!(
            matched_lyrics(results, &track).unwrap().original[0].text(),
            "matching words"
        );
        track.duration = 203.;
        assert!(matched_lyrics(results, &track).is_err());
        track.duration = 173.;
        let other = br#"[{"trackName":"Example","artistName":"Singer","duration":178,"syncedLyrics":"[00:01]test"}]"#;
        assert!(matched_lyrics(other, &track).is_ok());
    }

    #[test]
    fn matched_script_respects_recording_and_local_files() {
        let track = Track {
            title: "Paper".into(),
            artist: "Sample".into(),
            duration: 120.,
            ..Default::default()
        };
        let data = r#"[
            {"trackName":"Paper","artistName":"Sample","duration":120,"syncedLyrics":"[00:01]یہ ایک کتاب ہے\n[00:05]آج <00:05.50>بارش ہے"},
            {"trackName":"Paper","artistName":"Sample","duration":120,"syncedLyrics":"[00:01]incomplete"},
            {"trackName":"Paper","artistName":"Sample","duration":120,"syncedLyrics":"[00:01]other cut\n[00:55]wrong time"},
            {"trackName":"Paper (Romanized)","artistName":"Sample","duration":121,"syncedLyrics":"[00:01]Yeh ek kitaab hai\n[00:05]Aaj <00:05.50>baarish hai"},
            {"trackName":"Paper","artistName":"Sample","duration":123,"syncedLyrics":"[00:01]slower\n[00:05]edit"}
        ]"#;
        let mut latin_first = track.clone();
        latin_first.duration = 121.;
        let both = matched_lyrics(data.as_bytes(), &latin_first).unwrap();
        assert_eq!(both.original[0].text(), "یہ ایک کتاب ہے");
        assert_eq!(both.roman.unwrap()[0].text(), "Yeh ek kitaab hai");
        let mut player = Player::default();
        player.connect([true, false]);
        player.active = Some(0);
        player.pos = 5.5;
        deliver(
            &mut player,
            0,
            Instant::now(),
            matched_lyrics(data.as_bytes(), &track),
        );
        assert_eq!(player.lines[0].text(), "Yeh ek kitaab hai");
        assert_eq!(player.lines[1].word_start(1), 5.5);
        player.roman = false;
        player.switch_script();
        assert_eq!(player.lines[0].text(), "یہ ایک کتاب ہے");
        assert_eq!(player.pos, 5.5);
        assert!(player.lookup.is_none());
        assert!(
            player.lyrics(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/Paper Boats.lrc"))
        );
        assert!(!player.has_alternate_script());
        player.switch_script();
        assert_eq!(player.lines.len(), 8);
        player.reset();
        assert!(!player.roman);
    }

    #[test]
    fn closest_recording_keeps_enhanced_marks_in_roman_script() {
        let track = Track {
            title: "Test".into(),
            artist: "Sample, Guest".into(),
            duration: 120.,
            ..Default::default()
        };
        let data = r#"[
            {"trackName":"Test","artistName":"Sample, Guest","duration":122,"syncedLyrics":"[00:01]another cut"},
            {"trackName":"Test","artistName":"Sample","duration":120,"syncedLyrics":"[00:01]wrong\n[02:01]after end"},
            {"trackName":"Test","artistName":"Sample","duration":120,"syncedLyrics":"[00:01]Untimed words\n[00:04]same duration"},
            {"trackName":"Test","artistName":"Sample","duration":120,"syncedLyrics":"[00:01]आज <00:01.80>काम <00:02.1>है<00:03>\n[00:04]ਅੱਜ ਘਰ ਵਿੱਚ ਕੰਮ ਹੈ"}
        ]"#;
        let lyrics = matched_lyrics(data.as_bytes(), &track).unwrap();
        let lines = lyrics.roman.unwrap();
        assert_eq!(lines[0].text(), "aaj kaam hai");
        assert_eq!(lines[0].times, lyrics.original[0].times);
        assert_eq!(lines[0].end, 3.);
        assert_eq!(lines[1].start, 4.);
        assert_eq!(lines[1].text(), "ajj ghar vich kamm hai");
        assert_eq!(lines[1].marks.len(), lines[1].words.len());
    }

    #[test]
    fn simultaneous_transliterations_only_use_one_cue() {
        let input = "[00:01]ਕਿਤਾਬ\n[00:01]Kitaab\n[00:03]Aaj\n[00:03]आज";
        let lines = parse_lrc(input, Script::Roman);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text(), "Kitaab");
        assert_eq!(lines[1].text(), "Aaj");
        assert_eq!(lines[0].end, 3.);
        let native = parse_lrc(input, Script::Original);
        assert_eq!(native[0].text(), "ਕਿਤਾਬ");
        assert_eq!(native[1].text(), "आज");
        assert_eq!(parse(input).len(), 4);
    }

    #[test]
    fn close_timing_beats_a_loose_match_and_other_editions_stay_excluded() {
        let track = Track {
            title: "Example".into(),
            artist: "Singer".into(),
            duration: 212.,
            ..Track::default()
        };
        let results = br#"[
            {"trackName":"Example","artistName":"Singer","duration":217,"syncedLyrics":"[00:01]fallback"},
            {"trackName":"Example","artistName":"Singer, Guest","duration":213,"syncedLyrics":"[00:01]closer"}
        ]"#;
        assert_eq!(
            matched_lyrics(results, &track).unwrap().original[0].text(),
            "closer"
        );
        let wrong = br#"[
            {"trackName":"Example (Live)","artistName":"Singer","duration":217,"syncedLyrics":"[00:01]live"},
            {"trackName":"Example","artistName":"Singer, Guest","duration":217,"syncedLyrics":"[00:01]alternate"},
            {"trackName":"Example","artistName":"Other","duration":217,"syncedLyrics":"[00:01]cover"}
        ]"#;
        assert!(matched_lyrics(wrong, &track).is_err());
    }

    #[test]
    fn incomplete_search_results_do_not_hide_a_timed_match() {
        let track = Track {
            title: "Naah".into(),
            artist: "Harrdy Sandhu".into(),
            duration: 190.,
            ..Default::default()
        };
        let results = br#"[
            {"trackName":"Naah","artistName":"Harrdy Sandhu, Jaani","duration":null,"syncedLyrics":"[00:01]other version"},
            {"trackName":"Naah","artistName":"Harrdy Sandhu","duration":190,"syncedLyrics":""},
            {"trackName":"Naah","artistName":"Harrdy Sandhu","duration":191,"syncedLyrics":"[00:01]test line"}
        ]"#;
        assert_eq!(
            matched_lyrics(results, &track).unwrap().original[0].text(),
            "test line"
        );
        assert!(matched_lyrics(b"not JSON", &track).is_err());
    }

    #[test]
    fn alternate_credits_need_matching_title_artist_and_duration() {
        let track = Track {
            title: "Example (Feat. Guest)".into(),
            artist: "Singer, Guest".into(),
            duration: 180.,
            ..Track::default()
        };
        let results = br#"[
            {"trackName":"Example","artistName":"Different","duration":180,"syncedLyrics":"[00:01]other artist"},
            {"trackName":"Example (Live)","artistName":"Singer","duration":180,"syncedLyrics":"[00:01]other recording"},
            {"trackName":"Example","artistName":"Singer","duration":184,"syncedLyrics":"[00:01]other duration"},
            {"trackName":"Example","artistName":"Singer","duration":182,"syncedLyrics":"[00:01]right one !"}
        ]"#;
        assert_eq!(
            matched_lyrics(results, &track).unwrap().original[0].words,
            ["right", "one!"]
        );
        assert!(
            matched_lyrics(
                results,
                &Track {
                    duration: 0.,
                    ..track
                }
            )
            .is_err()
        );
    }

    #[test]
    fn player_panel_keeps_controls_in_place_for_long_titles() {
        use crate::*;
        let ctx = Context::default();
        let mut app = App::new(&ctx, Some("test.png".into()));
        app.player.connect([true, false]);
        app.player.active = Some(0);
        app.player.track.title = "Short title".into();
        app.player.track.artist = "Artist".into();
        app.player.states[0] = "Paused".into();
        app.player.lines.push(song::Line::demo(0., "Test"));
        app.tab = 6;
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(940., 620.));
        let frame = |app: &mut App, events| {
            let input = RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.settings(ctx, app.tab));
            ctx.memory(|m| m.area_rect(Id::new("Spotify"))).unwrap()
        };
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        let bounds = frame(&mut app, vec![]);
        assert!(screen.contains_rect(bounds) && bounds.width() < 360.);
        app.player.track.title = "Long title — ".repeat(24);
        app.player.track.artist = "Long artist — ".repeat(24);
        for _ in 0..3 {
            assert_eq!(frame(&mut app, vec![]), bounds);
        }
        let click = |app: &mut App, x, y| {
            let pos = bounds.left_top() + vec2(x, y);
            frame(app, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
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
        app.player.alternate = Some(parse("[00:01]एक"));
        for _ in 0..3 {
            assert!(screen.contains_rect(frame(&mut app, vec![])));
        }
        click(&mut app, 310., 241.);
        assert!(!app.player.roman);
        assert_eq!(app.player.lines[0].text(), "एक");
        click(&mut app, 310., 241.);
        assert!(app.player.roman);
        assert_eq!(app.player.lines[0].text(), "Test");
        app.player.alternate = None;
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        click(&mut app, 295., 287.);
        assert_eq!(app.prefs.delay, 0.1);
        click(&mut app, 58., 287.);
        click(&mut app, 58., 287.);
        assert_eq!(app.prefs.delay, -0.1);
        click(&mut app, 315., 252.);
        assert_eq!(app.prefs.delay, 0.);
        click(&mut app, 310., 328.);
        assert!(app.prefs.keep);
        click(&mut app, 310., 170.);
        assert!(!app.player.online);
        click(&mut app, 106., 375.);
        assert_eq!(app.tab, 1);
        app.tab = 6;
        frame(&mut app, vec![]);
        click(&mut app, 277., 375.);
        assert_eq!(app.tab, 0);
        assert!(!app.player.enabled[0]);
    }

    #[test]
    fn players_and_lyrics() {
        let mut player = Player {
            online: false,
            ..Player::default()
        };
        player.connect([true, true]);
        let track = |state: &str, title: &str| {
            (
                Track {
                    state: state.into(),
                    title: title.into(),
                    artist: "Artist".into(),
                    duration: 132.,
                    at: 40.,
                },
                Instant::now(),
            )
        };
        assert!(player.update_track([track("Paused", "A"), track("Playing", "B")]));
        assert_eq!(player.active, Some(1));
        assert!(player.lookup.is_none() && !player.online);
        assert!(player.pos >= 40. && player.playing);
        assert!(!player.update_track([track("Paused", "A"), track("Paused", "B")]));
        assert_eq!(player.active, Some(1));
        assert!(player.update_track([track("Playing", "A"), track("Playing", "B")]));
        assert_eq!(player.active, Some(0));
        let list=br#"[{"artistName":"Artist","trackName":"A","duration":142,"syncedLyrics":"[00:05]wrong version"},
            {"artistName":"Artist","trackName":"A","duration":132,"syncedLyrics":"[00:01]first line"}]"#;
        player.lines = matched_lyrics(list, &player.track).unwrap().original;
        assert_eq!(player.lines[0].text(), "first line");
        assert_eq!(player.status(0), "Synced");
        player.connect([true, false]);
        assert_eq!(player.status(1), "Connect");
        assert_eq!(player.status(0), "Synced");
        player.connect([true, true]);
        assert!(!player.update_track([track("Paused", "A"), track("Closed", "")]));
        assert!(!player.playing && !player.lines.is_empty());
        player.update_track([track("Closed", ""), track("Playing", "B")]);
        assert!(player.lines.is_empty() && matched_lyrics(list, &player.track).is_err());
        player.update_track([track("Closed", ""), track("Allow Automation", "")]);
        assert_eq!((player.pos, player.duration), (0., 0.));
        assert!(player.note.contains("Automation") && player.active.is_none());
        player.connect([false, false]);
        assert!(player.demo && !player.follow);
    }
    #[test]
    fn timing() {
        let p = Player::default();
        assert_eq!(p.lines[1].start, 2.55);
        assert!((p.lines[0].times[1] - 0.8 - 1.5 * 7. / (7. + 5. + 9. + 8.5)).abs() < 0.001);
        let v = parse("[offset:-100]\n[00:02.50]<00:02.5>a <00:03.0>b\n[00:00][00:05]one two");
        assert_eq!(v.len(), 3);
        assert_eq!(v[1].progress(3.).0, 1);
        assert_eq!(v[1].times[1], 2.9);
        assert!(parse("[ar:Artist]\n[00:NaN]no").is_empty())
    }
}
