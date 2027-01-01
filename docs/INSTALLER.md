# Installer

## Keadaan sekarang

- **LantunSetup** (`installer/`), installer sendiri dalam Rust, ikut rilis sejak 3.101.724 dan
  jadi unduhan utama. Bisa memasang, memperbarui, memperbaiki, turun versi, dan mencopot; diuji di
  sandbox, baru mulai dipakai di PC sungguhan.
- **LantunSetup satu-satunya installer Windows**, termasuk untuk update otomatis (diberi
  `/UPDATE`: tanya dulu, ganti berkas, buka Lantun lagi). NSIS dan `.msi` bawaan Tauri tidak
  dibangun lagi. Pemasangan lama dari `-setup.exe` diperbarui di tempat; yang dari `.msi` harus
  dicopot dulu lewat Windows.

## Untuk semua orang (butuh admin)

- Foldernya tetap `C:\Program Files\Lantun`, tidak bisa diganti, supaya akun tanpa admin tidak bisa
  menukar berkas yang dijalankan akun lain. Entri Windows di HKLM, pintasan di Start menu dan desktop
  bersama.
- Izin baru diminta saat tombol pasang ditekan. Kalau disetujui, salinan admin membuka jendelanya
  sendiri dan meneruskan (`--go`, hanya berlaku dengan admin). Kalau ditolak, tidak ada yang berubah
  dan muncul **Balik** serta **Coba lagi**.
- Perbarui, perbaiki, dan copot atas pemasangan seperti ini meminta izin yang sama, termasuk update
  otomatis. Saat dicopot, `uninstall.exe` dipindah ke `C:\Windows\Temp` dan dihapus Windows saat
  PC dinyalakan ulang.
- "Hapus semuanya" membersihkan profil akun yang menjalankannya. Kalau akun biasa meminjam password
  admin lain, profilnya sendiri tetap ada.
- Di sandbox tidak ada permintaan izin sungguhan; `LANTUN_SETUP_UAC=deny` memerankan penolakan.

## Bunyi dan benda

- Tiap langkah memukul satu nada (slendro, tiruan bilah gamelan, dibuat dengan WebAudio, tanpa berkas
  suara). Di akhir nada-nada yang dilewati dimainkan lagi, melambat, dengan gong di nada terakhir.
  Diam selama memuat dan memasang. Tombol ♪ di kepala jendela mematikannya; pilihan itu ikut ke
  jendela admin (`--quiet`).
- Foto benda bisa diangkat atau diketuk; tidak bisa saat pekerjaan berjalan.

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

`node scripts/build.mjs` membangun aplikasi, lalu membungkus LantunSetup ke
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
| `/UPDATE` atau `--update` | Halaman "yang baru" dengan **Perbarui** atau **Nanti**; Lantun dibuka lagi di kedua pilihan |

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

`latest.json` ada sejak 3.101.724. Butuh tanda tangan dengan kunci pemilik: workflow rilis
membuatnya sendiri kalau secret `TAURI_SIGNING_PRIVATE_KEY` terpasang di repo; kalau tidak, buat di
komputer pemilik dengan `scripts/release-windows.sh` lalu unggah.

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
