<a href="https://getverseapp.vercel.app/"><img width="100%" src="public/social.jpg" alt="Verse — Animated lyrics for Mac"></a>

<p align="center">
  <a href="https://github.com/master-x9/getverse/releases/latest/download/Verse.dmg"><strong>Download Verse.dmg</strong></a>
  &nbsp; · &nbsp; <a href="https://getverseapp.vercel.app/#styles">Preview all 19 styles</a>
  &nbsp; · &nbsp; <a href="https://github.com/master-x9/getverse/releases">Release notes</a>
</p>

<p align="center">
  <kbd>macOS 12+</kbd> &nbsp; <kbd>Apple silicon</kbd> &nbsp; <a href="LICENSE">MIT license</a>
</p>

Verse follows the song playing on your Mac and animates each word on your desktop or Lock Screen. Connect Spotify or Apple Music, or play a local recording with a timed lyric file.

[![Six Verse styles showing kinetic type, branches, constellations, notifications, a gliding phrase and a magnetic rose](docs/styles.jpg)](https://getverseapp.vercel.app/#styles)

## Install

With [Homebrew](https://brew.sh/), run this command in Terminal.

```sh
brew install --cask master-x9/tap/verse
```

Prefer a disk image? Open [Verse.dmg](https://github.com/master-x9/getverse/releases/latest/download/Verse.dmg), drag **Verse** into **Applications**, then eject the disk image.

### If macOS blocks Verse on first launch

Verse is ad hoc signed and Apple hasn’t notarized it. Only follow these steps if macOS can’t verify the developer and you trust your copy from [GitHub Releases](https://github.com/master-x9/getverse/releases/latest) or [Homebrew](https://github.com/master-x9/homebrew-tap/blob/main/Casks/verse.rb). **Stop if macOS reports malware or says the app is damaged.**

1. In Finder, open **Applications**, double-click **Verse**, then dismiss the warning.
2. Open **System Settings → Privacy & Security** and scroll to **Security**. On macOS 12 Monterey, use **System Preferences → Security & Privacy → General**.
3. Find the alert for **Verse** and choose **Open Anyway**. If you see **Open** first, click it. Authenticate if prompted and confirm **Open**.

The option lasts about an hour. If it’s missing, try opening Verse again. Once approved, open Verse normally from Applications. See [Apple’s guide](https://support.apple.com/en-us/102445) or [build from source](#build-from-source).

## Get started

1. Open Verse. The gallery starts with a silent demo. Use <kbd>←</kbd> and <kbd>→</kbd> to browse, then press <kbd>Return</kbd> to select a style.
2. Choose **Connect music** and allow Automation for your player, or drop [Paper Boats.lrc](app/examples/Paper%20Boats.lrc) into the gallery for a 24-second Hindi and English demo.
3. Under **Lock Screen**, choose your displays. Enable **Show lyrics while unlocked** for a desktop overlay that lets clicks pass through.

## Bring your own lyrics

Drop a matching pair like `Song.m4a` and `Song.lrc` into Verse. It reads both line timing and word timing, estimating the intervals between words when only a line timestamp is available.

```text
[00:02.00]One little boat for every light
[00:05.00]<00:05.00>Home <00:05.72>before <00:06.44>the <00:06.78>dawn<00:07.60>
```

Each style has its own two-line gallery preview. A playing track or timed file uses the full lyric timeline. Ship, Visual and both Fisheye styles keep recent words on screen between lines and fade out during instrumental breaks.

**Visual**, **Fisheye Visual** and other styles with lyric symbols mix SF Symbols and full-color emoji for English, Hindi and Hinglish words. Repeated phrases get different artwork. Seeking back or switching displays keeps the artwork for each word in sync.

Use the **Verse waveform** in the menu bar to enter full screen and choose the background for both full screen and the Lock Screen. **Dimmed Album Art** and **Solid Black** enlarge the lyrics. Missing covers fall back to black. **Classic** restores the gradient in full screen and transparent lyrics when locked. These choices also appear in **Lock Screen** settings.

Use **Playback** to shift the lyrics in 0.1-second steps. Press <kbd>Space</kbd> in the gallery to pause or resume. **Playback → Style demo** brings back the silent preview.

## Privacy and compatibility

- **Lock Screen** starts enabled for the primary display. Anyone nearby can see the lyrics and selected artwork. The background spans the middle of the display, leaving room for the clock and sign-in controls. Disable it in the menu bar or Lock Screen settings. This feature uses private macOS window APIs and may stop working across OS updates.
- **Automatic lyrics** sends the title and artist of connected tracks to [LRCLIB](https://lrclib.net/) when local lyrics are missing. Turn it off in Playback before connecting for local lyrics only.
- **Playback → Hinglish / Roman script** shows automatic Hindi, Punjabi and Urdu lyrics in English letters by default. Verse looks for a timed Roman version of the same recording and can also convert the text on your Mac. Spellings may vary. Switch it off to use the original script. Local files keep their own spelling.
- Spotify shares playback details with Verse but keeps its lyrics in Spotify. Verse retries temporary LRCLIB failures up to three times. Choose **Retry lyrics** in the gallery or player panel to try again. If LRCLIB has no timed match, open a matching LRC file.
- **Dimmed Album Art** is the default. It and the optional text color matching setting can fetch Spotify covers from `i.scdn.co`. Verse keeps the current cover in memory.
- **Map scenes** can request snapshots of seven preset places and walking directions for ten preset routes in San Francisco. Verse sends only preset coordinates to Apple Maps, without your lyrics or location. A drawn map appears offline.

## Build from source

Use macOS with Xcode Command Line Tools and a current stable Rust toolchain supporting edition 2024.

```sh
git clone https://github.com/master-x9/getverse.git
cd getverse
cargo test --manifest-path app/Cargo.toml --locked --release
./app/package.sh
open Verse.app
```

<details>
<summary><strong>Package the drag-and-drop installer</strong></summary>

After building the app, run these commands from the repository root with Python 3 and [dmgbuild](https://github.com/dmgbuild/dmgbuild) installed.

```sh
dmgbuild -s packaging/dmg.py Verse Verse.dmg
hdiutil verify Verse.dmg
shasum -a 256 Verse.dmg
```

[Installer settings](packaging/dmg.py) place both icons over the standard and Retina backgrounds.

</details>

## Contributing

Start with [the scene renderer](app/src/scenes.rs), [playback and timing](app/src/song.rs), or [the static website](public). For the site, serve `public/` with an HTTP server that supports byte ranges so the video can seek. For animation changes, please include the style name and a short recording using the demo or your own lyrics.

Verse is an independent project inspired by [Verci](https://verci.xyz/). It is not affiliated with Verci, Spotify or Apple. Verse code is available under the [MIT license](LICENSE). The website uses [Bricolage Grotesque](public/fonts/bricolagegrotesque-LICENSE.txt) and [Instrument Sans](public/fonts/instrumentsans-LICENSE.txt) under the SIL Open Font License.

Urdu spellings use an adapted copy of the [Urdu Roman Dictionary](https://github.com/Dragon745/urdu-roman-dictionary/tree/25223a480a92af32770607c62e4371e2aee398ed) by Syed Qutubuddin Asadi, distributed under the MIT license.
