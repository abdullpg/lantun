use super::{
    adopt_playlist_twins, adopt_twin, append_page, backfill_metadata, cache_horizon,
    drop_duplicates, enqueue_at, format_duration, freshen, get_url, guest_insert_index, guest_row,
    history_threshold, interleave_suggestions, is_mix, karaoke_prepare_request, link_status,
    loading_current, loudness_gain, merge_radio, next_index, parse_duration_ms,
    persist_fingerprint, playlist_context, prefer_version, prev_track_title, put_url,
    queue_fingerprint, radio_seed_for, remote_list, remote_queue_json, retain_upcoming,
    shuffle_new_queue, shuffle_upcoming, splice_radio_into, suggestion_anchor, swap_version,
    trim_played, twin_position, unshuffled, upcoming_queued, LoadInFlight, QueueState, RepeatMode,
    Shuffle, VideoUrls, KEEP_PLAYED, LOCAL_PLAYLIST_PREFIX, MAX_BOOST_DB, MAX_STARVE_RELOADS,
};
use std::sync::atomic::{AtomicU64, Ordering};

/// Add account must not carry the signed-in account's channel onto the new one: forced through
/// `account_menu` with the other account's cookie, YouTube answers 400. Its own choice, the
/// active one's or a saved row's, is what a sign-in keeps.
#[test]
fn a_sign_in_keeps_only_its_own_accounts_channel() {
    use crate::db::{account_key, Db, StoredAccount};
    let db = Db::open(std::path::Path::new(":memory:")).unwrap();
    let (a, b, c) = ("SID=1; SAPISID=aaa", "SID=2; SAPISID=bbb", "SID=3; SAPISID=ccc");
    db.set_setting("active_account", &account_key(a).unwrap());
    db.set_setting("data_sync_id", "A-channel");
    db.upsert_account(&StoredAccount {
        id: account_key(b).unwrap(),
        session_cookie: b.into(),
        data_sync_id: None,
        selected_identity_json: Some(r#"{"data_sync_id":"B-brand","name":"B"}"#.into()),
        account_json: None,
        visitor_data: None,
        added_at: 1,
    })
    .unwrap();
    // The active account signing in again keeps its channel.
    assert_eq!(super::persisted_choice(&db, a).1.as_deref(), Some("A-channel"));
    // An account saved before gets its own back.
    assert_eq!(super::persisted_choice(&db, b).1.as_deref(), Some("B-brand"));
    // A new one starts with nobody's.
    let (identity, id) = super::persisted_choice(&db, c);
    assert!(identity.is_none() && id.is_none());
}

/// The whole point of the video-URL map is answering a reopen without a round trip, so a live
/// entry has to hit and a stale one has to miss. Getting the second one wrong hands the proxy a
/// dead googlevideo link for hours.
#[test]
fn swap_version_goes_both_ways() {
    let mut it = innertube::SongItem {
        video_id: "audio".into(),
        counterpart: Some("video".into()),
        thumbnail: Some("cover".into()),
        counterpart_thumbnail: Some("frame".into()),
        counterpart_segments: vec![seg(0, 5477, 484451)],
        ..Default::default()
    };
    assert!(swap_version(&mut it));
    assert_eq!((it.video_id.as_str(), it.counterpart.as_deref()), ("video", Some("audio")));
    assert!(it.is_video);
    assert_eq!(it.thumbnail.as_deref(), Some("frame"));
    assert_eq!(it.counterpart_segments, [seg(5477, 0, 484451)]);
    assert!(swap_version(&mut it));
    assert_eq!((it.video_id.as_str(), it.counterpart.as_deref()), ("audio", Some("video")));
    assert!(!it.is_video);
    assert_eq!(it.thumbnail.as_deref(), Some("cover"));
    assert_eq!(it.counterpart_segments, [seg(0, 5477, 484451)]);
    // An album row knows no art for its twin: it keeps its own rather than losing it.
    let mut album = innertube::SongItem {
        video_id: "audio".into(),
        counterpart: Some("video".into()),
        thumbnail: Some("cover".into()),
        ..Default::default()
    };
    assert!(swap_version(&mut album));
    assert_eq!(album.thumbnail.as_deref(), Some("cover"));
    // Nothing to switch to: the row is left exactly as it was.
    let mut lone = innertube::SongItem { video_id: "a".into(), ..Default::default() };
    assert!(!swap_version(&mut lone));
    assert_eq!(lone.video_id, "a");
}

fn seg(start_ms: i64, twin_start_ms: i64, duration_ms: i64) -> innertube::Segment {
    innertube::Segment { start_ms, twin_start_ms, duration_ms }
}

// The Mirrors pair from #520: the song starts 5.477 s into the video.
#[test]
fn a_switch_lands_on_the_same_moment_of_the_other_version() {
    let video = [seg(5477, 0, 484451)];
    let song = [seg(0, 5477, 484451)];
    assert_eq!(twin_position(100.0, &video), 94.523);
    assert_eq!(twin_position(94.523, &song), 100.0); // and back
    assert_eq!(twin_position(3.0, &video), 0.0); // still in the intro: the song's start
    assert_eq!(twin_position(42.0, &[]), 42.0); // no segmentMap: the same timestamp
}

// "Locked Away" from #535: the video breaks between 1:49.1 and 2:03.6, so a switch after the
// break is 14.5 s further along than the intro alone says.
#[test]
fn a_switch_maps_through_every_segment() {
    let song = [seg(0, 22698, 86438), seg(86439, 123644, 141061)];
    let video = [seg(22698, 0, 86438), seg(123644, 86439, 141061)];
    assert_eq!(twin_position(60.0, &song), 82.698);
    assert_eq!(twin_position(150.0, &song), 187.205); // the first segment alone: 172.698
    assert_eq!(twin_position(187.205, &video), 150.0);
    assert_eq!(twin_position(10.0, &video), 0.0); // the intro: the song's start
    assert_eq!(twin_position(115.0, &video), 86.439); // the break: where the song picks up
    assert_eq!(twin_position(265.5, &video), 227.5); // the outro: the song's end
}

#[test]
fn a_twin_is_adopted_only_by_a_row_without_one() {
    let twin = innertube::SongItem {
        video_id: "v".into(),
        counterpart: Some("s".into()),
        counterpart_thumbnail: Some("cover".into()),
        counterpart_segments: vec![seg(5477, 0, 484451)],
        ..Default::default()
    };
    let mut row = innertube::SongItem { video_id: "v".into(), ..Default::default() };
    assert!(adopt_twin(&mut row, &twin));
    assert_eq!(row.counterpart_thumbnail.as_deref(), Some("cover"));
    assert_eq!(row.counterpart_segments, [seg(5477, 0, 484451)]);
    // A row that already knows its twin (an album swap, an earlier answer) keeps it.
    assert!(!adopt_twin(&mut row, &innertube::SongItem::default()));
    let other = innertube::SongItem { counterpart: Some("x".into()), ..Default::default() };
    assert!(!adopt_twin(&mut row, &other));
    assert_eq!(row.counterpart.as_deref(), Some("s"));
    // An album row knows its twin from the album page, without art or segments: the same
    // twin fills them in, once.
    let mut album = innertube::SongItem {
        video_id: "v".into(),
        counterpart: Some("s".into()),
        ..Default::default()
    };
    assert!(adopt_twin(&mut album, &twin));
    assert_eq!(album.counterpart_thumbnail.as_deref(), Some("cover"));
    assert_eq!(album.counterpart_segments, [seg(5477, 0, 484451)]);
    assert!(!adopt_twin(&mut album, &twin));
}

// #542: the reporter's two-entry playlist. Zoo's entry reached the queue as the song, which the
// bare `/next` paired with its main video; The Fox's as the video the playlist holds, which
// nothing paired. The playlist's pairs win, whichever side the row is on.
#[test]
fn a_playlist_twin_replaces_the_bare_one_from_either_side() {
    let pair = |song: &str, video: &str| innertube::SongItem {
        video_id: song.into(),
        thumbnail: Some(format!("{song}-cover")),
        counterpart: Some(video.into()),
        counterpart_thumbnail: Some(format!("{video}-frame")),
        ..Default::default()
    };
    let pairs = [pair("zoo", "zoo-playlist-video"), pair("fox", "fox-video")];
    let mut rows = [
        innertube::SongItem {
            counterpart: Some("zoo-main-video".into()),
            counterpart_thumbnail: Some("main-frame".into()),
            counterpart_segments: vec![seg(0, 5000, 1000)],
            ..pair("zoo", "zoo-main-video")
        },
        innertube::SongItem { video_id: "fox-video".into(), is_video: true, ..Default::default() },
        innertube::SongItem { video_id: "elsewhere".into(), ..Default::default() },
    ];
    assert!(adopt_playlist_twins(rows.iter_mut(), &pairs));
    assert_eq!(rows[0].counterpart.as_deref(), Some("zoo-playlist-video"));
    assert_eq!(rows[0].counterpart_thumbnail.as_deref(), Some("zoo-playlist-video-frame"));
    assert!(rows[0].counterpart_segments.is_empty(), "the old video's segments went with it");
    assert_eq!(rows[1].counterpart.as_deref(), Some("fox"));
    assert_eq!(rows[1].counterpart_thumbnail.as_deref(), Some("fox-cover"));
    assert_eq!(rows[2].counterpart, None);
    // A second answer with the same pairs changes nothing.
    assert!(!adopt_playlist_twins(rows.iter_mut(), &pairs));
}

#[test]
fn only_a_youtube_playlist_is_asked_for_its_twins() {
    assert_eq!(playlist_context(Some("VLPLCruHskPLraU")).as_deref(), Some("PLCruHskPLraU"));
    assert_eq!(playlist_context(Some("LM")).as_deref(), Some("LM"));
    assert_eq!(playlist_context(Some("VLRDCLAK5uy_x")), None);
    assert_eq!(playlist_context(Some("OLAK5uy_album")), None);
    assert_eq!(playlist_context(Some(&format!("{LOCAL_PLAYLIST_PREFIX}1"))), None);
    assert_eq!(playlist_context(None), None);
}

// A video that reorders the song's parts would swap into segments out of order.
#[test]
fn swapped_segments_stay_in_order() {
    let mut it = innertube::SongItem {
        video_id: "v".into(),
        counterpart: Some("s".into()),
        counterpart_segments: vec![seg(0, 50000, 10000), seg(20000, 0, 10000)],
        ..Default::default()
    };
    assert!(swap_version(&mut it));
    assert_eq!(it.counterpart_segments, [seg(0, 20000, 10000), seg(50000, 0, 10000)]);
}

#[test]
fn prefer_version_only_moves_rows_off_the_wanted_side() {
    let mut it = innertube::SongItem {
        video_id: "audio".into(),
        counterpart: Some("video".into()),
        ..Default::default()
    };
    assert!(!prefer_version(&mut it, false));
    assert!(prefer_version(&mut it, true));
    assert_eq!(it.video_id, "video");
    assert!(!prefer_version(&mut it, true));
    assert!(prefer_version(&mut it, false));
    assert_eq!(it.video_id, "audio");
    // A music video with nothing to switch to stays a video.
    let mut lone =
        innertube::SongItem { video_id: "v".into(), is_video: true, ..Default::default() };
    assert!(!prefer_version(&mut lone, false));
}

#[test]
fn a_cached_video_url_lives_then_expires() {
    let mut map = VideoUrls::new();
    let t0 = 1_700_000_000;
    put_url(&mut map, "abc", "https://example.invalid/v".into(), t0);
    assert_eq!(get_url(&map, "abc", t0 + 60).as_deref(), Some("https://example.invalid/v"));
    assert_eq!(get_url(&map, "abc", t0 + 5 * 60 * 60), None, "past the TTL, must miss");
    assert_eq!(get_url(&map, "nope", t0).as_deref(), None);
}

/// The play threshold decides whether a play ever reaches YouTube's history or On Repeat, and
/// the two ends are the ones that bite: a track whose duration mpv hasn't reported yet must not
/// count instantly, and a long track must not need half an hour.
#[test]
fn a_play_counts_halfway_in_or_at_thirty_seconds() {
    assert_eq!(history_threshold(0.0), 30.0, "unknown duration falls back to the full 30s");
    assert_eq!(history_threshold(40.0), 20.0, "short track: halfway");
    assert_eq!(history_threshold(600.0), 30.0, "long track: capped, not five minutes");
}

/// The cap is a clear, not an eviction, so the ninth insert leaves exactly one entry.
#[test]
fn the_video_url_map_clears_at_its_cap() {
    let mut map = VideoUrls::new();
    for i in 0..9 {
        put_url(&mut map, &format!("id{i}"), "u".into(), 0);
    }
    assert_eq!(map.len(), 1);
    assert!(get_url(&map, "id8", 0).is_some(), "the newest insert survives the clear");
}

#[test]
fn remote_list_keeps_the_tapped_row_and_drops_local_files() {
    let row = |id: &str| innertube::SongItem { video_id: id.into(), ..Default::default() };
    let items = vec![row("aaaaaaaaaaa"), row("/music/x.flac"), row("bbbbbbbbbbb")];
    let (tracks, start) = remote_list(&items, Some(2));
    let ids: Vec<_> = tracks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["aaaaaaaaaaa", "bbbbbbbbbbb"]);
    assert_eq!(start, Some(1));
    // A long list goes as a window around the tap, which keeps its place in it.
    let many: Vec<_> = (0..1200).map(|i| row(&format!("{i:011}"))).collect();
    let (tracks, start) = remote_list(&many, Some(1000));
    assert_eq!(tracks.len(), 500);
    assert_eq!(tracks[start.unwrap()].id, format!("{:011}", 1000));
    let (tracks, start) = remote_list(&many, None);
    assert_eq!((tracks[0].id.as_str(), start), ("00000000000", None));
}

#[test]
fn queue_fingerprint_tracks_the_rows_not_their_metadata() {
    let row = |id: &str| innertube::SongItem { video_id: id.into(), ..Default::default() };
    let a = vec![row("a"), row("b"), row("c")];
    // Same rows in the same order: the UI already has them.
    assert_eq!(queue_fingerprint(&a), queue_fingerprint(&[row("a"), row("b"), row("c")]));
    // A reorder, an append and a removal all have to be visible.
    assert_ne!(queue_fingerprint(&a), queue_fingerprint(&[row("a"), row("c"), row("b")]));
    assert_ne!(queue_fingerprint(&a), queue_fingerprint(&[row("a"), row("b")]));
    assert_ne!(queue_fingerprint(&a), queue_fingerprint(&[row("a"), row("b"), row("c"), row("d")]));
    // A metadata repair on an existing row does not: it rides on the index event instead.
    let mut patched = a.clone();
    patched[0].duration = Some("3:11".into());
    assert_eq!(queue_fingerprint(&a), queue_fingerprint(&patched));
    // `restore_queue` compares these as strings off disk, not as numbers, so the string form
    // has to discriminate as well as the hash does: a stamp that matched everything would
    // silently re-open the wrong-track gap the stamp exists to close.
    assert_ne!(
        queue_fingerprint(&a).to_string(),
        queue_fingerprint(&[row("a"), row("b")]).to_string()
    );
}

// `move_in_queue` can drag one occurrence of a repeated videoId past the other (a track queued
// twice from two different playlists, say). The panel tells the two rows apart by the fields
// that differ between them, not by videoId alone, so the fingerprint has to as well: otherwise
// the swap is invisible, `emit_queue` stays on the small `queue-index` event, and the drag
// looks like it did nothing.
#[test]
fn queue_fingerprint_distinguishes_same_video_id_rows_by_queue_metadata() {
    let row = |queued_from: Option<&str>| innertube::SongItem {
        video_id: "x".into(),
        queued_from: queued_from.map(Into::into),
        ..Default::default()
    };
    let a = vec![row(Some("Chill Mix")), row(None)];
    let b = vec![row(None), row(Some("Chill Mix"))];
    assert_ne!(queue_fingerprint(&a), queue_fingerprint(&b));

    // Same story for `set_video_id`, the other field that tells apart two occurrences of the
    // same videoId (one came from a playlist page, so it carries a playlistSetVideoId; a
    // second copy queued manually doesn't).
    let row2 = |set_video_id: Option<&str>| innertube::SongItem {
        video_id: "x".into(),
        set_video_id: set_video_id.map(Into::into),
        ..Default::default()
    };
    let c = vec![row2(Some("1")), row2(Some("2"))];
    let d = vec![row2(Some("2")), row2(Some("1"))];
    assert_ne!(queue_fingerprint(&c), queue_fingerprint(&d));
}

// `shuffle_upcoming` only reorders rows after `current`, so toggling shuffle while the last
// track is playing leaves `items` byte-identical: the rows-only `queue_fingerprint` can't see
// it, and `persist_queue`'s dirty check has to cover the rest of what `queue_json` stores or
// the toggle is lost across a restart.
// `queue_index.fp` on disk was written by the fingerprint before `suggested` existed. A queue
// with no suggestion in it has to hash exactly as it did then, or the first launch after the
// update restores a stale pointer.
#[test]
fn queue_fingerprint_is_unchanged_for_queues_saved_before_dynamic_shuffle() {
    use std::hash::{Hash, Hasher};
    let items = vec![
        song("a", None),
        innertube::SongItem { autoplay: true, queued_from: Some("x".into()), ..song("b", None) },
    ];
    let mut h = std::collections::hash_map::DefaultHasher::new();
    items.len().hash(&mut h);
    for i in &items {
        i.video_id.hash(&mut h);
        i.set_video_id.hash(&mut h);
        i.queued.hash(&mut h);
        i.queued_end.hash(&mut h);
        i.queued_from.hash(&mut h);
        i.queued_by.hash(&mut h);
        i.autoplay.hash(&mut h);
    }
    assert_eq!(queue_fingerprint(&items), h.finish());
    let flagged =
        vec![items[0].clone(), innertube::SongItem { suggested: true, ..items[1].clone() }];
    assert_ne!(queue_fingerprint(&items), queue_fingerprint(&flagged));
}

#[test]
fn persist_fingerprint_changes_when_shuffle_toggles_with_identical_items() {
    let mut q = QueueState {
        items: vec![innertube::SongItem { video_id: "a".into(), ..Default::default() }],
        ..QueueState::default()
    };
    let off = persist_fingerprint(&q);
    q.shuffle_orig = Some(q.items.clone());
    let on = persist_fingerprint(&q);
    assert_ne!(off, on);
    // On to dynamic moves no row until the suggestions land, and must still be written.
    q.dynamic = true;
    assert_ne!(on, persist_fingerprint(&q));
}

#[test]
fn durations_round_trip_past_an_hour() {
    assert_eq!(format_duration(191_000), "3:11");
    assert_eq!(format_duration(5_468_000), "1:31:08");
    // The parser is the inverse for both shapes (queue rows persist the string).
    assert_eq!(parse_duration_ms(Some("1:31:08")), 5_468_000);
    assert_eq!(parse_duration_ms(Some("3:11")), 191_000);
}
use std::collections::HashSet;

// `by.is_some()` (a named guest/host add) and a nameless solo add are both manual adds:
// the `queued` marker is what forms the FIFO block, not the name.
fn song(id: &str, by: Option<&str>) -> innertube::SongItem {
    innertube::SongItem {
        video_id: id.into(),
        title: id.into(),
        queued: by.is_some(),
        queued_by: by.map(Into::into),
        ..Default::default()
    }
}

/// #603: a guest counts the rows it was sent, so a local file in the host's queue is skipped,
/// and an id that moved is found where it went.
#[test]
fn a_guest_row_is_counted_as_the_guest_sees_it() {
    let q: Vec<_> = ["aaaaaaaaaaa", "bbbbbbbbbbb", "LOCAL:/x.mp3", "ccccccccccc", "ddddddddddd"]
        .into_iter()
        .map(|id| song(id, None))
        .collect();
    // The guest's queue: b (playing), c, d.
    assert_eq!(guest_row(&q, 1, 0, Some("bbbbbbbbbbb")), Some(1));
    assert_eq!(guest_row(&q, 1, 1, Some("ccccccccccc")), Some(3));
    assert_eq!(guest_row(&q, 1, 2, None), Some(4));
    assert_eq!(guest_row(&q, 1, 3, None), None);
    // A Remove that crossed a reorder: the id wins over the place.
    assert_eq!(guest_row(&q, 1, 1, Some("ddddddddddd")), Some(4));
    // Gone from the queue, or only in the history: nothing.
    assert_eq!(guest_row(&q, 1, 1, Some("zzzzzzzzzzz")), None);
    assert_eq!(guest_row(&q, 1, 1, Some("aaaaaaaaaaa")), None);
}

/// The repair every entry path goes through. Covers the two shapes that reached Last.fm as an
/// artist name: nothing at all (album rows), and a whole display subtitle (song cards, and rows
/// replayed out of On Repeat that were recorded back when the card parser leaked one).
#[test]
fn player_response_repairs_a_missing_or_bogus_artist() {
    let with = |artists: &str, runs: Vec<&str>| innertube::SongItem {
        artists: artists.into(),
        artist_runs: runs
            .into_iter()
            .map(|t| innertube::models::metadata::ArtistRun {
                text: t.into(),
                id: Some("UCstale".into()),
            })
            .collect(),
        ..song("v", None)
    };

    // No artist (an album track) → YouTube's own author.
    let mut it = with("", vec![]);
    backfill_metadata(&mut it, None, Some("Delara"), None, None, None);
    assert_eq!(it.artists, "Delara");

    // A display subtitle that was parsed as the artist → replaced, and the links that pointed
    // at the old text go with it (the UI renders runs instead of `artists` when they exist).
    for bogus in
        ["Miley Cyrus • Plastic Hearts • 2020", "late night slow • 29M views", "Song • Dua Lipa"]
    {
        let mut it = with(bogus, vec![bogus]);
        backfill_metadata(&mut it, None, Some("Dua Lipa"), None, None, None);
        assert_eq!(it.artists, "Dua Lipa", "{bogus} should have been replaced");
        assert!(it.artist_runs.is_empty(), "{bogus}: stale links must not survive the swap");
    }

    // A real artist line is never second-guessed, links included. Collabs use "&" and ",".
    let mut it = with("Nicki Minaj, Ice Spice & Aqua", vec!["Nicki Minaj", " & ", "Aqua"]);
    backfill_metadata(&mut it, None, Some("Nicki Minaj"), None, None, None);
    assert_eq!(it.artists, "Nicki Minaj, Ice Spice & Aqua");
    assert_eq!(it.artist_runs.len(), 3);

    // Nothing to repair with (rustypipe served the stream, or /player had no author) → as-is.
    for author in [None, Some(""), Some("   ")] {
        let mut it = with("", vec![]);
        backfill_metadata(&mut it, None, author, None, None, None);
        assert_eq!(it.artists, "");
    }
}

#[test]
fn player_response_fills_only_a_missing_duration() {
    let mut it = song("v", None);
    backfill_metadata(&mut it, Some("191"), None, None, None, None);
    assert_eq!(it.duration.as_deref(), Some("3:11"));
    // A duration the row already carried wins: it's the length of the cut YouTube listed.
    let mut it = innertube::SongItem { duration: Some("3:02".into()), ..song("v", None) };
    backfill_metadata(&mut it, Some("191"), None, None, None, None);
    assert_eq!(it.duration.as_deref(), Some("3:02"));
    // Junk from the player response can't blank an existing one.
    let mut it = song("v", None);
    backfill_metadata(&mut it, Some("not-a-number"), None, None, None, None);
    assert_eq!(it.duration, None);
}

/// The player view's music-video mode reads this flag, and the rows that reach it are only as
/// good as the parse that built them: a card played from a shelf carries no flag at all, and an
/// album row keeps a `true` after being swapped to its audio id. `/player` settles both ways.
#[test]
fn player_response_settles_whether_the_track_is_a_video() {
    let mut it = song("v", None);
    backfill_metadata(&mut it, None, None, Some(true), None, None);
    assert!(it.is_video);
    // A stale `true` on what YouTube calls an audio track is cleared, not kept: video mode on
    // an art track shows a still image, which is worse than the artwork it replaced.
    backfill_metadata(&mut it, None, None, Some(false), None, None);
    assert!(!it.is_video);
    // Nothing said (rustypipe, or a cached URL) → whatever the row already claimed stands.
    it.is_video = true;
    backfill_metadata(&mut it, None, None, None, None, None);
    assert!(it.is_video);
    // The podcast flag (#500) on the same terms: an episode row stays one when nothing was said.
    it.is_episode = true;
    backfill_metadata(&mut it, None, None, None, None, None);
    assert!(it.is_episode);
    backfill_metadata(&mut it, None, None, None, Some(false), None);
    assert!(!it.is_episode);
}

/// The trim is what keeps an endless radio session from growing the queue (and every emit and
/// every persisted blob with it) forever. Indices are what it can break, so assert on video ids.
#[test]
fn trim_played_keeps_the_history_bounded() {
    let mut items: Vec<_> = (0..300).map(|i| song(&format!("s{i}"), None)).collect();

    // Nothing to drop while the played run is still within the cap.
    let mut short = items[..150].to_vec();
    assert_eq!(trim_played(&mut short, 150, KEEP_PLAYED), 0);
    assert_eq!(short.len(), 150);
    assert_eq!(trim_played(&mut Vec::new(), 0, KEEP_PLAYED), 0);

    // Past the cap: exactly the excess goes, and the playing row is still the playing row.
    let current = 250;
    let playing = items[current].video_id.clone();
    let dropped = trim_played(&mut items, current, KEEP_PLAYED);
    assert_eq!(dropped, 50);
    assert_eq!(items.len(), 250);
    assert_eq!(items[current - dropped].video_id, playing);

    // An endless radio: append a batch, advance through it, trim. Bounded, not 600-and-rising.
    let mut items = vec![song("seed", None)];
    let mut current = 0;
    for hop in 0..30 {
        items.extend((0..20).map(|i| song(&format!("h{hop}-{i}"), None)));
        current += 20;
        let playing = items[current].video_id.clone();
        current -= trim_played(&mut items, current, KEEP_PLAYED);
        assert_eq!(items[current].video_id, playing);
        assert!(items.len() <= KEEP_PLAYED + 21, "grew to {}", items.len());
    }
}

// Autoplay switched off (or Clear queue): only what is still to come goes, and the pre-shuffle
// snapshot loses the same tracks, or turning shuffle off would put them back.
#[test]
fn dropping_upcoming_keeps_history_and_the_shuffle_snapshot_in_step() {
    let auto = |id: &str| innertube::SongItem { autoplay: true, ..song(id, None) };
    let ids = |v: &[innertube::SongItem]| {
        v.iter().map(|i| i.video_id.as_str()).collect::<Vec<_>>().join(",")
    };
    let mut q = QueueState {
        items: vec![auto("played"), song("now", None), auto("r1"), song("a1", None), auto("r2")],
        current: 1,
        shuffle_orig: Some(vec![
            auto("played"),
            song("now", None),
            song("a1", None),
            auto("r1"),
            auto("r2"),
        ]),
        ..Default::default()
    };
    assert!(retain_upcoming(&mut q, |i| !i.autoplay));
    assert_eq!(ids(&q.items), "played,now,a1");
    assert_eq!(ids(q.shuffle_orig.as_deref().unwrap()), "played,now,a1");
    assert_eq!(q.current, 1);
    assert!(!retain_upcoming(&mut q, |i| !i.autoplay), "nothing left to drop");
}

#[test]
fn guest_adds_stack_fifo_after_current() {
    let solo = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
    // Host playlist [A*, B, C] (playing A): manual add goes right after current, not the end.
    let items = vec![song("a", None), song("b", None), song("c", None)];
    assert_eq!(guest_insert_index(&items, 0), 1);
    // A guest track already up next → the new one queues behind it (FIFO), before B.
    let items = vec![song("a", None), song("g1", Some("kim")), song("b", None)];
    assert_eq!(guest_insert_index(&items, 0), 2);
    // Solo adds (no name, `queued`) form the same FIFO block: the next add lands behind them.
    let items = vec![song("a", None), solo("s1"), song("b", None)];
    assert_eq!(guest_insert_index(&items, 0), 2);
    // Current is the last item → append.
    let items = vec![song("a", None)];
    assert_eq!(guest_insert_index(&items, 0), 1);
    // Empty queue (nothing playing yet) → index 0… clamped, no panic.
    assert_eq!(guest_insert_index(&[], 0), 0);
}

// "Start radio" on the song that's already playing: the track keeps playing, the tail is
// replaced, and the manual adds the user made are not collateral damage (Metrolist drops them).
#[test]
fn radio_replaces_the_tail_but_keeps_history_and_manual_adds() {
    let ids = |items: &[innertube::SongItem]| {
        items.iter().map(|i| i.video_id.clone()).collect::<Vec<_>>()
    };
    let mut q = QueueState {
        // played, playing, a manual add, then two tracks of the old context
        items: vec![
            song("done", None),
            song("now", None),
            song("mine", Some("me")),
            song("old1", None),
            song("old2", None),
        ],
        current: 1,
        ..QueueState::default()
    };
    // The radio's first page leads with the seed song — it must not be queued a second time.
    // Nor may it re-offer what's still in the queue (history, or the user's own adds). A track
    // from the replaced tail (`old1`) is fair game: it isn't in the queue any more.
    let page = vec![
        song("now", None),
        song("r1", None),
        song("done", None),
        song("mine", None),
        song("old1", None),
    ];
    splice_radio_into(&mut q, page, "RDAMVMnow".into(), Some("Now Radio".into()));

    assert_eq!(ids(&q.items), ["done", "now", "mine", "r1", "old1"]);
    assert_eq!(q.current, 1); // nothing moved under the playing track
    assert_eq!(q.radio_seed.as_deref(), Some("RDAMVMnow"));
    assert_eq!(q.source_name.as_deref(), Some("Now Radio"));
    // Radio tracks are the queue, not autoplay filler — no "Autoplay" divider under them.
    assert!(q.items.iter().all(|i| !i.autoplay));
}

#[test]
fn radio_started_under_shuffle_stays_shuffled_and_restorable() {
    let mut items = vec![song("now", None)];
    let mut q = QueueState {
        shuffle_orig: Some(items.clone()),
        items: std::mem::take(&mut items),
        current: 0,
        ..QueueState::default()
    };
    let page: Vec<_> = (0..50).map(|i| song(&format!("r{i}"), None)).collect();
    splice_radio_into(&mut q, page, "RDAMVMnow".into(), None);

    assert_eq!(q.items[0].video_id, "now"); // the playing track never moves
                                            // Un-shuffle has the whole radio to restore, not just what was there before it started.
    let orig = q.shuffle_orig.as_ref().unwrap();
    assert_eq!(orig.len(), 51);
    let mut a: Vec<_> = orig.iter().map(|i| i.video_id.clone()).collect();
    let mut b: Vec<_> = q.items.iter().map(|i| i.video_id.clone()).collect();
    a.sort();
    b.sort();
    assert_eq!(a, b); // nothing lost, nothing duplicated
}

#[test]
fn next_index_wraps_only_on_repeat_all() {
    assert_eq!(next_index(3, 2, RepeatMode::Off), None);
    assert_eq!(next_index(3, 2, RepeatMode::All), Some(0));
    assert_eq!(next_index(3, 2, RepeatMode::One), None); // mpv loops the file itself
    assert_eq!(next_index(3, 0, RepeatMode::Off), Some(1));
    assert_eq!(next_index(0, 0, RepeatMode::All), None);
    assert_eq!(next_index(1, 0, RepeatMode::All), Some(0)); // single-item wrap
}

// The background playlist walk: a page that lands mid-playback has to reach the *unplayed*
// tail (otherwise "shuffle" only ever shuffles page 1), without moving the track already
// handed to mpv for the gapless advance.
#[test]
fn appended_page_mixes_into_the_tail_but_leaves_the_primed_slot() {
    let ids = |items: &[innertube::SongItem]| {
        items.iter().map(|i| i.video_id.clone()).collect::<Vec<_>>()
    };
    let page = || (0..100).map(|i| song(&format!("p{i}"), None)).collect::<Vec<_>>();
    let mut tail_positions = Vec::new();

    for _ in 0..20 {
        let items = vec![song("a", None), song("b", None), song("c", None)];
        let mut q = QueueState {
            shuffle_orig: Some(items.clone()),
            items,
            current: 0,
            lookahead_loaded: Some(1), // "b" is already loaded into mpv
            ..QueueState::default()
        };
        append_page(&mut q, page(), true, false);

        assert_eq!(q.items.len(), 103);
        assert_eq!(q.items[0].video_id, "a"); // playing
        assert_eq!(q.items[1].video_id, "b"); // primed gapless slot, pinned
                                              // Un-shuffle restores the whole playlist, including pages that arrived after playback
                                              // started.
        assert_eq!(ids(q.shuffle_orig.as_ref().unwrap()).len(), 103);
        assert_eq!(ids(q.shuffle_orig.as_ref().unwrap())[..3], ["a", "b", "c"]);
        let mut sorted = ids(&q.items);
        sorted.sort();
        let mut expected = ids(q.shuffle_orig.as_ref().unwrap());
        expected.sort();
        assert_eq!(sorted, expected); // nothing lost, nothing duplicated

        tail_positions.push(q.items.iter().position(|i| i.video_id == "c").unwrap());
    }
    // Without the re-shuffle the page would sit behind "c" and it would land at index 2 every
    // time. (Staying at 2 in all 20 runs by chance is (1/101)^20.)
    assert!(tail_positions.iter().any(|&p| p != 2), "page was appended, not mixed in");
}

#[test]
fn appended_page_keeps_order_when_shuffle_is_off() {
    let mut q = QueueState {
        items: vec![song("a", None), song("b", None)],
        current: 0,
        ..QueueState::default()
    };
    append_page(&mut q, vec![song("c", None), song("d", None)], true, false);
    let ids: Vec<_> = q.items.iter().map(|i| i.video_id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "c", "d"]);
    assert!(q.shuffle_orig.is_none());
}

// The rest of an added playlist joins the block its first page went into — not the tail of the
// queue, which is a different place entirely now that "Add to queue" inserts up front. Order
// kept even under shuffle: the user queued that album, shuffle belongs to what's playing.
#[test]
fn appended_page_joins_the_add_to_queue_block_it_belongs_to() {
    // Two playlists added back to back at the tail, the first still being walked: its next
    // page goes behind its own rows, not behind the second one.
    let from = |id: &str, pl: &str| innertube::SongItem {
        queued_end: true,
        queued_from: Some(pl.into()),
        ..song(id, None)
    };
    let items = vec![song("a", None), song("b", None), from("x1", "X"), from("y1", "Y")];
    let mut q = QueueState {
        shuffle_orig: Some(items.clone()),
        items,
        current: 0,
        ..QueueState::default()
    };
    append_page(&mut q, vec![from("x2", "X"), from("x3", "X")], false, false);
    let ids: Vec<_> = q.items.iter().map(|i| i.video_id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "x1", "x2", "x3", "y1"]);
    // Still on the snapshot, so un-shuffle keeps them.
    assert_eq!(q.shuffle_orig.as_ref().unwrap().len(), 6);
}

// `on_track_failed` retries a track once and marks it. Without a reset that reads as "once,
// ever": the same song, played again tomorrow, would get no retry at all.
#[test]
fn moving_the_pointer_clears_the_one_retry_marker() {
    let mut q = QueueState {
        items: vec![song("a", None), song("b", None)],
        current: 0,
        retried: Some("a".into()),
        starved: Some(("a".into(), MAX_STARVE_RELOADS)),
        ..QueueState::default()
    };
    q.seek_to(1);
    assert_eq!(q.retried, None);
    assert_eq!(q.starved, None, "the next play of a starved track gets fresh links again");
    // As does playing it again as a new queue (`play_song`, `play_tracks`).
    q.starved = Some(("b".into(), MAX_STARVE_RELOADS));
    q.keep_context(0.0);
    assert_eq!(q.starved, None);
}

// #956: a link slower than playback gets a fresh one, and one more, then playback is left to
// stutter rather than asking YouTube from the user's IP for every dry spell.
#[test]
fn a_starving_track_gets_two_fresh_links_per_play() {
    let mut q = QueueState::default();
    assert_eq!(q.starve_reload("a"), Some(1));
    assert_eq!(q.starve_reload("a"), Some(2));
    assert_eq!(q.starve_reload("a"), None);
    assert_eq!(q.starve_reload("a"), None, "stays spent");
    // Another track starving is its own budget.
    assert_eq!(q.starve_reload("b"), Some(1));
}

// A cached URL has to outlive the track, not just the load. googlevideo keeps serving a
// response it already started, so a stale URL plays from the top and dies on the first seek.
#[test]
fn a_cached_url_must_outlive_the_track_it_is_replayed_for() {
    let now = 1_000;
    let three_minutes = 180;
    let an_hour = 3_847; // the mix from issue #188

    // A row with ten minutes left: fine for a song, not for the mix.
    let ten_minutes_left = now + 600;
    assert!(ten_minutes_left > cache_horizon(now, three_minutes));
    assert!(ten_minutes_left < cache_horizon(now, an_hour));

    // Unknown length falls back to the old load-only margin rather than refusing everything.
    assert_eq!(cache_horizon(now, 0), now + 60);
}

// The one that silently breaks: a duplicate sitting *before* the playing track. Removing it
// renumbers the queue, so `current` has to follow its own song or the insert lands one slot off.
#[test]
fn dropping_a_duplicate_before_the_current_track_moves_the_current_index() {
    let mut items = vec![song("dup", None), song("a", None), song("b", None), song("dup", None)];
    let mut current = 1; // playing "a"
    let ids = HashSet::from(["dup"]);
    assert!(drop_duplicates(&mut items, &mut current, &ids));

    let left: Vec<_> = items.iter().map(|i| i.video_id.as_str()).collect();
    assert_eq!(left, ["a", "b"]);
    assert_eq!(current, 0); // still playing "a"
    assert_eq!(guest_insert_index(&items, current), 1); // the add lands right after it

    // The playing track is exempt: "play next" on the current song is a repeat gesture.
    let mut items = vec![song("a", None), song("b", None)];
    let mut current = 0;
    assert!(!drop_duplicates(&mut items, &mut current, &HashSet::from(["a"])));
    assert_eq!(items.len(), 2);
}

// "Add to queue" lands at the tail (#369): behind the rest of the playing playlist and earlier
// adds, ahead of autoplay's filler. A radio is filler from its first track, so there it goes
// behind the manual adds right after the playing track.
#[test]
fn add_to_queue_goes_to_the_tail_ahead_of_autoplay() {
    let queued = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
    let added = |id: &str| innertube::SongItem { queued_end: true, ..song(id, None) };
    let auto = |id: &str| innertube::SongItem { autoplay: true, ..song(id, None) };

    // Plain playlist queue: after its last track.
    let q = QueueState {
        items: vec![song("a", None), song("b", None), song("c", None)],
        current: 0,
        ..QueueState::default()
    };
    assert_eq!(enqueue_at(&q), 3);

    // Past a waiting "Play next" and behind earlier adds, ahead of autoplay.
    let q = QueueState {
        items: vec![song("a", None), queued("mine"), song("b", None), added("x1"), auto("r1")],
        current: 0,
        ..QueueState::default()
    };
    assert_eq!(enqueue_at(&q), 4);

    // A radio: ahead of the generated tracks, behind what was added before.
    let q = QueueState {
        items: vec![song("r1", None), added("x1"), song("r2", None), song("r3", None)],
        current: 0,
        radio: true,
        ..QueueState::default()
    };
    assert_eq!(enqueue_at(&q), 2);

    // Nothing after the playing track: appended, not out of bounds.
    let q = QueueState { items: vec![song("a", None)], current: 0, ..QueueState::default() };
    assert_eq!(enqueue_at(&q), 1);
}

// The rest of a long playing playlist arrives page by page after playback starts. It has to go
// in front of what the user added at the tail, or their adds end up in the middle of it.
#[test]
fn the_playing_playlists_next_page_goes_in_front_of_the_adds() {
    let queued = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
    let added = |id: &str| innertube::SongItem { queued_end: true, ..song(id, None) };
    let auto = |id: &str| innertube::SongItem { autoplay: true, ..song(id, None) };
    let ids = |q: &QueueState| q.items.iter().map(|i| i.video_id.clone()).collect::<Vec<_>>();

    let mut q = QueueState {
        items: vec![song("a1", None), queued("p"), song("a2", None), added("x1"), auto("r1")],
        current: 0,
        ..QueueState::default()
    };
    append_page(&mut q, vec![song("a3", None), song("a4", None)], true, false);
    assert_eq!(ids(&q), ["a1", "p", "a2", "a3", "a4", "x1", "r1"]);

    // Nothing of the playlist left upcoming, only an add: the page still goes in front of it.
    let mut q = QueueState {
        items: vec![song("a1", None), added("x1")],
        current: 0,
        ..QueueState::default()
    };
    append_page(&mut q, vec![song("a2", None)], true, false);
    assert_eq!(ids(&q), ["a1", "a2", "x1"]);
}

#[test]
fn mixes_are_not_walked() {
    assert!(is_mix(Some("VLRDCLAK5uy_abc"))); // a mix as the playlist page sees it
    assert!(is_mix(Some("RDAMVMxyz")));
    assert!(!is_mix(Some("VLPL123")));
    assert!(!is_mix(Some("VLOLAK5uy_abc")));
    assert!(!is_mix(None));
}

/// A row removed while shuffled stays gone when shuffle goes off, and of two copies of a song
/// only the one removed leaves the snapshot.
#[test]
fn removed_row_stays_out_after_unshuffle() {
    let row = |id: &str, set: &str| innertube::SongItem {
        set_video_id: Some(set.into()),
        ..song(id, None)
    };
    let orig = vec![row("a", "1"), row("b", "2"), row("c", "3"), row("b", "4")];
    let mut q = QueueState {
        items: vec![row("a", "1"), row("b", "4"), row("c", "3"), row("b", "2")],
        shuffle_orig: Some(orig),
        ..Default::default()
    };
    assert_eq!(q.remove_row(3).set_video_id.as_deref(), Some("2"));
    let orig = q.shuffle_orig.take().unwrap();
    let sets = orig.iter().map(|s| s.set_video_id.clone().unwrap()).collect::<Vec<_>>();
    assert_eq!(sets, ["1", "3", "4"]);
    let (items, _) = unshuffled(orig, &HashSet::from(["a".to_owned()]), "a", 0);
    assert_eq!(items.iter().filter(|s| s.video_id == "b").count(), 1);
    // A carried "Play next" of a song the playlist also holds has no snapshot row of its own.
    let mut q = QueueState {
        items: vec![row("a", "1"), song("c", Some("me")), row("c", "3")],
        shuffle_orig: Some(vec![row("a", "1"), row("c", "3")]),
        ..Default::default()
    };
    q.remove_row(1);
    assert_eq!(q.shuffle_orig.unwrap().len(), 2, "the playlist's own copy stays");
}

#[test]
fn unshuffle_restores_order_and_current() {
    let orig = vec![song("a", None), song("b", None), song("c", None), song("d", None)];
    let heard = |ids: &[&str]| ids.iter().map(|s| (*s).to_owned()).collect::<HashSet<String>>();
    let ids = |items: &[innertube::SongItem]| {
        items.iter().map(|i| i.video_id.clone()).collect::<Vec<_>>()
    };
    // Shuffle played "c" first → nothing upcoming has been heard, plain restore.
    let (items, idx) = unshuffled(orig.clone(), &heard(&["c"]), "c", 9);
    assert_eq!(ids(&items), ["a", "b", "c", "d"]);
    assert_eq!(idx, 2);
    // A full shuffled pass ending on "c": "d" already played, so it must not come back as
    // up-next; "a"/"b" stay behind the playing track as hidden history.
    let (items, idx) = unshuffled(orig.clone(), &heard(&["a", "b", "c", "d"]), "c", 9);
    assert_eq!(ids(&items), ["a", "b", "c"]);
    assert_eq!(idx, 2);
    // Partial pass: only the heard ones are dropped from upcoming, order otherwise intact.
    let (items, idx) = unshuffled(orig.clone(), &heard(&["a", "c"]), "a", 9);
    assert_eq!(ids(&items), ["a", "b", "d"]);
    assert_eq!(idx, 0);
    // Playing id absent from the snapshot → fallback index, clamped to len-1.
    let (_, idx) = unshuffled(orig, &HashSet::new(), "zz", 9);
    assert_eq!(idx, 3);

    // "Play next" adds are appended to the snapshot as they're made, so a plain restore would
    // drop them behind the whole playlist. They belong right after the playing track.
    let with_adds = vec![
        song("a", None),
        song("b", None),
        song("c", None),
        innertube::SongItem { queued: true, ..song("mine1", None) },
        innertube::SongItem { queued: true, ..song("mine2", None) },
    ];
    let (items, idx) = unshuffled(with_adds, &heard(&["a"]), "a", 9);
    assert_eq!(ids(&items), ["a", "mine1", "mine2", "b", "c"]);
    assert_eq!(idx, 0);

    // "Add to queue" adds go behind the playlist instead (#369), Play next still in front.
    let with_adds = vec![
        song("a", None),
        song("b", None),
        innertube::SongItem { queued_end: true, ..song("tail", None) },
        song("c", None),
        innertube::SongItem { queued: true, ..song("mine", None) },
    ];
    let (items, _) = unshuffled(with_adds, &heard(&["a"]), "a", 9);
    assert_eq!(ids(&items), ["a", "mine", "b", "c", "tail"]);
}

#[test]
fn shuffle_preserves_prefix_and_multiset() {
    let ids: Vec<String> = (0..10).map(|i| format!("t{i}")).collect();
    let mut items: Vec<_> = ids.iter().map(|id| song(id, None)).collect();
    shuffle_upcoming(&mut items, 2, false);
    // The playing track and the already-played prefix stay put…
    for (i, id) in ids.iter().take(3).enumerate() {
        assert_eq!(&items[i].video_id, id);
    }
    // …and the whole queue is a permutation (nothing lost, nothing duplicated).
    let mut got: Vec<_> = items.iter().map(|i| i.video_id.clone()).collect();
    got.sort();
    let mut want = ids.clone();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn new_queue_shuffle_plays_clicked_track_first() {
    let ids: Vec<String> = (0..10).map(|i| format!("t{i}")).collect();
    let mut items: Vec<_> = ids.iter().map(|id| song(id, None)).collect();
    let cur = shuffle_new_queue(&mut items, 7);
    assert_eq!(cur, 0);
    assert_eq!(items[0].video_id, "t7"); // the clicked track plays first…
    let mut got: Vec<_> = items.iter().map(|i| i.video_id.clone()).collect();
    got.sort();
    let mut want = ids.clone();
    want.sort();
    assert_eq!(got, want); // …and the rest is a permutation of everything else
                           // Degenerate cases: empty and single-item queues don't panic.
    let mut empty: Vec<innertube::SongItem> = vec![];
    assert_eq!(shuffle_new_queue(&mut empty, 3), 0);
    let mut one = vec![song("only", None)];
    assert_eq!(shuffle_new_queue(&mut one, 5), 0);
    assert_eq!(one[0].video_id, "only");
}

#[test]
fn manual_adds_survive_context_switch() {
    let solo = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
    // Playing B (index 1); Q1/Q2 are unplayed manual adds, Q0 already played — only the
    // unplayed ones carry into a new queue.
    let items = vec![solo("q0"), song("b", None), solo("q1"), song("c", None), solo("q2")];
    let carried = upcoming_queued(&items, 1);
    let ids: Vec<_> = carried.iter().map(|i| i.video_id.as_str()).collect();
    assert_eq!(ids, ["q1", "q2"]);
    // Nothing queued upcoming → nothing carried.
    assert!(upcoming_queued(&[song("a", None)], 0).is_empty());
}

#[test]
fn shuffle_leaves_manual_queue_block_in_place() {
    let solo = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
    let mut items = vec![song("now", None), solo("q1"), solo("q2")];
    items.extend((0..8).map(|i| song(&format!("t{i}"), None)));
    shuffle_upcoming(&mut items, 0, false);
    // The manual "Next in queue" block still plays next, in order.
    assert_eq!(items[1].video_id, "q1");
    assert_eq!(items[2].video_id, "q2");
    // Everything is still a permutation (nothing lost).
    assert_eq!(items.len(), 11);
}

// A whole album queued with "Play next" is a set of tracks the user shuffles like any other:
// the block keeps its place at the front, its own tracks get randomized. Songs queued one at a
// time keep the order they were queued in.
#[test]
fn shuffle_randomizes_a_play_next_album_but_not_loose_adds() {
    let solo = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
    let from = |id: &str, name: &str| innertube::SongItem {
        queued: true,
        queued_from: Some(name.into()),
        ..song(id, None)
    };
    let mut moved = false;
    for _ in 0..20 {
        let mut items = vec![song("now", None), solo("q1"), solo("q2")];
        items.extend((0..12).map(|i| from(&format!("a{i}"), "Album")));
        items.extend((0..4).map(|i| song(&format!("t{i}"), None)));
        shuffle_upcoming(&mut items, 0, false);
        // The loose adds stay where they were, in order, ahead of the album block.
        assert_eq!(items[1].video_id, "q1");
        assert_eq!(items[2].video_id, "q2");
        // The album block stays a block — it just plays in a different order inside it.
        let block: Vec<_> = items[3..15].iter().map(|i| i.video_id.clone()).collect();
        assert!(block.iter().all(|id| id.starts_with('a')), "the block kept its place");
        moved |= block != (0..12).map(|i| format!("a{i}")).collect::<Vec<_>>();
        let mut sorted = block.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 12, "nothing lost or duplicated");
    }
    assert!(moved, "the album block was never shuffled");
}

#[test]
fn shuffle_keeps_autoplay_after_queue_tracks() {
    let auto = |id: &str| innertube::SongItem { autoplay: true, ..song(id, None) };
    // Playing index 0; upcoming = 4 playlist tracks + 4 autoplay tracks.
    let mut items = vec![song("now", None)];
    items.extend((0..4).map(|i| song(&format!("p{i}"), None)));
    items.extend((0..4).map(|i| auto(&format!("a{i}"))));
    shuffle_upcoming(&mut items, 0, false);
    // Every playlist track still comes before every autoplay track.
    let flags: Vec<bool> = items[1..].iter().map(|i| i.autoplay).collect();
    assert_eq!(flags, [false, false, false, false, true, true, true, true]);
    assert_eq!(items.len(), 9);
}

// An add at the tail plays after the playlist, shuffled or not, and keeps the order it was
// added in (#369).
#[test]
fn shuffle_keeps_tail_adds_behind_the_playlist_in_their_order() {
    let added = |id: &str| innertube::SongItem { queued_end: true, ..song(id, None) };
    let auto = |id: &str| innertube::SongItem { autoplay: true, ..song(id, None) };
    let mut items = vec![song("now", None)];
    items.extend((0..6).map(|i| song(&format!("p{i}"), None)));
    items.extend((0..4).map(|i| added(&format!("x{i}"))));
    items.extend((0..2).map(|i| auto(&format!("a{i}"))));
    shuffle_upcoming(&mut items, 0, false);
    let ids: Vec<_> = items.iter().map(|i| i.video_id.as_str()).collect();
    let mut playlist = ids[1..7].to_vec();
    playlist.sort_unstable();
    assert_eq!(playlist, ["p0", "p1", "p2", "p3", "p4", "p5"]);
    assert_eq!(ids[7..11], ["x0", "x1", "x2", "x3"]);
    assert!(items[11..].iter().all(|i| i.autoplay));
}

// "Shuffle the whole queue": adds are mixed in with the playlist. Play next still plays next
// and autoplay still comes last.
#[test]
fn shuffling_the_whole_queue_mixes_the_adds_in() {
    let queued = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
    let added = |id: &str| innertube::SongItem { queued_end: true, ..song(id, None) };
    let auto = |id: &str| innertube::SongItem { autoplay: true, ..song(id, None) };
    let mut items = vec![song("now", None), queued("next")];
    items.extend((0..20).map(|i| song(&format!("p{i}"), None)));
    items.extend((0..20).map(|i| added(&format!("x{i}"))));
    items.extend((0..2).map(|i| auto(&format!("a{i}"))));
    let before: HashSet<String> = items.iter().map(|i| i.video_id.clone()).collect();
    shuffle_upcoming(&mut items, 0, true);
    assert_eq!(items[1].video_id, "next");
    assert!(items[42..].iter().all(|i| i.autoplay));
    assert_eq!(items.iter().map(|i| i.video_id.clone()).collect::<HashSet<_>>(), before);
    // The odds of all twenty adds still sitting behind the playlist are 1 in 40 choose 20.
    assert!(items[2..22].iter().any(|i| i.queued_end), "adds are mixed into the playlist");
}

fn sug(id: &str) -> innertube::SongItem {
    innertube::SongItem { suggested: true, ..song(id, None) }
}

fn joined(items: &[innertube::SongItem]) -> String {
    items.iter().map(|i| i.video_id.as_str()).collect::<Vec<_>>().join(",")
}

fn playlist(n: usize) -> Vec<innertube::SongItem> {
    std::iter::once(song("now", None)).chain((0..n).map(|i| song(&format!("p{i}"), None))).collect()
}

// Dynamic shuffle: two of the playlist's tracks, then a suggestion, and the playing track is the
// first of the two. What doesn't fit is dropped.
#[test]
fn suggestions_go_in_every_third_track() {
    let mut items = playlist(9);
    let fresh = (0..6).map(|i| song(&format!("s{i}"), None)).collect();
    assert_eq!(interleave_suggestions(&mut items, 0, fresh, false), 5);
    assert_eq!(joined(&items), "now,p0,s0,p1,p2,s1,p3,p4,s2,p5,p6,s3,p7,p8,s4");
    assert_eq!(items.iter().filter(|i| i.suggested).count(), 5, "each one is marked");
}

// Turned on mid-song with the next track already primed (the owner's report): the playing
// track and the primed one are the two, the third song is a suggestion. It used to start
// counting after the primed track, so four playlist songs played before the first suggestion.
#[test]
fn the_playing_and_primed_tracks_count_toward_the_first_suggestion() {
    let mut items = playlist(6);
    let fresh = (0..3).map(|i| song(&format!("s{i}"), None)).collect();
    interleave_suggestions(&mut items, 1, fresh, false);
    assert_eq!(joined(&items), "now,p0,s0,p1,p2,s1,p3,p4,s2,p5");
    // A played suggestion resets the count: the next one waits for two more of the playlist's.
    let mut items = vec![song("p0", None), sug("s0"), song("now", None)];
    items.extend((1..4).map(|i| song(&format!("p{i}"), None)));
    interleave_suggestions(&mut items, 2, vec![song("s1", None)], false);
    assert_eq!(joined(&items), "p0,s0,now,p1,s1,p2,p3");
}

// A top-up carries on where the last one left off: rows already in place never move, and
// nothing lands in front of the primed track.
#[test]
fn a_top_up_carries_on_after_the_last_suggestion() {
    let mut items = playlist(7);
    items.insert(3, sug("s0"));
    let fresh = vec![song("s1", None), song("s2", None)];
    assert_eq!(interleave_suggestions(&mut items, 0, fresh, false), 2);
    assert_eq!(joined(&items), "now,p0,p1,s0,p2,p3,s1,p4,p5,s2,p6");

    let mut items = playlist(3);
    assert_eq!(interleave_suggestions(&mut items, 1, vec![song("s0", None)], false), 1);
    assert_eq!(joined(&items), "now,p0,s0,p1,p2", "right behind the primed p0, not before it");
}

// A suggestion only follows a playlist track: never inside Play next, never among the adds
// behind the playlist (unless the whole queue is one mix), never into autoplay.
#[test]
fn suggestions_stay_among_the_playlists_own_tracks() {
    let queue = || {
        let mut items = playlist(3);
        items.insert(1, innertube::SongItem { queued: true, ..song("q", None) });
        for x in ["x0", "x1", "x2"] {
            items.push(innertube::SongItem { queued_end: true, ..song(x, None) });
        }
        items.push(innertube::SongItem { autoplay: true, ..song("a", None) });
        items
    };
    let fresh = || (0..3).map(|i| song(&format!("s{i}"), None)).collect();
    let mut items = queue();
    assert_eq!(interleave_suggestions(&mut items, 0, fresh(), false), 2);
    assert_eq!(joined(&items), "now,q,p0,s0,p1,p2,s1,x0,x1,x2,a");
    let mut items = queue();
    assert_eq!(interleave_suggestions(&mut items, 0, fresh(), true), 3);
    assert_eq!(joined(&items), "now,q,p0,s0,p1,p2,s1,x0,x1,s2,x2,a");
}

// A reshuffle (a playlist page arriving under shuffle) keeps them spread out, not clumped.
#[test]
fn a_reshuffle_keeps_suggestions_spread_out() {
    for _ in 0..20 {
        let mut items = playlist(20);
        let fresh = (0..6).map(|i| song(&format!("s{i}"), None)).collect();
        interleave_suggestions(&mut items, 0, fresh, false);
        shuffle_upcoming(&mut items, 0, false);
        assert_eq!(items.len(), 27);
        let at: Vec<usize> = (0..items.len()).filter(|&i| items[i].suggested).collect();
        assert_eq!(at, [2, 5, 8, 11, 14, 17]);
    }
}

// A suggestion off a page the walk hadn't reached yet: when the page arrives the song is a
// playlist track, and it is queued once. A suggestion that's playing stays where it is.
#[test]
fn a_later_playlist_page_takes_over_its_own_suggestions() {
    let mut items = playlist(4);
    items.insert(3, sug("x"));
    items.insert(0, sug("y"));
    let mut q = QueueState {
        shuffle_orig: Some(items.iter().filter(|i| !i.suggested).cloned().collect()),
        items,
        current: 0,
        dynamic: true,
        ..QueueState::default()
    };
    append_page(&mut q, vec![song("x", None), song("y", None), song("p9", None)], true, false);
    let count = |id: &str| q.items.iter().filter(|i| i.video_id == id).count();
    assert_eq!(count("x"), 1);
    assert!(q.items.iter().all(|i| !i.suggested), "both are playlist rows now");
    assert_eq!(q.items[0].video_id, "y", "the playing one stays where it is");
    assert_eq!(count("y"), 1, "and isn't queued again as the page's copy");
    assert_eq!(q.items.len(), 8);
    let orig = q.shuffle_orig.as_ref().unwrap();
    assert!(orig.iter().any(|i| i.video_id == "y"), "the snapshot keeps the playlist whole");

    // Heard before its page came: it isn't queued a second time either.
    let mut q = QueueState {
        items: vec![sug("h"), song("now", None), song("p0", None)],
        current: 1,
        shuffle_orig: Some(vec![song("now", None), song("p0", None)]),
        dynamic: true,
        ..QueueState::default()
    };
    append_page(&mut q, vec![song("h", None), song("p1", None)], true, false);
    assert_eq!(q.items.iter().filter(|i| i.video_id == "h").count(), 1);
    assert!(!q.items[0].suggested);

    // Primed, then plain shuffle before it plays: it's the playlist's song now, so it stays.
    let mut q = QueueState {
        items: vec![song("now", None), sug("s"), song("p0", None)],
        lookahead_loaded: Some(1),
        shuffle_orig: Some(vec![song("now", None), song("p0", None)]),
        dynamic: true,
        ..QueueState::default()
    };
    append_page(&mut q, vec![song("s", None)], true, false);
    assert!(q.set_shuffle(Shuffle::On, false));
    assert_eq!(q.items.iter().filter(|i| i.video_id == "s").count(), 1);
}

// A count that comes due inside a Play next block waits for it: the suggestion goes after the
// next playlist track, never between two rows the user lined up.
#[test]
fn suggestions_never_split_a_play_next_block() {
    let next = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
    let mut items = vec![song("a", None), song("now", None), next("n1"), next("n2")];
    items.extend((0..3).map(|i| song(&format!("p{i}"), None)));
    interleave_suggestions(&mut items, 2, vec![song("s0", None)], false);
    assert_eq!(joined(&items), "a,now,n1,n2,p0,s0,p1,p2");
}

// The track after the playing one is held for the lookahead even before it's primed: a prime
// still resolving would otherwise land on a row a suggestion had pushed back.
#[test]
fn the_track_after_the_playing_one_is_never_displaced() {
    let q = QueueState { items: playlist(4), current: 0, ..QueueState::default() };
    assert_eq!(q.suggestion_pivot(), 1, "nothing primed yet: the next track is held anyway");
    let q = QueueState { lookahead_loaded: Some(1), ..q };
    assert_eq!(q.suggestion_pivot(), 1);
}

// A crossfade flip forgets the primed next track with its karaoke marks, so the EOF that
// follows no longer takes it as primed and loads it explicitly instead (#694).
#[test]
fn a_crossfade_flip_forgets_the_primed_track() {
    let mut q = QueueState {
        items: playlist(2),
        current: 0,
        lookahead_loaded: Some(1),
        lookahead_is_karaoke: true,
        lookahead_karaoke_model: Some(karaoke::models::ModelId::DEFAULT),
        ..QueueState::default()
    };
    assert!(q.forget_lookahead(), "one was primed");
    assert_eq!(q.lookahead_loaded, None);
    assert!(!q.lookahead_is_karaoke);
    assert_eq!(q.lookahead_karaoke_model, None);
    assert_ne!(
        q.lookahead_loaded,
        next_index(q.items.len(), q.current, q.repeat),
        "on_track_ended's primed check"
    );

    let mut q = QueueState { items: playlist(2), current: 0, ..QueueState::default() };
    assert!(!q.forget_lookahead(), "nothing primed");
}

// `start_current`'s load wipes whatever a prime appended behind the old track while the new
// one resolved, so the marker and the karaoke next slots go with it and the follow-up prime
// queues the next track again behind the new one.
#[test]
fn a_load_forgets_what_was_primed_behind_the_old_track() {
    let req = |id: &str| {
        let url = format!("https://example.invalid/{id}");
        karaoke_prepare_request(id, url.clone(), &url, &std::collections::HashMap::new(), 0)
    };
    let mut q = QueueState {
        items: playlist(3),
        current: 1,
        lookahead_loaded: Some(2),
        lookahead_is_karaoke: true,
        lookahead_karaoke_model: Some(karaoke::models::ModelId::DEFAULT),
        karaoke_cur: Some(req("now")),
        karaoke_next: Some(req("p1")),
        karaoke_next2: Some(req("p2")),
        ..QueueState::default()
    };
    q.loaded(req("p0"));
    assert_eq!(q.lookahead_loaded, None);
    assert!(!q.lookahead_is_karaoke);
    assert_eq!(q.lookahead_karaoke_model, None);
    assert!(q.karaoke_next.is_none());
    assert!(q.karaoke_next2.is_none());
    assert_eq!(q.karaoke_cur.as_ref().map(|r| r.video_id.as_str()), Some("p0"));
    assert_ne!(
        q.lookahead_loaded,
        next_index(q.items.len(), q.current, q.repeat),
        "on_track_ended's primed check"
    );
}

// `start_current` is marked in flight from its first line until it loads or gives up, and
// only the generation it runs for counts as loading.
#[test]
fn a_load_in_flight_is_marked_until_it_ends() {
    let slot = AtomicU64::new(0);
    let pending = LoadInFlight::new(&slot, 1);
    assert_eq!(slot.load(Ordering::SeqCst), 1);
    assert!(loading_current(slot.load(Ordering::SeqCst), 1));
    assert!(!loading_current(slot.load(Ordering::SeqCst), 2), "superseded");
    drop(pending);
    assert_eq!(slot.load(Ordering::SeqCst), 0);
    assert!(!loading_current(0, 0), "nothing in flight before the first load");
}

// A superseded load ending (or starting late) must not clear or take back a newer one's mark.
#[test]
fn a_superseded_load_leaves_the_newer_mark() {
    let slot = AtomicU64::new(0);
    let first = LoadInFlight::new(&slot, 1);
    let second = LoadInFlight::new(&slot, 2);
    drop(first);
    assert_eq!(slot.load(Ordering::SeqCst), 2);
    let late = LoadInFlight::new(&slot, 1);
    assert_eq!(slot.load(Ordering::SeqCst), 2);
    drop(late);
    assert_eq!(slot.load(Ordering::SeqCst), 2);
    drop(second);
    assert_eq!(slot.load(Ordering::SeqCst), 0);
}

#[test]
fn dynamic_shuffle_asks_for_more_only_when_running_low() {
    let mut q = QueueState { items: playlist(12), ..QueueState::default() };
    assert_eq!(suggestion_anchor(&q, false), None, "not on");
    q.dynamic = true;
    assert_eq!(suggestion_anchor(&q, false).as_deref(), Some("now"), "none lined up yet");
    let fresh = (0..4).map(|i| song(&format!("s{i}"), None)).collect();
    interleave_suggestions(&mut q.items, 0, fresh, false);
    assert_eq!(suggestion_anchor(&q, false), None, "four ahead is enough");
    q.current = 3; // p1, past s0: three left, and room behind the last for more
    assert_eq!(suggestion_anchor(&q, false).as_deref(), Some("p1"));
    // Only one playlist track behind the last suggestion: nothing to put another after.
    let mut q = QueueState { items: playlist(3), dynamic: true, ..QueueState::default() };
    q.items.insert(3, sug("s0"));
    assert_eq!(joined(&q.items), "now,p0,p1,s0,p2");
    assert_eq!(suggestion_anchor(&q, false), None);
}

// The cycle: off, shuffle, dynamic, off. Off takes every suggestion with it but keeps the one
// playing, where it is.
#[test]
fn dynamic_off_drops_the_suggestions_but_not_the_playing_one() {
    let orig: Vec<_> = (0..4).map(|i| song(&format!("p{i}"), None)).collect();
    let mut q = QueueState {
        items: vec![
            song("p1", None),
            sug("s0"),
            song("p3", None),
            sug("s1"),
            song("p0", None),
            song("p2", None),
        ],
        current: 1,
        shuffle_orig: Some(orig),
        dynamic: true,
        ..QueueState::default()
    };
    assert_eq!(q.shuffle_mode(), Shuffle::Dynamic);
    assert!(q.set_shuffle(Shuffle::Off, false));
    assert_eq!(q.shuffle_mode(), Shuffle::Off);
    // In behind p1, the playlist track that played before it, and the playlist carries on.
    assert_eq!(joined(&q.items), "p0,p1,s0,p2,p3");
    assert_eq!(q.items[q.current].video_id, "s0", "mpv's track is still the current row");
}

#[test]
fn dynamic_back_to_shuffle_drops_only_upcoming_suggestions() {
    let mut q = QueueState {
        items: vec![sug("s0"), song("now", None), song("p0", None), sug("s1"), song("p1", None)],
        current: 1,
        shuffle_orig: Some(vec![]),
        dynamic: true,
        ..QueueState::default()
    };
    assert!(q.set_shuffle(Shuffle::On, false));
    assert_eq!(joined(&q.items), "s0,now,p0,p1");
    assert!(!q.dynamic);
    assert!(!q.set_shuffle(Shuffle::On, false), "already there");
}

// Device link: the queue this desktop sends as the player carries dynamic shuffle and its
// marks, and another device's queue shows them back in the panel's shape.
#[test]
fn device_link_carries_dynamic_shuffle() {
    let q = QueueState {
        items: vec![song("now", None), song("p0", None), sug("s0")],
        shuffle_orig: Some(vec![]),
        dynamic: true,
        ..QueueState::default()
    };
    let status = link_status(&q, true);
    assert!(status.shuffle && status.dynamic);
    assert_eq!(status.items.iter().map(|i| i.suggested).collect::<Vec<_>>(), [false, false, true]);

    let track = status.items[0].track.clone();
    let view = |status| crate::devicelink::RemoteView {
        track: track.clone(),
        playing: true,
        position_ms: 0,
        status,
        upcoming: vec![],
    };
    let shown = remote_queue_json(&view(Some(status.clone())));
    assert_eq!(shown["dynamic"], true);
    assert_eq!(shown["items"][2]["suggested"], true);
    assert_eq!(shown["items"][1]["suggested"], false);
    // A player from before dynamic shuffle, or no rows from it yet: plain.
    let old = listen_protocol::LinkStatus { dynamic: false, ..status.clone() };
    assert_eq!(remote_queue_json(&view(Some(old)))["dynamic"], false);
    assert_eq!(remote_queue_json(&view(None))["dynamic"], false);
}

// Playlists and albums only: a radio, a mix, or a playlist with no YouTube radio behind it
// keeps the two-state button.
#[test]
fn dynamic_needs_a_playlist_radio() {
    let q = |source: &str| QueueState {
        source_id: Some(source.into()),
        radio_seed: radio_seed_for(Some(source.into())),
        ..QueueState::default()
    };
    assert!(q("VLPL123").dynamic_allowed());
    assert!(q("OLAK5uy_x").dynamic_allowed());
    assert!(!q("VLRDCLAK5uy_x").dynamic_allowed(), "a mix");
    assert!(!q(&format!("{LOCAL_PLAYLIST_PREFIX}7")).dynamic_allowed(), "no radio");
    assert!(!QueueState { radio: true, ..q("VLPL123") }.dynamic_allowed(), "a radio");
    assert!(!QueueState::default().dynamic_allowed(), "one song");
}

#[test]
fn radio_seed_from_source() {
    // Playlist browseIds are VL-prefixed — stripped before building the radio id.
    // A mix is already a radio playlist — it seeds autoplay as itself, not wrapped again.
    assert_eq!(radio_seed_for(Some("VLRDCLAK5uy_x".into())).as_deref(), Some("RDCLAK5uy_x"));
    assert_eq!(radio_seed_for(Some("VLPL123".into())).as_deref(), Some("RDAMPLPL123"));
    // Album audio playlist ids come bare.
    assert_eq!(radio_seed_for(Some("OLAK5uy_x".into())).as_deref(), Some("RDAMPLOLAK5uy_x"));
    // No source (single song / artist top-songs) → no pinned seed.
    assert_eq!(radio_seed_for(None), None);
    // A playlist on this machine has no YouTube radio: autoplay seeds off the last track.
    assert_eq!(radio_seed_for(Some(format!("{LOCAL_PLAYLIST_PREFIX}7"))), None);
}

#[test]
fn autoplay_merge_dedupes_and_caps() {
    let mut items = vec![song("a", None), song("b", None)];
    let existing: std::collections::HashSet<String> =
        items.iter().map(|i| i.video_id.clone()).collect();
    // "a" is already queued, "c" appears twice in the radio result — one copy survives.
    let fresh =
        vec![song("a", None), song("c", None), song("c", None), song("d", None), song("e", None)];
    let added = merge_radio(&mut items, fresh, existing.clone(), 2);
    assert_eq!(added, 2); // cap honored: c + d, e cut off
    let ids: Vec<_> = items.iter().map(|i| i.video_id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "c", "d"]);
    // Appended tracks are marked autoplay (the UI's divider/badge key); originals aren't.
    assert!(items[2].autoplay && items[3].autoplay);
    assert!(!items[0].autoplay && !items[1].autoplay);
    // Nothing new in the radio result → 0, queue untouched (playback then stops as before).
    assert_eq!(merge_radio(&mut items.clone(), vec![song("a", None)], existing, 20), 0);
}

#[test]
fn radio_puts_unheard_songs_first() {
    let mut items: Vec<_> = ["a", "b", "c", "d", "e"].map(|id| song(id, None)).into();
    let heard = [("a".to_owned(), 300), ("c".to_owned(), 100)].into();
    freshen(&mut items, &heard);
    let ids: Vec<_> = items.iter().map(|i| i.video_id.as_str()).collect();
    // Unheard keep YouTube's order; heard follow, the one heard longest ago first.
    assert_eq!(ids, ["b", "d", "e", "c", "a"]);
}

#[test]
fn loudness_gain_moves_toward_the_target() {
    // "As It Was" measures loudnessDb 7.77 ⇒ -6.23 LUFS, 0.77 dB over the -7 target.
    assert_eq!(loudness_gain(Some(7.77)).map(|g| (g * 100.0).round()), Some(-77.0));
    // Exactly on target gets no filter at all.
    assert_eq!(loudness_gain(Some(7.0)), None);
    // Quieter masters are lifted: "Shape of You" 6.35 ⇒ +0.65 dB.
    assert_eq!(loudness_gain(Some(6.35)).map(|g| (g * 100.0).round()), Some(65.0));
    // ...but by no more than the cap ("bad guy" 0.11 would want +6.89).
    assert_eq!(loudness_gain(Some(0.11)), Some(MAX_BOOST_DB));
    assert_eq!(loudness_gain(Some(-5.0)), Some(MAX_BOOST_DB));
    // Extreme loudness clamps at −24 dB.
    assert_eq!(loudness_gain(Some(40.0)), Some(-24.0));
    // No metadata → no filter.
    assert_eq!(loudness_gain(None), None);
}

/// Clicking a song outside the queue replaces it, and Previous then has to reach the track
/// that was playing, where it was left, with its own order and shuffle behind it.
#[test]
fn a_replaced_queue_comes_back_where_it_was_left() {
    let mut q = QueueState {
        items: vec![song("a", None), song("b", None), song("c", None)],
        current: 1,
        shuffle_orig: Some(vec![song("c", None), song("b", None), song("a", None)]),
        source_name: Some("Deep cuts".into()),
        source_id: Some("PL1".into()),
        radio_seed: Some("RDAMPLPL1".into()),
        ..QueueState::default()
    };

    q.keep_context(42.5);
    q.items = vec![song("clicked", None)]; // what `play_song` does next
    q.current = 0;
    assert!(q.shuffle_orig.is_none(), "the new queue starts on its own terms");

    let prev = q.prev_context.take().expect("the replaced queue is kept");
    assert_eq!(q.restore_context(prev), ("b".into(), 42.5));
    assert_eq!(q.items.iter().map(|i| i.video_id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
    assert_eq!(q.current, 1);
    assert_eq!(q.source_id.as_deref(), Some("PL1"));
    assert_eq!(q.radio_seed.as_deref(), Some("RDAMPLPL1"));
    assert!(q.shuffle_orig.is_some(), "shuffle came back with it");
    assert!(q.prev_context.is_none(), "one level deep: the restore is the end of it");
}

/// The panel's "Back to …" line is drawn from this, so it has to name the track Previous would
/// actually start, and it has to disappear once the restore is out of reach.
#[test]
fn the_back_line_lasts_as_long_as_the_restore_does() {
    let mut q = QueueState {
        items: vec![song("a", None), song("b", None)],
        current: 1,
        ..QueueState::default()
    };
    assert_eq!(prev_track_title(&q), None, "nothing was replaced");

    q.keep_context(12.0);
    q.items = vec![song("clicked", None)];
    q.current = 0;
    assert_eq!(prev_track_title(&q), Some("b"));

    // The radio hydrated behind the clicked song and it played on: Previous has a track of its
    // own to reach now, so the kept queue and the line go.
    q.items.push(song("radio", None));
    q.seek_to(1);
    assert_eq!(prev_track_title(&q), None);
    // And back at the head (repeat-all wrapped, or the first row was clicked) it stays gone.
    q.seek_to(0);
    assert_eq!(prev_track_title(&q), None);
}

/// An empty queue is not a context worth coming back to — Previous would land on nothing.
#[test]
fn nothing_is_kept_from_an_empty_queue() {
    let mut q = QueueState::default();
    q.keep_context(0.0);
    assert!(q.prev_context.is_none());
}

/// Two resolves of one id share a turn, so the second waits for the first and then reads its
/// cached URL. A different id never waits, and a finished id leaves the map.
#[test]
fn resolves_of_one_id_take_turns() {
    let busy = Default::default();
    let a = super::resolve_turn(&busy, "a");
    let again = super::resolve_turn(&busy, "a");
    assert!(std::sync::Arc::ptr_eq(&a, &again));
    {
        let _held = a.try_lock().unwrap();
        assert!(again.try_lock().is_err(), "the second resolve of `a` must wait its turn");
        assert!(super::resolve_turn(&busy, "b").try_lock().is_ok());
    }
    drop((a, again));
    let _c = super::resolve_turn(&busy, "c");
    assert_eq!(busy.lock().unwrap().len(), 1, "finished ids are pruned");
}
