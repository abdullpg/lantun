/// A "show more" page is fetched by a token that is new on every visit: at the bound, those
/// go before any page a visit opens by name.
#[test]
fn snapshot_pruning_drops_continuation_pages_first() {
    let db = Db::open(std::path::Path::new(":memory:")).unwrap();
    db.put_snapshot("a|home_more:tok", "{}", 10_000);
    db.put_snapshot("a|playlist_more:None:tok", "{}", 10_000);
    for i in 0..600 {
        db.put_snapshot(&format!("a|album:{i}"), "{}", i);
    }
    assert!(!db.has_snapshot("a|home_more:tok"));
    assert!(!db.has_snapshot("a|playlist_more:None:tok"));
    assert!(db.has_snapshot("a|album:0"));
}
#[test]
fn a_song_owed_to_the_cache_survives_failures_until_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let d = Db::open(&dir.path().join("t.db")).unwrap();
    d.put_pending_cache("a", 100, None);
    d.failed_pending_cache("a", 2);
    d.put_pending_cache("a", 100, None); // played again: the count stays
    assert_eq!(d.pending_cache().len(), 1);
    d.failed_pending_cache("a", 2);
    assert!(d.pending_cache().is_empty());
}

use super::*;

fn db() -> Db {
    Db::open(std::path::Path::new(":memory:")).unwrap()
}

#[test]
fn songs_for_the_hour_need_two_days_at_that_time() {
    const DAY: i64 = 86_400;
    let d = db();
    let now = 1_750_000_000;
    for (id, at) in [("often", now - DAY), ("often", now - 2 * DAY), ("once", now - DAY)] {
        d.record_listen(id, id, at, 200);
    }
    for day in 1..4 {
        d.record_listen("other-hour", "other-hour", now - day * DAY - DAY / 2, 200);
        d.record_listen("skipped", "skipped", now - day * DAY, 5);
    }
    assert_eq!(d.songs_for_hour(now, 12), vec!["often".to_string()]);
}

#[test]
fn an_artists_listens_count_only_that_artist() {
    let d = db();
    d.record_listen("a", r#"{"artist_id":"UC1"}"#, 100, 200);
    d.record_listen("a", r#"{"artist_id":"UC1"}"#, 200, 200);
    d.record_listen("b", r#"{"artist_id":"UC12"}"#, 300, 200);
    d.record_listen("c", r#"{"artist_id":"UC1"}"#, 400, 5);
    let (plays, secs, top) = d.artist_listens("UC1", 3);
    assert_eq!((plays, secs, top.len(), top[0].1), (2, 400, 1, 2));
}

fn lyr(text: &str, offset: i64) -> String {
    format!(
        r#"{{"offset_ms":{offset},"lines":[{{"time_ms":5000,"text":"{text}","translation":"selamat tinggal"}}]}}"#
    )
}

#[test]
fn lyric_search_follows_the_cache() {
    let d = db();
    d.put_lyrics("a", Some(&lyr("Hold on, don't let go", 500)), 1);
    let hit = &d.search_lyrics("hold on")[0];
    assert_eq!((hit.video_id.as_str(), hit.start), ("a", Some(5.5)));
    assert_eq!(d.search_lyrics("tinggal").len(), 1);
    d.put_lyrics("a", Some(&lyr("Dernière danse", -9000)), 2);
    assert!(d.search_lyrics("hold").is_empty());
    assert_eq!(d.search_lyrics("derniere")[0].start, Some(0.0));
    d.put_lyrics("j", Some(&lyr("夜に駆ける君と", 0)), 3);
    assert_eq!(d.search_lyrics("駆ける")[0].video_id, "j");
    d.delete_lyrics("a");
    assert!(d.search_lyrics("derniere").is_empty());
    d.clear_lyrics_cache();
    assert!(d.search_lyrics("駆ける").is_empty());
}

#[test]
fn clearing_lyrics_keeps_only_the_pinned_ones_searchable() {
    let d = db();
    let pinned = r#"{"pinned":true,"lines":[{"time_ms":1000,"text":"stay with me"}]}"#;
    d.put_lyrics("kept", Some(pinned), 1);
    d.put_lyrics("gone", Some(&lyr("Hold on", 0)), 1);
    d.clear_lyrics_cache();
    let found = d.search_lyrics("stay");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].video_id, "kept");
    assert!(d.search_lyrics("hold").is_empty());
    // `search_lyrics` could hide a doubled row; count the index itself.
    let rows: i64 =
        d.0.lock().unwrap().query_row("SELECT count(*) FROM lyrics_fts", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 1);
    // Without an index the cache still clears.
    d.0.lock()
        .unwrap()
        .execute_batch(
            "DROP TRIGGER lyrics_fts_ai; DROP TRIGGER lyrics_fts_au; DROP TRIGGER lyrics_fts_ad; DROP TABLE lyrics_fts;",
        )
        .unwrap();
    d.put_lyrics("gone", Some(&lyr("Hold on", 0)), 1);
    d.clear_lyrics_cache();
    assert!(d.get_lyrics("gone", 1, 60).is_none());
    assert!(d.get_lyrics("kept", 1, 60).is_some());
}

#[test]
fn songs_kept_on_disk_keep_their_lyrics_and_are_asked_for_when_missing() {
    let d = db();
    d.enqueue_download("down", "T", "A", None, 200, 1);
    d.set_download_done("down", "/d/down.webm", 10);
    d.enqueue_download("queued", "T", "A", None, 200, 1);
    d.put_audio_cache("long", "/c/long.m4a", 10, 1);
    d.put_song_meta(
        "long",
        r#"{"video_id":"long","title":"L","artists":"B","album":"C","duration":"3:05"}"#,
    );
    // Cached before `song_meta` existed: its title comes from the listening history.
    d.put_audio_cache("old", "/c/old.m4a", 10, 1);
    d.0.lock()
        .unwrap()
        .execute(
            "INSERT INTO listen_songs VALUES('old', '{\"title\":\"O\",\"artists\":\"Z\"}')",
            [],
        )
        .unwrap();
    let mut want = d.missing_offline_lyrics(1_000, 60);
    want.sort_by(|a, b| a.video_id.cmp(&b.video_id));
    let got: Vec<_> = want
        .iter()
        .map(|w| (w.video_id.as_str(), w.title.as_str(), w.duration_secs, w.clock.as_deref()))
        .collect();
    assert_eq!(
        got,
        [
            ("down", "T", Some(200), None),
            ("long", "L", None, Some("3:05")),
            ("old", "O", None, None)
        ]
    );

    d.put_lyrics("down", Some(&lyr("Hold on", 0)), 1);
    d.put_lyrics("long", None, 990);
    d.put_lyrics("old", None, 990);
    assert!(d.missing_offline_lyrics(1_000, 60).is_empty());
    // An old "no lyrics" verdict is asked again.
    assert_eq!(d.missing_offline_lyrics(2_000, 60).len(), 2);

    let ready = d.offline_ready();
    assert_eq!((ready.songs, ready.lyrics, ready.no_lyrics, ready.covers), (3, 1, 2, 0));

    d.put_lyrics("long", Some(&lyr("Stay", 0)), 1);
    d.put_lyrics("streamed", Some(&lyr("Bye", 0)), 1);
    d.clear_lyrics_cache();
    assert!(d.get_lyrics("down", 1, 60).is_some());
    assert!(d.get_lyrics("long", 1, 60).is_some());
    assert!(d.get_lyrics("streamed", 1, 60).is_none());
}

#[test]
fn clear_caches_clears_lyrics_the_linear_way() {
    let d = db();
    let pinned = r#"{"pinned":true,"lines":[{"time_ms":1000,"text":"stay with me"}]}"#;
    d.put_lyrics("kept", Some(pinned), 1);
    d.put_lyrics("gone", Some(&lyr("Hold on", 0)), 1);
    // A row no lyrics own: the delete triggers leave it, only rebuilding the index drops it.
    d.0.lock()
        .unwrap()
        .execute("INSERT INTO lyrics_fts(video_id, text) VALUES('orphan', 'x')", [])
        .unwrap();
    d.clear_stream_cache();
    assert!(d.search_lyrics("hold").is_empty());
    assert_eq!(d.search_lyrics("stay").len(), 1);
    let rows: i64 =
        d.0.lock().unwrap().query_row("SELECT count(*) FROM lyrics_fts", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 1);
}

#[test]
fn lyric_search_takes_input_as_text() {
    let d = db();
    d.put_lyrics("a", Some(&lyr("Hold on, don't let go", 0)), 1);
    assert_eq!(d.search_lyrics("hold, on? don't!").len(), 1);
    for q in ["", "  ", "on go", "\"", "***", "NEAR(", "hold OR zzz"] {
        assert!(d.search_lyrics(q).is_empty(), "{q}");
    }
}

#[test]
fn lyrics_that_cannot_be_indexed_are_still_saved() {
    let d = db();
    d.put_lyrics("bad", Some("not json"), 1);
    d.put_lyrics("none", None, 1);
    assert_eq!(d.get_lyrics("bad", 1, 60), Some(Some("not json".into())));
    // Valid JSON of the wrong shape, on both the insert and the update path.
    let odd = r#"{"lines":["abc"]}"#;
    for id in ["odd", "bad"] {
        d.put_lyrics(id, Some(odd), 2);
        assert_eq!(d.get_lyrics(id, 2, 60), Some(Some(odd.into())));
    }
}

#[test]
fn lyrics_saved_before_the_index_are_backfilled_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.db");
    {
        let d = Db::open(&path).unwrap();
        d.0.lock().unwrap().execute_batch(
            "DROP TRIGGER lyrics_fts_ai; DROP TRIGGER lyrics_fts_au; DROP TRIGGER lyrics_fts_ad; DROP TABLE lyrics_fts;",
        ).unwrap();
        d.put_lyrics("a", Some(&lyr("Hold on", 0)), 1);
    }
    drop(Db::open(&path).unwrap());
    assert_eq!(Db::open(&path).unwrap().search_lyrics("hold").len(), 1);
}

#[test]
fn protected_settings_round_trip_without_plaintext_storage() {
    let d = db();
    for (key, value) in [
        ("session_cookie", "SAPISID=secret-cookie; SID=another-secret"),
        ("data_sync_id", "delegation-secret"),
        ("selected_identity_json", r#"{"data_sync_id":"delegation-secret"}"#),
        ("visitor_data", "visitor-secret"),
        ("listenbrainz_token", "listenbrainz-secret"),
        ("lastfm_session_key", "lastfm-secret"),
        ("limusic_token", "limusic-secret"),
        ("potoken_session", "potoken-secret"),
    ] {
        d.set_setting(key, value);
        assert_eq!(d.get_setting(key).as_deref(), Some(value));
        let raw: String =
            d.0.lock()
                .unwrap()
                .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
                .unwrap();
        assert_ne!(raw, value, "{key} must not be stored in plaintext");
        assert!(raw.starts_with("enc1:"), "{key} must be encrypted");
    }
}

#[test]
fn top_plays_ranks_by_count_then_recency_and_carries_the_latest_metadata() {
    let d = db();
    // "a" twice, "b" three times, "c" once but most recently, "old" outside the window.
    for (id, json, at) in [
        ("old", "{\"old\":1}", 100),
        ("a", "{\"a\":1}", 1_000),
        ("a", "{\"a\":2}", 1_100),
        ("b", "{\"b\":1}", 1_000),
        ("b", "{\"b\":2}", 1_050),
        ("b", "{\"b\":3}", 1_060),
        ("c", "{\"c\":1}", 2_000),
    ] {
        d.record_listen(id, json, at, 0);
    }

    let top = d.top_plays(900, 20);
    assert_eq!(
        top,
        vec![
            ("{\"b\":3}".into(), 3), // most plays
            ("{\"a\":2}".into(), 2), // latest json wins for a song, not the first
            ("{\"c\":1}".into(), 1), // ties on count break toward the recent play
        ],
        "'old' is outside the window and must not appear"
    );
    assert_eq!(d.top_plays(900, 2).len(), 2, "limit applies");

    // Same rows through `play_counts`: every song, not a top N, and no metadata.
    let mut counts = d.play_counts(900);
    counts.sort();
    assert_eq!(counts, vec![("a".into(), 2), ("b".into(), 3), ("c".into(), 1)]);
    assert!(
        d.play_counts(1_500) == vec![("c".into(), 1)],
        "`since` cuts the same way it does for top_plays"
    );

    let mut last = d.last_played(900);
    last.sort();
    assert_eq!(last, vec![("a".into(), 1_100), ("b".into(), 1_060), ("c".into(), 2_000)]);
}

/// #797: a re-released album's plays move to the new ids, whole, and nothing else moves.
#[test]
fn recap_reads_earlier_songs_and_release_years() {
    let d = db();
    d.record_listen("a", r#"{"video_id":"a"}"#, 100, 30);
    d.record_listen("b", r#"{"video_id":"b"}"#, 300, 30);
    assert_eq!(d.listening(200, 400).earlier, [r#"{"video_id":"a"}"#]);

    d.put_song_meta("a", r#"{"video_id":"a","year":"1999"}"#);
    d.put_snapshot("acct|album:MPREx", r#"{"items":[{},{"year":"2004"}]}"#, 1);
    d.put_snapshot("acct|artist:MPREy", r#"{"items":[{"year":"1"}]}"#, 1);
    assert_eq!(d.release_year("a", Some("MPREx")).as_deref(), Some("1999"));
    assert_eq!(d.release_year("b", Some("MPREx")).as_deref(), Some("2004"));
    assert_eq!(d.release_year("b", Some("MPREy")), None);
    assert_eq!(d.release_year("b", None), None);
}

#[test]
fn listens_move_to_a_re_released_album() {
    let d = db();
    let song = |id: &str, album: &str| format!(r#"{{"video_id":"{id}","album_id":"{album}"}}"#);
    d.record_listen("old1", &song("old1", "MPREb_old"), 100, 30);
    d.record_listen("old1", &song("old1", "MPREb_old"), 200, 40);
    d.record_listen("old2", &song("old2", "MPREb_old"), 300, 50);
    d.record_listen("new2", &song("new2", "MPREb_new"), 400, 60);
    d.record_listen("other", &song("other", "MPREb_x"), 500, 70);

    let mut heard = d.album_listens("MPREb_old");
    heard.sort();
    assert_eq!(heard, vec![song("old1", "MPREb_old"), song("old2", "MPREb_old")]);

    d.move_listens(&[
        ("old1".into(), "new1".into(), song("new1", "MPREb_new")),
        ("old2".into(), "new2".into(), song("new2-fresh", "MPREb_new")),
    ]);
    let mut counts = d.play_counts(0);
    counts.sort();
    assert_eq!(counts, vec![("new1".into(), 2), ("new2".into(), 2), ("other".into(), 1)]);
    assert!(d.album_listens("MPREb_old").is_empty(), "the old songs are gone");
    let mut heard = d.album_listens("MPREb_new");
    heard.sort();
    assert_eq!(
        heard,
        vec![song("new1", "MPREb_new"), song("new2", "MPREb_new")],
        "new1 takes the given song; new2 keeps the one it was last played as"
    );
    let secs: i64 = d.listened_songs(0, 1_000).iter().map(|s| s.2).sum();
    assert_eq!(secs, 250, "time heard moves with the plays");
}

/// Ecosystem sync: a linked device's play is stored once with its longest time, a song this
/// desktop knows keeps its own metadata, and only our own plays go back out, files left out.
#[test]
fn plays_from_a_linked_device() {
    let d = db();
    let mine = r#"{"video_id":"mine"}"#;
    d.record_listen("mine", mine, 100, 30);
    d.record_listen("LOCAL:/home/me/a.mp3", "{}", 150, 30);
    let theirs = |id: &str| format!(r#"{{"video_id":"{id}","title":"theirs"}}"#);
    d.save_received_listens(
        "phone",
        &[("mine".into(), 200, 10, theirs("mine")), ("new".into(), 300, 20, theirs("new"))],
    );
    // Sent again: the open play has grown, and a resend that is shorter changes nothing.
    d.save_received_listens(
        "phone",
        &[("new".into(), 300, 90, theirs("new")), ("mine".into(), 200, 5, theirs("mine"))],
    );
    let mut heard: Vec<_> =
        d.listened_songs(0, 1_000).into_iter().map(|s| (s.0, s.1, s.2)).collect();
    heard.sort();
    assert_eq!(heard, vec![(mine.into(), 2, 40), (theirs("new"), 1, 90), ("{}".into(), 1, 30)]);
    assert_eq!(d.own_listens_since(0, 10), vec![(100, 30, mine.into())]);
    assert!(d.own_listens_since(101, 10).is_empty(), "inclusive cursor, nothing newer");
}

/// The first open with `origin` folds plays already stored twice into one, the longest.
#[test]
fn origin_migration_folds_repeated_plays() {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE listens (id INTEGER PRIMARY KEY, video_id TEXT NOT NULL,
                 played_at INTEGER NOT NULL, secs INTEGER NOT NULL);
             INSERT INTO listens(video_id, played_at, secs)
             VALUES ('a', 1, 10), ('a', 1, 40), ('a', 1, 40), ('a', 2, 5), ('b', 1, 7);",
    )
    .unwrap();
    listen_origin(&mut conn).unwrap();
    listen_origin(&mut conn).unwrap();
    let rows: Vec<(String, i64, i64)> = all(
        &conn,
        "SELECT video_id, played_at, secs FROM listens ORDER BY video_id, played_at",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    );
    assert_eq!(rows, vec![("a".into(), 1, 40), ("a".into(), 2, 5), ("b".into(), 1, 7)]);
    assert!(conn
        .execute("INSERT INTO listens(video_id, played_at, secs) VALUES('b', 1, 1)", [])
        .is_err());
}

/// A relinked device resends its history under a new id: each play stays one row, the longest,
/// and rows already doubled by older releases fold on open. Own plays never merge.
#[test]
fn a_relinked_device_counts_each_play_once() {
    let d = db();
    d.record_listen("a", "{}", 100, 30);
    let play = |id: &str, at, secs| (id.to_string(), at, secs, "{}".to_string());
    d.save_received_listens("old-id", &[play("a", 100, 20), play("b", 200, 50)]);
    d.save_received_listens("new-id", &[play("a", 100, 25), play("b", 200, 60)]);
    assert!(!d.save_received_listens("", &[play("c", 300, 5)]), "never as our own");
    let rows = |c: &Connection| -> Vec<(String, String, i64, i64)> {
        all(
            c,
            "SELECT origin, video_id, played_at, secs FROM listens ORDER BY video_id, origin",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
    };
    let conn = d.0.lock().unwrap();
    assert_eq!(
        rows(&conn),
        vec![
            ("".into(), "a".into(), 100, 30),
            ("old-id".into(), "a".into(), 100, 25),
            ("old-id".into(), "b".into(), 200, 60),
        ]
    );
    drop(conn);

    // What an older release left: the same plays under two ids.
    let mut c = Connection::open_in_memory().unwrap();
    c.execute_batch(
        "CREATE TABLE listens (id INTEGER PRIMARY KEY, video_id TEXT NOT NULL,
             played_at INTEGER NOT NULL, secs INTEGER NOT NULL);",
    )
    .unwrap();
    listen_origin(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO listens(origin, video_id, played_at, secs) VALUES
                 ('', 'a', 100, 30), ('x', 'a', 100, 20), ('y', 'a', 100, 40), ('z', 'a', 100, 40),
             ('x', 'b', 200, 50), ('y', 'b', 300, 50);",
    )
    .unwrap();
    listen_received_once(&mut c).unwrap();
    listen_received_once(&mut c).unwrap();
    assert_eq!(
        rows(&c),
        vec![
            ("".into(), "a".into(), 100, 30),
            ("z".into(), "a".into(), 100, 40),
            ("x".into(), "b".into(), 200, 50),
            ("y".into(), "b".into(), 300, 50),
        ]
    );
}

/// Moving a song onto its new id when both already hold the same play: one row, the longest,
/// and the move still happens. Our own play and a received one stay two plays.
#[test]
fn moving_plays_folds_the_same_play() {
    let d = db();
    d.record_listen("old", "{}", 100, 30);
    d.record_listen("new", "{}", 100, 10);
    let play = |id: &str, at, secs| (id.to_string(), at, secs, "{}".to_string());
    d.save_received_listens("phone", &[play("old", 100, 20), play("old", 300, 5)]);
    d.save_received_listens("tablet", &[play("new", 100, 50)]);
    d.move_listens(&[("old".into(), "new".into(), "{}".into())]);
    let conn = d.0.lock().unwrap();
    let rows: Vec<(String, String, i64, i64)> = all(
        &conn,
        "SELECT origin, video_id, played_at, secs FROM listens ORDER BY played_at, origin",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    );
    assert_eq!(
        rows,
        vec![
            ("".into(), "new".into(), 100, 30),
            ("tablet".into(), "new".into(), 100, 50),
            ("phone".into(), "new".into(), 300, 5),
        ]
    );
}

#[test]
fn playlist_index_replaces_patches_and_prunes() {
    let d = db();
    d.set_playlist_tracks("VL1", &["a".into(), "b".into()]);
    d.set_playlist_tracks("VL2", &["b".into()]);

    let m = d.playlist_memberships();
    assert_eq!(m["a"], vec!["VL1"]);
    let mut b = m["b"].clone();
    b.sort();
    assert_eq!(b, vec!["VL1", "VL2"], "one track can sit in several playlists");

    // A re-crawl is the whole list, so a track it no longer saw has to disappear with it.
    d.set_playlist_tracks("VL1", &["a".into()]);
    assert_eq!(d.playlist_memberships()["b"], vec!["VL2"]);

    // Single-track patches, the path an add or a remove made inside the app takes.
    d.add_playlist_track("VL2", "a");
    d.add_playlist_track("VL2", "a"); // idempotent: the index may already know
    let mut a = d.playlist_memberships()["a"].clone();
    a.sort();
    assert_eq!(a, vec!["VL1", "VL2"]);
    d.remove_playlist_track("VL2", "a");
    assert_eq!(d.playlist_memberships()["a"], vec!["VL1"]);

    d.forget_playlist("VL2");
    assert!(!d.playlist_memberships().contains_key("b"), "VL2 held b alone");

    // Retain keeps the named playlists and drops everything else, including on an empty list.
    d.set_playlist_tracks("VL3", &["c".into()]);
    d.retain_playlists(&["VL3".into()]);
    assert_eq!(d.playlist_memberships().keys().collect::<Vec<_>>(), vec!["c"]);
    d.retain_playlists(&[]);
    assert!(d.playlist_memberships().is_empty());
}

#[test]
fn local_playlists_hold_tracks_in_order_and_outlive_the_account_index() {
    let d = db();
    let song = |v: &str| (v.to_string(), format!(r#"{{"video_id":"{v}"}}"#));
    let a = d.create_local_playlist("Road trip", 10).unwrap();
    let b = d.create_local_playlist("Empty", 11).unwrap();
    assert_ne!(a, b);

    // A duplicate is refused per row, the rest of the batch still lands.
    let added = d.add_local_playlist_tracks(a, &[song("x"), song("y"), song("x")], 20).unwrap();
    assert_eq!(added, [true, true, false]);
    assert!(d.add_local_playlist_tracks(999, &[song("z")], 20).is_err(), "no such playlist");

    // Most recently changed first; the count and the first track come with the row.
    let all = d.local_playlists();
    assert_eq!(all.iter().map(|p| p.id).collect::<Vec<_>>(), [a, b]);
    assert_eq!((all[0].count, all[1].count), (2, 0));
    assert_eq!(all[0].first_song.as_deref(), Some(r#"{"video_id":"x"}"#));
    assert_eq!(all[1].first_song, None);
    let rows = d.local_playlist_tracks(a);
    assert_eq!(rows.iter().map(|r| r.1.contains('x')).collect::<Vec<_>>(), [true, false]);

    // The membership index names it by browseId, and the account-side prunes leave it alone.
    let key = format!("{}{a}", crate::state::LOCAL_PLAYLIST_PREFIX);
    d.set_playlist_tracks("VL1", &["x".into()]);
    d.clear_playlist_index();
    d.retain_playlists(&[]);
    assert_eq!(d.playlist_memberships()["x"], vec![key.clone()]);

    // A row id only removes inside its own playlist.
    d.remove_local_playlist_tracks(b, &[rows[0].0], 30).unwrap();
    assert_eq!(d.local_playlist_tracks(a).len(), 2);
    d.remove_local_playlist_tracks(a, &[rows[0].0], 30).unwrap();
    assert_eq!(d.local_playlist(a).unwrap().first_song.as_deref(), Some(r#"{"video_id":"y"}"#));
    assert!(!d.playlist_memberships().contains_key("x"));

    d.edit_local_playlist(a, Some("Renamed"), None, 40).unwrap();
    d.edit_local_playlist(a, None, Some("notes"), 41).unwrap();
    let p = d.local_playlist(a).unwrap();
    assert_eq!((p.title.as_str(), p.description.as_str()), ("Renamed", "notes"));
    assert!(d.edit_local_playlist(999, Some("x"), None, 42).is_err());

    d.delete_local_playlist(a).unwrap();
    assert!(d.local_playlist(a).is_none());
    assert!(d.local_playlist_tracks(a).is_empty(), "its rows go with it");
    // AUTOINCREMENT: a deleted playlist's number is never handed to the next one, not even
    // once the table is empty (a plain rowid would start again from 1).
    d.delete_local_playlist(b).unwrap();
    assert!(d.create_local_playlist("New", 50).unwrap() > b);
}

#[test]
fn local_playlist_track_reordering() {
    let d = db();
    let song = |v: &str| (v.to_string(), format!(r#"{{"video_id":"{v}"}}"#));
    let a = d.create_local_playlist("Mix", 10).unwrap();
    d.add_local_playlist_tracks(a, &[song("t1"), song("t2"), song("t3")], 20).unwrap();

    let rows = d.local_playlist_tracks(a);
    assert_eq!(rows.len(), 3);
    let id1 = rows[0].0;
    let _id2 = rows[1].0;
    let id3 = rows[2].0;
    assert_eq!(
        rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>(),
        vec![song("t1").1, song("t2").1, song("t3").1]
    );

    // Move the last one to the front.
    d.move_local_playlist_track(a, id3, Some(id1), 21).unwrap();
    let rows = d.local_playlist_tracks(a);
    assert_eq!(
        rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>(),
        vec![song("t3").1, song("t1").1, song("t2").1]
    );
    assert!(d.local_playlists()[0].first_song.as_deref().unwrap().contains("t3"));

    // Move the first one to the end.
    d.move_local_playlist_track(a, id3, None, 22).unwrap();
    let rows = d.local_playlist_tracks(a);
    assert_eq!(
        rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>(),
        vec![song("t1").1, song("t2").1, song("t3").1]
    );
}

#[test]
fn on_repeat_leaves_local_files_out_and_the_file_is_wal() {
    let path = std::env::temp_dir().join("limusic-plays-purge-test.sqlite");
    std::fs::remove_file(&path).ok();
    let d = Db::open(&path).unwrap();
    // Piggybacking on a file-backed test: `journal_mode` answers with a row, so setting it via
    // `pragma_update` would silently do nothing (and `:memory:` cannot be WAL at all, which is
    // why this can't live in its own in-memory test).
    let mode: String =
        d.0.lock().unwrap().query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
    assert_eq!(mode, "wal");
    d.record_listen("LOCAL:/music/a.mp3", "{\"local\":1}", 1_000, 0);
    d.record_listen("dQw4w9WgXcQ", "{\"yt\":1}", 1_000, 0);
    assert_eq!(d.top_plays(0, 20), vec![("{\"yt\":1}".to_string(), 1)]);
    assert_eq!(d.play_counts(0).len(), 2, "both count toward a playlist's sort");
    drop(d);
    std::fs::remove_file(&path).ok();
}

/// v1.0.0: Boidu switched off carries over as the first entry of the provider order, the
/// cache is purged once, and from then on clearing it spares hand-picked lyrics.
#[test]
fn opening_the_db_migrates_the_boidu_switch_and_pins_survive_clears() {
    let path = std::env::temp_dir().join("limusic-lyrics-providers-test.sqlite");
    std::fs::remove_file(&path).ok();
    {
        let d = Db::open(&path).unwrap();
        let conn = d.0.lock().unwrap();
        conn.execute_batch("PRAGMA user_version = 1").unwrap();
        conn.execute("INSERT INTO settings(key, value) VALUES('lyrics_boidu', 'false')", [])
            .unwrap();
        conn.execute("INSERT INTO lyrics_cache VALUES('old', '{\"source\":\"LRCLIB\"}', 1)", [])
            .unwrap();
    }
    let d = Db::open(&path).unwrap();
    assert_eq!(d.get_setting("lyrics_providers").as_deref(), Some("-boidu"));
    assert_eq!(d.get_setting("lyrics_boidu"), None);
    assert_eq!(d.get_lyrics("old", 2, 10), None, "purged once");

    d.put_lyrics("auto", Some("{\"source\":\"LRCLIB\"}"), 2);
    d.put_lyrics("picked", Some("{\"source\":\"Kugou\",\"pinned\":true}"), 2);
    d.put_lyrics("miss", None, 2);
    d.clear_lyrics_cache();
    assert_eq!(d.get_lyrics("auto", 2, 10), None);
    assert_eq!(d.get_lyrics("miss", 2, 10), None);
    assert!(d.get_lyrics("picked", 2, 10).is_some(), "a hand-picked source is not a cache");
    drop(d);
    std::fs::remove_file(&path).ok();
}

/// A mirrored lyric cached as "Limusic (Boidu)" reads Limusic, via Boidu, and keeps its pin.
#[test]
fn opening_the_db_moves_a_mirrored_source_to_via() {
    let path = std::env::temp_dir().join("limusic-lyrics-via-test.sqlite");
    std::fs::remove_file(&path).ok();
    {
        let d = Db::open(&path).unwrap();
        let conn = d.0.lock().unwrap();
        conn.execute_batch("PRAGMA user_version = 3").unwrap();
        conn.execute(
            "INSERT INTO lyrics_cache VALUES('m', '{\"source\":\"Limusic (Boidu)\",\"pinned\":true}', 1)",
            [],
        )
        .unwrap();
    }
    let d = Db::open(&path).unwrap();
    let row: serde_json::Value =
        serde_json::from_str(&d.get_lyrics("m", 2, 10).unwrap().unwrap()).unwrap();
    assert_eq!(row["source"], "Limusic");
    assert_eq!(row["via"], "Boidu");
    assert_eq!(row["pinned"], true);
    drop(d);
    std::fs::remove_file(&path).ok();
}

/// Time heard while syncing lyrics (a play far longer than its song) is cut to the song's length.
#[test]
fn opening_the_db_caps_listens_at_the_song_length() {
    let path = std::env::temp_dir().join("limusic-listen-cap-test.sqlite");
    std::fs::remove_file(&path).ok();
    {
        let d = Db::open(&path).unwrap();
        d.record_listen("a", r#"{"video_id":"a","duration":"3:05"}"#, 100, 1800);
        d.record_listen("a", r#"{"video_id":"a","duration":"3:05"}"#, 200, 90);
        d.record_listen("b", r#"{"video_id":"b"}"#, 150, 900);
        d.0.lock().unwrap().execute_batch("PRAGMA user_version = 4").unwrap();
    }
    let d = Db::open(&path).unwrap();
    let mut songs = d.listening(0, 1_000).songs;
    songs.sort_by_key(|s| s.3);
    assert_eq!((songs[0].1, songs[0].2), (2, 185 + 90), "capped at 3:05, short play kept");
    assert_eq!(songs[1].2, 900, "no length, left alone");
    drop(d);
    std::fs::remove_file(&path).ok();
}

/// A cache row with only the fields a test cares about; the rest are the boring defaults.
fn row(url: &str, expires_at: i64) -> CachedStream {
    CachedStream {
        url: url.to_owned(),
        itag: 251,
        expires_at,
        loudness_db: None,
        is_video: None,
        is_episode: None,
        ping_url: None,
        ping_client: None,
        watchtime_url: None,
        client: None,
        artists: None,
    }
}

#[test]
fn put_stream_drops_entries_that_have_already_expired() {
    let d = db();
    d.put_stream("stale", &row("https://x/1", 1_000), 900);
    d.put_stream("live", &row("https://x/2", 9_000), 900);
    assert!(d.get_stream("stale", 900).is_some(), "not expired yet at t=900");

    // t=2000: "stale" expired at 1_000, so writing anything now sweeps it.
    d.put_stream("fresh", &row("https://x/3", 8_000), 2_000);
    assert!(d.get_stream("stale", 2_000).is_none());
    assert!(d.get_stream("live", 2_000).is_some(), "unexpired rows survive the sweep");
    assert!(d.get_stream("fresh", 2_000).is_some(), "the row just written survives it");
}

/// A cache hit skips `/player`, so the music-video verdict has to survive the round trip or
/// the player view can't tell whether to load the video for a track played twice in a session.
#[test]
fn put_stream_round_trips_the_music_video_verdict() {
    let d = db();
    d.put_stream("mv", &CachedStream { is_video: Some(true), ..row("https://x/1", 9_000) }, 900);
    d.put_stream("song", &CachedStream { is_video: Some(false), ..row("https://x/2", 9_000) }, 900);
    d.put_stream("unknown", &row("https://x/3", 9_000), 900);
    assert_eq!(d.get_stream("mv", 900).unwrap().is_video, Some(true));
    assert_eq!(d.get_stream("song", 900).unwrap().is_video, Some(false));
    assert_eq!(d.get_stream("unknown", 900).unwrap().is_video, None);
}

/// The watch-history ping has to survive the cache the same way (issue #83): a hit skips
/// `/player`, and the gapless lookahead means a track's *first* play is often a cache hit.
#[test]
fn put_stream_round_trips_the_watch_history_ping() {
    let d = db();
    d.put_stream(
        "pinged",
        &CachedStream {
            ping_url: Some("https://s.youtube.com/api/stats/playback?docid=x".to_owned()),
            ping_client: Some("ANDROID_VR_1_65_10".to_owned()),
            watchtime_url: Some("https://s.youtube.com/api/stats/watchtime?docid=x".to_owned()),
            ..row("https://x/1", 9_000)
        },
        900,
    );
    d.put_stream("unpinged", &row("https://x/2", 9_000), 900);

    let hit = d.get_stream("pinged", 900).unwrap();
    assert_eq!(hit.ping_url.as_deref(), Some("https://s.youtube.com/api/stats/playback?docid=x"));
    assert_eq!(hit.ping_client.as_deref(), Some("ANDROID_VR_1_65_10"));
    assert!(hit.watchtime_url.is_some());

    let none = d.get_stream("unpinged", 900).unwrap();
    assert!(none.ping_url.is_none() && none.ping_client.is_none());

    // #764: a sent ping is spent, the stream stays cached.
    d.forget_stream_ping("pinged");
    let spent = d.get_stream("pinged", 900).unwrap();
    assert_eq!(spent.url, "https://x/1");
    assert!(spent.ping_url.is_none() && spent.ping_client.is_none());
    assert!(spent.watchtime_url.is_none());
}

/// A replay rebuilds its headers from the recorded client, so it has to survive the cache.
/// No test for a pre-column row reading as `None`: the migration wipes those.
#[test]
fn a_cached_stream_round_trips_its_client() {
    let d = db();
    d.put_stream(
        "v",
        &CachedStream { client: Some("VISIONOS".into()), ..row("https://x/1", 9_000) },
        900,
    );
    assert_eq!(d.get_stream("v", 900).unwrap().client.as_deref(), Some("VISIONOS"));
}

#[test]
fn pending_history_stays_with_its_account() {
    let d = db();
    d.push_pending_history("me", "old", 10);
    d.push_pending_history("me", "a", 100);
    d.push_pending_history("me", "b", 101);
    d.push_pending_history("other", "c", 102);
    let (first, video) = d.next_pending_history("me", 50).unwrap();
    assert_eq!(video, "a", "expired dropped, oldest first");
    d.retry_pending_history(first);
    let (second, video) = d.next_pending_history("me", 50).unwrap();
    assert_eq!(video, "b", "a failing one steps back");
    d.remove_pending_history(second);
    d.remove_pending_history(first);
    assert_eq!(d.next_pending_history("me", 50), None, "never another account's");
    assert_eq!(d.next_pending_history("other", 50).unwrap().1, "c");
    d.clear_pending_history();
    assert_eq!(d.next_pending_history("other", 50), None);
}

/// A play's row grows with the time heard, and clearing the history takes the songs too.
#[test]
fn a_listen_grows_and_clears() {
    let d = db();
    let row = d.record_listen("a", "{\"a\":1}", 1_000, 30).unwrap();
    d.set_listen_secs(row, 200);
    let l = d.listening(0, 2_000);
    assert_eq!(l.songs, vec![("{\"a\":1}".to_string(), 1, 200, 1_000)]);
    assert_eq!(l.first_at, Some(1_000));
    d.clear_listens();
    let l = d.listening(0, 2_000);
    assert!(l.songs.is_empty() && l.first_at.is_none() && l.day_numbers.is_empty());
}

/// The window, the one before it, first plays and the local-day buckets, against a fixed clock.
#[test]
fn listening_splits_the_window_from_the_one_before() {
    let d = db();
    let day = 86_400;
    let t0 = 1_760_000_000; // any instant; the buckets are local days around it
    d.record_listen("old", "{}", t0 - 2 * day + 5, 100); // the previous window only
    d.record_listen("a", "{}", t0 - day, 60); // also in the previous window, at its edge
    d.record_listen("a", "{}", t0 + 10, 40);
    d.record_listen("b", "{}", t0 + day, 50);
    let l = d.listening(t0, t0 + 2 * day);
    assert_eq!(l.songs.len(), 2);
    assert_eq!(l.prev_secs, 160, "the two days before `since`");
    let firsts: Vec<i64> = l.songs.iter().map(|s| s.3).collect();
    assert!(firsts.contains(&(t0 - day)), "\"a\" carries its first play, before the window");
    assert_eq!(l.days.iter().map(|(_, s)| s).sum::<i64>(), 90);
    assert_eq!(l.hours.iter().map(|(_, _, s)| s).sum::<i64>(), 90);
    assert_eq!(l.day_numbers.len(), 4, "the whole history, not the window");
    assert_eq!(l.today, *l.day_numbers.last().unwrap() + 1);
}

/// The night (22 to 5) takes in both sides of midnight and stops short of five o'clock.
#[test]
fn hour_songs_go_round_midnight() {
    let d = db();
    // Local wall-clock times as instants, whatever zone the test runs in.
    let at = |local: &str| -> i64 {
        d.0.lock()
            .unwrap()
            .query_row("SELECT CAST(strftime('%s', ?1, 'utc') AS INTEGER)", [local], |r| r.get(0))
            .unwrap()
    };
    d.record_listen("late", "L", at("2026-03-01 23:30:00"), 60);
    d.record_listen("late", "L", at("2026-03-02 01:10:00"), 30);
    d.record_listen("dawn", "D", at("2026-03-02 05:00:00"), 60);
    d.record_listen("noon", "N", at("2026-03-02 12:00:00"), 60);
    assert_eq!(d.hour_songs(0, i64::MAX, 22, 5), vec![("L".to_string(), 2, 90)]);
    assert_eq!(d.hour_songs(0, i64::MAX, 5, 12), vec![("D".to_string(), 1, 60)]);
}

/// One song's plays fold into local days; another song and the window's end stay out.
#[test]
fn song_days_count_one_song_per_local_day() {
    let d = db();
    let at = |local: &str| -> i64 {
        d.0.lock()
            .unwrap()
            .query_row("SELECT CAST(strftime('%s', ?1, 'utc') AS INTEGER)", [local], |r| r.get(0))
            .unwrap()
    };
    d.record_listen("a", "A", at("2026-03-01 00:10:00"), 60);
    d.record_listen("a", "A", at("2026-03-01 23:50:00"), 60);
    d.record_listen("a", "A", at("2026-03-03 12:00:00"), 60);
    d.record_listen("b", "B", at("2026-03-01 12:00:00"), 60);
    d.record_listen("a", "A", at("2026-03-04 12:00:00"), 60);
    assert_eq!(
        d.song_days("a", 0, at("2026-03-04 00:00:00")),
        vec![("2026-03-01".to_string(), 2), ("2026-03-03".to_string(), 1)]
    );
}

/// On Repeat's old `plays` table moves into `listens`, length standing in for time heard.
#[test]
fn opening_the_db_moves_plays_into_listens() {
    let dir = qtest_dir("plays-to-listens");
    let path = dir.join("limusic.sqlite");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(SCHEMA_V0_8_1).unwrap();
        for (id, at, json) in [
            ("a", 100, r#"{"video_id":"a","title":"A","artists":"X","duration":"3:05"}"#),
            ("a", 200, r#"{"video_id":"a","title":"A2","artists":"X","duration":"3:05"}"#),
            ("b", 150, r#"{"video_id":"b","title":"B","artists":"Y"}"#),
        ] {
            conn.execute(
                "INSERT INTO plays(video_id, played_at, song_json) VALUES(?1, ?2, ?3)",
                rusqlite::params![id, at, json],
            )
            .unwrap();
        }
    }
    let d = Db::open(&path).unwrap();
    let mut songs = d.listening(0, 1_000).songs;
    songs.sort_by_key(|s| s.2);
    assert_eq!(songs.len(), 2);
    assert_eq!((songs[0].1, songs[0].2), (1, 0), "no length, no time");
    assert_eq!((songs[1].1, songs[1].2), (2, 370), "3:05 twice");
    assert!(songs[1].0.contains("A2"), "the latest metadata wins");
    let gone: bool =
        d.0.lock()
            .unwrap()
            .query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'plays')", [], |r| {
                r.get(0)
            })
            .unwrap();
    assert!(!gone, "the old table is dropped");
    drop(d);
    assert_eq!(Db::open(&path).unwrap().listening(0, 1_000).songs.len(), 2, "runs once");
    std::fs::remove_dir_all(&dir).ok();
}

/// The key follows the Google account, not the jar: the `__Secure-3PAPISID` alias resolves to
/// the same one, and a jar with no SAPISID is not an account at all.
#[test]
fn account_key_needs_a_sapisid() {
    assert_eq!(account_key("SID=abc; PREF=xyz"), None);
    let sapisid = account_key("SAPISID=secret123; SID=abc").unwrap();
    let secure = account_key("__Secure-3PAPISID=secret123; SID=abc").unwrap();
    assert_eq!(sapisid, secure, "the alias resolves to the same key");
    assert_ne!(sapisid, account_key("SAPISID=other").unwrap());
}

/// A re-login refreshes an account's row without resetting its place in the list, and a
/// cookie from a different Google account lands in its own row keyed on its SAPISID.
#[test]
fn accounts_round_trip_refresh_and_remove() {
    let d = db();
    let a = StoredAccount {
        id: account_key("SAPISID=aaa").unwrap(),
        session_cookie: "SAPISID=aaa".into(),
        data_sync_id: Some("channel-a".into()),
        selected_identity_json: Some(r#"{"data_sync_id":"channel-a"}"#.into()),
        account_json: Some(r#"{"name":"A"}"#.into()),
        visitor_data: Some("vd-a".into()),
        added_at: 100,
    };
    d.upsert_account(&a).unwrap();
    assert_ne!(a.id, account_key("SAPISID=bbb").unwrap(), "keys follow the Google account");

    d.upsert_account(&StoredAccount {
        id: account_key("SAPISID=bbb").unwrap(),
        session_cookie: "SAPISID=bbb".into(),
        data_sync_id: Some("channel-b".into()),
        selected_identity_json: Some(r#"{"data_sync_id":"channel-b"}"#.into()),
        account_json: Some(r#"{"name":"B"}"#.into()),
        visitor_data: None,
        added_at: 200,
    })
    .unwrap();
    assert_eq!(d.list_accounts().len(), 2);

    // Same Google account re-login: refreshes the row, keeps its original `added_at`.
    d.upsert_account(&StoredAccount {
        id: a.id.clone(),
        session_cookie: "SAPISID=aaa; __Secure-3PSID=new".into(),
        data_sync_id: Some("channel-a".into()),
        selected_identity_json: Some(r#"{"data_sync_id":"channel-a"}"#.into()),
        account_json: Some(r#"{"name":"A renamed"}"#.into()),
        visitor_data: Some("vd-a2".into()),
        added_at: 999,
    })
    .unwrap();
    let accounts = d.list_accounts();
    assert_eq!(accounts.len(), 2);
    let refreshed = accounts.iter().find(|acc| acc.id == a.id).unwrap();
    assert_eq!(refreshed.session_cookie, "SAPISID=aaa; __Secure-3PSID=new");
    assert_eq!(refreshed.account_json.as_deref(), Some(r#"{"name":"A renamed"}"#));
    assert_eq!(refreshed.added_at, 100, "re-login must not reorder the list");
    assert_eq!(d.get_account(&a.id).unwrap().visitor_data.as_deref(), Some("vd-a2"));

    // Rotation writes the jar back without disturbing the identity fields.
    d.update_account_cookie(&a.id, "SAPISID=aaa; __Secure-3PSIDTS=rotated");
    let rotated = d.get_account(&a.id).unwrap();
    assert_eq!(rotated.session_cookie, "SAPISID=aaa; __Secure-3PSIDTS=rotated");
    assert_eq!(rotated.account_json.as_deref(), Some(r#"{"name":"A renamed"}"#));

    d.remove_account(&a.id);
    assert!(d.get_account(&a.id).is_none());
    assert_eq!(d.list_accounts().len(), 1);
}

/// #801: signing back into an expired account mints a new SAPISID, so a new id. The dead row
/// with the same email goes, the new one takes its place in the list, other accounts stay.
#[test]
fn a_fresh_sign_in_replaces_the_same_accounts_dead_row() {
    let d = db();
    let row = |sapisid: &str, json: &str, added_at| StoredAccount {
        id: account_key(&format!("SAPISID={sapisid}")).unwrap(),
        session_cookie: format!("SAPISID={sapisid}"),
        data_sync_id: None,
        selected_identity_json: None,
        account_json: Some(json.into()),
        visitor_data: None,
        added_at,
    };
    d.upsert_account(&row("old", r#"{"name":"A","email":"a@x.com"}"#, 100)).unwrap();
    d.upsert_account(&row("b", r#"{"name":"B","email":"b@x.com"}"#, 200)).unwrap();
    d.upsert_account(&row("noemail", r#"{"name":"C"}"#, 300)).unwrap();
    let fresh = row("new", r#"{"name":"A","email":"A@x.com"}"#, 900);
    d.upsert_account(&fresh).unwrap();

    let accounts = d.list_accounts();
    let ids: Vec<_> = accounts.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            fresh.id.as_str(),
            &account_key("SAPISID=b").unwrap(),
            &account_key("SAPISID=noemail").unwrap()
        ]
    );
    assert_eq!(accounts[0].added_at, 100, "keeps the replaced row's place");
    // A row that says nothing about its Google account is never folded into another.
    d.upsert_account(&row("noemail2", r#"{"name":"C"}"#, 400)).unwrap();
    assert_eq!(d.list_accounts().len(), 4);
}

/// #1062: YouTube sent no email, so the dead row is found by the Google account's id. A brand
/// channel's id is no proof: another Google account can manage the same one.
#[test]
fn a_fresh_sign_in_without_an_email_replaces_the_dead_row_too() {
    let d = db();
    let row = |sapisid: &str, channel: &str, google_id: Option<&str>, added_at| StoredAccount {
        id: account_key(&format!("SAPISID={sapisid}")).unwrap(),
        session_cookie: format!("SAPISID={sapisid}"),
        data_sync_id: Some(channel.into()),
        selected_identity_json: Some(
            serde_json::json!({ "data_sync_id": channel, "google_id": google_id }).to_string(),
        ),
        account_json: Some(r#"{"name":"A","handle":"@a","email":null}"#.into()),
        visitor_data: None,
        added_at,
    };
    let ids = || d.list_accounts().into_iter().map(|a| a.session_cookie).collect::<Vec<_>>();
    // Saved by a version that kept no Google id.
    d.upsert_account(&row("old", "user-1", None, 100)).unwrap();
    d.upsert_account(&row("friend", "brand", Some("user-2"), 200)).unwrap();
    d.upsert_account(&row("new", "user-1", None, 300)).unwrap();
    assert_eq!(ids().len(), 3, "nothing proves it yet");

    // The keep-alive names the account behind the live session.
    d.set_setting("selected_identity_json", r#"{"data_sync_id":"user-1","name":"A"}"#);
    d.set_google_id("user-1");
    let named = d.get_setting("selected_identity_json");
    assert!(named.as_deref().unwrap().contains(r#""google_id":"user-1""#));
    let mut live = row("new", "user-1", None, 900);
    live.selected_identity_json = named;
    d.upsert_account(&live).unwrap();
    assert_eq!(ids(), ["SAPISID=new", "SAPISID=friend"], "the dead row's place is kept");

    // The same account signed in on a brand channel the friend manages as well.
    d.upsert_account(&row("newer", "brand", Some("user-1"), 950)).unwrap();
    assert_eq!(ids(), ["SAPISID=newer", "SAPISID=friend"]);
}

/// Switching to a saved account flips the `active_account` pointer in the same transaction as
/// the restored projections, so a crash between them can't leave the pointer disagreeing with
/// the projections a restart will actually use.
#[test]
fn restore_account_moves_the_active_pointer_with_the_projections() {
    let d = db();
    let account = StoredAccount {
        id: account_key("SAPISID=bbb").unwrap(),
        session_cookie: "SAPISID=bbb".into(),
        data_sync_id: Some("channel-b".into()),
        selected_identity_json: Some(r#"{"data_sync_id":"channel-b"}"#.into()),
        account_json: Some(r#"{"name":"B"}"#.into()),
        visitor_data: Some("vd-b".into()),
        added_at: 200,
    };
    d.upsert_account(&account).unwrap();
    d.set_setting("active_account", &account_key("SAPISID=aaa").unwrap());

    d.restore_account(&account).unwrap();
    assert_eq!(
        d.get_setting("active_account").as_deref(),
        Some(account.id.as_str()),
        "the pointer flips alongside the restored projections"
    );
    assert_eq!(d.get_setting("session_cookie").as_deref(), Some("SAPISID=bbb"));
    assert_eq!(d.get_setting("data_sync_id").as_deref(), Some("channel-b"));
    assert_eq!(
        d.get_setting("selected_identity_json").as_deref(),
        Some(r#"{"data_sync_id":"channel-b"}"#)
    );
    assert_eq!(d.get_setting("account_json").as_deref(), Some(r#"{"name":"B"}"#));
    assert_eq!(d.get_setting("visitor_data").as_deref(), Some("vd-b"));
    assert_eq!(d.get_setting("account_selection_pending"), None);
}

/// Rows filed under a key the current `account_key` no longer computes (the pre-release SHA-1
/// scheme) are folded onto their canonical id on open, and a duplicate of an account that is
/// already there is merged away rather than left to show up twice in the menu.
#[test]
fn opening_the_db_rekeys_and_dedupes_accounts() {
    let path = std::env::temp_dir().join("limusic-accounts-rekey-test.sqlite");
    std::fs::remove_file(&path).ok();
    let canonical = account_key("SAPISID=aaa").unwrap();
    {
        let d = Db::open(&path).unwrap();
        let conn = d.0.lock().unwrap();
        // Two accounts under stale ids; only one of them also has a canonical row.
        for (id, cookie, added_at) in [
            ("ga-staleaaa", "SAPISID=aaa", 100),
            (canonical.as_str(), "SAPISID=aaa", 500),
            ("ga-stalebbb", "SAPISID=bbb", 200),
        ] {
            conn.execute(
                "INSERT INTO accounts(id, session_cookie, data_sync_id, \
                     selected_identity_json, account_json, visitor_data, added_at) \
                 VALUES(?1, ?2, NULL, NULL, NULL, NULL, ?3)",
                rusqlite::params![id, cookie, added_at],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO settings(key, value) VALUES('active_account', 'ga-stalebbb')",
            [],
        )
        .unwrap();
    }
    {
        let d = Db::open(&path).unwrap();
        let accounts = d.list_accounts();
        assert_eq!(accounts.len(), 2, "the duplicate of SAPISID=aaa is merged away");
        let a = d.get_account(&canonical).unwrap();
        assert_eq!(a.added_at, 100, "the surviving row keeps the earlier place in the list");
        let b = account_key("SAPISID=bbb").unwrap();
        assert!(d.get_account(&b).is_some(), "a stale id with no canonical row is moved");
        assert_eq!(
            d.get_setting("active_account").as_deref(),
            Some(b.as_str()),
            "the active pointer follows the move"
        );
    }
    std::fs::remove_file(&path).ok();
}

/// Databases written before multi-account migrate their single session into `accounts` once.
#[test]
fn opening_the_db_migrates_the_legacy_session() {
    let path = std::env::temp_dir().join("limusic-accounts-migration-test.sqlite");
    std::fs::remove_file(&path).ok();
    {
        let d = Db::open(&path).unwrap();
        d.set_setting("session_cookie", "SAPISID=legacy");
        d.set_setting("data_sync_id", "channel-x");
        d.set_setting("account_json", r#"{"name":"Legacy"}"#);
        d.set_setting("visitor_data", "vd-x");
    }
    {
        let d = Db::open(&path).unwrap();
        let accounts = d.list_accounts();
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].session_cookie, "SAPISID=legacy");
        assert_eq!(accounts[0].data_sync_id.as_deref(), Some("channel-x"));
        assert_eq!(
            d.get_setting("active_account").as_deref(),
            Some(accounts[0].id.as_str()),
            "the migrated session is the active account"
        );
    }
    std::fs::remove_file(&path).ok();
}

/// A fresh directory per test: these run in parallel and each one moves files around.
fn qtest_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("limusic-qtest-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn open_or_quarantine_moves_a_corrupt_file_aside() {
    let dir = qtest_dir("corrupt");
    let path = dir.join("limusic.sqlite");
    std::fs::write(&path, b"this is not a sqlite file").unwrap();
    {
        let (d, aside) = Db::open_or_quarantine(&path).unwrap();
        let aside = aside.expect("a corrupt file is moved aside");
        assert_eq!(std::fs::read(&aside).unwrap(), b"this is not a sqlite file");
        d.set_setting("k", "v");
    }
    let d = Db::open(&path).unwrap();
    assert_eq!(d.get_setting("k").as_deref(), Some("v"), "the fresh file is a working db");
    drop(d);
    std::fs::remove_dir_all(&dir).ok();
}

/// The recovery path must never fire on a healthy database: it would hand the user an empty
/// library for nothing.
#[test]
fn open_or_quarantine_leaves_a_healthy_file_alone() {
    let dir = qtest_dir("healthy");
    let path = dir.join("limusic.sqlite");
    Db::open(&path).unwrap().set_setting("k", "v");
    let (d, aside) = Db::open_or_quarantine(&path).unwrap();
    assert_eq!(aside, None);
    assert_eq!(d.get_setting("k").as_deref(), Some("v"));
    let moved = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().contains("corrupt"));
    assert!(!moved, "nothing was moved aside");
    drop(d);
    std::fs::remove_dir_all(&dir).ok();
}

/// Moving a healthy library aside because it could not be *opened* (locked, permissions) would
/// cost the user everything for nothing. A directory at the path is a portable stand-in for
/// "cannot open, but not corrupt".
#[test]
fn open_or_quarantine_leaves_an_unopenable_path_alone() {
    let dir = qtest_dir("unopenable");
    let path = dir.join("limusic.sqlite");
    std::fs::create_dir(&path).unwrap();
    assert!(Db::open_or_quarantine(&path).is_err());
    assert!(path.is_dir(), "nothing was moved aside");
    std::fs::remove_dir_all(&dir).ok();
}

/// SQLite deletes stray -wal/-shm files itself while failing to open a corrupt main file, so
/// they are usually gone before the rename loop runs; the loop is a backstop for any it
/// leaves. Either way, the outcome that matters is that the fresh file does not inherit them.
#[test]
fn open_or_quarantine_drops_the_stale_wal_sidecars() {
    let dir = qtest_dir("sidecars");
    let path = dir.join("limusic.sqlite");
    std::fs::write(&path, b"this is not a sqlite file").unwrap();
    std::fs::write(dir.join("limusic.sqlite-wal"), b"stale wal").unwrap();
    std::fs::write(dir.join("limusic.sqlite-shm"), b"stale shm").unwrap();
    let (d, aside) = Db::open_or_quarantine(&path).unwrap();
    assert!(aside.is_some_and(|a| a.exists()), "the corrupt file is moved aside");
    for suffix in ["-wal", "-shm"] {
        let now = std::fs::read(dir.join(format!("limusic.sqlite{suffix}"))).unwrap_or_default();
        assert!(!now.starts_with(b"stale"), "the fresh db inherited the old {suffix}");
    }
    drop(d);
    std::fs::remove_dir_all(&dir).ok();
}

// --- upgrading a database an older release wrote ------------------------------------------
//
// Every other file-backed test here starts from `Db::open`, which means from the *current*
// schema, so none of them ever runs the ALTERs and one-shot migrations in `open` against a
// file that actually needs them. These do. Each constant is the `execute_batch` SQL one shipped
// release ran, copied verbatim from `git show <tag>:src-tauri/src/library/db/`. They are pinned as
// literals on purpose: a schema generated from the current code would drift along with it and
// stop being a record of what users' files really look like, which is the only thing that
// makes the test worth having. Never edit one to make a test pass; add a new tag instead.
//
// Why these three:
// - v0.4.11: `stream_url_cache` is five columns, `local_tracks` has no `album_artist`, no
//   `accounts`. Every ALTER in `open` has work to do and both cache wipes fire. The long tail:
//   .deb, .rpm and AUR installs never self-update, so some users really are on it.
// - v0.5.12: has `is_video` and the ping columns but still no `accounts`, so it isolates the
//   legacy single-session migration from most of the column work.
// - v0.8.1: the predecessor of 0.8.2, which is where most self-updating installs sit. It lacks
//   only `client`, so the one thing opening it does is the `client` wipe. The common path.

const SCHEMA_V0_4_11: &str = r#"
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS stream_url_cache (
                video_id    TEXT PRIMARY KEY,
                url         TEXT NOT NULL,
                itag        INTEGER NOT NULL,
                expires_at  INTEGER NOT NULL,
                loudness_db REAL
            );
            CREATE TABLE IF NOT EXISTS lyrics_cache (
                video_id   TEXT PRIMARY KEY,
                lyrics     TEXT,
                fetched_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS plays (
                id        INTEGER PRIMARY KEY,
                video_id  TEXT NOT NULL,
                played_at INTEGER NOT NULL,
                song_json TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS plays_played_at ON plays(played_at);
            CREATE TABLE IF NOT EXISTS local_tracks (
                path          TEXT PRIMARY KEY,
                title         TEXT NOT NULL,
                artist        TEXT NOT NULL,
                album         TEXT NOT NULL,
                album_key     TEXT NOT NULL,
                track_no      INTEGER NOT NULL,
                duration_secs INTEGER NOT NULL,
                cover         TEXT,
                mtime         INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS local_tracks_album ON local_tracks(album_key);
            CREATE TABLE IF NOT EXISTS playlist_track (
                playlist_id TEXT NOT NULL,
                video_id    TEXT NOT NULL,
                PRIMARY KEY (playlist_id, video_id)
            ) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS playlist_track_video ON playlist_track(video_id);
        "#;

const SCHEMA_V0_5_12: &str = r#"
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS stream_url_cache (
                video_id    TEXT PRIMARY KEY,
                url         TEXT NOT NULL,
                itag        INTEGER NOT NULL,
                expires_at  INTEGER NOT NULL,
                loudness_db REAL,
                is_video    INTEGER,
                ping_url    TEXT,
                ping_client TEXT
            );
            CREATE TABLE IF NOT EXISTS lyrics_cache (
                video_id   TEXT PRIMARY KEY,
                lyrics     TEXT,
                fetched_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS plays (
                id        INTEGER PRIMARY KEY,
                video_id  TEXT NOT NULL,
                played_at INTEGER NOT NULL,
                song_json TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS plays_played_at ON plays(played_at);
            CREATE TABLE IF NOT EXISTS local_tracks (
                path          TEXT PRIMARY KEY,
                title         TEXT NOT NULL,
                artist        TEXT NOT NULL,
                album         TEXT NOT NULL,
                album_key     TEXT NOT NULL,
                album_artist  TEXT,
                track_no      INTEGER NOT NULL,
                duration_secs INTEGER NOT NULL,
                cover         TEXT,
                mtime         INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS local_tracks_album ON local_tracks(album_key);
            CREATE TABLE IF NOT EXISTS playlist_track (
                playlist_id TEXT NOT NULL,
                video_id    TEXT NOT NULL,
                PRIMARY KEY (playlist_id, video_id)
            ) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS playlist_track_video ON playlist_track(video_id);
        "#;

const SCHEMA_V0_8_1: &str = r#"
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS stream_url_cache (
                video_id    TEXT PRIMARY KEY,
                url         TEXT NOT NULL,
                itag        INTEGER NOT NULL,
                expires_at  INTEGER NOT NULL,
                loudness_db REAL,
                is_video    INTEGER,
                ping_url    TEXT,
                ping_client TEXT
            );
            CREATE TABLE IF NOT EXISTS lyrics_cache (
                video_id   TEXT PRIMARY KEY,
                lyrics     TEXT,
                fetched_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS plays (
                id        INTEGER PRIMARY KEY,
                video_id  TEXT NOT NULL,
                played_at INTEGER NOT NULL,
                song_json TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS plays_played_at ON plays(played_at);
            CREATE TABLE IF NOT EXISTS local_tracks (
                path          TEXT PRIMARY KEY,
                title         TEXT NOT NULL,
                artist        TEXT NOT NULL,
                album         TEXT NOT NULL,
                album_key     TEXT NOT NULL,
                album_artist  TEXT,
                track_no      INTEGER NOT NULL,
                duration_secs INTEGER NOT NULL,
                cover         TEXT,
                mtime         INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS local_tracks_album ON local_tracks(album_key);
            CREATE TABLE IF NOT EXISTS playlist_track (
                playlist_id TEXT NOT NULL,
                video_id    TEXT NOT NULL,
                PRIMARY KEY (playlist_id, video_id)
            ) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS playlist_track_video ON playlist_track(video_id);
            CREATE TABLE IF NOT EXISTS accounts (
                id                     TEXT PRIMARY KEY,
                session_cookie         TEXT NOT NULL,
                data_sync_id           TEXT,
                selected_identity_json TEXT,
                account_json           TEXT,
                visitor_data           TEXT,
                added_at               INTEGER NOT NULL
            );
        "#;

const LEGACY_COOKIE: &str = "SAPISID=legacy-sapisid; SID=legacy-sid";

/// Builds a database file the way the release behind `schema` left it, then runs everything a
/// user upgrading from it would need to be true, through `Db` itself.
///
/// The old file is written with raw rusqlite, never `Db`, which would migrate it before the
/// test got a look. The seeded rows use only columns the oldest schema has, so the same seed
/// fits all three. `migrated_account` says whether that release had already moved the sign-in
/// into `accounts` (0.8.x did, on its own first launch); either way the legacy `settings` rows
/// are there, because every release keeps them as projections of the active account.
fn assert_upgrades_cleanly(tag: &str, schema: &str, migrated_account: bool) {
    let dir = qtest_dir(&format!("upgrade-{tag}"));
    let path = dir.join("limusic.sqlite");
    let now = now_secs();
    let later = now + 6 * 3600;
    let id = account_key(LEGACY_COOKIE).unwrap();
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(schema).unwrap();
        for (key, value) in [
            ("volume", "0.42"),
            ("session_cookie", LEGACY_COOKIE),
            ("data_sync_id", "channel-legacy"),
            ("selected_identity_json", r#"{"data_sync_id":"channel-legacy"}"#),
            ("account_json", r#"{"name":"Legacy"}"#),
            ("visitor_data", "vd-legacy"),
        ] {
            conn.execute("INSERT INTO settings(key, value) VALUES(?1, ?2)", [key, value]).unwrap();
        }
        if migrated_account {
            conn.execute(
                "INSERT INTO accounts(id, session_cookie, data_sync_id, \
                     selected_identity_json, account_json, visitor_data, added_at) \
                     VALUES(?1, ?2, 'channel-legacy', '{\"data_sync_id\":\"channel-legacy\"}', \
                 '{\"name\":\"Legacy\"}', 'vd-legacy', 100)",
                [&id, LEGACY_COOKIE],
            )
            .unwrap();
            conn.execute("INSERT INTO settings(key, value) VALUES('active_account', ?1)", [&id])
                .unwrap();
        }
        // Unexpired, so if it disappears it was the migration's wipe and not the expiry sweep.
        conn.execute(
            "INSERT INTO stream_url_cache(video_id, url, itag, expires_at, loudness_db) \
             VALUES('old-row', 'https://x/old', 251, ?1, -3.5)",
            [later],
        )
        .unwrap();
        for (video_id, song_json) in
            [("dQw4w9WgXcQ", r#"{"yt":1}"#), ("LOCAL:/music/a.mp3", r#"{"local":1}"#)]
        {
            conn.execute(
                "INSERT INTO plays(video_id, played_at, song_json) VALUES(?1, 1000, ?2)",
                [video_id, song_json],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO local_tracks(path, title, artist, album, album_key, track_no, \
                 duration_secs, cover, mtime) \
             VALUES('/music/a.mp3', 'A', 'Artist', 'Album', 'artist--album', 1, 200, NULL, 5)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO playlist_track(playlist_id, video_id) VALUES('VL1', 'dQw4w9WgXcQ')",
            [],
        )
        .unwrap();
    }

    // Checkpoints 1 and 6 in one call: `open_or_quarantine` tries `Db::open` first and returns
    // `None` only when that succeeded, so this is both "it opens" and "an old file is not
    // mistaken for a damaged one and moved aside, taking the library with it".
    let (d, aside) = Db::open_or_quarantine(&path).unwrap();
    assert_eq!(aside, None, "{tag}: an old but healthy database was quarantined");

    // Checkpoint 2, through the real accessors rather than `PRAGMA table_info`: `put_stream`
    // and `get_stream` name every column the current code reads and writes, and both swallow
    // errors, so a column the migration failed to add shows up here as a row that never
    // comes back.
    let fresh = CachedStream {
        url: "https://x/fresh".into(),
        itag: 251,
        expires_at: later,
        loudness_db: Some(-2.0),
        is_video: Some(true),
        is_episode: Some(true),
        ping_url: Some("https://s.youtube.com/api/stats/playback".into()),
        ping_client: Some("WEB_REMIX".into()),
        watchtime_url: Some("https://s.youtube.com/api/stats/watchtime".into()),
        client: Some("VISIONOS".into()),
        artists: Some("Oricade".into()),
    };
    d.put_stream("fresh", &fresh, now);
    let got = d.get_stream("fresh", now).unwrap_or_else(|| {
        panic!("{tag}: the current cache query does not work on the upgraded file")
    });
    assert_eq!(
        (got.url.as_str(), got.loudness_db, got.is_video, got.client.as_deref()),
        ("https://x/fresh", Some(-2.0), Some(true), Some("VISIONOS")),
        "{tag}"
    );
    assert_eq!(got.ping_client.as_deref(), Some("WEB_REMIX"), "{tag}");
    assert_eq!(got.artists.as_deref(), Some("Oricade"), "{tag}: #779");
    assert!(got.watchtime_url.is_some(), "{tag}");
    assert_eq!(got.is_episode, Some(true), "{tag}");
    // Every one of these releases predates `client`, so the pre-column row has to be gone:
    // its headers cannot be rebuilt. Checked after the round trip above, which is what
    // proves `None` here means "deleted" and not "the query failed".
    assert!(d.get_stream("old-row", now).is_none(), "{tag}: the stale cache row survived");

    // Checkpoint 3: the user's history and library come through untouched. On Repeat still
    // leaves out the local play, which moved into `listens` with the rest.
    assert_eq!(d.get_setting("volume").as_deref(), Some("0.42"), "{tag}");
    assert_eq!(d.top_plays(0, 20), vec![(r#"{"yt":1}"#.to_string(), 1)], "{tag}");
    let tracks = d.local_tracks(None);
    assert_eq!(tracks.len(), 1, "{tag}");
    assert_eq!((tracks[0].path.as_str(), tracks[0].title.as_str()), ("/music/a.mp3", "A"));
    assert_eq!(tracks[0].album_artist, None, "{tag}: a new column reads as unknown");
    assert_eq!(d.playlist_memberships()["dQw4w9WgXcQ"], vec!["VL1"], "{tag}");
    // The playlists-on-this-device tables are new in 1.0.0, so every older file must get them.
    let mine = d.create_local_playlist("Mine", now).unwrap();
    assert_eq!(
        d.add_local_playlist_tracks(mine, &[("v".into(), "{}".into())], now).unwrap(),
        [true]
    );

    // Checkpoint 4: still signed in. One account, keyed the way this build computes it,
    // carrying the identity the old release stored, and pointed at as the active one.
    let accounts = d.list_accounts();
    assert_eq!(accounts.len(), 1, "{tag}: expected exactly the one signed-in account");
    let a = &accounts[0];
    assert_eq!(a.id, id, "{tag}");
    assert_eq!(a.session_cookie, LEGACY_COOKIE, "{tag}");
    assert_eq!(a.data_sync_id.as_deref(), Some("channel-legacy"), "{tag}");
    assert_eq!(
        a.selected_identity_json.as_deref(),
        Some(r#"{"data_sync_id":"channel-legacy"}"#),
        "{tag}"
    );
    assert_eq!(a.account_json.as_deref(), Some(r#"{"name":"Legacy"}"#), "{tag}");
    assert_eq!(a.visitor_data.as_deref(), Some("vd-legacy"), "{tag}");
    if migrated_account {
        assert_eq!(a.added_at, 100, "{tag}: an existing account row was rewritten");
    }
    assert_eq!(d.get_setting("active_account").as_deref(), Some(id.as_str()), "{tag}");
    assert_eq!(d.get_setting("session_cookie").as_deref(), Some(LEGACY_COOKIE), "{tag}");
    drop(d);

    // Checkpoint 5: the wipes are one-shot. They key off an ALTER succeeding, so if one ever
    // reported success on a file that already had the column, every launch would empty the
    // cache and nothing else would notice. The row written above has to outlive a relaunch.
    let d = Db::open(&path).unwrap();
    assert!(d.get_stream("fresh", now).is_some(), "{tag}: the cache was wiped again");
    assert_eq!(d.list_accounts().len(), 1, "{tag}: a relaunch duplicated the account");
    drop(d);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_v0_4_11_database_upgrades_cleanly() {
    assert_upgrades_cleanly("v0.4.11", SCHEMA_V0_4_11, false);
}

#[test]
fn a_v0_5_12_database_upgrades_cleanly() {
    assert_upgrades_cleanly("v0.5.12", SCHEMA_V0_5_12, false);
}

#[test]
fn a_v0_8_1_database_upgrades_cleanly() {
    assert_upgrades_cleanly("v0.8.1", SCHEMA_V0_8_1, true);
}

#[test]
fn auth_identity_projections_are_updated_and_cleared_together() {
    let d = db();
    d.set_auth_identity(
        "SAPISID=cookie-a",
        r#"{"data_sync_id":"channel-a"}"#,
        Some("channel-a"),
        r#"{"name":"Channel A"}"#,
    )
    .unwrap();
    assert_eq!(d.get_setting("data_sync_id").as_deref(), Some("channel-a"));
    assert_eq!(
        d.get_setting("selected_identity_json").as_deref(),
        Some(r#"{"data_sync_id":"channel-a"}"#)
    );
    assert_eq!(d.get_setting("account_json").as_deref(), Some(r#"{"name":"Channel A"}"#));
    assert_eq!(d.get_setting("session_cookie").as_deref(), Some("SAPISID=cookie-a"));

    d.set_pending_auth_selection("SAPISID=cookie-b", None).unwrap();
    assert_eq!(d.get_setting("session_cookie").as_deref(), Some("SAPISID=cookie-b"));
    assert_eq!(d.get_setting("selected_identity_json"), None);
    assert_eq!(d.get_setting("data_sync_id"), None);
    assert_eq!(d.get_setting("account_json"), None);
    assert_eq!(d.get_setting("account_selection_pending").as_deref(), Some("true"));

    d.set_pending_auth_selection("SAPISID=cookie-c", Some("ga-c")).unwrap();
    assert_eq!(d.get_setting("active_account").as_deref(), Some("ga-c"));

    d.set_auth_identity(
        "SAPISID=cookie-b",
        r#"{"data_sync_id":null}"#,
        None,
        r#"{"name":"Single channel"}"#,
    )
    .unwrap();
    assert_eq!(d.get_setting("data_sync_id"), None, "a stale delegated id must be deleted");
    assert_eq!(d.get_setting("account_selection_pending"), None);

    d.clear_auth_identity().unwrap();
    assert_eq!(d.get_setting("selected_identity_json"), None);
    assert_eq!(d.get_setting("data_sync_id"), None);
    assert_eq!(d.get_setting("account_json"), None);
}

#[test]
fn audio_cache_round_trips_and_touch_bumps_lru_order() {
    let d = db();
    assert_eq!(d.get_audio_cache("a"), None);
    d.put_audio_cache("a", "/cache/a.m4a", 100, 1_000);
    d.put_audio_cache("b", "/cache/b.m4a", 100, 1_100);
    assert_eq!(d.get_audio_cache("a").map(|r| r.file_path), Some("/cache/a.m4a".to_string()));

    // "a" is older, so a limit that only fits one row drops it first — unless it was touched.
    d.touch_audio_cache("a", 2_000);
    let dropped = d.evict_audio_cache_lru(100);
    assert_eq!(
        dropped,
        vec!["/cache/b.m4a".to_string()],
        "the untouched row goes, not the touched one"
    );
    assert_eq!(d.get_audio_cache("a").map(|r| r.file_path), Some("/cache/a.m4a".to_string()));
    assert_eq!(d.get_audio_cache("b"), None);
}

#[test]
fn audio_cache_thumbnail_starts_absent_and_can_be_set() {
    let d = db();
    d.put_audio_cache("a", "/cache/a.m4a", 100, 1_000);
    assert_eq!(d.get_audio_cache("a").unwrap().thumbnail, None);
    d.set_audio_cache_thumbnail("a", "/cache/a.jpg");
    assert_eq!(d.get_audio_cache("a").unwrap().thumbnail, Some("/cache/a.jpg".to_string()));
}

#[test]
fn audio_cache_eviction_is_a_no_op_under_the_limit() {
    let d = db();
    d.put_audio_cache("a", "/cache/a.m4a", 50, 1_000);
    assert_eq!(d.evict_audio_cache_lru(100), Vec::<String>::new());
}

#[test]
fn audio_cache_put_overwrites_rather_than_duplicates() {
    let d = db();
    d.put_audio_cache("a", "/cache/a.m4a", 50, 1_000);
    d.put_audio_cache("a", "/cache/a2.m4a", 90, 1_050);
    assert_eq!(d.get_audio_cache("a").map(|r| r.file_path), Some("/cache/a2.m4a".to_string()));
    // One row, not two: a second fetch of the same track replaces it rather than growing the
    // cache's accounted size unboundedly.
    assert_eq!(d.evict_audio_cache_lru(0), vec!["/cache/a2.m4a".to_string()]);
}

#[test]
fn audio_cache_clear_forgets_every_row_and_returns_every_path() {
    let d = db();
    d.put_audio_cache("a", "/cache/a.m4a", 10, 1_000);
    d.put_audio_cache("b", "/cache/b.m4a", 10, 1_100);
    let mut paths = d.clear_audio_cache();
    paths.sort();
    assert_eq!(paths, vec!["/cache/a.m4a".to_string(), "/cache/b.m4a".to_string()]);
    assert_eq!(d.get_audio_cache("a"), None);
    assert_eq!(d.get_audio_cache("b"), None);
}
