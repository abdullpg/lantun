# Inventaris kontrol: shell dan pemutaran

Path pendek = `ui/src/lib/components/`. `layout` = `ui/src/routes/+layout.svelte`. `lib/` = `ui/src/lib/`. `rs/` = `src-tauri/src/`.
Status: **ada** = tampak di mockup / disebut di brief, atau komponen/native yang tidak tersentuh desain baru ("tak berubah"). **perlu tempat** = kehilangan wadah (sidebar, player bar, titlebar) atau tidak tergambar. **butuh keputusan** = perilakunya berubah.

| Kontrol | Sekarang (file:line) | Kapan muncul | Tempat baru | Status |
|---|---|---|---|---|
| Logo aplikasi (ikon kustom; klik = geser jendela) | Titlebar.svelte:157 | selalu | logo kapsul | ada |
| Logo sidebar: tautan Beranda, animasi tiap ganti lagu | Sidebar.svelte:215 | selalu | logo kapsul jadi tautan Beranda | perlu tempat |
| Kembali (juga tombol samping mouse, disabled di awal) | Titlebar.svelte:160 | selalu | kapsul | ada |
| Maju | Titlebar.svelte:169 | selalu | kapsul | ada |
| Lencana "salinan offline" | Titlebar.svelte:180 | `!net.online` | chip di kanan tab kapsul | perlu tempat |
| Area geser jendela + klik ganda maximize | Titlebar.svelte:144 | selalu | badan kapsul dan celah di sekelilingnya | perlu tempat |
| Ruang traffic light macOS (dibagi zoom) | Titlebar.svelte:131,155 | `win.chrome==='overlay'` | padding kiri kapsul | perlu tempat |
| Minimize | Titlebar.svelte:238 | `chrome==='off'` dan layout GTK mengizinkan | kapsul | ada |
| Maximize / restore (ikon berganti) | Titlebar.svelte:248 | sama | kapsul | ada |
| Tutup (ke tray) | Titlebar.svelte:266 | `chrome==='off'` | kapsul | ada |
| Tanpa tombol jendela (frame sistem) | Titlebar.svelte:234,274 | `chrome!=='off'` | kapsul tanpa tombol jendela | perlu tempat |
| Tepi/sudut resize jendela (8 pegangan) | ResizeBorders.svelte:33-52 | tidak maximized, bukan teater, `chrome==='off'` | tetap (tak berubah) | ada |
| Tombol Dengar Bersama | Titlebar.svelte:192 | hanya saat di room | ikon kapsul (selalu); beri tanda saat di room | ada |
| Tombol mode teater (disabled tanpa lagu) | Titlebar.svelte:202 | selalu | tombol di stage diperluas / kontrol bawah stage (mockup tidak punya jalan masuk selain `F`/`T`) | perlu tempat |
| Tombol pemutar mini | Titlebar.svelte:211 | selalu, juga tanpa lagu | ikon mini di stage; perlu jalan saat tidak ada lagu (palet) | ada |
| Menu "⋯ aplikasi" (spinner saat Last.fm menyambung) | Titlebar.svelte:219-232 | selalu | gabung ke menu gear / avatar | perlu tempat |
| ⋯ app: Buka tautan | Titlebar.svelte:293 | menu | menu gear + perintah palet | perlu tempat |
| ⋯ app: Dengar Bersama | Titlebar.svelte:297 | menu | ikon kapsul | ada |
| ⋯ app: Segarkan halaman (F5) | Titlebar.svelte:301 | menu | menu gear + palet (F5 tetap) | perlu tempat |
| ⋯ app: Discord Rich Presence (toggle, titik status) | Titlebar.svelte:306 | menu | menu avatar, titik status dipertahankan | perlu tempat |
| ⋯ app: Last.fm sambungkan / batalkan saat menyambung | Titlebar.svelte:101-106,324 | belum tersambung | menu avatar + indikator menyambung | perlu tempat |
| ⋯ app: label "scrobbling sebagai X" + Pengaturan Last.fm | Titlebar.svelte:311-318 | tersambung | menu avatar | perlu tempat |
| ⋯ app: Putuskan Last.fm | Titlebar.svelte:319 | tersambung | menu avatar | perlu tempat |
| Nav Beranda | Sidebar.svelte:235-266 | selalu | tab kapsul | ada |
| Nav Pustaka | Sidebar.svelte:53 | selalu | tab kapsul | ada |
| Nav Statistik | Sidebar.svelte:54 | selalu | tab kapsul | ada |
| Nav Audio | Sidebar.svelte:55 | selalu | tab kapsul | ada |
| Nav Cari: buka palet; di /search fokus kolom halaman; ctrl/shift-klik = tautan biasa | Sidebar.svelte:239-249 | selalu | kolom cari kapsul; tentukan nasib halaman /search dan kolomnya | butuh keputusan |
| Tombol Pengaturan | Sidebar.svelte:457 | selalu | gear kapsul | ada |
| Pil impor Spotify + bar progres; klik buka dialog / playlist yang diperbarui | Sidebar.svelte:116-142,268-287 | saat impor/update berjalan | chip progres di kapsul | perlu tempat |
| Daftar playlist/album/artis (urut pin lalu terakhir diputar, scroll, "memuat") | Sidebar.svelte:292-441 | selalu (termasuk tanpa login) | Pustaka + Pintasan Beranda; putuskan apakah butuh laci akses cepat | perlu tempat |
| Tombol putar/jeda di sampul baris playlist (spinner) | Sidebar.svelte:393-418 | hover, bukan artis | overlay sampul di Pustaka | perlu tempat |
| Penanda "sedang diputar dari sini" (judul aksen + speaker) | Sidebar.svelte:68-72,371,419-429 | queue berasal dari item | penanda di kartu Pustaka | perlu tempat |
| Penanda pin + garis pemisah pin | Sidebar.svelte:361,433 | ada yang dipin | penanda di Pustaka | perlu tempat |
| Playlist baru (header dan tombol garis putus) | Sidebar.svelte:295,442 | selalu | tombol di Pustaka + perintah palet | perlu tempat |
| ⋯ / klik kanan baris playlist di sidebar | Sidebar.svelte:431 | hover / klik kanan | kartu Pustaka (komponen PlaylistMenu sama) | perlu tempat |
| PlaylistMenu: Putar | PlaylistMenu.svelte:246 | album/playlist | tak berubah | ada |
| PlaylistMenu: Putar acak | PlaylistMenu.svelte:252 | album/playlist | tak berubah | ada |
| PlaylistMenu: Pin / Lepas pin | PlaylistMenu.svelte:262 | `showPin` | tak berubah | ada |
| PlaylistMenu: Putar berikutnya | PlaylistMenu.svelte:272 | lagu/album/playlist | tak berubah | ada |
| PlaylistMenu: Tambah ke antrean | PlaylistMenu.svelte:282 | lagu/album/playlist | tak berubah | ada |
| PlaylistMenu: Unduh (disabled offline) | PlaylistMenu.svelte:293 | bukan item lokal | tak berubah | ada |
| PlaylistMenu: Mulai radio | PlaylistMenu.svelte:306 | item YouTube | tak berubah | ada |
| PlaylistMenu: Simpan semua ke playlist | PlaylistMenu.svelte:316 | album/playlist, bukan On Repeat | tak berubah | ada |
| PlaylistMenu: Tambah/hapus Pintasan | PlaylistMenu.svelte:328 | selalu | tak berubah | ada |
| PlaylistMenu: Bagikan | PlaylistMenu.svelte:335 | item YouTube | tak berubah | ada |
| PlaylistMenu: Simpan ke / hapus dari pustaka / label "sudah di pustaka" | PlaylistMenu.svelte:346-387 | sesuai status | tak berubah | ada |
| PlaylistMenu: Blokir artis | PlaylistMenu.svelte:390 | kartu artis | tak berubah | ada |
| Lipat sidebar (tombol) | Sidebar.svelte:222 | layar ≥lg | stage jadi rel 88px; putuskan pemetaan preferensi `sidebarCollapsed` | butuh keputusan |
| Geser lebar sidebar: drag, ←/→/Home/End/Enter, klik ganda reset | Sidebar.svelte:171-206,475-491 | ≥lg | tidak ada lebar stage yang bisa diatur (38% tetap); hapus atau pindahkan ke stage | butuh keputusan |
| Avatar akun (foto/glyph, nama; "Masuk") | AccountMenu.svelte:134 | selalu | avatar kapsul | ada |
| Akun: nama + handle/email | AccountMenu.svelte:173 | login | popover avatar | ada |
| Akun: ganti ke akun tersimpan | AccountMenu.svelte:188 | ada akun lain | popover avatar | ada |
| Akun: hapus akun + dialog konfirmasi | AccountMenu.svelte:219,300-320 | ada akun lain | popover avatar | ada |
| Akun: tambah akun | AccountMenu.svelte:238,268 | login, atau keluar dgn akun tersimpan | popover avatar | ada |
| Akun: ganti channel | AccountMenu.svelte:245 | login | popover avatar | ada |
| Akun: keluar | AccountMenu.svelte:249 | login | popover avatar | ada |
| Akun: masuk dengan Google | AccountMenu.svelte:266 | belum login | popover avatar | ada |
| Akun: ganti tema terang/gelap | AccountMenu.svelte:277 | selalu | popover avatar | ada |
| Akun: tautan Discord | AccountMenu.svelte:282 | selalu | popover avatar | ada |
| Pemilih channel: pilih, coba lagi, batal masuk / batal | ChannelPicker.svelte:110,115,156,160 | login multi-channel / "ganti channel" | dialog tak berubah | ada |
| Sampul kecil player bar (bukan tombol; klik ikut buka tampilan pemutar) | PlayerBar.svelte:213-229 | ada lagu | sampul besar stage / rel | ada |
| Judul (marquee) → halaman album | PlayerBar.svelte:244-253; NowPlaying.svelte:643-660 | ada `albumId` (bukan lokal) | judul stage jadi tautan | perlu tempat |
| Nama artis per-nama → halaman artis | PlayerBar.svelte:275; ArtistLine.svelte:25-36 | run punya id | baris artis stage/teater/mini besar | ada |
| Nama album + tahun (tautan) | NowPlaying.svelte:668-685; TheaterMode.svelte:1017-1035 | setelan `playerAlbum` (teater selalu) | stage diperluas "Arunika, album Sunyi"; tahun + tautan dipertahankan | ada |
| Lencana ∞ autoplay di judul | PlayerBar.svelte:254 | lagu dari autoplay | di samping judul stage | perlu tempat |
| Lencana "disarankan" (dynamic shuffle) | PlayerBar.svelte:262 | lagu saran | di samping judul stage | perlu tempat |
| Lencana mode offline | PlayerBar.svelte:271 | `prefs.offlineMode` | di samping judul stage / kapsul | perlu tempat |
| Klik kanan sampul/judul = menu lagu (`data-ctx`) | PlayerBar.svelte:211; NowPlaying.svelte:596,806 | ada lagu | stage, rel, dock | perlu tempat |
| Suka (animasi hati) | PlayerBar.svelte:289; NowPlaying.svelte:692; TheaterMode.svelte:1223 | bukan file lokal | hati di samping judul; juga perlu di rel | ada |
| Tombol "+ simpan ke playlist" cadangan | PlayerBar.svelte:311-336 | baris antrean tak cocok (tak ada ⋯) | pertahankan fallback di samping ⋯ | perlu tempat |
| ⋯ lagu (pemicu) | PlayerBar.svelte:338; NowPlaying.svelte:732; TheaterMode.svelte:1244 | `currentSong` ada | ⋯ stage | ada |
| ⋯: Simpan ke playlist | TrackMenu.svelte:456 | selalu | ⋯ stage | ada |
| ⋯: Putar berikutnya | TrackMenu.svelte:276 | sekarang TIDAK tampil untuk lagu yang sedang main (`linksOnly`) | tercantum di ⋯ baru; artinya menggandakan lagu aktif | butuh keputusan |
| ⋯: Mulai radio | TrackMenu.svelte:307 | bukan lokal | ⋯ stage | ada |
| ⋯: Buka album | TrackMenu.svelte:386 | ada album, bukan lokal | ⋯ stage | ada |
| ⋯: Buka artis | TrackMenu.svelte:358 | ada `artist_id` | ⋯ stage | ada |
| ⋯: Bagikan | TrackMenu.svelte:412 | bukan lokal | ⋯ stage | ada |
| ⋯: Unduh / Hapus unduhan (disabled offline) | TrackMenu.svelte:289-303 | bukan lokal | ⋯ stage; label harus ikut status | ada |
| ⋯: Suka / batal suka (cadangan layar sempit) | TrackMenu.svelte:318-330 | `<lg` di player bar | tombol hati stage | ada |
| ⋯: Tidak suka (lalu lewati dan buang dari antrean) | TrackMenu.svelte:331-340; lib/player.svelte.ts:1466 | bukan lokal | ⋯ stage, di bawah Bagikan | perlu tempat |
| ⋯: Simpan ke / hapus dari pustaka lagu | TrackMenu.svelte:342-357 | ada token pustaka | ⋯ stage | perlu tempat |
| ⋯: Blokir artis | TrackMenu.svelte:368-383 | bukan lokal | ⋯ stage, dekat "Buka artis" | perlu tempat |
| ⋯: Tambah/hapus Pintasan Beranda | TrackMenu.svelte:394-411 | selalu | ⋯ stage | perlu tempat |
| ⋯: Edit scrobble | TrackMenu.svelte:433-445 | Last.fm/ListenBrainz tersambung dan scrobbling aktif | ⋯ stage | perlu tempat |
| ⋯: Hapus dari playlist ini | TrackMenu.svelte:472-480 | diputar dari playlist yang bisa diedit | ⋯ stage (merah) | perlu tempat |
| ⋯: Tempo dan nada | TrackMenu.svelte:446; PlayerOverflow.svelte:44 | selalu / bukan remote | ⋯ stage (nilai 1×); sembunyikan saat remote | ada |
| ⋯ player: Audio/FX → /audio | PlayerOverflow.svelte:48 | bukan remote | tab Audio kapsul | ada |
| ⋯ player: Lirik melayang | PlayerOverflow.svelte:53 | selalu | ⋯ stage | ada |
| ⋯ player: Komentar | PlayerOverflow.svelte:62 | bukan lokal | ⋯ stage + tab | ada |
| Tombol Komentar (hanya untuk menutup) | PlayerBar.svelte:580-590 | panel komentar terbuka | tab Komentar | ada |
| Timer tidur: 15/30/45/60/**90**/akhir lagu | PlayerOverflow.svelte:67-84; lib/sleepTimer.svelte.ts:11 | bukan remote; "akhir lagu" butuh durasi | submenu ⋯ (mockup kehilangan 90 menit, tambahkan; beri centang pilihan aktif) | ada |
| Timer tidur: batalkan | PlayerOverflow.svelte:85; SleepTimerMenu.svelte:74 | timer aktif | submenu "Matikan" | ada |
| Indikator timer aktif + hitung mundur (klik = menu) | PlayerBar.svelte:563; SleepTimerMenu.svelte:53-60 | timer aktif | chip di stage/dock | perlu tempat |
| Tombol indikator efek aktif (buka/tutup Tempo & nada) | PlayerBar.svelte:548-562 | tempo/nada/reverb aktif atau dialog terbuka | chip di stage/dock | perlu tempat |
| Acak (toggle, ikon dynamic shuffle) | PlayerBar.svelte:359-371; TheaterMode.svelte:1269 | bukan episode podcast | stage/dock; pakai `ShuffleMark` | ada |
| Menu mode acak (biasa / dynamic) | ShuffleMenu.svelte:103-145 | header halaman playlist/album | halaman tak berubah | ada |
| Kecepatan podcast 0.5-2× (terkunci di room) | PlayerBar.svelte:354-357; SpeedPicker.svelte:28-56 | `isEpisode` | menggantikan acak di stage/dock | perlu tempat |
| Sebelumnya | PlayerBar.svelte:373; TheaterMode.svelte:1282 | selalu | stage/rel/dock | ada |
| Mundur 15 dtk | PlayerBar.svelte:376; TheaterMode.svelte:1293 | episode | di kiri tombol play | perlu tempat |
| Putar/jeda (spinner + disabled saat permintaan putar berjalan) | PlayerBar.svelte:387-411; TheaterMode.svelte:1303 | ada lagu | stage/rel/dock | ada |
| Maju 15 dtk | PlayerBar.svelte:412; TheaterMode.svelte:1322 | episode | di kanan tombol play | perlu tempat |
| Berikutnya | PlayerBar.svelte:423; TheaterMode.svelte:1332 | selalu | stage/rel/dock | ada |
| Tahan "Berikutnya" 500ms = fade out lalu lewati | PlayerBar.svelte:96-112,426-436 | player bar saja | tombol next stage/rel/dock | perlu tempat |
| Ulang: off → semua → satu | PlayerBar.svelte:438-457; TheaterMode.svelte:1342 | selalu | stage/dock | ada |
| Seek bar (gelombang; seek saat dilepas; waktu dibagi tempo) | PlayerBar.svelte:466-494; TheaterMode.svelte:1180-1215 | bukan live | stage/dock | ada |
| Lencana LIVE pengganti seek | PlayerBar.svelte:459-464; TheaterMode.svelte:1174 | `now.live` | slot seek di stage/dock/mini | perlu tempat |
| Bisukan | PlayerBar.svelte:503; TheaterMode.svelte:1391 | disembunyikan saat remote | stage/rel/dock | ada |
| Slider volume | PlayerBar.svelte:519; TheaterMode.svelte:1405 | sama | stage/rel/dock | ada |
| Scroll roda di slider volume | PlayerBar.svelte:528; TheaterMode.svelte:1390 | sama | slider stage/dock/rel | perlu tempat |
| Label persen volume saat hover/fokus | PlayerBar.svelte:537-540 | sama | tooltip slider | perlu tempat |
| Picker perangkat (pemicu) | PlayerBar.svelte:544; DevicePicker.svelte:121 | `link.status!=='off'` | ⋯ "Putar di perangkat lain" | ada |
| Pil nama perangkat (penanda "bukan memutar di sini") | DevicePicker.svelte:122-131 | `link.remote` | chip wajib di stage/rel/mini | perlu tempat |
| Perangkat: pilih komputer ini / perangkat tertaut (offline disabled) | DevicePicker.svelte:165-185 | menu perangkat | submenu ⋯ | ada |
| Perangkat: pengaturan + tautkan ponsel | DevicePicker.svelte:154,190 | menu perangkat | submenu ⋯ (tampilkan juga saat belum ada perangkat) | perlu tempat |
| Tombol Lirik (ikon **mic**) + titik karaoke aktif | PlayerBar.svelte:565-578 | selalu | tab Lirik; mic di desain baru = karaoke | butuh keputusan |
| Tombol Antrean | PlayerBar.svelte:592-600 | selalu | tab Antrean; ☰ di dock diperluas | ada |
| Chevron buka/tutup tampilan pemutar (Ctrl+E) | PlayerBar.svelte:603-618 | ada lagu | stage ⇄ diperluas (tombol expand/collapse) | butuh keputusan |
| Klik area kosong bar = buka/tutup pemutar (bisa dimatikan) | PlayerBar.svelte:179-194 | setelan `emptyClickTogglesPlayer` | stage selalu terlihat; hapus setelan atau petakan ke expand | butuh keputusan |
| Buka pemutar otomatis saat memutar | lib/player.svelte.ts:445 | setelan `openPlayerOnPlay` | otomatis diperluas? | butuh keputusan |
| Navigasi menutup tampilan pemutar | NowPlaying.svelte:85 | player view terbuka | ukuran diperluas harus kembali ke stage saat pindah tab | butuh keputusan |
| Tab Antrean/Lirik/Komentar | NowPlaying.svelte:405-428 | tabbed | tab stage; di diperluas hanya Antrean/Komentar | ada |
| Sembunyikan kolom kanan + rel 3 ikon | NowPlaying.svelte:429-439,480-506; lib/player.svelte.ts:66 | layout baru, tabbed | ☰ dock sebagai toggle kolom di diperluas (preferensi disimpan) | perlu tempat |
| Perbesar / kecilkan lirik | NowPlaying.svelte:440-458 | tab lirik | ukuran teater | ada |
| Setelan layout klasik + tanpa tab (panel melayang) | NowPlaying.svelte:74-78; layout:162-167 | `classicPlayer`, `tabbedPlayer` | hapus keduanya atau dukung; panel melayang tak ada di desain | butuh keputusan |
| Panel melayang: tutup via scrim | QueuePanel.svelte:14; LyricsPanel.svelte:24; CommentsPanel.svelte:13 | tanpa tab, <lg | ikut keputusan layout klasik | butuh keputusan |
| Panel lirik: perlebar/perkecil | LyricsPanel.svelte:39-51 | tanpa tab | ukuran stage/diperluas | butuh keputusan |
| Klik sampul = putar/jeda (kilatan ikon) | NowPlaying.svelte:158-168,299; TheaterMode.svelte:626-633,904 | tampilan pemutar/teater | sampul stage: jeda atau expand? | butuh keputusan |
| Scroll di sampul = volume (plat level) | NowPlaying.svelte:170-179,275-295,603; TheaterMode.svelte:638,895 | sama | sampul stage/diperluas/rel | perlu tempat |
| Baris lirik di bawah sampul → buka lirik | NowPlaying.svelte:619-627; CoverLyric.svelte:223 | setelan `coverLyric` | lirik sudah ada di stage; setelan jadi tak berarti? | butuh keputusan |
| Sakelar Lagu / Video | NowPlaying.svelte:581-588,822-838; TheaterMode.svelte:1253 | `canSwitch()` | di atas sampul stage/diperluas, di dock teater | perlu tempat |
| Layar penuh video (buka teater cinema) | NowPlaying.svelte:714-731,839-853 | video tampil | overlay di video stage | perlu tempat |
| Toggle cinema (tombol dan `F`) | TheaterMode.svelte:440-451,1418-1433 | teater + video | dock teater; teater "lirik saja" tak cukup untuk video | perlu tempat |
| Klik video layar penuh = putar/jeda; scroll = volume | TheaterMode.svelte:1125-1143 | cinema | tetap di mode cinema | perlu tempat |
| Teater: toggle kolom Lirik | TheaterMode.svelte:543,1380 | ≥lg, bukan cinema | teater = lirik saja; sorotan tanpa lirik dihapus? | butuh keputusan |
| Teater: toggle kolom Antrean | TheaterMode.svelte:547,1387 | ≥lg, bukan cinema | ☰ di dock teater: buka kolom antrean, atau pindah ke diperluas | butuh keputusan |
| Teater: fallback sorotan bila lagu tanpa lirik/instrumental | TheaterMode.svelte:521-525 | lirik kosong | mockup lirik-saja: tentukan tampilan saat kosong | butuh keputusan |
| Teater: ganti latar (siklus) | TheaterMode.svelte:844-853 | selalu | ikon ◑ kanan atas | ada |
| Teater: keluar (tombol, Esc) | TheaterMode.svelte:854-862,433-437 | selalu | ✕ kanan atas | ada |
| Teater: jam | TheaterMode.svelte:865-874 | setelan `theaterClock` | kiri atas | ada |
| Teater: "diputar dari X" | TheaterMode.svelte:833-841 | antrean tak tampil | di bawah jam | perlu tempat |
| Teater: kartu "Berikutnya" 15 dtk terakhir (klik = next) | TheaterMode.svelte:652-663,1093-1117 | durasi >30s | kanan bawah di atas dock | perlu tempat |
| Teater: F1 sembunyikan semua UI + petunjuk | TheaterMode.svelte:267-386,428-432,1448-1459 | teater | pertahankan | perlu tempat |
| Teater: UI memudar 3.5 dtk diam; garis progres tipis | TheaterMode.svelte:241-266,387,1439-1447 | memutar, pointer bukan di dock | pertahankan | perlu tempat |
| Video musik (elemen tunggal / lubang mpv) + ambient light | VideoSurface.svelte:316-401; layout:360-371,396; NowPlaying.svelte:528 | lagu video | slot sampul stage/diperluas/teater; tentukan juga di rel | perlu tempat |
| Antrean: "Diputar dari" + sisa lagu/durasi | QueueList.svelte:319-329 | antrean berisi | header kolom | ada |
| Antrean: sakelar Putar otomatis | QueueList.svelte:333-339 | bukan tamu | header kolom | ada |
| Antrean: "Kembali ke <antrean sebelumnya>" | QueueList.svelte:347-359 | `prevTrack` ada | di bawah header antrean (stage dan diperluas) | perlu tempat |
| Antrean: Kosongkan (yang ditambah manual) | QueueList.svelte:361-373 | ada `queued`, bukan tamu | sama | perlu tempat |
| Antrean: klik baris = putar (baris aktif = jeda) | QueueList.svelte:245,288-294; TrackRow.svelte:171-181 | selalu | tab/kolom Antrean | ada |
| Antrean: drag untuk urutkan (auto-scroll tepi) | QueueList.svelte:39-67,272-275,386 | host, atau tamu dgn kontrol; baris mendatang | tab/kolom Antrean | ada |
| Antrean: ⋯ / klik kanan baris (menu lengkap + tambah ke antrean) | TrackRow.svelte:576-587 | hover | sama (TrackRow) | ada |
| Antrean: Hapus dari antrean | QueueList.svelte:295-298 | bukan baris aktif, boleh edit | menu baris | ada |
| Antrean: tautan artis, lencana tamu/disarankan/terunduh | TrackRow.svelte:384-422 | sesuai data | sama (TrackRow) | ada |
| Antrean: pil "Sedang diputar ↑/↓" | QueueList.svelte:411-413; NowPlayingPill.svelte | baris aktif di luar layar, setelan aktif | mengambang di kolom antrean | perlu tempat |
| Antrean: pemisah Autoplay + catatan "antrean berakhir" + kosong | QueueList.svelte:391-409 | sesuai keadaan | sama | ada |
| Lirik: klik baris = seek | LyricsView.svelte:455-462,581-583 | lirik tersinkron | stage/diperluas/teater | ada |
| Lirik: scroll manual menjeda auto-scroll 5 dtk | LyricsView.svelte:295-320 | selalu | tetap (tak berubah) | ada |
| Lirik: tombol "Cari lirik" saat kosong | LyricsView.svelte:691 | tak ditemukan, bukan compact | area lirik stage | ada |
| Lirik: pemilih sumber (pemicu, pin, offset) | LyricsView.svelte:706; LyricsSourcePicker.svelte:346 | footer, bukan compact | footer diperluas; stage dan teater belum punya footer | ada |
| Footer lirik di stage dan teater (semua kontrol di bawah ini) | LyricsView.svelte:702-788 | tiap tampilan lirik | footer ringkas/ikon di stage; di teater muncul bersama dock | perlu tempat |
| Sumber: buka pengaturan lirik | LyricsSourcePicker.svelte:376 | popover | tak berubah | ada |
| Sumber: Otomatis / pilih penyedia / cek / coba lagi | LyricsSourcePicker.svelte:409-515 | popover | tak berubah | ada |
| Sumber: cari manual judul+artis / reset | LyricsSourcePicker.svelte:401,704-734 | popover | tak berubah | ada |
| Sumber: geser waktu ±250ms / reset | LyricsSourcePicker.svelte:520-564 | tersinkron | tak berubah | ada |
| Sumber: vote naik/turun + lapor | LyricsSourcePicker.svelte:567-657 | lirik Limusic bukan milik sendiri | tak berubah | ada |
| Sumber: nilai di Unison / tautan Lrc.Red | LyricsSourcePicker.svelte:660-678 | penyedia terkait | tak berubah | ada |
| Sumber: sinkronkan/perbaiki lirik → editor | LyricsSourcePicker.svelte:681-702 | bukan lokal/live/remote | "Sunting" di footer (teruskan juga status draf) | ada |
| Lirik: Terjemahan | LyricsView.svelte:710 | ada terjemahan | "Terjemahan" | ada |
| Lirik: Romanisasi | LyricsView.svelte:719 | ada romanisasi | footer, samping Terjemahan | perlu tempat |
| Lirik: ukuran teks −/+ | LyricsView.svelte:733-783 | bukan instrumental | "Ukuran huruf" | ada |
| Lirik: simpan .LRC | LyricsView.svelte:786; LyricsFileButton.svelte:66 | lirik Limusic milik sendiri | footer / menu Sunting | perlu tempat |
| Karaoke on/off (cincin progres, status error) | KaraokeButton.svelte:46-66 | bukan remote | mic di stage/dock, dengan status | ada |
| Karaoke: panel opsi (chevron) | KaraokeButton.svelte:67-97 | sama | chevron/klik kanan di mic | perlu tempat |
| Panel karaoke: sakelar, coba lagi, unduh VC++, kualitas (3 model), pengaturan | KaraokePanel.svelte:104,111-131,171,213-243,247 | panel | popover tak berubah | ada |
| Tempo&nada: preset bawaan/simpan/beri nama/hapus | TempoPitchDialog.svelte:420-509 | dialog | tak berubah | ada |
| Tempo&nada: slider tempo (terkunci di room), nada, reverb, ruang, jumlah, fine tune, reset per baris | TempoPitchDialog.svelte:518-669 | dialog | tak berubah | ada |
| Tempo&nada: reset semua, selesai, ✕, Esc, klik luar | TempoPitchDialog.svelte:91-102,385,408,673-683 | dialog | jangkar posisi harus diganti (lihat Jebakan) | butuh keputusan |
| Tombol EQ di stage/dock (baru) | (kini hanya PlayerOverflow.svelte:48 → /audio) | - | tentukan: ke /audio, popover EQ, atau Tempo&nada | butuh keputusan |
| Komentar: urut Teratas/Terbaru, jumlah | CommentsView.svelte:149-170 | header ada | tab Komentar | ada |
| Komentar: draf tertahan → "ikuti lagu sekarang" | CommentsView.svelte:133-147 | ada draf saat lagu ganti | tab Komentar | ada |
| Komentar: tulis/kirim/batal (Ctrl+Enter, Esc) | CommentsView.svelte:175-188; CommentComposer.svelte:65-116 | login | tab Komentar | ada |
| Komentar: suka / tidak suka | CommentRow.svelte:170-193 | aksi tersedia | tab Komentar | ada |
| Komentar: balas, edit, hapus + konfirmasi | CommentRow.svelte:208-239; CommentsView.svelte:244-262 | izin tersedia | tab Komentar | ada |
| Komentar: tampil/sembunyi balasan, muat lagi | CommentsView.svelte:90-126 | ada balasan | tab Komentar | ada |
| Komentar: selengkapnya, timestamp → lompat | CommentRow.svelte:150-165 | teks panjang / ada waktu | tab Komentar | ada |
| Komentar: muat ulang/coba lagi, infinite scroll | CommentsView.svelte:191-237 | error/reload/halaman lanjut | tab Komentar | ada |
| Palet: buka/tutup Ctrl+K | lib/shortcuts.ts:155; CommandPalette.svelte:105 | bukan mini | kolom cari kapsul + Ctrl K | ada |
| Palet: kolom input | CommandPalette.svelte:130 | palet | kolom cari | ada |
| Palet: hasil (lagu=putar, lain=buka), ↑↓ loop, Enter | CommandPalette.svelte:92-95,186-228 | ≥2 huruf | grup hasil + filter | ada |
| Palet: klik kanan hasil = menu item | CommandPalette.svelte:277-279 | hover baris | pertahankan | perlu tempat |
| Palet: pencarian terakhir (6 chip) | CommandPalette.svelte:147-162 | query <2 huruf | keadaan kosong palet | perlu tempat |
| Palet: Jelajahi (`/search?browse`) | CommandPalette.svelte:164-171 | query <2 huruf | keadaan kosong palet | perlu tempat |
| Palet: hapus pencarian terakhir | CommandPalette.svelte:172-181 | ada riwayat | keadaan kosong palet | perlu tempat |
| Palet: saran kueri (ikon riwayat) | CommandPalette.svelte:229-251 | ≥2 huruf | grup "Saran" | perlu tempat |
| Palet: "semua hasil untuk X" → /search | CommandPalette.svelte:254-264 | ≥2 huruf | Ctrl+Enter | ada |
| Palet: tutup (tombol/Esc) | CommandPalette.svelte:267-274 | palet | footer Esc | ada |
| Perintah palet dgn huruf pintas F / E / T (baru) | bentrok dgn lib/shortcuts.ts:114-121 (`F` **dan `T`** = teater) | palet | T tak bisa jadi timer tidur, E belum terikat | butuh keputusan |
| Kolom cari halaman: saran, ↑↓/Enter/Esc, klik kanan, "semua hasil", petunjuk Ctrl K | SearchSuggest.svelte:110-129,144-289 | halaman /search | ganda dgn kolom kapsul: satukan atau biarkan | butuh keputusan |
| Mini: seret jendela (seluruh kartu) | MiniPlayer.svelte:366 | mini | mini 600×200 / 360×104 | ada |
| Mini: klik sampul = kembali ke app | MiniPlayer.svelte:183-195 | mini | sampul mini | perlu tempat |
| Mini: tombol kembali ke app | MiniPlayer.svelte:354 | menu ⋯ | ikon ↗ | ada |
| Mini: tombol ✕ (baru; kini tidak ada) | mockup Mini.png | - | arti ✕: tutup ke tray, keluar, atau sama dgn ↗ | butuh keputusan |
| Mini: sebelumnya / putar-jeda (loader) / berikutnya | MiniPlayer.svelte:198-218 | mini | kedua ukuran | ada |
| Mini: suka | MiniPlayer.svelte:221-236 | bukan lokal | besar: ada; ringkas: hilang di mockup, tambahkan | ada |
| Mini: acak / ulang | MiniPlayer.svelte:239-285,330-333 | non-episode | besar: ada; ringkas: di ⋯ | ada |
| Mini: ±15 dtk | MiniPlayer.svelte:240-269 | episode | ganti posisi acak/ulang | perlu tempat |
| Mini: ⋯ (pemicu) | MiniPlayer.svelte:290-297 | mini | tambahkan ⋯ di kedua ukuran | perlu tempat |
| Mini: bisukan + slider volume + % (roda) | MiniPlayer.svelte:305-328 | menu ⋯ | besar: ada; ringkas: ⋯ | ada |
| Mini: tidak suka | MiniPlayer.svelte:336-344 | bukan lokal | ⋯ mini | perlu tempat |
| Mini: ganti ukuran besar ⇄ ringkas | MiniPlayer.svelte:89,346-353 | menu ⋯ | mockup tanpa kontrol ini | perlu tempat |
| Mini: seek + tooltip waktu saat hover; LIVE | MiniPlayer.svelte:117-120,492-531 | ukuran besar | seek mini besar (tooltip + LIVE) | ada |
| Mini ringkas: garis progres (tampil saja) | MiniPlayer.svelte:389-394 | ringkas, bukan live | garis mockup | ada |
| Mini: judul/artis marquee + "dari <sumber>" | MiniPlayer.svelte:400-411 | mini | "dari" tak tergambar | perlu tempat |
| Mini: tab Antrean (3 berikutnya, klik loncat) | MiniPlayer.svelte:424-485 | ukuran besar | mockup tanpa antrean: hapus fitur atau beri toggle | butuh keputusan |
| Mini: tab Lirik | MiniPlayer.svelte:448-452 | ukuran besar | mockup tanpa lirik: sama | butuh keputusan |
| Mini: pintas keyboard transport | layout:244-253; lib/shortcuts.ts:130 | jendela mini | tak berubah | ada |
| Lirik melayang: seret, tutup (hover), resize | FloatingLyrics.svelte:42-82 | jendela lirik | tak berubah (dibuka dari ⋯) | ada |
| Dengar Bersama: tab gabung/host, nama, kode, gabung, mulai, batal menunggu | ListenTogether.svelte:162-236 | belum di room | dialog tak berubah | ada |
| Dengar Bersama: ganti server / pakai default | ListenTogether.svelte:240-279 | tab host | dialog tak berubah | ada |
| Dengar Bersama: salin kode / tautan | ListenTogether.svelte:315-340 | di room | dialog tak berubah | ada |
| Dengar Bersama: terima/tolak, jadikan host, keluarkan, antrekan/abaikan saran | ListenTogether.svelte:366-480 | host | dialog tak berubah | ada |
| Dengar Bersama: auto-terima, izinkan tamu kontrol, sinkron ulang, keluar | ListenTogether.svelte:484-521 | di room | dialog tak berubah | ada |
| Tamu: klik lagu = tambah ke antrean bersama | TrackRow.svelte:118-123 | `lt.role==='guest'` | tak berubah | ada |
| Dialog Buka tautan (YT/Spotify/room) | LinkDialog.svelte:187-200 | dari ⋯ app | pemicu ikut baris "Buka tautan" | ada |
| Undangan kolaborasi: lihat / gabung | LinkDialog.svelte:202-269 | tautan undangan | dialog tak berubah | ada |
| Tautan dari luar app (argumen CLI / launch kedua) | LinkDialog.svelte:164-184 | kapan saja | tak berubah | ada |
| Prompt "Bagikan dengan <perangkat>?" | LinkSharePrompt.svelte:27-43 | perangkat baru | tak berubah | ada |
| Tambah ke playlist: baru, filter, pilih, konfirmasi, duplikat lewati/tetap, kembali, tutup | AddToPlaylist.svelte:133-353 | dari ⋯ | dialog tak berubah | ada |
| Bagikan: salin, "mulai dari", jadikan publik, tutup | ShareDialog.svelte:163-263 | dari ⋯ | dialog tak berubah | ada |
| Daftar pintas (Ctrl+H / ⌘/; juga dari Pengaturan) | KeyboardShortcuts.svelte:47-69 | bukan mini | dialog tak berubah + perintah palet | ada |
| Spasi / `;` putar-jeda | lib/shortcuts.ts:124-128 | bukan saat mengetik | tak berubah | ada |
| ←/→ seek 10 dtk, ↑/↓ volume | lib/shortcuts.ts:102-110 | ada lagu, fokus bukan di kontrol | tak berubah | ada |
| Ctrl+F/D/S/R (next/prev/acak/ulang) | lib/shortcuts.ts:164-175 | selalu | tak berubah | ada |
| Ctrl+L suka | lib/shortcuts.ts:177-180 | bukan lokal | tak berubah | ada |
| Ctrl+M (⌘⇧M) bisu; Ctrl+> / Ctrl+< volume | lib/shortcuts.ts:143-147,183-190 | selalu | tak berubah | ada |
| Ctrl+Q keluar sungguhan | lib/shortcuts.ts:151-154 | selalu | tak berubah | ada |
| F / T masuk-keluar teater | lib/shortcuts.ts:114-121 | ada lagu, bukan mini | tak berubah | ada |
| Ctrl+E buka/tutup tampilan pemutar | lib/shortcuts.ts:158-163 | ada lagu | stage ⇄ diperluas (atau rel?) | butuh keputusan |
| Esc bertingkat (lirik besar → tutup pemutar) | NowPlaying.svelte:111-120 | tampilan pemutar | teater → diperluas → stage | butuh keputusan |
| Zoom Ctrl +/−/0, Ctrl+roda, pinch | lib/zoom.svelte.ts:45-84 | jendela utama | tak berubah | ada |
| Hotkey global (12 aksi termasuk toggle playlist, tampilkan app) | rs/hotkeys.rs:28-41 | diaktifkan di Pengaturan | native, tak berubah | ada |
| Tray: tampilkan, lirik melayang, putar/jeda, next, prev, restart, keluar; klik ganda | rs/tray.rs:268-305 | selalu | native, tak berubah | ada |
| Tombol media / MPRIS / SMTC; toolbar thumbnail taskbar | rs/media.rs:217-244; rs/taskbar.rs:182-184 | OS | native, tak berubah | ada |
| Seret file .zip/.json/.csv atau tautan Spotify ke jendela → impor | layout:325-332; lib/import.svelte.ts:92 | di mana saja | tak berubah | ada |
| Toast + tombol aksi | layout:543-581 | `ui.toast` | tetap fixed; atur `bottom` agar tak menutup transport stage | perlu tempat |
| Banner pemulihan: salin diagnostik / tutup | layout:471-508 | webview crash/hang | sama | perlu tempat |
| Banner pembaruan: pasang / halaman unduh / tutup | layout:510-541 | ada update | sama | perlu tempat |
| Recap: prev/next, titik, ←→/PageUp/Down, Esc, suara, volume, tutup | Recap.svelte:120-130,328-390 | dari Statistik / popup | overlay tak berubah | ada |

## Jebakan
- Tempo&nada mengukur posisi dari `[data-player-bar]` dan mengecualikannya dari "klik luar". Tanpa bar: jatuh ke `barGap=80`, dan menekan tombol stage menutup panel. TempoPitchDialog.svelte:95,119-133.
- `<main>` di-`display:none` saat `pageCover.player|theater|recap`, posisi scroll diparkir manual. Bila stage diperluas menutup konten tanpa menyetel flag ini (atau menyetelnya saat masih split), halaman hilang atau tetap membebani render. layout:103-128; NowPlaying.svelte:216-223,516-519.
- Video Linux/Windows = lubang pada latar: `setHole` diukur dari kotak elemen via ResizeObserver pada `[data-np-view]`/`[data-np-keep]`/`[data-theater-pic]`; perubahan ukuran stage yang hanya *memindah* kotak membuat gambar tertinggal. Kapsul/stage yang mengecat di atas lubang menutupi video. layout:351-371,382; NowPlaying.svelte:227-253; TheaterMode.svelte:701-724.
- Hanya satu `<video>`, dipinjam bergantian (`claimVideo`/`parkVideo`); stage dan teater tak boleh mengklaim bersamaan, dan `<VideoSurface>` harus selalu ter-mount. NowPlaying.svelte:335-342; TheaterMode.svelte:939-945; layout:392-396.
- Teater membuka dengan FLIP dari `[data-flip-cover]` dan mengecilkan `[data-app-shell]`; atribut hilang = animasi rusak diam-diam. TheaterMode.svelte:135,170; NowPlaying.svelte:372; lib/winfx.ts:6.
- Masuk/keluar teater = fullscreen lewat mount/unmount. Tombol mini baru di dock teater harus menutup teater dulu. TheaterMode.svelte:232-239.
- Drag region hanya pada elemen ber-`data-tauri-drag-region` (anak tidak mewarisi). Tombol jendela butuh `data-window-control` + `pointer-events-auto`, kalau tidak mati saat dialog terbuka. Titlebar.svelte:134-145,241.
- Urutan z: kapsul z-50 (turun ke z-0 saat teater), modal z-[49] di bawahnya, teater z-40, menu z-[60]/[70], banner z-[100]. `backdrop-filter`/`transform` glossy membuat stacking context/containing block baru: popup `fixed` di dalamnya meleset (pakai `toBody`). lib/menu.ts:1-12; Titlebar.svelte:134-146.
- WebKitGTK: dilarang blur/`backdrop-filter`/mask di atas lirik yang bergerak dan video; scroller di samping elemen ber-transform butuh `relative z-0` agar scrollbar tak hilang. Ini langsung membatasi efek glossy. TheaterMode.svelte:24-34,1069-1071; NowPlaying.svelte:301-302,392-394.
- `LyricsView` tak boleh di-remount saat stage ganti ukuran (refetch, posisi scroll hilang); perbesar lewat prop/kelas. Hanya tab aktif yang di-mount. NowPlaying.svelte:91-94,460-474.
- `HugeiconsIcon` membekukan `icon` saat mount: ganti ikon harus lewat `altIcon/showAlt`. PlayerBar.svelte:402-409.
- Tombol next memakai pointerdown/up, bukan click: aktivasi keyboard (Enter/Spasi) tidak memanggil `nextTrack`, dan menyalin pola `onclick` menghilangkan fitur tahan. PlayerBar.svelte:96-112,426-429.
- Fokus dari klik dibuang otomatis kecuali di dalam dialog/menu/listbox/`[data-keeps-focus]`; popover baru tanpa role itu kehilangan fokus dan Esc-nya. lib/shortcuts.ts:80-82,197-216.
- Panah/huruf dibajak global kecuali target punya role (slider, dialog, menu, listbox, tablist, radiogroup); tab stage dan menu baru harus memakai role ini. lib/shortcuts.ts:70-75,105-120.
- Tiga handler Esc berlapis (pemutar, teater, popup) bergantung pada `defaultPrevented`. NowPlaying.svelte:115; TheaterMode.svelte:421-437.
- Klik kanan menu bergantung pada `data-ctx` di pembungkus; tombol di dalamnya diabaikan kecuali `data-ctx-button`. lib/menu.ts:170-187.
- Trigger menu tersembunyi di dalam `<form>` harus `type="button"`; baris palet/saran membutuhkan `data-menu` agar dialog tak menutup saat memilih. TrackMenu.svelte:234-238; CommandPalette.svelte:42-45,122-127.
- Palet menutup sendiri saat dialog tambah-playlist/bagikan terbuka (lapisan z). CommandPalette.svelte:71-78,119-121.
- `blockStrayDrag` membatalkan semua drag tanpa `draggable="true"`; `blockForeignDrag` hanya meloloskan MIME `application/x-limusic*`. layout:325-328; lib/dnd.ts.
- Saat `link.remote`: volume, tempo, timer, karaoke, FX disembunyikan. Semua ukuran stage/rel/dock/mini harus mengulang syarat ini. PlayerBar.svelte:502,547; PlayerOverflow.svelte:43,67.
- Saat `lt.role==='guest'`: tak ada edit antrean; tempo terkunci di room. QueueList.svelte:36-37; SpeedPicker.svelte:22.
- File lokal: sembunyikan suka, komentar (tab harus pindah), bagikan, radio, unduh. layout:173-184.
- Player bar hanya ada saat `playback.now`; stage kosong (belum ada lagu / antrean habis) belum didesain. Antrean habis juga menutup teater. layout:410,440-443.
- Jendela minimum 640×620 (tauri.conf.json:20): stage 38% ≈ 243px dan kapsul penuh tidak muat; perlu titik rel otomatis. Kini volume hilang <md, hati pindah ke menu <lg, kolom teater hilang <64rem.
- Variabel `--rail`/`--sidebar-w`/`--np-left` dan CSS `[data-nav-rail]`, `[data-player-bar]` di routes/layout.css:373-470,1598-1660 mengatur posisi overlay; hapus bersamaan dengan komponennya.
- Jendela mini dan lirik melayang adalah SPA yang sama, store terpisah: setelan (mis. terjemahan) harus diminta sendiri. MiniPlayer.svelte:55-61; FloatingLyrics.svelte:19-25; layout:224-255.
