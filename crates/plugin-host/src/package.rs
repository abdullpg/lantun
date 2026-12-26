//! A plugin's files, from a `.zip` or an installed folder, and the checks they must pass before any
//! of them is used. The list of what is allowed is short on purpose: a manifest, one WebAssembly
//! module, CSS, pictures, a font and text. A program, a script or a link is refused by name and by
//! content, and nothing is written to disk until everything has passed.
//!
//! A package is also signed: `plugin.sig` holds its publisher's Ed25519 key and that key's
//! signature over every other file. A zip that is not a signed Lantun plugin is not one at all, and
//! a later version is only taken from the same key.

use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
    path::Path,
};

use base64::Engine as _;
use lantun_plugin_api::{API, PERMISSIONS};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{css, valid_id, Error};

pub const ZIP: usize = 10 << 20;
const ENTRIES: usize = 100;
const FILE: usize = 4 << 20;
pub(crate) const MODULE: usize = 8 << 20;
const TOTAL: usize = 20 << 20;
const STYLESHEET: usize = 256 << 10;
const CSS: usize = 12 << 20;
/// What `plugin.json` says it is.
pub const KIND: &str = "lantun-plugin";
const SIGNATURE: &str = "plugin.sig";
/// Signed with the hash of the files, so the signature means nothing anywhere else.
const SIGNED_AS: &[u8] = b"lantun-plugin-v1\0";

#[derive(Deserialize)]
struct Signature {
    key: String,
    sig: String,
}

/// A publisher's key as a person can compare it: `1A2B-3C4D-5E6F-7081`.
pub fn fingerprint(key: &str) -> String {
    let hash = Sha256::digest(key.as_bytes());
    hash[..8]
        .chunks(2)
        .map(|pair| format!("{:02X}{:02X}", pair[0], pair[1]))
        .collect::<Vec<_>>()
        .join("-")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    /// Always [`KIND`].
    pub kind: String,
    /// The `lantun-plugin-api` version the plugin was written for.
    pub api: u32,
    /// Its folder name once installed.
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    /// Any of [`PERMISSIONS`].
    pub permissions: Vec<String>,
    /// CSS files to apply while it is on, in order. Needs `style`.
    pub styles: Vec<String>,
    /// The sites it may ask: `api.example.com`, or `*.example.com` for its subdomains. Needs
    /// `network`, which needs at least one.
    pub hosts: Vec<String>,
}

impl Manifest {
    pub fn may(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == permission)
    }
}

pub struct Checked {
    pub manifest: Manifest,
    /// The key that signed it.
    pub publisher: String,
    /// Its stylesheets, cleaned and joined, pictures inlined.
    pub css: String,
}

#[derive(Debug, Default)]
pub struct Package {
    files: BTreeMap<String, Vec<u8>>,
}

fn bad(why: impl Into<String>) -> Error {
    Error::Refused(why.into())
}

fn extension(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, e)| e)
}

/// A path that stays where it is put, on every system: no `..`, no drive, no stream, no device name.
pub(crate) fn name_ok(name: &str) -> bool {
    let segment = |s: &str| {
        let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.as_bytes()[3].is_ascii_digit());
        !s.is_empty()
            && !device
            && !s.starts_with('.')
            && !s.ends_with('.')
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    name.len() <= 120 && name.split('/').count() <= 4 && name.split('/').all(segment)
}

/// Characters that make text read differently from what it says ("Trojan Source").
pub(crate) fn reorders(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}')
}

/// A public name on the internet, written plainly: no addresses, no `localhost`, no lone words.
pub(crate) fn site_ok(site: &str) -> bool {
    let name = site.strip_prefix("*.").unwrap_or(site);
    let labels: Vec<&str> = name.split('.').collect();
    name.len() <= 100
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty() && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        // A name ending in digits is an address.
        && labels.last().is_some_and(|l| l.bytes().any(|b| b.is_ascii_lowercase()))
        && !matches!(labels.last(), Some(&("localhost" | "local" | "internal" | "lan" | "home")))
}

/// The file is what its name says, and not a program under another name.
fn content_ok(name: &str, bytes: &[u8]) -> Result<(), Error> {
    let program = [&b"MZ"[..], b"\x7fELF", b"#!", b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe"]
        .iter()
        .any(|m| bytes.starts_with(m));
    if program {
        return Err(bad(format!("{name} is a program")));
    }
    let ok = match extension(name) {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" | "jpeg" => bytes.starts_with(b"\xff\xd8\xff"),
        "webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(&b"WEBP"[..]),
        "woff2" => bytes.starts_with(b"wOF2"),
        "wasm" => bytes.starts_with(b"\0asm"),
        // `rs` and `toml` are source sent along to be read; nothing here builds or runs them.
        "json" | "css" | "md" | "txt" | "rs" | "toml" => text_ok(bytes),
        "sig" => name == SIGNATURE && text_ok(bytes),
        "" => name.ends_with("LICENSE") && text_ok(bytes),
        _ => return Err(bad(format!("{name}: this kind of file is not allowed in a plugin"))),
    };
    ok.then_some(()).ok_or_else(|| bad(format!("{name} is not what its name says")))
}

fn text_ok(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|t| !t.chars().any(|c| c == '\0' || reorders(c)))
}

fn limit(name: &str) -> usize {
    if extension(name) == "wasm" {
        MODULE
    } else {
        FILE
    }
}

fn read_capped(from: impl Read, name: &str) -> Result<Vec<u8>, Error> {
    let cap = limit(name);
    let mut bytes = Vec::new();
    // What a header claims is not trusted: stop one byte past the limit.
    from.take(cap as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > cap {
        return Err(bad(format!("{name} is too large")));
    }
    Ok(bytes)
}

impl Package {
    pub fn from_zip(zip: &[u8]) -> Result<Self, Error> {
        if zip.len() > ZIP {
            return Err(bad("the zip is larger than 10 MB"));
        }
        let mut archive = zip::ZipArchive::new(Cursor::new(zip))?;
        if archive.len() > ENTRIES {
            return Err(bad("the zip holds more than 100 entries"));
        }
        let mut raw = BTreeMap::new();
        let mut total = 0;
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            let name = entry.name()?.into_owned();
            if entry.is_symlink() {
                return Err(bad(format!("{name} is a link")));
            }
            if !name_ok(name.strip_suffix('/').unwrap_or(&name)) {
                return Err(bad(format!("{name:?} is not an allowed file name")));
            }
            if entry.is_dir() {
                continue;
            }
            let bytes = read_capped(entry, &name)?;
            total += bytes.len();
            if total > TOTAL {
                return Err(bad("unpacked it is larger than 20 MB"));
            }
            raw.insert(name, bytes);
        }
        // A zip of the plugin's folder is as good as a zip of its files.
        if !raw.contains_key("plugin.json") {
            if let Some(top) =
                raw.keys().next().and_then(|k| k.split_once('/')).map(|(t, _)| format!("{t}/"))
            {
                if raw.keys().all(|k| k.starts_with(&top)) {
                    raw = raw.into_iter().map(|(k, v)| (k[top.len()..].to_string(), v)).collect();
                }
            }
        }
        Self::new(raw)
    }

    pub fn from_dir(dir: &Path) -> Result<Self, Error> {
        fn walk(
            dir: &Path,
            prefix: &str,
            into: &mut BTreeMap<String, Vec<u8>>,
            total: &mut usize,
        ) -> Result<(), Error> {
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                if !name_ok(&name) {
                    return Err(bad(format!("{name:?} is not an allowed file name")));
                }
                let kind = entry.file_type()?;
                if kind.is_symlink() {
                    return Err(bad(format!("{name} is a link")));
                }
                if kind.is_dir() {
                    walk(&entry.path(), &format!("{name}/"), into, total)?;
                    continue;
                }
                let bytes = read_capped(std::fs::File::open(entry.path())?, &name)?;
                *total += bytes.len();
                if *total > TOTAL || into.len() >= ENTRIES {
                    return Err(bad("the folder is too large"));
                }
                into.insert(name, bytes);
            }
            Ok(())
        }
        let mut files = BTreeMap::new();
        walk(dir, "", &mut files, &mut 0)?;
        Self::new(files)
    }

    fn new(files: BTreeMap<String, Vec<u8>>) -> Result<Self, Error> {
        let mut seen = std::collections::BTreeSet::new();
        for (name, bytes) in &files {
            // Windows would let the second overwrite the first.
            if !seen.insert(name.to_ascii_lowercase()) {
                return Err(bad(format!("two files are both called {name}")));
            }
            content_ok(name, bytes)?;
            if extension(name) == "wasm" && name != "plugin.wasm" {
                return Err(bad("the only module a plugin may carry is plugin.wasm"));
            }
        }
        Ok(Self { files })
    }

    pub(crate) fn contents(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files.iter().map(|(n, b)| (n.as_str(), b.as_slice()))
    }

    pub fn files(&self) -> impl Iterator<Item = (&str, usize)> {
        self.files.iter().map(|(n, b)| (n.as_str(), b.len()))
    }

    pub fn module(&self) -> Option<&[u8]> {
        self.files.get("plugin.wasm").map(Vec::as_slice)
    }

    fn hash(&self, skip: Option<&str>) -> Sha256 {
        let mut hash = Sha256::new();
        for (name, bytes) in self.files.iter().filter(|(n, _)| Some(n.as_str()) != skip) {
            for part in [name.as_bytes(), bytes] {
                hash.update((part.len() as u64).to_le_bytes());
                hash.update(part);
            }
        }
        hash
    }

    /// Of every name and byte: what was agreed to, to notice when it changes.
    pub fn digest(&self) -> String {
        format!("{:x}", self.hash(None).finalize())
    }

    /// The key that signed exactly these files.
    pub fn publisher(&self) -> Result<String, Error> {
        let text = self.files.get(SIGNATURE).ok_or_else(|| bad("it is not signed (plugin.sig)"))?;
        let s: Signature =
            serde_json::from_slice(text).map_err(|_| bad("plugin.sig is unreadable"))?;
        let decode = |v: &str| base64::engine::general_purpose::STANDARD.decode(v).ok();
        let (key, sig) =
            decode(&s.key).zip(decode(&s.sig)).ok_or_else(|| bad("plugin.sig is unreadable"))?;
        let mut signed = SIGNED_AS.to_vec();
        signed.extend_from_slice(&self.hash(Some(SIGNATURE)).finalize());
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &key)
            .verify(&signed, &sig)
            .map_err(|_| bad("the signature does not match the files"))?;
        Ok(s.key)
    }

    pub fn manifest(&self) -> Result<Manifest, Error> {
        let text = self.files.get("plugin.json").ok_or_else(|| bad("there is no plugin.json"))?;
        let m: Manifest = serde_json::from_slice(text).map_err(Error::Manifest)?;
        if m.kind != KIND {
            return Err(bad(format!("plugin.json does not say \"kind\": \"{KIND}\"")));
        }
        if m.api != API {
            return Err(bad(format!(
                "it is written for plugin API {}, this app speaks {API}",
                m.api
            )));
        }
        if !m.id.is_empty() && !valid_id(&m.id) {
            return Err(bad("\"id\" may only hold letters, digits, - and _"));
        }
        for (field, value, most) in [
            ("name", &m.name, 60),
            ("version", &m.version, 20),
            ("description", &m.description, 300),
            ("author", &m.author, 60),
        ] {
            if value.chars().count() > most || value.chars().any(|c| c.is_control() || reorders(c))
            {
                return Err(bad(format!("\"{field}\" is too long or holds hidden characters")));
            }
        }
        if m.name.trim().is_empty() {
            return Err(bad("\"name\" is empty"));
        }
        if let Some(p) = m.permissions.iter().find(|p| !PERMISSIONS.contains(&p.as_str())) {
            return Err(bad(format!("it asks for {p:?}, which does not exist")));
        }
        if m.may("network") != !m.hosts.is_empty() {
            return Err(bad("\"network\" and \"hosts\" go together"));
        }
        if let Some(h) = m.hosts.iter().find(|h| !site_ok(h)) {
            return Err(bad(format!("{h:?} is not a site a plugin may ask")));
        }
        if m.hosts.len() > 10 {
            return Err(bad("it names more than 10 sites"));
        }
        Ok(m)
    }

    fn data_url(&self, path: &str) -> Option<String> {
        let mime = match extension(path) {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "woff2" => "font/woff2",
            _ => return None,
        };
        let data = base64::engine::general_purpose::STANDARD.encode(self.files.get(path)?);
        Some(format!("data:{mime};base64,{data}"))
    }

    /// Every check there is. A plugin that fails one is neither installed nor run.
    pub fn check(&self) -> Result<Checked, Error> {
        let manifest = self.manifest()?;
        let publisher = self.publisher()?;
        let mut out = String::new();
        if !manifest.styles.is_empty() && !manifest.may("style") {
            return Err(bad("it has styles but does not ask for \"style\""));
        }
        for name in &manifest.styles {
            let bytes = self
                .files
                .get(name)
                .filter(|_| extension(name) == "css")
                .ok_or_else(|| bad(format!("the style {name:?} is not in the plugin")))?;
            if bytes.len() > STYLESHEET {
                return Err(bad(format!("{name} is larger than 256 KB")));
            }
            let text = String::from_utf8_lossy(bytes);
            let cleaned = css::clean(&text, &|path| self.data_url(path))
                .map_err(|why| bad(format!("{name}: {why}")))?;
            out.push_str(&cleaned);
            out.push('\n');
            if out.len() > CSS {
                return Err(bad("its styles inline too much"));
            }
        }
        match self.module() {
            Some(wasm) => crate::check_module(wasm)?,
            None if manifest.styles.is_empty() => {
                return Err(bad("it has neither code nor styles"))
            }
            None if manifest.permissions.iter().any(|p| p != "style") => {
                return Err(bad("it asks for permissions that only code could use"))
            }
            None => {}
        }
        Ok(Checked { manifest, publisher, css: out })
    }

    /// Puts the files at `root/<id>`, whole or not at all.
    pub fn install(&self, root: &Path, id: &str) -> Result<(), Error> {
        if !valid_id(id) {
            return Err(Error::Name);
        }
        // Both names start with a dot, which no plugin id can.
        let new = root.join(format!(".{id}.new"));
        let old = root.join(format!(".{id}.old"));
        let _ = std::fs::remove_dir_all(&new);
        let _ = std::fs::remove_dir_all(&old);
        for (name, bytes) in &self.files {
            let path = new.join(name);
            std::fs::create_dir_all(path.parent().ok_or(Error::Name)?)?;
            std::fs::write(path, bytes)?;
        }
        let dest = root.join(id);
        if dest.exists() {
            std::fs::rename(&dest, &old)?;
        }
        std::fs::rename(&new, &dest)?;
        let _ = std::fs::remove_dir_all(&old);
        Ok(())
    }
}
