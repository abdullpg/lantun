# Installer

## Keadaan sekarang

- **Yang dirilis** masih installer bawaan Tauri (NSIS `-setup.exe` dan `.msi`).
- **LantunSetup** (`installer/`) adalah installer sendiri dalam Rust. Sudah bisa memasang,
  memperbarui, memperbaiki, turun versi, dan mencopot, tetapi **belum ikut rilis** dan baru diuji di
  sandbox, belum pernah memasang di PC sungguhan.

## Mencobanya tanpa menyentuh PC

```bash
node installer/coba.mjs fresh --build     # bangun, lalu buka sebagai pemasangan baru
node installer/coba.mjs older             # ada versi lama
node installer/coba.mjs same|newer|uninstall
node installer/coba.mjs older --update    # cara updater memanggilnya
node installer/coba.mjs fresh --no-webview
```

Semua terjadi di `%TEMP%\LantunSetupSandbox-<skenario>`: folder tiruan untuk Local, Roaming, Start
menu, desktop, dan registry (`registry.json`). Di sandbox Lantun tidak pernah dijalankan, karena akan
memakai profil asli.

## Kapan PC asli disentuh

Hanya kalau ketiganya terpenuhi: build release, aplikasinya ditempel di ujung exe (`--pack`), dan
tanpa `--sandbox`. Selain itu selalu sandbox. `uninstall.exe` yang tertinggal di dalam sandbox tetap
tahu dirinya di sandbox.

## Membuat yang sungguhan

`node scripts/build.mjs` membangun aplikasi dan NSIS, lalu sekalian membungkus LantunSetup ke
`target/release/bundle/lantun-setup/LantunSetup_<versi>_x64.exe`. `node scripts/build.mjs --setup`
hanya membungkus ulang dari build terakhir.

Manual: siapkan folder berisi `lantun.exe`, `libmpv-2.dll`, dan `vcruntime/`, jalankan
`node installer/data.mjs`, lalu
`cargo build --release --manifest-path installer/Cargo.toml`, lalu
`lantun-setup.exe --pack <folder> --out <berkas.exe>` (isinya dipadatkan LZMA dan ditempel di ujung).

Versi diambil dari `src-tauri/tauri.conf.json`.

## Perilaku

| Keadaan | Yang terjadi |
|---|---|
| Belum terpasang | Changelog, lisensi, untuk siapa, folder dan pintasan |
| Versi lama | Update; pintasan yang sudah ada dipertahankan |
| Versi sama | Perbaiki |
| Versi lebih baru | Dibiarkan, kecuali diminta turun |
| Terpasang lewat MSI | Ditolak |
| Lantun masih terbuka | Ditolak, tidak ada berkas yang diganti |
| Disk kurang | Ditolak |
| `/UPDATE` atau `--update` | Tanpa pertanyaan: progres, lalu Lantun dibuka lagi |

Berkas baru disiapkan di samping yang lama lalu ditukar; kalau gagal, yang lama dikembalikan.
Daftar berkas yang dipasang dicatat di `install-manifest.json`, dan copot hanya menghapus itu.
"Hapus semuanya" juga menghapus profil (`com.lantun.desktop`, dan `com.limusic.desktop` kalau
Limusic asli tidak terpasang). Log: `%LOCALAPPDATA%\Lantun\logs\setup.log`.

## PC tanpa WebView2

Halaman installer dan Lantun digambar WebView2. Kalau tidak ada, `crates/nowebview` menampilkan
kartu yang digambar sendiri (GDI): unduh pemasang resmi Microsoft, cek tanda tangannya, pasang, lalu
lanjut. Aplikasi utama memakai kartu yang sama. Kartu itu juga dipakai saat data lama dipindahkan.

## Update dari dalam aplikasi (Windows)

1. Aplikasi membaca `latest.json` rilis terbaru.
2. Installer diunduh diam-diam ke folder cache aplikasi (`updates/<versi>.bin`) dan dipakai lagi
   setelah aplikasi ditutup. Tanda tangannya dicek sebelum dipakai ulang dan sebelum dijalankan.
3. Banner muncul: **Pasang dan Mulai Ulang** atau **Nanti**.

**Rilis terakhir (`lantun-v2.2912.230122`) tidak punya `latest.json`**, jadi aplikasi belum pernah
menemukan update. `latest.json` butuh tanda tangan dengan kunci pemilik
(`scripts/release-windows.sh`).

macOS dan Linux: tombol di Settings membuka halaman rilis.

## Data lama (`com.limusic.desktop`)

Saat pertama dibuka, Lantun menyalin profil lama ke `com.lantun.desktop`, termasuk database
dengan path di dalamnya diarahkan ke folder baru. Folder lama tidak diubah. Perlu ruang disk
sebesar profil lama. Kalau gagal, aplikasi berhenti dan mencoba lagi saat dibuka berikutnya.
Perubahan sesudah pindah tidak mengalir balik ke folder lama.

## Letak data

| Folder | Isi |
|---|---|
| Data: `%APPDATA%\com.lantun.desktop` | `db/` (database), `logs/`, `downloads/`, `covers/`, `plugins/`, `wallpaper/` |
| Lokal: `%LOCALAPPDATA%\com.lantun.desktop` | `cache/` (`audio`, `stream`, `karaoke`, `player`, `updates`), `models/`, `runtime/`, `EBWebView/` |

Isi folder lokal bisa diunduh atau dibuat ulang, jadi tidak ikut profil roaming. Di macOS dan Linux
keduanya satu folder. Perpindahan cache keluar dari folder data berjalan tiap aplikasi dibuka, hanya
memindah nama (tidak menyalin), dan dicoba lagi kalau gagal. Skema database diperbarui sendiri saat
dibuka (`library/db/schema.rs`).
