//! The player response, the up-next queue and lyrics.

use super::*;

impl InnerTube {
    /// `/player` for one client. context/03, context/06.
    ///
    /// `sts` — signature timestamp from the deciphering player.js (context/05); sent as
    /// `playbackContext.contentPlaybackContext.signatureTimestamp` so ciphered clients return
    /// usable formats. `po_token` — the session/streaming PoToken (context/04); sent as
    /// `serviceIntegrityDimensions.poToken` for web clients. Both `None` for the plain
    /// direct-URL clients that need neither.
    pub async fn player(
        &self,
        client: &YouTubeClient,
        video_id: &str,
        playlist_id: Option<&str>,
        sts: Option<i32>,
        po_token: Option<&str>,
    ) -> Result<PlayerResponse, Error> {
        let mut context = self.context_for(client);
        if let Some(tp) = context.third_party.as_mut() {
            tp.embed_url = format!("https://www.youtube.com/watch?v={video_id}");
        }
        let body = PlayerBody {
            context,
            video_id: video_id.to_owned(),
            playlist_id: playlist_id.map(str::to_owned),
            playback_context: sts.map(|signature_timestamp| PlaybackContext {
                content_playback_context: ContentPlaybackContext { signature_timestamp },
            }),
            service_integrity_dimensions: po_token
                .map(|t| ServiceIntegrityDimensions { po_token: t.to_owned() }),
            content_check_ok: true,
            racy_check_ok: true,
        };
        let value = self.post("player", client, &body, /* set_login */ true).await?;
        Ok(serde_json::from_value(value)?)
    }

    /// Up-next queue / radio for a video. context/08. Uses the metadata client.
    ///
    /// `video_id` is optional: an artist/mood radio is a playlist id with no seed track
    /// (`playlistId` alone), which is how YouTube itself opens one.
    pub async fn next(
        &self,
        metadata_client: &YouTubeClient,
        video_id: Option<&str>,
        playlist_id: Option<&str>,
    ) -> Result<NextResult, Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct NextBody {
            context: Context,
            #[serde(skip_serializing_if = "Option::is_none")]
            video_id: Option<String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            playlist_id: Option<String>,
            is_audio_only: bool,
        }
        let body = NextBody {
            context: self.context_for(metadata_client),
            video_id: video_id.map(str::to_owned),
            playlist_id: playlist_id.map(str::to_owned),
            is_audio_only: true,
        };
        let value = self.post("next", metadata_client, &body, true).await?;
        let mut next = metadata::parse_next(&value);
        if self.hide_videos() {
            drop_video_rows(&mut next.items, video_id);
        }
        self.drop_blocked_songs(&mut next.items, video_id);
        Ok(next)
    }

    /// The videoId YouTube redirects `video_id` to, if it redirects at all. Some region-locked
    /// tracks are aliased to a twin upload that plays in the caller's region, and only resolving
    /// the URL follows that alias: the watch page and `navigation/resolve_url` answer with the
    /// twin, while `/player` and `/next` keep answering for the dead id (live-checked 2026-11-19,
    /// `uUaexHgTsUU` to `0bsObTAGYqM`). Anonymous, like the watch page that showed it.
    pub async fn watch_redirect(
        &self,
        client: &YouTubeClient,
        video_id: &str,
    ) -> Result<Option<String>, Error> {
        #[derive(Serialize)]
        struct Body {
            context: Context,
            url: String,
        }
        let body = Body {
            context: self.context_anonymous(client),
            url: format!("https://music.youtube.com/watch?v={video_id}"),
        };
        let value = self.post_no_heal("navigation/resolve_url", client, &body, false).await?;
        Ok(redirect_target(&value, video_id))
    }

    /// The watch page's "most replayed" graph, `(start_ms, length_ms, 0..=1)` per slice. Only the
    /// `WEB` client's `next` carries it; asked anonymously. Empty for a video too little watched to
    /// have one.
    pub async fn most_replayed(
        &self,
        client: &YouTubeClient,
        video_id: &str,
    ) -> Result<Vec<(u64, u64, f64)>, Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body {
            context: Context,
            video_id: String,
        }
        let body = Body { context: self.context_anonymous(client), video_id: video_id.to_owned() };
        let value = self.post_no_heal("next", client, &body, false).await?;
        Ok(replay_markers(&value))
    }

    /// `next` with a bare continuation token. Not `browse_continuation`, see above.
    pub(super) async fn next_continuation(
        &self,
        client: &YouTubeClient,
        token: &str,
        as_account: bool,
    ) -> Result<serde_json::Value, Error> {
        #[derive(Serialize)]
        struct ContinuationBody {
            context: Context,
            continuation: String,
        }
        self.comments_send(client, as_account, |context| ContinuationBody {
            context,
            continuation: token.to_owned(),
        })
        .await
    }

    // --- lyrics (context/08 §lyrics; browseId comes from `next`) -----------------------------

    /// Line-synced lyrics. `client` must be a mobile identity (`LYRICS_TIMED_CLIENT`) — web
    /// clients never return `timedLyricsData`. Empty vec = track has no timed lyrics.
    pub async fn lyrics_timed(
        &self,
        client: &YouTubeClient,
        browse_id: &str,
    ) -> Result<Vec<TimedLyricLine>, Error> {
        let value = self.browse(client, Some(browse_id), None).await?;
        Ok(lyrics::parse_lyrics_timed(&value))
    }

    /// Plain-text lyrics via WEB_REMIX (`musicDescriptionShelfRenderer`). `None` = none exist.
    pub async fn lyrics_plain(
        &self,
        client: &YouTubeClient,
        browse_id: &str,
    ) -> Result<Option<PlainLyrics>, Error> {
        let value = self.browse(client, Some(browse_id), None).await?;
        Ok(lyrics::parse_lyrics_plain(&value))
    }
}

fn replay_markers(value: &serde_json::Value) -> Vec<(u64, u64, f64)> {
    let mutations = value["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array();
    mutations
        .into_iter()
        .flatten()
        .map(|m| &m["payload"]["macroMarkersListEntity"]["markersList"])
        .filter(|list| list["markerType"] == "MARKER_TYPE_HEATMAP")
        .flat_map(|list| list["markers"].as_array().into_iter().flatten())
        .filter_map(|m| {
            Some((
                m["startMillis"].as_str()?.parse().ok()?,
                m["durationMillis"].as_str()?.parse().ok()?,
                m["intensityScoreNormalized"].as_f64().unwrap_or(0.0),
            ))
        })
        .collect()
}

#[cfg(test)]
mod replay_tests {
    use super::replay_markers;
    use serde_json::json;

    #[test]
    fn reads_the_heatmap_and_nothing_else() {
        let page = json!({"frameworkUpdates": {"entityBatchUpdate": {"mutations": [
            {"type": "other"},
            {"payload": {"macroMarkersListEntity": {"markersList": {
                "markerType": "MARKER_TYPE_HEATMAP",
                "markers": [
                    {"startMillis": "0", "durationMillis": "2140", "intensityScoreNormalized": 1},
                    {"startMillis": "2140", "durationMillis": "2140"}
                ]
            }}}},
            {"payload": {"macroMarkersListEntity": {"markersList": {
                "markerType": "MARKER_TYPE_CHAPTERS",
                "markers": [{"startMillis": "0", "durationMillis": "9"}]
            }}}}
        ]}}});
        assert_eq!(replay_markers(&page), vec![(0, 2140, 1.0), (2140, 2140, 0.0)]);
        assert!(replay_markers(&json!({})).is_empty());
    }
}

/// Did `/player` refuse outright, so that the client's [`stand_in`](crate::stand_in) should be
/// asked? A 4xx (VISIONOS 0.1's `400 Precondition check failed` since 2026-12-11, #960) or an
/// answer that is not OK. A network failure says nothing about the client, and a 429 would only
/// add a request to an IP already being throttled.
pub fn player_refused(answer: &Result<PlayerResponse, Error>) -> bool {
    match answer {
        Ok(r) => !r.playability_status.is_ok(),
        Err(Error::Http(e)) => e.status().is_some_and(|s| s.is_client_error() && s != 429),
        Err(_) => false,
    }
}
