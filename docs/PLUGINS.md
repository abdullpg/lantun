# Plugin di Lantun

Dokumen ini untuk yang mengerjakan **aplikasinya**. Mau **membuat plugin**? Mulai dari
[abdullpg/lantun-plugins](https://github.com/abdullpg/lantun-plugins). Daftar resmi beserta `.zip`-nya
ada di [abdullpg/data, folder `@lantun`](https://github.com/abdullpg/data/tree/main/@lantun).

## Gambaran

Plugin adalah satu paket `.zip` bertanda tangan: `plugin.json`, boleh `plugin.wasm` (kode Rust),
CSS, gambar, dan kode sumbernya untuk dibaca. Kodenya tidak punya impor apa pun. Ia menerima satu
`Event`, menjawab satu `Reply`, lalu dibuang. Yang menjalankan jawabannya aplikasi, sesuai izin.

```
zip ──▶ Package::from_zip ──▶ check() ──▶ dialog persetujuan ──▶ <app data>/plugins/<id>
                                                                        │ hash disimpan saat dinyalakan
Event dari UI ──▶ plugin_event ──▶ wasmi (fuel, memori) ──▶ Reply ──▶ disaring izin ──▶ dijalankan
```

## Di mana apa

| Path | Isi |
|---|---|
| `crates/plugin-api` | kontrak: `Event`, `Reply`, `Action`, `Widget`, daftar izin (MIT) |
| `crates/plugin-host/src/lib.rs` | sandbox dan penyaringan jawaban |
| `crates/plugin-host/src/package.rs` | baca zip/folder, semua pemeriksaan, tanda tangan |
| `crates/plugin-host/src/css.rs` | penyaring CSS |
| `crates/plugin-host/src/scan.rs` | pemeriksa isi: alamat, teks tersamar, tanda bahaya |
| `crates/plugin-host/src/index.rs` | daftar plugin (`index.json`) |
| `src-tauri/src/plugins/mod.rs` | daftar terpasang, pasang, nyalakan, hapus |
| `src-tauri/src/plugins/events.rs` | kirim event, jalankan aksi |
| `src-tauri/src/plugins/access.rs` | internet, file, tautan, catatan aktivitas |
| `src-tauri/src/plugins/lists.rs` | sumber dan unduhan |
| `ui/src/lib/plugins/plugins.svelte.ts` | bagian layar dari jawaban plugin |
| `ui/src/lib/components/plugins/` | Pusat Plugin, dialog persetujuan, panel, pemeriksa |
| `plugins/` | clone repo `data`, daftar siap pasang (opsional, diabaikan git repo ini) |

## Identitas dan persetujuan

- `plugin.json` wajib `"kind": "lantun-plugin"` dan `"api": 2`.
- `plugin.sig` berisi kunci publik Ed25519 pembuatnya dan tanda tangan atas semua berkas lain.
  Pembaruan hanya diterima dari kunci yang sama.
- Kunci penerbit resmi ditulis di `plugins/mod.rs` (`OFFICIAL_KEY`); hanya itu yang bertanda "Resmi".
- Yang disimpan saat dinyalakan adalah hash isi, bukan sekadar "ya". Berkas berubah, plugin mati.
- Daftar resmi bisa menarik versi (`revoked`).

## Izin

| Izin | Aksi | Hanya saat ditekan |
|---|---|---|
| `toast` | `Toast` | |
| `skip` | `Skip` (maks 5 beruntun) | |
| `copy` | `Copy` | ya |
| `player` | `TogglePause`, `Previous` | ya |
| `audio` | `Audio` (limiter tetap, koreksi headphone tetap) | ya |
| `lyrics` | `Event::Lyrics` → `notes` | |
| `style` | CSS dan `vars` | |
| `panel` | `panel`, `OpenPanel` | `OpenPanel` ya |
| `network` | `Fetch` ke `hosts`, HTTPS saja, alamat privat diblokir | |
| `files` | `PickFile`, `SaveFile` (teks dan playlist saja) | ya |
| `links` | `OpenLink` (dikonfirmasi dialog sistem) | ya |

`network`, `files`, `links` butuh persetujuan tiga langkah di UI.

## Batas

| Batas | Nilai |
|---|---|
| Kerja per event (fuel) | 50 juta (8× untuk jawaban fetch dan file) |
| Memori | 16 MB |
| Zip / isi / per berkas / modul | 10 / 20 / 4 / 8 MB, 100 entri |
| Jawaban | 64 KB; 8 aksi, 16 perintah, 40 baris panel, 3 fetch |
| Fetch / file dibaca | 256 KB / 512 KB |
| State tersimpan | 8 KB |

## Mengubah kontrak

Ubah `crates/plugin-api`, salin ke `sdk/src/lib.rs` di repo `lantun-plugins`, naikkan `API` kalau tidak
kompatibel, dan jalankan `cargo test -p lantun-plugin-host`. Cek satu paket seperti cara aplikasi:

```sh
cargo run -p lantun-plugin-host --example run -- plugins/@lantun/dist/saring-versi-1.0.0.zip
```

## Batas kejujuran

Sandbox membatasi apa yang bisa dilakukan, bukan menilai niat. Plugin yang diberi internet bisa
mengirim apa yang dilihatnya. Pemindai membantu membaca, bukan antivirus. Kode sumber yang ikut
dikemas tidak diverifikasi sama dengan modulnya.

Shortcut darurat: `Ctrl+Alt+Shift+P`.
