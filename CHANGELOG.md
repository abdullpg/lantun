# Changelog

Perubahan Lantun. Versi di dalam aplikasi (Settings > About) ada di `ui/src/lib/forkChangelog.ts`.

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
