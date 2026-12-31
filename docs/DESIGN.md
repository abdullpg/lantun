# Desain Lantun: logo, warna, gerak

Dipakai siapa saja yang menambah layar, aset, atau halaman. Kalau kode dan dokumen ini berbeda, kode
yang benar: perbarui dokumennya.

## 1. Gagasan

"Lantun" berarti melantunkan lagu, dan *lantun* juga memantul. Logonya huruf **L** gemuk yang empuk
dengan **bola** yang baru saja memantul darinya. L adalah badannya, bola adalah bunyinya.

## 2. Bentuk

Kanvas 200 × 200.

| Bagian | Ukuran |
| --- | --- |
| Kotak | `M100 2C172 2 198 28 198 100S172 198 100 198 2 172 2 100 28 2 100 2Z` |
| Huruf L | `M50 44C50 30 92 24 95 42L104 108C106 122 116 123 132 119C160 113 180 126 178 146C176 170 146 172 108 171C66 170 48 162 48 132Z` |
| Bola | pusat (146, 70), jari-jari 23 |
| Kilap bola | elips pusat (139, 62), 7 × 5 |

Sumbernya satu: `ui/src/lib/components/shell/LogoMark.svelte`. `favicon.svg` dan
`static/brand/lantun-logo.js` menyalin garis yang sama; `lantun-logo.check.mjs` gagal kalau beda.

Ruang kosong di sekeliling logo: minimal selebar satu bola (46 satuan, sekitar seperempat lebar).

## 3. Warna

| Nama | Nilai | Dipakai |
| --- | --- | --- |
| Koral | `#ff6f59` | kotak logo, aksen aplikasi |
| Krem | `#fff4e4` | huruf L, teks di layar gelap |
| Bola | `#14211f` | bola |
| Teal malam | `#0d1514` | latar layar pembuka |

Kontras terukur (WCAG): bola di atas koral 6,0 : 1; krem di atas bola 15 : 1; koral di atas teal malam
6,7 : 1; **krem di atas koral hanya 2,5 : 1** dan krem di atas putih 1,1 : 1. Jadi krem di atas koral
boleh untuk logo (bentuk besar), tidak untuk teks.

Di aplikasi, tema bawaan "Lantun" memakai koral sebagai `--primary` di atas netral teal
(`routes/styles/theme.css`, `.theme-default`). Warna "hapus" digeser ke merah tua supaya tidak
tertukar dengan koral. Tema lain dan warna dari sampul tidak ikut.

## 4. Varian: pakai yang mana

| Keadaan | Varian |
| --- | --- |
| Ikon aplikasi, favicon, avatar, latar apa pun | berkotak (selalu aman) |
| Satu warna di dalam tombol, baris, pengganti sampul | `LogoMark` / `LimusicLoader` (`currentColor`) |
| Tanpa kotak di latar gelap | `bare` |
| Tanpa kotak di latar terang | `bare` dengan `--lantun-ink` koral atau bola |
| Halaman atau panel sedang memuat | stiker `LimusicLoader sticker` |
| Layar pembuka, halaman pahlawan | `<lantun-logo>` atau tiga lapisan `splash-*.webp` |

Jangan: krem tanpa kotak di latar terang, bola gelap tanpa kotak di latar gelap, memiringkan atau
merenggangkan logo diam, mengganti warna kotak per halaman, memberi pendar di sekelilingnya.

Ukuran terkecil: berkotak 16 px; satu warna 14 px; stiker dan WebGL 80 px (di bawah itu teksturnya
jadi gumpalan).

## 5. Gerak

Prinsipnya kartun: ancang-ancang, gepeng saat mendarat (volume tetap), meregang saat melaju,
kelewatan sedikit lalu diam.

| Gerak | Lama | Urutan |
| --- | --- | --- |
| `intro` | 2,5 dtk | kotak muncul, L naik, bola keluar dari batang L (lehernya putus), mendarat, memantul ke tempatnya; sesudahnya bernapas dan sesekali mengetuk kaki L |
| `loop` | 2,4 dtk, tanpa sambungan | bola keluar dari badan L, memantul dua kali, meleleh masuk lagi |
| Layar pembuka | 1,5 dtk | bola jatuh dan "splat", kotak meletup, L melenting menangkapnya, nama muncul; lalu berdetak |

Layar pembuka hanya menggerakkan `transform` dan `opacity` supaya tetap mulus saat skrip aplikasi
masih memuat. Ia menunggu logonya lengkap (maksimal 1,5 dtk); satu klik melewatinya.

`prefers-reduced-motion` dan setelan gerak "off" selalu memakai bingkai diam.

## 6. `<lantun-logo>`

Satu berkas tanpa dependensi: `ui/static/brand/lantun-logo.js`. Panduan atributnya ada di kepala
berkas itu.

```html
<script src="/brand/lantun-logo.js"></script>
<lantun-logo mode="loop" style="width:200px;height:200px"></lantun-logo>
```

- WebGL2: adonan timbul bertekstur, kelereng berpusaran teal, cahaya GGX, grading warna. Tanpa WebGL2
  tampil SVG diam.
- Berhenti menggambar saat di luar layar atau tab tersembunyi, dan melepas konteksnya saat dibuang.
- Persiapan pertama sekitar 0,6 dtk di komputer uji (kompilasi shader): pakai untuk tempat istimewa,
  bukan indikator kecil dan bukan layar pembuka. Peramban membatasi sekitar 16 konteks WebGL.

## 7. Membuat ulang aset

```bash
python scripts/brand.py     # splash-*.webp dan loader*.webp (butuh Playwright + Edge, Pillow)
```

Ikon aplikasi di `src-tauri/icons` memakai versi rata dari `favicon.svg`: render 1024 px, jalankan
`cargo tauri icon`, salin hanya berkas yang sudah ada.

## 8. Aturan tampilan di aplikasi

- Kaca buram hanya untuk bar tempel dan dialog. Tombol dan chip kapsul.
- Blur hanya untuk benda yang sedang bergerak. Teks yang diam selalu tajam, termasuk pilihan yang tidak
  dipilih (cukup diredupkan).
- Tanpa pendar radial di belakang benda. Kedalaman datang dari bayangan jatuh.
- Animasi menggerakkan `transform` dan `opacity`; biaya cat diukur di `UI-PERFORMANCE.md`.
- Indikator proses memakai gelombang pemutar, bukan garis lurus polos.
