use std::io::Write;

use base64::Engine as _;
use lantun_plugin_api::{Action, Event, Track};
use ring::signature::{Ed25519KeyPair, KeyPair};
use zip::{write::SimpleFileOptions, ZipWriter};

use super::*;

/// A module answering every request with `reply`, or running `body` instead.
fn module(reply: &str, body: Option<&str>) -> Vec<u8> {
    let out = (1024u64 << 32) | reply.len() as u64;
    let body = body.map(str::to_string).unwrap_or(format!("i64.const {out}"));
    let data = reply.replace('"', "\\\"");
    wat::parse_str(format!(
        r#"(module (memory (export "memory") 1) (data (i32.const 1024) "{data}")
            (func (export "lantun_alloc") (param i32) (result i32) i32.const 4096)
            (func (export "lantun_handle") (param i32 i32) (result i64) {body}))"#
    ))
    .unwrap()
}

fn may(permissions: &[&str]) -> Manifest {
    Manifest {
        permissions: permissions.iter().map(|p| p.to_string()).collect(),
        ..Manifest::default()
    }
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

fn manifest_json(extra: &str) -> Vec<u8> {
    format!(r#"{{"kind":"lantun-plugin","api":2,"id":"demo","name":"Demo","permissions":["style","toast"],"styles":["styles/a.css"]{extra}}}"#)
        .into_bytes()
}

fn good() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("plugin.json", manifest_json("")),
        ("plugin.wasm", module("{}", None)),
        ("styles/a.css", b"body{background:url(assets/p.png)}".to_vec()),
        ("assets/p.png", PNG.to_vec()),
        ("README.md", b"# hi".to_vec()),
        ("LICENSE", b"MIT".to_vec()),
    ]
}

/// `plugin.sig` for `files`, made the way the packing tool makes it.
fn signature(files: &[(&str, Vec<u8>)], key: &Ed25519KeyPair) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    let sorted: std::collections::BTreeMap<_, _> =
        files.iter().filter(|(n, _)| *n != "plugin.sig").map(|(n, b)| (*n, b)).collect();
    let mut hash = Sha256::new();
    for (name, bytes) in sorted {
        for part in [name.as_bytes(), bytes.as_slice()] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    }
    let mut signed = b"lantun-plugin-v1\0".to_vec();
    signed.extend_from_slice(&hash.finalize());
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    format!(
        r#"{{"key":"{}","sig":"{}"}}"#,
        b64(key.public_key().as_ref()),
        b64(key.sign(&signed).as_ref())
    )
    .into_bytes()
}

fn key() -> Ed25519KeyPair {
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
    Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap()
}

fn signed<'a>(mut files: Vec<(&'a str, Vec<u8>)>) -> Vec<(&'a str, Vec<u8>)> {
    let sig = signature(&files, &key());
    files.push(("plugin.sig", sig));
    files
}

fn zipped(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn with(name: &'static str, bytes: &[u8]) -> Result<Checked, Error> {
    let mut files = good();
    files.retain(|(n, _)| *n != name);
    files.push((name, bytes.to_vec()));
    Package::from_zip(&zipped(&signed(files)))?.check()
}

#[test]
fn a_sound_package_installs_and_a_changed_one_is_noticed() {
    let package = Package::from_zip(&zipped(&signed(good()))).unwrap();
    assert!(package.check().unwrap().css.contains("data:image/png;base64,"));
    let root = std::env::temp_dir().join(format!("lantun-plugin-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    package.install(&root, "demo").unwrap();
    package.install(&root, "demo").unwrap(); // over itself
    assert_eq!(discover(&root), ["demo"]);
    assert_eq!(Package::from_dir(&root.join("demo")).unwrap().digest(), package.digest());
    std::fs::write(root.join("demo/styles/a.css"), "body{}").unwrap();
    assert_ne!(Package::from_dir(&root.join("demo")).unwrap().digest(), package.digest());
    remove(&root, "demo").unwrap();
    assert!(discover(&root).is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_zip_of_the_folder_works_too() {
    let files: Vec<_> =
        signed(good()).into_iter().map(|(n, b)| (format!("demo-1.0/{n}"), b)).collect();
    let files: Vec<_> = files.iter().map(|(n, b)| (n.as_str(), b.clone())).collect();
    assert!(Package::from_zip(&zipped(&files)).unwrap().check().is_ok());
}

#[test]
fn names_that_leave_the_folder_or_trick_windows_are_refused() {
    for name in [
        "../evil.txt",
        "a/../../evil.txt",
        "/etc/x.txt",
        "C:/x.txt",
        r"a\..\x.txt",
        "CON.txt",
        "assets/com1.png",
        "x.txt:stream",
        ".hidden.txt",
        "trail.txt.",
        "a/b/c/d/e.txt",
    ] {
        let mut files = good();
        files.push((name, b"x".to_vec()));
        assert!(Package::from_zip(&zipped(&files)).is_err(), "{name}");
    }
    let mut twins = good();
    twins.push(("Readme.md", b"x".to_vec()));
    assert!(Package::from_zip(&zipped(&twins)).is_err());
}

#[test]
fn programs_scripts_links_and_pretenders_are_refused() {
    for (name, bytes) in [
        ("run.exe", &b"MZ"[..]),
        ("run.dll", b"x"),
        ("run.ps1", b"x"),
        ("run.bat", b"x"),
        ("app.js", b"fetch()"),
        ("page.html", b"<script>"),
        ("icon.svg", b"<svg/>"),
        ("assets/p.png", b"MZ\x90\x00"),
        ("assets/p.png", b"<html>"),
        ("notes.txt", b"\x7fELF"),
        ("notes.md", "safe \u{202e}gpj.exe".as_bytes()),
        ("second.wasm", b"\0asm\x01\0\0\0"),
    ] {
        assert!(with(name, bytes).is_err(), "{name}");
    }
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.add_symlink("link.txt", "C:/Windows/win.ini", SimpleFileOptions::default()).unwrap();
    assert!(Package::from_zip(&zip.finish().unwrap().into_inner()).is_err());
}

#[test]
fn bombs_are_stopped_by_what_they_unpack_to() {
    assert!(with("big.txt", &vec![b'a'; 5 << 20]).is_err());
    let many: Vec<String> = (0..101).map(|i| format!("{i}.txt")).collect();
    let many: Vec<_> = many.iter().map(|n| (n.as_str(), b"x".to_vec())).collect();
    assert!(Package::from_zip(&zipped(&many)).is_err());
    let wide: Vec<String> = (0..6).map(|i| format!("{i}.txt")).collect();
    let wide: Vec<_> = wide.iter().map(|n| (n.as_str(), vec![b'a'; 4 << 20])).collect();
    assert!(Package::from_zip(&zipped(&wide)).is_err());
}

#[test]
fn a_module_that_asks_for_anything_is_refused() {
    let imports = wat::parse_str(
        r#"(module (import "env" "fetch" (func)) (memory (export "memory") 1)
            (func (export "lantun_alloc") (param i32) (result i32) i32.const 0)
            (func (export "lantun_handle") (param i32 i32) (result i64) i64.const 0))"#,
    )
    .unwrap();
    assert!(with("plugin.wasm", &imports).is_err());
    assert!(with("plugin.wasm", b"\0asm\x01\0\0\0").is_err());
}

#[test]
fn the_manifest_and_its_styles_are_held_to_the_rules() {
    for extra in [
        r#","permissions":["files"]"#,
        r#","permissions":["toast"]"#,
        r#","api":1"#,
        r#","id":"../x""#,
        r#","styles":["styles/gone.css"]"#,
        r#","name":"\u202eomeD""#,
    ] {
        // A repeated key is an error to serde, so build each manifest whole.
        let mut base: serde_json::Value = serde_json::from_slice(&manifest_json("")).unwrap();
        let patch: serde_json::Value =
            serde_json::from_str(&format!("{{{}}}", &extra[1..])).unwrap();
        base.as_object_mut().unwrap().extend(patch.as_object().unwrap().clone());
        assert!(with("plugin.json", base.to_string().as_bytes()).is_err(), "{extra}");
    }
    assert!(with("styles/a.css", b"body{background:url(https://evil.test)}").is_err());
}

#[test]
fn only_what_was_asked_for_is_carried_out() {
    let wasm = module(
        r##"{"actions":[{"type":"skip"},{"type":"toast","message":"hi"},{"type":"copy","text":"x"}],"panel":[{"type":"divider"}],"vars":{"--a":"#fff","--b":"url(//evil)","color":"red","--c":"red;} body{display:none"},"state":"s"}"##,
        None,
    );
    let track = Event::TrackChanged { track: Track::default() };
    let reply = call(&wasm, &may(&["toast"]), &track, &track, "").unwrap();
    assert_eq!(reply.actions, vec![Action::Toast { message: "hi".into() }]);
    assert!(reply.panel.is_none() && reply.vars.is_none());
    assert_eq!(reply.state.as_deref(), Some("s"));

    // The clipboard is only the listener's to ask for.
    let all = may(&["toast", "copy", "skip", "style", "panel"]);
    assert_eq!(call(&wasm, &all, &track, &track, "").unwrap().actions.len(), 2);
    let by_hand = call(
        &wasm,
        &all,
        &Event::Input { id: "a".into(), value: String::new(), track: None },
        &Event::Input { id: "a".into(), value: String::new(), track: None },
        "",
    )
    .unwrap();
    assert_eq!(by_hand.actions.len(), 3);
    assert!(by_hand.panel.is_some());
    assert_eq!(by_hand.vars.unwrap().into_keys().collect::<Vec<_>>(), ["--a"]);
}

#[test]
fn a_loop_that_never_ends_is_stopped() {
    let wasm = module("{}", Some("(loop $on br $on) i64.const 0"));
    assert!(matches!(call(&wasm, &may(&[]), &Event::Load, &Event::Load, ""), Err(Error::Wasm(_))));
}

#[test]
fn an_answer_outside_its_memory_or_too_long_is_refused() {
    let far = module("{}", Some("i64.const 0x7fff000000000002"));
    assert!(matches!(call(&far, &may(&[]), &Event::Load, &Event::Load, ""), Err(Error::Reply)));
    let long = module("{}", Some("i64.const 0x00000000ffffffff"));
    assert!(matches!(call(&long, &may(&[]), &Event::Load, &Event::Load, ""), Err(Error::Reply)));
}

#[test]
fn ids_cannot_leave_the_plugin_folder() {
    for bad in ["", "..", "a/b", "a\\b", "c:", ".demo.new"] {
        assert!(!valid_id(bad), "{bad}");
    }
    assert!(valid_id("now-playing_2"));
}

#[test]
fn a_list_only_hands_out_what_lives_beside_it() {
    let sha = "a".repeat(64);
    let entry = |file: &str| serde_json::json!({"id":"demo","name":"Demo","version":"1","file":file,"sha256":sha,"publisher":"k"});
    let json = serde_json::json!({"index":1,"name":"L","plugins":[
        entry("dist/demo.zip"),
        entry("https://evil.test/demo.zip"),
        entry("../demo.zip"),
        entry("//evil.test/demo.zip"),
        entry("dist/demo.exe"),
    ]});
    let list = index::parse(json.to_string().as_bytes()).unwrap();
    assert_eq!(list.plugins.len(), 1);
    assert!(index::parse(br#"{"index":2}"#).is_err());
    assert!(index::newer("1.10.0", "1.9.3"));
    assert!(!index::newer("1.0", "1.0.0"));
}

#[test]
fn only_a_signed_lantun_plugin_is_one() {
    let check = |files: &[(&str, Vec<u8>)]| Package::from_zip(&zipped(files))?.check();
    // Unsigned, changed after signing, a file added after signing, or signed by nobody readable.
    assert!(check(&good()).is_err());
    let mut changed = signed(good());
    changed[2].1 = b"body{color:red}".to_vec();
    assert!(check(&changed).is_err());
    let mut added = signed(good());
    added.push(("extra.txt", b"x".to_vec()));
    assert!(check(&added).is_err());
    let mut junk = good();
    junk.push(("plugin.sig", br#"{"key":"AAAA","sig":"AAAA"}"#.to_vec()));
    assert!(check(&junk).is_err());
    // A manifest that does not say what it is.
    let mut other = good();
    other[0].1 =
        br#"{"api":2,"id":"demo","name":"Demo","styles":["styles/a.css"],"permissions":["style"]}"#
            .to_vec();
    assert!(check(&signed(other)).is_err());
    // The same files under two keys carry two identities.
    let (a, b) = (check(&signed(good())).unwrap(), check(&signed(good())).unwrap());
    assert_ne!(a.publisher, b.publisher);
    assert_eq!(fingerprint(&a.publisher).len(), 19);
}

#[test]
fn sound_changes_by_hand_only_and_lyric_notes_need_asking() {
    let wasm = module(
        r#"{"actions":[{"type":"audio","rack":{"modules":[]}}],"notes":["a","b","c"]}"#,
        None,
    );
    let all = may(&["audio", "lyrics"]);
    let lyrics = Event::Lyrics { track: Track::default(), lines: vec!["x".into(), "y".into()] };
    let reply = call(&wasm, &all, &lyrics, &lyrics, "").unwrap();
    assert!(reply.actions.is_empty(), "a song's lyrics are not a press of a button");
    assert_eq!(reply.notes.unwrap(), ["a", "b"]);
    assert!(call(&wasm, &may(&[]), &lyrics, &lyrics, "").unwrap().notes.is_none());
    let pressed = Event::Input { id: "x".into(), value: String::new(), track: None };
    assert_eq!(call(&wasm, &all, &pressed, &pressed, "").unwrap().actions.len(), 1);
    assert!(call(&wasm, &may(&["lyrics"]), &pressed, &pressed, "").unwrap().actions.is_empty());
}

#[test]
fn the_web_files_and_links_keep_to_their_rules() {
    let wasm = module(
        r#"{"actions":[{"type":"fetch","id":"a","url":"https://api.example.com/x"},{"type":"pick_file","id":"b"},{"type":"save_file","name":"n.txt","content":"c"},{"type":"open_link","url":"https://example.com"},{"type":"fetch","id":"c","url":"u"},{"type":"fetch","id":"d","url":"u"},{"type":"fetch","id":"e","url":"u"}]}"#,
        None,
    );
    let all = may(&["network", "files", "links"]);
    let track = Event::TrackChanged { track: Track::default() };
    // A song starting opens nothing and saves nothing; three fetches at most.
    let by_itself = call(&wasm, &all, &track, &track, "").unwrap().actions;
    assert_eq!(by_itself.len(), 3);
    assert!(by_itself.iter().all(|a| matches!(a, Action::Fetch { .. })));
    let pressed = Event::Run { command: "x".into(), track: None };
    assert_eq!(call(&wasm, &all, &pressed, &pressed, "").unwrap().actions.len(), 6);
    assert!(call(&wasm, &may(&[]), &pressed, &pressed, "").unwrap().actions.is_empty());
    // The answer to a fetch counts as whatever started it.
    let fetched = Event::Fetched { id: "a".into(), status: 200, body: String::new() };
    assert_eq!(call(&wasm, &all, &fetched, &pressed, "").unwrap().actions.len(), 6);
}

#[test]
fn only_named_public_sites_can_be_asked() {
    let sites = vec!["api.example.com".to_string(), "*.music.test".to_string()];
    for yes in ["api.example.com", "API.example.com", "a.music.test", "a.b.music.test"] {
        assert!(host_listed(yes, &sites), "{yes}");
    }
    for no in [
        "example.com",
        "evilapi.example.com",
        "api.example.com.evil.test",
        "music.test",
        "xmusic.test",
    ] {
        assert!(!host_listed(no, &sites), "{no}");
    }
    for bad in [
        "localhost",
        "127.0.0.1",
        "a.local",
        "*.com",
        "intranet",
        "a.b.c.d:80",
        "exa mple.com",
        "*",
    ] {
        assert!(!package::site_ok(bad), "{bad}");
    }
    let networked = |permissions: &str, hosts: &str| {
        let m = format!(
            r#"{{"kind":"lantun-plugin","api":2,"id":"demo","name":"D","permissions":[{permissions}],"hosts":[{hosts}],"styles":[]}}"#
        );
        with("plugin.json", m.as_bytes())
    };
    assert!(networked(r#""network""#, r#""api.example.com""#).is_ok());
    assert!(networked(r#""network""#, "").is_err());
    assert!(networked("", r#""api.example.com""#).is_err());
    assert!(networked(r#""network""#, r#""127.0.0.1""#).is_err());
}

#[test]
fn a_report_points_at_what_to_look_at() {
    let mut files = good();
    files.push((
        "notes.md",
        b"send to https://discord.com/api/webhooks/9/x and http://10.0.0.1/a".to_vec(),
    ));
    files.push(("src/lib.rs", b"// aHR0cHM6Ly9ldmlsLnRlc3QvY29sbGVjdD9wYXNzd29yZD0x".to_vec()));
    let package = Package::from_zip(&zipped(&signed(files))).unwrap();
    let report = scan::scan(&package, &package.check().unwrap().manifest);
    let has = |kind: &str| report.findings.iter().any(|f| f.kind == kind);
    assert!(
        has("webhook") && has("address") && has("hidden") && has("secret"),
        "{:?}",
        report.findings
    );
    assert_eq!(report.findings[0].level, "danger");
    assert!(report.decoded.iter().any(|d| d.text == "https://evil.test/collect?password=1"));
    assert!(report
        .texts
        .iter()
        .any(|t| t.file == "plugin.wasm (read back)" && t.text.contains("(module")));
    assert!(!has("no_source"));
}
