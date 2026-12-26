# Ikut ngoprek Lantun

Lantun fork pribadi dari [Limusic](https://github.com/SimoHypers/limusic), jadi aturannya santai.

## Lapor bug

Buka [issue](https://github.com/abdullpg/lantun/issues) dengan tiga hal: versi (Settings > About),
sistem operasi, dan langkah supaya bugnya muncul. Rekaman layar sangat membantu untuk soal tampilan.

Bug yang juga ada di Limusic asli lebih baik dilaporkan ke
[repo Limusic](https://github.com/SimoHypers/limusic/issues).

## Kirim perubahan

1. Satu PR satu urusan, jelaskan kenapa, bukan cuma apa.
2. Sebelum kirim: `npm run check` dan `npm test` di folder `ui`, lalu `cargo test --workspace` dan
   `cargo fmt`.
3. Perubahan tampilan sertakan tangkapan layar.

## Plugin

Plugin tidak perlu PR ke sini. Buat daftar sendiri, atau kirim PR ke
[abdullpg/data](https://github.com/abdullpg/data) folder `@lantun`. Lihat
[docs/PLUGINS.md](docs/PLUGINS.md).

## Keamanan

Menemukan celah? Pakai *security advisory* di GitHub, jangan issue publik.
