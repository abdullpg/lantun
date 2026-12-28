# <img src="src-tauri/icons/64x64.png" alt="" width="40" align="center"> Lantun

[Bahasa Indonesia](README.md)

A desktop YouTube Music client for Linux, Windows and macOS, with its own equalizer and effects rack.

Lantun is a personal fork of [Limusic](https://github.com/SimoHypers/limusic) by SimoHypers and its
contributors, and almost all of the engine and features come from there. Lantun is not affiliated
with or endorsed by Google, YouTube or the Limusic project.

![Home](assets/docs/lantun-home.png)

> The screenshots are Lantun 1.2.1's interface rendered in a browser with **sample data**: the songs,
> artists, covers and meter readings are made up.

## Download

Get it from the [latest release](https://github.com/abdullpg/lantun/releases/latest).

| System | File | Install |
| --- | --- | --- |
| Ubuntu 24.04+, Debian 13+ | `.deb` | `sudo apt install ./Lantun_*.deb` |
| Fedora 44+ | `.rpm` | `sudo dnf install ./Lantun-*.rpm` |
| Other Linux (glibc 2.39+) | `.AppImage` | `chmod +x Lantun_*.AppImage && ./Lantun_*.AppImage` |
| Windows 10/11 | `-setup.exe` or `.msi` | run the installer |
| macOS 15+ (Apple Silicon) | `.dmg` | then `xattr -dr com.apple.quarantine /Applications/Lantun.app` |

- The installers are not signed, so Windows and macOS show a warning.
- 2.3 is built and tried on Windows 11. Linux and macOS have not been tested since the code was
  reorganised.
- On Linux the `.deb` and `.rpm` replace the `limusic` package. Settings, library and sign-in stay.
- Automatic updates are off; new versions are installed by hand.

## System requirements

| System | Minimum RAM | Recommended | Also |
| --- | --- | --- | --- |
| Windows 10/11 (64-bit) | 4 GB | 8 GB | WebView2 (already part of Windows 11) |
| Linux (glibc 2.39+) | 4 GB | 8 GB | WebKitGTK 4.1 and libmpv 2 |
| macOS 15+ (Apple Silicon) | 8 GB | 8 GB | |

On one Windows 11 computer Lantun used roughly 650 MB to 1 GB of memory (two readings, 26 and 27
December 2026). Linux and macOS have not been measured, so their figures are estimates. The app takes
about 300 MB of disk, not counting downloads and the song cache.

On a modest computer, turn off **Rain on the glass** and pick the **Light** level for kinetic lyrics.
Those two use the GPU the most.

## What it does

**Player.** A large cover with running lyrics, next to the queue, lyrics and comments. Behind it, if
you like, a rainy street behind fogged glass, or one of several quieter moving backgrounds.

**Theater mode and kinetic lyrics** (`T`). The text button at the top right animates the lyrics word
by word, in 22 styles, among them retro (a real typewriter, cassette, record sleeve and TV), wide
lens, typed, waves, flowers, film, phone screens, handwriting and **brat** (one flat field of colour
that changes with every line, led by the green and the white), or picked for each section on
Automatic, going by what the lyrics say.

![Six kinetic lyric styles over the rain backdrop](assets/docs/lantun-kinetik.png)

*The song, lyrics and cover in the picture are made up for it.*

The lyrics stand on whatever backdrop the theater already has (turn on the styles' own backgrounds if
you prefer), the translation is written small below in handwriting,
and the camera closes in once a line has been read. A style stays for three to six lines, and now and
then a 3D emoji with a short word pops into a corner (you can switch that off). Translation through Groq is also given the title,
artist, album and album description, and told to invent nothing. Three detail levels: Light, Standard
and Full. **F1** hides every control without moving anything. **Wallpaper mode** gives a local address
to open in Wallpaper Engine or Lively, with the same theme, backdrop and clock as theater mode;
Lantun has to keep running. All of it is under Settings > **Theater & wallpaper**.

**Mini island.** Away from the app, a small island drops from the top of the screen. Closed, the song's
position is a ring round the cover. Rest the pointer on it for controls, a water line you can drag, and a
panel with search (like Ctrl+K), library, queue and lyric sources, which stays open until you click
elsewhere. Drop or paste a link on it: YouTube and Spotify open straight away, anything else asks first.
Settings > **Island** sets its size (normal, small or a thin line), position, how it opens and whether it
peeks on a new song.

Left alone for 10 seconds, or (on Windows) while another program is full screen, the island tucks into a thin rainbow line at the top edge, where the island stands. Hover or click the line to bring it back.

![The island's search and library panel](assets/docs/lantun-island.png)

**Equalizer and effects.** The **Audio** page has a simple view, a slider view with meters, and a
curve. 10, 15 or 31 bands or parametric, presets you can import and export, headphone presets from
AutoEq, and a rack with multiband compression, limiting, room reverb and more.

**Mini player.** A small window you can put anywhere. By default it also drops in as an island at the
top of the screen when the main window is minimized, closed to the tray or out of focus. From its `…` menu, **Show as island** docks it
at the top of the screen as a small pill that opens under the pointer; the mouse wheel over it changes
the volume.

**Plugins** (`Ctrl+K` → Plugin). For what the app does not do itself. The official ones skip sped up,
slowed and nightcore versions, copy the lyrics, and search for chords or a song's meaning. A plugin
runs sandboxed (WebAssembly), must be signed by its author and only does what you agree to. Write your
own with [lantun-plugins](https://github.com/abdullpg/lantun-plugins/blob/main/README.en.md); builds
are in [abdullpg/data](https://github.com/abdullpg/data/tree/main/@lantun).

**From Limusic:** gapless playback through libmpv with volume normalisation, synced lyrics from
several sources with translation and karaoke, downloads and offline mode, multiple accounts, Listen
Together, Last.fm, ListenBrainz and Discord.

## Shortcuts

On macOS use `⌘` for `Ctrl`.

| Keys | Action |
| --- | --- |
| `Space` | Play or pause |
| `←` `→` | Back or forward 10 seconds |
| `↑` `↓` | Volume |
| `Ctrl+D` / `Ctrl+F` | Previous / next song |
| `Ctrl+S` / `Ctrl+R` | Shuffle / repeat |
| `Ctrl+K` | Search |
| `Ctrl+E` | Open the player |
| `T` / `F` | Theater mode / full screen |
| `Ctrl+H` (macOS `⌘/`) | All shortcuts |
| `Ctrl+Alt+Shift+P` | Turn off all plugins |

## Building

Windows, with Rust, Node.js, pnpm, `cargo install tauri-cli` and the Visual Studio C++ Build Tools:

```powershell
scripts\windows\setup.ps1   # once: checks the tools, fetches libmpv and the Visual C++ runtime
scripts\windows\build.ps1   # .exe and .msi installers in target\release\bundle
scripts\windows\check.ps1   # formatting, UI types and all tests
```

Linux and macOS scripts are in [scripts/README.md](scripts/README.md), more in
[docs/BUILD-PLATFORMS.md](docs/BUILD-PLATFORMS.md). A map of the code is in
[docs/STRUCTURE.md](docs/STRUCTURE.md) (Indonesian), and rules for contributing in
[CONTRIBUTING.md](CONTRIBUTING.md).

## License

GPL-3.0-or-later, like Limusic. See [LICENSE](LICENSE) and
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
