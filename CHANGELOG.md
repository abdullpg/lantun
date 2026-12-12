# Changelog

Perubahan Lantun. Versi di dalam aplikasi (Settings > About) ada di `ui/src/lib/forkChangelog.ts`.

## 1.2.0-rc.1 (2026-12-12, percobaan)

- Sidebar jadi rel ikon ramping: playlist tampil sebagai sampul, Settings dan akun di bawah; geser tepinya untuk memunculkan label
- Beranda baru: judul besar dua warna, tombol Play, motif gelombang yang mengalir selama musik diputar, dan Quick picks sebagai daftar tiga kolom
- Huruf judul bawaan kini Bricolage Grotesque (SIL OFL, dibundel)
- Pencarian: popup di tengah (Ctrl+K atau tombol Cari) dengan pencarian terakhir; halaman Cari ikut di tengah
- Settings dikelompokkan jadi banyak tab kecil, dengan kartu akun di kiri bawah
- Buka/tutup sidebar kini beranimasi
- Titlebar diringkas: tautan, Listen Together, mode teater, mini player, muat ulang, Discord, dan Last.fm masuk satu menu **...**
- Panel kanan di tampilan pemutar bisa dilipat jadi rel ikon; baris lirik di bawah sampul disembunyikan saat lirik sudah tampil di samping
- Opsi baru **Sampul hidup** (Settings > Gerak): sampul di pemutar dan mini player bergerak pelan selama musik diputar
- Tema baru **Mono** (Settings > Tema): hitam putih lembut, sampul dan gambar ikut abu-abu
- Keterangan cache audio jangka panjang diperbaiki: semua lagu disimpan begitu mulai diputar

## 1.1.0-rc.3 (2026-12-12, percobaan)

- Logo baru: huruf L yang mengalun jadi gelombang
- Player bar dan tampilan now-playing lebih ringkas: tempo/pitch, equalizer, sleep timer, lirik mengambang, dan komentar pindah ke menu **...**
- Sidebar: **Settings** di paling bawah, lebar bisa digeser (klik dua kali untuk reset), tema dan Discord pindah ke menu akun
- Dialog Settings didesain ulang, ukurannya tetap, pindah tab mulus
- Tab di seluruh aplikasi berpindah lebih cepat dengan indikator geser
- Panel membulat, sapuan warna aksen, animasi halaman dan kartu (mengikuti setelan Motion)
- Pencarian lebih padat, lirik mengambang lebih terang, mini player lebih tenang
- Jeda instrumental di lirik kini tiga titik yang terisi sesuai lama jeda, bernapas, lalu menyusut saat baris mulai
- Pemakaian penyimpanan jadi cincin beranimasi dengan angka yang menghitung naik; arahkan ke baris untuk menyorot bagiannya
- Pindah tab bergeser sesuai arah dengan isi muncul bergantian
- Bagian dan kartu muncul satu per satu saat halaman digulir

## 1.0.0 (2026-12-12)

- Nama aplikasi menjadi **Lantun**; setelan, pustaka, dan login tetap
- Semua pembaruan resmi Limusic sampai 1.6.0-rc.3
- Lagu baru langsung tampil saat Play dan Next
- Visualizer di player dihapus; analyzer di halaman Audio tetap ada
- Mode teater: latar aurora dari warna sampul dan pendar bass (sakelar **Efek teater**)
