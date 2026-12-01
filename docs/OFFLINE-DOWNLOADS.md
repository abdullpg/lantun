# Offline downloads: how they work

## Where things live

Files: `<app-data-dir>/downloads/<videoId>.<ext>` (see `docs/SIGN-IN-SESSIONS.md` for the
per-OS app-data path). `<ext>` is a best-effort guess from the resolved itag (`m4a` or `webm`,
`download::content_ext`) — mpv plays by content, not by extension, so a wrong guess costs nothing
but tidiness.

Bookkeeping: the `downloads` table in the same `limusic.sqlite` as everything else
(`src-tauri/src/db.rs`). One row per videoId:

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

A track resolves exactly like a play would: `AppState::resolve(video_id, is_upload, duration_secs)`,
the same cache, the same WEB_REMIX → VISIONOS → TVHTML5_SIMPLY → rustypipe fallback chain, the same
PoToken and cipher handling (`orchestrator.rs`). Downloading never re-implements any of that.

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

## Not done yet

- **No playlist/album "Download all" button.** The backend command (`download_tracks`, which just
  calls `download::enqueue` once per track in order) exists; nothing in the UI calls it yet.
- **No priority by play count.** B3 in the original feature list asked for "most-listened downloads
  first"; the queue is plain FIFO by `queued_at`.
- **Cancel latency**, noted above.
