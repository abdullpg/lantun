# <img src="src-tauri/icons/64x64.png" alt="" width="40" align="center"> Lantun

**English** · [Bahasa Indonesia](README.id.md)

YouTube Music on your desktop (Windows and macOS), with its own equalizer, an effects rack and lyrics that actually move.

Lantun is a personal fork of [Limusic](https://github.com/SimoHypers/limusic) by SimoHypers and the Limusic contributors. Most of the engine and features are theirs, so big thanks. Lantun isn't affiliated with or endorsed by Google, YouTube or the Limusic project.

![Home](assets/docs/lantun-home.png)

> The screenshots are Lantun 3.101.724's interface rendered in a browser with **sample data**: songs, artists, covers, lyrics and meter numbers are all made up. In the installed app it's your YouTube Music. The app speaks English by default, Indonesian too.

**Jump to:** [Big Update](#big-update-3101724) · [Download](#download) · [Requirements](#system-requirements) · [The look](#the-look) · [Equalizer](#equalizer-and-effects) · [Plugins](#plugins) · [Mini player](#mini-player-and-island) · [Shortcuts](#shortcuts) · [More](#more-stuff) · [Build](#build-it-yourself)

## Big Update 3.101.724

<img src="ui/static/brand/loader.webp" alt="The new Lantun logo: a chunky L with a bouncing ball" width="140" align="right">

The front number jumped to **3** because this one's big.

- **New logo, and it moves.** A chunky L with a bouncing ball. Opening the app feels like a tiny cartoon (click to skip).
- **Colours follow your cover art.** Pinned bars are clean glass now, buttons went round, cards slide in with a bit of motion blur.
- **Theater got calmer.** Lyric lines sharpen as they rise, kinetic lyrics stay put when controls show up, controls are frosted glass, and **F1** clears the screen.
- **Audio page tidied up.** Two-way knobs fill from the middle, gain numbers match everywhere, meters are easier to read.
- **Updates on Windows** download in the background, get signature-checked, then ask: install now or later.
- **A whole pile of bugs got squashed.**

> **Coming from an older version?** On first launch your data gets copied once into Lantun's own folder (`com.lantun.desktop`). The old folder is left alone, so keep about as much free disk space as your old data takes.

New version numbers read `<big>.<month+day>.<hour+minute>`: 3.101.724 is 1 January, 07:24. They only ever go up. Every change is in [CHANGELOG.md](CHANGELOG.md).

## Download

Grab it from the [latest release](https://github.com/abdullpg/lantun/releases/latest).

| System | File | Install |
| --- | --- | --- |
| Windows 10/11 | `LantunSetup_*.exe` | run it, our own installer |
| macOS 15+ (Apple Silicon) | `.dmg` | drag to Applications, then `xattr -dr com.apple.quarantine /Applications/Lantun.app` |

- `LantunSetup` installs just for you with no admin needed (or for everyone on the PC, then Windows asks for your OK), and updates an older install in place. Installed from the old `.msi`? Remove it in Windows first, then run `LantunSetup`.
- The installers aren't signed by a paid certificate, so Windows and macOS will warn you.
- Built and tried on Windows 11. macOS builds haven't been tried since the code got reorganised.
- Linux releases are **on pause**: Windows and macOS first until both are solid. Older Linux packages are still on earlier releases.
- Auto-update is Windows only. On macOS you install new versions by hand.

## System requirements

| System | Minimum RAM | Comfy RAM | Also |
| --- | --- | --- | --- |
| Windows 10/11 (64-bit) | 4 GB | 8 GB | WebView2 (already in Windows 11) |
| macOS 15+ (Apple Silicon) | 8 GB | 8 GB | |

On one Windows 11 PC it used roughly 650 MB to 1 GB of memory (two readings, December 2026). macOS hasn't been measured, so that row is a guess. The app takes about 300 MB of disk, not counting downloads and the song cache.

Older machine? Turn off **Rain on the glass** and pick **Light** for kinetic lyrics. Those two eat the most GPU.

## The look

### Player

Big cover, lyrics running along, queue, lyrics and comments right next to it. Hover the progress bar to read what is sung at that moment; the chorus, or the most replayed part, is drawn in its own colour.

![Player with the queue](assets/docs/lantun-player.png)

### Rain on the glass

Settings > Player view > **Rain on the glass**. A rainy street behind fogged glass (or your cover, or your own photo). Drops hit the cover, the buttons and the lyric letters, and splash on the word being sung. Wipe the fog or doodle on it with your mouse. Raise the water until the street floods, then drain it. Intensity, resolution (720p to 4K), 30/60 fps, rain sound, lightning and time-of-day colour are all adjustable. It uses the GPU non-stop; "Auto resolution" drops it when frames stutter.

Want something calmer? Ridges, Halftone, Record groove and Sand plate.

### Theater mode and kinetic lyrics

Hit `T`.

![Theater mode with synced lyrics](assets/docs/lantun-theater.png)

The text button at the top right turns on **kinetic lyrics**: words move with the song, in 30 styles, including retro (typewriter, cassette, record sleeve, real TV), wide lens, typed, waves, flowers, film, phone screens, handwriting and **brat** (one flat colour that changes every line, led by the green and the white). Leave it on **Automatic** and the lyrics pick the style.

![Six kinetic lyric styles](assets/docs/lantun-kinetik.png)

*Song, lyrics and cover in that picture are made up.*

- **Every style brings its own background** and fills the screen. The panel shows a preview of each one. Theater's rain and scenes are for theater without kinetic lyrics, and for wallpaper mode.
- **Translation** sits small underneath in handwriting. Through **Groq** it also gets the title, artist, album and album description, and is told not to invent anything.
- **Emoji reactions** pop into a corner on some words and long breaks. Can be turned off.
- A style sticks around for 3 to 6 lines, and the camera eases in once a line has been sung.
- Three levels: Light, Standard, Full. **F1** hides every control without moving a thing.
- **Wallpaper mode** gives you a local address for Wallpaper Engine or Lively, same theme, backdrop and clock as theater. Lantun has to stay running.

All of it lives in Settings > **Theater & wallpaper**.

### Search

`Ctrl+K` opens search on top of whatever page you're on, recent searches included.

![Search](assets/docs/lantun-search.png)

### Settings

Grouped, with a search box. The window background can wear all the colours of the current cover, or just one soft light, and drifts slowly while music plays.

![Settings](assets/docs/lantun-settings.png)

## Equalizer and effects

The **Audio** page gives you three ways to tune it.

**Simple:** pick a preset, or just turn Bass, Treble and Balance.

![Equalizer, Simple view](assets/docs/lantun-audio-simple.png)

**Sliders:** one fader per band with live levels behind, plus input, output, loudness and true peak meters.

![Equalizer, Sliders view](assets/docs/lantun-audio.png)

- 10, 15 or 31 bands, or parametric, with **Mute, Solo and Bypass** per band. **Curve** view draws the result
- Save, rename, duplicate, import and export presets. Headphone presets from AutoEq
- Stackable effects: 2–8 band multiband compressor and clipper, limiter, room reverb and more
- **Full boost** lifts the safety limiter for harder EQ and bass. Loud parts may crackle

## Plugins

For the things the app doesn't do itself. The official ones right now skip sped up, slowed and nightcore versions, copy lyrics, and look up chords or a song's meaning. Open **Ctrl+K → Plugin** (or the **⋯** menu, or Settings).

Plugins run sandboxed (WebAssembly), must be signed by their author, and only do what you say yes to. They can never run a program. Anything that wants internet, files or links takes a three-step approval, and you can read what's inside first. A signature proves who made it, not that they mean well, so install from people you trust.

Want to make one? [abdullpg/lantun-plugins](https://github.com/abdullpg/lantun-plugins/blob/main/README.en.md) scaffolds it in one command. Ready-made builds are in [abdullpg/data](https://github.com/abdullpg/data/tree/main/@lantun), and the app side is in [docs/PLUGINS.md](docs/PLUGINS.md).

## Mini player and island

A small window you can park anywhere, opened from the title bar. Click the cover to jump back.

<img src="assets/docs/lantun-mini.png" alt="Mini player with the queue" width="600">

Minimize Lantun, close it to the tray or click away, and a little **island** drops from the top of the screen (turn that off in Settings > Island). You can also dock it yourself: `…` > **Show as island**. The mouse wheel over it changes volume.

Closed, the song position is a ring around the cover. Hover for controls, a draggable water line, and a panel with **search**, **library**, **queue** and **lyric sources**, without opening the main window. Drop or paste a link on it: YouTube and Spotify open right away, anything else asks first. After 10 idle seconds, or (on Windows) while another app is full screen, it tucks into a thin rainbow line.

![The island's search panel](assets/docs/lantun-island.png)

There's a compact size too:

<img src="assets/docs/lantun-mini-compact.png" alt="Compact mini player" width="360">

## Shortcuts

On macOS, swap `Ctrl` for `⌘`.

| Keys | Does |
| --- | --- |
| `Space` | Play or pause |
| `←` `→` | Back or forward 10 seconds |
| `↑` `↓` | Volume |
| `Ctrl+D` / `Ctrl+F` | Previous / next song |
| `Ctrl+S` / `Ctrl+R` | Shuffle / repeat |
| `Ctrl+L` | Like |
| `Ctrl+M` (macOS `⌘⇧M`) | Mute |
| `Ctrl+K` | Search |
| `Ctrl+E` | Open the player |
| `F` | Full screen (in theater: full video) |
| `T` | Theater mode |
| `F1` | In theater: hide all controls |
| `Ctrl+H` (macOS `⌘/`) | All shortcuts |
| `Ctrl+Alt+Shift+P` | Turn off all plugins |
| `Ctrl+Q` | Quit |

## More stuff

From Limusic:

- Plays straight from YouTube Music through libmpv, gapless, with volume normalisation
- Synced lyrics from several sources (the best one is measured and kept for offline), translation, floating lyrics, on-device karaoke
- Downloads and offline mode; played songs are cached automatically, and "Save all for offline" grabs a playlist with covers and lyrics
- Multiple accounts, playlists, history, Listen Together, Last.fm, ListenBrainz, Discord Rich Presence

Limusic Lyrics, Listen Together and the Android app belong to the Limusic project.

What Lantun does differently:

- Own name, logo, look and data folder
- Themes: Lantun, Dusk, Ocean, Coffee, Glitter, Dew, AMOLED, Mono and Material You, with iOS-ish motion you can switch off
- Floating three-line lyrics with a cover glow and click-through mode; living covers; deeper Stats and Recap
- Artist pages show your plays and favourites; Home suggests what you usually play at this hour
- Swipe a song row to queue or like it; right-click a lyric line to save it
- The player visualizer is gone; the analyzer on the Audio page stays

## Build it yourself

Windows, with Rust, Node.js, pnpm, `cargo install tauri-cli` and the Visual Studio C++ Build Tools:

```powershell
scripts\windows\setup.ps1   # once: checks tools, fetches libmpv and the Visual C++ runtime
scripts\windows\build.ps1   # installers in target\release\bundle
scripts\windows\check.ps1   # formatting, UI types and all tests
```

macOS and Linux scripts are in [scripts/README.md](scripts/README.md), more in [docs/BUILD-PLATFORMS.md](docs/BUILD-PLATFORMS.md). Code map: [docs/STRUCTURE.md](docs/STRUCTURE.md) (Indonesian). Want to contribute? [CONTRIBUTING.md](CONTRIBUTING.md).

## License

GPL-3.0-or-later, same as Limusic. See [LICENSE](LICENSE) and [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
