# Recap visual: "Seri Piringan"

Spek desain, 2026-12-07. Dasar: `ui/src/lib/components/recap/` dan tangkapan `rich720`. Kode recap sedang diubah agent lain, jadi cocokkan dulu sebelum mengerjakan.

## 1. Kritik tampilan sekarang

Masalah menyeluruh: 16 slide memakai resep yang sama (pil kicker huruf besar, judul hitam-tebal, sampul miring berbayang, stiker bergerigi, halftone di dua sudut). Warnanya ramai tanpa urutan (16 latar, tidak ada hubungan roda warna). Latar hampir tidak membawa data pengguna.

| Slide | Masalah |
|---|---|
| intro | Tumpukan polaroid + selotip + bayangan: gaya scrapbook generik; stiker "1,320 songs" tertimbun |
| first | "01" raksasa pudar tidak berarti; sisanya datar |
| time | Angka bagus, tetapi tiga kartu fakta terpotong di 720p |
| months | Grafik dasbor; nama bulan disebut tiga kali |
| streak | "10" lalu "10 days in a row": diulang; latar kosong |
| guess | Paling polos: tiga kotak di bidang hitam |
| song | Klimaks yang sesak: sunburst, pil, heatmap, daftar terpotong |
| repeat | Kembaran slide first (violet yang sama, komposisi sama) |
| artist | Marquee nama + bintang: dekorasi, bukan informasi |
| album | Terbaik (piringan keluar sampul); peringkat 2-5 jadi thumbnail miring kecil |
| discovery, decade | Satu fakta di bidang kosong, bentuknya meniru slide lain |
| weekdays | Tabel bar biasa, duplikat bahasa months |
| clock | Bulan bercahaya + bintang acak: glow; cincin 24 jam yang bagus justru kecil |
| type | Ledakan bergerigi sebagai wadah teks; "What it means" label tak perlu |
| yoy | Dua kartu gelap miring; "+24%" tanpa gambaran besarannya |
| outro | Konfeti, stempel tahun, empat tombol setara |
| kartu | Polaroid, selotip, stiker, halftone, pil bertumpuk sampai mepet bawah |

## 2. Arah seni

**Satu seri sampul piringan "library music": tinta datar, satu bentuk geometris besar per sampul, bentuk itu digambar dari data pengguna.**

Alasan: Limusic adalah pemutar musik, jadi sampul piringan datang dari dunianya sendiri. Tinta datar dan geometri paling murah di CPU rendering (tanpa blend, grain, blur; risograph butuh `multiply`, poster gig butuh tekstur). Tiap tahun pengguna menghasilkan gambar berbeda, tidak bisa ditukar dengan produk lain.

Aturan:
- Satu motif per slide, besar, boleh terpotong tepi jendela. Teks di bidang tenang, tidak menimpa motif.
- Tanda khas: lingkaran/alur piringan. Muncul di intro, song, album, kartu saja.
- Hapus: `sticker`, `halftone`, `BURST`, polaroid, selotip, sunburst, marquee, bintang/matahari `SKY`, konfeti, `animate-pulse`, kemiringan acak, bayangan besar.
- Sampul album: persegi tegak, radius 4px, tanpa bayangan.
- Tipe: tetap Montserrat (900 judul, 600 isi) dan Oxanium (angka saja). Tanpa font baru.
- Pil kicker huruf besar diganti satu baris kalimat biasa (600, 18px), hanya bila judul tidak menjelaskan diri. Label kecil huruf besar berjarak dibuang.
- Tata letak rata kiri, margin 96px; tidak semua dipusatkan. Muat penuh di 1280x720 tanpa gulir.

## 3. Palet

Skema **tetradik persegi panjang** (dua pasang komplementer) di OKLCH, berangkat dari warna merek (lime terukur h126.7, merah h21.4):

- **h22 merah** komplemen **h202 teal**
- **h128 lime** komplemen **h308 ungu**
- Netral: `ink` condong h308, `paper` condong h128 (bukan krem).

| Token | Hex | oklch |
|---|---|---|
| ink / paper | #120C18 / #F3F7EE | .17 .025 308 / .97 .012 128 |
| lime / leaf / moss | #B4F543 / #5B7F1D / #253310 | .895 .21 / .55 .13 / .30 .06 (h128) |
| aqua / teal / abyss | #54E2EC / #007178 / #003033 | .84 .12 / .50 .085 / .28 .048 (h202) |
| lilac / violet / plum | #D6B3F6 / #7D2DB2 / #34134B | .82 .10 / .48 .20 / .27 .10 (h308) |
| blush / red / wine | #FFB4B1 / #DF1335 / #551015 | .84 .087 / .575 .225 / .30 .10 (h22) |

**Perjalanan:** hue hanya maju searah roda (128, 202, 308, 22, 128), dua putaran, berakhir kembali di lime/ink. Slide yang dilewati tidak merusak urutan. Slide bertetangga selalu beda terang (terang/gelap) agar transisi terasa. Urutan slide tidak diubah. Klimaks (song) satu-satunya bidang merah penuh.

Kontras dihitung WCAG 2.x (python, OKLCH ke sRGB dengan pemotongan chroma). Kolom: teks / aksen di latar / teks di atas aksen.

| Slide (hue) | latar | teks | aksen | aksen 2 | kontras |
|---|---|---|---|---|---|
| intro (128) | lime | ink | red | violet | 14.73 / 3.76 / paper 4.52 |
| first (128) | moss | paper | lime | lilac | 12.41 / 10.31 / ink 14.73 |
| time (202) | aqua | ink | wine | teal | 12.34 / 9.15 / paper 13.15 |
| months (202) | abyss | paper | blush | teal | 13.16 / 8.44 / ink 11.37 |
| streak (202) | teal | paper | lime | abyss | 5.33 / 4.43 / ink 14.73 |
| guess (308) | plum | paper | lime | violet | 14.43 / 12.00 / ink 14.73 |
| song (22) | red | paper | ink | wine | 4.52 / 3.92 / paper 17.73 |
| repeat (22) | wine | paper | aqua | red | 13.15 / 9.15 / ink 12.34 |
| artist (128) | lime | ink | violet | leaf | 14.73 / 5.56 / paper 6.69 |
| album (128) | moss | paper | lilac | leaf | 12.41 / 7.46 / ink 10.66 |
| discovery (202) | aqua | ink | red | teal | 12.34 / 3.14 / paper 4.52 |
| decade (202) | abyss | paper | blush | teal | 13.16 / 8.44 / ink 11.37 |
| weekdays (308) | lilac | ink | moss | violet | 10.66 / 7.46 / paper 12.41 |
| clock pagi | blush | ink | teal | red | 11.37 / 3.42 / paper 5.33 |
| clock siang | aqua | ink | wine | teal | 12.34 / 9.15 / paper 13.15 |
| clock sore | wine | paper | aqua | red | 13.15 / 9.15 / ink 12.34 |
| clock malam | plum | paper | lime | violet | 14.43 / 12.00 / ink 14.73 |
| type (22) | blush | ink | violet | red | 11.37 / 4.30 / paper 6.69 |
| yoy (22) | paper | ink | red | lilac | 17.73 / 4.52 / paper 4.52 |
| outro (128) | ink | paper | lime | violet | 17.73 / 14.73 / ink 14.73 |

Aturan pakai:
- Aksen berkontras di bawah 4.5 (intro, streak, song, discovery, clock pagi, type) hanya untuk angka/judul ≥24px tebal atau bentuk.
- Aksen 2 **hanya untuk motif**, tidak pernah teks (turun sampai 1.66). Batang/blok yang membawa data memakai `ink` atau aksen, bukan aksen 2.
- Di `red` dan `teal`, teks harus opacity 1 (pada .85 menjadi 3.54 dan 4.31). Di latar lain boleh .85; buang `opacity-70/75` pada teks.
- `Pal` mendapat satu bidang baru `pop2`; `sky` dihapus.
- Kartu berbagi: latar lime, teks ink, blok angka ink dengan angka lime, nomor peringkat red, tanpa halftone.

## 4. Latar per slide (SVG/CSS statis)

| Slide | Motif |
|---|---|
| intro | "Piringan setahun" memenuhi sisi kanan: satu cincin per minggu, tebal = menit minggu itu. Minggu kosong = celah. Label tengah lime berisi sampul lagu teratas |
| first | Garis 365 tik di dasar; hanya tik hari pertama tinggi dan berwarna aksen, tanggalnya di sebelahnya. Ganti "01" |
| time | Spektrum 52 batang (menit per minggu) selebar jendela, tinggi 22% dari bawah, satu `<path>` |
| months | 12 kolom penuh dari tepi bawah, tanpa celah dan radius; puncak aksen, nilainya ditulis di atas kolom |
| streak | Kisi setahun 53x7; hari beruntun terpanjang menyala lime, hari terbesar diberi cincin. Kartu "biggest day" jadi satu kalimat |
| guess | Tiga blok vertikal (violet, plum, violet) sebagai peti piringan; sampul berdiri di tiap blok |
| song | Alur konsentris (circle stroke, jarak 14px) berpusat di sampul, terpotong tepi kiri. Heatmap tetap; runner-up jadi tiga baris |
| repeat | N bingkai persegi bergeser 8px di belakang sampul, N = jumlah putar hari itu (maks 20) |
| artist | Pita horizontal penuh di dasar, lebar segmen = waktu 5 artis teratas, nama di segmen; foto bulat besar di atasnya |
| album | Piringan besar keluar dari sampul (yang sudah ada, diperbesar); bidang kiri leaf datar. Peringkat 2-5 sebagai punggung piringan: baris teks bergaris |
| discovery | Kisi titik: satu titik per artis baru (maks 200), titik artis teratas besar beraksen |
| decade | Penggaris dekade: batang per dekade dari lagu teratas, dekade pemenang aksen |
| weekdays | Tujuh pita horizontal setebal 1/9 tinggi, panjang = menit, nama hari di dalam pita |
| clock | Cincin 24 jam diperbesar sampai ~90vh, sebagian keluar tepi; panjang jari-jari = detik per jam, puncak aksen. Warna bidang menggantikan langit |
| type | Empat kuadran bidang; kuadran tipe pengguna diisi aksen dan memuat namanya, tiga lainnya hanya nama |
| yoy | Dua piringan datar berdampingan, luas sebanding menit tahun lalu dan tahun ini (radius = akar rasio) |
| outro | Kartu di kiri, daftar lagu bergaya sampul belakang; satu tombol utama (Simpan gambar), sisanya tautan teks |

Kartu berbagi: sampul persegi dengan piringan mengintip, cincin minggu yang sama dengan intro, tracklist 5 baris, maksimum dua fakta tambahan agar bagian bawah bernapas.

## 5. Gerak

Karakter: mekanis, mantap (jarum turun, bukan melenting). Buang semua easing overshoot, `spin-in`, `slap`, `shake`, `drop`.

Hanya tiga kelas masuk:
- `rise`: opacity + translate 16px, `--dur-enter`, `--ease-out`.
- `grow-x` / `grow-y`: scale, `--dur-enter`, `--ease-move`.
- `reveal`: opacity + scale .96 ke 1, `--dur-slow`, `--ease-out`.

Tunda = `calc(var(--d) * var(--step))`. Urutan baku: motif (d0), judul/angka (d3), fakta (d6), aksi (d9). Selesai di bawah 1 detik.

| Slide | Koreografi (satu momen) |
|---|---|
| intro | Cincin muncul per 4 kelompok dari dalam ke luar (`reveal`), lalu angka tahun `rise` utuh |
| first | Tik hari pertama `grow-y`, lalu tanggal, lalu judul |
| time | Odometer (sudah ada) memimpin; spektrum `grow-y` sebagai satu elemen |
| months / weekdays / decade | Batang `grow-y`/`grow-x` berurutan, pemenang terakhir |
| streak | Kisi diam; lapisan run di-`clip-path: inset` kiri ke kanan sekali |
| guess | Tiga sampul `rise`; saat memilih, yang benar naik 12px, lainnya opacity .4 |
| song | Alur `reveal`, sampul, lalu judul. Heatmap muncul sebagai satu blok |
| repeat | Bingkai dalam 4 kelompok, menumpuk ke luar |
| artist | Foto `reveal`, pita `grow-x` |
| album | Piringan meluncur keluar (`translate`, sudah ada), lalu berputar |
| discovery | Titik dalam 4 kelompok; titik teratas terakhir |
| clock | Cincin `reveal` + putar -15deg ke 0 sekali; jika frame jatuh, buang putarnya |
| type | Tiga kuadran diam, kuadran pemenang `reveal` |
| yoy | Piringan tahun lalu diam, tahun ini membesar dari ukuran tahun lalu (`scale`) |
| outro | Kartu `rise` seperti ditarik dari sampul. Tanpa konfeti |

**Transisi antar slide:** sampul baru menggeser menutup yang lama: `clip-path: inset()` dari sisi arah navigasi, `motionMs(480)`, `cubicOut`, menggantikan lingkaran 700 ms. Slide lama diam (`hold` yang ada). Isi slide baru mulai masuk setelah `--dur-base`.

**Batas:**
- Satu-satunya loop: putaran piringan di album (4 s linear, diameter ≤ 30rem). Marquee artist dihapus.
- Maks 16 elemen beranimasi per slide; SVG banyak bentuk dianimasikan per `<g>`/pembungkus, tidak per bentuk.
- Hanya `transform`/`translate`/`scale`/`opacity`; `clip-path` hanya sekali jalan (transisi, run streak). Tanpa `filter`, `will-change` permanen, atau animasi atribut SVG.
- **Gerak Tenang:** semua masuk jadi fade saja (tanpa translate/scale), transisi crossfade, tanpa loop.
- **Gerak Mati / `prefers-reduced-motion`:** keadaan akhir langsung, odometer diam, tanpa loop (`motionMs` = 0).

## 6. Rencana implementasi

Satu tugas per komit; setelah agent lain selesai di `recap/`.

| # | Berkas | Isi | Estimasi |
|---|---|---|---|
| 1 | `palette.ts`, `types.ts`, `Recap.svelte` (`paint`) | Token baru, `pop2`, hapus `SKY.sky`/`CONFETTI`/`BURST` | 1 j |
| 2 | `Recap.svelte` style + transisi | Tiga kelas masuk, wipe inset, aturan Tenang | 1,5 j |
| 3 | `parts.svelte`, `ui.ts`, `Cover.svelte` | Hapus stiker/halftone/kicker pil, sampul datar; sesuaikan semua pemakai | 1 j |
| 4 | `motif.ts` (baru) + satu uji | Fungsi murni: menit per minggu, path batang, radius luas; uji tahun kosong, 53 minggu, nilai maks 0 | 1,5 j |
| 5 | Intro, Song, Album | Momen utama | 3 j |
| 6 | First, Time, Months, Streak, Repeat | Motif data waktu | 3 j |
| 7 | Artist, Discovery, Decade, Weekdays, Clock | Motif data lain | 3 j |
| 8 | Guess, Type, Yoy, Outro; hapus `RecapConfetti.svelte` | Penutup | 2 j |
| 9 | `lib/recapcard.ts` | Warna dan komposisi kartu | 2 j |

Total sekitar 18 jam. Kalau waktu terbatas: 1, 2, 3, 5 sudah mengubah kesan paling besar.

**Risiko WebKitGTK (CPU):**
- Menskalakan/memutar SVG sebesar jendela merasterisasi ulang tiap frame. Batasi `reveal` motif besar ke opacity bila terukur lambat.
- `clip-path` layar penuh saat transisi: ukur; cadangan = `translate` section baru.
- 365 `rect` atau 53 `circle`: gabung jadi sedikit `<path>` per warna; kisi dan alur harus diam setelah masuk.
- Putaran piringan: layer sendiri, isi sederhana (lingkaran datar, tanpa `repeating-radial-gradient` besar bila mahal).
- DOM: hanya slide aktif yang terpasang (sudah begitu lewat `{#key}`).

**Verifikasi:**
1. Ulangi harness yang menghasilkan `rich720` di 1280x720, plus satu ukuran jendela kecil; bandingkan per slide. Tidak ada yang terpotong atau perlu gulir.
2. Data tepi: judul sangat panjang, riwayat hanya 2 bulan, 1 artis baru, tanpa sampul, empat daypart.
3. Tangkap di Penuh, Tenang, Mati; di Mati tidak ada `getAnimations()` berjalan, di Penuh hanya album yang punya satu setelah 2 detik.
4. Ukur frame saat transisi dan slide album di mesin target (UHD 630) memakai cara di `docs/UI-PERFORMANCE.md`; catat angkanya di sana.
5. Kontras: nilai di tabel berlaku untuk hex di atas; bila hex berubah, hitung ulang.
