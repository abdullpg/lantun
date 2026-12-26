//! Scoring YouTube Music results against a Spotify track.

use super::*;

// --- matching ------------------------------------------------------------------------------------

/// At or above: taken without a second look.
pub(super) const MATCHED: f64 = 0.80;
/// At or above: taken as a best guess, and listed for review.
pub(super) const CHECK: f64 = 0.55;

/// Words in a title's dressing that make it a different recording, so both sides have to agree on
/// them. "Remastered", "radio edit", "mono" and the like are the same song and stay out.
pub(super) const VERSIONS: &[&str] = &[
    "live",
    "acoustic",
    "remix",
    "instrumental",
    "karaoke",
    "cover",
    "demo",
    "sped",
    "slowed",
    "reverb",
    "nightcore",
    "8d",
    "acapella",
    "cappella",
    "unplugged",
    "orchestral",
    "piano",
    "lofi",
    "extended",
    "reprise",
    "taylors",
];

/// Lowercase, accents off, apostrophes gone ("don't" is "dont"), `&` as "and", anything else that
/// isn't a letter or digit as a space. Letters of every script survive.
pub(crate) fn norm(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.nfkd() {
        match c {
            _ if is_combining_mark(c) => {}
            '\'' | '\u{2019}' | '`' => {}
            '&' => out.push_str(" and "),
            _ if c.is_alphanumeric() => out.extend(c.to_lowercase()),
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The title without its dressing, and the dressing: bracketed parts, a Spotify-style
/// " - 2011 Remaster" tail and a bare "feat. X" tail. Both as written, not normalized.
pub(super) fn strip_dressing(title: &str) -> (String, String) {
    let mut base = String::new();
    let mut dressing = String::new();
    let mut depth = 0u32;
    for c in title.chars() {
        match c {
            '(' | '[' | '{' => {
                depth += 1;
                dressing.push(' ');
            }
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                dressing.push(' ');
            }
            _ if depth > 0 => dressing.push(c),
            _ => base.push(c),
        }
    }
    for sep in [" - ", " \u{2013} ", " \u{2014} "] {
        if let Some(i) = base.find(sep) {
            dressing.push(' ');
            dressing.push_str(&base[i + sep.len()..]);
            base.truncate(i);
        }
    }
    let feat = base.char_indices().filter(|(_, c)| *c == ' ').map(|(i, _)| i).find(|&i| {
        let word = base[i + 1..].split(' ').next().unwrap_or("").to_lowercase();
        matches!(word.trim_end_matches('.'), "feat" | "ft" | "featuring")
    });
    if let Some(i) = feat {
        dressing.push_str(&base[i..]);
        base.truncate(i);
    }
    let base = base.trim();
    // All dressing ("(Intro)"): the dressing is the title.
    if base.is_empty() {
        return (title.trim().to_owned(), String::new());
    }
    (base.to_owned(), dressing)
}

pub(super) fn versions(dressing: &str) -> Vec<&'static str> {
    let words = norm(dressing);
    let words: HashSet<&str> = words.split(' ').collect();
    VERSIONS.iter().copied().filter(|v| words.contains(v)).collect()
}

/// "3:45" or "1:02:03" in seconds.
pub(super) fn secs(d: &str) -> Option<f64> {
    d.split(':').try_fold(0.0, |acc, p| p.trim().parse::<f64>().ok().map(|n| acc * 60.0 + n))
}

/// How much of the source's artist list the candidate names. The first artist counts most; a
/// featured artist is looked for in the title too, which is where YouTube often puts one.
pub(super) fn artist_score(src: &[String], cand: &SongItem) -> f64 {
    let Some((first, rest)) = src.split_first() else {
        return 0.5;
    };
    let hay = format!(" {} {} ", norm(&cand.artists), norm(&cand.title));
    let pieces: Vec<String> =
        cand.artists.split([',', '&']).map(norm).filter(|p| !p.is_empty()).collect();
    let found = |a: &String| {
        let a = norm(a);
        !a.is_empty()
            && (hay.contains(&format!(" {a} "))
                || pieces.iter().any(|p| strsim::jaro_winkler(p, &a) >= 0.92))
    };
    let others = (!rest.is_empty())
        .then(|| rest.iter().filter(|a| found(a)).count() as f64 / rest.len() as f64);
    if found(first) {
        0.7 + 0.3 * others.unwrap_or(1.0)
    } else {
        // The order differs between the two (a collab listed the other way round): partial credit.
        0.35 * others.unwrap_or(0.0)
    }
}

pub(super) fn same_album(src: Option<&str>, cand: Option<&str>) -> bool {
    let (Some(a), Some(b)) = (src, cand) else {
        return false;
    };
    let (a, b) = (norm(&strip_dressing(a).0), norm(&strip_dressing(b).0));
    !a.is_empty() && !b.is_empty() && (a == b || a.contains(&b) || b.contains(&a))
}

pub(super) fn title_score(a: &str, b: &str) -> f64 {
    sorensen_dice(&norm(a), &norm(b))
}

/// strsim's Sørensen-Dice, counting the length in chars. strsim 0.11 takes its bigrams from chars
/// but divides by bytes, so a near match in Japanese, Korean or Cyrillic scored about a third.
pub(super) fn sorensen_dice(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().filter(|c| !c.is_whitespace()).collect();
    let b: Vec<char> = b.chars().filter(|c| !c.is_whitespace()).collect();
    if a == b {
        return 1.0;
    }
    if a.len() < 2 || b.len() < 2 {
        return 0.0;
    }
    let mut grams: HashMap<(char, char), usize> = HashMap::new();
    for w in a.windows(2) {
        *grams.entry((w[0], w[1])).or_default() += 1;
    }
    let mut shared = 0;
    for w in b.windows(2) {
        if let Some(n) = grams.get_mut(&(w[0], w[1])).filter(|n| **n > 0) {
            *n -= 1;
            shared += 1;
        }
    }
    (2 * shared) as f64 / (a.len() + b.len() - 2) as f64
}

/// How sure we are that `cand` is `src`, 0 to 1. Title, artists and duration carry it; the album
/// is a small bonus (a single and its album cut are the same song); a version word on one side
/// only (live, remix, sped up) is a heavy penalty, and so is a duration off by more than 20 s,
/// which is how a cover or an extended mix with the right name gives itself away.
pub fn score(src: &SourceTrack, cand: &SongItem) -> f64 {
    let (src_base, src_dressing) = strip_dressing(&src.title);
    let (cand_base, cand_dressing) = strip_dressing(&cand.title);
    let title = title_score(&src_base, &cand_base).max(title_score(&src.title, &cand.title));
    let mut num = 0.45 * title + 0.35 * artist_score(&src.artists, cand);
    let mut den = 0.8;
    let mut penalty = 0.0;
    if let (Some(ms), Some(c)) = (src.duration_ms, cand.duration.as_deref().and_then(secs)) {
        let off = (ms as f64 / 1000.0 - c).abs();
        num += 0.2 * (1.0 - (off - 3.0).max(0.0) / 17.0).max(0.0);
        den += 0.2;
        if off > 20.0 {
            penalty += 0.15;
        }
    }
    let mut s = num / den;
    if same_album(src.album.as_deref(), cand.album.as_deref()) {
        s += 0.05;
    }
    if versions(&src_dressing) != versions(&cand_dressing) {
        penalty += 0.35;
    }
    if src.explicit.is_some_and(|e| e != cand.explicit) {
        penalty += 0.04;
    }
    (s - penalty).clamp(0.0, 1.0)
}

/// What to type into the search box: the bare title, any version word (searching "Song" for
/// "Song (Live)" finds the studio cut), and the first artist.
pub(super) fn query(t: &SourceTrack) -> String {
    let (base, dressing) = strip_dressing(&t.title);
    let mut q = base;
    for v in versions(&dressing) {
        q.push(' ');
        q.push_str(v);
    }
    if let Some(a) = t.artists.first() {
        q.push(' ');
        q.push_str(a);
    }
    q
}

pub(super) fn rank(src: &SourceTrack, items: Vec<SongItem>, out: &mut Vec<(f64, SongItem)>) {
    for (i, c) in items.into_iter().enumerate() {
        if c.video_id.is_empty() || out.iter().any(|(_, o)| o.video_id == c.video_id) {
            continue;
        }
        // YouTube's own order breaks a near tie: its first answer is usually the canonical one.
        let s = score(src, &c) + if i == 0 { 0.02 } else { 0.0 };
        out.push((s.min(1.0), c));
    }
}

pub(super) fn album_score(want: &SavedAlbum, card: &BrowseItem) -> f64 {
    let title = title_score(&strip_dressing(&want.title).0, &strip_dressing(&card.title).0);
    let artist = norm(&want.artist);
    let by = !artist.is_empty()
        && format!(" {} ", norm(card.subtitle.as_deref().unwrap_or_default()))
            .contains(&format!(" {artist} "));
    0.7 * title + if by { 0.3 } else { 0.0 }
}
