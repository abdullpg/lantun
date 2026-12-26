# Offline downloads: how they work

## Where things live

Files: `<app-data-dir>/downloads/<videoId>.<ext>` (see `docs/SIGN-IN-SESSIONS.md` for the
per-OS app-data path). `<ext>` is a best-effort guess from the resolved itag (`m4a` or `webm`,
`download::content_ext`) — mpv plays by content, not by extension, so a wrong guess costs nothing
but tidiness.

Bookkeeping: the `downloads` table in the same `limusic.sqlite` as everything else
(`src-tauri/src/library/db/`). One row per videoId:

| Column | Contents |
|---|---|
| `video_id` | Primary key. |
| `title`, `artists`, `thumbnail`, `duration_secs` | Carried from the `SongItem` at enqueue time — `resolve` never fetches metadata, only a stream, so the Downloads page needs these to show something before the worker even starts. |
| `state` | `queued` \| `downloading` \| `done` \| `failed`. |
| `bytes_done`, `bytes_total` | `bytes_total` is `NULL` until the first chunk's response answers. |
| `file_path` | Set only once `state = 'done'`. |
| `error` | Set only on `failed`, the `Display` of whatever `download.rs`'s `DlError` was. |
| `queued_at` | Unix seconds; also the download order (oldest first). |

This table is the user's own data, not a cache: `AppState::clear_caches` ("Clear caches" in
Settings) never touches it, and it has no TTL. The only things that remove a row are the user
(Settings ▸ Data & storage, or the ⋯ menu's Remove download) and a download that gets cancelled
mid-transfer (which removes its own row rather than leaving a `failed` one behind).

## The download itself (`download.rs`)

A track resolves almost exactly like a play would — `AppState::resolve_for_keeping`, a thin
wrapper over the same `resolve_with_quality` the ordinary `resolve(video_id, is_upload,
duration_secs)` calls, the same cache, the same WEB_REMIX → VISIONOS → TVHTML5_SIMPLY → rustypipe
fallback chain, the same PoToken and cipher handling (`orchestrator.rs`). Downloading never
re-implements any of that.

The one difference: `resolve_for_keeping` always asks for `AudioQuality::High`, never whatever the
live "quality" setting (Settings ▸ Playback) is set to for ordinary streaming — Spotify's own split
between a lower streaming quality to save data while listening and a better one for a copy you're
keeping. `orchestrator::better` already prefers Opus over AAC at the same quality rank, so a High
resolve picks it whenever YouTube offers it for that track; nothing extra was needed for Opus
itself. This also means a forced-quality resolve skips `stream_url_cache` — see
`resolve_with_quality`'s own doc comment for why a cache keyed by videoId alone can't be allowed to
mix qualities.

What's different is what happens to the resolved stream. Instead of a loopback proxy feeding mpv,
the bytes are written to a `.part` file, fetched in the same bounded-range chunks
`audioproxy.rs` already uses to get full speed out of googlevideo (`CHUNK = 4 MiB`, the same
constant and the same reasoning): a plain streaming GET or an open-ended `Range: bytes=X-` is
throttled by googlevideo to roughly 2x realtime, where a bounded `bytes=X-Y` is served at full
speed. The first chunk's `Content-Range` response header gives the total size; later chunks are
clamped to it. The `.part` file is renamed into place only once every byte has arrived, so `state =
'done'` always means a complete file — a crash or a kill mid-download leaves the `.part` behind and
the row `downloading`, which `download::resume` (called once at startup) puts back in `queued` so
the worker picks it up again from where the `.part` left off.

One track downloads at a time. The `downloads` table is the whole queue (`next_queued_download`
reads the oldest `queued` row); a module-level flag (`WORKER_RUNNING`) just keeps a burst of
`enqueue` calls — clicking Download on ten songs at once, or queuing an album — from starting a
second worker loop, the same one-at-a-time shape as `orchestrator::claim_heal`.

Cancelling sets a per-download flag the chunk loop checks between chunks (`ACTIVE`, one slot: only
one track ever downloads at once). It is **not** instant — a cancel takes effect once the chunk in
flight finishes or the 20-second stall timeout fires, whichever comes first — unlike the karaoke
model downloader (`crates/karaoke/src/download.rs`), which wakes a stalled download immediately via
`tokio::select!` against a `Notify`. Worth the same treatment if a cancel click turning out to take
up to 20s on a slow connection becomes a real complaint.

## Playback (`AppState::resolve`)

`resolve` checks a finished download **before** the stream cache, exactly the way it already
checks for a local file (`local.rs`) before either: a download's `PlaybackData` is a bare file path
(`download::playback_data`), `itag` 0, `expires_in_seconds` effectively infinite, `stream_client:
"download"`. If the row says `done` but the file is gone (deleted by hand, outside the app), the
row is dropped and resolution falls through to streaming — the same self-healing `local.rs` does
for a local file that vanished since the last scan.

## Offline Mode

A plain setting (`offline_mode`, `Settings ▸ Data & storage`). `resolve` checks it immediately
after the local-file and downloaded-file checks and, if nothing matched, refuses with
`ResolveError::Offline` rather than ever calling `/player` — a local or downloaded track never
reaches that check, so Offline Mode doesn't block the things it exists to allow. `Offline` counts
as `affects_every_track()` (same bucket as `Unreachable`), so a queue walk doesn't skip past tracks
or delete rows because of it the way it would for a track YouTube actually refused.

## The automatic long-term cache (`playcache.rs`)

A download is something the user asked for; this is a courtesy copy the app keeps on its own, so a
track already played once doesn't cost the network again on a replay — including right after
Offline Mode or a dropped connection comes back. Same chunked fetch as a real download
(`download::download_one`, parameterized on the destination dir so both share it), written to
`<app-data-dir>/audio-longcache/` and tracked in the `audio_cache` table (`video_id`, `file_path`,
`bytes`, `last_played_at`).

**Trigger.** `AppState::keep_for_later` (from `emit_now_playing`) calls `playcache::remember` as
soon as a track starts playing, skipped or not, and fetches its lyrics too; a live broadcast has no
end to keep. The fetch is separate from playback, so a first play uses about twice the data of
streaming alone. A `.part` file is named by videoId and itag, so a resume never joins two different
streams.

**Reading it back.** `AppState::resolve` checks `audio_cache` right after the `downloads` table and
*before* the Offline Mode guard — a cache hit plays with no network at all, same as a download,
which is also why Offline Mode doesn't block it. A row whose file is gone (evicted since, or
deleted by hand) is dropped and resolution falls through to streaming, the same self-healing
`local.rs` and the `downloads` check above both already do.

**Eviction.** One at a time — `CACHING`, the same shape as `download.rs`'s `WORKER_RUNNING` — and
capped by `audio_cache_limit_mb` (Settings ▸ Data & storage, default 1024 = 1 GiB).
`Db::evict_audio_cache_lru` drops the least-recently-*played* rows (touched on every cache hit, not
just on write) until the total fits; lowering the limit in Settings re-runs this immediately
(`playcache::apply_new_limit`) rather than waiting for the next fetch. Only its own button in the
Storage tab wipes it (`playcache::clear`), after a second click; the streaming "Clear cache" button
and a quality change leave it alone.

**Promotion.** `download::enqueue` checks `audio_cache` before queuing anything: if the track is
already cached, the file is *renamed* into `downloads/` and the row marked `done` on the spot — no
second fetch. Explicitly downloading a track you've already played once should never cost the
network twice.

## Offline pages (`snapshot.rs`)

Home, the library grids, history, playlists, albums and artists keep their last good answer in the
`api_snapshot` table, keyed by account. YouTube is asked first; the copy is served only when that
fails, or without asking under Offline Mode. Only pages (and further pages) opened while online
have one, at most 600, and removing an account deletes its copies. Comments and suggestions have
none.

Playlists don't need visiting: `offline.rs` saves every library playlist, Liked and Library songs
in full (`full:<id>`), at launch and every 15 minutes while signed in and online, writes what
changed and drops the ones that left the library. Offline search (`search_offline`) matches only
songs whose audio is on this machine.

### Offline behaviour, 2026-12-06

With the network down but DNS hanging, a page used to reach its copy only after ~30 s (3 attempts of
~10 s). Now:

- `snapshot::reach` waits at most 6 s for YouTube when a copy exists, 2 s when the network is already
  known to be down (also for pages with no copy). The result goes through `http::note_network`, which
  sends a `network` event to the UI when the state changes; `network_reachable` records it too, so the
  UI's reconnect probe restores the state. The Titlebar shows an **Offline** pill; on return the
  library reloads and the YouTube page on screen is remounted (not the lyrics editor etc.).
  `search_all` and `search_suggestions` fail fast when the network is known down.
- A fetch that passes the limit is not dropped: it runs in its own task, and a successful late answer is
  written to the snapshot (same account key, only if the account did not change) and the `network`
  event fires again. One fetch per key, at most 3 running for pages with a copy; for 60 s after a late
  landing a revisit gets the copy at once (stops remount loops on a slow network). A late failure
  writes nothing.
- A copy served without network only holds playable songs: `Db::playable_ids` (finished downloads +
  audio cache). `snapshot::playable` filters song rows wherever they appear (album/playlist songs,
  Quick picks as `BrowseItem` kind song, an artist's top songs) and drops shelves left empty; the
  parent page stays even if its list is empty.
- Covers: `Db::local_covers` swaps a song's thumbnail for the local file (`<videoId>.jpg` in
  `downloads/` or `audio-longcache/`; downloads win). Everything else keeps its web URL and falls back
  to the placeholder. The audio cache asks for a small cover (`small_cover`: `=w300-h300` on
  lh3/ggpht, `mqdefault` on i.ytimg); explicit downloads are unchanged.
- `Db::snapshot_songs` reads song rows with SQLite `json_each`, so offline search no longer parses
  every snapshot in Rust.
- At the 600-snapshot limit, `home_more:` / `playlist_more:` keys (a unique token per visit) are pruned
  first, then the oldest.

Known limits: an album, artist or playlist never opened online has no local data; the header cover of
an offline album/playlist is still a placeholder; a late answer is suppressed for 60 s after landing,
so a page may show the older copy for up to that long.

## Playlist and album covers offline (`thumbcache.rs`)

A saved page lists web cover addresses, which show nothing offline. So when a page is stored online (`snapshot::serve_preferring`, and each playlist copy of `offline::refresh`), every cover on it except songs' own is queued: playlists, albums, artists, cards, the header, a YouTube mosaic like any other image.

- One worker fetches one at a time (`small_cover`, about 300px), 400 ms apart, only while the network is up; three failures in a row stop it, a failed address waits 10 minutes. It never blocks a page.
- Each is saved as `covers/web-<sha256 of the address>.jpg` (the covers directory the asset protocol already allows) and noted in `thumb_cache(url, path, bytes, used_at)`. Over 60 KB: skipped, nothing written. A cut-off file is never kept.
- A page served from its copy (`snapshot::playable`) swaps each address that has a file for its path. Others stay addresses, so the UI shows the stand-in tile: a cover never seen online has no copy.
- Pruned oldest-used first past 3000 files or 150 MB. "Clear caches" deletes every copy.

## Save everything for offline (Lantun 2.2.0)

Settings > Data. `commands::keep_all_offline` runs the playlist sync (`offline::sync`, with covers) and
`lyrics::keep_everything`: the background lyrics pass over every song the app knows, not only the
kept ones, which also looks again for timed lyrics where only untimed ones are stored. Songs' audio
is not fetched.

Rows mark a track the long-term cache holds with a dot (`commands::cached_ids`), refreshed on the
`downloads-changed` event, which `playcache` emits after each song it keeps.

## Not done yet

- **No priority by play count.** B3 in the original feature list asked for "most-listened downloads
  first"; the queue is plain FIFO by `queued_at`.
- **Cancel latency**, noted above.

## Lyrics from every source (Lantun 2.2.2)

A kept song also saves what each provider answered, in `lyrics_sources(video_id, provider, lyrics)`
(`NULL` lyrics: that source has none), so the source picker works with no network. It is filled by
`lyrics::keep_offline` for downloads and by the picker's own checks, not by ordinary playback. "Clear
cache" empties it.

## Pending watch history (Lantun)

A history ping that fails (no network, or YouTube refusing it) is kept in the `pending_history` table and retried once a minute.

- A queued play belongs to the account that played it and is only sent while that account is active.
- YouTube records it at the time it is **sent**, not the time it was heard: no way to send the original time is known.
- Turning Settings > Account > History off clears the queue. Entries expire after 7 days; the queue holds at most 500.
- Queued plays report no watch time. If a response is lost after YouTube accepted a ping, the play can be counted twice.
