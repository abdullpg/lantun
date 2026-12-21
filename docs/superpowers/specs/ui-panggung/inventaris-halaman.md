# Inventaris halaman Lantun (ui/src) untuk desain baru

`R/` = `ui/src/routes/`, `C/` = `ui/src/lib/components/`, `L/` = `ui/src/lib/`.
Status: **ada** = sudah ada di mockup · **perlu tempat** = tidak ada di mockup atau halamannya tidak di-mock (usulan di kolom "Tempat baru") · **butuh keputusan** = desain baru mengubah perilaku.
Lebar konten di jendela 1440px: ±850px (panggung penuh), ±1300px (rel 88px).

## 0. Akses halaman dan cangkang yang hilang bersama sidebar
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Nav Beranda, Pustaka, Statistik, Audio | C/Sidebar.svelte:50-56 | Kapsul atas | ada |
| Nav "Cari" (buka palet; di /search fokus ke field) | C/Sidebar.svelte:239-249 | Field kapsul | butuh keputusan: klik field membuka palet/dropdown atau halaman Cari |
| Daftar playlist/album/artis (urut terakhir diputar, sematan dengan garis pemisah, ikon "di perangkat ini") | C/Sidebar.svelte:63-91, 292-452 | Pustaka: strip "Tersemat" + grid | butuh keputusan: daftar tidak lagi selalu terlihat |
| Indikator "sedang diputar dari" + tombol putar/jeda di sampul | C/Sidebar.svelte:68-85, 389-429 | Kartu Pustaka/Pintasan | perlu tempat |
| Menu ⋯/klik kanan baris (sematkan dll.) | C/Sidebar.svelte:431 | Kartu Pustaka (MediaCard sekarang pakai TrackMenu/PlaylistMenu lewat ItemMenu) | ada |
| Playlist baru (2 tombol) | C/Sidebar.svelte:295-304, 442-451 | Tombol di kepala Pustaka | ada |
| Pil kemajuan impor Spotify (klik membuka dialog/playlist) | C/Sidebar.svelte:116-142, 268-287 | Kapsul, dekat ikon kanan | perlu tempat |
| Pengaturan, menu akun | C/Sidebar.svelte:456-471 | Ikon gear dan avatar kapsul | ada |
| Lebar sidebar: ciutkan, seret, keyboard, klik ganda reset | C/Sidebar.svelte:174-206, 475-491 | Dihapus; diganti tombol ciutkan/buka panggung (» di rel) | butuh keputusan: apakah panggung bisa diubah ukurannya / diciutkan manual di Beranda |
| Logo berputar sekali tiap lagu | C/Sidebar.svelte:215-221 | Logo kapsul | ada |
| Back / forward | C/Titlebar.svelte:160-177 | Kapsul | ada |
| Badge "salinan offline" | C/Titlebar.svelte:180-187 | Kapsul | perlu tempat |
| Badge mode offline | C/PlayerBar.svelte:272 | Panggung dan rel | perlu tempat |
| Menu aplikasi: hubungkan perangkat, Listen Together, segarkan, Discord, scrobbler | C/Titlebar.svelte:219-232, 281-330 | Tombol ⋯ di kapsul | perlu tempat |
| Tombol mode teater dan pemutar mini di titlebar | C/Titlebar.svelte:202-218 | Ikon bawah panggung | ada |
| Muat ulang (F5) | L/shortcuts.ts:96-99 | Menu ⋯ kapsul | perlu tempat |

## 1. Beranda (`/`)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Sapaan + nama depan | C/HomeHero.svelte:16-27, 112 | "Selamat malam, …" | ada |
| Sampul lagu aktif (buka tampilan pemutar) | C/HomeHero.svelte:97 | Panggung | ada |
| Tombol Putar/Jeda; tanpa lagu memutar pintasan/terakhir/pustaka + judulnya | C/HomeHero.svelte:35-55, 122, 143-147 | Panggung, termasuk keadaan kosong | butuh keputusan: isi panggung saat belum ada lagu |
| Tombol Riwayat | C/HomeHero.svelte:135 | Tab Pustaka › Riwayat | butuh keputusan: tombol Beranda dihapus atau diarahkan ke tab |
| Latar buram dari sampul (bisa dimatikan) | C/HomeHero.svelte:68 | Cahaya latar panggung | butuh keputusan: setelan "latar sampul" mengatur apa |
| Chip suasana (Semua + chip YouTube; klik ulang = batal), skeleton | R/+page.svelte:415-438 | Baris chip | ada |
| Tombol "Ubah Beranda" (satu-satunya pintu; berlabel bila chip mati) | R/+page.svelte:404-414 | Ikon di ujung baris chip | perlu tempat |
| Baris chip sticky | R/+page.svelte:388-397 | idem | perlu tempat |
| Pintasan: ubin (sampul, judul, subjudul), klik buka | C/Shortcuts.svelte:154-236 | Bento "Pintasan" | ada |
| Pintasan: sampai 18 ubin | L/personal.ts:12 | Mockup hanya 5 (1 besar + 4) | butuh keputusan: batas/tata letak bento untuk 0-18 ubin |
| Pintasan: tombol Tambah + ShortcutPicker (cari pustaka) | C/Shortcuts.svelte:101-112, 267; C/ShortcutPicker.svelte:51-66 | Tautan di judul "Pintasan" | perlu tempat |
| Pintasan: play di sampul (+spinner), ⋯, hapus | C/Shortcuts.svelte:213-247 | Hover ubin | perlu tempat |
| Pintasan: seret untuk urut dan jatuhkan kartu dari rak (penanda sisip, "tambah di akhir") | C/Shortcuts.svelte:75-90, 116-126, 251-258 | Bento | butuh keputusan: seret-urut pada ubin beda ukuran |
| Pintasan kosong: kotak "tambah pintasan" (juga target jatuh) | C/Shortcuts.svelte:130-152 | Bento kosong | perlu tempat |
| "Lanjutkan lagi" (recents, ≤9, baris 3 kolom, play, ⋯, seret) | R/+page.svelte:67-75, 478; C/RecentRail.svelte:49-140 | Bagian setelah Pintasan | perlu tempat |
| Artis akrab: 6 poster, klik buka | C/FamiliarArtists.svelte:166-206 | "Artis yang akrab" | ada |
| Artis akrab: jumlah putar, tombol langganan, ⋯ | C/FamiliarArtists.svelte:202-219 | Teks di bawah nama + hover | perlu tempat |
| Favorit terlupa (rak YouTube, ≤15 baris lagu, hati, ⋯, "Lihat semua", skeleton saat dicari) | R/+page.svelte:460-499; C/ForgottenFavourites.svelte:30-46 | "Lama tidak kamu putar" | butuh keputusan: mockup kartu sampul; asli baris lagu dan tidak selalu dikirim YouTube |
| Rak feed YouTube (judul, Lihat semua → /list, panah, mode lagu/artis/playlist/campur) | R/+page.svelte:466-474; C/Shelf.svelte:199-319 | Di bawah bagian lokal | perlu tempat (mockup tidak menampilkan feed sama sekali) |
| Rak lagu: "Putar semua", klik baris putar satu lagu | C/Shelf.svelte:104-114, 210-218, 232-253 | idem | perlu tempat |
| Kartu komunitas (mosaik, 3 lagu, putar, tambah ke playlist, ⋯) | C/CommunityCard.svelte:115-243 | idem | perlu tempat |
| Sedang Live (rak siaran) | R/+page.svelte:481; C/LiveNow.svelte:20-29 | idem | perlu tempat |
| Urutan/sembunyi bagian, ukuran kartu dari setelan | R/+page.svelte:126-154, 471 | Bagian baru harus tunduk pada urutan ini | butuh keputusan: mockup urutan tetap |
| Muat halaman berikut (sentinel), loader, coba lagi | R/+page.svelte:532-548 | Ujung feed | perlu tempat |
| Loading: 3 rak skeleton | R/+page.svelte:442-453, 512-513 | idem | perlu tempat |
| Error/offline: ErrorState (coba lagi otomatis, Buka Pustaka) | R/+page.svelte:514-515; C/ErrorState.svelte:24-66 | idem | perlu tempat |
| Kosong: feed kosong (coba lagi) / belum masuk (Masuk Google) | R/+page.svelte:516-531 | idem | perlu tempat |
| Semua bagian disembunyikan | R/+page.svelte:501-511 | idem | perlu tempat |
| Tombol kembali ke atas | R/+page.svelte:556-569 | Kanan bawah konten | perlu tempat |
| Popup Recap (Des/Jan) | R/+page.svelte:554; C/RecapPopup.svelte:47-82 | Kanan bawah konten | perlu tempat |

## 2. Cari (`/search`) dan palet Ctrl+K
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Judul halaman | R/search/+page.svelte:475-483 | "Cari" | ada |
| Field + saran (lagu/artis/album, kueri, "semua hasil", panah/Enter/Esc, klik kanan baris) | R/search/+page.svelte:492-512; C/SearchSuggest.svelte:110-129, 165-289 | Field kapsul + dropdown | butuh keputusan: SearchSuggest dan CommandPalette dilebur jadi satu |
| Tombol bersihkan (X) | R/search/+page.svelte:513-526 | Field kapsul | perlu tempat |
| Riwayat cari: chip, hapus satu, hapus semua | R/search/+page.svelte:667-701 | "Pencarian terakhir" | ada |
| Tile "Untukmu" dan "Suasana & momen" → /list | R/search/+page.svelte:712-733 | Grid tile | ada |
| Tile "Genre" (bagian ke-3) | R/search/+page.svelte:297-299, 726-728 | Di bawah Suasana | perlu tempat |
| Rak tangga lagu (charts) | R/search/+page.svelte:279-292, 734-736 | Di bawah Genre | perlu tempat |
| Loading tile; kosong total (prompt cari) | R/search/+page.svelte:702-710, 737-739 | idem | perlu tempat |
| Chip filter hasil: Semua, Lagu, Video, Album, Artis, Playlist (URL ?cat) | R/search/+page.svelte:528-543 | Tab di atas hasil (halaman hasil tidak di-mock) | perlu tempat |
| Mode pilih di tab Lagu/Video + bar seleksi | R/search/+page.svelte:364-375, 544-548 | Samping tab | perlu tempat |
| Hasil teratas (sampul besar, putar/radio, ⋯, 3 lagu terkait) | R/search/+page.svelte:603-608; C/TopResult.svelte:60-154 | Kolom kiri (850px: susun vertikal) | perlu tempat |
| Lagu (5 baris + Lihat semua), jumlah putar, suka, ⋯, tambah | R/search/+page.svelte:416-431, 609-615 | Kolom kanan | perlu tempat |
| Rak Album/Artis/Playlist, daftar Video | R/search/+page.svelte:618-637 | Di bawah | perlu tempat |
| Cocok di lirik (baris lirik + terjemahan, putar dari waktu itu) | R/search/+page.svelte:433-452, 574-576, 638-640 | Bagian hasil | perlu tempat |
| Tab kartu Album/Artis/Playlist: grid, skeleton, error, kosong | R/search/+page.svelte:647-664 | idem | perlu tempat |
| Offline: hasil dari perangkat + lirik; error offline | R/search/+page.svelte:129-145, 561-571 | idem | perlu tempat |
| Loading hasil (skeleton); tidak ada hasil | R/search/+page.svelte:572-594 | idem | perlu tempat |
| Field sticky; kembali memulihkan kueri+tab; `?browse` | R/search/+page.svelte:208-227, 405-413, 486 | Kapsul selalu terlihat; aturan pulih tetap | butuh keputusan: kapan field kapsul diisi kueri terakhir |
| Palet: kosong = 6 riwayat, Jelajah, hapus riwayat | C/CommandPalette.svelte:146-182 | Dropdown kapsul saat kosong | perlu tempat |
| Palet: hasil, klik kanan menu, "semua hasil", loading, kosong, Esc | C/CommandPalette.svelte:183-280 | Palet mockup | ada |

## 3. Pustaka (`/library`)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Judul | R/library/+page.svelte:162 | Kepala | ada |
| Impor Spotify (+badge eksperimental) | R/library/+page.svelte:207-216 | "Impor" | ada |
| Playlist baru | R/library/+page.svelte:218-220 | "Daftar putar baru" | ada |
| Sinkronkan simpanan lokal ke akun (badge jumlah, tooltip, loading) | R/library/+page.svelte:166-206 | Kiri "Impor" | perlu tempat |
| Tab Semua, Playlist, Album, Artis, Lagu, Unggahan, Lokal, Unduhan | R/library/+page.svelte:227-252 | Segmen tab | ada |
| Tab Riwayat (baru) | R/history/+page.svelte | Tab ke-9 | butuh keputusan: rute /history jadi redirect `?tab=history`? (lihat Jebakan) |
| Tab terakhir diingat; `?tab=` | R/library/+page.svelte:1-5, 54-59 | idem | perlu tempat |
| Grid kartu (klik, putar, ⋯, seret), reveal bertahap | R/library/+page.svelte:127-137, 346-375 | Grid | ada |
| Sub-tab Artis: Artis / Langganan | R/library/+page.svelte:376-403 | Segmen kedua di bawah tab | perlu tempat |
| Sub-tab Unggahan: Semua / Lagu / Album (+grid album, skeleton, error, "lihat semua") | R/library/+page.svelte:268-323 | Segmen kedua | perlu tempat |
| Strip "Tersemat" (sematan) | L/personal.ts `pins`; C/PlaylistMenu.svelte:262-270 (PinIcon) | Strip atas | butuh keputusan: sematan sekarang hanya urutan sidebar via menu; mockup menambah seret-untuk-sematkan |
| Kosong: per tab; ajakan impor; belum masuk | R/library/+page.svelte:138-157, 261-271, 351-364 | idem | perlu tempat |
| Loading skeleton; error (hanya bila tak ada cache) | R/library/+page.svelte:336-345 | idem | perlu tempat |

### 3a. Lagu / Unggahan / Unduhan (LibrarySongs)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Pita kepala: mosaik, judul, jumlah | C/LibrarySongs.svelte:299-336 | Di bawah tab | perlu tempat |
| Acak semua / Putar semua | C/LibrarySongs.svelte:338-348 | idem | perlu tempat |
| Filter "hanya offline" | C/LibrarySongs.svelte:352-364 | idem | perlu tempat |
| Kotak cari (memuat semua halaman saat fokus) | C/LibrarySongs.svelte:365-369 | Samping dropdown urut | perlu tempat |
| Baris lagu: putar, tambah, ⋯, hapus dari pustaka/unduhan | C/LibrarySongs.svelte:378-392 | Tabel gaya Detail | perlu tempat |
| Unduhan berjalan/gagal: progres, batal, hapus, ringkasan | R/library/+page.svelte:330; C/DownloadsList.svelte:73-145 | Atas tab Unduhan | perlu tempat |
| Loading, error, kosong (filter/offline/tab), halaman berikut + coba lagi | C/LibrarySongs.svelte:289-295, 394-438 | idem | perlu tempat |

### 3b. Lokal (LocalMusic)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Kotak folder: daftar, tambah, pindai ulang, hapus | C/LocalMusic.svelte:108-152 | Kartu di atas tab Lokal | perlu tempat |
| Putar semua / Acak | C/LocalMusic.svelte:165-183 | idem | perlu tempat |
| Sub-tab Album/Artis/Lagu berjumlah + cari lokal | C/LocalMusic.svelte:185-192 | Segmen kedua | perlu tempat |
| Grid dan daftar lagu (100 per halaman) | C/LocalMusic.svelte:198-237 | idem | perlu tempat |
| Error, memindai, tak cocok, tak ada folder, tak ada yang bisa diputar | C/LocalMusic.svelte:150, 154-161, 193-195, 239-240 | idem | perlu tempat |

### 3c. Riwayat (`/history` → tab)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Pita kepala: tumpukan sampul, subjudul/jumlah cocok | R/history/+page.svelte:124-167 | Isi tab (tanpa h1) | butuh keputusan: pertahankan pita atau tidak |
| Acak semua / Putar semua | R/history/+page.svelte:168-180 | idem | perlu tempat |
| Cari di riwayat | R/history/+page.svelte:182-184 | idem | perlu tempat |
| Kelompok per hari, judul sticky + jumlah | R/history/+page.svelte:193-201 | idem, offset di bawah tab | perlu tempat |
| Baris lagu (putar antrean seluruh riwayat, ⋯, suka), 80 per langkah | R/history/+page.svelte:203-214 | idem | perlu tempat |
| Loading, error, kosong, belum masuk, tak cocok | R/history/+page.svelte:115-121, 215-222 | idem | perlu tempat |

## 4. Album (`/album/[id]`) (mockup Detail = playlist)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Hero: sampul, latar buram, tipe, judul | R/album/[id]/+page.svelte:245-293 | Hero Detail (+ piringan) | ada |
| Tanda eksplisit, artis (avatar + tautan), info kedua | R/album/[id]/+page.svelte:294-321 | Baris meta | perlu tempat |
| Deskripsi Selengkapnya/Ringkas | R/album/[id]/+page.svelte:325-342 | Bawah meta | perlu tempat |
| Putar | R/album/[id]/+page.svelte:345-351 | Putar | ada |
| Acak (menu Acak / Dinamis, status aktif) | R/album/[id]/+page.svelte:354-367; C/ShuffleMenu.svelte:91-132 | Acak + chevron | ada |
| Simpan / Di pustaka | R/album/[id]/+page.svelte:370-387 | Slot tombol | perlu tempat |
| Mode pilih | R/album/[id]/+page.svelte:388-391 | Samping ⋯ | perlu tempat |
| ⋯: putar berikutnya, antre, radio, simpan ke playlist, tambah pintasan, bagikan | R/album/[id]/+page.svelte:392-487 | ⋯ (+ Bagikan jadi tombol) | ada |
| Cari di album | R/album/[id]/+page.svelte:262-264 | "Cari di daftar ini" | ada |
| Header kolom sticky + pemilih kolom | R/album/[id]/+page.svelte:498; C/TrackColumns.svelte:90-161 | Header tabel; chevron kolom | perlu tempat (chevron) |
| Baris nomor tanpa sampul, ⋯, suka/tidak suka | R/album/[id]/+page.svelte:499-511 | Tabel | ada |
| Rak versi lain / terkait | R/album/[id]/+page.svelte:524-536 | Bawah daftar | perlu tempat |
| Loading, error, album kosong/tak cocok | R/album/[id]/+page.svelte:239-242, 513-518 | idem | perlu tempat |
| Album lokal (tanpa simpan/bagikan/radio; file terhapus → Pustaka lokal) | R/album/[id]/+page.svelte:81-83, 126-138 | idem | perlu tempat |

## 5. Playlist (`/playlist/[id]`)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Hero: sampul (ikon untuk On Repeat), judul, subjudul | R/playlist/[id]/+page.svelte:1245-1309 | Hero Detail | ada |
| Latar hero sampul penuh/buram (setelan) | R/playlist/[id]/+page.svelte:291-297, 1247-1263 | Latar halus | butuh keputusan: mockup tanpa latar; setelan "buramkan header" jadi mati |
| Badge perangkat ini, Kolaboratif, "Perbarui dari Spotify" | R/playlist/[id]/+page.svelte:1276-1304 | Baris meta | perlu tempat |
| Deskripsi Selengkapnya | R/playlist/[id]/+page.svelte:1310-1325 | Bawah meta | perlu tempat |
| Putar (status "mengurutkan") | R/playlist/[id]/+page.svelte:1328-1335 | Putar | ada |
| Acak / Dinamis (menyala saat aktif) | R/playlist/[id]/+page.svelte:1339-1353 | Acak | ada |
| Unduh (kini hanya di ⋯ kartu, bukan di halaman ini) | C/PlaylistMenu.svelte:293-304 | "Unduh" | butuh keputusan: tombol baru di hero (fungsi ada, perlu status offline) |
| ⋯: berikutnya, antre, radio, salin ke playlist, pintasan, bagikan | R/playlist/[id]/+page.svelte:1570-1623 | ⋯ + "Bagikan" | ada |
| ⋯: simpan/hapus dari pustaka, auto-update Spotify, edit, hapus playlist | R/playlist/[id]/+page.svelte:1624-1673 | ⋯ | ada |
| Mode pilih | R/playlist/[id]/+page.svelte:1363-1366 | Samping ⋯ | perlu tempat |
| Urutkan (Default, judul, …, paling sering) | R/playlist/[id]/+page.svelte:1372-1381, 1532-1558 | "Urutan sendiri" | ada |
| Arah urut; lompat ke akhir | R/playlist/[id]/+page.svelte:1382-1405 | Samping dropdown | perlu tempat |
| Cari di playlist (debounce, memuat semua) | R/playlist/[id]/+page.svelte:1409-1415 | "Cari di daftar ini" | ada |
| Header kolom sticky + pemilih (album, tanggal, oleh, putaran, putaranmu, durasi) | R/playlist/[id]/+page.svelte:1429; C/TrackColumns.svelte:90-161 | Tabel | perlu tempat (kolom selain Album/Durasi + pemilih) |
| Baris: putar, suka, tidak suka, ⋯, tambah, hapus dari playlist | R/playlist/[id]/+page.svelte:1455-1467 | Tabel | butuh keputusan: mockup hanya hati; tidak suka, tambah, dan ⋯ harus tetap (hover) |
| Seret untuk urut ulang + garis sisip | R/playlist/[id]/+page.svelte:128-197, 1437-1454 | Tabel | perlu tempat (tak digambar) |
| Bar seleksi (+hapus massal) | R/playlist/[id]/+page.svelte:1417-1421 | Bawah tengah konten | perlu tempat |
| Rak saran (inline + dok pojok; tambah, segarkan, sembunyikan) | R/playlist/[id]/+page.svelte:1513-1523; C/PlaylistSuggestions.svelte:191-387 | Akhir daftar + dok kanan bawah konten | perlu tempat |
| Pil "Sedang diputar" lompat ke baris | R/playlist/[id]/+page.svelte:1525-1528 | Bawah konten | perlu tempat (tetap perlu walau ada rel) |
| Kosong / tak cocok / kosong+milik sendiri (tombol Cari) | R/playlist/[id]/+page.svelte:1472-1491 | idem | perlu tempat |
| Loading, error, halaman berikut + coba lagi | R/playlist/[id]/+page.svelte:1231-1234, 1492-1506 | idem | perlu tempat |
| Dialog Edit playlist: sampul (ganti/hapus), nama, deskripsi, publik, kolaborasi, tautan undangan | C/EditPlaylistDialog.svelte:219-354 | Dialog kaca tebal | perlu tempat |
| Dialog konfirmasi hapus | R/playlist/[id]/+page.svelte:1691-1717 | Dialog | perlu tempat |

## 6. Artis (`/artist/[id]`)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Hero banner + nama | R/artist/[id]/+page.svelte:189-197 | Hero | ada |
| Pelanggan | R/artist/[id]/+page.svelte:198-204 | "248 rb pelanggan" | ada |
| Pendengar bulanan | R/artist/[id]/+page.svelte:202 | Baris meta | perlu tempat |
| Deskripsi Selengkapnya | R/artist/[id]/+page.svelte:205-215 | Hero | perlu tempat |
| Acak (seluruh lagu teratas) | R/artist/[id]/+page.svelte:125-148, 217-223 | Mockup "Putar" | butuh keputusan: tidak ada "Putar" di artis; ganti Acak atau tambah perilaku baru |
| Radio | R/artist/[id]/+page.svelte:226-231 | Radio | ada |
| Langganan (masuk) / Simpan ke pustaka (belum masuk) | R/artist/[id]/+page.svelte:234-263 | "Ikuti" | butuh keputusan: label dan status harus bedakan keduanya |
| ⋯: pintasan, bagikan, blokir artis | R/artist/[id]/+page.svelte:264-270, 325-370 | ⋯ | ada |
| Lagu teratas 5 baris | R/artist/[id]/+page.svelte:276, 299-307 | Kolom kiri | ada |
| "Lihat semua" lagu teratas, jumlah putar, suka, ⋯ baris | R/artist/[id]/+page.svelte:280-294, 300-306 | Judul + hover | perlu tempat |
| Rak YouTube (Album, Single, Video, Playlist, Mirip) + Lihat semua | R/artist/[id]/+page.svelte:311-317 | Mockup: Album + "Penggemar juga suka" | butuh keputusan: rak dinamis, grid 2 kolom tetap tak menampung semua |
| "Muncul di" | R/artist/[id]/+page.svelte:319-321 | Rak terakhir | perlu tempat |
| Loading, error | R/artist/[id]/+page.svelte:183-186 | idem | perlu tempat |

## 7. List (`/list`, tujuan "Lihat semua" dan tile suasana)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Judul dari query | R/list/+page.svelte:22, 57 | Kepala | perlu tempat (tidak di-mock) |
| Grid kartu bertahap | R/list/+page.svelte:67-73 | Grid gaya Pustaka | perlu tempat |
| Loading, error, kosong | R/list/+page.svelte:58-75 | idem | perlu tempat |
| Panggung penuh atau rel | (baru) | Usul: rel | butuh keputusan |

## 8. Statistik (`/stats`)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Rentang 7h/30h/12bln/Selamanya (sticky, muncul bila ada data) | R/stats/+page.svelte:275-299 | Segmen kanan atas | ada |
| Total waktu + ringkasan | R/stats/+page.svelte:346-356 | Angka besar | ada |
| Selisih vs periode sebelumnya | R/stats/+page.svelte:357-376 | Bawah angka | perlu tempat |
| Putaran, Lagu, Artis, Streak | R/stats/+page.svelte:379-396 | Deret angka | ada |
| Lagu baru; streak terbaik | R/stats/+page.svelte:381-395 | Sub-teks angka | perlu tempat |
| Banner Recap (hanya Des/Jan dan ada data) | R/stats/+page.svelte:134-144, 302-342 | "Buka Recap 2026" | butuh keputusan: tombol hanya bila `showRecap` |
| Grafik aktivitas | R/stats/+page.svelte:424-447; C/ListeningChart.svelte | "Aktivitas harian" (bulanan untuk 12bln/selamanya) | ada |
| Rata-rata/hari atau bulan, hari/bulan tersibuk, "kosong di rentang ini" | R/stats/+page.svelte:426-446 | Kepala kartu grafik | perlu tempat |
| Artis teratas (besar + daftar, klik) | R/stats/+page.svelte:451-514 | Kartu baru | perlu tempat |
| Lagu teratas (putar, tambah, ⋯) | R/stats/+page.svelte:515-527 | "Paling diputar" | ada (tambah hover ⋯) |
| Album teratas | R/stats/+page.svelte:530-547 | Kartu baru | perlu tempat |
| Kapan mendengar: dayparts + grafik jam | R/stats/+page.svelte:549-569 | "Jam dengarmu" (radial) | ada |
| Hari & jam tersibuk | R/stats/+page.svelte:554-565 | Kartu jam | perlu tempat |
| Keterangan "di perangkat ini/tertaut" + Hapus riwayat (dialog) | R/stats/+page.svelte:572-604 | Kaki halaman | perlu tempat |
| Loading, error, kosong total | R/stats/+page.svelte:398-421 | idem | perlu tempat |

### 8a. Recap (overlay)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Sebelumnya/berikut, titik progres, panah/PageUp/Down/Esc | C/Recap.svelte:120-130, 320-356 | Tetap overlay | perlu tempat (tidak di-mock) |
| Volume/matikan soundtrack, tutup | C/Recap.svelte:357-393 | idem | perlu tempat |
| Mulai, tebak lagu, simpan/salin kartu, buat playlist, putar top, ulang | C/recap/SlideIntro.svelte:52; SlideGuess.svelte:38,68; SlideOutro.svelte:62-97 | idem | perlu tempat |
| Loading, error, kosong | C/Recap.svelte:300-311 | idem | perlu tempat |
| Posisi `top-9` di bawah titlebar | C/Recap.svelte:291 | Ikuti tinggi kapsul | perlu tempat |

## 9. Review lirik (`/review`, dari Pengaturan › akun Limusic)
Tidak di-mock. Usul: rel 88px (butuh ≥860px untuk mode lebar, R/review/+page.svelte:456).
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Masuk halaman | C/LimusicAccountSettings.svelte:195 | idem | perlu tempat |
| Kembali, jumlah menunggu, tombol Tim (admin) | R/review/+page.svelte:563-582 | Kepala | perlu tempat |
| Antrean (sampul, jenis, penulis, umur, "sedang ditinjau"), muat lagi | R/review/+page.svelte:619-672 | Kolom kiri | perlu tempat |
| Info lagu, rekam jejak, catatan; tab Baris/Pemutar/Perubahan/Saat ini; romanisasi | R/review/+page.svelte:675-741 | Kanan | perlu tempat |
| Baris lirik klik = seek, auto-ikut; diff | R/review/+page.svelte:515-560, 743-807 | Kanan | perlu tempat |
| Bar keputusan: setujui, tolak (preset+alasan), perbaiki, take down/biarkan; tombol A/R/E/↑↓ | R/review/+page.svelte:378-392, 810-890 | Bar bawah tetap | perlu tempat |
| Tidak berhak, loading, error, kosong, pemberitahuan, sudah diambil orang | R/review/+page.svelte:585-618, 722-729, 744-749 | idem | perlu tempat |
| Player bar sebagai satu-satunya transport | R/review/+page.svelte:28 | Kontrol di rel/panggung | butuh keputusan: rel tak punya seek bar |

## 10. Tim lirik (`/team`)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Kembali, judul | R/team/+page.svelte:216-224 | Kepala (rel) | perlu tempat |
| Cari anggota | R/team/+page.svelte:235-245 | idem | perlu tempat |
| Daftar staf/kontributor, statistik, pilih peran, jadikan reviewer | R/team/+page.svelte:153-213, 259-282 | idem | perlu tempat |
| ⋯: buka profil, blokir/buka blokir + dialog | R/team/+page.svelte:120-151, 289-309 | idem | perlu tempat |
| Tidak berhak, loading, error, kosong | R/team/+page.svelte:226-232, 247-257, 276-281 | idem | perlu tempat |

## 11. Editor lirik (`/lyrics-editor`)
Tidak di-mock. Usul: rel (mode lebar ≥860px, R/lyrics-editor/+page.svelte:1064-1065). Masuk: C/LyricsSourcePicker.svelte:237, C/SettingsDialog.svelte:1417, C/LyricsDraftsDialog.svelte:154, review.
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Kepala: kembali, lagu, pratinjau/edit, kirim/setujui, ⋯ buang draf | R/lyrics-editor/+page.svelte:1135-1199 | Kepala | perlu tempat |
| Langkah 1-3 + segmen progres | R/lyrics-editor/+page.svelte:1200-1233 | idem | perlu tempat |
| Catatan reviewer (preset) / penolakan (buka versi ditolak) | R/lyrics-editor/+page.svelte:1236-1285 | idem | perlu tempat |
| Mulai: pakai lirik, sumber lain, tempel, unggah file, tandai instrumental | R/lyrics-editor/+page.svelte:1304-1456 | idem | perlu tempat |
| Pratinjau | R/lyrics-editor/+page.svelte:1457-1464 | idem | perlu tempat |
| Toolbar baris: atas/bawah, edit teks, penyanyi+nama, vokal latar, gabung/tambah/jeda/pecah/hapus | R/lyrics-editor/+page.svelte:1541-1644 | idem | perlu tempat |
| Timeline, Tap (F/J), Ulangi, suara utama/latar, baris berikut, peta lagu | R/lyrics-editor/+page.svelte:1704-1828; C/LyricTimeline.svelte | idem | perlu tempat |
| Tempo, loop, romanisasi, offset tap | R/lyrics-editor/+page.svelte:1830-1868 | idem | perlu tempat |
| Lembar baris samping (+belum selesai berikutnya) | R/lyrics-editor/+page.svelte:1874-1923 | Kanan / bawah | perlu tempat |
| Pintasan tombol (↑↓ R L B V E 0-9) | R/lyrics-editor/+page.svelte:965-993 | tetap; panggung tak boleh merebut ↑↓/Spasi | perlu tempat |
| Kosong (tak ada lagu), loading, gagal simpan, diblokir room/remote, lagu lain, terlalu panjang/banyak, draf dipulihkan, selesai | R/lyrics-editor/+page.svelte:1287-1303, 1468-1537 | idem | perlu tempat |
| Dialog kirim (hasil, basi, coba lagi) dan buang draf | R/lyrics-editor/+page.svelte:1929-2047 | Dialog | perlu tempat |

## 12. Audio (`/audio`)
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| Rantai efek: pilih, hidup/mati | R/audio/+page.svelte:569-578; C/audio/ModuleList.svelte:128-139 | "Rantai efek" | ada |
| Rantai: urut (tombol + seret), hapus efek, batas modul | C/audio/ModuleList.svelte:78-96, 147-168 | Hover baris | perlu tempat |
| Tambah efek / profil headphone | C/audio/ModuleList.svelte:192-205 | "Tambah efek" | ada |
| "Loud" (kenyaringan otomatis) | R/audio/+page.svelte:580-594 | Bawah rantai | perlu tempat |
| Spektrum + setelan visualizer + sembunyikan | R/audio/+page.svelte:526-528; C/audio/Visualizer.svelte:207-320 | Atas halaman | perlu tempat |
| Menu tampilan (spektrum/meter/level/grafik, laju animasi) | R/audio/+page.svelte:534-566 | Ikon di "Rantai efek" | perlu tempat |
| Meter input/output, LUFS, klip (klik reset) | R/audio/+page.svelte:598-602; C/audio/Meters.svelte:194-220 | Kartu bawah "L/R, LUFS" | butuh keputusan: mockup meringkas; detail level/reset klip |
| Saklar efek + badge "dilewati" di judul | R/audio/+page.svelte:608-614 | Judul | perlu tempat |
| Grafik EQ (tambah/geser node, keyboard) | R/audio/+page.svelte:749; C/audio/EqGraph.svelte:251-279 | Kartu kurva | ada |
| Slider band (+tambah/hapus, tipe, mute/solo, Q) | R/audio/+page.svelte:747; C/audio/EqBands.svelte:148-268 | Kartu slider | ada (detail band perlu tempat) |
| Tampilan Sederhana / Slider / Kurva (tersimpan) | R/audio/+page.svelte:88-106, 638-644 | "Sederhana / Lengkap" | butuh keputusan: 3 tampilan jadi 2 |
| Sederhana: chip preset + putaran nada | R/audio/+page.svelte:726-745 | Mode Sederhana | perlu tempat |
| Parametrik/Grafis, jumlah band | R/audio/+page.svelte:617-636 | Toolbar | perlu tempat |
| Pilih preset, Simpan sebagai | R/audio/+page.svelte:655-670 | "Bass Boost", "Simpan sebagai" | ada |
| Atur ulang | R/audio/+page.svelte:684, 708-711 | "Atur ulang" | ada |
| ⋯: ratakan, hitung frekuensi, urutkan, impor/ekspor APO, impor/ekspor/ganti nama/duplikat/hapus preset | R/audio/+page.svelte:672-706 | ⋯ toolbar | perlu tempat |
| Putaran Input, Output, Bass, Treble | R/audio/+page.svelte:719-725; C/audio/Meters.svelte (`gain`) | Kartu knob | ada |
| Putaran Balance | R/audio/+page.svelte:720 | Kartu knob | perlu tempat |
| Halaman efek non-EQ (petunjuk, grafik, kotak parameter), preset ruangan | R/audio/+page.svelte:752-797 | Area kanan | perlu tempat |
| Multiband / multiclipper (band, solo/mute/bypass, pecah/gabung) | R/audio/+page.svelte:472-502, 772-788; C/audio/Multiband.svelte:36-83 | Area kanan | perlu tempat |
| AutoEQ headphone (cari, terapkan, simpan) | R/audio/+page.svelte:649-653, 808; C/audio/HeadphoneDialog.svelte:66-112 | Tombol toolbar + dialog | perlu tempat |
| Dialog nama preset / hapus preset | R/audio/+page.svelte:810-831 | Dialog | perlu tempat |
| Loading, error, tanpa modul | R/audio/+page.svelte:519-522, 604-605 | idem | perlu tempat |

## 13. Komponen bersama dan dialog
| Bagian/kontrol | Sekarang (file:line) | Tempat baru | Status |
|---|---|---|---|
| MediaCard: buka, putar hover, ⋯/klik kanan, seret, badge Live/eksplisit, On Repeat | C/MediaCard.svelte:61-178 | Kartu | ada (hover tak digambar) |
| PortraitCard / StackCard | C/PortraitCard.svelte:33-75; C/StackCard.svelte:52-125 | Rak Beranda/Cari | perlu tempat |
| TrackRow: putar/jeda, antre untuk tamu, nomor/spinner, badge unduhan, suka/tidak suka, "ada di playlist", eksplisit, "ditambah oleh", disarankan, mode pilih | C/TrackRow.svelte:118-231, 275-590 | Semua daftar | perlu tempat (badge dan status tak digambar) |
| Menu lagu: berikutnya, antre, unduh/hapus, radio, suka, tidak suka, pustaka, artis, blokir, album, pintasan, bagikan, edit scrobble, tempo, simpan, hapus | C/TrackMenu.svelte:268-480 | Mockup Menu | butuh keputusan: mockup Menu (pemutar) tak memuat antre, suka, blokir, pintasan, scrobble; menu baris harus lengkap |
| Menu kartu: putar, acak, sematkan, berikutnya, antre, unduh, radio, simpan ke playlist, pintasan, bagikan, pustaka, blokir | C/PlaylistMenu.svelte:234-397 | Menu kaca tebal | perlu tempat |
| Bar seleksi: berikutnya, antre, tambah, hapus (konfirmasi), ulangi, pilih semua, kosongkan, keluar | C/TrackSelectionBar.svelte:99-193 | Bawah tengah **konten** | perlu tempat |
| Filter daftar | C/TrackFilter.svelte:36-62 | Pil cari | ada |
| Rak: panah, fade, judul klik = Lihat semua | C/Shelf.svelte:284-317; C/SectionHeading.svelte:29-40 | Semua rak | perlu tempat |
| Popover "ada di playlist" | C/SavedInPlaylists.svelte:67-152 | idem | perlu tempat |
| HomeLayoutDialog: ukuran kartu, chip, latar, urut (seret/panah), tampil, matikan semua, reset, selesai | C/HomeLayoutDialog.svelte:160-364 | Panel samping kanan | perlu tempat (mockup Atur hanya pengaturan) |
| NewPlaylistDialog: nama, akun/perangkat | C/NewPlaylistDialog.svelte:86-145 | Dialog | perlu tempat |
| AddToPlaylist: baru, cari, pilih banyak, langkah duplikat | C/AddToPlaylist.svelte:141-354 | Dialog | perlu tempat |
| ImportDialog: tautan/file/seret, pilih daftar, proses, tinjau (tervirtualisasi), buat, selesai, gagal | C/ImportDialog.svelte:292-650 | Dialog | perlu tempat |
| Toast, banner update, pemulihan | R/+layout.svelte:471-581 | Di atas konten | perlu tempat |

## Mockup mengada-ada
- **Palet "Perintah"**: CommandPalette hanya pencarian (C/CommandPalette.svelte). Tombol "E = Ubah EQ" dan "T = timer tidur" salah: `f`/`t` = mode teater, `Ctrl+E` = tampilan pemutar (L/shortcuts.ts:115-121, 158-163).
- **Palet Shift+Enter antre, Ctrl+Enter semua hasil**: tidak ada.
- **Palet tab Semua/Lagu/Album/Artis/Playlist**: tab hanya di halaman hasil; mockup juga kehilangan Video.
- **Palet "1,2 rb pendengar", "Lagu dan album, 2024", "18 lagu"**: tak ada field terpisah; hanya subjudul teks dari YouTube (`rowMeta`).
- **Pustaka indeks A-Z**: tidak ada; tak bisa lompat ke kartu yang belum di-render (reveal bertahap).
- **Pustaka dropdown urut "Terbaru"** dan **toggle grid/daftar**: Pustaka tidak punya urut maupun tampilan daftar.
- **Pustaka "seret kartu ke sini / ke panggung untuk memutar"**: sematan hanya via menu; panggung bukan target jatuh.
- **Beranda "Campuran Harian 30 lagu"**: aplikasi tidak membuat campuran harian; hanya mungkin sebagai pintasan ke mix YouTube ("Sering Diputar" = On Repeat, itu nyata).
- **Beranda "Lama tidak kamu putar"**: tidak dihitung aplikasi; hanya rak "forgotten" YouTube bila dikirim.
- **Artis tombol "Putar"**: hanya Acak dan Radio.
- **Playlist "2 j 31 m"**: aplikasi tidak menjumlah durasi; hanya teks subjudul YouTube (playlist lokal: jumlah lagu saja).
- **"Buka Recap 2026" permanen**: Recap hanya Des/Jan.
- Nyata (bukan karangan): LUFS/klip di Audio, jumlah putar, streak, pelanggan artis, chip suasana (isinya dari YouTube).

## Jebakan
1. **Scroller = `<main>`**: Home (`closest('main')`, R/+page.svelte:312), Cari (R/search/+page.svelte:203, 409), reveal, dragScroll, scroll restore (R/+layout.svelte:92-102, 379-390). Panel konten baru harus tetap elemen `<main>` yang menggulir.
2. **Halaman tersembunyi di balik pemutar/teater**: `display:none` pada `main` + parkir offset (R/+layout.svelte:103-128). Panggung di luar `main`; mode "Besar" harus ikut memicu `pageCover`.
3. **Playlist punya scroller sendiri** (`h-full`), jendela baris virtual, `snapshot` sendiri (R/playlist/[id]/+page.svelte:805-847, 1239-1244, 1433-1469). Jangan bungkus scroller lain, ubah tinggi baris tanpa `data-row`/`data-rows`, atau pakai `@container` di sekitar baris (L/trackcolumns.ts:52).
4. **Kolom tabel dari lebar terukur** (`bind:clientWidth` + `fitColumns`, L/trackcolumns.ts:58). Pertahankan; di 850px kolom berkurang.
5. **Breakpoint viewport berbohong di samping panggung** (850px konten, viewport 1440 → `xl` aktif): C/ForgottenFavourites.svelte:34, C/RecentRail.svelte:53, R/+page.svelte:493, C/FamiliarArtists.svelte:166, C/Shelf.svelte:120 dan 263, R/stats/+page.svelte:345/379/450/533/551, R/layout.css:950 (`@media max-width:1000px`). Ganti ke container query.
6. **Animasi panggung ↔ rel**: jangan animasikan `width` (layout ulang tiap frame, Shelf ResizeObserver, grid, baris virtual). Ikuti pola "lebar snap, hanya translate/opacity" (C/Sidebar.svelte:145-162). Posisi scroll yang dipulihkan bergeser bila lebar berubah setelah restore.
7. **content-visibility + tinggi intrinsik**: `.card-grid` kolom 10rem, baris pin 12.75rem (R/layout.css:918-933); Shelf `contain-intrinsic-size` dari ukuran kartu (C/Shelf.svelte:124, 204-207); TrackRow `lazy` 3.5rem (C/TrackRow.svelte:291). Ubah ukuran kartu/baris = ubah angka ini.
8. **Sticky `top-0`**: chip Beranda (R/+page.svelte:391), Cari (:486), rentang Statistik (:278), TrackColumns (:91), judul hari Riwayat (:194). Kapsul tidak boleh menimpa `main`; Riwayat sebagai tab perlu offset bila tab dibuat sticky.
9. **Sentinel/IntersectionObserver** berakar pada `main`: watchScroll, stickwatch, reveal (L/reveal.svelte.ts), LibrarySongs:247-255, History:96-102. Kontainer gulir baru memutusnya diam-diam.
10. **Seret dan lepas**: kartu → Pintasan (MIME ITEM, L/dnd.ts:6-30); `dragScroll` hanya di `main` (R/+layout.svelte:384) sehingga panggung sebagai target perlu penangan sendiri; urut playlist (PLAYLIST_ROW_MIME) mati saat sort/filter/seleksi (R/playlist:387); HomeLayout (SECTION_ROW_MIME); rantai efek pakai pointer events (C/audio/ModuleList.svelte:82-96); `blockForeignDrag` + jatuhkan file impor di window (R/+layout.svelte:325-329).
11. **Tabs bits-ui tidak melepas panel tak aktif**: tiap isi harus di-gate `{#if tab === …}` (R/library/+page.svelte:253-260) termasuk tab Riwayat. `tab` hanya dibaca dari URL saat mount (:56), jadi redirect /history saat sudah di /library tidak pindah tab.
12. **Elemen `fixed` mengandaikan player bar bawah** (`bottom-24`, `inset-x-0`): TrackSelectionBar:102 (terpusat ke jendela, menimpa panggung), R/+page.svelte:564, PlaylistSuggestions:340/360, RecapPopup, toast/update (R/+layout.svelte:474-547).
13. **Audio tidak menggulir halaman** (`h-full overflow-hidden`, spektrum dan rantai diam, R/audio/+page.svelte:524-531, 597); analyzer berhenti saat `np.open`/tersembunyi (:133-135). Review, Tim, Editor juga `h-full` dengan scroller sendiri.
14. **backdrop-filter** di atas konten yang bergulir berat di WebKitGTK (komentar R/+page.svelte:386-387, C/Shelf/MediaCard:172-174). Kapsul "blur asli" aman hanya bila konten tidak lewat di bawahnya.
15. **Keyboard**: panah = seek/volume kecuali fokus di ARROW_OWNERS (L/shortcuts.ts:59-60, 101-111); tab panggung perlu `role=tablist`; fokus klik dibuang kecuali `data-keeps-focus` (:208-216).
16. **Menu dipindah ke `<body>`** (`toBody`) agar tak terpotong; CommandPalette menutup diri saat dialog tambah/bagikan terbuka (C/CommandPalette.svelte:71-78). Dropdown pengganti harus sama.
