# <img src="src-tauri/icons/64x64.png" alt="" width="40" align="center"> Lantun

[English](README.md) · **Bahasa Indonesia**

YouTube Music versi desktop buat Windows dan macOS, plus equalizer sendiri, rak efek, dan lirik yang beneran gerak.

Lantun itu fork pribadi dari [Limusic](https://github.com/SimoHypers/limusic) bikinan SimoHypers dan kontributornya. Mesin dan fiturnya kebanyakan dari sana, jadi makasih banget. Lantun nggak ada hubungan sama Google, YouTube, atau proyek Limusic, dan nggak didukung mereka.

![Beranda](assets/docs/lantun-home.png)

> Semua screenshot di sini tampilan Lantun 3.101.724 yang dirender di browser pakai **data contoh**: lagu, artis, sampul, lirik, sampai angka meternya karangan. Di aplikasi beneran, isinya YouTube Music-mu. Bahasa bawaannya Inggris, bisa diganti ke Indonesia.

**Lompat ke:** [Big Update](#big-update-3101724) · [Unduh](#unduh) · [Syarat komputer](#syarat-komputer) · [Tampilannya](#tampilannya) · [Equalizer](#equalizer-dan-efek) · [Plugin](#plugin) · [Mini player](#mini-player-dan-island) · [Shortcut](#shortcut) · [Lainnya](#lainnya) · [Build](#build-sendiri)

## Big Update 3.101.724

<img src="ui/static/brand/loader.webp" alt="Logo baru Lantun: huruf L gemuk dengan bola memantul" width="140" align="right">

Angka depannya naik ke **3** karena update yang ini gede.

- **Logo baru, dan dia gerak.** L gemuk sama bola mantul. Buka aplikasinya berasa nonton kartun mini (klik buat skip).
- **Warnanya ikut sampul lagu.** Bar tempel jadi kaca bening, tombol membulat, kartu masuk mulus pakai blur gerak dikit.
- **Mode teater lebih kalem.** Baris lirik naik sambil menajam, lirik kinetik diam di tempat pas kontrol muncul, kontrolnya kaca buram, dan **F1** bersihin layar.
- **Halaman Audio dirapiin.** Knob dua arah ngisi dari tengah, angka gain seragam, meternya lebih kebaca.
- **Update di Windows** diunduh diam-diam, dicek tanda tangannya, baru nanya: pasang sekarang atau nanti.
- **Setumpuk bug dibasmi.**

> **Dari versi lama?** Pas pertama dibuka, datamu disalin sekali ke folder Lantun sendiri (`com.lantun.desktop`). Folder lama dibiarin, jadi siapin ruang kosong kira-kira sebesar data lamamu.

Nomor versinya sekarang `<besar>.<bulan+tanggal>.<jam+menit>`: 3.101.724 artinya 1 Januari jam 07:24. Angkanya selalu naik. Semua perubahan ada di [CHANGELOG.md](CHANGELOG.md).

## Unduh

Ambil di [rilis terbaru](https://github.com/abdullpg/lantun/releases/latest).

| Sistem | Berkas | Cara pasang |
| --- | --- | --- |
| Windows 10/11 | `LantunSetup_*.exe` | jalanin aja, installer buatan sendiri |
| macOS 15+ (Apple Silicon) | `.dmg` | seret ke Applications, lalu `xattr -dr com.apple.quarantine /Applications/Lantun.app` |

- `LantunSetup` masang buat akunmu aja tanpa admin (atau buat semua akun di PC, nanti Windows minta izinmu), dan versi lama langsung ditimpa. Dulu masang pakai `.msi`? Copot dulu lewat Windows, baru jalanin `LantunSetup`.
- Installernya nggak pakai sertifikat berbayar, jadi Windows dan macOS bakal ngasih peringatan.
- Dibikin dan dicoba di Windows 11. Versi macOS belum dicoba lagi sejak kodenya ditata ulang.
- Rilis Linux **istirahat dulu**: fokus Windows sama macOS sampai dua-duanya stabil. Paket Linux lama masih ada di rilis sebelumnya.
- Update otomatis cuma di Windows. Di macOS pasang manual.

## Syarat komputer

| Sistem | RAM minimal | RAM enak | Lainnya |
| --- | --- | --- | --- |
| Windows 10/11 (64-bit) | 4 GB | 8 GB | WebView2 (di Windows 11 udah ada) |
| macOS 15+ (Apple Silicon) | 8 GB | 8 GB | |

Di satu PC Windows 11, makan memorinya sekitar 650 MB sampai 1 GB (dua kali diukur, Desember 2026). macOS belum diukur, jadi baris itu perkiraan. Aplikasinya sekitar 300 MB di disk, belum termasuk unduhan dan cache lagu.

Komputernya pas-pasan? Matiin **Hujan di kaca** dan pilih mode **Ringan** buat lirik kinetik. Dua itu yang paling rakus GPU.

## Tampilannya

### Player

Sampul gede, lirik jalan, antrean, lirik, dan komentar nempel di sampingnya. Sorot progress bar buat baca lirik di detik itu; reff, atau bagian yang paling sering diulang, warnanya beda sendiri.

![Player dengan antrean](assets/docs/lantun-player.png)

### Hujan di kaca

Settings > Player view > **Hujan di kaca**. Jalan perumahan lagi hujan di balik kaca berembun (atau sampul lagu, atau fotomu sendiri). Airnya kena sampul, tombol, dan huruf lirik, terus nyiprat di kata yang lagi dinyanyiin. Embunnya bisa diusap dan dicoret pakai mouse. Level air bisa dinaikin sampai jalannya banjir, lalu dikuras. Intensitas, resolusi (720p sampai 4K), 30/60 fps, suara hujan, petir, dan warna sesuai jam bisa diatur. Efek ini makan GPU terus; "Resolusi otomatis" nurunin resolusinya kalau mulai patah-patah.

Mau yang lebih kalem? Ada Garis suara, Titik cetak, Alur piringan, sama Pola pasir.

### Mode teater dan lirik kinetik

Pencet `T`.

![Mode teater dengan lirik sinkron](assets/docs/lantun-theater.png)

Tombol teks di kanan atas nyalain **lirik kinetik**: kata-katanya gerak ngikutin lagu, ada 30 gaya, dari retro (mesin ketik, kaset, piringan, TV asli), lensa, ketik, gelombang, bunga, sinema, layar HP, tulisan tangan, sampai **brat** (satu warna polos yang ganti tiap baris, utamanya hijau dan putih). Biarin di **Otomatis** biar liriknya yang milih gaya.

![Enam gaya lirik kinetik](assets/docs/lantun-kinetik.png)

*Lagu, lirik, dan sampul di gambar itu karangan sendiri.*

- **Tiap gaya bawa latarnya sendiri** dan penuh selayar. Di panelnya ada pratinjau tiap gaya. Hujan dan scene teater dipakai teater tanpa lirik kinetik, juga mode wallpaper.
- **Terjemahan** ditulis kecil di bawah pakai tulisan tangan. Kalau lewat **Groq**, judul, artis, album, dan deskripsi albumnya ikut dikirim, plus dilarang ngarang. Terjemahan Google (bawaan) nggak pakai itu.
- **Reaksi emoji** nongol di pojok pada kata tertentu dan jeda panjang. Bisa dimatiin.
- Satu gaya bertahan 3 sampai 6 baris, dan kameranya maju pelan begitu barisnya kelar dinyanyiin.
- Ada mode Ringan, Standar, Maksimal. **F1** nyembunyiin semua kontrol tanpa geser apa pun.
- **Mode wallpaper** ngasih alamat lokal buat Wallpaper Engine atau Lively, tema, latar, dan jamnya sama kayak teater. Lantun harus tetap jalan.

Semua setelannya di Settings > **Theater & wallpaper**.

### Pencarian

`Ctrl+K` buka pencarian di atas halaman mana pun, lengkap sama riwayat.

![Pencarian](assets/docs/lantun-search.png)

### Settings

Dikelompokin dan ada kotak cari. Latar jendelanya bisa pakai semua warna sampul yang lagi diputar, atau satu cahaya tipis aja, dan geraknya pelan selama musik jalan.

![Settings](assets/docs/lantun-settings.png)

## Equalizer dan efek

Halaman **Audio** punya tiga cara ngatur suara.

**Sederhana:** pilih preset, atau putar Bass, Treble, sama Balance aja.

![Equalizer tampilan Sederhana](assets/docs/lantun-audio-simple.png)

**Slider:** satu fader per band, level suaranya kelihatan di belakang, plus meter input, output, loudness, dan true peak.

![Equalizer tampilan Slider](assets/docs/lantun-audio.png)

- 10, 15, atau 31 band, atau parametrik, ada **Mute, Solo, dan Bypass** per band. Tampilan **Kurva** gambarin hasilnya
- Preset bisa disimpan, diganti nama, diduplikat, diimpor, diekspor. Ada preset headphone dari AutoEq
- Efeknya bisa ditumpuk: kompresor dan clipper multiband 2–8 band, limiter, reverb ruangan, dan lain-lain
- **Full boost** ngelepas limiter pengaman biar EQ dan bass lebih nendang. Bagian yang keras bisa pecah

## Plugin

Buat hal yang nggak dibawa aplikasinya. Yang resmi sekarang: **Saring Versi** (skip sped up, slowed, nightcore), **Salin Lirik**, dan **Cari di Web** (chord, arti lirik). Buka **Ctrl+K → Plugin** (atau menu **⋯**, atau Settings).

Plugin jalan terkurung (WebAssembly), wajib bertanda tangan pembuatnya, dan cuma ngelakuin yang kamu setujui. Nggak bisa jalanin program. Yang minta internet, file, atau tautan harus disetujui tiga langkah, isinya bisa dibaca dulu. Tanda tangan cuma buktiin siapa pembuatnya, bukan niatnya baik, jadi pasang dari orang yang kamu percaya.

Mau bikin sendiri? Sekali perintah jadi, cek [abdullpg/lantun-plugins](https://github.com/abdullpg/lantun-plugins). Yang siap pasang ada di [abdullpg/data](https://github.com/abdullpg/data/tree/main/@lantun), sisi aplikasinya di [docs/PLUGINS.md](docs/PLUGINS.md).

## Mini player dan island

Jendela kecil yang bisa ditaruh di mana aja, dibuka dari bar judul. Klik sampulnya buat balik.

<img src="assets/docs/lantun-mini.png" alt="Mini player dengan antrean" width="600">

Begitu Lantun diminimize, ditutup ke tray, atau kamu pindah aplikasi, **island** kecil turun dari atas layar (bisa dimatiin di Settings > Island). Manual juga bisa: `…` > **Jadikan island**. Scroll mouse di atasnya buat volume.

Pas tertutup, posisi lagu jadi cincin di sampul. Disorot, muncul kontrol, garis air yang bisa digeser, dan panel **cari**, **pustaka**, **antrean**, sama **sumber lirik**, tanpa buka jendela utama. Seret atau tempel link ke situ: YouTube dan Spotify langsung kebuka, link lain ditanya dulu. Didiemin 10 detik, atau (di Windows) pas aplikasi lain layar penuh, dia nyusut jadi garis pelangi tipis.

![Panel cari di island](assets/docs/lantun-island.png)

Ada ukuran ringkasnya juga:

<img src="assets/docs/lantun-mini-compact.png" alt="Mini player ringkas" width="360">

## Shortcut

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
| `F` | Layar penuh (di teater: video penuh) |
| `T` | Mode teater |
| `F1` | Di teater: sembunyiin semua kontrol |
| `Ctrl+H` (macOS `⌘/`) | Daftar semua shortcut |
| `Ctrl+Alt+Shift+P` | Matiin semua plugin |
| `Ctrl+Q` | Keluar |

## Lainnya

Warisan Limusic:

- Muter langsung dari YouTube Music lewat libmpv, gapless, volume dinormalisasi
- Lirik sinkron dari beberapa sumber (yang terbaik dipilih dengan diukur dan disimpan buat offline), terjemahan, lirik mengambang, karaoke di komputer sendiri
- Unduhan dan mode offline; lagu yang pernah diputar otomatis kesimpan, dan "Simpan semua untuk offline" ngambil playlist sekalian sampul dan liriknya
- Multi akun, playlist, riwayat, Listen Together, Last.fm, ListenBrainz, Discord Rich Presence

Layanan Limusic Lyrics, Listen Together, dan aplikasi Android punya proyek Limusic.

Yang beda di Lantun:

- Nama, logo, tampilan, dan folder data sendiri
- Tema Lantun, Senja, Samudra, Kopi, Gemerlap, Embun, AMOLED, Mono, dan Material You, geraknya ala iOS dan bisa dimatiin
- Lirik melayang tiga baris dengan cahaya sampul dan mode tembus klik; sampul hidup; Statistik dan Recap lebih lengkap
- Halaman artis nunjukin putaran dan lagu favoritmu; beranda nyaranin yang biasa kamu putar di jam segini
- Geser baris lagu buat antre atau suka; klik kanan baris lirik buat nyimpan
- Visualizer di player dihapus; analyzer di halaman Audio tetap ada

## Build sendiri

Di Windows, butuh Rust, Node.js, pnpm, `cargo install tauri-cli`, dan Visual Studio C++ Build Tools:

```powershell
scripts\windows\setup.ps1   # sekali aja: cek alat, ambil libmpv dan runtime Visual C++
scripts\windows\build.ps1   # installer di target\release\bundle
scripts\windows\check.ps1   # format, tipe UI, dan semua tes
```

Script macOS dan Linux ada di [scripts/README.md](scripts/README.md), detailnya di [docs/BUILD-PLATFORMS.md](docs/BUILD-PLATFORMS.md). Peta kode: [docs/STRUCTURE.md](docs/STRUCTURE.md). Mau nyumbang? [CONTRIBUTING.md](CONTRIBUTING.md).

## Lisensi

GPL-3.0-or-later, sama kayak Limusic. Lihat [LICENSE](LICENSE) dan [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
