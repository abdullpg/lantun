# <img src="src-tauri/icons/64x64.png" alt="" width="40" align="center"> Lantun

Klien desktop YouTube Music. Lantun adalah fork pribadi dari [Limusic](https://github.com/SimoHypers/limusic) karya SimoHypers dan kontributornya. Hampir seluruh mesin dan fiturnya berasal dari sana.

Lantun tidak berafiliasi dengan, dan tidak didukung oleh, Google, YouTube, maupun proyek Limusic.

## Unduh

Ambil dari [rilis terbaru](https://github.com/abdullpg/lantun/releases/latest).

| Sistem | Berkas | Pasang |
| --- | --- | --- |
| Ubuntu 24.04+, Debian 13+ | `.deb` | `sudo apt install ./Lantun_*.deb` |
| Fedora 44+ | `.rpm` | `sudo dnf install ./Lantun-*.rpm` |
| Linux lain (glibc 2.39+) | `.AppImage` | `chmod +x Lantun_*.AppImage && ./Lantun_*.AppImage` |
| Windows 10/11 | `-setup.exe` atau `.msi` | jalankan installer |
| macOS 15+ (Apple Silicon) | `.dmg` | lalu `xattr -dr com.apple.quarantine /Applications/Lantun.app` |

Installer belum ditandatangani, jadi Windows dan macOS menampilkan peringatan. Lantun dikembangkan di Linux; versi Windows dan macOS belum dicoba di perangkat asli.

Di Linux, paket `.deb` dan `.rpm` menggantikan paket `limusic`. Setelan, pustaka, dan login tetap karena ID aplikasinya sama. Pembaruan otomatis dimatikan; versi baru dipasang manual.

## Tampilan

Antarmuka Lantun 1.1.1 dirender di browser dengan **data contoh** (lagu, artis, dan sampulnya rekaan). Di aplikasi terpasang, isinya dari YouTube Music.

![Beranda](assets/docs/lantun-home.png)

![Player](assets/docs/lantun-player.png)

![Pencarian](assets/docs/lantun-search.png)

![Settings](assets/docs/lantun-settings.png)

## Yang berbeda dari Limusic

- Nama dan logo sendiri
- Tampilan sendiri: sidebar ikon, beranda dengan sampul lagu yang sedang diputar, pencarian sebagai popup, Settings berkelompok
- Bar judul bersih dengan satu menu
- Tema Lantun (jade), Senja, Samudra, Kopi, Gemerlap, Embun, AMOLED, Mono, dan Material You, dengan gerak ala iOS
- Charts YouTube Music di halaman Search
- Tema Mono, sampul hidup, dan animasi yang mengikuti setelan Motion (bisa dimatikan)
- Lagu baru langsung tampil saat Play dan Next
- Visualizer di player dihapus; analyzer di halaman Audio tetap ada
- Sakelar Boost penuh di halaman Audio untuk EQ dan bass tanpa limiter pengaman (bagian keras bisa pecah)
- Halaman Audio dengan rak efek bertumpuk (equalizer dengan Mute/Solo/Bypass per band, reverb ruangan, kompresor multiband 2–8 band, clipper multiband, dan lainnya), meter loudness dan true peak, spektrum FFT di Linux, dan preset headphone (AutoEq)
- Lirik melayang tiga baris
- Statistik dan Recap yang lebih lengkap

Rincian per versi ada di [CHANGELOG.md](CHANGELOG.md).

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
cargo tauri build --bundles deb   # atau rpm; AppImage lihat workflow rilis
```

Platform lain: [docs/BUILD-PLATFORMS.md](docs/BUILD-PLATFORMS.md) (dokumen asli Limusic).

## Lisensi

GPL-3.0-or-later, sama seperti Limusic. Lihat [LICENSE](LICENSE) dan [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
