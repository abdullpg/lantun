//! Headphone profiles from AutoEq (github.com/jaakkopasanen/AutoEq, MIT). Two requests, both to
//! `raw.githubusercontent.com` and both only on a click: the list of profiles, kept on disk, and
//! the one `ParametricEQ.txt` picked. Searching the list happens in the UI, so what the user types
//! never leaves the computer.

use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use reqwest::Url;
use serde::Serialize;

const HOST: &str = "raw.githubusercontent.com";
const ROOT: &str = "/jaakkopasanen/AutoEq/master/results/";
const CACHE: &str = "autoeq-index.md";
/// The list is about 850 KB today.
const INDEX_MAX_BYTES: usize = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, PartialEq, Serialize)]
pub struct Entry {
    name: String,
    /// Who measured it, and on which rig.
    source: String,
    /// The profile's folder under `results/`, percent-encoded as the list has it.
    path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    entries: Vec<Entry>,
    /// Unix seconds of the download.
    fetched_at: u64,
}

/// Lines of `results/INDEX.md`: `- [Name](./source/rig/Name) by source on rig`.
fn parse_index(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let (name, rest) = line.trim_end().strip_prefix("- [")?.split_once("](./")?;
            let (path, source) = rest.rsplit_once(") by ")?;
            profile_url(path)?;
            Some(Entry { name: name.into(), source: source.into(), path: path.into() })
        })
        .collect()
}

/// A segment as the list writes one: URL-safe characters and `%XX`, never a way out of its folder.
fn safe_segment(segment: &str) -> bool {
    let mut bytes = segment.bytes();
    let mut decoded = Vec::new();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let mut hex = || bytes.next().and_then(|h| char::from(h).to_digit(16));
            let (Some(high), Some(low)) = (hex(), hex()) else { return false };
            decoded.push((high * 16 + low) as u8);
        } else if b.is_ascii_alphanumeric() || b"!$&'()*+,;=-._~@".contains(&b) {
            decoded.push(b);
        } else {
            return false;
        }
    }
    !matches!(decoded.as_slice(), b"" | b"." | b"..")
        && !decoded.iter().any(|b| matches!(b, b'/' | b'\\' | b'%') || b.is_ascii_control())
}

/// Where a profile's `ParametricEQ.txt` is; `None` for anything but `source/rig/name`.
fn profile_url(path: &str) -> Option<Url> {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() != 3 || path.len() > 512 || !parts.iter().all(|p| safe_segment(p)) {
        return None;
    }
    allowed(&format!("https://{HOST}{ROOT}{path}/{}%20ParametricEQ.txt", parts[2]))
}

/// The one door out: https, that host, under `results/`.
fn allowed(url: &str) -> Option<Url> {
    Url::parse(url).ok().filter(|u| {
        u.scheme() == "https"
            && u.host_str() == Some(HOST)
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
            && u.path().starts_with(ROOT)
    })
}

async fn get(url: Url, max: usize) -> Result<String, String> {
    let mut response = crate::http::client_no_redirect()?
        .get(url)
        .header(reqwest::header::USER_AGENT, "Limusic")
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    // A redirect is not followed, so it ends here too.
    if response.status() != reqwest::StatusCode::OK {
        return Err(format!("GitHub answered {}", response.status()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.without_url().to_string())? {
        if body.len() + chunk.len() > max {
            return Err("The download is too large".into());
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|_| "The download is not text".into())
}

fn cached(file: &Path) -> Option<Index> {
    let entries = parse_index(&std::fs::read_to_string(file).ok()?);
    let modified = std::fs::metadata(file).and_then(|m| m.modified()).ok()?;
    let fetched_at = modified.duration_since(UNIX_EPOCH).ok()?.as_secs();
    (!entries.is_empty()).then_some(Index { entries, fetched_at })
}

/// The saved list; downloaded with `refresh`, or when there is none.
pub async fn index(dir: &Path, refresh: bool) -> Result<Index, String> {
    let file = dir.join(CACHE);
    if !refresh {
        if let Some(index) = cached(&file) {
            return Ok(index);
        }
    }
    let url = allowed(&format!("https://{HOST}{ROOT}INDEX.md")).ok_or("Bad address")?;
    let text = get(url, INDEX_MAX_BYTES).await?;
    // Something that is not the list must not replace a good copy.
    if parse_index(&text).is_empty() {
        return Err("The headphone list could not be read".into());
    }
    let tmp = file.with_extension("tmp");
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&tmp, &text))
        .and_then(|()| std::fs::rename(&tmp, &file))
        .map_err(|e| e.to_string())?;
    cached(&file).ok_or_else(|| "The headphone list could not be saved".into())
}

pub async fn fetch_eq(path: &str) -> Result<player::EqConfig, String> {
    let url = profile_url(path).ok_or("Not an AutoEq profile")?;
    player::parse_apo(&get(url, player::APO_MAX_BYTES).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines as `results/INDEX.md` had them on 2026-12-07.
    const INDEX: &str = "# Index
This is a list of all equalization profiles. Target is in parentheses if there are results with multiple targets
from the same source.

- [1Custom SA02](./crinacle/711%20in-ear/1Custom%20SA02) by crinacle on 711
- [1MORE Aero (ANC Off)](./HypetheSonics/GRAS%20RA0045%20in-ear/1MORE%20Aero%20(ANC%20Off)) by HypetheSonics on GRAS RA0045
- [1MORE ComfoBuds Mini](./DHRME/in-ear/1MORE%20ComfoBuds%20Mini) by DHRME
- [A\u{fc}R Audio Aure](./Kazi/in-ear/A%C3%BCR%20Audio%20Aure) by Kazi
";

    #[test]
    fn reads_the_real_list_lines() {
        let entries = parse_index(INDEX);
        assert_eq!(entries.len(), 4);
        assert_eq!(
            (entries[1].name.as_str(), entries[1].source.as_str()),
            ("1MORE Aero (ANC Off)", "HypetheSonics on GRAS RA0045")
        );
        assert_eq!(
            profile_url(&entries[1].path).unwrap().as_str(),
            "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results/HypetheSonics/GRAS%20RA0045%20in-ear/1MORE%20Aero%20(ANC%20Off)/1MORE%20Aero%20(ANC%20Off)%20ParametricEQ.txt"
        );
        assert!(parse_index("<html>captive portal</html>").is_empty());
        assert!(parse_index("- [x](./../../secret) by y").is_empty());
    }

    #[test]
    fn nothing_leaves_the_results_folder_of_one_host() {
        for bad in [
            "",
            "a/b",
            "a/b/c/d",
            "a/../c",
            "a/%2e%2E/c",
            "a/b%2Fc/d",
            "a/b%5Cc/d",
            "a/%252e%252e/c",
            "a/b/c?x=1",
            "a/b/c#x",
            "a/b/c d",
            "a/b/%zz",
            "a\\b/c/d",
            "//evil.example/a",
        ] {
            assert!(profile_url(bad).is_none(), "{bad}");
        }
        for bad in [
            "http://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results/x",
            "https://evil.example/jaakkopasanen/AutoEq/master/results/x",
            "https://raw.githubusercontent.com.evil.example/jaakkopasanen/AutoEq/master/results/x",
            "https://user@raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results/x",
            "https://raw.githubusercontent.com/other/repo/master/results/x",
        ] {
            assert!(allowed(bad).is_none(), "{bad}");
        }
    }

    #[tokio::test]
    async fn a_saved_list_is_used_without_the_network() {
        let dir = std::env::temp_dir().join(format!("limusic-autoeq-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(CACHE), INDEX).unwrap();
        let got = index(&dir, false).await.unwrap();
        assert_eq!(got.entries.len(), 4);
        assert!(got.fetched_at > 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The real thing, by hand: `cargo test --lib autoeq -- --ignored`.
    #[tokio::test]
    #[ignore = "network"]
    async fn downloads_the_list_and_a_profile() {
        let dir = std::env::temp_dir().join(format!("limusic-autoeq-net-{}", std::process::id()));
        let got = index(&dir, true).await.unwrap();
        println!("{} profiles", got.entries.len());
        let eq = fetch_eq(&got.entries[1].path).await.unwrap();
        assert!(eq.on && !eq.bands.is_empty() && eq.preamp < 0.0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
