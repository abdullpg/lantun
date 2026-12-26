//! Limusic Lyrics accounts, review and publishing.

use super::*;

/// What Limusic Lyrics offers: `anonymous` gates contributing, `providers` are the identities that
/// can be linked.
#[tauri::command]
pub async fn limusic_providers() -> crate::limusic::Providers {
    crate::limusic::providers().await
}

/// The stored session: `{signed_in, handle, anonymous}`. Doesn't ask the service.
#[tauri::command]
pub fn limusic_status(state: St<'_>) -> serde_json::Value {
    crate::limusic::status(state.inner())
}

/// Opens the browser for `provider` and returns the code to compare with its confirm page. The
/// outcome arrives as the `limusic-account` event.
#[tauri::command]
pub async fn limusic_sign_in(state: St<'_>, provider: String) -> Result<String, String> {
    crate::limusic::sign_in(state.inner().clone(), provider).await
}

#[tauri::command]
pub fn limusic_cancel() {
    crate::limusic::cancel();
}

#[tauri::command]
pub fn limusic_sign_out(state: St<'_>) {
    crate::limusic::sign_out(state.inner());
}

/// The signed-in account, fresh from the service. `None` when signed out.
#[tauri::command]
pub async fn limusic_me(state: St<'_>) -> Result<Option<crate::limusic::Account>, String> {
    crate::limusic::me(state.inner()).await
}

/// Rejects with the service's code: `taken`, `invalid`, `rate_limited`, `unauthorized`, ...
#[tauri::command]
pub async fn limusic_rename(
    state: St<'_>,
    handle: String,
) -> Result<crate::limusic::Account, String> {
    crate::limusic::rename(state.inner(), handle).await
}

/// The song's live revision on the service now (`None`: no live lyric), for keeping a draft on top
/// of a newer version.
#[tauri::command]
pub async fn limusic_live_revision(state: St<'_>, video_id: String) -> Result<Option<i64>, String> {
    crate::limusic::live_revision(&crate::lyrics::filed_id(&state, &video_id)).await
}

/// The votes on the lyric Limusic has live for the song, this account's own, and whether the lyric
/// is its own work. `None` when there is no live lyric.
#[tauri::command]
pub async fn limusic_lyric_state(
    state: St<'_>,
    video_id: String,
) -> Result<Option<crate::limusic::LyricState>, String> {
    let video_id = crate::lyrics::filed_id(&state, &video_id);
    crate::limusic::lyric_state(state.inner(), &video_id).await
}

/// Vote on the live lyric: 1, -1, or 0 to take it back. The first one makes an anonymous account.
#[tauri::command]
pub async fn limusic_vote(
    state: St<'_>,
    video_id: String,
    value: i64,
) -> Result<crate::limusic::Votes, String> {
    let video_id = crate::lyrics::filed_id(&state, &video_id);
    crate::limusic::vote(state.inner(), &video_id, value).await
}

/// Report the live lyric: `wrong_song`, `timing`, `text` or `abuse`, with an optional note.
#[tauri::command]
pub async fn limusic_report(
    state: St<'_>,
    video_id: String,
    reason: String,
    note: Option<String>,
) -> Result<(), String> {
    let video_id = crate::lyrics::filed_id(&state, &video_id);
    crate::limusic::report(state.inner(), &video_id, &reason, note).await
}

/// A page of the review queue (reviewers only), oldest first.
#[tauri::command]
pub async fn limusic_review_queue(
    state: St<'_>,
    after: Option<i64>,
) -> Result<crate::limusic::Queue, String> {
    crate::limusic::review_queue(state.inner(), after).await
}

/// Mark the revision this reviewer has open (`None` lets go). `Some` is another reviewer who has it.
#[tauri::command]
pub async fn limusic_review_claim(
    state: St<'_>,
    revision: Option<i64>,
) -> Result<Option<crate::limusic::Claim>, String> {
    crate::limusic::review_claim(state.inner(), revision).await
}

/// One revision with its lines, for a reviewer or its author (the editor reopens a rejected one).
#[tauri::command]
pub async fn limusic_review_revision(
    state: St<'_>,
    revision: i64,
) -> Result<crate::limusic::Revision, String> {
    crate::limusic::review_revision(state.inner(), revision).await
}

/// The song's live community lyric, for comparing an edit with what it replaces. Asks the
/// service only, never a lyrics provider.
#[tauri::command]
pub async fn limusic_live_lyrics(video_id: String) -> Option<crate::lyrics::Lyrics> {
    crate::limusic::live_lyrics(&video_id).await
}

/// `verdict` is `approve` or `reject`. Resolves with the service's status for the revision.
/// `lines` with an approval is the reviewer's fix (Fix before approving), and `singers` its names.
#[tauri::command]
pub async fn limusic_review(
    state: St<'_>,
    revision: i64,
    video_id: String,
    verdict: String,
    reason: Option<String>,
    lines: Option<Vec<crate::lyrics::LyricLine>>,
    singers: Option<std::collections::BTreeMap<String, String>>,
) -> Result<String, String> {
    let s = state.inner();
    crate::limusic::review_verdict(s, revision, &video_id, &verdict, reason, lines, singers).await
}

/// Why a reviewer rejected my latest version of the song, for the editor. `None` when there is
/// nothing to say.
#[tauri::command]
pub async fn limusic_my_rejection(
    state: St<'_>,
    video_id: String,
) -> Result<Option<crate::limusic::Rejection>, String> {
    let video_id = crate::lyrics::filed_id(&state, &video_id);
    Ok(crate::limusic::my_rejection(state.inner(), &video_id).await)
}

/// Reviewers' notes on my lyrics, newest first.
#[tauri::command]
pub async fn limusic_notes(state: St<'_>) -> Result<Vec<crate::limusic::Note>, String> {
    crate::limusic::notes(state.inner()).await
}

/// The notes up to `last` are read.
#[tauri::command]
pub async fn limusic_notes_seen(state: St<'_>, last: i64) -> Result<(), String> {
    crate::limusic::notes_seen(state.inner(), last).await
}

/// The lyrics team (admins and leads): staff and contributors, or the handles holding `q`.
#[tauri::command]
pub async fn limusic_admin_accounts(
    state: St<'_>,
    q: String,
) -> Result<Vec<crate::limusic::Member>, String> {
    crate::limusic::admin_accounts(state.inner(), &q).await
}

/// Set a role, ban or unban (admins; a lead only moves people between user and reviewer).
#[tauri::command]
pub async fn limusic_admin_update(
    state: St<'_>,
    handle: String,
    role: Option<String>,
    banned: Option<bool>,
) -> Result<crate::limusic::Member, String> {
    crate::limusic::admin_update(state.inner(), &handle, role, banned).await
}

/// Put an earlier revision back, or `null` for no lyric. Resolves with the live revision.
#[tauri::command]
pub async fn limusic_revert(
    state: St<'_>,
    video_id: String,
    to_revision: Option<i64>,
    reason: Option<String>,
) -> Result<Option<i64>, String> {
    crate::limusic::revert(state.inner(), &video_id, to_revision, reason).await
}

#[tauri::command]
pub async fn limusic_submit(
    state: St<'_>,
    submission: crate::limusic::Submission,
) -> Result<crate::limusic::Submitted, String> {
    Ok(crate::limusic::submit(state.inner(), submission).await)
}
