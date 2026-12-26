//! Genius and lyrics.ovh, the plain-text fallbacks.

use super::*;

// --- Genius (plain text, last resort) --------------------------------------------------------
//
// Unofficial, no key: `genius.com/api/search/song?q=` for the song's page url, then that page's
// HTML, same shapes liner measured on the live service (`docs/SOURCES.md`, `genius.ts`). There is
// no timing anywhere in it, so this only ever produces a plain lyric (never `synced`), and it sits
// last in `PROVIDERS` so a synced source from anything above always wins. The page's layout is
// Genius's own and can change without notice: a failed scrape reads as "no lyrics", not an error.

/// Search for the song, and the url of the first complete, plain lyrics page that answers for it
/// (`genius.com/<slug>` with no query or fragment — never an arbitrary redirect through a search
/// answer).
pub(super) async fn genius_search_url(
    req: &LyricsRequest,
) -> Result<Option<String>, reqwest::Error> {
    let query = format!("{} {}", req.artists, req.title);
    let found = get_json(
        crate::http::client()
            .get("https://genius.com/api/search/song")
            .query(&[("q", query.as_str())])
            .header("User-Agent", LRCLIB_UA)
            .timeout(Duration::from_secs(8)),
    )
    .await?;
    Ok(found
        .pointer("/response/sections")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter(|s| s.get("type").and_then(|t| t.as_str()) == Some("song"))
        .filter_map(|s| s.get("hits")?.as_array())
        .flatten()
        .filter_map(|h| h.get("result"))
        .filter(|r| title_fits(&req.title, r.get("title").and_then(|v| v.as_str())))
        .find(|r| {
            r.get("lyrics_state").and_then(|v| v.as_str()) == Some("complete")
                && r.get("url").and_then(|v| v.as_str()).is_some_and(|u| {
                    u.starts_with("https://genius.com/") && !u.contains(['?', '#'])
                })
        })
        .and_then(|r| r.get("url")?.as_str())
        .map(str::to_owned))
}

pub(super) async fn genius_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let Some(url) = genius_search_url(req).await? else { return Ok(None) };
    let html = crate::http::client()
        .get(&url)
        .header("User-Agent", LRCLIB_UA)
        .timeout(Duration::from_secs(8))
        .send()
        .await?
        .text()
        .await?;
    let Some(text) = genius_extract(&html).and_then(|t| genius_clean(&t)) else {
        return Ok(None);
    };
    Ok(from_parsed("Genius", text.lines().map(|l| LyricLine::simple(None, l.to_owned())).collect()))
}

/// The raw text of every `<div data-lyrics-container="true">` block on the page, `<br>` and the
/// markup inside turned into text by [`genius_block_text`]. No DOM here: Genius nests other
/// `<div>`s (annotations, a header) inside the container, so depth is tracked by hand rather than
/// with a regex, which cannot match balanced tags. `None` when the page has no such block at all.
pub(super) fn genius_extract(html: &str) -> Option<String> {
    if html.is_empty() || html.len() > 3_000_000 {
        return None;
    }
    const MARK: &str = "data-lyrics-container=\"true\"";
    let mut out = String::new();
    let mut rest = html;
    while let Some(at) = rest.find(MARK) {
        let Some(open) = rest[..at].rfind("<div") else { break };
        let Some(gt) = rest[open..].find('>') else { break };
        let body_start = open + gt + 1;
        let bytes = rest.as_bytes();
        let mut depth = 1i32;
        let mut i = body_start;
        let mut close_at = None;
        while i < bytes.len() {
            if bytes[i..].starts_with(b"<div") {
                depth += 1;
                i += 4;
            } else if bytes[i..].starts_with(b"</div>") {
                depth -= 1;
                if depth == 0 {
                    close_at = Some(i);
                    i += 6;
                    break;
                }
                i += 6;
            } else {
                i += 1;
            }
        }
        let Some(close_at) = close_at else { break };
        out.push_str(&genius_block_text(&rest[body_start..close_at]));
        out.push('\n');
        rest = &rest[i..];
    }
    (!out.trim().is_empty()).then_some(out)
}

/// One lyrics container's text: its header block (`data-exclude-from-selection="true"`) and any
/// `<script>`/`<style>`/`<svg>`/`<button>` dropped, `<br>` turned into a line break, every other
/// tag stripped, HTML entities decoded. Mirrors `extractGeniusLyrics` in liner's `genius.ts`
/// minus the DOM: good enough for Genius's own fairly flat markup (lines, the odd `<a>`
/// annotation link, `<i>`/`<b>` emphasis) inside one container.
pub(super) fn genius_block_text(html: &str) -> String {
    use std::sync::LazyLock;
    static EXCLUDED: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?is)<div[^>]*data-exclude-from-selection="true"[^>]*>.*?</div>"#)
            .unwrap()
    });
    static DROP_TAG: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            // No backreferences in `regex`, so one alternative per tag.
            r"(?is)<script\b[^>]*>.*?</script>|<style\b[^>]*>.*?</style>|<svg\b[^>]*>.*?</svg>|<button\b[^>]*>.*?</button>",
        )
        .unwrap()
    });
    static BR: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?i)<br\s*/?>").unwrap());
    static TAG: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"<[^>]+>").unwrap());

    let s = EXCLUDED.replace_all(html, "");
    let s = DROP_TAG.replace_all(&s, "");
    let s = BR.replace_all(&s, "\n");
    let s = TAG.replace_all(&s, "");
    decode_xml_entities(&s).replace('\u{a0}', " ")
}

/// Drop section headers (`[Verse 1]`), Genius's own ad/widget noise, and collapse the stanza gaps
/// left behind; `None` when what's left reads as "not released yet" or an instrumental, or is too
/// short to be a real lyric (same thresholds as liner's `extractGeniusLyrics`).
pub(super) fn genius_clean(text: &str) -> Option<String> {
    use std::sync::LazyLock;
    static HEADER: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^\[[^\]]*\]$").unwrap());
    static NOISE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)^(you might also like|see .+ live|get tickets as low as .*|\d*embed)$",
        )
        .unwrap()
    });
    static GAPS: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\n{3,}").unwrap());

    let unix = text.replace('\r', "");
    let joined = unix
        .lines()
        .map(str::trim)
        .filter(|l| !HEADER.is_match(l) && !NOISE.is_match(l))
        .collect::<Vec<_>>()
        .join("\n");
    let cleaned = GAPS.replace_all(&joined, "\n\n").trim().to_owned();
    let lower = cleaned.to_lowercase();
    if lower.contains("lyrics for this song have yet to be released")
        || lower.contains("this song is an instrumental")
    {
        return None;
    }
    let sung = cleaned.lines().filter(|l| !l.trim().is_empty()).count();
    if cleaned.len() < 40 || sung < 4 {
        return None;
    }
    Some(cleaned)
}

// --- lyrics.ovh (plain text, last resort) ----------------------------------------------------

/// Free, keyless, community-run plain text API. Asked last, same role as Genius above: a miss or
/// an empty body both read as "no lyrics", and its answers never carry a timing.
pub(super) async fn lyricsovh_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    #[derive(Deserialize)]
    struct OvhResp {
        lyrics: Option<String>,
    }
    let url = format!(
        "https://api.lyrics.ovh/v1/{}/{}",
        urlencoding::encode(&req.artists),
        urlencoding::encode(&req.title)
    );
    let resp = crate::http::client()
        .get(url)
        .header("User-Agent", LRCLIB_UA)
        .timeout(Duration::from_secs(8))
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let body: OvhResp = resp.error_for_status()?.json().await?;
    let Some(text) = body.lyrics.filter(|t| !t.trim().is_empty()) else { return Ok(None) };
    let lines: Vec<LyricLine> = text
        .replace("\r\n", "\n")
        .lines()
        .map(|l| LyricLine::simple(None, l.trim_end().to_owned()))
        .collect();
    Ok(from_parsed("lyrics.ovh", lines))
}
