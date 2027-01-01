# Changelog

Perubahan Lantun. Versi di dalam aplikasi (Settings > About) ada di `ui/src/lib/forkChangelog.ts`.

## 3.101.1433 (2027-01-01)

**One installer that asks first, a gamelan hello, and lyrics controls back in kinetic mode**

### Highlights
- Updates stop at what's new now: pick Update now or Maybe later.
- Lantun says hi with a short gamelan phrase when it opens. Turn it off in Settings.
- LantunSetup can install for everyone on the PC. Windows asks for your OK first; say no and nothing changes.
- The installer plays a note per step, and its duck, dice and marbles can be picked up.
- The duck also turns up when your queue is empty or you're offline.
- Fixed: you can change the lyrics source, translation and karaoke again while kinetic lyrics are on.
- Fixed: no more dark band behind translations, no more clipped lyric tooltip on the island, and a softer hover light.
- Windows has one installer only now, LantunSetup. Still on the old .msi? Uninstall it in Windows first.

### Sorotan
- Update sekarang berhenti dulu di halaman yang baru: pilih Perbarui sekarang atau Nanti aja.
- Lantun nyapa pakai satu frase gamelan pendek pas dibuka. Bisa dimatiin di Settings.
- LantunSetup bisa masang buat semua orang di PC. Windows minta izinmu dulu; kalau ditolak, nggak ada yang berubah.
- Installernya bunyi satu nada tiap langkah, terus bebek, dadu, sama kelerengnya bisa diangkat.
- Bebeknya juga nongol pas antrean kosong atau lagi offline.
- Dibenerin: sumber lirik, terjemahan, dan karaoke bisa diganti lagi pas lirik kinetik nyala.
- Dibenerin: pita gelap di belakang terjemahan hilang, tooltip lirik di island nggak kepotong lagi, kilau hover lebih kalem.
- Windows sekarang cuma punya satu installer, LantunSetup. Masih pakai .msi lama? Copot dulu lewat Windows.

### Aplikasi dan lirik
- Sumber lirik yang belum tersimpan tidak lagi tampil "Unreachable" saat offline.
- Daftar "What's new" di installer tidak meluber lagi.

### Untuk kontributor
- NSIS dan MSI tidak dibangun lagi: `scripts/build.mjs [--setup]`, `latest.json` hanya berisi LantunSetup.
- `src-tauri/sounds/buka.wav` dibuat dari synth di `installer/ui/index.html`.
- `ui/src/lib/components/shell/Toy.svelte` (bebek yang bisa ditarik).

## 3.101.1235 (2027-01-01)

**Kinetic lyrics fill the screen, lyrics on the progress bar, and a lighter island**

### Highlights
- Every kinetic style brings its own background again and fills the whole screen. No more cards, dark bands or soft letters.
- Hover any progress bar to read what is sung there. The chorus (or the most replayed part) has its own colour.
- The style picker shows a real preview of every style.
- A thin light follows your mouse over panels and cards.
- The resting island redraws half as often.
- The Space style now visibly curves.
- Fixed: blank covers after the rename, lyrics twitching after an animation, blur popping back while you scroll.
- In-app updates on Windows now run LantunSetup, our own installer, and reopen the app by themselves.

### Sorotan
- Tiap gaya lirik kinetik pakai latarnya sendiri lagi dan penuh selayar. Nggak ada lagi kartu, pita gelap, atau huruf buram.
- Sorot progress bar mana pun buat baca lirik di detik itu. Bagian reff (atau yang paling sering diulang) warnanya beda.
- Pilihan gaya sekarang ada pratinjau aslinya.
- Ada kilau tipis yang ngikutin mouse di panel dan kartu.
- Island yang lagi tidur sekarang gambar ulangnya setengahnya saja.
- Gaya Angkasa sekarang kelihatan belok-belok.
- Dibenerin: sampul kosong habis ganti nama, lirik geser dikit habis animasi, blur muncul-hilang pas di-scroll.
- Update dari dalam aplikasi di Windows sekarang lewat LantunSetup, installer buatan sendiri, dan Lantun kebuka lagi sendiri.

### Teater dan lirik
- Mesin lirik kinetik dikembalikan ke versi 2.2912.230122, lalu diperbaiki di atasnya.
- Mode "ikut latar teater" dan sakelar "Latar bawaan tiap gaya" dihapus. Latar teater (hujan, scene) tetap untuk teater biasa dan mode wallpaper.
- Filter blur seluruh layar di gaya Sinema dan Lensa dicabut, juga pita hitam Sinema dan bayangan gelap atas-bawah di latar terang.
- Lirik per kata muncul di tooltip progress bar: pemutar, island, dan teater.
- Data "paling sering diulang" diambil dari YouTube tanpa akun.

### Untuk kontributor
- `ui/src/lib/motion/pointerglow.ts` (kilau pointer), `ui/src/lib/lyrics/lyricat.ts` (tes `lyricat.check.ts`), `ui/static/pratinjau/` (dibuat lokal).
- `scripts/build.mjs` tidak lagi ikut membungkus `.gitkeep`.

## 3.101.724 (2027-01-01)

**Big Update: new logo, cover colours, newer Tauri and Svelte, and a pile of bugs squashed**

The front number jumped to 3 because this one's big. Versions now read `<big>.<month+day>.<hour+minute>` (3.101.724 = 1 January, 07:24).

Angka depan naik ke 3 karena ini update besar. Mulai rilis ini nomornya `<besar>.<bulan+tanggal>.<jam+menit>` (3.101.724 = 1 Januari 07:24), jadi tidak lagi terbaca turun versi.

### Highlights
- A new logo that moves; opening the app feels like a little cartoon.
- Colours now follow your cover art.
- Pinned bars turned to clean glass, buttons went round.
- Cards slide in with a touch of motion blur.
- A whole pile of bugs got squashed.
- Updates download quietly; install them when you like.

### Sorotan
- Logo baru yang hidup, buka aplikasinya berasa nonton kartun.
- Warnanya sekarang ikut sampul lagu.
- Bar tempel jadi kaca bening, tombol dan chip membulat.
- Kartu masuknya mulus, ada blur gerak dikit.
- Setumpuk bug udah dibasmi.
- Update diunduh diam-diam, tinggal pasang kapan mau.

### Teater dan lirik
- Baris lirik yang baru naik sambil menajam (motion blur) di mode teater; mati kalau Motion atau Glass dimatikan.
- Kata yang belum dinyanyikan lebih terbaca.
- Ikon menu titik-tiga sama di semua layar, dan urutan tombol dock teater sama dengan Now Playing.
- Lirik kinetik tidak lagi bergeser atau meredup saat kontrol muncul; dok, panel, dan tombol atas jadi kaca buram di atasnya.
- **F1** menyembunyikan semuanya, termasuk jam.

### Halaman Audio
- Knob dua arah (balance, bass, treble, gain) terisi dari tengah, dengan titik di posisi nol.
- Angka gain ditulis sama di semua tempat (`+0.8`, `−1.3`, `0.0`). Meter tanpa sinyal menampilkan `–`.
- Meter loudness punya pemisah kolom dan tanda −14 LUFS / 0 dBTP. Slider EQ punya garis ±12 dB, dan band terpilih lebih jelas.
- Balance, Bass, dan Treble diberi judul "Whole signal". "Bands" sebaris dengan kontrol lain. Panah urutan hilang kalau efeknya cuma satu.

### Untuk kontributor
- `ui/code-sync.mjs` v3: hanya membaca. Membungkus berkas yang dilacak git, bernomor baris, bisa dipotong (`--split`) atau dibatasi ke yang berubah (`--since`). Perintah `unpack` dibuang.

### Nama dan data
- Sisa nama "limusic" di aplikasi sudah jadi "lantun". Saat pertama dibuka, data lama disalin sekali ke folder baru (`com.lantun.desktop`); folder lama dibiarkan. Siapkan ruang disk sebesar data lama.
- Folder data dirapikan: database di `db/`, log di `logs/`. Cache, model karaoke, dan unduhan update pindah ke folder lokal (`%LOCALAPPDATA%`), jadi tidak ikut profil roaming.
- Discord menampilkan "Lantun".
- Tautan `limusic://` tetap jalan, tautan baru `lantun://`.
- Layanan milik proyek Limusic (lirik, Listen Together, aplikasi Android) tetap memakai nama mereka.

### Update
- Di Windows, update diunduh di latar, disimpan di disk, dan tanda tangannya dicek. Banner muncul setelah siap: Pasang dan Mulai Ulang, atau Nanti. Menutup aplikasi tidak membuat unduhannya diulang.

### Tampilan
- Logo baru: huruf L gemuk dengan bola yang memantul, di ikon aplikasi, layar pembuka, dan indikator muat.
- Layar pembuka ala kartun: bola jatuh, kotak logo meletup keluar, huruf L menangkap bolanya. Klik untuk melewati. Latarnya polos dengan bayangan, tidak lagi berpendar.
- Indikator muat halaman memakai stiker logo bergerak (bola keluar dari badan L, memantul, lalu masuk lagi).
- Tema bawaan "Lantun" sekarang berwarna koral seperti logonya, di atas teal gelap; tema lain dan warna dari sampul tidak berubah.
- Mini island yang bersembunyi sekarang menyusut ke garis menyala, isinya ikut terkumpul, dan pijarnya lebih ringan.
- Default bahasa Inggris, teks lebih santai, dialog diberi kaca tipis, dan ikon pecah sebentar saat ditekan.
- Sapaan di Beranda lebih santai dan berganti-ganti per hari; kartu masuk dengan blur gerak tipis, dan saat satu kartu disorot, tetangganya sedikit mengabur.
- Chip, tombol, dan bar tempel seragam berbentuk kapsul; bar tempel jadi kaca buram yang rata, dan chip yang tidak dipilih polos.
- Warna sampul dipilih dengan algoritma Material. Tema Material memakai peran warna M3 asli, dan di tema lain kartu serta sidebar ikut bernuansa sampul.
- Setelan "latar sendiri" untuk lirik kinetik dihapus karena sudah tidak berpengaruh; "latar hidup" sekarang selalu terlihat.

### Perbaikan
- Ganti lagu cepat tidak lagi menimpa lagu baru dengan yang lama, dan "Sebelumnya" tepat setelah perpindahan gapless tidak lagi mengulang dari awal.
- Cache sampul tidak lagi bisa macet total; Listen Together, tautan perangkat, dan Last.fm tidak lagi menyambung ulang sesudah ditinggalkan.
- Gagal menghapus dari pustaka tidak lagi menimpa daftar dengan data lama.
- Dislike tidak lagi bisa menghapus lagu lain dari antrean, dan antrean awal tidak menimpa antrean yang lebih baru.
- Mengubah volume lalu menahan Next tidak lagi membatalkan fade.
- Mute dan solo di EQ terhitung sebagai perubahan preset.
- Mengganti sampul playlist dua kali berturut-turut tidak lagi menghapus berkas barunya.
- Linux: filter spektrum tidak tertinggal menyala saat dimatikan bersamaan dengan gagalnya `pw-record`.
- Windows tanpa WebView2 tidak lagi diam saja: muncul layar yang menjelaskan dan menawarkan memasangnya dari Microsoft.
- Rilis Linux dihentikan sementara; fokus Windows dan macOS dulu.
- Dari upstream: kerasnya lagu disamakan dengan benar, lagu tidak lagi gagal diputar saat pemutar YouTube dimuat dua kali, menambah ke playlist dicoba ulang setelah akun diperiksa, masuk lagi tidak menyisakan baris akun lama, dan mix tanpa ujung tidak dimuat terus.

### Di balik layar
- Tauri 2.12 (wry 0.57, tao 0.37, `windows` 0.62, WebView2 0.39). Build sekarang butuh Rust 1.92 atau lebih baru, dan Windows 7 tidak lagi didukung pustaka tersebut.
- Updater: `allowDowngrades` pindah dari kode web ke `tauri.conf.json`, mengikuti plugin updater 2.14.
- Svelte 5.64, Fontsource 6, tailwind-variants 4, `cargo update` untuk semua crate. Sintaks usang (`{@const}`, `class:`, `use:`) sudah dimigrasi.
- `ui/code-sync.mjs`: `--include` bisa bertingkat dan diulang, blok terpotong tidak lagi menimpa berkas utuh.
- Crate aplikasi bernama `lantun-app`; variabel lingkungan `LIMUSIC_*` jadi `LANTUN_*` (`lastfm.keys` lama masih terbaca).
- LantunSetup, installer sendiri, ikut rilis sebagai unduhan utama Windows. Isinya dipadatkan LZMA (sekitar 85 MB), dan `uninstall.exe` yang ditinggalkan hanya beberapa MB. `node scripts/build.mjs` sekalian membungkusnya. Lihat `docs/INSTALLER.md`.

## 2.2912.230122 (2026-12-29)

**Motion blur di semua transisi, stack lensa sinematik per scene, Angkasa WebGL**

- Motion blur (smear shutter) pada setiap pergantian baris/kata dan pada terjemahan di bawah; terasa kuat saat transisi, bukan sekadar fade.
- Stack lensa per scene memakai rig cahaya yang sudah ada (tanpa lapisan layar baru): arah cahaya kunci beda tiap gaya, lens flare anamorfik dengan ghost train, vignette mengikuti arah cahaya, chromatic aberration tipis di bloom reff, depth-of-field dengan autofocus yang rack saat reff, film grain tetap.
- **Angkasa** naik level: langit bintang WebGL (satu kanvas bersama, parallax mengikuti kamera), banyak kata kini membawa tanda SVG yang digambar dengan tinta sama seperti mata/bulan/hati (bukan emoji tempelan), kamera handheld, bayangan lembut pada kata; tanpa WebGL langit CSS tetap berdiri.
- **Sinema** tidak lagi diam: foto Ken Burns perlahan, sheen dan bayangan mengikuti arah cahaya masuk, dan sedikit terang saat reff.
- Gerak naik-turun kata dihapus (kamera hanya samping/mendekat); neon/ungu diganti tinta cetak (lensa, bentuk, angkasa).
- Kelopak asli melayang di **Balon**; celah ukuran foto pada gaya foto diperbaiki (full-bleed, bukan kartu).
- Bloom tetap hanya kata yang dinyanyikan saat reff; rim hanya huruf polos, bukan kertas/kartu/strip.

## 2.2912.221146 (2026-12-29)

**Lorong: galeri malam sungguhan, bloom lensa, hujan tetap hujan**

- Gaya kinetik baru **Lorong** (WebGL, satu kanvas bersama): koridor galeri dari foto plester dan aspal, sampul lagu digantung di bingkai kayu dengan lampu lukisan, lantai basah memantulkannya; langit-langit tertutup dengan lampu rel.
- Tiga komposisi bergilir (kata hero, blok editorial, sisi kiri/kanan) dengan tiga transisi berbeda; kata yang dinyanyikan mendapat bloom hangat hanya saat reff.
- Bloom lensa pada lampu lukisan dan vignette sudut yang sedikit off-axis; 60 fps di UHD 630 pada resolusi penuh.
- Saat hujan atau scene dipilih, Lorong berdiri turun: hujan tinggal hujan dengan embunnya, teks menggantung di atasnya.
- Tanpa WebGL, dinding plester dan bingkai kayu sungguhan menggantikan gradien; sampul yang ditolak jaringan tidak meninggalkan bingkai kosong.
- **Barang** memakai enam foto benda asli; **Bunga** memakai kelopak anggrek guntingan yang jatuh berputar.
- Gelombang mini-player memakai fisika air yang sama dengan pemutar; envelope energi "teriak lalu bisik" untuk reff.
- Sumber lirik Asia, pencarian katalog, dan tugas island dirapikan.

## 2.2912.122751 (2026-12-29)

**Gaya Gugus, lagu lambat lebih tenang, lirik per baris hidup**

- Gaya kinetik baru **Gugus**: kata yang dinyanyikan besar di tengah, kata sebelumnya kecil di atasnya.
- Lagu lambat tidak lagi mendapat gaya ramai, bunga anggrek, atau stiker reaksi di mode Otomatis.
- Lirik yang hanya punya waktu per baris: kamera terus bergerak sampai baris berikutnya, kata masuk bertahap.
- Terjemahan jadi satu bilah di bawah, sama di semua gaya.
- Kontras, tumpang tindih, teks terpotong, dan sisa lirik lagu sebelumnya saat ganti lagu diperbaiki di banyak gaya.
- Pencarian katalog, tugas di island, dan sumber lirik ikut dirapikan.

## 2.2812.181500 (2026-12-28)

**Lebih tenang, kamera lebih hidup**

- Jedug dan guncangan dicabut: kamera tidak lagi memukul mengikuti drum, tidak ada kilatan putih, cincin, percikan, atau kata yang berdenyut.
- Kamera panggung bergerak seperti dipegang tangan dan sedikit menoleh ke kata yang dinyanyikan. Sudut tiap baris di gaya poster berbeda, gerak di dalamnya pelan.
- **Angkasa** dibuat ulang: kata menyusuri garis lengkung, kamera ikut berputar supaya kata yang dinyanyikan tegak, debu ikut lewat, pijar ungu diganti halo putih lembut.
- Satu kata besar dan sisanya kecil, diukur per baris: di angkasa, Denyut, dan sinema berselang-seling. Yang dibesarkan adalah kata yang ditahan penyanyinya.
- Sinema ganti bagian lewat buram lensa dengan cahaya sesaat.
- Pijar lebar saat reff dihapus, matahari sinema diredam, garis **gelombang** digambar seperti peta kontur.
- Stiker emoji hanya muncul kalau kata di liriknya memintanya.
- Teks yang bisa menggumpal saat baru dibuka: huruf lebar kini ditunggu sebelum kata disusun.
- Lagu yang diulang tetap difilmkan lain, kata yang sudah dinyanyikan tetap menetap.

## 2.2812.173200 (2026-12-28)

**Gaya lirik kinetik baru** (dipilih Otomatis, atau sendiri di setelan)

- **Blok**: huruf lebar ditumpuk jadi blok, kata kuncinya menjulang.
- **Cetak**: lembar cetak merah-hitam; kata yang diulang mengerumun, atau sampul lagu dijepit di tali.
- **Pernak-pernik**: bidang dua warna dengan benda asli (bebek karet, dadu, kelereng, kaset) melayang.
- **Angkasa**: serif bercahaya di langit malam, kamera menyusuri kata lewat garis putus-putus.
- **Denyut**: tiap baris dapat adegan sesuai isinya (jam, ombak teks, lingkaran di sekitar sampul, kata dilingkari, garis panjang), tidak sama dua kali berturut.
- Sudut kamera dan warna mengikuti baris dan suasana lirik. Otomatis juga membaca kata yang diulang dan panjang baris.
- **Bentuk** ganti nama jadi **Barang**: lingkaran dan bintang gambar diganti foto benda.
- **brat** kini dua pilihan: **brat** selalu penuh layar, **brat stiker** selalu kartu stiker.

**Perbaikan**

- Pergantian gaya dan baris digeser seperti kamera, yang lama dan baru terlihat bersamaan; gaya baru berangkat sedikit sebelum katanya dinyanyikan.
- `brat` mendadak mengecil jadi kartu saat berpindah, kamera lensa lebar masih bergeser sesudah ganti gaya, teks kaset keluar dari label, layar TV terlihat tempelan, kartu piringan berkedip, dan gerak yang melampaui target lalu kembali.
- Island: pil tab yang digeser mengecil dan tertinggal dari penunjuk.
- Tab lirik di island menunjukkan isi tiap sumber, seperti pemilih sumber di aplikasi.

## 2.2812.150602 (2026-12-28)

**Island**

- Sedikit lebih kecil (85% dari sebelumnya), termasuk panelnya.
- Didiamkan 10 detik, atau saat program lain layar penuh (video, game, presentasi), island menyusut jadi garis pelangi berpendar di pojok atas (kiri, atau kanan bila posisinya kanan). Sorot atau klik garisnya untuk membuka. Saat layar penuh ia tidak muncul sendiri waktu ganti lagu.
- Deteksi layar penuh hanya di Windows. Video di jendela biasa tidak dihitung.
- Sampul di island diberi pendar tipis, dan garisnya muncul dengan animasi.

**Wallpaper** (build lokal)

- Versi awal mesin wallpaper Lantun sendiri (layar utama): sakelar **Pasang langsung di desktop** menaruh panggung lirik di belakang ikon desktop. Windows, macOS, dan Linux X11; Wayland belum. Di Windows ia disembunyikan saat program lain layar penuh. Belum diuji di aplikasi asli.
- Setelan wallpaper baru: gelapkan, dan kartu lagu di salah satu dari empat sudut.
- Tombol **Pasang ke Wallpaper Engine / Lively** di setelan wallpaper: menulis paket siap pakai dengan setelan zoom, posisi, gelap, kecerahan, dan warna. Garis island sekarang diam di posisi island, bukan di pojok.

## 2.2812.85904 (2026-12-28)

**Island**

- Pencarian di island sekarang seperti Ctrl+K: riwayat, baris lirik tersimpan, saran lagu, artis, dan album, lalu semua hasil per bagian di panel itu juga. Ada tombol tambah ke antrean dan buka di Lantun, dan panah atas/bawah + Enter.
- Panel tidak lagi menutup hanya karena pointer pergi. Ia menutup saat diklik di tempat lain, Esc, tombolnya, atau setelah memilih lagu.
- Seret atau tempel link ke island: YouTube dan Spotify langsung diproses; link lain ditanyakan dulu, dan pertanyaannya tidak tertutup sampai dijawab.
- Tab setelan baru **Island**: ukuran saat tertutup (normal, kecil, garis), posisi (kiri, tengah, kanan), dibuka dengan diam di atasnya atau klik, dan apakah membuka sebentar saat ganti lagu.
- Pointer yang sekadar lewat tidak lagi membukanya, dan tooltip tidak muncul di dalam island.
- Diperbaiki: sakelar "island saat aplikasi tidak fokus" tidak pernah tersimpan.

**Setelan** dikelompokkan ulang: grup Lirik (sumber, gaya, kontribusi) dan Layar (Theater & wallpaper, Island), pintasan global pindah ke Aplikasi, jam theater punya bagiannya sendiri.

**Lirik kinetik**

- Foto dan kertas mengisi layar penuh di atas latar theater; sudut kamera rendah/tinggi per bagian lagu; warna cahaya mengikuti isi lirik; bayangan jendela, kerai, daun, dan lemari; vignette dan bloom hanya di gaya yang cocok.
- Gaya `bentuk` disusun ulang, `putar` tidak lagi melempar kata sebelumnya keluar layar; keduanya jauh lebih ringan.
- Diperbaiki: wallpaper kosong setelah aplikasi masuk tray, huruf putih di kertas putih, teks terpotong, teks naik-turun, dan kamera melompat setelah jeda.

## 2.2812.4128 (2026-12-28)

- Reaksi emoji di semua gaya lirik kinetik: pada kata tertentu (dan saat jeda panjang) emoji 3D dengan satu kata pendek muncul di sudut, dengan sembilan gerak. Daftarnya di `ui/src/lib/lyrics/kinetic/reactions.json`; bisa dimatikan.
- Satu gaya dipakai 3 sampai 6 baris sebelum berganti, dan gaya lama sudah pergi sebelum yang baru muncul, jadi tidak saling menimpa.
- Mini island ala macOS: cincin progres di sekeliling sampul saat tertutup; saat terbuka gelombang air yang beriak di bawah pointer, dengan waktu berjalan dan sisa. Tab panelnya segmented control beranimasi, permukaannya diberi cahaya, dan tombol cari di luar panel dihapus.
- Potongan kertas berisi baris sebelumnya dihapus; di bawah tinggal terjemahan.
- Diperbaiki: kata terpotong saat kamera mendekat, lirik panjang di gaya Brat, ketik, lensa, dan sorot keluar layar, wallpaper tertutup taskbar Windows, animasi buka-tutup island yang bertumpuk, dan jeda kosong saat ganti baris di gaya sinema.

## 2.2712.225617 (2026-12-27)

- Lirik kinetik mengikuti latar theater (hujan, sampul, latar bergerak). Gaya kertas dan foto muncul sebagai lembar di atasnya; latar bawaan tiap gaya bisa dinyalakan kembali.
- Gaya baru **Brat**: satu bidang warna dengan teks kecil huruf kecil, berganti warna tiap baris, hijau dan putih sebagai warna utama. Di Otomatis ia tampil sebagai kartu persegi.
- Baris sebelumnya tampil di potongan kertas, dan terjemahan ditulis kecil dengan huruf tulisan tangan (Mynerve).
- Kamera mendekat setelah satu baris selesai dinyanyikan. Satu gaya dipakai 2 sampai 3 baris sebelum berganti.
- Terjemahan Groq ikut membaca deskripsi album dan dilarang menambah hal yang tidak ada di lirik.
- Mini island menempel di tepi atas, punya bilah progres, dan panel cari, pustaka, antrean, serta sumber lirik.
- Tab Settings baru **Theater & wallpaper**. Wallpaper sama dengan theater: tema, latar, dan jam.
- Stiker meme dihapus.
- Diperbaiki: bidang hitam di bawah dan di samping gaya berfoto, lirik terpotong atau keluar layar, halaman senja yang terdorong ke atas, tinta gelap di atas latar gelap, bayangan 3D yang keras, dan kursor ketik ponsel yang mendahului teksnya.
- Perbaikan mesin dari Limusic 2.0.1: server audio yang tidak menjawab tidak lagi menghabiskan antrean, posisi tetap di tempat saat dijeda, suara hidup lagi setelah layanan suara Linux dimulai ulang, login Windows bertahan saat YouTube memperbarui sesi, saran pencarian untuk akun yang tak pernah diberi saran, durasi podcast berjam-jam, sampul file lokal yang rusak, romanisasi yang meleset satu baris, serta pengamanan gambar dari perangkat tertaut dan server sinkron.

## 2.2712.213626 (2026-12-27)

- Stiker meme "anomali" (Tung Tung Sahur, Tralalero Tralala, dan lain-lain) dengan teks yang mengikuti isi lirik, satu tiap bagian lagu, diletakkan di sudut yang paling sedikit menutupi kata. Bisa dimatikan di menu kinetik.
- Lirik dibaca suasananya: warna lampu, pijar kata (sedih, cinta, api, malam, dan lainnya), stiker, dan cara satu adegan berganti ke adegan berikutnya.
- Tujuh transisi adegan menggantikan satu gerak yang sama.
- Ganti lagu sekarang menyilang penuh mengikuti lama crossfade, dan jam lirik menunggu selama lagu baru masih dimuat.
- Lagu yang langsung bernyanyi tidak lagi didahului kartu judul sekejap.
- Diperbaiki: kata bertanda hubung dipecah jadi beberapa baris, lirik panjang terpotong, teks naik-turun, gambar digambar ulang saat kontrol muncul, buku dan ponsel berganti sebelum selesai, dan kotak di sekeliling kata.
- Wallpaper sama dengan mode teater: warna tema, sampul, dan piringan ikut terbawa.
- Otomatis lebih beragam: satu gaya menuntaskan satu bagian, dan reff berganti tampilan tiap kali kembali.

## 2.2712.193939 (2026-12-27)

Nomor versi sekarang `2.<tanggal bulan>.<jam menit detik>`.

- Gaya kinetik baru: Sorot, Bunga, Strip, CD, Tipografi, Bentuk, Sinema, Retro, Gelombang, Lensa, dan Ketik.
- Latar sampul yang mengalir, sorot cahaya yang mengikuti kata, dan kilatan saat lagu ganti bagian.
- Penggeser **Lebar kamera** di menu kinetik.
- Otomatis ikut isi lirik (telepon, bunga, laut, kenangan, surat, cahaya).
- Kartu piringan hitam di awal lagu dan saat jeda panjang. Gerak ikut dentum dihapus.
- Mode wallpaper bisa menampilkan hujan, dan gaya berlatar penuh menipis supaya hujan terlihat.
- Island muncul sendiri saat jendela utama diminimalkan, ditutup ke tray, atau tidak fokus (bisa dimatikan).
- Font yang terlalu umum diganti (Young Serif, Familjen Grotesk, Gochi Hand).
- Cahaya jendela yang jatuh di gaya kertas, gradien warna dari sampul di gaya berlatar buram, dan teks sedikit miring tiap baris.
- Diperbaiki: huruf terpotong di Sorot dan Bentuk, lirik keluar piringan di CD, dua kursor di Ketik, bidang gelap bertepi keras saat kamera bergeser, Ketik untuk lirik per baris, dan tata letak Bunga dan CD di layar 4:3.
- Rilis 2.3.x tidak pernah terbit karena satu tes pemutar kehabisan waktu di CI; tes itu kini dijalankan satu per satu.

## 2.3.1645+1226 (2026-12-27)

Rilis 2.3 pertama. Sejak 2.2.3:

- Lirik kinetik di mode teater: sepuluh gaya (Roda, Layar, Putar, Senja, Kolase, Pop, Editorial, Paragraf, Halaman, Tulisan) dan Otomatis, tiga tingkat detail, warna dari sampul atau pilihan sendiri.
- Mode wallpaper: panggung kinetik sebagai wallpaper di Wallpaper Engine atau Lively. Nyalakan di Settings > Appearance atau di menu kinetik mode teater, lalu tempel alamatnya.
- Plugin (WebAssembly, bertanda tangan): Saring Versi, Salin Lirik, Cari di Web.
- Island: mini player menempel di tengah atas layar.
- Lirik video musik diselaraskan lewat subtitle.
- Layar tidak tidur saat mode teater atau video diputar.
- Lebih ringan, dan kode ditata ulang per fitur.

Baru di versi ini:

- Gaya baru: **Layar** (kotak pencarian, obrolan, layar kunci, liriknya diketik) dan **Senja** (kertas dan huruf cetak tua). Gaya Terowongan diganti Roda, Putar, dan Kolase.
- Bahan asli: foto kertas, kayu, bata, dan gabus, serta sampul lagu, menggantikan gradasi buatan. Delapan font tambahan.
- Otomatis membaca tiap bait (kecepatan, jumlah dan panjang kata) sebelum memilih gaya.
- Duet, vokal latar, dan nada panjang yang sudah disusul baris berikutnya tampil sebagai label sendiri dan menyala per kata.
- **F1** kini hanya menyembunyikan kontrol. Tidak ada yang membesar atau bergeser; jam dan lirik tetap di tempat.
- Antrean tidak lagi tertimpa lirik kinetik.
- Kata tidak lagi saling menimpa saat ukuran panggung berubah atau katanya sangat panjang.
- Hujan di kaca mengenai lirik kinetik, dan kata yang dinyanyikan memukul mengikuti dentum.
- Lirik tanpa waktu per kata tampil per baris. Kata tidak lagi memudar saat jeda.
- Lirik versi panjang tidak lagi disorot di potongan yang lebih pendek.

## 2.3.1435+1226 (2026-12-27)

- Lirik kinetik di mode teater: terowongan, paragraf, pop, halaman buku, tulisan tangan, dan editorial, atau dipilih otomatis mengikuti lagu. Ada mode ringan, standar, dan maksimal (ikut bass). Semua diatur dari tombol teks di atas mode teater.
- Mengikuti setelan: font lirik, romanisasi, terjemahan, gerak, dan gerakan halus.
- Layar tidak tidur selama mode teater atau video musik diputar.
- "Berikutnya" jadi pil kecil di 10 detik terakhir.
- Garis progres tidak pecah lagi saat dijeda di suasana hujan, dan memantul kembali saat ganti lagu.
- Island: scroll mouse di atasnya mengatur volume.

## 2.3.1410+1226 (2026-12-27)

- Lirik melayang: baris panjang meluncur dengan pegas, dan pergantian baris menyusul 0,1 detik dengan sedikit pantulan, tidak lagi kaku.
- Terjemahan Groq tidak lagi mengulang baris aslinya, termasuk yang sudah tersimpan.
- Lirik video musik: video yang berhenti atau terpotong di tengah digeser per bagian, lirik lama dicocokkan ulang sekali, dan geseran manual bisa sampai ±60 detik.

## 2.3.1319+1226 (2026-12-27)

- Lirik video musik: kalau YouTube tidak memberi peta waktunya, lirik digeser mengikuti subtitle video. Kalau tidak bisa dicocokkan dan durasinya beda, lirik tampil tanpa sorotan sampai digeser manual.
- Lebih ringan: memori tampilan turun sekitar 18% (diukur di Edge headless), kerja JavaScript latar hujan turun sekitar 35%, dan loop animasi tidak lagi bangun di setiap refresh layar.

## 2.3.1115+1226 (2026-12-27)

- Floating island: mini player yang menempel di tengah atas layar, mengecil jadi pil, melebar saat disorot (menu ... di mini player).
- Lirik kecil (bawah sampul, island, lirik melayang) satu baris dan bergeser mengikuti kata yang dinyanyikan.
- Lirik utama: blok 2 sampai 3 baris aktif diposisikan di tengah, terjemahan lebih tegas, scrollbar disembunyikan.
- F dan T: transisi tenang (naik dari bar, meredup seperti bioskop). Minimize dan restore diserahkan ke Windows.
- Pointer Lantun tanpa ekor, cincin, dan animasi diam.
- Popup mengikuti warna tema. Last.fm: form kunci API di Pengaturan > Scrobbling.

## 2.3.2227+1226 (2026-12-26)

- Kode ditata ulang: folder per fitur, file Rust dan TypeScript raksasa dipecah. Tampilan tidak berubah. Peta: docs/STRUCTURE.md.
- Windows: runtime Visual C++ kini ikut di dalam aplikasi, jadi bisa dibuka di Windows yang belum punya Redistributable.
- Script setup, build, dan cek untuk Windows, Linux, dan macOS di folder scripts.

## 2.3.2056+1226 (2026-12-26)

Format versi baru: `2.3.<jam build>+<bulan tahun>`.

**Plugin**

- Lantun sekarang bisa ditambah plugin: tema, panel pengaturan sendiri, suasana suara, catatan di lirik, filter lagu, sampai info dari internet.
- Plugin ditulis pakai Rust, jalan terkurung (WebAssembly), wajib bertanda tangan, dan hanya melakukan yang kamu setujui. Panduannya di [docs/PLUGINS.md](docs/PLUGINS.md).
- Pusat Plugin bisa dibuka dari **Ctrl+K**, menu **⋯**, atau Settings: Terpasang, Jelajah, Sumber, dan Aktivitas.
- Daftar plugin tanpa server, dari repo [abdullpg/data](https://github.com/abdullpg/data/tree/main/@lantun). Kamu bisa menambah daftar sendiri.
- Kalau tampilan plugin bikin susah, **Ctrl+Alt+Shift+P** mematikan semuanya.

**Tampilan dan gerak**

- Lirik tersimpan punya tab sendiri di Library, bisa dihapus dan diurungkan.
- Pointer Lantun sekarang bergerak mengikuti gerak, klik, dan diam (kalau kursor Lantun dinyalakan).
- Player dan teater membesar dari posisi pointer; akhir loading menata tampilan dengan rapi.
- Air hujan lebih masuk akal: tetesan bergabung, membesar, lalu jatuh, dan cipratan pas di permukaan bergelombang.

**Lebih ringan**

- Membuka teater dan Settings jauh lebih cepat.
- Kebocoran memori di halaman berkartu sudah ditutup.

**Diperbaiki**

- Daftar preset tidak lagi melompat balik saat digulir.
- Gambar artis yang kosong sekarang dicoba lagi atau diambilkan.
- Tauri dinaikkan ke 2.11.6 untuk menutup celah [GHSA-w28w-mhc8-qvjv](https://github.com/tauri-apps/tauri/security/advisories/GHSA-w28w-mhc8-qvjv).

## 2.2.3 (2026-12-24)

**Hujan di kaca: jalan perumahan**

- Di balik kaca sekarang ada jalan perumahan yang hujan, langit dan lampunya mengikuti jam. Sampul lagu atau foto sendiri tetap bisa dipilih.
- Jalannya hidup: orang berpayung, kucing melompat di pagar, motor lewat, talang mengucur, gerobak mi rebus, dan katak di malam hari.
- Level air Tipis, Setengah, atau Penuh, dengan tombol Kuras. Saat air naik, jalan ikut banjir: listrik padam, warga naik ke atap, dan perahu lewat.
- Efek hujan bisa dimatikan supaya jendelanya bersih.
- Ada beberapa kejutan kecil. Coba klik dua kali.

**Air**

- Tetesan di tepi sekarang jatuh, tidak hilang. Huruf yang berganti dan permukaan yang di-scroll melempar airnya.
- Mouse menahan dan menepis air, dan bisa menggambar di embun. Awan, kilat, dan pelangi pagi atau sore.
- Garis progres bergelombang kalau kena tetesan, juga saat di-pause. Bar air dihapus.

**Diperbaiki**

- Title bar menyatu dengan tampilan player (mode F).
- Slider, sakelar, dan pilihan di setelan memakai komponen aplikasi, bukan bawaan browser.
- Teks lebih terbaca di atas latar yang bergerak.

## 2.2.2 (2026-12-24)

**Hujan di kaca (background baru)**

- Cover bergerak di balik kaca berembun, tetesan membiaskannya. Embun bisa diusap dengan mouse dan tersingkap di kata yang dinyanyikan.
- Hujan mengenai cover, tombol, judul, angka waktu, dan lirik; air mengikuti lekuk tiap huruf. Kata yang dinyanyikan menghentaknya, baris yang bergeser melemparnya.
- Judul lagu baru tertulis di embun, kilat jauh saat lagu meledak, warna kaca mengikuti jam, suara hujan (mati secara bawaan) yang mengecil saat ada vokal.
- Bisa diatur: intensitas, ukuran tetes, kecepatan, resolusi (720p sampai 4K), 30/60 fps, bar air, petir, ikuti jam, resolusi otomatis, dan tampil di semua halaman.

**Background lain**

- Aurora, Orbs, Blobs, Mesh, dan Pulse diganti "Garis suara", "Titik cetak", "Alur piringan", dan "Pola pasir", digambar di resolusi layar dan mengikuti kerasnya tiap lagu. "Cover" memakai gambar ukuran penuh.

**Lirik dan offline**

- Lagu yang di-download menyimpan lirik dari semua sumber, jadi pilihan sumber tetap jalan tanpa internet.
- Mode Otomatis membandingkan jawaban (word-by-word asli, baris tidak hilang, cocok dengan sumber lain, panjang lagu). Urutan sumbermu hanya jadi penentu saat seri.
- Picker lirik menjelaskan sumber yang tampil. Tooltip tanda offline menyebut lirik dan sampulnya.

**Storage (Windows)**

- Cache mesin web dibatasi dan dipangkas saat aplikasi dibuka, cache skrip versi lama dibuang, dan "Hapus cache" ikut mengosongkannya.

**Diperbaiki**

- Ikon play dan pause menumpuk di baris yang sedang diputar, dan cover berkedip saat tampilan player ditutup.

## 2.2.1 (2026-12-23)

Satu putaran perbaikan tampilan dan animasi.

- Latar belakang warna sampul bergerak saat musik diputar; bisa dimatikan di Pengaturan > Tampilan
- Halaman Album dan Playlist punya judul menempel seperti halaman Artist
- Mini-player: tombol langsung kembali ke aplikasi; lirik mengambang lebih gelap saat hover, kontrol tetap terjangkau saat tembus klik
- Kilau vinyl diam saat piringan berputar; toast bisa digeser; sampul yang gagal dimuat punya pengganti
- Rapikan pencarian, Library, halaman Audio, dan panel samping yang diciutkan

## 2.2.0 (2026-12-23)

Offline lebih bisa diandalkan, karaoke tidak lagi membocorkan vokal saat ganti lagu, dan satu putaran perbaikan tampilan.

**Offline**
- Mengganti kualitas audio tidak lagi menghapus simpanan offline
- "Hapus cache" tidak menyentuh simpanan jangka panjang; menghapusnya perlu dua kali klik
- Lagu yang tersimpan otomatis diberi titik di pojok sampulnya
- "Simpan semua untuk offline" di Settings: playlist, sampul, dan lirik diambil sekaligus

**Karaoke**
- Selama instrumental belum siap, vokal diredam (bass dipertahankan), dengan tanda "Vokal diredam"

**Tampilan**
- Latar penuh warna sampul (bisa dimatikan), juga di belakang titlebar saat pemutar dibuka
- Panel Tempo, Nada & Reverb baru: di tengah, dua kolom, penggaris geser, dan chip kecepatan
- Titlebar lebih rapat, sudut tidak terlalu bulat, judul lebih rapat, angka sama lebar
- Saklar gaya iOS: warna mengikuti jari dan bulatannya menjadi kaca saat ditekan
- Pil pilihan tertarik ke tujuan; slider meluncur dan bisa digulir; angka bergulir saat berubah
- Notifikasi bertumpuk dengan animasi masuk dan keluar; yang di-hover tidak hilang
- Hover di menu jadi terang seperti kaca, tombol kedua tidak lagi bergaris putih, tombol tidak lagi terangkat

**Perbaikan**
- Penanda tema tertinggal di posisi lama
- Geseran tertahan setelah jendela kehilangan fokus (misalnya saat screenshot)
- Dialog besar berat saat halaman di belakangnya bergerak
- Animasi ganti tema diputar walau tampilannya sama

**Lain**
- Tautan Discord dan Ko-fi upstream diganti tautan GitHub Lantun; laporan bug masuk ke repo Lantun

## 2.1.1-beta.1 (2026-12-22)

Perbaikan setelah 2.0.0, tarik dan geser di semua pilihan, dan satu putaran gaya iOS/macOS.

**Tombol**
- `F` membuka tampilan pemutar (sama dengan `Ctrl+E`); mode teater hanya `T`

**Perbaikan**
- Sakelar di Settings bersudut kotak, begitu juga pil di popup Listen Together
- Baris chip beranda memunculkan scrollbar
- Menu lagu melompat saat "More" dibuka
- Bar waktu tidak tergambar sama sekali
- Sakelar yang menyala: tombol bulatnya keluar dari jalur (hanya terjadi di aplikasi hasil build)
- Pil tab bisa ditarik melewati batas jalurnya
- Setelah diperkecil, isi jendela berkedip hilang lalu muncul lagi
- Escape tidak menutup menu lagu, menu playlist, dan menu akun
- Dua pil bertumpuk di tab Lirik/Antrean/Komentar
- Area klik yang terlalu kecil: tombol karaoke dan "More" di halaman artis
- Kartu yang disorot terpotong di atas atau di sisinya (baris geser dan grid)
- Panel pemutar dibuka: sampul bergeser dan piringan meloncat setelah animasinya selesai saat lagu dijeda
- Setelah jendela dipulihkan, piringan keluar lagi dari balik sampul
- Dua atau tiga baris lirik yang mulai bersamaan: hanya yang terakhir yang menyala dan beranimasi. Sekarang semuanya menyala, guliran berpusat pada baris pertama, dan lirik di bawah sampul serta jendela melayang menumpuk ketiganya

**Tarik dan geser**
- Semua pilihan berpil (tab atas, menu samping Settings, tab pemutar, Audio, chip beranda, Light/Dark, gaya lirik, preset Tempo dan ruang reverb, tema) bisa diseret. Lebar pil berubah sedikit demi sedikit mengikuti tombol yang dilewati, tertahan seperti karet di ujung, dan memilih saat dilepas
- Baris pil yang lebih panjang dari tempatnya bisa diseret atau digulir dengan roda
- Sakelar bisa digeser, tetap bisa diklik seperti biasa

**Lirik**
- Jeda instrumental: satu nada yang terisi sepanjang jeda, menggantikan titik dan tulisan INSTRUMENTAL
- Lirik melayang kini berwarna seperti lirik di pemutar, dan tema, warna, efek, font, posisi, serta terjemahan langsung mengikuti Settings tanpa dibuka ulang
- Posisi lirik bisa dipilih (Otomatis, Kiri, Tengah, Kanan) di Settings atau menu Aa pada panel lirik; berlaku di semua tampilan lirik, duet tetap dua sisi
- Key Groq yang ditolak sekarang menampilkan alasannya (sebelumnya diam), dan key bisa dihapus

**Gaya iOS/macOS**
- Pil kaca dengan cahaya di tepi atas; warna kaca dan bayangan diturunkan dari tema yang dipakai
- Pindah halaman: halaman lama mundur dan memburam, halaman baru muncul dari depan (tanpa digeser)
- Popup dan menu tumbuh dari pemicunya; di belakang popup, aplikasi mundur sedikit dan memburam (mati bersama sakelar Glass)
- Popup yang berubah tinggi meluncur ke tempat barunya
- Sampul kartu miring mengikuti kursor dengan kilau kaca; tombol di atas sampul jadi bulatan kaca. Berlaku juga di Library, kartu playlist bertumpuk, poster artis, kartu community, hasil teratas pencarian, sampul halaman album/playlist, dan artis teratas di Stats
- Gerak hover kartu lebih pelan, latar kartunya memudar masuk; baris lagu juga memudar
- Tooltip bawaan Windows diganti gelembung kaca
- Notifikasi membal seperti Dynamic Island
- Popup Listen Together ditata ulang: isian berkelompok ala iOS

**Gerak**
- Tiap aksi punya gerak pegas sendiri, kini lebih pelan; tombol mengecil saat ditahan
- Dibuang: cincin yang memancar dari tombol ikon, semua ikon membesar saat disorot, dan ikon yang mengecil dobel saat ditekan
## 2.0.0 (2026-12-22)

Gerak dan sentuhan bergaya iOS, jendela lirik yang lebih hidup, baris lirik yang bisa disimpan, dan riwayat yang tidak hilang saat jaringan putus.

**Fitur baru**
- **Lirik tersimpan:** klik kanan sebuah baris lirik tersinkron untuk menyimpannya (baris bergaris bawah). Lima yang terbaru muncul di `Ctrl+K`; memilihnya memutar lagu dari baris itu. Klik kanan lagi untuk menghapus. Disimpan di perangkat, paling banyak 200
- **Lanjut dari bait:** saat aplikasi dibuka dengan lagu yang terpotong di tengah, muncul tawaran memutarnya dari awal baris lirik itu
- **Geser baris lagu** (dua jari di touchpad atau layar sentuh): ke kanan masuk antrean, ke kiri suka. Geser dengan mouse tidak dipakai
- **Riwayat tertunda:** pemutaran yang gagal dilaporkan ke YouTube Music disimpan dan dicoba lagi tiap menit (lihat `docs/OFFLINE-DOWNLOADS.md`)

**Jendela lirik melayang**
- Cahaya warna sampul di belakang baris yang dinyanyikan
- Tombol sebelumnya, putar/jeda, berikutnya, dan **tembus klik** muncul saat kursor bergerak (disembunyikan bila jendela terlalu pendek). Untuk keluar dari tembus klik, tutup lalu buka lagi jendelanya dari aplikasi
- Tombol tutup tidak lagi tertinggal setelah kursor pergi

**Gerak**
- Sampul "terbang" dari kartu atau baris yang diklik ke pemutar
- Buka-tutup tampilan pemutar: piringan keluar setelah sampul mendarat; judul, tombol, dan kontrol masuk dan keluar bergiliran; sampul ganda saat menutup hilang
- Dialog naik dari bawah seperti sheet, tombol switch memantul
- Seek bar menebal saat disentuh, dengan waktu besar saat digeser
- Tombol dan kartu membal saat ditekan

**Tampilan**
- Kartu tanpa kotak latar saat hover; tepi tipis yang menyala dan bayangan lebih dalam
- Tombol dan slider mendekati gaya iOS
- Menu, popup, dan bar yang menempel memakai kaca buram di Windows (mati bila "Efek kaca" dimatikan)
- Lirik: blur kedalaman memudar halus saat mulai dan selesai digulir, tepi atas-bawah memudar, dan tidak lagi terpotong di kiri-kanan saat diperbesar
- Loader Lantun saat memuat lirik dan saat lagu belum siap diputar

**Bar, tab, saklar, dan Recap**
- Bar waktu dan volume jadi kapsul rata tanpa gagang yang menebal saat disentuh; gelombang tetap ada, di luar tema Material sebagai satu garis bulat tanpa gagang yang merata saat diseret
- Saklar dan slider Pengaturan bergaya iOS di semua tema selain Material
- Pil tab aktif bisa diseret ke tab lain
- Recap: judul dan paragraf dipecah lebih seimbang, dan di jendela pendek isinya mengecil sedikit

**Perbaikan**
- Klik ikon cari atau pengaturan saat sudah terbuka kini menutupnya, tidak membuka ulang
- Cahaya pojok kiri atas tidak lagi padam lalu muncul saat ganti lagu
- Lagu yang gagal dimuat tidak lagi berstatus memuat selamanya
- Popup Tempo/Pitch tidak lagi menabrak bar judul
- Beranda: pesan galat lama tidak tersisa, dan ganti chip cepat tidak lagi menimpa hasil
- Pindah halaman tidak lagi terlihat terpotong atau berantakan: seluruh halaman bergerak sebagai satu, isi yang sudah di layar tidak muncul satu-satu
- Cahaya sudut tidak lagi hilang pada lagu bersampul gelap, tanpa sampul, atau sampul lambat dimuat
- **Pointer Lantun** (Pengaturan > Tampilan, mati secara bawaan): pointer berbentuk kepala lengan piringan hitam
- Posisi pil tab tidak lagi salah saat panel baru dibuka
- Terjemahan lirik muncul perlahan dan mengikuti arah teksnya (kanan ke kiri)

**Beranda, sambutan, dan tema**
- **Biasanya jam segini:** bagian Beranda berisi lagu yang sering diputar pada jam sekarang, dihitung di perangkat dari riwayat dengar (muncul setelah ada minimal tiga lagu yang diputar di dua hari berbeda pada jam itu)
- **Tur fitur** untuk pengguna baru (bisa dilewati, bisa diulang dari Pengaturan) dan dialog **Apa yang baru** setelah pembaruan
- Ganti tema, mode, atau warna aksen melebar dari tombol yang diklik dengan cincin cahaya
- Gaya sorotan **Liner** dihapus; bawaannya sekarang **Sapuan halus**
- Pengaturan yang jarang dipakai dilipat ke **Lanjutan**

**Audio dan navigasi**
- **Tahan untuk bandingkan:** dengar suara tanpa efek selama tombol ditahan
- Hapus dan reset efek bisa **diurungkan**
- Kunjungan pertama ke ekualiser memakai tampilan Sederhana; pilihan tampilan yang sudah disimpan tidak berubah
- Pil tab atas bisa diseret lalu dilepas di halaman tujuan; mengklik tab yang sedang aktif hanya menggulir ke atas, tidak memuat ulang
- Pil tab yang ditekan atau diseret membesar seperti lensa kaca dengan tepi berbias warna (mati bila Kaca dimatikan)

**Detail kecil**
- Gambar yang baru pertama dimuat muncul dari buram ke tajam
- Layar muat membuka dengan logo membesar dan isi aplikasi naik masuk; gerak yang sama saat jendela dipulihkan dari tray
- Angka volume bergulir saat berubah; ikon putar/jeda jendela lirik melayang berputar seperti di pemutar

**Menu lagu, sampul, dan crossfade**
- Menu ⋯ diringkas: aksi cepat (putar berikutnya, antrean, suka, bagikan) di atas, pengatur tidur satu baris, yang jarang dipakai di bawah **Lainnya**
- Piringan keluar dari sampulnya saat musik main dan masuk lagi saat jeda; sampul mengecil sedikit saat jeda
- Tombol sebelumnya menggeser sampul ke arah sebaliknya
- Dengan crossfade aktif, warna latar berganti pelan mengikuti lama crossfade

**Instrumental dan ikon**
- Jeda instrumental punya ikon musik yang berganti (masuk dari kanan atas) dan tulisan **Instrumental** bila jedanya panjang; "lirik tidak ditemukan" punya ikonnya sendiri
- Semua ikon tombol mengecil lalu memantul saat ditekan; maju/mundur, ulang, acak, tutup, perkecil, dan perbesar punya gerak sendiri sesuai aksinya
- Ikon terangkat saat disorot dan memberi petunjuk geraknya (maju, mundur, ulang, tutup); tombol yang hanya ikon memancarkan cincin saat ditekan

**Halaman artis**
- **Kamu dan artis ini:** jumlah putaran, menit, dan tiga lagu yang paling sering kamu dengar, dari riwayat di perangkat ini
- Foto artis bergeser lebih lambat saat digulir; setelah lewat, nama artis dan tombol acak menempel di atas
- Warna dari foto artis mewarnai bagian atas halaman

**Perpindahan**
- Listen Together: pilihan Gabung/Buat bergeser, isinya masuk dari sisinya, kode ruang muncul huruf demi huruf, anggota baru masuk dengan geseran
- Lirik, antrean, dan komentar di panel pemutar berpindah dengan geseran yang lebih terasa
- Halaman utama: isi bergeser dari arah filter yang dipilih
- Urutan komentar jadi segmen geser
- Notifikasi punya garis sisa waktu, bisa diklik untuk ditutup, pesan error tampil lebih lama

**Catatan rilis:** rilis stabil pertama Lantun 2, memuat juga perubahan 2.0.0-beta.1 dan beta.2 di bawah. Lolos `pnpm check` dan `pnpm test`; gerak dan tampilan baru belum diperiksa satu per satu di aplikasi yang berjalan. Installer belum ditandatangani.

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
