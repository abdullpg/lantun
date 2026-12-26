//! A plugin list that needs no server: an `index.json` in a public repository, with the zips beside
//! it. Each entry pins its zip by hash, and its file is a path below the index itself, so a list can
//! only hand out what lives with it.

use serde::{Deserialize, Serialize};

use crate::{package::name_ok, package::reorders, valid_id, Error};

pub const INDEX: usize = 256 << 10;
const ENTRIES: usize = 200;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub permissions: Vec<String>,
    /// The sites it asks.
    pub hosts: Vec<String>,
    /// The zip, relative to the index.
    pub file: String,
    pub sha256: String,
    /// The key the zip is signed with.
    pub publisher: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Index {
    pub index: u32,
    pub name: String,
    pub plugins: Vec<Entry>,
    /// Hashes of installed plugins (`Package::digest`) that must no longer run.
    pub revoked: Vec<String>,
}

fn plain(text: &str, most: usize) -> bool {
    text.chars().count() <= most && !text.chars().any(|c| c.is_control() || reorders(c))
}

fn hex64(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The list at `json`. An entry that does not hold up is left out, not repaired.
pub fn parse(json: &[u8]) -> Result<Index, Error> {
    if json.len() > INDEX {
        return Err(Error::Refused("the list is larger than 256 KB".into()));
    }
    let mut list: Index = serde_json::from_slice(json).map_err(Error::Manifest)?;
    if list.index != 1 {
        return Err(Error::Refused("this is not a plugin list this app reads".into()));
    }
    if !plain(&list.name, 60) {
        list.name.clear();
    }
    list.plugins.retain(|e| {
        valid_id(&e.id)
            && !e.name.trim().is_empty()
            && plain(&e.name, 60)
            && plain(&e.version, 20)
            && plain(&e.description, 300)
            && plain(&e.author, 60)
            && e.permissions.iter().all(|p| lantun_plugin_api::PERMISSIONS.contains(&p.as_str()))
            && e.hosts.len() <= 10
            && e.hosts.iter().all(|h| crate::package::site_ok(h))
            && name_ok(&e.file)
            && e.file.ends_with(".zip")
            && hex64(&e.sha256)
            && !e.publisher.is_empty()
            && plain(&e.publisher, 64)
    });
    list.plugins.truncate(ENTRIES);
    list.revoked.retain(|r| hex64(r));
    list.revoked.truncate(ENTRIES);
    Ok(list)
}

/// Whether `new` is a later dotted version than `old`. Anything not a number counts as 0.
pub fn newer(new: &str, old: &str) -> bool {
    let parts = |v: &str| {
        let mut p: Vec<u64> = v.split(['.', '-', '+']).map(|n| n.parse().unwrap_or(0)).collect();
        p.resize(6, 0);
        p
    };
    parts(new) > parts(old)
}
