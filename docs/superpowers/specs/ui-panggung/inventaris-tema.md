# Inventaris tema, tampilan, dan dialog (redesain Lantun)

Path relatif ke `ui/src/` kecuali disebut lain. Status: **aman** / **sesuaikan** / **bentrok**. Diverifikasi lewat baca kode; tidak ada yang dijalankan.

## 1. Opsi yang mengubah tampilan atau tata letak

### Tema dan warna
| Opsi | Sekarang (file:line) | Dampak ke desain baru | Status |
|---|---|---|---|
| Palet Lantun (default, jade `--ph:172`) | lib/theme.svelte.ts:46; routes/layout.css:50-58 | Sudah jade. "Aksen jade" = default, bukan paksaan | aman |
| Senja, Samudra, Kopi, Gemerlap, Embun | layout.css:154-158 | Hanya ganti hue. Token baru (kaca, cahaya) harus dari `--ph/--hue/--primary`, jangan jade keras | aman |
| AMOLED (hitam, juga di mode terang) | layout.css:165-197; theme.svelte.ts:587 | Kaca di atas #000 tak terlihat; cahaya sampul merusak "hitam total". Usul: Kaca = permukaan hitam opak + border, cahaya redup/mati | bentrok |
| Mono | layout.css:201-274; theme.svelte.ts:329; routes/+layout.svelte:189 | Aksen jade dan custom mati. Gambar di-grayscale lewat `img, video, [style*='background-image']`: cahaya/vinil yang digambar lewat class CSS akan tetap berwarna | sesuaikan |
| Material You (tema) | layout.css:276-364; theme.svelte.ts:300,577 | Jadi skema warna saja. Gaya M3 (bentuk tombol morph, switch, slider) ternyata berlaku di SEMUA tema (layout.css:366-700), bertabrakan dengan gaya iOS | bentrok |
| Aksen custom (swatch + picker) | AppearanceSettings.svelte:604-687; theme.svelte.ts:329 | Menimpa jade. Harus tetap menang. Kontras teks di atas kaca tidak dijamin `onAccent` | aman |
| Hue latar (default dan material saja) | AppearanceSettings.svelte:374-389, 689 | Ikut ke kaca bila kaca dibuat dari `--background/--popover` | aman |
| Mode terang/gelap/sistem | AppearanceSettings.svelte:585; AccountMenu.svelte:277; routes/+layout.svelte:335 (`<ModeWatcher />` tanpa default = sistem) | "Dark-first" tidak boleh menghapus mode terang. Kaca, cahaya, vinil perlu varian terang | butuh keputusan (default gelap?) / sesuaikan |
| Warna mengikuti sampul (eksperimental) | theme.svelte.ts:174, 540-620; layout.css:754-775 | Mengganti aksen jade dan isi permukaan. Terpisah dari "cahaya sampul" (artroom), keduanya bisa aktif. Jangan tambah teks/border ke daftar tint (#217) | sesuaikan |
| Matugen (tema sistem) | theme.svelte.ts:627-660; SettingsDialog tidak terlibat; src-tauri/src/matugen.rs; docs/matugen-template.css | CSS pengguna mengisi token lama saja. Token baru wajib turunan `var(--popover/--primary/...)`, kalau tidak Matugen tidak mewarnainya | sesuaikan |
| Samakan dengan perangkat lain | AppearanceSettings.svelte:358, 758; theme.svelte.ts:367-410 | Mengirim id tema, aksen, hue, radius_px, nama font ke aplikasi ponsel. Jangan ganti id tema/label font | aman |

### Tampilan antarmuka
| Opsi | Sekarang (file:line) | Dampak ke desain baru | Status |
|---|---|---|---|
| Kebulatan sudut (0-24px) | AppearanceSettings.svelte:408, 712; theme.svelte.ts:333 | Banyak aturan hardcode radius (layout.css:366-700, 1600+), slider tak menyentuhnya. Kapsul tetap pil; radius berlaku untuk kartu/panel/dialog | sesuaikan |
| Skala UI 50-175% (Ctrl +/-/0, ctrl+scroll) | lib/zoom.svelte.ts:14; AppearanceSettings.svelte:726 | minWidth 640 (src-tauri/tauri.conf.json:20) / 1.75 = ±366px CSS. Kapsul + panggung kiri wajib punya urutan lipat | sesuaikan |
| Ikon aplikasi (PNG sendiri) | AppearanceSettings.svelte:237, 419; lib/appicon.svelte.ts; Titlebar.svelte:~150 | Logo di kapsul harus `appIcon.src`, bukan `LogoMark` seperti Sidebar | sesuaikan |
| Font antarmuka / judul (7 bawaan + Sistem + nama ketik) | theme.svelte.ts:70; AppearanceSettings.svelte:164-220, 334-335 | Google Sans sudah default (layout.css:95-96). Pilihan pengguna harus tetap menimpa; lebar label kapsul berubah per font | aman |
| Font dari file | AppearanceSettings.svelte:221, 451; theme.svelte.ts:~430-500 | Sama seperti di atas | aman |
| Reset tema | AppearanceSettings.svelte:259 | Putuskan apakah "Kaca" ikut reset (sekarang reset hanya custom warna/radius/font) | sesuaikan |
| Pratinjau mini (ThemeMock) | lib/components/ThemeMock.svelte:256-330 | Menggambar sidebar + player bar lama. Harus digambar ulang | bentrok |
| Blur header playlist | AppearanceSettings.svelte:424; routes/playlist/[id]/+page.svelte:295,1253 | Opsional, default mati. Bertentangan tipis dengan "konten datar", biarkan | aman |
| Pil "Sedang diputar" | AppearanceSettings.svelte:429; QueueList.svelte:411; playlist/[id]:1526 | Elemen melayang, kandidat kaca | aman |
| Beranda: urutan, sembunyikan, ukuran kartu | HomeLayoutDialog.svelte; lib/personal.ts:73,153; dibuka routes/+page.svelte:405,507 | Lebar Beranda berkurang oleh panggung kiri; cek ukuran kartu besar | aman |
| Lebar/lipat sidebar | Sidebar.svelte:145-205; lib/webprefs.ts (`sidebar_collapsed`, `sidebar_width`) | Tak bermakna. Hapus juga dari WEB_PREF_KEYS | bentrok |
| Kolom daftar lagu, urutan playlist | TrackColumns.svelte:17; webprefs.ts | Cek kolom pada lebar konten baru | aman |
| Bahasa (30 locale) | SettingsDialog tab general; lib/locales/ | Label nav teks di kapsul bisa meluap (de, ru, ml). Perlu mode ikon | sesuaikan |

### Tampilan pemutar (tab `player`)
| Opsi | Sekarang (file:line) | Dampak ke desain baru | Status |
|---|---|---|---|
| Pemutar klasik | theme.svelte.ts:152; AppearanceSettings.svelte:464; NowPlaying.svelte:78,96 | Tata letak kedua di dalam tampilan pemutar. Panggung kiri tetap membuatnya tak jelas maknanya | bentrok (keputusan) |
| Baris lirik di bawah sampul + romanisasi | theme.svelte.ts:155,159; NowPlaying.svelte:619; CoverLyric.svelte:118 | Masuk panggung kiri. Sekarang dinonaktifkan saat klasik | aman |
| Album dan tahun | theme.svelte.ts:161; NowPlaying.svelte:668 | Masuk panggung kiri | aman |
| Buka pemutar saat mulai putar | theme.svelte.ts:169; player.svelte.ts:446 | Panggung selalu terlihat, jadi tak bermakna kecuali masih ada tampilan pemutar penuh | bentrok (keputusan) |
| Klik area kosong buka/tutup pemutar | theme.svelte.ts:172; PlayerBar.svelte:192; NowPlaying.svelte:88 | Player bar hilang | bentrok |
| Pemutar bertab (antrean/lirik/komentar di dalam) | theme.svelte.ts:167; NowPlaying.svelte:74; routes/+layout.svelte:162 | Harus tetap ada dua mode: tab di pemutar vs panel melayang. Tombolnya sekarang di PlayerBar, state di +layout | sesuaikan |
| Latar dari sampul | theme.svelte.ts:133; NowPlaying.svelte:549,766; TheaterMode.svelte:794 | Sakelar paling pas untuk "cahaya sampul" di panggung | aman |
| Gaya latar (auto/aurora/orbs/blobs/pulse/mesh/cover/off) + intensitas, kecepatan, ukuran | theme.svelte.ts:203; scenes.ts; BackdropStyle.svelte; NowPlaying.svelte:542; TheaterMode.svelte:786; siklus di TheaterMode header | Scene = canvas bergerak. Di bawah kaca = blur dihitung ulang tiap frame. Putuskan: berlaku di panggung kiri atau hanya pemutar penuh/teater | butuh keputusan / sesuaikan |
| Efek baris lirik (none/focus/pop/wave/glitch/glow/neon) | theme.svelte.ts:205; layout.css:~1840-1870 | Tidak tergantung tata letak. `focus` memakai blur | aman |
| Jam teater (sisi, format) | theme.svelte.ts:181; TheaterClock.svelte | Hanya teater | aman |
| Kolom lirik/antrean teater | theme.svelte.ts:176; TheaterMode.svelte:513 | Hanya teater | aman |
| Tampilan lirik (enhanced, per kata, sebaris, gaya, animasi, kekuatan, glow) | theme.svelte.ts:119,193-200; EnhancedLyricsSettings.svelte; wordstyle.ts; SettingsDialog tab lyricslook (~1362) | Tidak tergantung tata letak | aman |
| Ukuran lirik, romanisasi, terjemahan | LyricsView.svelte:7-30 | Tetap | aman |

### Gerak dan jendela
| Opsi | Sekarang (file:line) | Dampak ke desain baru | Status |
|---|---|---|---|
| Gerak penuh/tenang/mati + reduced-motion OS | theme.svelte.ts:185,212-232; layout.css:1497-1520 | Vinil berputar harus berhenti saat jeda, tenang/mati, jendela tersembunyi | sesuaikan |
| Frame lirik mulus | theme.svelte.ts:187; lib/frames.ts:11 | Tetap | aman |
| Efek teater | theme.svelte.ts:189; TheaterMode.svelte:612 | Tetap | aman |
| Sampul hidup (drift) | theme.svelte.ts:191; NowPlaying.svelte:601; MiniPlayer.svelte:159; layout.css:~1784-1800 | Sampul bergeser sementara vinil mengintip; ditambah `.cover-rest` scale .93 saat jeda (layout.css ~1670). Gerakkan vinil+sampul sebagai satu grup | sesuaikan |
| Bilah judul sistem | SettingsDialog.svelte:835-845,~1478; win.svelte.ts | Kapsul tanpa tombol jendela saat `win.chrome != 'off'`; macOS `overlay` perlu inset 70/zoom (Titlebar.svelte:131) | sesuaikan |
| Susunan tombol min/maks (GNOME) | win.svelte.ts:~65-72; Titlebar.svelte:236-275 | Kapsul harus menghormati `win.minimize/maximize` | sesuaikan |
| Tray saat tutup, autostart, mulai terkecil | SettingsDialog.svelte:~1442-1475 | Tak memengaruhi desain | aman |
| Mini player (penuh/ringkas) dan lirik mengambang | MiniPlayer.svelte; FloatingLyrics.svelte; Titlebar.svelte:213; PlayerOverflow.svelte:56 | Jendela terpisah, ikut token tema; lirik mengambang sengaja bebas tema | aman (tombol pembuka perlu tempat) |

### Setelan baru "Kaca: Penuh / Ringan / Mati"
Belum ada. Tambah `appearance.glass` (theme.svelte.ts:131), validasi muat di `initTheme` (dekat :725), atribut `data-glass` di `applyMotion` (:220, dan kondisi pemicu di `setAppearance` :215). Cadangan otomatis ikut (kunci `appearance`); sinkron perangkat tidak (LinkLook). Perlu string locale dan entri lib/settings-search.ts.

## 2. Dialog, overlay, toast, banner

Grup pengaturan **sudah enam** (account, player, interface, integrations, application, help) dengan 21 tab: SettingsDialog.svelte:122-131. Tidak perlu regrouping.

| Tab pengaturan | Isi utama / dialog dari dalamnya |
|---|---|
| account, contributing | sign in/out, ganti/tambah akun, pemilih channel, riwayat; akun Lantun, LyricsDraftsDialog (:1713, menutup lalu membuka lagi Settings) |
| audio, queue, video, lyrics, karaoke, hotkeys | playback, blokir artis, Groq, engine karaoke, hotkey global |
| themes, layout, player, lyricslook, motion | tabel 1 (AppearanceSettings, EnhancedLyricsSettings) |
| discord, scrobbling, devices | DiscordSettings, ScrobbleSettings, DevicesSettings (ada dialog sendiri) |
| general, data, network | bahasa, sistem; unduhan, OfflineReady (:1495), penyimpanan, AutomaticBackup, tombol backup; proxy |
| help, about | tombol pintasan (:1597), laporan; update, Changelog inline (:2096) |

| Dialog/overlay | Dibuka dari (file:line) | Tempat baru | Status |
|---|---|---|---|
| Settings | Sidebar.svelte:459; Titlebar.svelte:117; TrackMenu.svelte:440; DevicePicker.svelte:44; LyricsSourcePicker.svelte:341; player.svelte.ts:351; limusic.svelte.ts:132 (toast) | Ikon gir kapsul; jalur `settingsFocus` tetap | ada |
| Menu akun (akun, ganti channel, keluar, masuk, terang/gelap, Discord komunitas, konfirmasi hapus akun) | Sidebar.svelte:471 → AccountMenu.svelte:135-320 | Avatar kapsul (popover harus membuka ke bawah) | ada |
| Masuk Google | AccountMenu.svelte:266; SettingsDialog.svelte:1883,1901 | Avatar + Settings | ada |
| Masuk akun Lantun (lirik) | LimusicAccountSettings.svelte:231 | Settings > contributing | ada |
| ChannelPicker | AccountMenu.svelte:91; SettingsDialog ~1893; otomatis player.svelte.ts:2358,2473 | Sama | ada |
| Listen Together | Titlebar.svelte:195 (hanya saat di room), :297 (menu ⋯); LinkDialog.svelte:132 | Tombol kapsul, dengan penanda saat aktif | ada |
| LinkDialog (buka tautan) + dialog undangan kolaborasi | Titlebar.svelte:293 (satu-satunya tombol); argumen CLI/deep link LinkDialog.svelte:165-180 | Tidak ada di daftar kapsul. Opsi: palet pencarian | perlu tempat |
| Muat ulang halaman | Titlebar.svelte:301; F5 shortcuts.ts | Palet atau menu avatar | perlu tempat |
| Sakelar Discord RPC, Last.fm (sambung/status/putus) | Titlebar.svelte:306-330 | Settings sudah punya; pintasan cepat hilang | butuh keputusan |
| Tombol mode teater | Titlebar.svelte:204; NowPlaying.svelte:722,845; F/T | Panggung kiri | perlu tempat |
| Tombol mini player | Titlebar.svelte:213 (satu-satunya) | Panggung kiri atau dekat tombol jendela | perlu tempat |
| Back/forward, chip "salinan offline" | Titlebar.svelte:53-60,160-188 | Kapsul; chip offline tak disebut di rancangan | perlu tempat (chip) |
| Palet perintah/pencarian | Sidebar.svelte:243; Ctrl+K shortcuts.ts:156 | Kotak cari kapsul | ada |
| Bantuan pintasan | Ctrl+H/tombol bantuan shortcuts.ts:137; SettingsDialog ~1910 | Sama | ada |
| Import (Spotify/CSV) | routes/library/+page.svelte:145,212; drop berkas +layout; tautan import.svelte.ts:144 | Sama | ada |
| Pil progres impor (buka ulang dialog) | Sidebar.svelte:137-141, 268-285 | Kapsul/Pustaka; tanpa ini impor latar tak bisa dibuka lagi | perlu tempat |
| Daftar playlist, pin, putar, menu ⋯/klik kanan, buat playlist | Sidebar.svelte:290-455 | Pustaka (sudah ada buat: library/+page.svelte:218). Akses cepat hilang | butuh keputusan |
| NewPlaylist | Sidebar.svelte:299,443; library:218; AddToPlaylist.svelte:129; recap/SlideOutro.svelte:79 | Pustaka | ada |
| AddToPlaylist (overlay z-49) | PlayerBar.svelte:320,343; banyak daftar lagu; NowPlaying; Teater | Panggung kiri + menu lagu | ada (tombol panggung) |
| Menu lagu ⋮ (+ klik kanan sampul/judul) | PlayerBar.svelte:215 (`data-ctx`), :338 | Panggung kiri | perlu tempat |
| Share | TrackMenu.svelte:417; PlaylistMenu.svelte:338; artist:353; album:477; playlist:1619 | Sama | ada |
| Panel tempo/pitch/reverb | PlayerBar.svelte:552; PlayerOverflow.svelte:44; TrackMenu.svelte:449 | Panggung; posisi dan klik-luar bergantung `[data-player-bar]` (TempoPitchDialog.svelte:95,120-132) | perlu tempat |
| SpeedPicker (episode), sleep timer (menu + indikator), device picker | PlayerBar.svelte:355, 563, 544; PlayerOverflow.svelte:68-90 | Panggung | perlu tempat |
| Menu "..." (audio, lirik mengambang, komentar) | PlayerBar.svelte:591 → PlayerOverflow.svelte | Panggung | perlu tempat |
| Panel antrean / lirik / komentar | PlayerBar.svelte:569-600; state di routes/+layout.svelte:~140-180, 397-440 | Tombol di panggung | perlu tempat |
| Buka/tutup pemutar penuh (chevron, Ctrl+E) | PlayerBar.svelte:606, 193 | Apakah panggung menggantikan NowPlaying, atau tetap bisa diperbesar | butuh keputusan |
| Transport: suka, acak, sebelumnya/berikutnya (tahan = fade skip), ±15 dtk, ulang, seek gelombang M3, LIVE, volume+mute+scroll, ∞/disarankan/offline, klik judul → album, artis | PlayerBar.svelte:200-540 | Panggung kiri; perlu keadaan saat tak ada lagu dan saat lebar sempit | perlu tempat |
| Recap (overlay) + popup Recap | routes/stats:307; RecapPopup.svelte:82 (di routes/+page.svelte:554, `bottom-24/6`) | Statistik; popup geser ulang | sesuaikan |
| Karaoke setup | otomatis `karaokeConsent.open` KaraokeSetupDialog.svelte:59 | Sama | ada |
| Backup / restore | SettingsDialog ~1765,1774 (`ui.backupMode`) | Sama | ada |
| LinkSharePrompt | otomatis `link.prompt` | Sama | ada |
| EditPlaylist, HeadphoneDialog, HomeLayoutDialog | playlist/[id]:1678; audio/+page.svelte:808; +page.svelte:571 | Sama | ada |
| Banner update | routes/+layout.svelte:510 (`bottom-24`); tab about | Jangkar ulang (tak ada player bar) | sesuaikan |
| Toast | routes/+layout.svelte:543 (`bottom-40`) | Jangkar ulang; kandidat kaca | sesuaikan |
| Banner pemulihan crash | routes/+layout.svelte:471 (`bottom-56`) | Jangkar ulang | sesuaikan |
| "Siap offline" | OfflineReady di SettingsDialog.svelte:1495 (inline) | Sama | ada |
| Changelog | SettingsDialog about (inline, bukan popup) | Sama | ada |
| Notices | LimusicNotice inline (routes/review, lyrics-editor); toast catatan limusic.svelte.ts:~125 | Sama | ada |

## Jebakan

- **Kaca vs performa**: `backdrop-filter` dilarang di repo karena WebKitGTK menghitung ulang tiap repaint (docs/UI-PERFORMANCE.md:116, :294, :317; layout.css ~1810). Kapsul di atas konten yang bergulir = kasus terburuk. Di Linux, "Penuh" sebaiknya tetap tanpa blur live (latar pra-blur dari artroom.svelte.ts + tint + highlight), atau blur hanya pada popover kecil. Perlu diukur di WebKitGTK.
- Video Linux digambar mpv DI BAWAH halaman (routes/+layout.svelte ~360-372, `data-video-hole`): blur tak bisa membaca videonya, dan panggung kiri permanen tidak boleh mengecat di atas lubang. `VideoSurface` harus tetap terpasang (+layout.svelte ~395).
- `filter` pada leluhur (Mono, `.living-cover`, blur) membatasi apa yang dilihat `backdrop-filter`.
- Aturan bentuk M3 berlaku global (layout.css:366 header, :373 nav rail, :425 player bar, :529 switch, :581 dialog, :645 button). Selektor `html [...]` menang atas utility Tailwind; ganti/hapus, jangan ditimpa.
- Shell lama: `[data-app-shell]` dan wash radial aksen di `<main>` (layout.css:1603-1632) harus diganti, kalau tidak dobel dengan cahaya sampul. TheaterMode.svelte:135 mencari `[data-app-shell]`.
- NowPlaying dan panel lirik diposisikan dari `--np-left`/`--rail` sidebar (NowPlaying.svelte:522; LyricsPanel.svelte:34; layout.css:1603-1615).
- Titlebar memegang efek samping: `watchLastfm`, `watchListenBrainz` (Titlebar.svelte:87-88), kedalaman riwayat (:53-60). Hilang diam-diam bila komponen dihapus.
- Drag jendela: hanya `<header data-tauri-drag-region>`; tombol jendela butuh `data-window-control` + `leaveWindow`; dialog memakai `onWindowChrome` (lib/utils.ts:18; dialog-content.svelte:51).
- Overlay dialog mulai di `top-9` (tinggi titlebar lama): ui/dialog/dialog-overlay.svelte:27. AddToPlaylist.svelte:144 dan ShareDialog.svelte:153 z-49 di bawah header z-50; teater z-40 dan header turun ke z-0 saat teater (Titlebar.svelte header class).
- Halaman di bawah pemutar/teater di-`display:none` (routes/+layout.svelte ~108-135, `pageCover`). Panggung permanen tidak boleh ikut memicu ini.
- NowPlaying menutup diri saat navigasi (NowPlaying.svelte:85). Panggung permanen tidak boleh begitu.
- `webprefs.check.mjs` gagal bila kunci di WEB_PREF_KEYS tak lagi ditulis (`sidebar_*`).
- Jangan menulis variabel root per frame atau saat drag (restyle 160-200 ms, #217; AppearanceSettings.svelte:4-9). Warna cahaya sampul harus lewat style lokal elemen (seperti `room.*`), bukan `--*` di `<html>`.
- Pencarian pengaturan punya indeks sendiri (lib/settings-search.ts); baris yang dipindah/ditambah harus didaftarkan.
- Mini player dan lirik mengambang menjalankan SPA yang sama (routes/+layout.svelte ~345): CSS global baru ikut mengenai keduanya.
- Artwork tint dan cahaya sampul dihentikan saat jendela tersembunyi (theme.svelte.ts `setUiVisible`); vinil dan cahaya baru harus ikut.
