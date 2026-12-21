# Changelog

Perubahan Lantun. Versi di dalam aplikasi (Settings > About) ada di `ui/src/lib/forkChangelog.ts`.

## 2.0.0-beta.2 (2026-12-21)

Penyempurnaan Panggung: hierarki Statistik, gerak tab, kedalaman lirik, dan popup yang lebih ringan. Mesin pemutar tidak berubah.

**Tampilan**
- **Statistik bisa diatur:** tombol **Sesuaikan halaman** di bar rentang untuk menaikkan, menurunkan, dan menyembunyikan bagian (disimpan di perangkat). Total waktu dan grafik aktivitas menyatu tanpa kartu pembatas; legenda donat waktu hari tidak lagi terpotong
- **Penanda tab ditarik:** meregang ke tab tujuan lalu mengendap, sedikit gepeng di tengah. Tab punya keadaan hover dan tekan sendiri. Chip suasana di Beranda dan Cari tetap meluncur biasa karena pilihannya ikut memuat ulang feed
- **Kedalaman lirik** tiga tingkat: makin jauh dari baris yang dinyanyikan, makin kecil dan lembut
- **Menu, popup, dan dialog tanpa `backdrop-filter`:** lembar hampir opak dengan tepi atas menyala dan tanpa noda hijau dari sampul; bar rentang yang menempel juga. Tooltip komponen disamakan, tanpa panah
- **Teater:** jam tidak lagi menabrak pil sumber lirik; latar satu keluarga warna (tidak lagi bercak hijau dan magenta dari sampul oranye); F1 tidak lagi menggambar cincin batang di sekeliling sampul
- Sampul Panggung sedikit mengecil, lirik dapat sekitar empat baris (dulu dua); artis dan album satu baris sendiri di tampilan Diperbesar sehingga nama artis tidak terpotong
- Ikon yang lebih pas: Picture-in-Picture untuk pemutar mini, layar presentasi untuk teater; penanda geser juga di kontrol segmen Pengaturan
- Audio di jendela sempit memberi ruang lebih bagi equalizer

**Dari Limusic 1.6.0-rc.5 (dan perbaikan di `dev` sesudahnya)**
- **Draf editor lirik** kini satu berkas per lagu (`lyric-drafts/<id>.json` di folder data): draf yang tak terbaca tidak pernah ditimpa, draf lama di penyimpanan web dipindah otomatis, dan hitungan draf di Pengaturan ikut
- **Cadangan tidak lagi membawa tautan perangkat** (#1010): komputer kedua yang dipulihkan dari berkas tidak lagi menyamar jadi yang pertama
- Terjemahan diperbarui (Mandarin, Jerman, Portugis Brasil, Indonesia, Italia, Prancis, Turki)
- **Tidak diambil:** alur "Coba Limusic baru" (mengunduh dan memasang aplikasi upstream, dan bisa mengalihkan peluncuran lewat profil yang sama). Lantun aplikasi sendiri; alasan dan cara menggabung berikutnya ada di `docs/UPSTREAM-SYNC.md`

**Performa**
- Pengukuran di GPU asli (KWin headless, Wayland, `/dev/dri`) dan di render perangkat lunak dicatat di `docs/UI-PERF-COMPLAINTS.md`: piringan berputar gratis di GPU (618 vs 624 tick), lagu yang diputar memakai ±41% satu core, dan sisanya terbagi lirik ±20%, bar gelombang ±7,5%, lainnya ±15%. Cara mengulang pengukuran ada di `docs/UI-PERFORMANCE.md`

## 2.0.0-beta.1 (2026-12-21)

Beta pertama Lantun 2: tampilan dirombak total ("Panggung"). Mesin pemutar, pustaka, setelan, dan login tidak berubah.

**Tampilan**
- **Panggung:** player tetap di sisi kiri (sampul, piringan yang berputar, lirik, antrean, komentar, dan seluruh kendali), halaman di sisi kanan. Di jendela sempit player pindah ke bawah. Ada animasi saat player dibesarkan dan diperkecil
- **Bar atas** satu kapsul kaca berisi navigasi, pencarian, dan menu; sidebar lama hilang
- **Warna mengikuti sampul** yang sedang diputar, di semua halaman
- Semua popup, menu, dan dialog memakai kaca buram yang sama; penanda hover meluncur
- Bilah filter yang menempel saat digulir berbentuk kapsul kaca, sama seperti bar atas
- Beranda, Statistik, Koleksi, Audio, Cari, album, artis, dan daftar putar disusun ulang

**Audio**
- Tombol equalizer di player membuka **panel EQ** dengan kurva yang bisa langsung diubah
- Mode theater disusun ulang: tanpa lirik bersampul besar, dengan lirik atau antrean sampul mengecil bersama piringannya

**Recap**
- Semua slide memakai desain baru, layar penuh, dengan cahaya dari sampul lagu yang terdengar
- Tombol **unduh** di bar atas Recap; gambar yang diunduh ikut desain baru

**Identitas dan awal buka**
- **Logo baru:** piringan hitam dengan gelombang suara, di aplikasi, ikon sistem, dan installer
- **Layar loading** saat aplikasi dibuka, pengganti jendela kosong

**Perbaikan**
- Lirik tidak lagi bergulir ulang sendiri
- Latar sampul halaman daftar putar dan album kini pilihan (Settings > Appearance), bawaan mati

**Sebagai beta:** baru dicoba di Linux dengan data contoh dan build pengembangan. Installer 2.0.0-beta.1 belum dibuat atau dicoba.

## 1.3.0 (2026-12-19)

- **Offline:** lirik lagu unduhan disimpan otomatis, panel **Siap offline** di Pengaturan > Data, dan app tidak lagi menunggu lama saat jaringan mati
- **Latar pemutar** bergerak: Aurora, Orbs, Blobs, Pulse, Mesh, Cover, atau Otomatis, dengan pengatur kekuatan, kecepatan, dan ukuran. Bisa diganti langsung dari mode theater
- **Efek baris lirik**: Focus, Pop, Wave, Glitch, Glow, Neon
- Animasi saat jendela ditutup, diperkecil, atau masuk mini player; bagian halaman muncul halus saat digulir; scrollbar seragam
- Perbaikan: sakelar yang tidak berbulatan, baris lagu yang mengecil saat diklik, dan bayangan sisa saat menggulir di sebagian Linux
- Dari Limusic 1.6.0-rc.4: stream yang tersendat dimuat ulang dari link baru, statistik sinkron tidak terhitung ganda, crash saat menyeret pilihan Ctrl+A, jendela yang lebih besar dari layar, dan terjemahan baru

## 1.2.1 (2026-12-13)

Rilis pertama sejak 1.1.0: versi ini juga membawa 1.1.1 sampai 1.2.0 (halaman Audio baru, multiband 2–8 band, warna jade, gerak ala iOS, Stats berkartu, Charts). Rinciannya di [CHANGELOG.md](https://github.com/abdullpg/lantun/blob/main/CHANGELOG.md).

- Halaman Audio punya tampilan **Sederhana**: preset, bass, treble, dan balance. Fader memakai satu warna, gain band terpilih bisa diketik, spektrum lebih kecil dan bisa disembunyikan, meter yang clipping bertulisan CLIP
- Preset equalizer bisa **diganti nama** dan **diduplikat**
- Mini player: seek bar selebar kartu dengan waktu dan pratinjau, shuffle, repeat, dan suka di kartu, sampul untuk kembali ke Lantun, nama sumber antrean
- Player bar: tombol Play lebih besar, tooltip beserta shortcut, seek bar lebih panjang
- Home: header ringkas dengan sampul di samping judul lagu, panah baris geser selalu terlihat
- Search: judul rata kiri, grid For you tiga kolom, pencarian terakhir berbentuk chip dan petunjuk Esc di overlay
- Teks sekunder tema gelap lebih terang; tombol suka komentar lebih besar

## 1.2.0 (2026-12-13)

- Warna baru Lantun: **jade**, disusun dari roda warna. Ikon aplikasi ikut berganti
- Tema lain memakai rumus warna yang sama dan bernama baru: Senja, Samudra, Kopi, Gemerlap, Embun (setelan lama tetap terbaca). Material You dan Mono tidak berubah; AMOLED tetap hitam dengan aksen jade
- Panel membulat melayang di semua tema, huruf Google Sans
- Gerak ala iOS: popup dan dropdown memegas, penanda tab meluncur, tombol sedikit mengecil saat ditekan. Setelan Motion (tenang, mati) tetap berlaku
- Halaman Statistik disusun ulang menjadi kartu; angkanya naik saat dibuka
- Charts YouTube Music muncul di bawah mood dan genre pada halaman Search
- Like komentar sudah tersedia sejak sebelumnya (perlu masuk akun)

## 1.1.3 (2026-12-13)

- Halaman Audio tidak lagi patah-patah saat musik diputar atau saat digulir (diukur di WebKitGTK: dari 94% satu core dan 41 fps menjadi sekitar 15% dan 60 fps)
- Spektrum tetap bergerak saat halaman digulir
- Equalizer: fader per band dengan level suara di belakangnya, satu panel untuk band terpilih, dan **Mute, Solo, Bypass** per band
- Kurva equalizer beserta titik tiap band digambar di atas spektrum
- Meter kotak untuk Input dan Output, ditambah panel loudness (Momentary, Short-term, Integrated, Range) dan True Peak; angkanya berjalan menuju nilai berikutnya
- Kompresor multiband: 2 sampai 8 band (pecah dan gabung), Mute, Solo, Bypass, mode ke atas (upward), dan campuran dry/wet. Rak lama tiga band tetap terbaca
- Clipper multiband: tombol Bypass per band
- Semua knob dan fader bisa diputar dengan roda mouse tanpa diklik dulu
- Daftar preset yang panjang sekarang bisa digulir

## 1.1.2 (2026-12-13)

- Crossfade tidak lagi hilang suara di antara lagu: hening di awal lagu berikutnya dilewati, dan filternya tidak dibangun ulang di tengah fade

## 1.1.1 (2026-12-13)

- Beranda: logo animasi di kanan diganti sampul lagu yang sedang diputar; klik untuk membuka player
- Pindah tab: animasi tidak lagi berjalan dua kali
- Ikon Audio di sidebar diganti, dan tiap efek di halaman Audio punya ikon
- Halaman Audio: sakelar **Boost penuh** melepas limiter pengaman, sehingga EQ dan bass terdengar sekuat setelannya (bagian keras bisa pecah)
- Rak efek bisa ditumpuk, termasuk beberapa equalizer; efek baru: high-pass, low-pass, noise gate, de-esser, exciter, penguat bass, crystalizer, gain otomatis, crossfeed, gema, **reverb ruangan** (10 preset), **kompresor multiband** (knee, solo, mute), **soft clipper**, dan **clipper multiband**
- Kontrol efek berupa knob yang dikelompokkan, dengan grafik respons, kompresi, dan peluruhan ruangan
- Equalizer: tampilan Graphic dan Parametric kini berbeda; tiap slider punya bar level langsung
- Spektrum di Linux (PipeWire) memakai FFT atas suara aplikasi sendiri: 120 band, jauh lebih ringan
- Tombol mode teater dan mini player langsung di bar judul
- Lirik melayang menampilkan baris sebelum dan sesudahnya dengan ukuran huruf tetap
- Halaman Statistik dan Recap dirombak; kartu Recap menampilkan sampul lagu unduhan dan nama Lantun
- Beranda: baris chip tidak lagi berkedip saat di-scroll
- Halaman Audio dirombak ala equalizer Poweramp: preset di dalam equalizer, kolom band dengan knob, gelombang suara, knob balance/bass/treble; koreksi headphone (AutoEQ) jadi efek tersendiri
- Pilihan kecepatan animasi (30, 15, mati) di halaman Audio; spektrum lebih cepat mengikuti suara
- Mengedit lebih ringan: slider tanpa jeda animasi, spektrum melambat selama Anda menarik knob; spektrum tidak lagi ikut tergulir
- Sapuan lirik digambar 30 fps untuk menghemat CPU; **Animasi halus** di Settings mengembalikannya

## 1.1.0 (2026-12-13)

- Tampilan baru: sidebar ikon yang ramping, beranda dengan judul besar, logo L yang bergerak saat musik diputar, dan daftar lagu cepat
- Bar judul bersih: tombol-tombol di kanan atas masuk ke satu menu **...**
- Pencarian sebagai popup di tengah (`Ctrl+K`), halaman Cari juga di tengah
- Settings dirombak: enam kelompok, tab lebih kecil, ada kartu akun
- Player dan mini player lebih ringkas; panel kanan bisa dilipat; sidebar bisa digeser lebarnya
- Tema **Mono** dan opsi **Sampul hidup**
- Animasi: jeda lirik yang terisi, grafik lingkaran penyimpanan, transisi tab, konten muncul saat di-scroll (mengikuti setelan Motion)
- Logo Lantun baru
- Perbaikan keamanan dependensi (zip, rustls, quinn, cookie, vite, postcss)

## 1.0.0 (2026-12-12)

- Nama aplikasi menjadi **Lantun**; setelan, pustaka, dan login tetap
- Semua pembaruan resmi Limusic sampai 1.6.0-rc.3
- Lagu baru langsung tampil saat Play dan Next
- Visualizer di player dihapus; analyzer di halaman Audio tetap ada
- Mode teater: latar aurora dari warna sampul dan pendar bass (sakelar **Efek teater**)
