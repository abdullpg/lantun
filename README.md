# Lantun

Klien desktop YouTube Music, fork pribadi dari [Limusic](https://github.com/SimoHypers/limusic) (GPL-3.0).

- Unduh: halaman **Releases** repo ini. Linux (Ubuntu 24.04+/Debian 13+): `sudo apt install ./Lantun_*.deb`
- Perubahan: [CHANGELOG.md](CHANGELOG.md)
- Rilis: naikkan versi di `Cargo.toml` dan `src-tauri/tauri.conf.json`, lalu push tag `lantun-v<versi>`
- Update dalam aplikasi dimatikan; pasang versi baru secara manual

Di bawah ini README asli Limusic, dipertahankan agar mudah digabung dengan upstream.

---

<div align="center">

<img src="./assets/docs/limusic-github-image.png" alt="Limusic Banner" width="100%">

# Limusic

**A native desktop YouTube Music client. Rust + Tauri, ad-free, no Electron.**

<p align="center">
  <a href="https://github.com/SimoHypers/limusic/releases/latest"><img alt="GitHub Downloads" src="https://img.shields.io/github/downloads/SimoHypers/limusic/total?style=for-the-badge&label=DOWNLOADS&color=a4c400"></a>
  <a href="https://github.com/SimoHypers/limusic/releases/latest"><img alt="GitHub Release" src="https://img.shields.io/github/v/release/SimoHypers/limusic?display_name=release&style=for-the-badge&color=a10935"></a>
  <img alt="License" src="https://img.shields.io/github/license/SimoHypers/limusic?style=for-the-badge&color=1881cc">
  <a href="https://hosted.weblate.org/engage/limusic/"><img alt="Translation status" src="https://img.shields.io/weblate/progress/limusic?server=https%3A%2F%2Fhosted.weblate.org&style=for-the-badge&label=TRANSLATED&color=6a3fb5"></a>
  <a href="https://limusic.app"><img alt="Website" src="https://img.shields.io/badge/WEBSITE-limusic-e5486e?style=for-the-badge"></a>
  <a href="https://discord.gg/jWWydPV3FF"><img alt="Discord" src="https://img.shields.io/badge/DISCORD-join-5865F2?style=for-the-badge&logo=discord&logoColor=white"></a>
  <a href="https://ko-fi.com/simohypers"><img alt="Support on Ko-fi" src="https://img.shields.io/badge/KO--FI-support-ff5e5b?style=for-the-badge&logo=kofi&logoColor=white"></a>
  <br>
  <img alt="Linux" src="https://img.shields.io/badge/Linux-FCC624?style=for-the-badge&logo=linux&logoColor=black">
  <img alt="Windows" src="https://img.shields.io/badge/Windows-0078D6?style=for-the-badge&logoColor=white">
  <img alt="macOS" src="https://img.shields.io/badge/macOS-000000?style=for-the-badge&logo=apple&logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri_2-24C8D8?style=for-the-badge&logo=tauri&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white">
</p>

**Limusic** talks directly to YouTube's internal API and plays audio through libmpv: no bundled
browser runtime, no backend server, no ads in the audio. It started as a desktop rebuild of the
playback engine behind [Metrolist](https://github.com/mostafaalagamy/Metrolist), an Android
YouTube Music client, and grew from there.

</div>

---

## Community

Help, ideas, bug hunting and the first word on new versions and betas all happen on the Limusic
Discord.

<a href="https://discord.gg/jWWydPV3FF"><img alt="Join the Discord" src="https://img.shields.io/badge/Join_the_Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white" height="40"></a>

---

## Features

<table>
<tr>
<td width="50%" valign="top">

**Listening**

- Ad-free, straight from YouTube's API
- Gapless, with loudness normalization
- Radio and automix keep the queue going
- Music videos, live radio and podcasts
- Tempo, pitch and reverb, with presets
- Your own local files too
- Download a track for offline playback, and an Offline Mode that never touches the network
- Pages open from a saved copy within seconds when the network is down
- Every track that starts playing is cached automatically (skipped ones too), so a replay never re-fetches it
- A sleep timer, fading out before it pauses

</td>
<td width="50%" valign="top">

**Lyrics**

- Synced, word by word where the source has it
- Duets, background vocals, and a translation under each line, in the direction you set
- Translate with Google (no key) or your own Groq Console Cloud key, which reads the song in context
- Eleven sources, in the order you choose
- [Limusic Lyrics](https://limusic.app/lyrics/): sync a song yourself in the editor
- Karaoke takes the vocals out, on your computer
- Search songs by their lyrics, and a floating lyrics window

</td>
</tr>
<tr>
<td valign="top">

**Your library**

- Sign in, with several accounts at once
- Playlists, likes, saved albums and artists, uploads
- Create, edit and reorder playlists
- History in YouTube Music's own day buckets
- Listening stats, counted on your device
- Search that previews as you type

</td>
<td valign="top">

**Together**

- Listen Together rooms with friends
- Link [Limusic for Android](https://github.com/SimoHypers/limusic-android) and move the music between them
- Last.fm and ListenBrainz scrobbling
- Discord Rich Presence

</td>
</tr>
<tr>
<td valign="top">

**On your desktop**

- Mini player and fullscreen theater mode (`F1` hides the UI for full-screen lyrics)
- A spectrum analyzer from the real audio: bars or a visualizer
- Tray icon, optional start on login
- Media keys and now playing on every OS
- `Ctrl+K` to search, `Ctrl+H` for every shortcut
- Self-updating builds

</td>
<td valign="top">

**Make it yours**

- Accent palettes, custom colors and fonts
- Adaptive colors from the playing cover
- Material You, or your wallpaper's colors through Matugen, wallust or pywal
- A custom app icon
- Twenty-six languages, more on [Weblate](https://hosted.weblate.org/projects/limusic/)

</td>
</tr>
</table>

---

## Screenshots

<table>
  <tr>
    <td><img src="website/src/assets/screen-playlist.webp" alt="A playlist in Limusic"></td>
    <td><img src="website/src/assets/screen-lyrics.webp" alt="Word-by-word synced lyrics"></td>
  </tr>
  <tr>
    <td><img src="website/src/assets/screen-album.webp" alt="An album page, colors adapted to the cover"></td>
    <td><img src="website/src/assets/screen-video.webp" alt="A music video playing with lyrics alongside"></td>
  </tr>
</table>

---

<h2 align="center">Download & Install</h2>

<p align="center">
  <a href="https://github.com/SimoHypers/limusic/releases/latest">
    <img src="https://img.shields.io/badge/GitHub_Releases-100000?style=for-the-badge&logo=github&logoColor=white" height="40">
  </a>
</p>

| Platform | File | Notes |
|---|---|---|
| Windows | `-setup.exe` | Self-updating |
| Windows | `.msi` | Plain installer, no auto-update |
| Linux | `.AppImage` | Self-updating, libmpv bundled. Needs glibc 2.39+ (Ubuntu 24.04+, Debian 13+, Fedora 40+) |
| Linux (Ubuntu/Debian) | `.deb` | No self-update. Needs Ubuntu 24.04+ / Debian 13+; apt pulls libmpv and webkit2gtk in for you |
| Linux (Fedora/RHEL) | `.rpm` | Needs `mpv-libs` installed (`sudo dnf install mpv-libs`). No updates, redownload each release |
| macOS 15+ (Apple Silicon) | `.dmg` | Self-updating. Unsigned, so the first launch needs `xattr -dr com.apple.quarantine /Applications/limusic.app` |
| macOS (Intel) | none | Build from source, see [docs/BUILD-PLATFORMS.md](docs/BUILD-PLATFORMS.md) |

Community-maintained repositories, packaged and updated by their maintainers rather than by this project:

| Platform | Source | Notes |
|---|---|---|
| Linux (Arch) | [AUR](https://aur.archlinux.org/packages/limusic-bin) | `yay -S limusic-bin`, or `yay -S limusic-bin-prerelease` for release candidates. Maintained by [@xiryuudev](https://github.com/xiryuudev), updates through pacman |
| Linux (Fedora COPR) | [COPR](https://copr.fedorainfracloud.org/coprs/oguzkarayemis/limusic/) | `sudo dnf copr enable oguzkarayemis/limusic` then `sudo dnf install limusic`. Maintained by [@oguzkarayemis](https://github.com/oguzkarayemis), updates through dnf |
| Linux (openSUSE Tumbleweed) | [OBS](https://build.opensuse.org/package/show/home:itachi_re/limusic) | `sudo zypper ar -p 100 https://download.opensuse.org/repositories/home:/itachi_re/openSUSE_Tumbleweed/home:itachi_re.repo` then `sudo zypper install limusic`. Maintained by [@itachi-re](https://github.com/itachi-re), updates through zypper. The repo carries the maintainer's other packages too, so `-p 100` keeps it below the distro repos |

---

## Scrobbling & Discord

Last.fm lives in the title bar, next to the window controls, and ListenBrainz connects from
Settings ▸ Scrobbling. Both get the same cleaned-up track (the tab's preview shows what each
play counts as).

- **Last.fm**: click the Last.fm mark, approve Limusic in the browser tab that
  opens, and you're connected for good. Tracks scrobble at the halfway point (or
  four minutes, whichever comes first), which is Last.fm's own rule. Click again
  to see the account or disconnect.
- **ListenBrainz**: open the Scrobbling settings, paste the user token from
  [listenbrainz.org/settings](https://listenbrainz.org/settings/) and connect.
  Plays submit as `playing_now` on start and one `single` listen at the same
  halfway-or-four-minutes point. A new MetaBrainz account has to verify its email first, or
  ListenBrainz turns every listen away (the Scrobbling tab says so).
- **Discord**: click the Discord mark to toggle Rich Presence. Green dot means
  it's live. The card shows the track, artist, album art, and a progress bar, and
  it disappears when you pause.

Last.fm needs your own API credentials, and they are not in the repo. Get a key at
[last.fm/api/account/create](https://www.last.fm/api/account/create). Limusic looks for the
pair in three places and takes the first that has both:

1. `LIMUSIC_LASTFM_API_KEY` and `LIMUSIC_LASTFM_API_SECRET` in the environment.
2. A `lastfm.keys` file in the app's config directory, holding the same two names, one per
   line. That is `~/.config/com.limusic.desktop/lastfm.keys` on Linux,
   `~/Library/Application Support/com.limusic.desktop/lastfm.keys` on macOS, and
   `%APPDATA%\com.limusic.desktop\lastfm.keys` on Windows.
3. `src-tauri/lastfm.keys` at build time, which is how official release builds carry them.

Building from source? Either write the file in `src-tauri/` before building, and the values
are compiled in, or skip the rebuild by putting the same file in the config directory
afterwards. Without any of them everything else still builds and runs, and the Last.fm
button says where it looked for the file. The values are read at startup, so a file added while
the app is open is picked up on the next launch. Distribution packages should ship the
generic binary and let each user supply the file or the variables.

---

## Lyrics

Open the panel with the microphone button in the player bar, next to the queue
button. It takes the same side of the window as the queue, so opening one closes
the other.

Eleven sources are asked in order: [Limusic Lyrics](https://limusic.app/lyrics/), Unison,
LyricsPlus, [Lrc.Red](https://lrc.red), [LRCLIB](https://lrclib.net), YouTube Music's own lyrics,
then Netease, QQ Music, Kugou, [Genius](https://genius.com) and
[lyrics.ovh](https://lyricsovh.docs.apiary.io) (the last two, plain text only, as a
final fallback). Synced lyrics from any of them beat plain text from one
higher up, and plain text is the fallback when nobody has a synced version.
Matching is keyed on the track's exact length, because popular songs exist as
several cuts and the wrong one drifts a few seconds out — and when two
sources answer close together, the one that actually fits the track's length
is picked over whichever happened to answer first. A search hit also has to match
by title, and a lyric whose lines run past the end of the track is only used when
nothing else answers. Results are cached
locally, so replaying a track is instant.

The first four have per-word timings, and Kugou does for the songs it holds a KRC
file for, which is what lets a line highlight word
by word as it's sung. Reorder the sources or switch any of them off in
**Settings ▸ Playback ▸ Lyrics sources**, and turn on **Prefer word-by-word
lyrics** there to have word timings win over line timings from a source above.
To pick another source for one song, click the source name under the lyrics.
Netease additionally supplies translations, shown under each line where it has
them.

### Translation

Switch it on in **Settings ▸ Playback**. Each line gets its translation
underneath. By default Indonesian lyrics are translated into English and
everything else into Indonesian; both directions can be changed or switched off,
and a lyric already in its destination language is left alone. Google needs no
key and receives only the lyric text. Groq Console Cloud (not xAI's Grok) uses
your own API key, kept encrypted, and receives the lyric with the song's title,
artist and album. The language of a lyric is guessed from common words, so a very
short or slang-heavy one can be guessed wrong.

Note that YouTube Music's lyrics are licensed per region and are missing
entirely in some countries. Where that's the case, the other sources do all the
work.

### Limusic Lyrics and the lyric editor

[Limusic Lyrics](https://limusic.app/lyrics/) is the project's own lyrics service, filed by video, so a lyric
is timed to the exact upload you're playing. It is filled by the people who use
the app.

To add a song, click the source name under its lyrics and pick **Sync these
lyrics**, or use **Settings ▸ Contributing ▸ Open the lyric editor**. Start from
the lyrics another source already found, paste the text (pasted LRC or TTML
keeps its timings), or open a TTML or LRC file. Then the song plays one line at
a time, on a loop and slowed down if you like, and you tap a key as each word
starts. Duets get a singer per line, each singer can be given a name that shows
above their part, and background vocals can be marked word by word. A preview
shows the result at full speed before you send it.

No account is needed: your first lyric makes an anonymous one. Link Discord or
GitHub in **Settings ▸ Contributing** to put your name on your lyrics. Depending
on the account, a lyric goes live at once or after a reviewer approves it.
Everyone can vote on a lyric or report it from the source picker, and the
lyrics credit their authors under the last line. Contributors earn points on
the [leaderboard](https://limusic.app/lyrics/).

---

## Karaoke

Karaoke takes the vocals out of a song right on your computer, using AI models
from [Ultimate Vocal Remover](https://github.com/Anjok07/ultimatevocalremovergui).
Nothing is uploaded. It is still marked experimental while it's being tuned.

Turn it on with the switch under the lyrics. The first time, Limusic asks
before downloading a model (Light, Balanced or Best, swappable later in
**Settings ▸ Playback ▸ Karaoke**) and the runtime that runs it. After that the
playing song and the next two are prepared in the background, and the vocals
drop out the moment a song is ready, right where you are in it. Prepared songs
are kept on disk up to a size you choose, so they play straight away next time.

Light and Balanced keep up with playback on a processor; Best is meant for a
graphics card. The **Processor** setting picks one: on Windows Auto uses the
graphics card through DirectML, on Linux it's an opt-in through Vulkan (Intel,
AMD and NVIDIA), and on Apple Silicon an opt-in through CoreML. Songs over 15
minutes keep their vocals, and karaoke is off while a proxy is set.

---

## Offline & Downloads

Download a song from its ⋯ menu to play it with no network at all. Downloads
queue one at a time in **Settings ▸ Data & storage**, where you can watch the
progress, cancel one, or remove a finished file. A download is pulled at full
speed in the same bounded-range chunks the player itself streams with — not
the throttled rate a plain download would get from YouTube.

Once a track is downloaded it plays straight from disk, before anything is
asked of YouTube. **Offline Mode**, in that same settings page, goes further:
with it on, only downloaded and local tracks play at all, and nothing else is
even attempted — and a small badge on the player bar says so, so a track that
refuses to play reads as the setting working, not as a bug.

A track that isn't downloaded still doesn't mean a replay costs data: as soon
as it starts playing, skipped or not, its audio is cached automatically. That
first play fetches the audio a second time in the background, so it uses about
twice the data of streaming alone. A replay — including right after Offline Mode or a
lost connection — plays from that cache with no network at all. It's capped
(1 GB by default, adjustable in **Settings ▸ Data & storage**, which also
shows how much of it is in use) and least-recently-played tracks are the
first to go once it's full; "Clear caches" wipes it outright. Clicking
Download on a track already in this cache just moves the file into Downloads
instead of fetching it again.

Both a real download and this automatic cache always keep the best audio
YouTube offers for the track — Opus over AAC where both exist — regardless
of whatever lower streaming quality you've picked to save data while
listening. **Library ▸ Songs** has a small toggle next to its search box to
show only what's downloaded or local, for checking what's actually safe to
play with no signal before you lose it.

Downloads also show up in **Library ▸ Downloads**, not just Settings, with
the same delete/cancel controls and a toast confirming what happened — and a
small dot on a track's cover marks it as downloaded wherever it's listed.

---

## Listen Together

Synced listening with friends. Everyone streams their own audio from YouTube;
the room only relays play/pause, seeks, track changes and the queue. Rooms have
join codes and the host approves every join and every track suggestion.

Rooms run on the project's server by default. To host your own relay:

```bash
cargo run -p sync-server        # plain WebSocket on 0.0.0.0:8080
```

Front it with something that terminates TLS (Tailscale Funnel, Cloudflare
Tunnel), then paste the `wss://` URL into the Listen Together panel in the app.

---

## Translations

Limusic is translated on [Weblate](https://hosted.weblate.org/engage/limusic/),
who host it free for libre projects.

<a href="https://hosted.weblate.org/engage/limusic/">
  <img src="https://hosted.weblate.org/widget/limusic/ui/multi-auto.svg" alt="Translation status">
</a>

Twenty-six languages ship in the app today, and the badge above shows everything
else in flight.

**Translate on Weblate, not in a pull request.** Weblate keeps its own copy of
the catalogs, so a hand-edited `fr.json` merged here puts the two out of sync
and the next batch of real translations arrives as a merge conflict. Weblate
also shows you the English original beside each string, flags translations that
went stale when the English changed, checks that placeholders like `{count}`
survived, and opens the pull request for you. Anything untranslated falls back
to English in the app, so partial work is safe to submit.

`en.json` is the exception: it changes by hand, in whichever pull request
changes the UI. Switching a finished language on in the picker takes a small
code change too, see [CONTRIBUTING.md](CONTRIBUTING.md#translations).

---

## Building from Source

Fedora:

```bash
sudo dnf install mpv-libs mpv-libs-devel webkit2gtk4.1-devel \
  gcc gcc-c++ make openssl-devel librsvg2-devel
cd ui && pnpm install && cd ..
cargo tauri build
```

Windows and macOS instructions live in [docs/BUILD-PLATFORMS.md](docs/BUILD-PLATFORMS.md).

---

## How It Works, Briefly

- A pure Rust crate speaks YouTube's InnerTube API, impersonating several
  official client identities and falling back between them when one fails.
- YouTube's stream URLs are protected by obfuscated JavaScript (the signature
  cipher and the `n` parameter) and by BotGuard attestation. Limusic runs that
  JavaScript where it expects to run, in a real webview, hidden, and never lets
  any of it touch the UI process.
- Audio goes through libmpv: gapless transitions, an on-disk cache, and
  loudness normalization from YouTube's own metadata.
- The UI is a SvelteKit SPA that only ever talks to the Rust core. It never
  contacts YouTube itself.

---

## Star History

<a href="https://www.star-history.com/?repos=simohypers%2Flimusic&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=simohypers/limusic&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=simohypers/limusic&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=simohypers/limusic&type=date&legend=top-left" />
 </picture>
</a>

---

## Support

Limusic is free and stays free. If it earned a coffee,
[ko-fi.com/simohypers](https://ko-fi.com/simohypers) is where to leave one.

---

## Disclaimer

This project is not affiliated with, funded, authorized, endorsed by, or in
any way associated with YouTube, Google LLC, or any of their affiliates and
subsidiaries.

All trademarks, service marks, and intellectual property rights referenced in
this project belong to their respective owners.

---

## License

[GPL-3.0](LICENSE)

Karaoke uses the UVR-MDX-NET-Inst_HQ_3, UVR-MDX-NET-Inst_Main and UVR_MDXNET_3_9662 models from
[Ultimate Vocal Remover](https://github.com/Anjok07/ultimatevocalremovergui) by Anjok07 and aufr33 (MIT) and, on
Windows, ONNX Runtime and DirectML from Microsoft. See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
