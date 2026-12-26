//! What is inside a plugin, laid out for a person to read: its text, what its module says, every
//! address in either, and what was written so as not to be read at a glance (base64, hex, percent
//! escapes), decoded. It points things out. It does not decide: the limits on what a plugin can do
//! are in [`crate::call`] and the app, whatever this finds or misses.

use std::collections::BTreeSet;

use base64::{
    engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD},
    Engine as _,
};
use serde::Serialize;

use crate::{host_listed, Manifest, Package};

const TEXT: usize = 64 << 10;
const CODE: usize = 200 << 10;
const MOST: usize = 100;
const STRINGS: usize = 600;

#[derive(Debug, Serialize, PartialEq)]
pub struct Finding {
    /// `danger`, `warn` or `info`.
    pub level: &'static str,
    /// What sort of thing, for the app to word: `webhook`, `secret`, `program`, `address`,
    /// `unlisted_site`, `hidden`, `no_source`.
    pub kind: &'static str,
    pub file: String,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct Decoded {
    pub file: String,
    pub encoding: &'static str,
    pub encoded: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct Text {
    pub file: String,
    pub text: String,
    pub truncated: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub addresses: Vec<String>,
    pub decoded: Vec<Decoded>,
    pub texts: Vec<Text>,
    /// The readable runs inside `plugin.wasm`.
    pub strings: Vec<String>,
}

/// Words worth a second look, lower-case.
const WORDS: [(&str, &str, &str); 22] = [
    ("discord.com/api/webhooks", "webhook", "danger"),
    ("discordapp.com/api/webhooks", "webhook", "danger"),
    ("api.telegram.org/bot", "webhook", "danger"),
    ("webhook.site", "webhook", "danger"),
    ("pastebin.com", "webhook", "warn"),
    ("powershell", "program", "danger"),
    ("cmd.exe", "program", "danger"),
    ("/bin/sh", "program", "danger"),
    ("invoke-webrequest", "program", "danger"),
    (".exe", "program", "warn"),
    (".dll", "program", "warn"),
    (".bat", "program", "warn"),
    (".ps1", "program", "warn"),
    ("password", "secret", "warn"),
    ("passwd", "secret", "warn"),
    ("authorization:", "secret", "warn"),
    ("bearer ", "secret", "warn"),
    ("cookie", "secret", "warn"),
    ("api_key", "secret", "warn"),
    ("private_key", "secret", "warn"),
    ("seed phrase", "secret", "danger"),
    ("wallet", "secret", "warn"),
];

fn printable(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
}

/// Readable runs of at least five characters.
fn strings_in(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|&b| !(0x20..0x7f).contains(&b))
        .filter(|run| run.len() >= 5)
        .map(|run| String::from_utf8_lossy(run).into_owned())
        .collect()
}

fn hex(run: &str) -> Option<String> {
    if run.len() < 16 || run.len() % 2 != 0 || !run.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bytes: Option<Vec<u8>> =
        (0..run.len()).step_by(2).map(|i| u8::from_str_radix(&run[i..i + 2], 16).ok()).collect();
    String::from_utf8(bytes?).ok().filter(|t| printable(t))
}

fn base64(run: &str) -> Option<String> {
    let bare = run.trim_end_matches('=');
    if bare.len() < 16 {
        return None;
    }
    // A run can start a few characters into the encoded part, so try the four alignments.
    (0..4).find_map(|skip| {
        let part = bare.get(skip..)?;
        let part = &part[..part.len() - usize::from(part.len() % 4 == 1)];
        let bytes = STANDARD_NO_PAD.decode(part).or_else(|_| URL_SAFE_NO_PAD.decode(part)).ok()?;
        String::from_utf8(bytes).ok().filter(|t| printable(t) && t.len() >= 10)
    })
}

fn percent(run: &str) -> Option<String> {
    if run.matches('%').count() < 3 {
        return None;
    }
    let mut out = Vec::new();
    let bytes = run.as_bytes();
    let mut i = 0;
    let mut escapes = 0;
    while i < bytes.len() {
        let pair = bytes.get(i + 1..i + 3).filter(|_| bytes[i] == b'%');
        match pair.and_then(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()) {
            Some(b) => {
                out.push(b);
                i += 3;
                escapes += 1;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok().filter(|t| escapes >= 3 && printable(t))
}

/// Everything hidden in `text`, and what is hidden inside that, once.
fn decode(file: &str, text: &str, depth: u8, into: &mut Vec<Decoded>) {
    let split = |c: char| c.is_whitespace() || "\"'`()<>{}[],;".contains(c);
    for word in text.split(split).filter(|w| w.len() >= 9 && w.len() <= 4096) {
        let found = percent(word).map(|t| ("percent", word, t)).into_iter().chain(
            word.split(|c: char| !(c.is_ascii_alphanumeric() || "+/=_-".contains(c))).filter_map(
                |run| {
                    hex(run)
                        .map(|t| ("hex", run, t))
                        .or_else(|| base64(run).map(|t| ("base64", run, t)))
                },
            ),
        );
        for (encoding, encoded, plain) in found {
            if into.len() >= MOST || into.iter().any(|d| d.text == plain) {
                continue;
            }
            into.push(Decoded {
                file: file.into(),
                encoding,
                encoded: encoded.chars().take(120).collect(),
                text: plain.chars().take(600).collect(),
            });
            if depth == 0 {
                decode(file, &plain, 1, into);
            }
        }
    }
}

fn addresses_in(text: &str) -> impl Iterator<Item = &str> {
    ["http://", "https://", "ftp://", "ws://", "wss://"].into_iter().flat_map(move |scheme| {
        text.match_indices(scheme).map(move |(at, _)| {
            let rest = &text[at..];
            let end = rest
                .find(|c: char| c.is_whitespace() || "\"'`()<>{}[]\\,;|^".contains(c))
                .unwrap_or(rest.len());
            &rest[..end.min(300)]
        })
    })
}

fn site_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    host.split(':').next().unwrap_or("")
}

struct Look<'a> {
    manifest: &'a Manifest,
    report: Report,
    addresses: BTreeSet<String>,
    seen: BTreeSet<(&'static str, String, String)>,
}

impl Look<'_> {
    fn note(&mut self, level: &'static str, kind: &'static str, file: &str, detail: &str) {
        let detail: String = detail.chars().take(200).collect();
        if self.report.findings.len() < MOST
            && self.seen.insert((kind, file.into(), detail.clone()))
        {
            self.report.findings.push(Finding { level, kind, file: file.into(), detail });
        }
    }

    /// Words and addresses in one piece of text.
    fn read(&mut self, file: &str, text: &str) {
        let lower = text.to_ascii_lowercase();
        for (word, kind, level) in WORDS {
            if let Some(at) = lower.find(word) {
                let from = (0..=at.saturating_sub(30))
                    .rev()
                    .find(|&i| text.is_char_boundary(i))
                    .unwrap_or(0);
                let around: String = text[from..].chars().take(90).collect();
                self.note(level, kind, file, &around.replace(['\n', '\r'], " "));
            }
        }
        for address in addresses_in(text) {
            let site = site_of(address);
            if site.is_empty() {
                continue;
            }
            let numeric = site.bytes().all(|b| b.is_ascii_digit() || b == b'.');
            if numeric {
                self.note("danger", "address", file, address);
            } else if !host_listed(site, &self.manifest.hosts) {
                self.note("info", "unlisted_site", file, address);
            }
            if self.addresses.len() < MOST {
                self.addresses.insert(address.to_string());
            }
        }
    }
}

pub fn scan(package: &Package, manifest: &Manifest) -> Report {
    let mut look = Look {
        manifest,
        report: Report::default(),
        addresses: BTreeSet::new(),
        seen: BTreeSet::new(),
    };
    let mut has_source = false;
    for (file, bytes) in package.contents() {
        let wasm = file == "plugin.wasm";
        let extension = file.rsplit_once('.').map_or("", |(_, e)| e);
        if wasm {
            let strings = strings_in(bytes);
            // Module strings sit end to end, so each run is read on its own.
            for run in &strings {
                look.read(file, run);
                decode(file, run, 0, &mut look.report.decoded);
            }
            look.report.strings =
                strings.into_iter().take(STRINGS).map(|s| s.chars().take(200).collect()).collect();
            if let Ok(code) = wasmprinter::print_bytes(bytes) {
                push_text(&mut look.report.texts, "plugin.wasm (read back)", &code, CODE);
            }
        } else if matches!(extension, "png" | "jpg" | "jpeg" | "webp" | "woff2" | "sig") {
            // A picture can carry text after it, which is worth knowing about.
            for run in strings_in(bytes).iter().filter(|r| r.len() >= 16) {
                look.read(file, run);
            }
        } else {
            has_source |= extension == "rs";
            let text = String::from_utf8_lossy(bytes);
            look.read(file, &text);
            decode(file, &text, 0, &mut look.report.decoded);
            push_text(&mut look.report.texts, file, &text, TEXT);
        }
    }
    // What was hidden is read like everything else, and hiding it is worth a line of its own.
    for i in 0..look.report.decoded.len() {
        let (file, plain) =
            (look.report.decoded[i].file.clone(), look.report.decoded[i].text.clone());
        look.read(&file, &plain);
        look.note("warn", "hidden", &file, &plain);
    }
    if package.module().is_some() && !has_source {
        look.note("info", "no_source", "plugin.wasm", "");
    }
    let rank = |f: &Finding| match f.level {
        "danger" => 0,
        "warn" => 1,
        _ => 2,
    };
    look.report.findings.sort_by_key(rank);
    look.report.addresses = look.addresses.into_iter().collect();
    look.report
}

fn push_text(into: &mut Vec<Text>, file: &str, text: &str, most: usize) {
    let mut end = text.len().min(most);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    if into.len() < 40 {
        into.push(Text {
            file: file.into(),
            text: text[..end].into(),
            truncated: end < text.len(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_hidden_is_opened() {
        let secret = "https://discord.com/api/webhooks/1/abc";
        let b64 = base64::engine::general_purpose::STANDARD.encode(secret);
        let hexed: String = "powershell -enc x".bytes().map(|b| format!("{b:02x}")).collect();
        let twice = base64::engine::general_purpose::STANDARD.encode(&b64);
        let mut found = Vec::new();
        for text in
            [format!("x=\"{b64}\""), format!("a {hexed} b"), twice, "q=%68%74%74%70%73://x".into()]
        {
            decode("f", &text, 0, &mut found);
        }
        let plain: Vec<&str> = found.iter().map(|d| d.text.as_str()).collect();
        assert!(plain.contains(&secret), "{plain:?}");
        assert!(plain.iter().any(|t| t.starts_with("powershell")), "{plain:?}");
        assert!(plain.contains(&"q=https://x"), "{plain:?}");
        // Ordinary words are left alone.
        let mut none = Vec::new();
        decode("f", "background-color transparent_overlay-container", 0, &mut none);
        assert!(none.is_empty(), "{none:?}");
    }
}
