# Cari Lewat Lirik Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Mengetik potongan lirik di halaman Search menampilkan lagunya, dan klik memutarnya dari baris itu.

**Architecture:** Tabel FTS5 `lyrics_fts` (satu entri per baris lirik) dijaga trigger SQLite pada `lyrics_cache`. Perintah Tauri `search_lyrics` menggabungkan hasil dengan info lagu, halaman Search menampilkannya.

**Tech Stack:** Rust, rusqlite 0.32 bundled (SQLite 3.46), Tauri 2, SvelteKit.

**Spec:** `docs/superpowers/specs/2026-12-06-cari-lirik-design.md`

## Global Constraints

- Tanpa dependensi baru.
- `tokenize = 'trigram remove_diacritics 1'`.
- Kata query minimal 3 karakter; semua kata di satu baris; satu hasil per lagu; maksimal 20.
- Penyimpanan lirik tidak boleh gagal karena indeks.
- Commit di `main`, tanpa branch baru, tanpa push.
- Build dan tes dijalankan satu per satu, tidak paralel.

## Review Focus

- Query berisi tanda baca (`hold on,`) atau sintaks FTS (`"`, `*`, `OR`, `NEAR(`): dicari sebagai teks, tidak error (Task 1).
- Query kosong atau semua kata < 3 karakter: hasil kosong (Task 1).
- Offset negatif lebih besar dari waktu baris: mulai dari 0, bukan negatif (Task 1).
- Database lama yang sudah berisi lirik, dibuka dua kali: terindeks sekali, tidak dobel (Task 1).
- Mengetik pencarian baru saat yang lama belum selesai: hasil lama tidak menimpa (Task 3).

---

### Task 1: Indeks dan pencarian di database

**Files:**
- Modify: `src-tauri/src/db.rs` (`Db::open` setelah migrasi `user_version` dan `migrate_plays`; method baru dekat `put_lyrics`; tes di `mod tests`)

**Interfaces:**
- Produces: `pub struct LyricMatch { pub video_id: String, pub line: String, pub translation: Option<String>, pub start: Option<f64> }` dan `pub fn Db::search_lyrics(&self, query: &str) -> Vec<LyricMatch>`. Urut `rank`, boleh beberapa entri per lagu (pemanggil yang menyaring). `start` = `(time_ms + offset_ms) / 1000`, minimal `0.0`; `None` bila baris tanpa `time_ms`.

- [ ] **Step 1: Tulis tes yang gagal**

```rust
fn lyr(text: &str, offset: i64) -> String {
    format!(r#"{{"offset_ms":{offset},"lines":[{{"time_ms":5000,"text":"{text}","translation":"selamat tinggal"}}]}}"#)
}

#[test]
fn lyric_search_follows_the_cache() {
    let d = db();
    d.put_lyrics("a", Some(&lyr("Hold on, don't let go", 500)), 1);
    let hit = &d.search_lyrics("hold on")[0];
    assert_eq!((hit.video_id.as_str(), hit.start), ("a", Some(5.5)));
    assert_eq!(d.search_lyrics("tinggal").len(), 1);
    d.put_lyrics("a", Some(&lyr("Dernière danse", -9000)), 2);
    assert!(d.search_lyrics("hold").is_empty());
    assert_eq!(d.search_lyrics("derniere")[0].start, Some(0.0));
    d.put_lyrics("j", Some(&lyr("夜に駆ける君と", 0)), 3);
    assert_eq!(d.search_lyrics("駆ける")[0].video_id, "j");
    d.delete_lyrics("a");
    assert!(d.search_lyrics("derniere").is_empty());
    d.clear_lyrics_cache();
    assert!(d.search_lyrics("駆ける").is_empty());
}

#[test]
fn lyric_search_takes_input_as_text() {
    let d = db();
    d.put_lyrics("a", Some(&lyr("Hold on, don't let go", 0)), 1);
    assert_eq!(d.search_lyrics("hold, on? don't!").len(), 1);
    for q in ["", "  ", "on go", "\"", "***", "NEAR(", "hold OR zzz"] {
        assert!(d.search_lyrics(q).is_empty(), "{q}");
    }
}

#[test]
fn lyrics_that_cannot_be_indexed_are_still_saved() {
    let d = db();
    d.put_lyrics("bad", Some("not json"), 1);
    d.put_lyrics("none", None, 1);
    assert_eq!(d.get_lyrics("bad", 1, 60), Some(Some("not json".into())));
}

#[test]
fn lyrics_saved_before_the_index_are_backfilled_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.db");
    {
        let d = Db::open(&path).unwrap();
        d.0.lock().unwrap().execute_batch(
            "DROP TRIGGER lyrics_fts_ai; DROP TRIGGER lyrics_fts_au; DROP TRIGGER lyrics_fts_ad; DROP TABLE lyrics_fts;",
        ).unwrap();
        d.put_lyrics("a", Some(&lyr("Hold on", 0)), 1);
    }
    drop(Db::open(&path).unwrap());
    assert_eq!(Db::open(&path).unwrap().search_lyrics("hold").len(), 1);
}
```

- [ ] **Step 2: Pastikan gagal** — `cd src-tauri && cargo test --lib lyric` → gagal kompilasi, `search_lyrics` tidak ada.

- [ ] **Step 3: Implementasi**

Skema, dibuat dan diisi dalam satu transaksi hanya bila `lyrics_fts` belum ada di `sqlite_master`; gagal cukup `tracing::warn!`:

```sql
CREATE VIRTUAL TABLE lyrics_fts USING fts5(
  video_id UNINDEXED, time_ms UNINDEXED, text, translation, romanized,
  tokenize = 'trigram remove_diacritics 1');
CREATE TRIGGER lyrics_fts_ai AFTER INSERT ON lyrics_cache BEGIN
  INSERT INTO lyrics_fts
  SELECT new.video_id, json_extract(value,'$.time_ms'), json_extract(value,'$.text'),
         json_extract(value,'$.translation'), json_extract(value,'$.romanized')
  FROM json_each(CASE WHEN json_valid(new.lyrics) THEN new.lyrics ELSE '{}' END, '$.lines');
END;
```

`lyrics_fts_au` = `AFTER UPDATE OF lyrics`: hapus `WHERE video_id = old.video_id`, lalu insert yang sama. `lyrics_fts_ad` = `AFTER DELETE`: hapus saja. Isi awal memakai SELECT yang sama dari `lyrics_cache, json_each(...)`.

Query: pecah per spasi, `trim_matches(|c: char| !c.is_alphanumeric())`, buang kata `< 3` chars, kutip tiap kata (`"` digandakan), gabung ` AND `. `offset_ms` diambil lewat join ke `lyrics_cache`. `LIMIT 500`.

- [ ] **Step 4: Pastikan lulus** — `cargo test --lib lyric` → PASS, lalu `cargo test --lib` → semua PASS.

- [ ] **Step 5: Commit** — `git add src-tauri/src/db.rs docs/superpowers && git commit -m "feat(lyrics): indeks FTS5 untuk mencari baris lirik"`

### Task 2: Perintah pencarian dan putar dari posisi

**Files:**
- Modify: `src-tauri/src/offline.rs`, `src-tauri/src/commands.rs` (dekat `search_offline` dan `play`), `src-tauri/src/state.rs` (`play_song`), `src-tauri/src/lib.rs` (daftar command), `ui/src/lib/api.ts`, `ui/src/lib/player.svelte.ts` (`playSong`)

**Interfaces:**
- Consumes: `Db::search_lyrics`, `LyricMatch` (Task 1).
- Produces:
  - `pub struct LyricHit { pub song: SongItem, pub line: String, pub translation: Option<String>, pub start: Option<f64> }` (Serialize)
  - `pub fn offline::lyric_hits(db: &Db, query: &str, playable_only: bool) -> Vec<LyricHit>`
  - command `search_lyrics(query: String, playable_only: bool)`; command `play(item, start: Option<f64>)`
  - TS: `api.searchLyrics(query: string, playableOnly: boolean): Promise<LyricHit[]>`, `api.play(song, start?)`, `playSong(song, start?)`

- [ ] **Step 1: Tes yang gagal** (`mod tests` di `offline.rs`)

```rust
#[test]
fn lyric_hits_are_one_per_known_song() {
    let db = Db::open(std::path::Path::new(":memory:")).unwrap();
    let two = r#"{"lines":[{"time_ms":1000,"text":"hold on"},{"time_ms":2000,"text":"hold on again"}]}"#;
    db.put_lyrics("known", Some(two), 1);
    db.put_lyrics("unknown", Some(two), 1);
    let song = SongItem { video_id: "known".into(), title: "T".into(), ..Default::default() };
    db.put_song_meta("known", &serde_json::to_string(&song).unwrap());
    let hits = lyric_hits(&db, "hold", false);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].song.video_id, "known");
    assert!(lyric_hits(&db, "hold", true).is_empty()); // audionya tidak tersimpan
}
```

- [ ] **Step 2: Pastikan gagal** — `cargo test --lib lyric_hits` → `lyric_hits` tidak ada.

- [ ] **Step 3: Implementasi pencarian.** Pisahkan bagian pengumpul `known` dari `offline::songs` menjadi fungsi yang dipakai keduanya (termasuk judul dari baris download). `playable_only` menyaring dengan id dari `songs(db)`. Satu hit per `video_id` (yang pertama), berhenti di 20.

- [ ] **Step 4: Putar dari posisi.** `play_song(seed)` tetap ada dan memanggil `play_song_at(seed, None)`. Di `play_song_at`, setelah cabang `link_route` dan tamu Listen Together, bila `start` berhingga dan `> 0`, isi `pending_seek` dengan `(video_id, start)` seperti `play_index_at`. Jangan sentuh `latest_position`. Tamu dan perangkat tertaut memutar dari awal.

- [ ] **Step 5: Cek** — `cargo test --lib` PASS, `cargo clippy --all-targets -- -D warnings` bersih, `cd ../ui && pnpm check` bersih.

- [ ] **Step 6: Commit** — `git commit -am "feat(lyrics): perintah search_lyrics dan putar dari posisi"`

### Task 3: Bagian "Di lirik" di halaman Search

**Files:**
- Modify: `ui/src/routes/search/+page.svelte`, `ui/src/lib/locales/en.json`, `ui/src/lib/locales/id.json`

**Interfaces:**
- Consumes: `api.searchLyrics`, `LyricHit`, `playSong(song, start?)` (Task 2).

- [ ] **Step 1: Tambah key** `search.in_lyrics`: en `"In lyrics"`, id `"Di lirik"`.

- [ ] **Step 2: Implementasi.** State `lyricHits`, diisi di `runSearch` tanpa menunggu pencarian online, dengan penjaga `latest !== q`; dikosongkan saat query baru dan di `clearSearch`. Panggilan online: `playableOnly = false`; bila jatuh ke cabang offline, ambil ulang dengan `true`. Tampil hanya saat `cat === 'all'` dan ada hasil, setelah hasil utama: `TrackRow` dengan baris yang cocok (dan terjemahannya) di bawahnya, `onplay={() => playSong(hit.song, hit.start)}`. Cabang offline tidak menampilkan error bila ada hasil lirik.

- [ ] **Step 3: Cek** — `cd ui && pnpm check && pnpm test` PASS.

- [ ] **Step 4: Coba di aplikasi** (`cargo tauri dev`, tutup Limusic terpasang dulu): cari potongan lirik lagu yang pernah diputar; klik, lagu mulai di baris itu; ulangi dalam Offline Mode.

- [ ] **Step 5: Commit** — `git commit -am "feat(search): hasil dari lirik di halaman Search"`
