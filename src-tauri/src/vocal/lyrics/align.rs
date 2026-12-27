//! A music video YouTube gives no segment map for: find how far the song's lyrics are from the
//! video by reading the video's own captions.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use super::{Lyrics, LyricsRequest};
use crate::state::AppState;

/// A line and when it starts, in ms.
pub(super) type Timed<'a> = (u64, &'a str);

/// Offsets this close count as the same one.
const SAME_MS: i64 = 900;
/// Fewer lines agreeing than this is chance.
const AGREE: usize = 4;
/// A video this close to the song's length is taken to be on its timing.
const SAME_LENGTH_SECS: f64 = 3.0;
/// Caption tracks tried before giving up.
const TRACKS: usize = 4;
const REMEMBERED: usize = 32;

/// Letters and digits only, lowercased, as neighbouring pairs: works for scripts without spaces.
fn pairs(text: &str) -> Vec<(char, char)> {
    let c: Vec<char> =
        text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    c.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Whether a caption is where this line starts: it holds the line, or it is the line's first half.
fn starts_line(cue: &[(char, char)], line: &[(char, char)]) -> bool {
    let has: HashSet<_> = cue.iter().collect();
    let held = line.iter().filter(|p| has.contains(p)).count();
    if held * 10 >= line.len() * 7 {
        return true;
    }
    let of_line: HashSet<_> = line.iter().collect();
    let in_line = cue.iter().filter(|p| of_line.contains(p)).count();
    cue.len() * 10 >= line.len() * 4 && in_line * 10 >= cue.len() * 8 && cue.first() == line.first()
}

/// From this lyric time on, the video sings this many ms later.
pub(super) type Part = (u64, i64);

/// A matched line counts this much for staying on a shift, and changing shift costs `SWITCH`: a
/// new part has to win at least `AGREE` lines to be worth it.
const HIT: i32 = 2;
const SWITCH: i32 = 7;

/// The shift that the most different lines share, and those lines.
fn densest(found: &[(i64, usize)]) -> (i64, HashSet<usize>) {
    let (mut from, mut best) = (0, (0, 0, 0));
    let mut inside: HashMap<usize, usize> = HashMap::new();
    for to in 0..found.len() {
        *inside.entry(found[to].1).or_default() += 1;
        while found[to].0 - found[from].0 > SAME_MS {
            let count = inside.get_mut(&found[from].1).expect("counted on the way in");
            *count -= 1;
            if *count == 0 {
                inside.remove(&found[from].1);
            }
            from += 1;
        }
        if inside.len() > best.0 {
            best = (inside.len(), from, to);
        }
    }
    let (_, from, to) = best;
    let lines = found.get(from..=to).unwrap_or_default().iter().map(|f| f.1).collect();
    (found.get((from + to) / 2).map_or(0, |f| f.0), lines)
}

/// Where the video sings the lyrics, as shifts from their own times: one for a video with only an
/// intro, more where it pauses or cuts partway. `None` when the captions don't agree: a wrong
/// shift is worse than none.
pub(super) fn offsets(lyrics: &[Timed], captions: &[Timed]) -> Option<Vec<Part>> {
    let cues: Vec<_> =
        captions.iter().map(|&(at, t)| (at as i64, pairs(t))).filter(|c| !c.1.is_empty()).collect();
    // (offset, line)
    let mut found: Vec<(i64, usize)> = Vec::new();
    let mut usable = 0;
    for (n, &(at, text)) in lyrics.iter().enumerate() {
        let line = pairs(text);
        // "oh", "yeah": too short to say anything about where it is.
        if line.len() < 7 {
            continue;
        }
        usable += 1;
        found.extend(
            cues.iter().filter(|(_, c)| starts_line(c, &line)).map(|(cue, _)| (cue - at as i64, n)),
        );
    }
    found.sort_unstable();
    let mut matched: Vec<usize> = found.iter().map(|f| f.1).collect();
    matched.sort_unstable();
    matched.dedup();

    // The shifts worth considering: the commonest, then the commonest among the lines left over.
    let (mut shifts, mut left) = (Vec::new(), found.clone());
    while shifts.len() < 4 {
        let (shift, lines) = densest(&left);
        if lines.len() < AGREE {
            break;
        }
        shifts.push(shift);
        left.retain(|f| !lines.contains(&f.1));
    }
    if shifts.is_empty() {
        return None;
    }
    let hits = |line: usize, shift: i64| {
        found.iter().any(|f| f.1 == line && (f.0 - shift).abs() <= SAME_MS)
    };

    // The best way through the lines, in order, changing shift as seldom as it pays to.
    let mut score = vec![0i32; shifts.len()];
    let mut back: Vec<Vec<usize>> = Vec::with_capacity(matched.len());
    for &line in &matched {
        let best = (0..shifts.len()).max_by_key(|&k| score[k]).expect("not empty");
        let top = score[best];
        let from = (0..shifts.len())
            .map(|k| {
                let stay = back.is_empty() || score[k] >= top - SWITCH;
                let was = if stay { k } else { best };
                score[k] = score[k].max(top - SWITCH);
                if hits(line, shifts[k]) {
                    score[k] += HIT;
                }
                was
            })
            .collect();
        back.push(from);
    }
    let mut k = (0..shifts.len()).max_by_key(|&k| score[k]).expect("not empty");
    let mut path = vec![0; matched.len()];
    for i in (0..matched.len()).rev() {
        path[i] = k;
        k = back[i][k];
    }

    // (shift index, first line that hits it, lines that hit it)
    let mut runs: Vec<(usize, usize, usize)> = Vec::new();
    for (i, &line) in matched.iter().enumerate() {
        let hit = hits(line, shifts[path[i]]);
        match runs.last_mut() {
            Some(run) if run.0 == path[i] => {
                if hit && run.2 == 0 {
                    run.1 = line;
                }
                run.2 += usize::from(hit);
            }
            _ => runs.push((path[i], line, usize::from(hit))),
        }
    }
    let agree: usize = runs.iter().map(|r| r.2).sum();
    // Half of what was found, and a fair share of the song.
    let sure =
        runs.iter().all(|r| r.2 >= AGREE) && agree * 2 >= matched.len() && agree * 5 >= usable;
    if !sure {
        return None;
    }
    let parts: Vec<Part> = runs
        .iter()
        .enumerate()
        .map(|(n, &(k, line, _))| (if n == 0 { 0 } else { lyrics[line].0 }, shifts[k]))
        .collect();
    // A cut may not put a line before the one ahead of it.
    let times: Vec<u64> = lyrics.iter().map(|l| shifted(&parts, l.0)).collect();
    times.windows(2).all(|w| w[0] <= w[1]).then_some(parts)
}

/// A lyric time on the video.
fn shifted(parts: &[Part], ms: u64) -> u64 {
    let by = parts.iter().rev().find(|p| p.0 <= ms).map_or(0, |p| p.1);
    ms.saturating_add_signed(by)
}

/// The video's lyrics when YouTube says nothing about where they fall (no segment map): moved by
/// what its captions show. Failing that, for a video clearly longer or shorter than `song`, the
/// times are marked as not to be trusted rather than highlighted wrong.
pub(super) async fn fit_video(
    state: &AppState,
    video: &LyricsRequest,
    song: Option<LyricsRequest>,
    mut lyrics: Lyrics,
) -> Lyrics {
    if let Some(parts) = video_offsets(state, &video.video_id, &lyrics).await {
        return super::retime(lyrics, |ms| shifted(&parts, ms));
    }
    let Some(mut song) = song else { return lyrics };
    let mut video = video.clone();
    let _ = super::resolve(state, &mut video).await;
    let _ = super::resolve(state, &mut song).await;
    if let (Some(v), Some(s)) = (video.duration, song.duration) {
        if (v - s).abs() > SAME_LENGTH_SECS {
            lyrics.synced = false;
            lyrics.unaligned = true;
        }
    }
    lyrics
}

/// How far the video is from the lyrics' times, read from its captions. Remembered for the run:
/// the prefetch and the view both ask.
async fn video_offsets(state: &AppState, video_id: &str, lyrics: &Lyrics) -> Option<Vec<Part>> {
    type Seen = Vec<(String, Option<Vec<Part>>)>;
    static SEEN: Mutex<Seen> = Mutex::new(Vec::new());
    let timed: Vec<Timed> =
        lyrics.lines.iter().filter_map(|l| Some((l.time_ms?, l.text.as_str()))).collect();
    let key = format!("{video_id}:{}:{:?}", timed.len(), timed.first());
    if let Some((_, by)) = SEEN.lock().unwrap().iter().find(|(k, _)| *k == key) {
        return by.clone();
    }
    // The one client whose caption links still answer (checked 2026-12-27).
    let client = state.clients.get("IOS")?;
    // An error here is not remembered: offline now is not "no captions".
    let player = state.it.player(client, video_id, None, None, None).await.ok()?;
    let mut tracks = player
        .captions
        .as_ref()
        .and_then(|c| c.pointer("/playerCaptionsTracklistRenderer/captionTracks"))
        .and_then(|t| t.as_array())
        .cloned()
        .unwrap_or_default();
    // Written captions before the machine's.
    tracks.sort_by_key(|t| t["kind"] == "asr");
    let mut by = None;
    for url in tracks.iter().filter_map(|t| t["baseUrl"].as_str()).take(TRACKS) {
        // The link comes out of a server's answer: only YouTube is ever asked.
        if !url.starts_with("https://www.youtube.com/") {
            continue;
        }
        let answer = crate::http::client().get(format!("{url}&fmt=json3")).send().await.ok()?;
        let Ok(body) = answer.json::<serde_json::Value>().await else { continue };
        let cues = cues(&body);
        let cues: Vec<Timed> = cues.iter().map(|(at, t)| (*at, t.as_str())).collect();
        by = offsets(&timed, &cues);
        if by.is_some() {
            break;
        }
    }
    let mut seen = SEEN.lock().unwrap();
    if seen.len() >= REMEMBERED {
        seen.remove(0);
    }
    seen.push((key, by.clone()));
    by
}

/// YouTube's `json3` captions as timed text.
fn cues(body: &serde_json::Value) -> Vec<(u64, String)> {
    let events = body["events"].as_array().map(Vec::as_slice).unwrap_or_default();
    events
        .iter()
        .filter_map(|e| {
            let text: String =
                e["segs"].as_array()?.iter().filter_map(|s| s["utf8"].as_str()).collect();
            Some((e["tStartMs"].as_u64()?, text)).filter(|(_, t)| !t.trim().is_empty())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SONG: [(u64, &str); 8] = [
        (10_000, "The rain is falling on the window"),
        (14_000, "I keep the light on for you"),
        (18_000, "Nobody walks these streets at night"),
        (22_000, "Come home before the morning"),
        (26_000, "Oh"),
        (30_000, "Come home before the morning"),
        (34_000, "The harbour sleeps without a sound"),
        (38_000, "I count the boats that never came"),
    ];

    fn video(shift: i64) -> Vec<(u64, &'static str)> {
        SONG.iter().map(|&(at, t)| ((at as i64 + shift) as u64, t)).collect()
    }

    #[test]
    fn json3_keeps_timed_text_only() {
        let body = serde_json::json!({ "events": [
            { "tStartMs": 0, "wWinId": 1 },
            { "tStartMs": 1200, "segs": [{ "utf8": "hello " }, { "utf8": "there" }] },
            { "tStartMs": 2000, "segs": [{ "utf8": "\n" }] },
        ]});
        assert_eq!(cues(&body), vec![(1200, "hello there".to_string())]);
    }

    #[test]
    fn an_intro_is_found() {
        assert_eq!(offsets(&SONG, &video(27_500)), Some(vec![(0, 27_500)]));
    }

    #[test]
    fn captions_that_add_punctuation_and_split_lines_still_match() {
        let cues = [
            (15_000, "♪ The rain is falling, on the window! ♪"),
            (19_200, "I keep the light on"),
            (20_500, "for you"),
            (23_100, "Nobody walks these streets at night."),
            (26_900, "(Come home before the morning)"),
            (39_000, "The harbour sleeps without a sound"),
        ];
        let got = offsets(&SONG, &cues).expect("five lines agree")[0].1;
        assert!((4_900..=5_200).contains(&got), "{got}");
    }

    #[test]
    fn captions_of_something_else_say_nothing() {
        let cues = [(1_000, "Welcome back to the channel"), (4_000, "today we are cooking rice")];
        assert_eq!(offsets(&SONG, &cues), None);
    }

    #[test]
    fn a_pause_partway_gets_its_own_shift() {
        let song: Vec<(u64, String)> = [
            "harbour", "lantern", "orchard", "compass", "thunder", "meadows", "violins", "pilgrim",
            "glacier", "saffron",
        ]
        .iter()
        .enumerate()
        .map(|(n, w)| (10_000 + 4_000 * n as u64, format!("{w} {w} tonight")))
        .collect();
        let song: Vec<Timed> = song.iter().map(|(at, t)| (*at, t.as_str())).collect();
        let cues: Vec<Timed> = song
            .iter()
            .enumerate()
            .map(|(n, &(at, t))| (at + if n < 5 { 5_000 } else { 25_000 }, t))
            .collect();
        assert_eq!(offsets(&song, &cues), Some(vec![(0, 5_000), (30_000, 25_000)]));
    }

    #[test]
    fn a_break_halfway_is_not_forced_onto_one_shift() {
        let mut cues = video(5_000);
        for c in &mut cues[4..] {
            c.0 += 20_000;
        }
        // Three lines before the break and three after: neither side is enough on its own.
        cues.remove(3);
        assert_eq!(offsets(&SONG, &cues), None);
    }

    #[test]
    fn scripts_without_spaces_match() {
        let song = [
            (1_000, "窓を打つ雨の音が聞こえる"),
            (5_000, "君のために灯りを消さない"),
            (9_000, "夜の通りには誰も歩かない"),
            (13_000, "朝が来る前に帰っておいで"),
            (17_000, "港は音もなく眠っている"),
        ];
        let cues: Vec<_> = song.iter().map(|&(at, t)| (at + 3_000, t)).collect();
        assert_eq!(offsets(&song, &cues), Some(vec![(0, 3_000)]));
    }
}
