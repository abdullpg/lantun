//! At-rest encryption for credentials and session material stored by `db.rs`: saved Google
//! accounts plus their active `settings` projections, and third-party session tokens. AES-256-GCM
//! uses a random nonce per value and a secret held by the device OS keyring (Secret Service on
//! Linux, Credential Manager on Windows, Keychain on macOS); the key itself is never written to
//! the database or to disk in the clear.
//!
//! `encrypt` and `decrypt` are only used from `db.rs`. A value `decrypt` receives that was never
//! produced by `encrypt` (no `enc1:` prefix — a row written by an older build) comes back
//! unchanged. That makes encryption a safe lazy migration: old data remains readable and is
//! upgraded on its next write.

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
    let stored = off_runtime(|| keyring_entry().and_then(|e| e.get_password()));
    // Only a definite "no such entry" lets a new key be written to the keyring below. Any other
    // error (locked, service not up yet) may be hiding the real key, which must not be overwritten.
    let keyring_empty = matches!(stored, Err(keyring::Error::NoEntry));
    if let Some(k) = stored.ok().and_then(|v| BASE64.decode(v).ok()?.try_into().ok()) {
        return k;
    }
    // A key from a previous launch that couldn't reach the keyring either.
    if let Some(k) = read_fallback_file() {
        return k;
    }
    // Nothing usable anywhere: first launch, or the keyring is unreachable and there is no file.
    let mut bytes = [0u8; 32];
    SystemRandom::new().fill(&mut bytes).expect("the system RNG");
    // Read back through a fresh entry: only a key that is really there counts as stored.
    let kept = keyring_empty
        && off_runtime(|| {
            let encoded = BASE64.encode(bytes);
            keyring_entry()?.set_password(&encoded)?;
            Ok(keyring_entry()?.get_password()? == encoded)
        })
        .unwrap_or(false);
    if !kept {
        tracing::warn!(
            "no OS keyring reachable; the account encryption key is kept in a local file \
             instead, which is weaker but still not a cookie sitting in the clear"
        );
        write_fallback_file(&bytes);
    }
    bytes
}

/// Runs a keyring call on its own thread: the Secret Service client blocks on an executor of its
/// own, which must not happen on a thread already inside the async runtime.
fn off_runtime<T: Send>(
    call: impl FnOnce() -> Result<T, keyring::Error> + Send,
) -> Result<T, keyring::Error> {
    // Tests never touch the person's real keyring.
    if cfg!(test) {
        return Err(keyring::Error::NoStorageAccess("test build".into()));
    }
    std::thread::scope(|s| s.spawn(call).join())
        .unwrap_or_else(|_| Err(keyring::Error::NoStorageAccess("keyring thread failed".into())))
}

fn keyring_entry() -> Result<keyring::Entry, keyring::Error> {
    keyring::Entry::new(SERVICE, KEYRING_USER)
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

/// Reverses [`encrypt`]. A value with no `enc1:` prefix (a row from an older build) is handed
/// back unchanged. `None` means it is encrypted but this key cannot open it (reset keyring, copied
/// database): callers treat that as absent, never as a credential to send anywhere.
pub fn decrypt(value: &str) -> Option<String> {
    let Some(b64) = value.strip_prefix(PREFIX) else { return Some(value.to_owned()) };
    let blob = BASE64.decode(b64).ok()?;
    if blob.len() <= NONCE_LEN {
        return None;
    }
    let (nonce_bytes, ciphertext) = blob.split_at(NONCE_LEN);
    let nonce_bytes: [u8; NONCE_LEN] = nonce_bytes.try_into().ok()?;
    let mut buf = ciphertext.to_vec();
    let plain = key()
        .open_in_place(Nonce::assume_unique_for_key(nonce_bytes), Aad::empty(), &mut buf)
        .ok()?;
    String::from_utf8(plain.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_fallback_key(f: impl FnOnce()) {
        let dir = std::env::temp_dir()
            .join(format!("limusic_account_crypto_{:?}", std::thread::current().id()));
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
            assert_eq!(decrypt(&enc).as_deref(), Some(cookie));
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
            assert_eq!(
                decrypt("SAPISID=plain-legacy-cookie").as_deref(),
                Some("SAPISID=plain-legacy-cookie")
            );
            assert_eq!(decrypt("").as_deref(), Some(""));
        });
    }

    #[test]
    fn decrypting_garbage_with_the_prefix_is_none_rather_than_a_credential() {
        with_fallback_key(|| {
            assert_eq!(decrypt("enc1:not-valid-base64!!!"), None);
            assert_eq!(decrypt(&format!("{PREFIX}{}", BASE64.encode("too short"))), None);
        });
    }
}
