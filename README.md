# <img src="src-tauri/icons/64x64.png" alt="" width="40" align="center"> Lantun

[English](README.en.md)

Klien desktop YouTube Music untuk Linux, Windows, dan macOS, dengan equalizer dan rak efek sendiri.

Lantun adalah fork pribadi dari [Limusic](https://github.com/SimoHypers/limusic) karya SimoHypers dan kontributornya. Hampir seluruh mesin dan fiturnya berasal dari sana. Lantun tidak berafiliasi dengan, dan tidak didukung oleh, Google, YouTube, maupun proyek Limusic.

![Beranda](assets/docs/lantun-home.png)

> Semua tangkapan layar di halaman ini adalah antarmuka Lantun 1.2.1 (tampilan 1.3.0 bisa sedikit berbeda) yang dirender di browser dengan **data contoh**: lagu, artis, sampul, dan angka meternya rekaan. Di aplikasi terpasang, isinya dari YouTube Music. Antarmuka juga tersedia dalam bahasa Indonesia.

**Isi:** [Unduh](#unduh) · [Kebutuhan sistem](#kebutuhan-sistem) · [Tampilan](#tampilan) · [Equalizer](#equalizer-dan-efek) · [Plugin](#plugin) · [Mini player](#mini-player) · [Shortcut](#shortcut-keyboard) · [Fitur lain](#fitur-lain) · [Build](#build-dari-sumber-ubuntu)

## Unduh

Ambil dari [rilis terbaru](https://github.com/abdullpg/lantun/releases/latest).

| Sistem | Berkas | Pasang |
| --- | --- | --- |
| Ubuntu 24.04+, Debian 13+ | `.deb` | `sudo apt install ./Lantun_*.deb` |
| Fedora 44+ | `.rpm` | `sudo dnf install ./Lantun-*.rpm` |
| Linux lain (glibc 2.39+) | `.AppImage` | `chmod +x Lantun_*.AppImage && ./Lantun_*.AppImage` |
| Windows 10/11 | `-setup.exe` atau `.msi` | jalankan installer |
| macOS 15+ (Apple Silicon) | `.dmg` | lalu `xattr -dr com.apple.quarantine /Applications/Lantun.app` |

- Installer belum ditandatangani, jadi Windows dan macOS menampilkan peringatan.
- Versi 2.3 dibangun dan dicoba di Windows 11. Linux dan macOS belum diuji sejak kode ditata ulang.
- Di Linux, paket `.deb` dan `.rpm` menggantikan paket `limusic`. Setelan, pustaka, dan login tetap karena ID aplikasinya sama.
- Pembaruan otomatis dimatikan; versi baru dipasang manual.

## Kebutuhan sistem

| Sistem | RAM minimum | RAM disarankan | Lainnya |
| --- | --- | --- | --- |
| Windows 10/11 (64-bit) | 4 GB | 8 GB | WebView2 (sudah ada di Windows 11) |
| Linux (glibc 2.39+) | 4 GB | 8 GB | WebKitGTK 4.1 dan libmpv 2 |
| macOS 15+ (Apple Silicon) | 8 GB | 8 GB | |

Di satu komputer Windows 11, Lantun memakai sekitar 650 MB sampai 1 GB memori (dua pengukuran, 26 dan 27 Desember 2026). Di Linux dan macOS belum diukur, jadi angkanya perkiraan. Ruang disk untuk aplikasinya sekitar 300 MB, di luar unduhan dan cache lagu.

Di komputer yang pas-pasan, matikan **Hujan di kaca** dan pilih mode **Ringan** untuk lirik kinetik. Keduanya yang paling banyak memakai GPU.

## Tampilan

### Player

Sampul besar dengan lirik yang berjalan, di sampingnya antrean, lirik, dan komentar.

![Player dengan antrean](assets/docs/lantun-player.png)

### Hujan di kaca

Settings > Player view > **Hujan di kaca**. Jalan perumahan yang hujan di balik kaca berembun (atau sampul lagu, atau foto sendiri); hujan mengenai cover, tombol, dan huruf-huruf lirik, lalu air terhentak di kata yang sedang dinyanyikan. Embun bisa diusap dan digambari dengan mouse. Level air bisa dinaikkan sampai jalannya banjir, lalu dikuras. Intensitas, resolusi (720p sampai 4K), 30/60 fps, suara hujan, petir, warna sesuai jam, dan tampil di semua halaman bisa diatur. Efek ini memakai GPU terus-menerus; "Resolusi otomatis" menurunkan resolusinya kalau frame tersendat.

Pilihan latar bergerak lain: Garis suara, Titik cetak, Alur piringan, dan Pola pasir.

### Mode teater dan lirik kinetik

Tekan `T`. Tombol teks di kanan atas menyalakan **lirik kinetik**: kata demi kata digerakkan mengikuti lagu, dengan 22 gaya, di antaranya retro (mesin ketik, kaset, piringan, TV asli), lensa, ketik, gelombang, bunga, sinema, layar ponsel, tulisan tangan, dan **brat** (satu bidang warna yang berganti tiap baris, hijau dan putih sebagai warna utama). Biarkan **Otomatis** kalau mau lagunya yang memilih; pilihannya ikut isi lirik.

![Enam gaya lirik kinetik di atas latar hujan](assets/docs/lantun-kinetik.png)

*Lagu, lirik, dan sampul di gambar itu contoh buatan sendiri.*

- **Ikut latar theater.** Hujan, sampul, atau latar bergerak yang kamu pakai tetap terlihat di belakang liriknya. Gaya berbasis kertas dan foto muncul sebagai lembar di atasnya. Kalau mau tiap gaya memakai latarnya sendiri, nyalakan "Latar bawaan tiap gaya".
- **Terjemahan** ditulis kecil di bawah dengan huruf tulisan tangan.
- **Reaksi emoji.** Pada kata tertentu dan saat jeda panjang, emoji 3D dengan satu kata pendek muncul di sudut layar. Bisa dimatikan.
- Satu gaya dipakai 3 sampai 6 baris sebelum berganti, supaya tidak terus melompat.
- Setelah satu baris selesai dinyanyikan, kameranya mendekat pelan ke baris itu.
- Terjemahan lewat **Groq** ikut dikirimi judul, artis, album, dan deskripsi album, dengan larangan menambah hal yang tidak ada di liriknya. Terjemahan Google (bawaan) tidak memakai konteks itu.
- Ada tiga mode: Ringan, Standar, dan Maksimal. Font lirik, romanisasi, terjemahan, dan setelan gerak ikut dipakai. **F1** menyembunyikan semua kontrol tanpa menggeser apa pun.
- **Mode wallpaper** memberi alamat lokal yang bisa dibuka di Wallpaper Engine atau Lively, dengan tema, latar, dan jam yang sama dengan mode teater. Lantun harus tetap berjalan.

Semua setelannya di Settings > **Theater & wallpaper**.

### Pencarian

`Ctrl+K` membuka pencarian di atas halaman apa pun, dengan riwayat pencarian terakhir.

![Pencarian](assets/docs/lantun-search.png)

### Settings

Setelan berkelompok dengan kotak cari. Latar jendela bisa memakai seluruh warna sampul yang diputar ("Latar penuh warna"), atau satu cahaya tipis. Warnanya bergerak pelan selama musik diputar; matikan lewat "Latar bergerak".

![Settings](assets/docs/lantun-settings.png)

## Equalizer dan efek

Halaman **Audio** punya tiga cara mengatur equalizer.

**Sederhana:** pilih preset, atau putar Bass, Treble, dan Balance.

![Equalizer tampilan Sederhana](assets/docs/lantun-audio-simple.png)

**Slider:** satu fader per band dengan level suara di belakangnya, lengkap dengan meter input, output, loudness, dan true peak.

![Equalizer tampilan Slider](assets/docs/lantun-audio.png)

- Grafik 10, 15, atau 31 band, atau parametrik, dengan **Mute, Solo, dan Bypass** per band. Tampilan **Kurva** menggambarkan hasilnya
- Preset bisa disimpan, diganti nama, diduplikat, diimpor, dan diekspor. Ada preset headphone dari AutoEq
- Rak efek bertumpuk: kompresor multiband 2–8 band, clipper multiband, limiter, reverb ruangan, dan lainnya
- **Full boost** melepas limiter pengaman untuk EQ dan bass yang lebih kuat. Bagian lagu yang keras bisa pecah
- Spektrum FFT di Linux

## Plugin

Lantun bisa ditambah plugin untuk hal yang tidak dibawa aplikasinya. Yang resmi sekarang: **Saring Versi** (lewati sped up, slowed, nightcore), **Salin Lirik**, dan **Cari di Web** (chord, arti lirik, Genius). Buka **Ctrl+K → Plugin** (atau menu **⋯**, atau Settings).

| Tab | Isinya |
| --- | --- |
| Terpasang | nyalakan, atur, lihat isinya, perbarui, hapus |
| Jelajah | plugin dari daftar resmi dan daftar yang kamu tambahkan |
| Sumber | alamat daftar; folder GitHub bisa langsung ditempel |
| Aktivitas | catatan semua akses internet, file, dan tautan oleh plugin |

Soal aman: plugin jalan terkurung (WebAssembly), wajib bertanda tangan pembuatnya, dan hanya melakukan yang kamu setujui. Program tidak pernah bisa dijalankan. Yang minta internet, file, atau tautan disetujui tiga langkah, dan isinya bisa dibaca dulu (termasuk teks yang disamarkan). Tanda tangan membuktikan siapa pembuatnya, bukan bahwa niatnya baik, jadi pasang dari orang yang kamu percaya.

Mau bikin sendiri? Kerangkanya sekali perintah, lihat [abdullpg/lantun-plugins](https://github.com/abdullpg/lantun-plugins). Berkas siap pasang ada di [abdullpg/data](https://github.com/abdullpg/data/tree/main/@lantun), dan cara kerja di sisi aplikasi di [docs/PLUGINS.md](docs/PLUGINS.md).

## Mini player

Jendela kecil yang bisa digeser ke mana saja, dibuka dari tombol di bar judul. Klik sampulnya, atau tombol di sebelah menu `…`, untuk kembali ke Lantun.

<img src="assets/docs/lantun-mini.png" alt="Mini player penuh dengan antrean" width="600">

Saat jendela utama diminimalkan, ditutup ke tray, atau tidak fokus, island muncul sendiri dari atas layar (bisa dimatikan di Settings > Island). Manualnya, di menu `…` ada **Jadikan island**: mini player menempel di tepi atas layar sebagai pil kecil yang terbuka saat pointer berhenti di atasnya, lengkap dengan lirik dan kontrol. Scroll mouse di atasnya mengatur volume.

Saat tertutup, posisi lagu berupa cincin di sekeliling sampul. Saat disorot, ada gelombang air dengan waktu berjalan dan sisa (bisa digeser, dan beriak di bawah pointer), dan tombol di kiri lirik membuka panel: **cari** (seperti Ctrl+K), **pustaka** (playlist dan album), **antrean**, dan **sumber lirik**, tanpa membuka jendela utama. Panelnya tetap terbuka sampai diklik di tempat lain atau Esc.

Seret atau tempel link ke island: link YouTube dan Spotify langsung dibuka, link lain ditanyakan dulu.

Di **Settings > Island** bisa dipilih ukuran saat tertutup (normal, kecil, atau hanya garis), posisinya (kiri, tengah, kanan), dibuka dengan diam di atasnya atau klik, dan apakah ia membuka sebentar saat ganti lagu.

Kalau didiamkan 10 detik, atau (di Windows) saat program lain layar penuh, island menyusut jadi garis pelangi tipis di tepi atas, di posisi island berada. Sorot atau klik garisnya untuk membukanya lagi.

![Island dengan panel cari dan pustaka](assets/docs/lantun-island.png)

Ukuran ringkas, juga lewat menu `…`:

<img src="assets/docs/lantun-mini-compact.png" alt="Mini player ringkas" width="360">

## Shortcut keyboard

Di macOS, `Ctrl` diganti `⌘`.

| Tombol | Fungsi |
| --- | --- |
| `Space` | Putar atau jeda |
| `←` `→` | Mundur atau maju 10 detik |
| `↑` `↓` | Volume |
| `Ctrl+D` / `Ctrl+F` | Lagu sebelumnya / berikutnya |
| `Ctrl+S` / `Ctrl+R` | Acak / ulangi |
| `Ctrl+L` | Suka |
| `Ctrl+M` (macOS `⌘⇧M`) | Bisukan |
| `Ctrl+K` | Pencarian |
| `Ctrl+E` | Buka player |
| `F` | Layar penuh (di mode teater: video penuh) |
| `T` | Mode teater |
| `Ctrl+H` (macOS `⌘/`) | Daftar semua shortcut |
| `Ctrl+Alt+Shift+P` | Matikan semua plugin |
| `Ctrl+Q` | Keluar |

## Fitur lain

Dari Limusic:

- Memutar langsung dari YouTube Music lewat libmpv, gapless, dengan normalisasi volume
- Lirik sinkron dari beberapa sumber (yang terbaik dipilih dengan diukur, dan tersimpan untuk offline), terjemahan, lirik mengambang, dan karaoke di komputer sendiri
- Unduhan dan mode offline, lengkap dengan lirik tersimpan dan panel Siap offline
- Lagu yang pernah diputar tersimpan otomatis (ditandai titik di sampulnya), dan "Simpan semua untuk offline" mengambil playlist, sampul, serta lirik sekaligus
- Karaoke meredam vokal sementara selagi instrumentalnya dibuat
- Latar pemutar bergerak (termasuk hujan di kaca) dan efek baris lirik
- Login dengan beberapa akun, playlist, riwayat (pemutaran yang gagal terkirim dicoba lagi)
- Mini player, Listen Together, Last.fm, ListenBrainz, Discord Rich Presence

Layanan Limusic Lyrics, Listen Together, dan aplikasi Android adalah milik proyek Limusic.

## Yang berbeda dari Limusic

- Nama, logo, dan tampilan sendiri: sidebar ikon, beranda dengan sampul lagu yang sedang diputar, pencarian sebagai popup, Settings berkelompok
- Bar judul bersih dengan satu menu
- Tema Lantun (jade), Senja, Samudra, Kopi, Gemerlap, Embun, AMOLED, Mono, dan Material You, dengan gerak ala iOS yang bisa dimatikan
- Halaman Audio dan rak efek di atas
- Charts YouTube Music di halaman Search
- Lirik melayang tiga baris dengan cahaya sampul, kontrol putar, dan mode tembus klik (arahkan kursor ke tepi bawah jendela untuk memunculkan kontrolnya lagi); sampul hidup; Statistik dan Recap yang lebih lengkap
- Halaman artis menunjukkan putaran dan lagu favoritmu untuk artis itu; beranda menyarankan lagu yang biasa kamu putar pada jam ini
- Jeda instrumental ditandai, piringan keluar saat musik main, ikon bergerak sesuai aksinya, dan perpindahan halaman, tab, dan panel bergeser
- Menu lagu ringkas dengan aksi cepat; tahan untuk membandingkan suara tanpa efek di halaman Audio
- Tur fitur untuk pengguna baru, dialog Apa yang baru, dan pointer bergaya lengan piringan (mati secara bawaan)
- Simpan baris lirik (klik kanan); semuanya ada di tab Lirik tersimpan di Library, dan bisa diputar dari baris itu
- Plugin buatan sendiri atau orang lain, lihat di atas
- Geser baris lagu untuk menambah ke antrean atau menyukai
- Visualizer di player dihapus; analyzer di halaman Audio tetap ada

Rincian per versi ada di [CHANGELOG.md](CHANGELOG.md).

## Build di Windows

```powershell
scripts\windows\setup.ps1   # sekali: cek alat, ambil libmpv dan runtime Visual C++
scripts\windows\build.ps1   # installer .exe dan .msi di target\release\bundle
scripts\windows\check.ps1   # format, tipe UI, dan semua tes
```

Butuh Rust, Node.js, pnpm, `cargo install tauri-cli`, dan Visual Studio Build Tools (C++). Script lain untuk Linux dan macOS ada di [scripts/README.md](scripts/README.md).

## Build dari sumber (Ubuntu)

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
  librsvg2-dev libssl-dev libdbus-1-dev libmpv-dev patchelf file
cargo install tauri-cli
cd ui && pnpm install && pnpm build && cd ..
# UI sudah di-build di atas, jadi beforeBuildCommand dikosongkan. rpm sama; AppImage lihat workflow rilis
cargo tauri build --bundles deb --config '{"build":{"beforeBuildCommand":""}}'
```

Platform lain: [docs/BUILD-PLATFORMS.md](docs/BUILD-PLATFORMS.md) (dokumen asli Limusic).

## Struktur kode

Peta folder dan tempat mengubah tiap fitur: [docs/STRUCTURE.md](docs/STRUCTURE.md).

## Lisensi

GPL-3.0-or-later, sama seperti Limusic. Lihat [LICENSE](LICENSE) dan [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
