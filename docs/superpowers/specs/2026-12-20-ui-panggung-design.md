# Desain UI "Panggung" (Split-Stage) untuk Lantun

Tanggal: 2026-12-20. Status: disetujui 2026-12-20, termasuk penghapusan opsi pemutar klasik dan panel melayang (tanpa tab). Branch: `feat/ui-panggung`.

Gambar acuan ada di `ui-panggung/*.jpg`, sumber mockup-nya `ui-panggung/mockup.py` (ukuran 1440×900, data contoh).

## 1. Maksud

Tampilan Lantun sekarang terasa datar dan mirip tiruan pemutar lain (sidebar kiri, bar bawah). Yang dicari: tampilan kelas profesional dengan identitas sendiri, mengilap seperti gaya iOS, animasi yang tepat, tanpa kesan "AI slop".

**Tujuan**
- Pemutar menjadi benda utama di kiri (panggung), isi aplikasi di kanan.
- Satu bahasa visual dengan batas yang jelas (bagian 4).
- Tidak ada fitur, pintasan, atau pengaturan yang hilang (lampiran inventaris).

**Bukan tujuan**
- Mengubah mesin: Rust, pemutaran, lirik, offline, pustaka, API.
- Menulis ulang logika komponen yang sudah jalan.
- Merilis versi baru.

**Gagal kalau**
- Lebih berat daripada build sekarang di WebKitGTK.
- Ada tombol atau pintasan yang hilang.
- Tema, tema terang, atau pengaturan tampilan yang dipilih pengguna rusak.
- Tampil seperti template: gradasi warna-warni, pendar neon, bola cahaya.

## 2. Cara yang dipertimbangkan

| Cara | Untung | Rugi |
|---|---|---|
| Tulis UI baru dari nol | Paling bersih | Lama, fitur mudah hilang (124 komponen) |
| Langsung ubah tanpa analisis | Cepat mulai | Kehilangan tidak ketahuan |
| **Inventaris, lalu pindah bertahap (dipilih)** | Aplikasi tetap jalan di tiap tahap, logika dipakai ulang | Perlu tahap inventaris |

Tidak ada sakelar "tampilan lama/baru": versi lama ada di git (`lantun-v1.3.0`).

## 3. Tata letak

### Kapsul atas (menggantikan sidebar dan titlebar)
Logo, mundur, maju, Beranda, Pustaka, Statistik, Audio | kolom cari (membuka palet, Ctrl K) | Dengar Bersama, Pengaturan, akun, tombol jendela. Ruang kosong kapsul tetap bisa dipakai menggeser jendela.

### Panggung (menggantikan bar bawah)
Satu pemutar dengan empat ukuran:

| Ukuran | Isi | Dipakai di |
|---|---|---|
| Ciut (88 px) | sampul, judul tegak, volume, sebelumnya/putar/berikutnya, cincin progres, buka | Pustaka, detail, Statistik, Audio |
| Panggung (38%, 360–540 px) | tab Lirik/Antrean/Komentar, sampul + piringan, judul, suka, ⋯, lirik, progres, kontrol, EQ, karaoke, volume, mini, perbesar | Beranda, Cari |
| Diperbesar | sampul, lirik, antrean/komentar, dok kontrol selebar layar | menggantikan halaman pemutar |
| Teater | lirik di tengah, dok yang sama | menggantikan mode teater |

Pengguna bisa menciutkan atau membuka panggung di halaman mana pun.

Menu ⋯: simpan ke daftar putar, putar berikutnya, radio, buka album, buka artis, bagikan, unduh, tempo dan nada, timer tidur, lirik melayang, komentar, perangkat.

Pemutar mini: dua ukuran yang sudah ada (600×200, 360×104) dengan gaya panggung.

### Jendela sempit (keputusan penyusun, mohon dicek)
Jendela minimum aplikasi 640×620.
- Lebar ≥ 1100 px: seperti tabel di atas.
- Di bawah 1100 px: panggung selalu ciut; membukanya langsung ke ukuran diperbesar.
- Di bawah 860 px: menu kapsul jadi ikon, kolom cari jadi tombol.
- Tinggi di bawah 700 px: sampul mengecil dan lirik di panggung disembunyikan.
- Diperbesar di bawah 1100 px: antrean/komentar pindah ke tab, tidak menjadi kolom ketiga.

### Halaman
Rute tidak berubah. Riwayat (`/history`) dibuka dari tab di Pustaka. Daftar putar yang disematkan di sidebar pindah ke baris "Tersemat" di Pustaka. Pengaturan tetap dialog, dikelompokkan seperti sekarang.

Halaman tanpa mockup (Review, Team, List, editor lirik, masuk akun, keadaan kosong/offline/error, dialog karaoke, tempo, Dengar Bersama) memakai pola halaman yang sama dan tidak diubah susunannya.

## 4. Bahasa visual

Aturan (papan O):

| | Boleh | Tidak boleh |
|---|---|---|
| Kaca | kapsul, panggung, menu, palet, dialog, pemutar mini | kartu dan daftar isi; kaca di atas kaca |
| Kilap | tepi atas kaca 1 px, sampul besar di panggung, piringan, tombol putar, kenop geser | pendar neon, teks bercahaya |
| Warna | satu cahaya dari sampul lagu yang diputar; aksen tema untuk kontrol | gradasi warna-warni, cahaya tanpa sumber |

- "Kaca" dibuat dari gradasi netral dan garis tepi. **Tidak memakai `backdrop-filter`.**
- Aksen mengikuti token tema (`--primary`), bukan warna jade yang ditulis mati. Jade hanya warna bawaan.
- Tombol putar satu-satunya tombol berwarna. Aksi utama halaman memakai warna teks (putih di tema gelap, gelap di tema terang).
- Sudut: kontrol 8–10, kartu 12–16, panel 20–24, kapsul penuh. Sudut dalam = sudut luar dikurangi jarak.
- Jarak di kelipatan 4. Ikon tetap dari set yang sudah dipakai aplikasi. Teks minimal 12 px.
- Huruf mengikuti pilihan pengguna; bawaannya Google Sans, termasuk untuk judul.
- Semua teks baru lewat `t()` dan ada di semua berkas bahasa.

### Gerak
- Hanya saat ada aksi. Tidak ada putaran terus-menerus (piringan diam).
- Kurva dan durasi memakai token gerak yang sudah ada; tunduk pada pengaturan Gerak dan `prefers-reduced-motion`.
- Pindah ukuran panggung: tata letak berganti seketika, lalu sampul bergeser dan sisanya memudar masuk. Tidak menganimasikan lebar atau tinggi.
- Hover hanya mengubah warna pada benda yang berulang (kartu, baris).

## 5. Batas performa (wajib, dari `docs/UI-PERFORMANCE.md`)

- Ukur dulu build sekarang di WebKitGTK dengan lagu diputar: Beranda diam, gulir Beranda, buka pemutar. Hasil baru tidak boleh lebih buruk.
- Cahaya sampul ada di satu lapisan sendiri (memakai kanvas kecil seperti `artroom.svelte.ts`), berganti lewat `opacity`. Tidak menulis properti ke `<html>` untuk ini.
- Kilap diagonal hanya pada sampul besar panggung, bukan `::after` di setiap sampul.
- Tidak ada bayangan diam pada kartu berulang, tidak ada transisi pada baris daftar.
- Tidak memakai mask besar; pudar lirik memakai tingkat opacity seperti sekarang.
- Lirik disapu per kata di semua ukuran, termasuk panggung (permintaan user 2026-12-20). Setelan "per baris" tetap ada bagi yang ingin lebih ringan.
- Diperbesar dan teater menutup halaman; `<main>` tetap dilepas dari render seperti sekarang.
- Kolom gulir di sebelah lirik diberi stacking context sendiri.

## 5a. Tema dan pengaturan yang sudah ada

Semua pilihan pengguna tetap berlaku. Butir di bawah adalah keputusan penyusun kecuali disebut lain.

- **Token baru** (permukaan kaca, cahaya) diturunkan dari token tema (`--popover`, `--primary`, `--ph`, `--hue`), supaya palet, aksen kustom, hue latar, dan Matugen ikut mewarnai.
- **Mode terang/gelap/sistem** tidak diubah, termasuk bawaannya (ikut sistem). Kaca, cahaya, dan piringan punya varian terang.
- **AMOLED:** permukaan hitam opak bergaris tepi, cahaya sampul mati.
- **Mono:** cahaya mati, piringan dan sampul ikut abu-abu (termasuk yang digambar lewat class CSS).
- **Aturan bentuk Material 3** di `layout.css` yang kini berlaku di semua tema diganti aturan baru, bukan ditimpa. Material You menjadi skema warna saja.
- **Kebulatan sudut** berlaku untuk kartu, panel, dialog. Kapsul tetap pil.
- **Gaya latar beranimasi** (aurora, orbs, dll.) hanya berlaku di diperbesar dan teater. Panggung memakai cahaya sampul yang diam. Sakelar "latar dari sampul" yang ada dipakai sebagai "Cahaya sampul".
- **Warna mengikuti sampul** (eksperimental) tetap ada dan mengganti aksen seperti sekarang.
- **Sampul hidup** dan sampul mengecil saat jeda menggerakkan sampul dan piringan sebagai satu kesatuan.
- **Lebar sidebar** dan kunci `sidebar_*` di `webprefs` dihapus. `ThemeMock` digambar ulang.
- **Ikon aplikasi buatan pengguna** menggantikan logo di kapsul.
- **Bilah judul sistem** (`win.chrome`), urutan tombol GNOME, inset macOS, dan area geser jendela tetap dihormati kapsul.
- **Banner update, toast, banner pemulihan** dipindah jangkarnya, karena bar bawah hilang.
- **Skala UI sampai 175%:** di bawah 700 px CSS, menu kapsul menjadi satu tombol menu dan rail menyempit.
- **Video:** panggung tidak boleh mengecat di atas lubang video mpv; `VideoSurface` tetap terpasang.

## 5b. Kalau mockup dan aplikasi berbeda, aplikasi yang menang

Daftar lengkap: `ui-panggung/inventaris-kontrol.md`, `inventaris-halaman.md`, `inventaris-tema.md`. Mockup menunjukkan rupa, bukan daftar fitur. Komponen dan logika yang ada dipakai ulang, hanya dikuliti ulang.

**Isi mockup yang tidak punya dasar di aplikasi, tidak dibuat:** indeks A–Z, urutan "Terbaru" dan tombol grid di Pustaka; jumlah pendengar di palet; durasi total daftar putar (pakai subjudul yang ada); "Campuran Harian" (hanya contoh pintasan); tombol "Putar" di artis (tetap "Acak" dan "Radio"); Shift/Ctrl+Enter dan pintasan huruf baru di palet. "Lama tidak kamu putar" adalah rak "Favorit terlupa" yang sudah ada dan hanya tampil bila datanya ada. Tombol Recap hanya tampil pada masanya (Des/Jan).

**Kontrol yang tidak tergambar di mockup, tempatnya (keputusan penyusun):**

| Kontrol | Tempat |
|---|---|
| Menu ⋯ lagu | `TrackMenu` digabung isi `PlayerOverflow`, lengkap (tidak suka, pustaka, blokir artis, pintasan, edit scrobble, hapus dari daftar, timer termasuk 90 menit) |
| Buka tautan, Segarkan, Discord, Last.fm | menu ⋯ kapsul yang sudah ada |
| Pil impor, penanda offline | kapsul, di samping Dengar Bersama |
| Tombol teater | dok ukuran diperbesar; F/T tetap |
| Kecepatan podcast, ±15 dtk, LIVE, tahan "berikutnya", penanda efek/timer/perangkat | panggung, sama seperti di bar sekarang |
| Video musik (Lagu/Video, cinema) | diperbesar dan teater; panggung menampilkan sampul |
| "Kembali ke…", "Kosongkan antrean" | tab Antrean, tidak berubah |
| Tab antrean dan lirik di pemutar mini | tetap ada; tidak ada tombol ✕ baru |
| Riwayat, Jelajahi, saran, klik kanan di palet | tetap; halaman `/search` tetap punya kolom sendiri |
| Ikon mik | mik = karaoke; lirik dibuka lewat tab Lirik |
| Tombol EQ | membuka halaman Audio |

**Dihapus (disetujui):** setelan "pemutar klasik" dan "tanpa tab" beserta panel melayang antrean/lirik/komentar (tahap 3).

**Perilaku yang dipertahankan**
- Teater dan diperbesar berperilaku seperti sekarang (kolom lirik/antrean, sorotan untuk lagu instrumental, klik sampul = putar/jeda). Esc: teater → diperbesar → panggung. Ctrl+E: panggung ⇄ diperbesar. Pindah halaman menutup ukuran diperbesar. "Buka pemutar saat memutar" membuka ukuran diperbesar.
- Halaman Audio tetap punya tiga tampilan (Sederhana, Slider, Kurva) dan meter lengkap.
- Beranda tetap mengikuti urutan, sembunyi, dan ukuran kartu pilihan pengguna; feed YouTube, "Ubah Beranda", dan "Lanjutkan lagi" tetap ada. Pintasan 0–18 ubin, ubin pertama besar, urutan bisa diseret.
- Tab Riwayat di Pustaka berpindah ke rute `/history`, tidak ditanam.
- Review dan editor lirik memakai panggung penuh, karena butuh bilah geser; rel hanya punya cincin progres.
- Belum ada lagu: panggung menampilkan ajakan memutar (lagu terakhir atau pintasan), rel tetap tampil.
- Syarat tampil yang ada berlaku di semua ukuran: perangkat remote, tamu Dengar Bersama, berkas lokal.

**Jebakan yang wajib ditangani** (rincian di berkas inventaris): posisi panel Tempo & nada bergantung pada `[data-player-bar]`; `<main>` dilepas dari render saat pemutar menutupnya; video adalah lubang dan satu `<video>` yang dipinjam bergantian; `LyricsView` tidak boleh di-remount saat ukuran panggung berubah; `watchLastfm` dan `watchListenBrainz` hidup di `Titlebar`; variabel `--rail`, `--np-left` dan selektor `[data-player-bar]`/`[data-nav-rail]` di `layout.css` harus ikut dibersihkan; tombol "berikutnya" memakai pointerdown/up.

## 6. Tambahan baru

| Tambahan | Catatan |
|---|---|
| Piringan di sampul, bisa dimatikan | ciri khas |
| Sakelar "Cahaya sampul" | |
| Sakelar "Efek kaca" | mati = permukaan rata. Mockup memakai tiga pilihan; tanpa blur, "Ringan" tidak punya arti |
| Tab Riwayat di Pustaka | rute lama dipakai |
| Perintah di palet Ctrl+K (buka teater, Audio, timer tidur) | palet sekarang hanya mencari; tanpa pintasan huruf baru |
| Jam dengar 24 jam di Statistik | data sudah dipakai `ListeningHours.svelte`; bentuknya saja yang baru |
| Seret kartu ke panggung (atas: putar, bawah: antre) | tahap terakhir, boleh dicoret |

Tidak dibuat: waveform per lagu (tidak ada datanya), piringan berputar.

## 7. Tahap pengerjaan

Tiap tahap berakhir dengan aplikasi yang bisa dijalankan.

0. Ukur angka dasar performa.
1. Dasar: token warna, permukaan, kontrol, sakelar efek.
2. Kerangka: kapsul dan panggung (ciut + panggung) menggantikan sidebar, titlebar, bar bawah sekaligus. Sampai tahap 3, tombol perbesar membuka pemutar yang lama.
3. Ukuran diperbesar, teater, pemutar mini.
4. Halaman: Beranda, Cari dan palet, Pustaka (termasuk baris Tersemat), detail, artis, Statistik, Audio, Pengaturan.
5. Jendela sempit, tema terang dan tema lain, keadaan kosong/offline/error.
6. Seret ke panggung.

**Cek tiap tahap:** `pnpm --dir ui check` 0 error, self-check `*.check.ts` lulus, butir inventaris tahap itu dicoba, tangkapan layar di WebKitGTK dibandingkan mockup, performa diukur.

## 8. Diserahkan ke pembuat

Pemecahan komponen, nama berkas, nilai persis token terang, susunan halaman yang tidak punya mockup, urutan di dalam satu tahap.

## Revisi setelah dicoba di aplikasi (2026-12-20)

Permintaan user, menggantikan butir di atas yang bertentangan:
- Piringan berputar saat lagu jalan (12 dtk/putaran, melambat saat jeda); berhenti bila gerak dimatikan atau jendela tersembunyi.
- Bar waktu bergelombang di panggung, rail (tegak) dan tampilan diperbesar.
- Lirik per kata; kedalaman dari tingkat opacity dan blur tipis bawaan. Blur tambahan dicabut karena ongkosnya belum diukur.
- Sampul keluar-masuk saat ganti lagu; tampilan diperbesar tumbuh dari panggung.
- Ongkos di WebKitGTK belum diukur.
- Tahap 4 (halaman) dan gaya teater/mini selesai 2026-12-20. Belum: seret ke panggung, `ThemeMock`, kunci `sidebar_*` di webprefs, ukur performa.

## Revisi 2026-12-21 (beta.2)

Permintaan user, menggantikan butir di atas yang bertentangan:
- Tanpa `backdrop-filter` di mana pun: menu, popup, dialog, dan bar yang menempel memakai lembar hampir opak.
- Statistik: hero dan aktivitas satu blok tanpa kartu; bagian lain bisa diurutkan dan disembunyikan (`statslayout.ts`, pref `stats_layout`).
- Penanda tab ditarik elastis (WAAPI `translate`/`scale`); chip Beranda dan Cari tanpa tarikan (`pull: false`).
- Lirik: kedalaman tiga tingkat (skala dan blur tipis menurut jarak dari baris aktif).
- Teater: jam tidak menabrak pil lirik; latar satu keluarga warna; F1 tanpa cincin spektrum (`BareHalo` dihapus).
- Piringan tetap berputar (diukur gratis di GPU); catatan pengukuran di `docs/UI-PERF-COMPLAINTS.md`.

