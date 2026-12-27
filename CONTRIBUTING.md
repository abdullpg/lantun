# Ikut ngoprek Lantun

Lantun fork pribadi dari [Limusic](https://github.com/SimoHypers/limusic), jadi aturannya santai.

## Lapor bug

Buka [issue](https://github.com/abdullpg/lantun/issues) dengan tiga hal: versi (Settings > About),
sistem operasi, dan langkah supaya bugnya muncul. Rekaman layar sangat membantu untuk soal tampilan.

Bug yang juga ada di Limusic asli lebih baik dilaporkan ke
[repo Limusic](https://github.com/SimoHypers/limusic/issues).

## Kirim perubahan

1. Buat cabang dari `main`. Satu PR satu urusan, dan jelaskan kenapa, bukan cuma apa.
2. Sebelum kirim: `npm run check` dan `npm test` di folder `ui`, lalu `cargo test --workspace` dan
   `cargo fmt`. Di Windows cukup `scripts\windows\check.ps1`.
3. Perubahan tampilan sertakan tangkapan layar.

## Aturan kode dan tampilan

- Cari tempatnya dulu di [docs/STRUCTURE.md](docs/STRUCTURE.md). Satu folder untuk satu urusan.
- Animasi dan efek mengikuti [docs/UI-PERFORMANCE.md](docs/UI-PERFORMANCE.md): berhenti saat tidak
  terlihat, dan hormati setelan Gerak serta "reduce motion" dari sistem.
- Teks baru ditulis di `ui/src/lib/locales/en.json` dan `id.json`. Bahasa lain datang dari Limusic.
- Jangan commit kunci, token, atau data akun.

## Plugin

Plugin tidak perlu PR ke sini. Buat daftar sendiri, atau kirim PR ke
[abdullpg/lantun-plugins](https://github.com/abdullpg/lantun-plugins).

## English

Issues and pull requests in English are welcome. Include the version (Settings > About), your OS and
the steps to reproduce. Before a pull request, run the UI checks and `cargo test --workspace`.

## Keamanan

Menemukan celah? Pakai *security advisory* di GitHub, jangan issue publik.
