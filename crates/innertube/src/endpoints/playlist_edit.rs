//! Creating and changing playlists, covers and collaboration.

use super::*;

pub(super) const COLLAB_UNLISTED_WAIT: Duration = Duration::from_secs(45);
pub(super) const COLLAB_UNLISTED_RETRY: Duration = Duration::from_secs(2);

impl InnerTube {
    /// Add a video to a playlist. context/01 `browse/edit_playlist`.
    ///
    /// Returns `false` when the track is already in the playlist: YouTube refuses the add (see
    /// `edit_rejection`) rather than storing a second copy, unless `allow_duplicates` asks for one.
    ///
    /// Someone else's playlist is [`Error::PlaylistNotEditable`] (see [`Self::add_video`]).
    pub async fn playlist_add(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        video_id: &str,
        allow_duplicates: bool,
    ) -> Result<bool, Error> {
        match self.add_video(client, playlist_id, video_id, allow_duplicates).await {
            Ok(_) => Ok(true),
            Err(Error::AlreadyInPlaylist) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Like [`Self::playlist_add`] with duplicates refused, returning the new row's `setVideoId`
    /// when YouTube accepted the add (`Ok(None)` means the playlist already holds the track).
    pub async fn playlist_add_handle(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        video_id: &str,
    ) -> Result<Option<String>, Error> {
        match self.add_video(client, playlist_id, video_id, false).await {
            Ok(value) => Ok(Some(added_handles(&value).remove(video_id).unwrap_or_default())),
            Err(Error::AlreadyInPlaylist) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Adding is the one edit the app offers on any playlist, saved ones from other people
    /// included, so a 401/403 here can be YouTube saying the list isn't this account's to edit. It
    /// is also what a sign-in gone stale gets, and that read as "only the owner can add" on the
    /// listener's own playlist (#1078). So a refusal asks for the account first, which any live
    /// sign-in is answered and a stale one is healed by, and then goes out once more: refused
    /// again, it is the playlist. The edit itself never wakes the healer: a heal signs in again,
    /// which every add to someone else's playlist would then do (#651).
    async fn add_video(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        video_id: &str,
        allow_duplicates: bool,
    ) -> Result<serde_json::Value, Error> {
        let action = || vec![add_video_action(video_id, allow_duplicates)];
        let who = self.comments_identity();
        let first = self.edit_playlist_value(client, playlist_id, action(), false).await;
        if !matches!(&first, Err(e) if super::feedback::is_refusal(e)) {
            return first;
        }
        // A 200 with no account in it is a signed-out answer the transport saw nothing wrong with.
        if self.account_menu(client).await?.name.is_none() {
            self.wait_for_session_heal().await?;
        }
        // Both waits are long enough to switch accounts in, and the song was not added as that one.
        if self.comments_identity() != who {
            return Err(Error::AccountChanged);
        }
        match self.edit_playlist_value(client, playlist_id, action(), false).await {
            Err(e) if super::feedback::is_refusal(&e) => Err(Error::PlaylistNotEditable),
            other => other,
        }
    }

    /// Add many videos in one `browse/edit_playlist` call, in order. The edit is all or nothing,
    /// and one track the playlist already holds fails the whole batch (`edit_rejection`), so the
    /// caller passes only videos it knows are new. Used by the Spotify import (#375).
    ///
    /// Answers each video with the `setVideoId` its new row got (what a move or removal of it
    /// needs), empty where the reply didn't say.
    pub async fn playlist_add_many(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        video_ids: &[String],
    ) -> Result<Vec<(String, String)>, Error> {
        let actions = video_ids.iter().map(|v| add_video_action(v, false)).collect();
        let value = self.edit_playlist_value(client, playlist_id, actions, true).await?;
        let handles = added_handles(&value);
        Ok(video_ids
            .iter()
            .map(|v| (v.clone(), handles.get(v.as_str()).cloned().unwrap_or_default()))
            .collect())
    }

    /// Several moves in one `edit_playlist` request, applied in order: `(setVideoId, the
    /// setVideoId it goes before)`, `None` for the end. All or nothing: one handle that is no
    /// longer in the playlist fails the lot (progress/notes/youtube-playlist-move-batch.md).
    pub async fn playlist_move_many(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        moves: &[(String, Option<String>)],
    ) -> Result<(), Error> {
        let actions =
            moves.iter().map(|(h, before)| move_video_action(h, before.as_deref())).collect();
        self.edit_playlist_actions(client, playlist_id, actions).await
    }

    /// Remove a video from a playlist. Needs `set_video_id` (the item's playlistSetVideoId).
    pub async fn playlist_remove(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        video_id: &str,
        set_video_id: &str,
    ) -> Result<(), Error> {
        self.playlist_remove_many(
            client,
            playlist_id,
            &[(video_id.to_owned(), set_video_id.to_owned())],
        )
        .await
    }

    /// Remove several videos in one `edit_playlist` request: the endpoint takes an array of
    /// actions, so a bulk removal is one round trip rather than one per track.
    // ponytail: no chunking. YouTube has taken a few hundred actions in one body; split into
    // batches here if a very long selection ever comes back rejected.
    pub async fn playlist_remove_many(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        tracks: &[(String, String)],
    ) -> Result<(), Error> {
        let actions = tracks
            .iter()
            .map(|(video_id, set_video_id)| {
                serde_json::json!({
                    "action": "ACTION_REMOVE_VIDEO",
                    "setVideoId": set_video_id,
                    "removedVideoId": video_id,
                })
            })
            .collect();
        self.edit_playlist_actions(client, playlist_id, actions).await
    }

    /// Move a video in a playlist before another video (or to the end if successor is None).
    pub async fn playlist_move(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        set_video_id: &str,
        before_set_video_id: Option<&str>,
    ) -> Result<(), Error> {
        self.edit_playlist_actions(
            client,
            playlist_id,
            vec![move_video_action(set_video_id, before_set_video_id)],
        )
        .await
    }

    /// Store a sort order on a playlist you own, so every other client on the account shows the
    /// list the same way. context/01 `browse/edit_playlist`.
    ///
    /// Only meaningful where `SortMenu::editable` said so. A `browseEndpoint`-flavoured list has
    /// no equivalent write: Liked Music persists whatever page was last asked for, and someone
    /// else's playlist keeps nothing at all.
    pub async fn playlist_set_sort(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        sort: PlaylistSort,
    ) -> Result<(), Error> {
        self.edit_playlist(client, playlist_id, sort.edit_action()).await
    }

    /// Edit the details of a playlist you own. context/01 `browse/edit_playlist`.
    ///
    /// Every field is optional and only the ones given are sent, so an edit of the name cannot
    /// blank a description this parser failed to read back. `privacy` is YouTube's own vocabulary:
    /// `PUBLIC` / `PRIVATE` / `UNLISTED`.
    pub async fn playlist_edit_details(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        privacy: Option<&str>,
    ) -> Result<(), Error> {
        let mut actions = Vec::new();
        if let Some(name) = name {
            actions.push(
                serde_json::json!({ "action": "ACTION_SET_PLAYLIST_NAME", "playlistName": name }),
            );
        }
        if let Some(description) = description {
            actions.push(serde_json::json!({
                "action": "ACTION_SET_PLAYLIST_DESCRIPTION",
                "playlistDescription": description,
            }));
        }
        if let Some(privacy) = privacy {
            actions.push(
                serde_json::json!({ "action": "ACTION_SET_PLAYLIST_PRIVACY", "playlistPrivacy": privacy }),
            );
        }
        if actions.is_empty() {
            return Ok(());
        }
        self.edit_playlist_actions(client, playlist_id, actions).await
    }

    /// Give a playlist you own a cover of your own, the way YouTube Music's web client does it:
    /// open a resumable ("Scotty") upload, send the whole image in one go, then attach the blob id
    /// that comes back. Two of the three calls are not InnerTube endpoints at all. context/01
    /// §custom playlist thumbnail.
    ///
    /// Signed in only, and YouTube treats the slot as square (`studio_square_thumbnail`): a photo
    /// that isn't gets cropped or refused at the far end, which the caller surfaces as-is.
    pub async fn playlist_set_cover(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        image: Vec<u8>,
    ) -> Result<(), Error> {
        // 1. Open the upload. The id comes back in a header; the body says nothing.
        let (headers, _) = self
            .post_upload(
                PLAYLIST_IMAGE_UPLOAD,
                client,
                &[
                    ("x-goog-upload-command", "start".to_owned()),
                    ("x-goog-upload-protocol", "resumable".to_owned()),
                    ("x-goog-upload-header-content-length", image.len().to_string()),
                ],
                Vec::new(),
            )
            .await?;
        let upload_id = headers
            .get("x-guploader-uploadid")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| Error::Other("YouTube didn't open an upload for the artwork.".into()))?
            .to_owned();

        // 2. Send the bytes. "Resumable" in name only: one request, offset 0, finalized.
        let (_, body) = self
            .post_upload(
                &format!(
                    "{PLAYLIST_IMAGE_UPLOAD}?upload_id={}&upload_protocol=resumable",
                    urlencoding::encode(&upload_id)
                ),
                client,
                &[
                    ("x-goog-upload-command", "upload, finalize".to_owned()),
                    ("x-goog-upload-offset", "0".to_owned()),
                ],
                image,
            )
            .await?;
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Uploaded {
            encrypted_blob_id: String,
        }
        let uploaded: Uploaded = serde_json::from_slice(&body)
            .map_err(|_| Error::Other("YouTube rejected the artwork upload.".into()))?;

        // 3. Attach the blob to the playlist. This one is an ordinary edit_playlist action.
        self.edit_playlist(
            client,
            playlist_id,
            serde_json::json!({
                "action": "ACTION_SET_CUSTOM_THUMBNAIL",
                "addedCustomThumbnail": {
                    "imageKey": custom_thumbnail_key(),
                    "playlistScottyEncryptedBlobId": uploaded.encrypted_blob_id,
                },
            }),
        )
        .await
        .map_err(cover_refusal)
    }

    /// Drop the custom cover again, so YouTube goes back to building one out of the tracks.
    /// Answers that rebuilt thumbnail: nothing here can guess the collage's URL.
    /// context/01 `browse/edit_playlist`.
    pub async fn playlist_clear_cover(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
    ) -> Result<Option<String>, Error> {
        let value = self
            .edit_playlist_value(
                client,
                playlist_id,
                vec![serde_json::json!({
                    "action": "ACTION_REMOVE_CUSTOM_THUMBNAIL",
                    "deletedCustomThumbnail": custom_thumbnail_key(),
                })],
                true,
            )
            .await
            .map_err(cover_refusal)?;
        Ok(edited_thumbnail(&value))
    }

    pub(super) async fn edit_playlist(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        action: serde_json::Value,
    ) -> Result<(), Error> {
        self.edit_playlist_actions(client, playlist_id, vec![action]).await
    }

    pub(super) async fn edit_playlist_actions(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        actions: Vec<serde_json::Value>,
    ) -> Result<(), Error> {
        self.edit_playlist_value(client, playlist_id, actions, true).await.map(|_| ())
    }

    /// `heal`: whether a 401/403 may wake the session healer (see [`InnerTube::post_no_heal`]).
    pub(super) async fn edit_playlist_value(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        actions: Vec<serde_json::Value>,
        heal: bool,
    ) -> Result<serde_json::Value, Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct EditBody {
            context: Context,
            playlist_id: String,
            actions: Vec<serde_json::Value>,
        }
        let body = EditBody {
            context: self.context_for(client),
            playlist_id: strip_vl(playlist_id).to_owned(),
            actions,
        };
        let value = if heal {
            self.post("browse/edit_playlist", client, &body, true).await?
        } else {
            self.post_no_heal("browse/edit_playlist", client, &body, true).await?
        };
        match edit_rejection(&value) {
            Some(e) => Err(e),
            None => Ok(value),
        }
    }

    /// Open a playlist you own to collaborators and answer its invite link.
    ///
    /// `wait_for_privacy`: the playlist was `PRIVATE` a moment ago and has just been made
    /// `UNLISTED`. YouTube answers 400 until that change has spread, so keep asking for a while.
    ///
    /// A success with no usable link in it is closed again rather than left open with nothing to
    /// share: this call is what opened it. Either refusal is [`Error::CollaborationRefused`].
    pub async fn playlist_enable_collaboration(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        wait_for_privacy: bool,
    ) -> Result<String, Error> {
        let max_wait = if wait_for_privacy { COLLAB_UNLISTED_WAIT } else { Duration::ZERO };
        let link =
            self.request_invite_link(client, playlist_id, max_wait, COLLAB_UNLISTED_RETRY).await?;
        if let Some(link) = link {
            return Ok(link);
        }
        tracing::warn!("collaboration turned on without a usable invite link, closing it again");
        if let Err(e) = self.playlist_disable_collaboration(client, playlist_id).await {
            tracing::warn!(error = %e, "could not close the playlist to collaborators again");
        }
        Err(Error::CollaborationRefused)
    }

    /// Another invite link for a playlist already open to collaborators. Every call mints a new
    /// one: ytmusicapi documents a fresh `joinCollaborationToken` each time. A reply without a
    /// usable link is [`Error::CollaborationRefused`] and nothing more: closing here would drop
    /// everyone who has joined.
    pub async fn playlist_invite_link(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
    ) -> Result<String, Error> {
        self.request_invite_link(client, playlist_id, Duration::ZERO, COLLAB_UNLISTED_RETRY)
            .await?
            .ok_or(Error::CollaborationRefused)
    }

    /// `ACTION_CREATE_COLLABORATION_INVITE_LINK`, asked again on a 400 until `max_wait` is up.
    /// `None`: YouTube said yes but sent no usable link.
    pub(super) async fn request_invite_link(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        max_wait: Duration,
        retry_every: Duration,
    ) -> Result<Option<String>, Error> {
        let deadline = tokio::time::Instant::now() + max_wait;
        let mut attempts = 0usize;
        let value = loop {
            attempts += 1;
            let action = serde_json::json!({ "action": "ACTION_CREATE_COLLABORATION_INVITE_LINK" });
            match self.edit_playlist_value(client, playlist_id, vec![action], true).await {
                Ok(value) => break value,
                Err(Error::Http(e)) if e.status() == Some(reqwest::StatusCode::BAD_REQUEST) => {
                    if tokio::time::Instant::now() + retry_every > deadline {
                        tracing::warn!(attempts, "invite link refused with HTTP 400");
                        return Err(Error::CollaborationRefused);
                    }
                    tokio::time::sleep(retry_every).await;
                }
                Err(e) => return Err(e),
            }
        };
        if attempts > 1 {
            tracing::info!(attempts, "invite link came through once the privacy change spread");
        }
        Ok(metadata::find_first_str(&value, "collaborationInviteLink")
            .filter(|url| is_youtube_invite_url(url)))
    }

    /// Close a playlist you own to collaborators. YouTube drops everyone who joined, and its
    /// invite links stop working.
    ///
    /// Closing one that is already closed answers 403 (ytmusicapi documents it), and closed is
    /// what was asked for, so that is `Ok`. It never wakes the healer for the same reason as
    /// [`InnerTube::playlist_add`]. ponytail: a session that really went stale reads as closed
    /// here too, but the dialog this comes from sits on a playlist page whose read heals it.
    pub async fn playlist_disable_collaboration(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
    ) -> Result<(), Error> {
        let action = serde_json::json!({
            "action": "ACTION_SET_CLOSED_TO_CONTRIBUTIONS",
            "closedToContributions": true,
        });
        match self.edit_playlist_value(client, playlist_id, vec![action], false).await {
            Ok(_) => Ok(()),
            Err(Error::Http(e)) if e.status() == Some(reqwest::StatusCode::FORBIDDEN) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Join a collaborative playlist with the `jct` token from its invite link, which also puts
    /// it in the library. A token YouTube won't take is [`Error::InviteInvalid`]. Never wakes the
    /// healer, so a 401 can't pass for a dead session.
    ///
    /// A 401 is ambiguous. ytmusicapi documents it for a collaborator already, but YouTube
    /// answers the same for a link whose playlist has been closed to collaborators since (seen
    /// 2026-11-29). Being a collaborator means two people are in, and that marks the page
    /// collaborative; a closed playlist, or one nobody has joined, isn't marked, so that is
    /// [`Error::InviteInvalid`]. A marked one is `Ok(false)`: maybe a collaborator already, but
    /// the mark is the playlist's, not this account's, so the caller confirms it (the library
    /// holds every playlist this account has joined).
    pub async fn playlist_join_collaboration(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        token: &str,
    ) -> Result<bool, Error> {
        let token = token.trim();
        if token.is_empty() {
            return Err(Error::InviteInvalid);
        }
        let action = serde_json::json!({
            "action": "ACTION_JOIN_COLLABORATION",
            "joinCollaborationToken": token,
        });
        match self.edit_playlist_value(client, playlist_id, vec![action], false).await {
            Ok(_) => Ok(true),
            Err(Error::Http(e)) => match e.status().map(|s| s.as_u16()) {
                Some(401) => {
                    let browse_id = format!("VL{}", strip_vl(playlist_id));
                    if self.playlist(client, &browse_id, None).await?.collaborative {
                        Ok(false)
                    } else {
                        Err(Error::InviteInvalid)
                    }
                }
                Some(400 | 403 | 404) => Err(Error::InviteInvalid),
                _ => Err(Error::Http(e)),
            },
            Err(e) => Err(e),
        }
    }

    /// Create a private playlist; returns the new playlistId. context/01 `playlist/create`.
    pub async fn create_playlist(
        &self,
        client: &YouTubeClient,
        title: &str,
    ) -> Result<String, Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct CreateBody {
            context: Context,
            title: String,
            privacy_status: String,
        }
        let body = CreateBody {
            context: self.context_for(client),
            title: title.to_owned(),
            privacy_status: "PRIVATE".to_owned(),
        };
        let value = self.post("playlist/create", client, &body, true).await?;
        metadata::find_first_str(&value, "playlistId")
            .ok_or_else(|| Error::Other("create_playlist: no playlistId in response".into()))
    }

    /// Delete a playlist you own. context/01 `playlist/delete`.
    pub async fn delete_playlist(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
    ) -> Result<(), Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct DeleteBody {
            context: Context,
            playlist_id: String,
        }
        let body = DeleteBody {
            context: self.context_for(client),
            playlist_id: strip_vl(playlist_id).to_owned(),
        };
        self.post("playlist/delete", client, &body, true).await?;
        Ok(())
    }
}

/// Where custom playlist artwork goes up. Not a `youtubei/v1` endpoint: it is Google's generic
/// resumable uploader, sitting on `music.youtube.com` under its own path. context/01.
pub(super) const PLAYLIST_IMAGE_UPLOAD: &str = "playlist_image_upload/playlist_custom_thumbnail";

/// YouTube saying no to a custom playlist image, as opposed to the network saying nothing at all.
///
/// The gate is phone verification, and it is invisible: the account uploads the bytes fine (the
/// credential is clearly good, the uploader took it), and then the attach comes back 4xx with
/// nothing in the body naming a reason. A 403 in particular must not reach the user as our
/// "session expired, sign in again", which is what the transport makes of one everywhere else.
/// Timeouts and connect failures are left alone: those really are try-again.
pub(super) fn cover_refusal(e: Error) -> Error {
    match &e {
        Error::SessionExpired | Error::Refused | Error::Other(_) => Error::CoverRefused,
        Error::Http(h) if h.status().is_some() => Error::CoverRefused,
        _ => e,
    }
}

/// The playlist's thumbnail as the edit left it, off the header YouTube echoes back. Both cover
/// actions answer with one, and after a removal it is the only way to learn the collage YouTube
/// rebuilt out of the tracks. Scoped to `newHeader` so an unrelated avatar can't stand in for it.
pub(super) fn edited_thumbnail(response: &serde_json::Value) -> Option<String> {
    metadata::find_all(response, "newHeader").into_iter().find_map(metadata::last_thumbnail)
}

/// The single image slot a playlist has. Square by name and by what YouTube does with it.
pub(super) fn custom_thumbnail_key() -> serde_json::Value {
    serde_json::json!({
        "name": "studio_square_thumbnail",
        "type": "PLAYLIST_IMAGE_TYPE_CUSTOM_THUMBNAIL",
    })
}

/// `DEDUPE_OPTION_SKIP` skips YouTube's duplicate check: it is what the refusal's own "Add anyway"
/// button sends (the capture in `duplicate_add_is_rejected`). Sent on an ordinary add, it stores a
/// second copy instead of refusing.
pub(super) fn add_video_action(video_id: &str, allow_duplicates: bool) -> serde_json::Value {
    let mut action = serde_json::json!({ "action": "ACTION_ADD_VIDEO", "addedVideoId": video_id });
    if allow_duplicates {
        action["dedupeOption"] = "DEDUPE_OPTION_SKIP".into();
    }
    action
}

/// `videoId` to the `setVideoId` of its new row, from an add's reply.
pub(super) fn added_handles(v: &serde_json::Value) -> HashMap<&str, String> {
    v["playlistEditResults"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let d = &r["playlistEditVideoAddedResultData"];
            Some((d["videoId"].as_str()?, d["setVideoId"].as_str()?.to_owned()))
        })
        .collect()
}

pub(super) fn move_video_action(set_video_id: &str, before: Option<&str>) -> serde_json::Value {
    let mut action = serde_json::json!({
        "action": "ACTION_MOVE_VIDEO_BEFORE",
        "setVideoId": set_video_id,
    });
    if let Some(before) = before {
        action["movedSetVideoIdSuccessor"] = before.into();
    }
    action
}

/// An invite link worth handing out: https, on a YouTube host.
pub(super) fn is_youtube_invite_url(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    host == "youtube.com" || host.ends_with(".youtube.com") || host == "youtu.be"
}

/// `browse/edit_playlist` answers HTTP 200 even when it applies nothing: the refusal is
/// `"status": "STATUS_FAILED"` in the body. Adding a track the playlist already holds is the
/// common one, and YouTube marks it by offering an "Add anyway" button whose endpoint repeats the
/// action with a `dedupeOption`. Left unread, the caller thinks the edit landed.
pub(super) fn edit_rejection(v: &serde_json::Value) -> Option<Error> {
    if v.get("status").and_then(serde_json::Value::as_str) != Some("STATUS_FAILED") {
        return None;
    }
    Some(match metadata::find_first_str(v, "dedupeOption") {
        Some(_) => Error::AlreadyInPlaylist,
        None => Error::Other("YouTube refused the playlist edit.".into()),
    })
}
