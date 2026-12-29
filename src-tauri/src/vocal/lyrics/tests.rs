use super::*;

#[test]
fn ttml_decodes_entities() {
    let xml = r#"<tt><body><div><p begin="1.0" end="3.0"><span begin="1.0" end="2.0">I&apos;m</span> <span begin="2.0" end="3.0">R&amp;B &#8217;&#x2019; &bogus; &</span></p></div></body></tt>"#;
    let lines = parse_ttml_aaml(xml);
    assert_eq!(lines[0].text, "I'm R&B \u{2019}\u{2019} &bogus; &");
    assert_eq!(lines[0].words.as_ref().unwrap()[0].text, "I'm ");
}

/// The file `lrc.red/s/<isrc>.lrc` answers with: metadata tags, a cue per line, and a
/// `<mm:ss.cc>` tag at every word of a word-timed one, closing the last word as well.
#[test]
fn lrcred_reads_its_enhanced_lrc() {
    let lrc = concat!(
        "[ti:Never Gonna Give You Up]\n[ar:Rick Astley]\n[length:03:34]\n\n",
        "[00:18.83]<00:18.83>We're <00:19.09>no <00:19.34>strangers <00:19.87>to ",
        "<00:20.12>love <00:22.09>\n",
        "[00:22.83]<00:22.83>You <00:23.06>know <00:23.57>the\n",
    );
    let l = from_parsed("Lrc.Red", parse_lrc_or_ttml(lrc)).expect("lines");
    assert_eq!(l.source, "Lrc.Red");
    assert!(l.synced);
    assert_eq!(l.lines.len(), 2, "the tags and the [length:] are not lines");
    assert_eq!(l.lines[0].text, "We're no strangers to love");
    let words = l.lines[0].words.as_ref().expect("word timing");
    assert_eq!(words.len(), 5, "the closing tag is no word of its own");
    assert_eq!(words[0].text, "We're ");
    assert_eq!((words[0].start_ms, words[0].end_ms), (18830, 19090));
    assert_eq!(words[4].text, "love ");
    assert_eq!(words[4].end_ms, 22090, "the closing tag ends the last word");
    assert_eq!(l.lines[1].text, "You know the");
    assert!(l.lines[1].words.is_some(), "a line without a closing tag still sweeps");
}

#[test]
fn tidies_youtube_naming_for_a_second_try() {
    let req = |title: &str, artists: &str| LyricsRequest {
        video_id: "v".into(),
        title: title.into(),
        artists: artists.into(),
        album: None,
        duration: Some(200.0),
        searched: false,
    };
    let t = tidied(&req("Niki - Backburner (Official Video)", "NIKI - Topic")).unwrap();
    assert_eq!((t.title.as_str(), t.artists.as_str()), ("Backburner", "NIKI"));
    let t = tidied(&req("Stay feat. Someone", "A, B & C")).unwrap();
    assert_eq!((t.title.as_str(), t.artists.as_str()), ("Stay", "A"));
    assert!(tidied(&req("Everywhere", "NIKI")).is_none());
    assert!(tidied(&req("Song - Remastered", "Band")).is_none());
}

#[test]
fn parses_basic_lrc() {
    let lrc =
        "[ar:Fleetwood Mac]\n[00:27.93] Listen to the wind blow\n[00:31.16] Watch the sun rise\n";
    let lines = parse_lrc(lrc);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].time_ms, Some(27930));
    assert_eq!(lines[0].text, "Listen to the wind blow");
    assert_eq!(lines[1].time_ms, Some(31160));
}

#[test]
fn multi_timestamp_line_repeats() {
    let lines = parse_lrc("[00:10.00][01:10.00]la la la");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].time_ms, Some(10000));
    assert_eq!(lines[1].time_ms, Some(70000));
    assert!(lines.iter().all(|l| l.text == "la la la"));
}

#[test]
fn keeps_bracketed_lyric_text_and_gap_lines() {
    let lines = parse_lrc("[00:05.5][Chorus] yeah\n[00:20.123]\n[00:30] plain seconds");
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].time_ms, Some(5500));
    assert_eq!(lines[0].text, "[Chorus] yeah");
    assert_eq!(lines[1].time_ms, Some(20123));
    assert_eq!(lines[1].text, "");
    assert_eq!(lines[2].time_ms, Some(30000));
}

#[test]
fn plain_text_splits_lines() {
    let l = plain_from_text(Some("one\ntwo\n\nthree"), "LRCLIB").unwrap();
    assert!(!l.synced);
    assert_eq!(l.lines.len(), 4);
    assert_eq!(l.lines[2].text, "");
}

#[test]
fn parses_ttml_aaml_word_timestamps() {
    let xml = r#"<tt><p begin="00:10.500" end="00:14.200"><span begin="00:10.500" end="00:11.200">Hello </span><span begin="00:11.200" end="00:12.100">world </span></p></tt>"#;
    let lines = parse_ttml_aaml(xml);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].time_ms, Some(10500));
    assert_eq!(lines[0].end_time_ms, Some(14200));
    assert_eq!(lines[0].text, "Hello world");
    let words = lines[0].words.as_ref().unwrap();
    assert_eq!(words.len(), 2);
    assert_eq!(words[0].text, "Hello ");
    assert_eq!(words[0].start_ms, 10500);
    assert_eq!(words[0].end_ms, 11200);
}

/// Apple's background vocals: an `x-bg` span around timed spans of their own, sung over the
/// lead. Each word keeps its own time and the flag; the wrapper is no word.
#[test]
fn ttml_keeps_background_vocals() {
    let xml = r#"<tt><p begin="10.000" end="13.500"><span begin="10.000" end="10.400">Hold</span> <span begin="10.400" end="12.600">on</span> <span ttm:role="x-bg" begin="11.200" end="13.500"><span begin="11.200" end="12.000">(hold</span> <span begin="12.000" end="13.500">on)</span></span></p><p begin="14.000" end="15.000"><span begin="14.000" end="14.500">Go</span> <span ttm:role="x-bg" begin="14.200" end="15.000">(go)</span> <span begin="14.500" end="15.000">now</span></p></tt>"#;
    let lines = parse_ttml_aaml(xml);
    assert_eq!(lines[0].text, "Hold on (hold on)");
    let words = |i: usize| {
        lines[i]
            .words
            .as_ref()
            .unwrap()
            .iter()
            .map(|w| (w.text.as_str(), w.start_ms, w.end_ms, w.bg))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        words(0),
        [
            ("Hold ", 10000, 10400, false),
            ("on ", 10400, 12600, false),
            ("(hold ", 11200, 12000, true),
            ("on)", 12000, 13500, true)
        ]
    );
    // A background span with no words inside is one word, and the lead goes on after it.
    assert_eq!(
        words(1),
        [("Go ", 14000, 14500, false), ("(go) ", 14200, 15000, true), ("now", 14500, 15000, false)]
    );
}

/// Parentheses written on the `x-bg` wrapper, outside its timed spans, belong to the
/// background words: not the lead word before them, and not lost at the end of the line.
#[test]
fn ttml_background_wrapper_keeps_its_parentheses() {
    let xml = r#"<tt><p begin="10.000" end="12.000"><span begin="10.000" end="10.500">Blue</span> <span begin="10.500" end="11.000">lamp</span> <span ttm:role="x-bg">(<span begin="11.000" end="12.000">echo</span>)</span></p><p begin="13.000" end="15.000"><span begin="13.000" end="13.500">Glass</span> <span ttm:role="x-bg">(<span begin="13.500" end="14.000">far</span>)</span> <span begin="14.000" end="15.000">tide</span></p></tt>"#;
    let lines = parse_ttml_aaml(xml);
    assert_eq!(lines[0].text, "Blue lamp (echo)");
    let words = |i: usize| {
        lines[i].words.as_ref().unwrap().iter().map(|w| (w.text.as_str(), w.bg)).collect::<Vec<_>>()
    };
    assert_eq!(words(0), [("Blue ", false), ("lamp ", false), ("(echo)", true)]);
    // In the middle of the line, the lead goes on after it.
    assert_eq!(words(1), [("Glass ", false), ("(far) ", true), ("tide", false)]);
}

#[test]
fn kpoe_keeps_background_vocals() {
    let json = r#"{"type":"Word","lyrics":[{"time":0,"duration":2000,"text":"Hey (hey)","syllabus":[
        {"time":0,"duration":800,"text":"Hey "},{"time":500,"duration":1500,"text":"(hey)","isBackground":true}]}]}"#;
    let l = kpoe_to_lyrics(serde_json::from_str(json).unwrap(), None).unwrap();
    let bg: Vec<bool> = l.lines[0].words.as_ref().unwrap().iter().map(|w| w.bg).collect();
    assert_eq!(bg, [false, true]);
}

/// Apple's TTML as Boidu serves it (trimmed from "Lemon"): the reading sits in the head,
/// keyed to the line by `itunes:key`, and a Latin line is repeated verbatim.
#[test]
fn keeps_apple_transliterations() {
    let xml = r#"<tt xmlns:itunes="http://music.apple.com/lyric-ttml-internal" xml:lang="ja"><head><metadata><iTunesMetadata><transliterations><transliteration xml:lang="ja-Latn"><text for="L1"><span begin="1.241" end="1.635" xmlns="http://www.w3.org/ns/ttml">yume</span> <span begin="1.635" end="2.152" xmlns="http://www.w3.org/ns/ttml">nara</span></text><text for="L2"><span begin="3.0" end="4.0">Hey</span></text></transliteration></transliterations></iTunesMetadata></metadata></head><body><div><p begin="1.241" end="2.152" itunes:key="L1"><span begin="1.241" end="1.635">夢</span><span begin="1.635" end="2.152">なら</span></p><p begin="3.0" end="4.0" itunes:key="L2"><span begin="3.0" end="4.0">Hey</span></p></div></body></tt>"#;
    let lines = parse_ttml_aaml(xml);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "夢なら");
    assert_eq!(lines[0].romanized.as_deref(), Some("yume nara"));
    let words = lines[0].romanized_words.as_ref().unwrap();
    assert_eq!((words[0].text.as_str(), words[0].start_ms), ("yume ", 1241));
    assert_eq!(lines[1].romanized, None);
}

/// A tag starts the word after it. Reading it as the end shifted the whole sweep a word early.
#[test]
fn parses_elrc_inline_word_timestamps() {
    let lrc = "[00:10.50]<00:10.50>Hello <00:11.20>world <00:12.00>\n[00:20.00]<00:20.00>next";
    let lines = parse_elrc(lrc);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].time_ms, Some(10500));
    assert_eq!(lines[0].text, "Hello world");
    let span = |w: &LyricWord| (w.text.clone(), w.start_ms, w.end_ms);
    let words: Vec<_> = lines[0].words.as_ref().unwrap().iter().map(span).collect();
    assert_eq!(words, [("Hello ".into(), 10500, 11200), ("world ".into(), 11200, 12000)]);
    // No closing tag: to the next line's cue, but never across a long break.
    let last = &lines[1].words.as_ref().unwrap()[0];
    assert_eq!((last.start_ms, last.end_ms), (20000, 23000));
}

#[test]
fn elrc_keeps_non_ascii_text_intact() {
    // Text before the first tag starts with the line, and multi-byte text survives the split.
    let lines = parse_elrc("[00:12.00]私は<00:12.50>歌う\n[00:13.00]次");
    assert_eq!(lines[0].text, "私は歌う");
    let words = lines[0].words.as_ref().unwrap();
    assert_eq!(
        (words[0].text.as_str(), words[0].start_ms, words[0].end_ms),
        ("私は", 12000, 12500)
    );
    assert_eq!(
        (words[1].text.as_str(), words[1].start_ms, words[1].end_ms),
        ("歌う", 12500, 13000)
    );
    // A `<` that isn't a time stays text.
    assert_eq!(parse_elrc("[00:01.00]a <3 b")[0].text, "a <3 b");
}

#[test]
fn from_parsed_derives_synced_from_the_lines() {
    // TTML with no `begin` parses to real lines carrying no cue. Declaring those synced is
    // what put the UI in a synced view whose highlight could never move.
    let untimed = parse_lrc_or_ttml("<tt><body><div><p>no timing here</p></div></body></tt>");
    assert!(!untimed.is_empty());
    assert!(!from_parsed("X", untimed).unwrap().synced);

    // Same for a JSON payload whose items carry text but no time.
    let json = parse_lrc_or_ttml(r#"[{"text":"one"},{"text":"two"}]"#);
    assert!(!json.is_empty());
    assert!(!from_parsed("X", json).unwrap().synced);

    let timed = parse_lrc_or_ttml("[00:01.00]one\n[00:02.00]two");
    assert!(from_parsed("X", timed).unwrap().synced);

    assert!(from_parsed("X", Vec::new()).is_none());
}

/// Real Kugou/Netease search shapes: the original is not first, and a remix sits inside the
/// tolerance window, so only closest-match picks the right cut.
#[test]
fn onto_video_moves_lines_and_words_past_the_intro() {
    let seg = |start_ms, twin_start_ms, duration_ms| innertube::Segment {
        start_ms,
        twin_start_ms,
        duration_ms,
    };
    let word = |start_ms, end_ms| LyricWord { text: "a".into(), start_ms, end_ms, bg: false };
    let line = LyricLine {
        time_ms: Some(1000),
        end_time_ms: Some(1500),
        words: Some(vec![word(1000, 1500)]),
        romanized_words: Some(vec![word(1000, 1500)]),
        ..Default::default()
    };
    let song = Lyrics {
        synced: true,
        lines: vec![line, LyricLine::simple(Some(15_000), "cut".into())],
        limusic_id: Some("song".into()),
        revision: Some(7),
        ..Default::default()
    };
    // A 5.477 s intro, then the song plays on, except 10..20 s of it the video drops.
    let v = onto_video(song, &[seg(0, 5477, 10_000), seg(20_000, 15_477, 100_000)]);
    let l = &v.lines[0];
    assert_eq!((l.time_ms, l.end_time_ms), (Some(6477), Some(6977)));
    let w = &l.words.as_ref().unwrap()[0];
    assert_eq!((w.start_ms, w.end_ms), (6477, 6977));
    assert_eq!(l.romanized_words.as_ref().unwrap()[0].start_ms, 6477);
    // A line the video cut waits for where the song picks up again.
    assert_eq!(v.lines[1].time_ms, Some(15_477));
    // Votes and edits on the video are the video's, not the song's lyric's.
    assert_eq!((v.limusic_id, v.revision), (None, None));
}

#[test]
fn best_by_duration_skips_remixes_and_wrong_cuts() {
    let secs = |t: &(f64, &str)| Some(t.0);
    // Kugou's actual top hit for "Shape of You" is a 263s edit of a 233s song.
    let kugou = [(263.0, "wrong cut"), (251.0, "dj edit"), (233.0, "original")];
    assert_eq!(best_by_duration(Some(233.0), &kugou, secs).unwrap().1, "original");
    // Netease ranks a 231s remix second; both are within 5s, distance breaks the tie.
    let netease = [(233.7, "original"), (231.2, "stormzy remix")];
    assert_eq!(best_by_duration(Some(233.0), &netease, secs).unwrap().1, "original");
    // Nothing close enough beats a wrong answer.
    assert!(best_by_duration(Some(233.0), &kugou[..2], secs).is_none());
    // No length on our side: nothing to check, first hit stands.
    assert_eq!(best_by_duration(None, &kugou, secs).unwrap().1, "wrong cut");
    // A hit with no length of its own still gets used rather than silently dropped.
    let unknown = [(0.0, "no duration")];
    let none = |_: &(f64, &str)| None;
    assert_eq!(best_by_duration(Some(233.0), &unknown, none).unwrap().1, "no duration");
}

#[test]
fn provider_order_keeps_the_users_order_and_adds_new_ones() {
    let ids = |o: Vec<(&str, bool)>| {
        o.iter()
            .map(|(id, on)| format!("{}{id}", if *on { "" } else { "-" }))
            .collect::<Vec<_>>()
            .join(",")
    };
    assert_eq!(ids(provider_order(None)), PROVIDERS.join(","));
    // Unknown and repeated ids are dropped; the ones it doesn't name follow, switched on.
    assert_eq!(
        ids(provider_order(Some("lrclib, -unison,boidu,gone,lrclib"))),
        "limusic,lrclib,-unison,lyricsplus,plugins,lrcmux,lrcred,youtube,netease,qq,kugou,genius,lyricsovh"
    );
    // Named, Limusic stays where the user put it, on or off.
    assert_eq!(
        ids(provider_order(Some("lrclib,limusic,unison"))),
        "lrclib,limusic,unison,lyricsplus,plugins,lrcmux,lrcred,youtube,netease,qq,kugou,genius,lyricsovh"
    );
    assert_eq!(
        ids(provider_order(Some("unison,-limusic"))),
        "unison,-limusic,lyricsplus,plugins,lrcmux,lrcred,lrclib,youtube,netease,qq,kugou,genius,lyricsovh"
    );
    // Every source off stays every source off when a release adds one, Limusic included.
    assert_eq!(
        ids(provider_order(Some("-unison,-lyricsplus,-lrclib,-youtube,-netease,-qq,-kugou"))),
        "-limusic,-unison,-lyricsplus,-lrclib,-youtube,-netease,-qq,-kugou,-plugins,-lrcmux,-lrcred,-genius,-lyricsovh"
    );
}

/// The server's answer with singers (`agent`), background vocals (`bg`) and an `origin` this
/// app has never heard of: all must parse. Attribution names the mirrored provider.
#[test]
fn limusic_answer_keeps_singers_and_ignores_what_it_does_not_know() {
    let json = |origin: &str| {
        format!(
            r#"{{"video_id":"FkxEE7wZ83c","origin":"{origin}","revision":3,"lines":[
                {{"time_ms":1000,"end_time_ms":2500,"text":"Baby love","agent":"v1","words":[
                  {{"text":"Baby ","start_ms":1000,"end_ms":1500,"bg":false}},
                  {{"text":"love","start_ms":1500,"end_ms":2500,"bg":true}}]}},
                {{"time_ms":3000,"text":"(oh)","agent":"v2","romanized":"oh"}}],
            "singers":{{"v1":"Lady Gaga"}}}}"#
        )
    };
    let read = |origin: &str| {
        let a = serde_json::from_str::<LimusicAnswer>(&json(origin)).unwrap();
        limusic_to_lyrics(a).unwrap()
    };
    let l = read("community");
    assert!(l.synced);
    assert_eq!(l.source, "Limusic");
    assert_eq!(l.lines.len(), 2);
    assert_eq!(l.lines[0].words.as_ref().unwrap()[1].end_ms, 2500);
    assert_eq!(l.lines[1].romanized.as_deref(), Some("oh"));
    assert_eq!(l.lines[0].agent.as_deref(), Some("v1"));
    let words = l.lines[0].words.as_ref().unwrap();
    assert!(!words[0].bg && words[1].bg);
    assert_eq!(l.via, None);
    // The names come through, and go into the cache with the lyric.
    assert_eq!(l.singers.get("v1").map(String::as_str), Some("Lady Gaga"));
    let cached = serde_json::to_value(&l).unwrap();
    assert_eq!(cached["singers"]["v1"], "Lady Gaga");
    let back: Lyrics = serde_json::from_value(cached).unwrap();
    assert_eq!(back.singers, l.singers);
    let boidu = read("boidu");
    assert_eq!((boidu.source.as_str(), boidu.via.as_deref()), ("Limusic", Some("Boidu")));
    assert_eq!(read("unison").via.as_deref(), Some("Unison"));
    assert_eq!(read("lyricsplus").via.as_deref(), Some("LyricsPlus"));
    assert_eq!(read("something-new").via, None);
    assert_eq!(l.revision, Some(3));
    assert!(l.authors.is_empty(), "no authors in the answer, none kept");
    let credited: LimusicAnswer = serde_json::from_str(
        r#"{"origin":"community","revision":4,"authors":["carla","","moss_fern","a","b","c","d"],
        "lines":[{"time_ms":1,"text":"x","words":[{"text":"x","start_ms":1,"end_ms":9}]}]}"#,
    )
    .unwrap();
    let l = limusic_to_lyrics(credited).unwrap();
    assert_eq!(l.authors, ["carla", "moss_fern", "a", "b", "c"], "five at most, no blanks");
    assert!(l.singers.is_empty(), "no names in the answer, none kept");
    assert!(serde_json::to_value(&l).unwrap().get("singers").is_none(), "nor cached");
    let json = serde_json::to_string(&l).unwrap();
    assert_eq!(serde_json::from_str::<Lyrics>(&json).unwrap().authors, l.authors, "cached");
    let empty = LimusicAnswer { origin: "community".into(), ..Default::default() };
    assert!(limusic_to_lyrics(empty).is_none());
    let marked: LimusicAnswer = serde_json::from_str(
        r#"{"origin":"community","revision":5,"authors":["carla"],"lines":[],"instrumental":true}"#,
    )
    .unwrap();
    let l = limusic_to_lyrics(marked).unwrap();
    assert!(l.instrumental && l.lines.is_empty() && settles(&l, true));
    assert_eq!((l.source.as_str(), l.revision, l.authors.len()), ("Limusic", Some(5), 1));
}

/// `agent` and `bg` came later than the lyrics cache: what is stored without them still reads,
/// and a lyric that has neither is written exactly as it was before they existed.
#[test]
fn agent_and_bg_default_when_missing_and_are_skipped_when_empty() {
    let old = r#"{"time_ms":1000,"text":"Baby love","words":[{"text":"Baby ","start_ms":1000,"end_ms":1500}]}"#;
    let line: LyricLine = serde_json::from_str(old).unwrap();
    assert_eq!(line.agent, None);
    assert!(!line.words.as_ref().unwrap()[0].bg);
    assert_eq!(serde_json::to_string(&line).unwrap(), old);

    let new = r#"{"time_ms":1000,"text":"oh","words":[{"text":"oh","start_ms":1000,"end_ms":1500,"bg":true}],"agent":"v2"}"#;
    let line: LyricLine = serde_json::from_str(new).unwrap();
    assert_eq!(line.agent.as_deref(), Some("v2"));
    assert!(line.words.as_ref().unwrap()[0].bg);
    assert_eq!(serde_json::to_string(&line).unwrap(), new);
}

#[test]
fn to_elrc_round_trip() {
    let mut line = LyricLine::simple(Some(59996), "Écho again".into());
    let word =
        |text: &str, start_ms, end_ms, bg| LyricWord { text: text.into(), start_ms, end_ms, bg };
    line.words = Some(vec![
        word("Écho ", 60000, 60400, false),
        word("again", 60800, 61100, false),
        word("oh", 60100, 60600, true),
    ]);
    let lrc = to_elrc(&[line, LyricLine::simple(Some(63000), String::new())]);
    assert_eq!(lrc, "[01:00.00]<01:00.00>Écho <01:00.40><01:00.80>again<01:01.10>\n[01:00.10]<01:00.10>oh<01:00.60>\n[01:03.00]\n");
    let parsed = parse_elrc(&lrc);
    let words = parsed[0].words.as_ref().unwrap();
    assert_eq!((words[0].end_ms, words[1].start_ms, words[1].end_ms), (60400, 60800, 61100));
    assert_eq!(parsed[0].text, "Écho again");
    assert_eq!(parsed[1].text, "oh");
    assert!(parsed[2].text.is_empty());
}

#[test]
fn to_elrc_puts_back_the_spaces_a_source_left_out() {
    let w = |t: &str, a, b| LyricWord { text: t.into(), start_ms: a, end_ms: b, bg: false };
    let mut bare = LyricLine::simple(Some(0), "Hello big world".into());
    bare.words = Some(vec![w("Hello", 0, 500), w("big", 500, 900), w("world", 900, 1400)]);
    let mut parts = LyricLine::simple(Some(2000), "dancing in".into());
    parts.words = Some(vec![w("danc", 2000, 2200), w("ing ", 2200, 2500), w("in", 2500, 2800)]);
    let mut comma = LyricLine::simple(Some(3000), "Hello, world!".into());
    comma.words = Some(vec![w("Hello", 3000, 3400), w("world", 3400, 3900)]);
    let lrc = to_elrc(&[bare, parts, comma]);
    let parsed = parse_elrc(&lrc);
    assert_eq!(parsed[0].text, "Hello big world", "{lrc}");
    assert_eq!(parsed[1].text, "dancing in", "the parts of a word stay together: {lrc}");
    assert_eq!(parsed[2].text, "Hello world", "a comma between them is still a break: {lrc}");
}

#[test]
fn lrc_file_name_keeps_what_a_file_system_takes() {
    assert_eq!(lrc_file_name("Don't Stop Me Now", "Queen"), "Queen - Don't Stop Me Now.lrc");
    assert_eq!(lrc_file_name("नमस्ते दुनिया", "स्वर"), "स्वर - नमस्ते दुनिया.lrc");
    assert_eq!(lrc_file_name("T.N.T.", "AC/DC"), "AC DC - T.N.T..lrc");
    assert_eq!(lrc_file_name("a\nb?", ""), "a b.lrc");
    assert_eq!(lrc_file_name(" ", ""), "lyrics.lrc");
    let long = lrc_file_name(&"😀".repeat(100), "");
    assert!(long.len() <= 255 && long.trim_end_matches(".lrc").chars().all(|c| c == '😀'));
}

#[test]
fn parse_file_reads_lyric_files_and_leaves_plain_text_alone() {
    let elrc = parse_file("[00:10.00]<00:10.00>Hello <00:11.00>world<00:12.00>").unwrap();
    assert_eq!(elrc[0].words.as_ref().unwrap().len(), 2);
    let lrc = parse_file("[00:01.00]one\n[00:02.00]two").unwrap();
    assert_eq!(lrc.iter().map(|l| l.time_ms).collect::<Vec<_>>(), [Some(1000), Some(2000)]);
    assert!(parse_file("Just a line\nand another").unwrap().is_empty());
    assert_eq!(parse_file(&"a".repeat(FILE_MAX_BYTES + 1)).unwrap_err(), "too_large");
}

fn cached(provider: &str, words: bool) -> Lyrics {
    Lyrics {
        source: provider.into(),
        provider: provider.into(),
        synced: true,
        lines: vec![LyricLine {
            words: words
                .then(|| vec![LyricWord { text: "a".into(), start_ms: 5, end_ms: 9, bg: false }]),
            ..LyricLine::simple(Some(0), "a".into())
        }],
        ..Default::default()
    }
}

#[test]
fn a_cached_lyric_is_rechecked_when_it_is_old_enough_and_limusic_could_win() {
    const DAY: i64 = 24 * 3600;
    let order = provider_order(None);
    let due = |l: &Lyrics, age| recheck_due(l, age, &order, false);
    // Limusic's own: by revision, after a day.
    let ours = cached("limusic", true);
    assert_eq!(due(&ours, DAY - 1), None);
    assert_eq!(due(&ours, DAY + 1), Some(Recheck::Revision));
    // Anything else: after a week.
    let theirs = cached("lrclib", false);
    assert_eq!(due(&theirs, 6 * DAY), None);
    assert_eq!(due(&theirs, 7 * DAY + 1), Some(Recheck::Ask));
    // Another source pinned (picked by hand, or nudged) is never touched, whatever its age.
    let pinned = Lyrics { pinned: true, ..cached("lrclib", true) };
    assert_eq!(due(&pinned, 400 * DAY), None);
    // Limusic pinned still follows its revisions (#722).
    let pinned = Lyrics { pinned: true, ..ours.clone() };
    assert_eq!(due(&pinned, DAY - 1), None);
    assert_eq!(due(&pinned, DAY + 1), Some(Recheck::Revision));
    // The Limusic source switched off is the off switch for this too.
    let off = provider_order(Some("-limusic"));
    assert_eq!(recheck_due(&ours, 9 * DAY, &off, false), None);
    assert_eq!(recheck_due(&theirs, 9 * DAY, &off, false), None);
    // Below a source whose synced lyric a fresh walk would stop at, Limusic can't win.
    let below = provider_order(Some("lrclib,limusic"));
    assert_eq!(recheck_due(&theirs, 9 * DAY, &below, false), None);
    // Unless that lyric is one the walk would not have stopped at: line-synced with word
    // timing preferred, or plain.
    assert_eq!(recheck_due(&theirs, 9 * DAY, &below, true), Some(Recheck::Ask));
    let plain = Lyrics { synced: false, ..cached("lrclib", false) };
    assert_eq!(recheck_due(&plain, 9 * DAY, &below, false), Some(Recheck::Ask));
    // A row from before the provider was kept.
    assert_eq!(due(&cached("", false), 9 * DAY), Some(Recheck::Ask));
}

#[test]
fn a_recheck_replaces_the_cache_only_for_a_newer_or_new_answer() {
    const NOW: i64 = 1_000_000;
    let path = std::env::temp_dir().join("limusic-lyrics-recheck-test.sqlite");
    std::fs::remove_file(&path).ok();
    let db = Db::open(&path).unwrap();
    let put = |id: &str, l: &Lyrics| {
        db.put_lyrics(id, Some(&serde_json::to_string(l).unwrap()), 5);
    };
    let row = |id: &str| {
        db.get_lyrics_row(id, NOW, MISS_TTL_SECS)
            .map(|(json, at)| (serde_json::from_str::<Lyrics>(&json.unwrap()).unwrap(), at))
    };
    let ours = Lyrics { revision: Some(3), ..cached("limusic", true) };
    let newer = || Lyrics {
        revision: Some(4),
        lines: vec![LyricLine::simple(Some(7), "b".into()), LyricLine::simple(Some(9), "c".into())],
        ..cached("Limusic", true)
    };

    // Unchanged (a 304), or no answer: the row stays as it is.
    put("same", &ours);
    assert!(!apply_recheck(&db, "same", Recheck::Revision, &ours, Ok(Fresh::Same), NOW));
    assert!(!apply_recheck(&db, "same", Recheck::Revision, &ours, Err("x".into()), NOW));
    assert_eq!(row("same").unwrap().0.revision, Some(3));

    // A newer revision replaces it, and the views are told.
    assert!(apply_recheck(&db, "same", Recheck::Revision, &ours, Ok(Fresh::New(newer())), NOW));
    let (l, at) = row("same").unwrap();
    assert_eq!(
        (l.revision, l.provider.as_str(), l.lines[0].text.as_str(), at),
        (Some(4), "limusic", "b", NOW)
    );

    // The same lines, credited to a new name: the footer is redrawn.
    let renamed = Lyrics { authors: vec!["carla".into()], ..row("same").unwrap().0 };
    let was = row("same").unwrap().0;
    assert!(apply_recheck(&db, "same", Recheck::Revision, &was, Ok(Fresh::New(renamed)), NOW));
    assert_eq!(row("same").unwrap().0.authors, ["carla"]);

    // The same lines under a revision the old row didn't know: kept, nothing to redraw.
    let unnumbered = Lyrics { revision: None, ..ours.clone() };
    put("old-row", &unnumbered);
    let again = Lyrics { source: "limusic".into(), ..ours.clone() };
    assert!(!apply_recheck(
        &db,
        "old-row",
        Recheck::Revision,
        &unnumbered,
        Ok(Fresh::New(again)),
        NOW
    ));
    assert_eq!(row("old-row").unwrap().0.revision, Some(3));

    // Taken down: forgotten, so the next look walks the list.
    put("gone", &ours);
    assert!(apply_recheck(&db, "gone", Recheck::Revision, &ours, Ok(Fresh::Gone), NOW));
    assert!(row("gone").is_none());

    // Another source's lyric: a miss leaves it, a hit replaces it, no answer asks again in a day.
    let theirs = cached("lrclib", false);
    put("other", &theirs);
    assert!(!apply_recheck(&db, "other", Recheck::Ask, &theirs, Ok(Fresh::Gone), NOW));
    assert_eq!(row("other").unwrap().0.provider, "lrclib");
    assert!(!apply_recheck(&db, "other", Recheck::Ask, &theirs, Err("offline".into()), NOW));
    assert_eq!(row("other").unwrap().1, NOW - RECHECK_OTHER_SECS + RECHECK_LIMUSIC_SECS);
    assert!(apply_recheck(&db, "other", Recheck::Ask, &theirs, Ok(Fresh::New(newer())), NOW));
    assert_eq!(row("other").unwrap().0.provider, "limusic");

    // Pinned or nudged while the request was away: the answer is dropped.
    put("pinned", &Lyrics { pinned: true, offset_ms: 120, ..ours.clone() });
    assert!(!apply_recheck(&db, "pinned", Recheck::Revision, &ours, Ok(Fresh::New(newer())), NOW));
    assert!(!apply_recheck(&db, "pinned", Recheck::Revision, &ours, Ok(Fresh::Gone), NOW));
    let (l, _) = row("pinned").unwrap();
    assert_eq!((l.revision, l.offset_ms), (Some(3), 120));
    // Picked by hand, then edited on the service (#722): the new revision keeps the pin, and
    // drops the nudge only when the lines moved.
    let picked = Lyrics { pinned: true, offset_ms: 120, ..ours.clone() };
    put("picked", &picked);
    let renamed = Lyrics { authors: vec!["carla".into()], ..ours.clone() };
    assert!(apply_recheck(&db, "picked", Recheck::Revision, &picked, Ok(Fresh::New(renamed)), NOW));
    let (l, _) = row("picked").unwrap();
    assert_eq!((l.pinned, l.offset_ms), (true, 120));
    assert!(apply_recheck(&db, "picked", Recheck::Revision, &l, Ok(Fresh::New(newer())), NOW));
    let (l, _) = row("picked").unwrap();
    assert_eq!((l.revision, l.pinned, l.offset_ms), (Some(4), true, 0));
    // Taken down: the pin goes with it, the next look walks the list.
    assert!(apply_recheck(&db, "picked", Recheck::Revision, &l, Ok(Fresh::Gone), NOW));
    assert!(row("picked").is_none());
    // Cleared meanwhile: nothing comes back.
    assert!(!apply_recheck(&db, "cleared", Recheck::Ask, &theirs, Ok(Fresh::New(newer())), NOW));
    assert!(row("cleared").is_none());

    // The stamp moves without the lyric, and a "no lyrics" verdict keeps its own.
    db.put_lyrics("miss", None, 5);
    db.touch_lyrics("miss", 99);
    db.touch_lyrics("same", 99);
    assert_eq!(db.get_lyrics_row("miss", 6, MISS_TTL_SECS), Some((None, 5)));
    assert_eq!(row("same").unwrap().1, 99);
    std::fs::remove_file(&path).ok();
}

/// Against a local copy of the service, on a song of its own (the environment of
/// `limusic::tests::local_service`).
#[tokio::test]
#[ignore = "needs a local lyrics server"]
async fn local_service_recheck() {
    let admin = std::env::var("LIMUSIC_TEST_ADMIN").unwrap();
    let published = crate::limusic::publish_for_test(&admin, "DDDDDDDDDDD").await;
    let Fresh::New(l) = limusic_fetch("DDDDDDDDDDD", &[], None).await.unwrap() else {
        panic!("the song has a lyric");
    };
    let revision = l.revision.expect("the answer names its revision");
    assert_eq!(revision, published);
    assert_eq!(l.limusic_id.as_deref(), Some("DDDDDDDDDDD"));
    // Another upload of the song, which has no lyric of its own: found by name, and the
    // answer says where the lyric is filed. No length, no name: it could be any version.
    let name = |d: &str| {
        [
            ("title", "a test song".into()),
            ("artist", "A test artist".into()),
            ("duration", d.into()),
        ]
    };
    let Ok(Fresh::New(twin)) = limusic_fetch("TTTTTTTTTTT", &name("201"), None).await else {
        panic!("another upload of the song has its lyric");
    };
    assert_eq!((twin.limusic_id.as_deref(), twin.revision), (Some("DDDDDDDDDDD"), Some(revision)));
    assert!(matches!(limusic_fetch("TTTTTTTTTTT", &name("205"), None).await, Ok(Fresh::Gone)));
    assert!(matches!(limusic_fetch("TTTTTTTTTTT", &[], None).await, Ok(Fresh::Gone)));
    assert!(matches!(limusic_fetch("DDDDDDDDDDD", &[], Some(revision)).await, Ok(Fresh::Same)));
    assert!(matches!(
        limusic_fetch("DDDDDDDDDDD", &[], Some(revision - 1)).await,
        Ok(Fresh::New(_))
    ));
    assert!(matches!(limusic_fetch("ZZZZZZZZZZZ", &[], None).await, Ok(Fresh::Gone)));
    assert!(matches!(limusic_fetch("ZZZZZZZZZZZ", &[], Some(1)).await, Ok(Fresh::Gone)));
}

#[test]
fn limusic_holds_no_source_back() {
    let slots = |s| start_slots(provider_order(s));
    assert_eq!(slots(None)[..3], [("limusic", 0), ("unison", 0), ("lyricsplus", 1)]);
    // Lower down it shares the slot of the source after it; switched off it isn't asked.
    assert_eq!(
        slots(Some("unison,limusic,lyricsplus"))[..3],
        [("unison", 0), ("limusic", 1), ("lyricsplus", 1)]
    );
    assert_eq!(slots(Some("-limusic,unison,lyricsplus"))[..2], [("unison", 0), ("lyricsplus", 1)]);
}

#[test]
fn hints_go_out_for_mirrored_word_timed_lyrics_only() {
    let lyrics = |provider: &str, words: bool| Lyrics {
        provider: provider.into(),
        synced: true,
        lines: vec![LyricLine {
            words: words
                .then(|| vec![LyricWord { text: "a".into(), start_ms: 0, end_ms: 9, bg: false }]),
            ..LyricLine::simple(Some(0), "a".into())
        }],
        ..Default::default()
    };
    let req = |video_id: &str, searched| LyricsRequest {
        video_id: video_id.into(),
        title: "t".into(),
        artists: "a".into(),
        album: None,
        duration: None,
        searched,
    };
    let plain = req("FkxEE7wZ83c", false);
    for p in ["unison", "lyricsplus"] {
        assert!(hint_due(&lyrics(p, true), true, &plain), "{p}");
    }
    assert!(!hint_due(&lyrics("lrcred", true), true, &plain), "its terms want a link back");
    assert!(!hint_due(&lyrics("lrclib", true), true, &plain));
    assert!(!hint_due(&lyrics("limusic", true), true, &plain), "its own answer");
    assert!(!hint_due(&lyrics("unison", false), true, &plain), "no words");
    assert!(!hint_due(&lyrics("unison", true), false, &plain), "Limusic switched off");
    assert!(!hint_due(&lyrics("unison", true), true, &req("FkxEE7wZ83c", true)), "search");
    let local = req(&format!("{}/music/a.flac", crate::local::SONG_PREFIX), false);
    assert!(!hint_due(&lyrics("unison", true), true, &local), "local file");
}

#[test]
fn word_timed_lyrics_settle_the_walk_when_preferred() {
    let line = |words: bool| LyricLine {
        words: words
            .then(|| vec![LyricWord { text: "a".into(), start_ms: 0, end_ms: 9, bg: false }]),
        ..LyricLine::simple(Some(0), "a".into())
    };
    let lyrics = |synced, words| Lyrics { synced, lines: vec![line(words)], ..Default::default() };
    let (plain, lines, words) = (lyrics(false, false), lyrics(true, false), lyrics(true, true));
    assert!(!settles(&plain, false) && !settles(&plain, true));
    assert!(settles(&lines, false), "line-synced still wins with the setting off");
    assert!(!settles(&lines, true), "held while a source below may have words");
    assert!(settles(&words, false) && settles(&words, true));
    let instrumental = Lyrics { instrumental: true, ..Default::default() };
    assert!(settles(&instrumental, true));
}

/// Four lines `gap` ms apart, `shift` ms late. `words`: each line's word lengths in ms.
fn answer(provider: &str, shift: u64, words: &[u64]) -> Lyrics {
    let line = |i: u64| {
        let start = 10_000 + i * 20_000 + shift;
        let mut at = start;
        let timed = words
            .iter()
            .map(|len| {
                at += len;
                LyricWord { text: "la ".into(), start_ms: at - len, end_ms: at, bg: false }
            })
            .collect::<Vec<_>>();
        LyricLine {
            words: (!timed.is_empty()).then_some(timed),
            ..LyricLine::simple(Some(start), format!("line number {i}"))
        }
    };
    Lyrics {
        provider: provider.into(),
        synced: true,
        lines: (0..4).map(line).collect(),
        ..Default::default()
    }
}

#[test]
fn the_best_answer_is_measured_and_order_only_breaks_ties() {
    let real: &[u64] = &[200, 650, 400];
    let lines = answer("lrclib", 0, &[]);
    let words = answer("kugou", 0, real);
    let best = |all: &[Lyrics]| pick_best(all, Some(90.0), false).unwrap();
    assert_eq!(best(&[lines.clone(), words.clone()]), 1, "words beat an earlier line-synced");
    assert_eq!(best(&[words.clone(), words.clone()]), 0, "a tie goes to the user's order");

    // Word-timed, but 4 s off what everyone else says: another cut.
    let shifted = answer("qq", 4_000, real);
    let all = [shifted, lines.clone(), answer("netease", 200, real)];
    assert_eq!(best(&all), 2, "the one that agrees with the others wins");

    // Equal slices are not word timing.
    let faked = answer("qq", 0, &[300, 300, 300]);
    assert_eq!(word_share(&faked), 0.0);
    assert_eq!(word_share(&words), 1.0);
    assert_eq!(best(&[faked, words.clone()]), 1);

    let mut cut = answer("qq", 0, real);
    cut.lines.truncate(2);
    assert_eq!(best(&[cut, words.clone()]), 1, "half the song is not the best answer");

    assert_eq!(median_gap(&lines, &answer("qq", 4_000, &[])), Some(4.0));
    let others = [lines.clone(), answer("netease", 200, real), answer("qq", 4_000, real)];
    let facts = measure(&words, &others);
    assert_eq!((facts.agreed, facts.compared), (2, 3));
    assert_eq!((facts.lines, facts.most_lines, facts.even_words), (4, 4, false));
    assert!(measure(&answer("qq", 0, &[300, 300, 300]), &[]).even_words);
    assert!(sure(&answer("unison", 0, real)) && !sure(&words) && !sure(&lines));
}

/// Unison's answer, trimmed from "Love Never Felt So Good" (FkxEE7wZ83c, 2026-11-02): the
/// composer's TTML, word-timed. LRC and plain arrive in the same envelope.
#[test]
fn unison_reads_each_format() {
    let json = r#"{"success":true,"data":{"id":1494,"videoId":"FkxEE7wZ83c","format":"ttml","syncType":"richsync","lyrics":"<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" xml:lang=\"en\"><body dur=\"4:06.040\"><div><p begin=\"0:16.929\" end=\"0:21.439\" ttm:agent=\"v1\"><span begin=\"0:16.929\" end=\"0:17.855\">Baby,</span> <span begin=\"0:18.944\" end=\"0:19.448\">love</span></p><p begin=\"0:22.502\" end=\"0:25.291\" ttm:agent=\"v1\"><span begin=\"0:22.502\" end=\"0:22.773\">And</span></p></div></body></tt>"}}"#;
    let u = serde_json::from_str::<UnisonAnswer>(json).unwrap().data;
    let l = unison_to_lyrics(u).unwrap();
    assert!(l.synced);
    assert_eq!(l.source, "Unison");
    assert_eq!(l.lines.len(), 2);
    assert_eq!(l.lines[0].time_ms, Some(16929));
    let w = &l.lines[0].words.as_ref().unwrap()[1];
    assert_eq!((w.start_ms, w.end_ms), (18944, 19448));

    let lrc = UnisonLyrics { format: "lrc".into(), lyrics: "[00:01.00]One\n[00:02.50]Two".into() };
    let l = unison_to_lyrics(lrc).unwrap();
    assert!(l.synced);
    assert_eq!(l.lines[1].time_ms, Some(2500));

    let plain = UnisonLyrics { format: "plain".into(), lyrics: "One\n\nTwo\n".into() };
    let l = unison_to_lyrics(plain).unwrap();
    assert!(!l.synced);
    assert_eq!(l.lines.len(), 3);

    assert!(
        unison_to_lyrics(UnisonLyrics { format: "ttml".into(), lyrics: String::new() }).is_none()
    );
}

/// LyricsPlus' shape, trimmed from "Spring Day": word-timed, with Apple's reading.
#[test]
fn kpoe_keeps_words_and_readings_and_drops_other_songs() {
    let json = r#"{"type":"Word","metadata":{"totalDuration":"4:34.000"},"lyrics":[
            {"time":21682,"duration":1297,"text":"보고 싶다","syllabus":[{"time":21682,"duration":241,"text":"보"},{"time":21923,"duration":183,"text":"고 "}],
             "transliteration":{"text":"bogo sipda","syllabus":[{"time":21682,"duration":424,"text":"bogo "}]}},
        {"time":30000,"duration":1000,"text":"Hey","syllabus":[],"transliteration":{"text":"Hey","syllabus":[]}}]}"#;
    let k = || serde_json::from_str::<Kpoe>(json).unwrap();
    let l = kpoe_to_lyrics(k(), Some(274.0)).unwrap();
    assert!(l.synced);
    assert_eq!(l.source, "LyricsPlus");
    let first = &l.lines[0];
    assert_eq!((first.time_ms, first.end_time_ms), (Some(21682), Some(22979)));
    let w = &first.words.as_ref().unwrap()[1];
    assert_eq!((w.text.as_str(), w.start_ms, w.end_ms), ("고 ", 21923, 22106));
    assert_eq!(first.romanized.as_deref(), Some("bogo sipda"));
    assert!(first.romanized_words.is_some());
    // A Latin line repeated as its own reading is no reading.
    assert_eq!(l.lines[1].romanized, None);
    // Its search strays onto other songs off the same album: the length has to agree.
    assert!(kpoe_to_lyrics(k(), Some(188.0)).is_none());
    assert!(kpoe_to_lyrics(k(), None).is_some());
}

/// #539, trimmed from LyricsPlus' "Birds Eye View" (Alina Baraz): Apple's untimed lyrics with
/// every line at 0, labelled "Word" with no syllables.
#[test]
fn lyrics_on_one_cue_are_plain() {
    let json = r#"{"type":"Word","metadata":{"source":"qApple","totalDuration":""},"lyrics":[
            {"time":0,"duration":0,"text":"Show me how good it can get","syllabus":[]},
        {"time":0,"duration":0,"text":"Life isn't over quite yet","syllabus":[]}]}"#;
    let l = kpoe_to_lyrics(serde_json::from_str(json).unwrap(), Some(171.0)).unwrap();
    assert!(l.synced, "what the providers hand over");
    let l = unsync_flat(l);
    assert!(!l.synced);
    assert!(l.lines.iter().all(|l| l.time_ms.is_none() && l.end_time_ms.is_none()));
    assert_eq!(l.lines[1].text, "Life isn't over quite yet");

    // Same from an LRC, which LRCLIB declares synced without asking the lines.
    let lrc = "[00:00.00]one\n[00:00.00]two";
    let l = Lyrics { synced: true, lines: parse_lrc(lrc), ..Default::default() };
    assert!(!unsync_flat(l).synced);

    // One line on one cue, but its words are timed: the sweep stays.
    let l = Lyrics {
        synced: true,
        lines: parse_elrc("[00:01.00]<00:01.00>a <00:02.00>b"),
        ..Default::default()
    };
    assert!(unsync_flat(l).synced);

    // Real cues, credit lines at 0 included, stay synced.
    let lrc = "[00:00.00]credits\n[00:00.00]more credits\n[00:09.02]one";
    let l = Lyrics { synced: true, lines: parse_lrc(lrc), ..Default::default() };
    let l = unsync_flat(l);
    assert!(l.synced);
    assert_eq!(l.lines[2].time_ms, Some(9020));
}

#[test]
fn search_title_drops_asides_and_suffixes() {
    assert_eq!(
        search_title("Bad Apple／ Lizz Robinett (English Cover) | Lyrics/Lyric Video [English]"),
        "Bad Apple／ Lizz Robinett"
    );
    assert_eq!(search_title("【MV】 我的驕傲 （Official Video）"), "我的驕傲");
    assert_eq!(search_title("Shape of You"), "Shape of You");
    assert_eq!(search_title("(Intro)"), "");
}

#[test]
fn lrc_mux_combines_lines_and_word_sources() {
    let primary = vec![LyricLine::simple(Some(10000), "Hello world".into())];
    let word_source = vec![LyricLine {
        time_ms: Some(10100),
        end_time_ms: Some(14000),
        text: "Hello world".into(),
        words: Some(vec![LyricWord {
            text: "Hello ".into(),
            start_ms: 10100,
            end_ms: 12000,
            bg: false,
        }]),
        translation: Some("Halo dunia".into()),
        ..Default::default()
    }];
    let muxed = lrc_mux(primary, word_source);
    assert_eq!(muxed.len(), 1);
    assert!(muxed[0].words.is_some());
    assert_eq!(muxed[0].translation.as_deref(), Some("Halo dunia"));
}

/// Are the external providers still alive? Hits them all for real, so it is NOT in the default
/// run (context/17: network tests are opt-in, or `cargo test` fails offline):
///   cargo test -p limusic-app --lib -- --ignored --nocapture
///
/// This exists because a provider that is *broken* and a provider that simply *has no lyrics
/// for this track* both return `Ok(None)`, and nothing else in the chain can tell them apart:
/// each one just falls through to the next. Netease and Kugou both shipped in PR #13 querying
/// endpoints that answered an error for every track, and stayed unnoticed for exactly that
/// reason. Run this after touching a provider, and whenever lyrics quietly get worse.
///
/// **Read the output, don't just trust the pass.** It fails only when *every* provider is
/// silent, because a single "no hit" is not proof of breakage: these are third-party
/// catalogues, they drop tracks, and Kugou in particular throttles by IP and answers
/// `total: 0` to everything for a while rather than returning an error. A provider that is
/// genuinely dead prints "no hit" on every track you try, run after run.
#[tokio::test]
#[ignore = "hits the live lyrics APIs"]
async fn providers_are_alive() {
    let req = LyricsRequest {
        video_id: "test".into(),
        title: "Shape of You".into(),
        artists: "Ed Sheeran".into(),
        album: None,
        duration: Some(233.0),
        searched: false,
    };
    let mut alive = 0;
    for (name, hit) in [
        ("LyricsPlus", lyricsplus_get(&req).await),
        ("Lrc.Red", lrcred_get(&req).await),
        ("Netease Cloud Music", netease_get(&req).await),
        ("QQ Music", qqmusic_get(&req).await),
        ("Kugou", kugou_get(&req).await),
    ] {
        match hit {
            Ok(Some(l)) => {
                let words = l.lines.iter().any(|l| l.words.is_some());
                println!("{name}: {} lines, synced={}, words={words}", l.lines.len(), l.synced);
                assert_eq!(l.source, name);
                assert!(!l.lines.is_empty());
                alive += 1;
            }
            Ok(None) => println!("{name}: NO HIT"),
            Err(e) => println!("{name}: ERROR {e}"),
        }
    }
    assert!(alive > 0, "no lyrics from any provider (offline?)");

    // Lrc.Red's word timings come in its own LRC dialect, and the karaoke sweep renders
    // nothing without them. Checked here rather than in its own test: a second live test runs
    // concurrently with this one, and the added latency alone was enough to trip another
    // provider's 8s timeout and fail the run.
    let lrcred = lrcred_get(&req).await.unwrap().expect("Lrc.Red hit");
    assert!(lrcred.lines.iter().any(|l| l.words.is_some()));

    // #329: neither title matches an LRCLIB track name, so only the free-text retries find
    // them. The second is what YouTube Music actually sends for a fan lyric video.
    for (title, artists) in [
        ("Bad Apple!! (Lizz Robinett English Cover)", "Lizz Robinett"),
        (
            "Bad Apple／ Lizz Robinett (English Cover) | Lyrics/Lyric Video [English]",
            "Lyrics Radio",
        ),
    ] {
        let cover = LyricsRequest {
            video_id: "test".into(),
            title: title.into(),
            artists: artists.into(),
            album: None,
            duration: Some(283.0),
            searched: false,
        };
        let hit = lrclib_search(&cover).await.unwrap().expect("LRCLIB free-text hit");
        assert!(hit.has_synced(), "{title}");
    }
}

#[test]
fn lyrics_of_a_longer_cut_are_not_highlighted() {
    let long = |offset_ms| Lyrics {
        synced: true,
        provider: "lyricsplus".into(),
        offset_ms,
        lines: parse_lrc("[00:02.00]one\n[02:50.00]two"),
        ..Default::default()
    };
    let mut l = long(0);
    assert!(picking::off_cut(&mut l, Some(62.0)));
    assert!(!l.synced && l.unaligned);
    // Lined up by hand, or a track that long: left alone.
    assert!(!picking::off_cut(&mut long(-60_000), Some(62.0)));
    assert!(!picking::off_cut(&mut long(0), Some(175.0)));
}

#[test]
fn netease_word_lyrics_keep_absolute_times_and_brackets() {
    let yrc = "{\"t\":0,\"c\":[]}\n\
        [1000,900](1000,400,0)I've (1400,500,0)been\n\
        [2000,500](2000,500,0)tryna (call)\n\
        [3000,500](3000,500,0)on\n\
        [4000,500](4000,500,0)my\n";
    let mut lines = parse_yrc(yrc);
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[0].text, "I've been");
    let w = &lines[0].words.as_ref().unwrap()[1];
    assert_eq!((w.start_ms, w.end_ms), (1400, 1900));
    assert_eq!(lines[1].text, "tryna (call)");
    let near = |ms| LyricLine::simple(Some(ms), "arti".into());
    translate_near(&mut lines, &[near(1200)]);
    assert_eq!(lines[0].translation.as_deref(), Some("arti"));
    assert_eq!(lines[1].translation, None);
}
