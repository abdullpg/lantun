//! Search and suggestions.

use super::*;

/// Search filter params (opaque base64). context/08.
pub const FILTER_SONG: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D";
pub const FILTER_VIDEO: &str = "EgWKAQIQAWoKEAkQChAFEAMQBA%3D%3D";
pub const FILTER_ALBUM: &str = "EgWKAQIYAWoKEAkQChAFEAMQBA%3D%3D";
pub const FILTER_ARTIST: &str = "EgWKAQIgAWoKEAkQChAFEAMQBA%3D%3D";
/// YouTube's (not YouTube Music's) search filter for broadcasts on air. Only the WEB client's
/// search understands it.
pub const FILTER_LIVE_NOW: &str = "EgJAAQ%3D%3D";
pub const FILTER_COMMUNITY_PLAYLIST: &str = "EgeKAQQoAEABagoQAxAEEAoQCRAF";

impl InnerTube {
    /// Raw `search` POST. `params` = a filter (None = the mixed, unfiltered search). context/08.
    ///
    /// `record_history` decides whether the request carries the account at all. A signed-in
    /// `search` is written to the account's YouTube search history, and the typeahead fires one
    /// per debounce, so every half-typed prefix used to show up later in YouTube's and YTM's own
    /// search box (#203). Only the query the user actually submitted passes `true`; a preview goes
    /// out with no cookie and no `onBehalfOfUser`, which YouTube cannot attribute to anyone.
    /// Nothing is lost by that: a search response carries no per-account field, not even
    /// `likeStatus`, so the anonymous rows are the same rows minus personalised ranking.
    pub(super) async fn search_raw(
        &self,
        client: &YouTubeClient,
        query: &str,
        params: Option<&str>,
        record_history: bool,
    ) -> Result<serde_json::Value, Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct SearchBody {
            context: Context,
            query: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            params: Option<String>,
        }
        let body = SearchBody {
            context: if record_history {
                self.context_for(client)
            } else {
                self.context_anonymous(client)
            },
            query: query.to_owned(),
            params: params.map(str::to_owned),
        };
        self.post("search", client, &body, /* set_login */ record_history).await
    }

    // --- "hide music videos" (user setting, off by default) ------------------------------------
    //
    // Gated at the fetch boundary rather than at each queue/search call site: every consumer
    // inherits it and there is no second policy to keep in sync. A row is a video when YouTube's
    // own `musicVideoType` says so (see `metadata::is_video_row`) — never by matching the title.

    pub(super) fn drop_video_songs(&self, items: &mut Vec<SongItem>) {
        if self.hide_videos() {
            items.retain(|i| !i.is_video);
        }
    }

    pub(super) fn drop_video_cards(&self, items: &mut Vec<BrowseItem>) {
        if self.hide_videos() {
            items.retain(|i| !i.is_video);
        }
    }

    // --- blocked artists (user list, empty by default) -----------------------------------------
    //
    // Same boundary and the same reason as "hide music videos", but a narrower set of surfaces:
    // only what YouTube generates. A playlist, an album, a search and the history are things the
    // user asked for by name, and silently dropping rows out of them is a bug, not a feature.
    // See plan 046.

    pub(super) fn drop_blocked_songs(&self, items: &mut Vec<SongItem>, keep: Option<&str>) {
        blocklist::retain_songs(items, &self.blocked(), keep);
    }

    pub(super) fn drop_blocked_cards(&self, items: &mut Vec<BrowseItem>) {
        blocklist::retain_cards(items, &self.blocked());
    }

    /// Search songs only (`FILTER_SONG`). context/08.
    pub async fn search_songs(
        &self,
        metadata_client: &YouTubeClient,
        query: &str,
        record_history: bool,
    ) -> Result<SearchResult, Error> {
        let value =
            self.search_raw(metadata_client, query, Some(FILTER_SONG), record_history).await?;
        let mut r = metadata::parse_search(&value);
        self.drop_video_songs(&mut r.items);
        Ok(r)
    }

    /// Search video uploads only (`FILTER_VIDEO`): the covers, live sets and remixes that never
    /// got an official release, which `FILTER_SONG` cannot return by definition (#209, #266).
    /// context/08.
    pub async fn search_videos(
        &self,
        metadata_client: &YouTubeClient,
        query: &str,
    ) -> Result<SearchResult, Error> {
        // Not a filter on the rows, a refusal to ask: with music videos hidden there is no such
        // thing as a video search, and the caller's shelf disappears on an empty list.
        if self.hide_videos() {
            return Ok(SearchResult { items: Vec::new() });
        }
        // No history: the search page already recorded this query with its other two searches.
        let value = self.search_raw(metadata_client, query, Some(FILTER_VIDEO), false).await?;
        Ok(metadata::parse_search(&value))
    }

    /// Unfiltered search → categorized sections (top / songs / albums / artists / playlists).
    pub async fn search_all(
        &self,
        client: &YouTubeClient,
        query: &str,
        record_history: bool,
    ) -> Result<SearchResults, Error> {
        let value = self.search_raw(client, query, None, record_history).await?;
        let mut r = browse::parse_search_all(&value);
        self.drop_video_cards(&mut r.top);
        self.drop_video_cards(&mut r.songs);
        Ok(r)
    }

    /// Typeahead for the search field and Ctrl+K: query completions plus a few matching songs,
    /// artists and albums. context/08.
    ///
    /// Sent with the account, unlike a preview `search` (#203): this is the request YTM's own
    /// search box sends signed in on every keystroke, so it is not written to search history, and
    /// the account is what ranks the user's own listening first and returns their past searches.
    pub async fn search_suggestions(
        &self,
        client: &YouTubeClient,
        input: &str,
    ) -> Result<SearchSuggestions, Error> {
        #[derive(Serialize)]
        struct Body {
            context: Context,
            input: String,
        }
        let path = "music/get_search_suggestions";
        let body = Body { context: self.context_for(client), input: input.to_owned() };
        let value = self.post(path, client, &body, true).await?;
        let mut r = browse::parse_search_suggestions(&value);
        // Some accounts get nothing here for any search, where the same question without the
        // account is answered.
        if r.queries.is_empty() && r.items.is_empty() && self.is_logged_in() {
            tracing::info!("no search suggestions for this account, asking without it");
            let body = Body { context: self.context_anonymous(client), input: input.to_owned() };
            if let Ok(value) = self.post(path, client, &body, false).await {
                r = browse::parse_search_suggestions(&value);
            }
        }
        self.drop_video_cards(&mut r.items);
        Ok(r)
    }

    /// Filtered card search for a "Show more" page. `category` ∈ albums / artists / playlists.
    pub async fn search_cards(
        &self,
        client: &YouTubeClient,
        query: &str,
        category: &str,
    ) -> Result<Vec<BrowseItem>, Error> {
        let filter = match category {
            "albums" => FILTER_ALBUM,
            "artists" => FILTER_ARTIST,
            "playlists" => FILTER_COMMUNITY_PLAYLIST,
            other => return Err(Error::Other(format!("unknown search category: {other}"))),
        };
        // No history: "Show more" repeats the query the search page already recorded.
        let value = self.search_raw(client, query, Some(filter), false).await?;
        Ok(browse::parse_search_cards(&value))
    }

    /// The raw `search` / `browse` responses, for the live smoke tests only (feature-gated, never
    /// built into the app). Diagnosing a menu shape needs the JSON before the parsers drop it.
    #[cfg(feature = "integration-tests")]
    pub async fn search_json(
        &self,
        client: &YouTubeClient,
        query: &str,
        params: Option<&str>,
    ) -> Result<serde_json::Value, Error> {
        self.search_raw(client, query, params, false).await
    }
}
