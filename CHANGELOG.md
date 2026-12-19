# Changelog

Perubahan Lantun. Versi di dalam aplikasi (Settings > About) ada di `ui/src/lib/forkChangelog.ts`.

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
