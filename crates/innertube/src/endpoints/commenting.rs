//! Reading and writing comments.

use super::*;

/// A comment's like/unlike/dislike/undislike and delete: `{context, actions: [<token>]}`.
pub const COMMENT_ACTION_PATH: &str = "comment/perform_comment_action";

impl InnerTube {
    // --- comments. Reads go through `next`: a comments token sent to `browse` is answered with
    // the Home feed. -----------------------------------------------------------------------

    /// First page of comments for a video (the Comments tab's token, then its page); no token is
    /// `CommentsState::Disabled`. Signed in, both requests go as the account without the healer;
    /// a 401/403 redoes the whole chain anonymously, so an account's token is never sent without it.
    pub async fn comments(
        &self,
        client: &YouTubeClient,
        video_id: &str,
    ) -> Result<CommentsPage, Error> {
        if self.can_read_as_account(client) {
            match self.comments_first_page(client, video_id, true).await {
                Ok(mut page) => {
                    page.read_as_account = true;
                    return Ok(page);
                }
                Err(e) if is_refusal(&e) => {
                    // Nothing about the request or the account is logged.
                    tracing::debug!("signed-in comments read refused, redoing it anonymously");
                }
                Err(e) => return Err(e),
            }
        }
        self.comments_first_page(client, video_id, false).await
    }

    /// The tab lookup and the first page, both sent the same way (`as_account`).
    pub(super) async fn comments_first_page(
        &self,
        client: &YouTubeClient,
        video_id: &str,
        as_account: bool,
    ) -> Result<CommentsPage, Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct NextBody {
            context: Context,
            video_id: String,
            is_audio_only: bool,
        }
        let tabs = self
            .comments_send(client, as_account, |context| NextBody {
                context,
                video_id: video_id.to_owned(),
                is_audio_only: true,
            })
            .await?;
        let Some(token) = comments::parse_comments_token(&tabs) else {
            return Ok(CommentsPage::disabled());
        };
        let value = self.next_continuation(client, &token, as_account).await?;
        Ok(comments::parse_comments_page(&value, true))
    }

    /// The next page of comments, or another sort (the header's sort entries carry tokens).
    /// `as_account` is how the page that issued `token` was read; a refusal is not retried
    /// anonymously.
    pub async fn comments_continuation(
        &self,
        client: &YouTubeClient,
        token: &str,
        as_account: bool,
    ) -> Result<CommentsPage, Error> {
        let value = self.next_continuation(client, token, as_account).await?;
        // A sort switch answers with a header and a body, a page with the body alone.
        let mut page = comments::parse_comments_page(&value, false);
        page.read_as_account = as_account;
        Ok(page)
    }

    /// One page of a thread's replies, via the token on the thread (or on the previous page's
    /// "Show more replies"). `as_account` and refusals as for [`Self::comments_continuation`].
    pub async fn comment_replies(
        &self,
        client: &YouTubeClient,
        token: &str,
        as_account: bool,
    ) -> Result<CommentReplies, Error> {
        let value = self.next_continuation(client, token, as_account).await?;
        Ok(comments::parse_comment_replies(&value))
    }

    /// Like, unlike, dislike or undislike: replays the comment's own toolbar token, through the
    /// ordinary path like `rate`. Needs `STATUS_SUCCEEDED` ([`answer_verdict`]).
    pub async fn comment_action(
        &self,
        client: &YouTubeClient,
        token: &str,
        kind: &'static str,
    ) -> Result<(), Error> {
        self.send_action(client, token, kind, false).await.map(|_| ())
    }

    /// [`Self::comment_action`] and a delete. `missing_ok` accepts an answer with no status (a
    /// delete's). Returns the answer.
    pub(super) async fn send_action(
        &self,
        client: &YouTubeClient,
        token: &str,
        kind: &'static str,
        missing_ok: bool,
    ) -> Result<serde_json::Value, Error> {
        #[derive(Serialize)]
        struct ActionBody {
            context: Context,
            actions: Vec<String>,
        }
        let body =
            ActionBody { context: self.context_for(client), actions: vec![token.to_owned()] };
        let value = self.post(COMMENT_ACTION_PATH, client, &body, true).await?;
        accept_answer(kind, value, missing_ok)
    }

    /// Replays a write command from a signed-in read, with `text` in the command's text field.
    /// `replayable` writes (edit, delete) use `post`; the others use [`InnerTube::post_write`]. A
    /// 404 on a delete is success (`Null`). Returns the answer.
    pub async fn comment_write(
        &self,
        client: &YouTubeClient,
        command: &WriteCommand,
        text: Option<&str>,
        replayable: bool,
    ) -> Result<serde_json::Value, Error> {
        let kind = command.log_kind();
        let (path, body) = match command {
            WriteCommand::Action(token) => {
                return match self.send_action(client, token, kind, true).await {
                    // A token replay is a delete: a 404 means it is already gone.
                    Err(e) if e.is_not_found() => Ok(serde_json::Value::Null),
                    other => other,
                };
            }
            WriteCommand::Endpoint { path, payload, text_field, .. } => {
                if !crate::models::comment_write::is_plain_comment_path(path) {
                    tracing::debug!(kind, "comment write refused: not a plain comment path");
                    return Err(Error::Other("Not a comment path.".into()));
                }
                let mut body = serde_json::Map::new();
                body.insert("context".into(), serde_json::to_value(self.context_for(client))?);
                for (key, value) in payload {
                    // What the server issued never replaces the context.
                    body.entry(key.clone()).or_insert_with(|| value.clone());
                }
                if let Some(text) = text {
                    body.insert((*text_field).into(), text.into());
                }
                (path.as_str(), serde_json::Value::Object(body))
            }
        };
        let value = if replayable {
            self.post(path, client, &body, true).await?
        } else {
            self.post_write(path, client, &body, true).await?
        };
        accept_answer(kind, value, true)
    }

    /// Whether a comments request can go out as the account right now.
    pub(super) fn can_read_as_account(&self, client: &YouTubeClient) -> bool {
        client.login_supported && self.is_logged_in()
    }

    /// One comments `next` request, as the account through [`InnerTube::post_no_heal`] or
    /// anonymously. An account request with nobody signed in is an error, never an anonymous one.
    pub(super) async fn comments_send<B: Serialize>(
        &self,
        client: &YouTubeClient,
        as_account: bool,
        build: impl Fn(Context) -> B,
    ) -> Result<serde_json::Value, Error> {
        if as_account {
            if !self.can_read_as_account(client) {
                return Err(Error::AccountChanged);
            }
            self.post_no_heal("next", client, &build(self.context_for(client)), true).await
        } else {
            self.post("next", client, &build(self.context_anonymous(client)), false).await
        }
    }
}
