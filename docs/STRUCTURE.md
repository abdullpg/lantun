# Peta kode Lantun

Cari sesuatu di sini dulu, baru buka filenya. Aturannya sederhana: satu folder untuk satu urusan, dan file yang membesar menjadi folder dengan nama yang sama.

## Gambaran

| Folder | Isi |
| --- | --- |
| `src-tauri/` | Aplikasi desktop (Rust, Tauri). |
| `ui/` | Antarmuka (Svelte 5). |
| `crates/` | Pustaka yang bisa dites sendiri: `innertube`, `player`, `karaoke`, `listen-protocol`, `sync-server`, `plugin-api`, `plugin-host`. |
| `scripts/` | Setup, build, dan cek per platform. Lihat [scripts/README.md](../scripts/README.md). |
| `plugins/` | Clone repo `abdullpg/data` (daftar plugin siap pasang), diabaikan git repo ini. Kode plugin ada di repo `abdullpg/lantun-plugins`. |

## `src-tauri/src`

| Folder | Kalau mau mengubah |
| --- | --- |
| `app/` | Proses start: `boot`, `setup`, event jendela, daftar command (`handlers`), penyesuaian Linux. |
| `commands/` | Command yang dipanggil UI, satu file per fitur. Command baru juga didaftarkan di `app/handlers.rs`. |
| `state/` | Antrean dan pemutaran: `start`, `advance` (pindah lagu), `queue_edit`, `radio`, `history`, `persist`, `together`, `link`. |
| `audio/` | EQ, AutoEq, spektrum, meter, proxy audio. |
| `vocal/` | Lirik (`lyrics/`), terjemahan, romanisasi, karaoke, akun Limusic Lyrics. |
| `library/` | Database (`db/`), impor Spotify (`import/`), unduhan, cache, backup, file lokal, statistik. |
| `youtube/` | Mengambil stream: orchestrator, cipher, PoToken, login, video. |
| `services/` | Last.fm, ListenBrainz, Discord, Listen Together, device link. |
| `desktop/` | Tray, jendela mini, hotkey, tombol media, notifikasi, taskbar. |
| `system/` | HTTP, enkripsi, diagnostik, pemantau proses web. |
| `plugins/` | Menjalankan plugin, izin akses, sumber plugin. |

Folder domain dipetakan ulang di `lib.rs` (`use audio::{…}`), jadi di kode tetap ditulis `crate::lyrics`, bukan `crate::vocal::lyrics`.

## `crates`

- `player/src`: `playback`, `transition` (crossfade), `controls`, `analysis`, `filters`, `mpv`, `eq`, `rack`.
- `innertube/src/endpoints`: satu file per kelompok endpoint; parsernya di `models/`.

## `ui/src/lib`

| Folder | Isi |
| --- | --- |
| `api/` | Semua panggilan ke backend. Impor tetap dari `$lib/api`. |
| `player/state/` | State pemutar dan aksinya. Impor tetap dari `player.svelte`. |
| `components/<fitur>/` | Komponen, dikelompokkan sama seperti di bawah. |
| `audio/`, `lyrics/`, `library/`, `motion/`, `theme/`, `rain/`, `integrations/`, `system/`, `plugins/` | Logika per fitur, beserta tesnya (`*.check.ts`). |

CSS global ada di `ui/src/routes/styles/`. `layout.css` hanya berisi impor, dan urutannya adalah urutan cascade: file belakangan mengalahkan file sebelumnya.

Lirik kinetik di mode teater ada di `lyrics/kinetic/`: `core.ts` (waktu, pegas, pemilih gaya), `styles/` dan `css/` (satu file per gaya), `live.ts` (latar sampul), `light.ts` (sorot). Panggungnya `components/lyrics/KineticStage.svelte`. Foto, kertas, dan font ada di `ui/static/`.

Gaya 3D terpisah di `lyrics/webgl/` (`index.ts` pintu masuk): `hall.ts`/`lorong.ts` (galeri malam) dan `sky.ts`/angkasa (langit bintang ber-parallax). Satu kanvas bersama per gaya, bukan per baris; tanpa WebGL ada cadangan CSS. Stack lensa sinematik (flare, vignette mengikuti arah cahaya `--kx-lx/ly`, chromatic aberration, depth-of-field, grain) memakai rig `.kx-light` yang sudah ada di `css/light.css`, bukan lapisan layar baru; motion blur (smear) ada di `styles/common.ts` dan transisi tiap gaya.

## Kebiasaan

- Tes Rust yang panjang ditaruh di `tests.rs` di sebelah kodenya.
- Beberapa tes UI membaca source Rust atau TypeScript sebagai teks. Kalau memindah fungsi, jalankan `npm test`.
- File di `commands/` dan `state/` memakai `use super::*;`; impor bersama ada di `mod.rs`.

## Yang belum dipecah

Halaman Svelte besar (`SettingsDialog`, editor lirik, halaman playlist, `TheaterMode`) berisi state yang dipakai bersama di satu komponen. Memecahnya mengubah perilaku, jadi butuh uji interaksi dulu.

Dua tes crossfade di `crates/player` kadang gagal karena sensitif waktu (sudah begitu sebelum penataan). Jalankan ulang kalau hanya itu yang gagal.
