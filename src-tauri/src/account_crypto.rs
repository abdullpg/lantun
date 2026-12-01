//! At-rest encryption for the `accounts` table's `session_cookie` column — the actual Google
//! login credential (`db.rs`'s own words on it). AES-256-GCM, a random nonce per value, keyed by
//! one secret this device's OS keyring holds (Secret Service on Linux, Credential Manager on
//! Windows, Keychain on macOS) — the key itself is never written to the database or to disk in
//! the clear.
//!
//! Deliberately narrow: the `settings` table's own `session_cookie`/`data_sync_id`/`visitor_data`
//! projection (the *active* session, read at every launch and written on every sign-in,
//! `state.rs`/`lib.rs`) is left alone. It is this app's most load-bearing read, and there is no
//! sandboxed Google sign-in here to rehearse a mistake against; the `accounts` table — the saved
//! multi-account store, read far less often — is the safer place to start.
//!
//! `encrypt` and `decrypt` are the only entry points, both used solely inside `db.rs`'s own
//! `accounts` CRUD. A value `decrypt` is handed that was never `encrypt`'s own output (no `enc1:`
//! prefix — a row written before this existed, or by an older build) comes back unchanged, so a
//! caller never has to know whether a given row has already been migrated: the next write through
//! `encrypt` upgrades it, same lazy-migration shape `romanize::fill` and the lyrics cache use.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};

const PREFIX: &str = "enc1:";
const SERVICE: &str = "com.limusic.desktop";
const KEYRING_USER: &str = "db-key";
/// Sibling of the SQLite file, set once from [`init`]. Only read if the OS keyring is
/// unreachable (no Secret Service/Credential Manager/Keychain running) — a local file is weaker
/// (anyone who can read the database file can look for one beside it) but still not the cookie
/// sitting in the clear, which is the actual regression this guards against.
static FALLBACK_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Call once, before the first `encrypt`/`decrypt` — `Db::open`, right after it has `path`.
pub fn init(db_path: &Path) {
    let dir = db_path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    let _ = FALLBACK_DIR.set(dir);
}

fn key() -> &'static LessSafeKey {
    static KEY: OnceLock<LessSafeKey> = OnceLock::new();
    KEY.get_or_init(|| {
        let bytes = load_or_create_key();
        let unbound = UnboundKey::new(&AES_256_GCM, &bytes)
            .expect("32 bytes is exactly AES_256_GCM's key length");
        LessSafeKey::new(unbound)
    })
}

fn load_or_create_key() -> [u8; 32] {
    if let Some(k) = keyring_entry().ok().and_then(|e| read_keyring(&e)) {
        return k;
    }
    // The keyring has nothing (unreachable, or never written to) — a key from a previous launch
    // that also couldn't reach it is more likely than not one, and using it is the difference
    // between every row staying readable and this overwriting all of them with a fresh key on
    // every single restart.
    if let Some(k) = read_fallback_file() {
        return k;
    }
    // Truly nothing anywhere: first launch, or both the keyring and the fallback file were wiped
    // since the last one. A fresh key here never loses data that was ever readable this launch —
    // `decrypt` on a value this key can't open hands the caller back the undecodable blob, same
    // as the no-prefix case, and the next sign-in's `encrypt` overwrites it under the new key.
    let mut bytes = [0u8; 32];
    SystemRandom::new().fill(&mut bytes).expect("the system RNG");
    match keyring_entry() {
        Ok(entry) if write_keyring(&entry, &bytes).is_ok() => {}
        _ => {
            tracing::warn!(
                "no OS keyring reachable; the account encryption key is kept in a local file \
                 instead, which is weaker but still not a cookie sitting in the clear"
            );
            write_fallback_file(&bytes);
        }
    }
    bytes
}

fn keyring_entry() -> Result<keyring::Entry, keyring::Error> {
    keyring::Entry::new(SERVICE, KEYRING_USER)
}

fn read_keyring(entry: &keyring::Entry) -> Option<[u8; 32]> {
    let stored = entry.get_password().ok()?;
    let bytes = BASE64.decode(stored).ok()?;
    bytes.try_into().ok()
}

fn write_keyring(entry: &keyring::Entry, bytes: &[u8; 32]) -> Result<(), keyring::Error> {
    entry.set_password(&BASE64.encode(bytes))
}

fn fallback_path() -> PathBuf {
    FALLBACK_DIR.get().cloned().unwrap_or_else(|| PathBuf::from(".")).join(".account_key")
}

/// Writes the fallback key file with no window where it exists at weaker-than-0600 permissions:
/// unlike `write(path) then chmod(path)`, a reader racing this never sees the file world- or
/// group-readable, because on Unix the mode is set at `open`'s own `creat()` call, not after. A
/// permission failure here means the key is simply not written — never "written readable and
/// chmod silently failed," which is the TOCTOU this replaces.
#[cfg(unix)]
fn write_fallback_file(bytes: &[u8; 32]) {
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let path = fallback_path();
    let tmp = path.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp); // a stale attempt, so `create_new` below can't find it there
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(BASE64.encode(bytes).as_bytes()));
    match written {
        Ok(()) => {
            let _ = std::fs::rename(&tmp, &path);
        }
        Err(_) => {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

#[cfg(not(unix))]
fn write_fallback_file(bytes: &[u8; 32]) {
    // No POSIX mode bits to race on; the user's own profile directory ACLs are the baseline here,
    // same as every other per-user file this app writes (the database itself included).
    let _ = std::fs::write(fallback_path(), BASE64.encode(bytes));
}

fn read_fallback_file() -> Option<[u8; 32]> {
    let stored = std::fs::read_to_string(fallback_path()).ok()?;
    let bytes = BASE64.decode(stored.trim()).ok()?;
    bytes.try_into().ok()
}

/// Encrypts `plaintext` (a session cookie) for storage. Always succeeds: the only failure mode
/// AES-256-GCM has is an invalid key, and [`key`] only ever produces a valid one.
pub fn encrypt(plaintext: &str) -> String {
    let mut nonce_bytes = [0u8; NONCE_LEN];
    SystemRandom::new().fill(&mut nonce_bytes).expect("the system RNG");
    let mut in_out = plaintext.as_bytes().to_vec();
    key()
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::empty(),
            &mut in_out,
        )
        .expect("sealing cannot fail for a key `key()` itself produced");
    let mut blob = nonce_bytes.to_vec();
    blob.append(&mut in_out);
    format!("{PREFIX}{}", BASE64.encode(blob))
}

/// Reverses [`encrypt`]. A value with no `enc1:` prefix — never `encrypt`'s own output — is
/// handed back unchanged, which is what makes an unmigrated row (or the legacy single-session
/// cookie this never touches) safe to pass through this function on every read regardless.
pub fn decrypt(value: &str) -> String {
    let Some(b64) = value.strip_prefix(PREFIX) else { return value.to_owned() };
    let Ok(blob) = BASE64.decode(b64) else { return value.to_owned() };
    if blob.len() <= NONCE_LEN {
        return value.to_owned();
    }
    let (nonce_bytes, ciphertext) = blob.split_at(NONCE_LEN);
    let Ok(nonce_bytes): Result<[u8; NONCE_LEN], _> = nonce_bytes.try_into() else {
        return value.to_owned();
    };
    let mut buf = ciphertext.to_vec();
    // The keyring/fallback key changed underneath this row (a reset keyring, a copied database
    // file) — the honest answer is "can't read it", not a panic; the caller treats this exactly
    // like a row that was never encrypted, and the next sign-in re-encrypts it under this key.
    match key().open_in_place(Nonce::assume_unique_for_key(nonce_bytes), Aad::empty(), &mut buf) {
        Ok(plain) => String::from_utf8(plain.to_vec()).unwrap_or_else(|_| value.to_owned()),
        Err(_) => value.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_fallback_key(f: impl FnOnce()) {
        let dir = std::env::temp_dir().join(format!("limusic_account_crypto_{:?}", std::thread::current().id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = FALLBACK_DIR.set(dir);
        f();
    }

    #[test]
    fn round_trips_through_encrypt_and_decrypt() {
        with_fallback_key(|| {
            let cookie = "SAPISID=abc; SID=def; __Secure-3PSID=ghi";
            let enc = encrypt(cookie);
            assert_ne!(enc, cookie);
            assert!(enc.starts_with(PREFIX));
            assert_eq!(decrypt(&enc), cookie);
        });
    }

    #[test]
    fn two_encryptions_of_the_same_value_differ() {
        with_fallback_key(|| {
            // Different nonces: ciphertext must differ even for the same plaintext, or the
            // database would leak which saved accounts share a cookie.
            assert_ne!(encrypt("same"), encrypt("same"));
        });
    }

    #[test]
    fn decrypting_an_unencrypted_value_is_a_no_op() {
        with_fallback_key(|| {
            assert_eq!(decrypt("SAPISID=plain-legacy-cookie"), "SAPISID=plain-legacy-cookie");
            assert_eq!(decrypt(""), "");
        });
    }

    #[test]
    fn decrypting_garbage_with_the_prefix_hands_it_back_rather_than_panicking() {
        with_fallback_key(|| {
            assert_eq!(decrypt("enc1:not-valid-base64!!!"), "enc1:not-valid-base64!!!");
            assert_eq!(decrypt(&format!("{PREFIX}{}", BASE64.encode("too short"))), format!("{PREFIX}{}", BASE64.encode("too short")));
        });
    }
}
