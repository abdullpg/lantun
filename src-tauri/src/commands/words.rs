//! Lyrics: fetching, translating and the editor.

use super::*;

// --- lyrics ---------------------------------------------------------------------------------

/// Lyrics for a track (cached). The UI passes the metadata it already has from `now-playing`;
/// `duration` is mpv's length in seconds. `None` = no lyrics found anywhere. `source` asks one
/// provider alone, uncached: the source picker's preview.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // the UI's call, flat: `LyricsTrack` + source
pub async fn get_lyrics(
    state: St<'_>,
    video_id: String,
    title: String,
    artists: String,
    album: Option<String>,
    duration: Option<f64>,
    searched: Option<bool>,
    source: Option<String>,
) -> Result<Option<crate::lyrics::Lyrics>, String> {
    let searched = searched.unwrap_or(false);
    let req = crate::lyrics::LyricsRequest { video_id, title, artists, album, duration, searched };
    crate::lyrics::get_lyrics(state.inner(), req, source).await
}

/// YouTube's "most replayed" slices of a song, `(start_ms, length_ms, 0..=1)`, for the seek bar.
/// Empty for a file of one's own and for a video with too few views to have the graph.
#[tauri::command]
pub async fn most_replayed(
    state: St<'_>,
    video_id: String,
) -> Result<Vec<(u64, u64, f64)>, String> {
    let Some(web) = state.clients.get("WEB").filter(|_| video_id.len() == 11) else {
        return Ok(Vec::new());
    };
    state.it.most_replayed(web, &video_id).await.map_err(|e| e.to_string())
}

/// Translate whatever lines of this song's (already cached) lyrics don't already have a
/// translation, to the user's locale. A no-op, returning the lyrics unchanged, once every line
/// already has one — so the lyrics view can call this freely without worrying about re-asking
/// Google for a song it's already translated.
#[tauri::command]
pub async fn translate_lyrics(
    state: St<'_>,
    video_id: String,
    song: Option<crate::translate::SongInfo>,
) -> Result<crate::lyrics::Lyrics, String> {
    crate::translate::translate_cached_lyrics(state.inner(), &video_id, song)
        .await
        .map_err(|e| e.to_string())
}

/// Keep one provider's lyrics for this song (`source`), or hand it back to the provider order
/// (`None`). Returns what the song shows now.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // the UI's call, flat: `LyricsTrack` + source
pub async fn choose_lyrics_source(
    state: St<'_>,
    video_id: String,
    title: String,
    artists: String,
    album: Option<String>,
    duration: Option<f64>,
    searched: Option<bool>,
    source: Option<String>,
) -> Result<Option<crate::lyrics::Lyrics>, String> {
    let searched = searched.unwrap_or(false);
    let id = video_id.clone();
    let req = crate::lyrics::LyricsRequest { video_id, title, artists, album, duration, searched };
    let lyrics = crate::lyrics::choose_source(state.inner(), req, source).await;
    // The floating lyrics window shows the same song from its own copy, so tell it. Only it: the
    // view that picked already holds the answer.
    let _ = state.app.emit_to(crate::lyricswindow::LABEL, "lyrics-updated", &id);
    Ok(lyrics)
}

#[tauri::command]
pub async fn set_lyrics_offset(
    state: St<'_>,
    video_id: String,
    offset_ms: i64,
) -> Result<(), String> {
    crate::lyrics::set_offset(state.inner(), &video_id, offset_ms).await;
    // Only the floating lyrics window: main's lyrics view is the one nudging, and a refetch there
    // would land mid-nudge (the offset is saved after a debounce). A no-op when it isn't open.
    let _ = state.app.emit_to(crate::lyricswindow::LABEL, "lyrics-updated", &video_id);
    Ok(())
}

/// Why the lyrics a song shows are good or poor ones, for the source picker.
#[tauri::command]
pub async fn lyrics_facts(
    state: St<'_>,
    video_id: String,
) -> Result<Option<crate::lyrics::LyricsFacts>, String> {
    Ok(crate::lyrics::facts(state.inner(), &video_id).await)
}

/// Every lyrics provider in the user's order, for Settings and the source picker.
#[tauri::command]
pub fn lyrics_providers(state: St<'_>) -> Vec<crate::lyrics::ProviderInfo> {
    crate::lyrics::providers(state.inner())
}

/// Where the lyric editor starts for a song: the lyrics the app has for it, as the provider sent
/// them (no romanization filled in, since what the editor holds is what gets submitted).
#[tauri::command]
pub async fn lyrics_editor_start(
    state: St<'_>,
    video_id: String,
    title: String,
    artists: String,
    album: Option<String>,
    duration: Option<f64>,
) -> Result<crate::lyrics::EditorStart, String> {
    let req =
        crate::lyrics::LyricsRequest { video_id, title, artists, album, duration, searched: false };
    Ok(crate::lyrics::editor_start(state.inner(), req).await)
}

/// One provider's lyrics for the lyric editor to start from, as it sent them. Rejects when the
/// provider couldn't be reached.
#[tauri::command]
pub async fn lyrics_editor_source(
    state: St<'_>,
    video_id: String,
    title: String,
    artists: String,
    album: Option<String>,
    duration: Option<f64>,
    source: String,
) -> Result<Option<crate::lyrics::Lyrics>, String> {
    let req =
        crate::lyrics::LyricsRequest { video_id, title, artists, album, duration, searched: false };
    crate::lyrics::editor_source(state.inner(), req, &source).await
}

/// The lyric editor's romanization hint (#676): each word's reading, per line as the editor split
/// it, `None` where a word needs none. Shown under the word, never submitted.
#[tauri::command]
pub async fn lyrics_word_readings(lines: Vec<Vec<String>>) -> Vec<Vec<Option<String>>> {
    crate::romanize::word_readings(&lines)
}

/// The lyric editor's preview through `romanize::fill`, as the player shows every lyric.
#[tauri::command]
pub fn lyrics_romanize(mut lyrics: crate::lyrics::Lyrics) -> crate::lyrics::Lyrics {
    crate::romanize::fill(&mut lyrics);
    lyrics
}

/// A lyric editor draft per song, as `<data dir>/lyric-drafts/<video id>.json`: the same files the
/// native app reads and writes, so a draft started in one app opens in the other.
pub(super) fn lyric_draft_path(
    app: &tauri::AppHandle,
    video_id: &str,
) -> Result<std::path::PathBuf, String> {
    if !crate::limusic::plausible_id(video_id) {
        return Err("not a video id".into());
    }
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("lyric-drafts").join(format!("{video_id}.json")))
}

/// `None` only when there is no draft: a file that cannot be read is an error, so the move from
/// localStorage never writes over it.
#[tauri::command]
pub fn lyric_draft_read(app: tauri::AppHandle, video_id: String) -> Result<Option<String>, String> {
    match std::fs::read_to_string(lyric_draft_path(&app, &video_id)?) {
        Ok(json) => Ok(Some(json)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// `None` deletes it. Written beside the old one and moved over it, so a crash keeps the last draft.
#[tauri::command]
pub fn lyric_draft_write(
    app: tauri::AppHandle,
    video_id: String,
    json: Option<String>,
) -> Result<(), String> {
    let path = lyric_draft_path(&app, &video_id)?;
    let Some(json) = json else {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    };
    let write = || {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &path)
    };
    write().map_err(|e: std::io::Error| e.to_string())
}

/// Every stored draft as `(video id, json)`, unparsed: the UI checks each one.
#[tauri::command]
pub fn lyric_drafts(app: tauri::AppHandle) -> Vec<(String, String)> {
    let Ok(dir) = app.path().app_data_dir() else { return Vec::new() };
    std::fs::read_dir(dir.join("lyric-drafts"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let id = name.strip_suffix(".json")?;
            let json = std::fs::read_to_string(e.path()).ok()?;
            crate::limusic::plausible_id(id).then(|| (id.to_owned(), json))
        })
        .collect()
}

/// A pasted or imported lyric file (TTML, eLRC, LRC, the JSON shapes) as lines. Empty for plain
/// text, which the editor splits into lines itself.
#[tauri::command]
pub async fn lyrics_parse(text: String) -> Result<Vec<crate::lyrics::LyricLine>, String> {
    crate::lyrics::parse_file(&text)
}

/// Word-synced lines as an Enhanced LRC file, wherever the user picks in a save dialog. `false`
/// when the dialog was cancelled and nothing was written. The lyrics footer offers it on the
/// user's own Limusic lyric only (`LyricsFileButton.svelte`).
#[tauri::command]
pub async fn save_synced_lyrics(
    app: tauri::AppHandle,
    window: tauri::Window,
    title: String,
    artists: String,
    lines: Vec<crate::lyrics::LyricLine>,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;

    let text = crate::lyrics::to_elrc(&lines);
    // On the window, as the plugin's own `save()` does: on Windows a dialog with no owner can
    // open behind the app.
    let dialog = app
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("Enhanced LRC", &["lrc"])
        .set_file_name(crate::lyrics::lrc_file_name(&title, &artists));
    let Some(file) = dialog.blocking_save_file() else { return Ok(false) };
    let path = file.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(true)
}
