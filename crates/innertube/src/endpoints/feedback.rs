//! Ratings, subscriptions and other writes that answer with a verdict.

use super::*;

impl InnerTube {
    // --- write actions (context/01 ✎, context/15 D7). All auth-gated (SAPISIDHASH). ---------

    /// Rate a video, or clear its rating. context/01. The three states are mutually exclusive on
    /// YouTube's side: disliking a liked track removes it from Liked Music in the same call.
    pub async fn rate(
        &self,
        client: &YouTubeClient,
        video_id: &str,
        rating: Rating,
    ) -> Result<(), Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct LikeBody {
            context: Context,
            target: Target,
        }
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Target {
            video_id: String,
        }
        let path = match rating {
            Rating::Like => "like/like",
            Rating::Dislike => "like/dislike",
            Rating::Indifferent => "like/removelike",
        };
        let body = LikeBody {
            context: self.context_for(client),
            target: Target { video_id: video_id.to_owned() },
        };
        self.post(path, client, &body, true).await?;
        Ok(())
    }

    /// Add a track to the library, or take it out: `youtubei/v1/feedback` with a token minted on
    /// the row itself ([`crate::models::LibraryToggle`]). Not the same thing as a like, which is
    /// what `rate` does: Library ▸ Songs and Liked Music are separate lists on the account.
    ///
    /// YouTube answers 200 with a per-token result rather than an HTTP error, so a token that has
    /// gone stale (the row was fetched long enough ago) surfaces here, not as a silent no-op.
    pub async fn feedback(&self, client: &YouTubeClient, token: &str) -> Result<(), Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct FeedbackBody {
            context: Context,
            feedback_tokens: Vec<String>,
        }
        let body = FeedbackBody {
            context: self.context_for(client),
            feedback_tokens: vec![token.to_owned()],
        };
        let value = self.post("feedback", client, &body, true).await?;
        let processed = value
            .pointer("/feedbackResponses/0/isProcessed")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        if processed {
            Ok(())
        } else {
            Err(Error::Other(
                "YouTube turned down the library change — reopen the list and try again.".into(),
            ))
        }
    }

    /// Save an album/playlist to the library, or remove it. Same `like` endpoint as a track, with
    /// a playlist target: for an album pass its `OLAK5uy_…` audio playlist id. Live-verified.
    pub async fn like_playlist(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        liked: bool,
    ) -> Result<(), Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct LikeBody {
            context: Context,
            target: Target,
        }
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Target {
            playlist_id: String,
        }
        let path = if liked { "like/like" } else { "like/removelike" };
        let body = LikeBody {
            context: self.context_for(client),
            target: Target { playlist_id: strip_vl(playlist_id).to_owned() },
        };
        self.post(path, client, &body, true).await?;
        Ok(())
    }

    /// Subscribe / unsubscribe to a channel (artist). context/01 `subscription/*`.
    pub async fn subscribe(
        &self,
        client: &YouTubeClient,
        channel_id: &str,
        subscribed: bool,
    ) -> Result<(), Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct SubBody {
            context: Context,
            channel_ids: Vec<String>,
        }
        let path = if subscribed { "subscription/subscribe" } else { "subscription/unsubscribe" };
        let body =
            SubBody { context: self.context_for(client), channel_ids: vec![channel_id.to_owned()] };
        self.post(path, client, &body, true).await?;
        Ok(())
    }
}

/// What a comment action's or write's answer says about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    Succeeded,
    /// A status that is not `STATUS_SUCCEEDED`, or a top-level `error`.
    Rejected,
    /// A 200 with no status to read.
    Missing,
}

/// Read an answer to a comment action or write: `STATUS_SUCCEEDED` in `actionResults[0]` (a vote)
/// or `actionResult` (an edit) succeeds; another status or a top-level `error` is a rejection;
/// none is `Missing`, for the caller to decide. Also the status, as it may be logged.
pub(super) fn answer_verdict(value: &serde_json::Value) -> (Verdict, &str) {
    let result = value.pointer("/actionResults/0").or_else(|| value.get("actionResult"));
    let status = result.and_then(|r| r.get("status")).and_then(serde_json::Value::as_str);
    let verdict = match status {
        _ if value.get("error").is_some() => Verdict::Rejected,
        Some("STATUS_SUCCEEDED") => Verdict::Succeeded,
        Some(_) => Verdict::Rejected,
        None => Verdict::Missing,
    };
    (verdict, status.map_or("missing", |s| enum_like(s).unwrap_or("unexpected")))
}

/// The answer, unless it is a rejection. `missing_ok`: an answer with no status is accepted.
pub(super) fn accept_answer(
    kind: &'static str,
    value: serde_json::Value,
    missing_ok: bool,
) -> Result<serde_json::Value, Error> {
    match answer_verdict(&value) {
        (Verdict::Succeeded, _) => Ok(value),
        (Verdict::Missing, _) if missing_ok => Ok(value),
        (_, status) => {
            tracing::debug!(kind, status, "comment action rejected");
            Err(Error::ActionRejected)
        }
    }
}

/// A 401/403: YouTube said no to this request.
pub(super) fn is_refusal(e: &Error) -> bool {
    matches!(e, Error::Http(h) if h.status().is_some_and(|s| s == 401 || s == 403))
}
