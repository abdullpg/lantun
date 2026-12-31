use super::*;

#[test]
fn storage_tally_sorts_the_data_and_local_dirs() {
    let root = tempfile::tempdir().unwrap();
    let (data, local) = (root.path().join("data"), root.path().join("local"));
    let put = |dir: &std::path::Path, rel: &str, n: usize| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![0u8; n]).unwrap();
    };
    put(&data, "db/lantun.sqlite", 100);
    put(&data, "db/lantun.sqlite-wal", 10);
    put(&data, "db/lantun.corrupt-1.sqlite", 1);
    put(&data, "logs/lantun.log", 5);
    put(&data, "downloads/dQw4w9WgXcQ.m4a", 1000);
    put(&data, "WebKitCache/Version 16/r", 50);
    put(&data, "localstorage/s", 3);
    put(&local, "cache/stream/a", 20);
    put(&local, "cache/audio/b.m4a", 60);
    put(&local, "cache/karaoke/x/y.flac", 300);
    put(&local, "cache/player/p.js", 7);
    put(&local, "models/m.onnx", 40);
    put(&local, "runtime/onnx/lib.so", 2);
    put(&local, "EBWebView/Default/f", 4);
    assert_eq!(
        tally(&data, &local),
        StorageUsage {
            library: 111,
            downloads: 1000,
            audio: 20,
            long_cache: 60,
            karaoke: 300,
            models: 42,
            web: 57,
            other: 12
        }
    );
    assert_eq!(tally(&data, &data).library, 111, "one folder for both is counted once");
}

#[test]
fn web_caches_are_dropped_only_past_the_cap() {
    let dir = std::env::temp_dir().join(format!("limusic-webcache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let put = |rel: &str| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![0u8; 100]).unwrap();
    };
    put("Local Storage/keep");
    trim_web_caches(&dir, 200, "one");
    put("Cache/Cache_Data/a");
    put("Code Cache/js/b");
    assert_eq!(trim_web_caches(&dir, 200, "one"), 0, "same build, at the cap: nothing goes");
    assert_eq!(trim_web_caches(&dir, 200, "two"), 100, "another build's scripts are unused");
    assert!(dir.join("Cache/Cache_Data/a").exists() && !dir.join("Code Cache").exists());
    put("Code Cache/js/b");
    assert_eq!(trim_web_caches(&dir, 199, "two"), 200);
    assert!(!dir.join("Cache").exists() && !dir.join("Code Cache").exists());
    assert!(dir.join("Local Storage/keep").exists(), "settings are not a cache");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Official channels only, one card per stream, most watched first (#424).
#[test]
fn live_keeps_official_streams_once_each_by_viewers() {
    let live = |id: &str, title: &str, watching, official| innertube::LiveVideo {
        item: BrowseItem {
            kind: "song",
            id: id.into(),
            title: title.into(),
            subtitle: None,
            thumbnail: None,
            duration: None,
            album_id: None,
            artist_runs: vec![],
            play_count: None,
            is_video: false,
            is_upload: false,
            explicit: false,
        },
        watching,
        official,
    };
    let picked = pick_live(vec![
        live("a", "Lofi Radio", 100, true),
        live("b", "Re-upload", 999, false),
        live("c", "lofi radio", 50, true), // the same title on another channel
        live("a", "Lofi Radio", 100, true), // the same stream from a second query
        live("d", "Jazz Cafe", 200, true),
    ]);
    let ids: Vec<_> = picked.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["d", "a"]);

    // Three per channel at most, the most watched three.
    let one = |id: &str, watching| {
        let mut l = live(id, id, watching, true);
        l.item.subtitle = Some("Lofi Girl".into());
        l
    };
    let picked = pick_live((1..=5).map(|n| one(&n.to_string(), n)).collect());
    let ids: Vec<_> = picked.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["5", "4", "3"]);
}

#[test]
fn on_repeat_rows_shed_the_queue_slot_they_were_played_from() {
    let played = SongItem {
        video_id: "abc".into(),
        title: "Grace".into(),
        queued: true,
        queued_by: Some("simohypers".into()),
        autoplay: true,
        set_video_id: Some("SVI".into()),
        ..Default::default()
    };
    let row = shed_queue_context(played.clone());
    assert_eq!(
        row,
        SongItem { video_id: "abc".into(), title: "Grace".into(), ..Default::default() }
    );
    assert_eq!(row.title, played.title, "the song itself survives");
}

fn heard(id: &str, title: &str) -> SongItem {
    SongItem {
        video_id: id.into(),
        title: title.into(),
        artists: "underscores".into(),
        artist_id: Some("UCunderscores".into()),
        album: Some("fishmonger".into()),
        album_id: Some("MPREb_old".into()),
        explicit: true,
        ..Default::default()
    }
}

fn album_card(id: &str, title: &str, by: &str, by_id: Option<&str>, explicit: bool) -> BrowseItem {
    BrowseItem {
        kind: "album",
        id: id.into(),
        title: title.into(),
        subtitle: Some(format!("Album • {by} • 2021")),
        thumbnail: None,
        duration: None,
        album_id: None,
        artist_runs: vec![innertube::models::metadata::ArtistRun {
            text: by.into(),
            id: by_id.map(Into::into),
        }],
        play_count: None,
        is_video: false,
        is_upload: false,
        explicit,
    }
}

/// #797: the re-release has the album's title and artist, and is as explicit as it was.
#[test]
fn a_taken_down_album_is_found_by_its_title_and_artist() {
    let songs = [heard("a", "The fish song")];
    let pick = |cards: &[BrowseItem]| replacement("MPREb_old", &songs, cards).map(|c| c.id.clone());
    let cards = [
        album_card("MPREb_old", "fishmonger", "underscores", Some("UCunderscores"), true),
        album_card(
            "MPREb_bsides",
            "fishmonger (b-sides and demos)",
            "underscoresfan79",
            None,
            false,
        ),
        album_card("MPREb_clean", "Fishmonger", "underscores", Some("UCunderscores"), false),
        album_card("MPREb_new", "fishmonger", "underscores", None, true),
    ];
    assert_eq!(pick(&cards).as_deref(), Some("MPREb_new"), "explicit, matched by name");
    assert_eq!(pick(&cards[..3]).as_deref(), Some("MPREb_clean"), "clean when that's all");
    assert_eq!(pick(&cards[..2]), None, "not itself, nor another title");
    let tribute = [album_card("MPREb_t", "fishmonger", "Someone Else", Some("UCx"), true)];
    assert_eq!(pick(&tribute), None, "another artist's album of the same name");
}

#[test]
fn plays_move_onto_the_track_of_the_same_title_once() {
    let new =
        |id: &str, title: &str| SongItem { album_id: Some("MPREb_new".into()), ..heard(id, title) };
    let tracks = [new("n1", "The fish song"), new("n2", "70%"), new("same", "Bozo bozo bozo")];
    let mv = SongItem { is_video: true, ..heard("mv", "The fish song") };
    let moves = pair_tracks(
        &[
            mv,
            heard("o1", "the FISH song"),
            heard("o2", "70%"),
            heard("o3", "70%"),
            heard("same", "Bozo bozo bozo"),
            heard("o4", "Dropped from the re-release"),
        ],
        &tracks,
    );
    let ids: Vec<_> = moves.iter().map(|(a, b, _)| (a.as_str(), b.as_str())).collect();
    assert_eq!(ids, [("o1", "n1"), ("o2", "n2")]);
    let json: SongItem = serde_json::from_str(&moves[0].2).unwrap();
    assert_eq!(json, tracks[0], "the new track is what the history shows from now on");
}
