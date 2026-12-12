# <img src="src-tauri/icons/64x64.png" alt="" width="40" align="center"> Lantun

Klien desktop YouTube Music. Lantun adalah fork pribadi dari [Limusic](https://github.com/SimoHypers/limusic) karya SimoHypers dan kontributornya. Hampir seluruh mesin dan fiturnya berasal dari sana.

Lantun tidak berafiliasi dengan, dan tidak didukung oleh, Google, YouTube, maupun proyek Limusic.

## Status rilis

| Versi | Isi | Paket |
| --- | --- | --- |
| [1.0.0](https://github.com/abdullpg/lantun/releases/tag/lantun-v1.0.0) | Rilis pertama | Linux `.deb` |
| 1.1.0 (percobaan) | Tampilan dan animasi baru, ada di `main` | Belum dirilis |

Installer Windows dan macOS belum pernah dibuat. Workflow-nya ada di `.github/workflows/lantun-release.yml`, tetapi belum pernah berjalan.

## Pasang

Ubuntu 24.04+ atau Debian 13+:

```bash
sudo apt install ./Lantun_1.0.0_amd64.deb
```

Paket ini menggantikan paket `limusic`. Setelan, pustaka, dan login tetap karena ID aplikasinya sama. Pembaruan otomatis dimatikan; versi baru dipasang manual.

## Tampilan

Antarmuka Lantun 1.1.0-rc.3 dirender di browser dengan **data contoh** (lagu, artis, dan sampulnya rekaan). Di aplikasi terpasang, isinya dari YouTube Music.

![Player](assets/docs/lantun-player.png)

![Pencarian](assets/docs/lantun-search.png)

![Data & storage](assets/docs/lantun-settings.png)

## Yang berbeda dari Limusic

- Nama dan logo sendiri
- Lagu baru langsung tampil saat Play dan Next
- Visualizer di player dihapus; analyzer di halaman Audio tetap ada
- Mode teater dengan latar bergerak dari warna sampul (bisa dimatikan: **Efek teater**)
- Halaman Audio dengan rak efek, equalizer, dan preset headphone (AutoEq)
- Statistik dan Recap yang lebih lengkap
- 1.1: player dan sidebar lebih ringkas, lebar sidebar bisa digeser, indikator jeda lirik, grafik penyimpanan, animasi tab dan scroll
- 1.2: sidebar rel ikon dengan animasi buka/tutup, titlebar satu menu, beranda dengan motif gelombang, pencarian popup di tengah, Settings bertab kecil, panel pemutar bisa dilipat, tema Mono, dan opsi Sampul hidup

Tangkapan layar di atas masih dari 1.1.

Rincian ada di [CHANGELOG.md](CHANGELOG.md).

## Fitur dari Limusic

- Memutar langsung dari YouTube Music lewat libmpv, gapless, dengan normalisasi volume
- Lirik sinkron dari beberapa sumber, terjemahan, lirik mengambang, dan karaoke di komputer sendiri
- Unduhan dan mode offline
- Login dengan beberapa akun, playlist, riwayat
- Mini player, Listen Together, Last.fm, ListenBrainz, Discord Rich Presence

Layanan Limusic Lyrics, Listen Together, dan aplikasi Android adalah milik proyek Limusic.

## Build dari sumber (Ubuntu)

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libdbus-1-dev libmpv-dev patchelf file
cargo install tauri-cli
cd ui && pnpm install && cd ..
cargo tauri build --bundles deb
```

Platform lain: [docs/BUILD-PLATFORMS.md](docs/BUILD-PLATFORMS.md) (dokumen asli Limusic).

## Lisensi

GPL-3.0-or-later, sama seperti Limusic. Lihat [LICENSE](LICENSE) dan [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
