//! Plugin lists without a server: each source is an `index.json` in a public repository. Nothing
//! is fetched until the listener asks.

use std::{collections::BTreeMap, path::Path};

use lantun_plugin_host::{self as host, index, Package};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::AppHandle;

use super::{blocking, read_json, review, root, trust, write_json, Review, St};
use crate::state::AppState;

/// The lists the listener added, as a JSON array of URLs.
const SOURCES: &str = "plugin_sources";
const OFFICIAL: &str = "https://raw.githubusercontent.com/abdullpg/data/main/@lantun/index.json";
const MOST_SOURCES: usize = 10;

#[derive(Serialize)]
pub struct Source {
    url: String,
    official: bool,
}

#[derive(Serialize)]
pub struct Listed {
    #[serde(flatten)]
    entry: index::Entry,
    installed: Option<String>,
    /// The list has a later version of what was installed from it.
    update: bool,
    signer: String,
    official: bool,
}

#[derive(Serialize)]
pub struct Catalog {
    url: String,
    official: bool,
    name: String,
    plugins: Vec<Listed>,
    error: Option<String>,
}

fn sources(state: &AppState) -> Vec<Source> {
    std::iter::once(Source { url: OFFICIAL.into(), official: true })
        .chain(
            read_json::<Vec<String>>(state, SOURCES)
                .into_iter()
                .map(|url| Source { url, official: false }),
        )
        .collect()
}

/// Where the file behind a GitHub page is: a repository's front page stands for the `index.json`
/// at its root, and a folder's page (`/tree/<branch>/<folder>`) for the one in that folder.
fn github_list(typed: &str) -> Option<String> {
    let path = typed.strip_prefix("https://github.com/")?.trim_end_matches('/');
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        [owner, repo] => Some(format!(
            "https://raw.githubusercontent.com/{owner}/{}/main/index.json",
            repo.trim_end_matches(".git")
        )),
        [owner, repo, "tree", rest @ ..] if !rest.is_empty() => Some(format!(
            "https://raw.githubusercontent.com/{owner}/{repo}/{}/index.json",
            rest.join("/")
        )),
        _ => None,
    }
}

/// An `https` address of an `index.json`, or a GitHub page that holds one.
fn list_url(typed: &str) -> Result<reqwest::Url, String> {
    let typed = typed.trim();
    let typed = github_list(typed).unwrap_or_else(|| typed.to_string());
    let url = reqwest::Url::parse(&typed).map_err(|_| "that is not an address".to_string())?;
    let plain = url.scheme() == "https" && url.username().is_empty() && url.password().is_none();
    if !plain || !url.path().ends_with(".json") {
        return Err("a list is an https address ending in .json".into());
    }
    Ok(url)
}

/// At most `most` bytes from `url`, without following a redirect to anywhere else.
async fn fetch(url: reqwest::Url, most: usize) -> Result<Vec<u8>, String> {
    let mut response = crate::http::client_no_redirect()?
        .get(url)
        .header(reqwest::header::USER_AGENT, "Lantun")
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("the server answered {}", response.status()));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > most {
            return Err("the file is too large".into());
        }
    }
    Ok(bytes)
}

async fn read_list(url: &str) -> Result<index::Index, String> {
    let bytes = fetch(list_url(url)?, index::INDEX).await?;
    index::parse(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn plugin_sources(state: St<'_>) -> Vec<Source> {
    sources(&state)
}

#[tauri::command]
pub fn plugin_source_add(url: String, state: St<'_>) -> Result<(), String> {
    let url = list_url(&url)?.to_string();
    let mut all: Vec<String> = read_json(&state, SOURCES);
    if url != OFFICIAL && !all.contains(&url) {
        if all.len() >= MOST_SOURCES {
            return Err("that is enough lists".into());
        }
        all.push(url);
    }
    write_json(&state, SOURCES, &all);
    Ok(())
}

#[tauri::command]
pub fn plugin_source_remove(url: String, state: St<'_>) {
    let mut all: Vec<String> = read_json(&state, SOURCES);
    all.retain(|u| *u != url);
    write_json(&state, SOURCES, &all);
}

/// Switch off what has been withdrawn, and remember it.
fn withdraw(state: &AppState, dir: &Path, list: &[String]) {
    write_json(state, super::REVOKED, &list);
    let mut all = trust(state);
    all.retain(|id, digest| {
        !list.contains(digest) && host::valid_id(id) && dir.join(id).join("plugin.json").is_file()
    });
    write_json(state, super::TRUST, &all);
}

/// Every list, as it is now.
#[tauri::command]
pub async fn plugin_browse(app: AppHandle, state: St<'_>) -> Result<Vec<Catalog>, String> {
    let dir = root(&app)?;
    let origins: BTreeMap<String, String> = read_json(&state, super::ORIGIN);
    let have: BTreeMap<String, String> = host::discover(&dir)
        .into_iter()
        .filter_map(|id| {
            let version = Package::from_dir(&dir.join(&id)).ok()?.manifest().ok()?.version;
            Some((id, version))
        })
        .collect();
    let mut out = Vec::new();
    for Source { url, official } in sources(&state) {
        let (name, plugins, error) = match read_list(&url).await {
            Ok(list) => {
                // Only the official list may withdraw: another could switch off what is not its own.
                if official {
                    withdraw(&state, &dir, &list.revoked);
                }
                let plugins = list
                    .plugins
                    .into_iter()
                    .map(|entry| {
                        let installed = have.get(&entry.id).cloned();
                        let update = installed.as_ref().is_some_and(|old| {
                            origins.get(&entry.id) == Some(&url)
                                && index::newer(&entry.version, old)
                        });
                        let signer = host::fingerprint(&entry.publisher);
                        let official = entry.publisher == super::OFFICIAL_KEY;
                        Listed { entry, installed, update, signer, official }
                    })
                    .collect();
                (list.name, plugins, None)
            }
            Err(e) => (String::new(), Vec::new(), Some(e)),
        };
        out.push(Catalog { url, official, name, plugins, error });
    }
    Ok(out)
}

/// Download one listed plugin, hold it to the list's hash, and say what it is.
#[tauri::command]
pub async fn plugin_fetch(
    app: AppHandle,
    state: St<'_>,
    source: String,
    id: String,
) -> Result<Review, String> {
    if !sources(&state).iter().any(|s| s.url == source) {
        return Err("that list is not one of yours".into());
    }
    let entry = read_list(&source)
        .await?
        .plugins
        .into_iter()
        .find(|e| e.id == id)
        .ok_or("it is no longer listed")?;
    let file = list_url(&source)?.join(&entry.file).map_err(|e| e.to_string())?;
    let zip = fetch(file, host::package::ZIP).await?;
    if !format!("{:x}", Sha256::digest(&zip)).eq_ignore_ascii_case(&entry.sha256) {
        return Err("the download does not match the hash in the list".into());
    }
    let dir = root(&app)?;
    let origins = read_json(&state, super::ORIGIN);
    blocking(move || review(&dir, &zip, source, &origins, Some(&entry)))
        .await?
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_github_page_stands_for_the_list_in_it() {
        let raw = |typed: &str| list_url(typed).map(|u| u.to_string());
        assert_eq!(
            raw("https://github.com/a/b.git/").unwrap(),
            "https://raw.githubusercontent.com/a/b/main/index.json"
        );
        assert_eq!(raw("https://github.com/abdullpg/data/tree/main/@lantun").unwrap(), OFFICIAL);
        assert_eq!(
            raw("https://example.com/x/index.json").unwrap(),
            "https://example.com/x/index.json"
        );
        assert!(raw("https://github.com/a").is_err());
        assert!(raw("http://example.com/index.json").is_err());
    }
}
