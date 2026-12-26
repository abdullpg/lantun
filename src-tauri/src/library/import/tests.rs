use super::*;

fn src(title: &str, artists: &[&str], album: Option<&str>, secs: Option<u64>) -> SourceTrack {
    SourceTrack {
        id: None,
        title: title.into(),
        artists: artists.iter().map(|a| a.to_string()).collect(),
        album: album.map(Into::into),
        duration_ms: secs.map(|s| s * 1000),
        explicit: None,
    }
}

fn song(id: &str, title: &str, artists: &str, album: Option<&str>, duration: &str) -> SongItem {
    serde_json::from_value(serde_json::json!({
        "video_id": id, "title": title, "artists": artists, "album": album, "duration": duration,
    }))
    .unwrap()
}

/// The candidate `src` would pick out of `cands`, and its tier.
fn best(src: &SourceTrack, cands: Vec<SongItem>) -> (Tier, Option<String>) {
    let mut ranked = Vec::new();
    rank(src, cands, &mut ranked);
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (tier, pick, _) = classify(ranked);
    (tier, pick.map(|p| p.video_id))
}

#[test]
fn normalizing() {
    assert_eq!(norm("Beyoncé \u{2013} Don't Stop (Me Now)!"), "beyonce dont stop me now");
    assert_eq!(norm("Simon & Garfunkel"), "simon and garfunkel");
    assert_eq!(norm("夜に駆ける"), "夜に駆ける");
    assert_eq!(strip_dressing("Panama - 2015 Remaster").0, "Panama");
    assert_eq!(strip_dressing("Get Lucky (feat. Pharrell Williams)").0, "Get Lucky");
    assert_eq!(strip_dressing("Mask Off ft. Kendrick Lamar").0, "Mask Off");
    assert_eq!(strip_dressing("(Intro)").0, "(Intro)");
    assert_eq!(versions(&strip_dressing("Creep - Acoustic").1), ["acoustic"]);
    assert_eq!(versions(&strip_dressing("Love Story (Taylor's Version)").1), ["taylors"]);
    assert!(versions(&strip_dressing("Jump - 2015 Remaster").1).is_empty());
    assert_eq!(
        query(&src("Creep - Acoustic", &["Radiohead"], None, None)),
        "Creep acoustic Radiohead"
    );
}

#[test]
fn dice_counts_chars_not_bytes() {
    // 4 of 4 and 5 bigrams shared: 8/9. strsim gave 8/31 here (15 and 18 bytes).
    assert!((sorensen_dice("夜に駆ける", "夜に駆けるよ") - 8.0 / 9.0).abs() < 1e-9);
    for (a, b) in [("night", "nacht"), ("get lucky", "get lucky radio edit"), ("a", "ab")] {
        assert_eq!(sorensen_dice(a, b), strsim::sorensen_dice(a, b));
    }
}

#[test]
fn remaster_matches_the_plain_upload() {
    let s = src("Panama - 2015 Remaster", &["Van Halen"], Some("1984 (Remastered)"), Some(210));
    assert_eq!(
        best(&s, vec![song("a", "Panama", "Van Halen", Some("1984"), "3:31")]),
        (Tier::Matched, Some("a".into()))
    );
}

#[test]
fn live_loses_to_studio() {
    let s = src("Creep", &["Radiohead"], Some("Pablo Honey"), Some(238));
    let cands = vec![
        song("live", "Creep (Live)", "Radiohead", None, "4:20"),
        song("studio", "Creep", "Radiohead", Some("Pablo Honey"), "3:59"),
    ];
    assert_eq!(best(&s, cands), (Tier::Matched, Some("studio".into())));
}

#[test]
fn cover_by_someone_else_is_not_a_match() {
    let s = src("Hallelujah", &["Jeff Buckley"], Some("Grace"), Some(414));
    let (tier, _) = best(&s, vec![song("c", "Hallelujah", "Pentatonix", None, "4:29")]);
    assert_ne!(tier, Tier::Matched);
}

#[test]
fn featured_artist_in_the_title() {
    let s = src("Get Lucky", &["Daft Punk", "Pharrell Williams", "Nile Rodgers"], None, Some(369));
    let cands = vec![song(
        "g",
        "Get Lucky (feat. Pharrell Williams & Nile Rodgers)",
        "Daft Punk",
        Some("Random Access Memories"),
        "6:09",
    )];
    assert_eq!(best(&s, cands), (Tier::Matched, Some("g".into())));
}

#[test]
fn wrong_length_needs_a_look() {
    // Right name, right artist, a minute too long: an extended mix or a video with an intro.
    let s = src("Blinding Lights", &["The Weeknd"], None, Some(200));
    let (tier, _) = best(&s, vec![song("x", "Blinding Lights", "The Weeknd", None, "4:22")]);
    assert_eq!(tier, Tier::Check);
}

#[test]
fn explicit_breaks_the_tie() {
    let mut s = src("HUMBLE.", &["Kendrick Lamar"], None, Some(177));
    s.explicit = Some(true);
    let mut clean = song("clean", "HUMBLE.", "Kendrick Lamar", None, "2:57");
    clean.explicit = false;
    let mut dirty = song("dirty", "HUMBLE.", "Kendrick Lamar", None, "2:57");
    dirty.explicit = true;
    assert_eq!(best(&s, vec![clean, dirty]).1.as_deref(), Some("dirty"));
}

#[test]
fn non_latin_titles() {
    let s = src("夜に駆ける", &["YOASOBI"], None, Some(261));
    assert_eq!(
        best(&s, vec![song("y", "夜に駆ける", "YOASOBI", None, "4:21")]),
        (Tier::Matched, Some("y".into()))
    );
}

#[test]
fn nothing_close_is_missing() {
    let s = src("Some Obscure Demo", &["Nobody Known"], None, Some(100));
    assert_eq!(
        best(&s, vec![song("z", "Bohemian Rhapsody", "Queen", None, "5:55")]).0,
        Tier::Missing
    );
    assert_eq!(best(&s, vec![]).0, Tier::Missing);
}

#[test]
fn album_cards() {
    let want = SavedAlbum { title: "1984 (Remastered)".into(), artist: "Van Halen".into() };
    let card = |title: &str, sub: &str| BrowseItem {
        kind: "album",
        id: "MPRE".into(),
        title: title.into(),
        subtitle: Some(sub.into()),
        thumbnail: None,
        duration: None,
        album_id: None,
        artist_runs: Vec::new(),
        play_count: None,
        is_video: false,
        is_upload: false,
        explicit: false,
    };
    assert!(album_score(&want, &card("1984", "Album \u{2022} Van Halen \u{2022} 1984")) >= 0.75);
    assert!(
        album_score(&want, &card("1984", "Album \u{2022} Some Tribute Band \u{2022} 2004")) < 0.75
    );
}

#[test]
fn requests_queue_behind_each_other() {
    let mut p = Pacer { last: None, since_break: 0 };
    let now = Instant::now();
    let gap = Duration::from_secs(2);
    assert_eq!(reserve(&mut p, now, gap), now);
    // Two more asked for at the same moment get consecutive slots, not the same one.
    assert_eq!(reserve(&mut p, now, gap), now + gap);
    assert_eq!(reserve(&mut p, now, gap), now + gap * 2);
    // After a long idle the next one goes straight away.
    let later = now + Duration::from_secs(60);
    assert_eq!(reserve(&mut p, later, gap), later);
}

#[test]
fn only_a_refused_track_halves_the_batch() {
    let http = |code: u16| {
        let r = tauri::http::Response::builder().status(code).body(Vec::<u8>::new()).unwrap();
        innertube::Error::Http(reqwest::Response::from(r).error_for_status().unwrap_err())
    };
    for code in [500, 503, 429, 403] {
        assert!(stops_adding(&http(code)), "{code}");
    }
    assert!(stops_adding(&innertube::Error::SessionExpired));
    assert!(!stops_adding(&http(400)));
    assert!(!stops_adding(&innertube::Error::Other("YouTube refused the playlist edit.".into())));
}

#[test]
fn try_again_knows_which_lists_are_finished() {
    let list = |name: &str, n: usize| SourceList {
        kind: ListKind::Playlist,
        name: name.into(),
        owner: None,
        cover: None,
        url: Some(format!("https://open.spotify.com/playlist/{name}")),
        tracks: (0..n).map(|k| src(&format!("{name} {k}"), &["x"], None, None)).collect(),
        skipped: 0,
        truncated: false,
    };
    // Lists 4 and 1 of what was read; the second is over YouTube's cap, nothing missing.
    let mut j = Job::new(1, vec![list("a", 2), list("b", YTM_PLAYLIST_MAX + 1)]);
    j.picked = vec![4, 1];
    let mut s = song("", "t", "x", None, "3:00");
    for i in 0..j.rows.len() {
        s.video_id = format!("v{i}");
        j.resolve(i, (Tier::Matched, Some(s.clone()), Vec::new()));
    }
    let got: Vec<_> = plan(&j, &HashMap::new(), false)
        .iter()
        .map(|p| (p.name.clone(), p.finishes, p.url.is_some()))
        .collect();
    // Made last, the first part finishes its list. A split list isn't linked to Spotify.
    assert_eq!(
        got,
        [("a".into(), Some(4), true), ("b".into(), Some(1), false), ("b (2)".into(), None, false)]
    );
}

#[test]
fn hourly_budget() {
    let now = 10_000;
    assert_eq!(over_budget((0, 0), now), None);
    assert_eq!(over_budget((now - 10, SEARCHES_PER_HOUR - 1), now), None);
    assert_eq!(over_budget((now - 10, SEARCHES_PER_HOUR), now), Some(now - 10 + HOUR));
    // An hour on, the window starts over.
    assert_eq!(over_budget((now - HOUR, SEARCHES_PER_HOUR), now), None);
    assert_eq!(spend((now - 10, 5), now), (now - 10, 6));
    assert_eq!(spend((now - HOUR, SEARCHES_PER_HOUR), now), (now, 1));
}

/// Rows from letters: video "a" has handle "A".
fn rows(videos: &str) -> Vec<(String, String)> {
    videos.chars().map(|c| (c.to_string(), c.to_ascii_uppercase().to_string())).collect()
}

fn videos(rows: &[(String, String)]) -> String {
    rows.iter().map(|(v, _)| v.as_str()).collect()
}

/// What YouTube does with the moves: one after another, each in front of its successor.
fn apply(mut list: Vec<String>, moves: &[(String, Option<String>)]) -> Vec<String> {
    for (h, before) in moves {
        list.retain(|x| x != h);
        let at = before.as_ref().map_or(list.len(), |b| list.iter().position(|x| x == b).unwrap());
        list.insert(at, h.clone());
    }
    list
}

fn order(videos: &str) -> Vec<String> {
    videos.chars().map(String::from).collect()
}

#[test]
fn follows_spotify_order() {
    // #525: D went to the top on Spotify, the update appended it.
    let now = rows("abcd");
    let sorted = spotify_order(&now, &order("dabc"));
    assert_eq!(videos(&sorted), "dabc");
    let handles = |r: &[(String, String)]| r.iter().map(|(_, h)| h.clone()).collect::<Vec<_>>();
    let steps = moves(&handles(&now), &handles(&sorted));
    assert_eq!(steps, [("D".to_string(), Some("A".to_string()))], "one move, not four");

    // x was added here by hand: it keeps its place, Spotify's songs fill the others.
    assert_eq!(videos(&spotify_order(&rows("axbcd"), &order("dcba"))), "dxcba");
    // A second copy of a Spotify song is the user's.
    assert_eq!(videos(&spotify_order(&rows("abab"), &order("ba"))), "baab");
    // A song YouTube wouldn't take is simply not there to place.
    assert_eq!(videos(&spotify_order(&rows("ab"), &order("bza"))), "ba");
}

#[test]
fn moves_reach_any_order() {
    let from: Vec<String> = (0..40).map(|i| i.to_string()).collect();
    let mut seed = 7u64;
    for _ in 0..200 {
        let mut to = from.clone();
        for i in (1..to.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            to.swap(i, (seed >> 33) as usize % (i + 1));
        }
        assert_eq!(apply(from.clone(), &moves(&from, &to)), to);
    }
    assert!(moves(&from, &from).is_empty());
    // Just added, wherever YouTube put it: at the end, or at the top with "add to top" set.
    let to: Vec<String> = ["new", "0", "1", "2"].map(String::from).into();
    let old: Vec<String> = ["0", "1", "2"].map(String::from).into();
    for start in [["0", "1", "2", "new"], ["new", "0", "1", "2"]] {
        let start: Vec<String> = start.map(String::from).into();
        assert_eq!(apply(start, &moves(&old, &to)), to);
    }
    let reversed: Vec<String> = from.iter().rev().cloned().collect();
    assert_eq!(moves(&from, &reversed).len(), from.len() - 1);
}

#[test]
fn bot_checks() {
    assert!(is_bot_check("Sign in to confirm you\u{2019}re not a bot"));
    assert!(is_bot_check("Melde dich an, um zu best\u{e4}tigen, dass du kein Bot bist"));
    assert!(is_bot_check("Connectez-vous pour confirmer que vous n'\u{ea}tes pas un robot"));
    assert!(!is_bot_check("This video is not available in your country"));
    // "both" has "bot" in it; only the word counts.
    assert!(!is_bot_check("Not available on both"));
}
