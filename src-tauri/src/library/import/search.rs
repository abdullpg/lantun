//! Finding one track or album, with its cached answer.

use super::*;

/// Search for one track: songs first, then videos when no song is even a plausible guess
/// (covers, live sets and releases that never got an official upload only exist as videos; the
/// video search answers nothing when the user hides music videos). Best first, at most six.
pub(super) async fn search(
    state: &AppState,
    gen: Option<u64>,
    src: &SourceTrack,
) -> Result<Vec<(f64, SongItem)>, Halt> {
    let client = metadata_client(state).map_err(Halt::Failed)?;
    let q = query(src);
    let mut out = Vec::new();
    before_youtube(state, gen, Ask::Search).await?;
    let songs = state.it.search_songs(client, &q, false).await.map_err(|e| halt_for(state, e))?;
    rank(src, songs.items, &mut out);
    if out.iter().all(|(s, _)| *s < CHECK) {
        before_youtube(state, gen, Ask::Search).await?;
        // A failed fallback is a failed search: read as "not found", it would be cached for a week.
        let videos = state.it.search_videos(client, &q).await.map_err(|e| halt_for(state, e))?;
        rank(src, videos.items, &mut out);
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.truncate(6);
    Ok(out)
}

// --- rows and the cache --------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Pending,
    Matched,
    Check,
    Missing,
}

impl Tier {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Tier::Pending => "pending",
            Tier::Matched => "matched",
            Tier::Check => "check",
            Tier::Missing => "missing",
        }
    }

    pub(super) fn parse(s: &str) -> Option<Tier> {
        Some(match s {
            "matched" => Tier::Matched,
            "check" => Tier::Check,
            "missing" => Tier::Missing,
            _ => return None,
        })
    }
}

/// A song YouTube Music didn't have a week ago may be there now.
pub(super) const MISSING_TTL: i64 = 7 * 86_400;

pub(super) type Answer = (Tier, Option<SongItem>, Vec<SongItem>);

pub(super) fn cached(state: &AppState, key: &str) -> Option<Answer> {
    let m = state.db.get_import_match(key)?;
    let tier = Tier::parse(&m.tier)?;
    if tier == Tier::Missing && !m.manual && now_secs() - m.updated_at > MISSING_TTL {
        return None;
    }
    let pick: Option<SongItem> = m.song_json.and_then(|j| serde_json::from_str(&j).ok());
    // A row whose song no longer parses (a `SongItem` shape change) is asked again.
    if tier != Tier::Missing && pick.is_none() {
        return None;
    }
    let candidates =
        m.candidates_json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    Some((tier, pick, candidates))
}

pub(super) fn remember(
    state: &AppState,
    key: &str,
    (tier, pick, candidates): &Answer,
    manual: bool,
) {
    let song_json = pick.as_ref().and_then(|p| serde_json::to_string(p).ok());
    let candidates_json = (*tier != Tier::Matched && !candidates.is_empty())
        .then(|| serde_json::to_string(candidates).ok())
        .flatten();
    state.db.put_import_match(
        key,
        &ImportMatch {
            video_id: pick.as_ref().map(|p| p.video_id.clone()),
            song_json,
            tier: tier.as_str().to_owned(),
            candidates_json,
            manual,
            updated_at: now_secs(),
        },
    );
}

pub(super) async fn find_album(
    state: &AppState,
    want: &SavedAlbum,
) -> Result<Option<BrowseItem>, Halt> {
    let client = metadata_client(state).map_err(Halt::Failed)?;
    let q = format!("{} {}", want.title, want.artist);
    before_youtube(state, None, Ask::Search).await?;
    let cards =
        state.it.search_cards(client, q.trim(), "albums").await.map_err(|e| halt_for(state, e))?;
    Ok(cards
        .into_iter()
        .map(|c| (album_score(want, &c), c))
        .filter(|(s, _)| *s >= 0.75)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| c))
}

// --- Spotify links anywhere ----------------------------------------------------------------------

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Resolved {
    Song {
        song: Box<SongItem>,
    },
    Album {
        id: String,
    },
    Artist {
        id: String,
    },
    /// A playlist is imported, not opened: the UI takes it to the import dialog.
    Playlist,
}

/// What a pasted Spotify link is on YouTube Music: the song a track link plays, the album or
/// artist page an album or artist link opens. Its searches are paced and budgeted like an
/// import's: someone pasting links one after another is the same traffic.
pub async fn resolve(state: &AppState, link: &str) -> Result<Resolved, String> {
    let (kind, id) = spotify::parse_link(link).ok_or("not_spotify")?;
    match kind {
        LinkKind::Playlist => Ok(Resolved::Playlist),
        LinkKind::Track => {
            let track = spotify::read_track(&id).await?;
            let k = key(&track);
            let answer = match cached(state, &k) {
                Some(a) => a,
                None => {
                    let a = classify(search(state, None, &track).await.map_err(Halt::code)?);
                    remember(state, &k, &a, false);
                    a
                }
            };
            answer
                .1
                .map(|song| Resolved::Song { song: Box::new(song) })
                .ok_or_else(|| "not_found".into())
        }
        LinkKind::Album => {
            let (title, artist) = spotify::read_name(kind, &id).await?;
            let want = SavedAlbum { title, artist: artist.unwrap_or_default() };
            let card = find_album(state, &want).await.map_err(Halt::code)?.ok_or("not_found")?;
            Ok(Resolved::Album { id: card.id })
        }
        LinkKind::Artist => {
            let (name, _) = spotify::read_name(kind, &id).await?;
            let client = metadata_client(state)?;
            before_youtube(state, None, Ask::Search).await.map_err(Halt::code)?;
            let cards = state
                .it
                .search_cards(client, &name, "artists")
                .await
                .map_err(|e| halt_for(state, e).code())?;
            let want = norm(&name);
            let card = cards
                .iter()
                .find(|c| norm(&c.title) == want)
                .or_else(|| cards.first())
                .ok_or("not_found")?;
            Ok(Resolved::Artist { id: card.id.clone() })
        }
    }
}
