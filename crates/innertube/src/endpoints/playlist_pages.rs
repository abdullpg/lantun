//! Reading a playlist and all of its pages.

use super::*;

impl InnerTube {
    /// A playlist or album page by browseId (`VL…` / `MPRE…`). context/08.
    ///
    /// `sort` asks YouTube to order the tracks — see `PlaylistSort::params`. Passing `None` gets
    /// whatever order the account already has the list in, which is the one thing a fresh visit
    /// wants: it is what YouTube Music would show.
    pub async fn playlist(
        &self,
        client: &YouTubeClient,
        browse_id: &str,
        sort: Option<(PlaylistSort, bool)>,
    ) -> Result<PlaylistPage, Error> {
        let params = sort.map(|(s, desc)| s.params(desc));
        let value = self.browse(client, Some(browse_id), params).await?;
        if let Some(show) = browse::podcast_show_id(browse_id, &value) {
            let value = self.browse(client, Some(&show), params).await?;
            return Ok(browse::parse_playlist(&value));
        }
        Ok(browse::parse_playlist(&value))
    }

    /// Next page of playlist tracks via a continuation token. context/08.
    pub async fn playlist_continuation(
        &self,
        client: &YouTubeClient,
        token: &str,
    ) -> Result<PlaylistContinuation, Error> {
        let value = self.browse_continuation(client, token).await?;
        Ok(browse::parse_playlist_continuation(&value))
    }

    /// The next page of playlist tracks plus, while `total` says the list runs that far, the pages
    /// after it, requested together (#536). Those are asked for by position (`ctoken::at`), so
    /// walking a long list takes a quarter of the round trips: past page 1, a 2,000-track playlist
    /// is 5 instead of 19.
    ///
    /// Answers what `playlist_continuation` would after walking the same pages: their rows in order
    /// and the last one's token. A built page that does not carry on from the one before is
    /// dropped along with everything after it, so the worst case is the old one page per call.
    pub async fn playlist_pages(
        &self,
        client: &YouTubeClient,
        token: &str,
        total: usize,
    ) -> Result<PlaylistContinuation, Error> {
        let start = ctoken::position(token).filter(|_| !AHEAD_OFF.load(Ordering::Relaxed));
        let built: Vec<(u64, String)> = start
            .into_iter()
            .flat_map(|s| (1..PAGES_AHEAD).map(move |k| s + k * PAGE_ROWS))
            .take_while(|p| *p < total as u64)
            .filter_map(|p| Some((p, ctoken::at(token, p)?)))
            .collect();
        let (first, rest) = tokio::join!(
            self.playlist_continuation(client, token),
            join_all(built.iter().map(|(_, t)| self.playlist_continuation(client, t)))
        );
        let mut out = first?;
        for ((at, _), page) in built.iter().zip(rest) {
            let joined = match page {
                Ok(page) => join_page(&mut out, *at, page),
                // ponytail: a timeout counts too, and only costs the speed-up for the session.
                Err(e) => Err(e.to_string()),
            };
            match joined {
                Ok(true) => {}
                Ok(false) => break,
                Err(why) => {
                    tracing::warn!(
                        "playlist page built for position {at} did not join up ({why}), \
                         walking one page at a time from now on"
                    );
                    AHEAD_OFF.store(true, Ordering::Relaxed);
                    break;
                }
            }
        }
        Ok(out)
    }

    /// Suggestions for a playlist you own (#395). `token` is the page's `suggestions`, a previous
    /// batch's `refresh`, or `None` when the page offered no shelf.
    ///
    /// YouTube Music's own shelf first. It answers nothing at all for a playlist past 100 tracks
    /// (a Premium promo and no rows, checked live on a 122- and a 189-track one, 2026-10-11), so an
    /// empty shelf, or none, falls back to the playlist's radio. That barely repeats the playlist
    /// (5 of 49 rows on the 122-track one), and the caller drops those few. YouTube's picks, not
    /// rows the user asked for, so the blocklist and "hide music videos" apply to both.
    pub async fn playlist_suggestions(
        &self,
        client: &YouTubeClient,
        playlist_id: &str,
        token: Option<&str>,
    ) -> Result<PlaylistSuggestions, Error> {
        let after = match token.map(|t| (t, t.strip_prefix(RADIO_MARK))) {
            Some((_, Some(video))) => Some(video).filter(|v| !v.is_empty()),
            Some((shelf, None)) => {
                let value = self.browse_continuation(client, shelf).await?;
                let mut batch = browse::parse_playlist_suggestions(&value);
                self.drop_video_songs(&mut batch.items);
                self.drop_blocked_songs(&mut batch.items, None);
                if !batch.items.is_empty() {
                    // A shelf with no Refresh of its own hands the next one to the radio.
                    batch.refresh.get_or_insert_with(|| RADIO_MARK.to_owned());
                    return Ok(batch);
                }
                None
            }
            None => None,
        };
        // The radio continues past a window the way autoplay extends one: ask again from its last
        // track (`extend_queue_radio`).
        let radio = format!("RDAMPL{}", playlist_id.strip_prefix("VL").unwrap_or(playlist_id));
        let next = self.next(client, after, Some(&radio)).await?;
        Ok(PlaylistSuggestions {
            refresh: next.items.last().map(|s| format!("{RADIO_MARK}{}", s.video_id)),
            items: next.items,
        })
    }
}

/// Pages `playlist_pages` has in flight at once: the real one and the ones built from it.
/// ponytail: small and fixed on purpose. These are the requests a walk makes anyway, only
/// overlapping, and a bigger burst looks more like a bot.
pub(super) const PAGES_AHEAD: u64 = 4;

/// Rows on one playlist page. A page spans at least this many positions (more where YouTube skips
/// rows), so pages built this far apart overlap a little and never leave a gap.
pub(super) const PAGE_ROWS: u64 = 100;

/// Set once a built page fails to join up, and never cleared: the rest of the session walks one
/// page at a time, as before #536.
/// ponytail: process-wide, so one odd playlist turns it off for all of them until a restart.
pub(super) static AHEAD_OFF: AtomicBool = AtomicBool::new(false);

/// Starts a `PlaylistSuggestions::refresh` that continues the playlist's radio rather than YouTube's
/// own shelf, followed by the track the next window starts from (nothing: from the top). A shelf
/// token is base64, so it can never start with this.
pub(super) const RADIO_MARK: &str = "radio:";

// Playlist edit/delete want the raw playlistId; browse gives it `VL`-prefixed. context/01.
pub(super) fn strip_vl(id: &str) -> &str {
    id.strip_prefix("VL").unwrap_or(id)
}
