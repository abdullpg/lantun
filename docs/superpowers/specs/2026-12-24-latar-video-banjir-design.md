# Latar "Hujan di kaca": video malam, air sinematik, UI tenggelam

Disetujui pemilik 2026-12-24.

## Maksud
Jalan gambar kode terlihat datar. Pemilik ingin pemandangan nyata seperti video, malam, tenang,
beberapa tempat yang dipilih sendiri, air yang naik lebih sinematik, dan card serta teks yang
benar-benar terasa tenggelam.

## Tujuan
- Lima tempat video malam, plus "Video sendiri", sampul lagu, dan foto. Tidak ada ganti otomatis menurut jam.
- Air pengisi jendela: ombak dengan relasi dispersi, permukaan berkilau (Fresnel), penyerapan warna
  (merah pudar lebih dulu), kaustik, gelembung, pemandangan yang dibiaskan dan dipantulkan.
- Card, gambar, dan teks di bawah air mengapung, berayun, dan tetap bisa diklik.

## Bukan tujuan
- Tidak ada video siang. Tidak ada library rendering. Teks tidak didistorsi per piksel.

## Batasan
- Hujan tetap simulasi sendiri sehingga mengenai teks.
- Jalan gambar kode, kucing, pejalan kaki, gerobak, warga di atap, pancuran talang, dan motor dihapus.
- Klip hanya berlisensi bebas; CC BY-SA wajib kredit (ditampilkan di pengaturan dan `ui/static/rain/CREDITS.md`).
- Gerak dimatikan / berkurang: satu gambar diam (poster), tanpa video.
- Jalan di WebView2, WKWebView, WebKitGTK.

## Pendekatan
1. **Video loop asli (dipilih):** paling hidup; ukuran aplikasi bertambah.
2. Foto diberi gerak: ringan, kurang hidup.
3. Gambar kode lebih detail: tanpa aset, tidak akan fotorealistis.

## Klip
| id | Sumber | Lisensi |
|---|---|---|
| harbor | Wikimedia "Rainy Night.webm", Myousry6666 | CC BY-SA 4.0 |
| road | Coverr "cars driving in the rain at night" | Coverr |
| city | Wikimedia "Raindrops against the window in the night city, Las Palmas", slavikfi | CC0 |
| towers | Coverr "rain in the city" | Coverr |
| window | Mixkit 3978 "view from a window of the night outside" | Mixkit Free |

Risiko yang diterima: lisensi Coverr melarang membagikan file mentah; repo Lantun publik.
Klip yang dibundel sudah dipotong dan dikodekan ulang.
