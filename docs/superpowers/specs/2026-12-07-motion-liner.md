# Motion: patah-patah lirik, gaya Liner, teater (riset + desain, 2026-12-07)

Path UI relatif ke `ui/src/`. B = `/mnt/second-brain-projects/liner`. Belum ada pengukuran frame; semua dari baca kode, log, dan `/proc`.

## 0. Lisensi B
`B/LICENSE` pasal 4b-4c melarang menyalin kode, mekanik sinkron lirik, shader, dan "distinctive UI designs" ke aplikasi lain. Keputusan: **tidak ada kode B yang disalin**; hanya perilaku generik (kurva, urutan, kondisi berhenti) dengan implementasi dan angka sendiri. Pasal itu juga menyebut desain UI, jadi jangan meniru tampilan khas B (ring + flash berwarna, scene orb) secara persis. Mesin lirik B, `@braccato/core`, berlisensi MIT sendiri.

## A. Akar masalah "scroll patah-patah, beberapa menit lalu normal"

### Pasti terjadi (dari kode)
- **A1. Sweep per kata sengaja dimatikan saat user menggulir.** `lib/components/LyricsView.svelte:474` (`browsing` membatalkan jam rAF), berlaku sampai 3 dtk setelah scroll terakhir (`:293`, `:303`). Highlight lalu melangkah ~4x/detik (posisi mpv). Sekaligus blur 11 baris dilepas (`:560`) dan transisi semua baris dimatikan (`:508`): satu recalc besar di awal scroll, satu lagi saat kembali. Ini "patah saat scroll", tetapi hanya berdurasi detik, bukan menit.
- **A2. Auto-scroll lirik membekukan wave/spectrum.** `glide()` memanggil `box.scrollTo` (`LyricsView.svelte:400`); event `scroll` itu ditangkap `lib/scrolling.ts` (capture di `document`), sehingga `scrolling()` benar 150 ms **di setiap pergantian baris**. Akibat: `Spectrum.svelte:89`, `M3SeekWave.svelte:145`, `CoverLyric.svelte:72` tersendat tiap baris. Penyebab langsung "wave aneh".

### Hipotesis untuk bagian "beberapa menit" (berperingkat, belum terbukti)
| # | Hipotesis | Bukti yang ada | Cara membuktikan |
|---|---|---|---|
| H1 | Tekanan memori/swap dan beban luar (build, easyeffects, scrcpy) | saat diperiksa: swap 3,9/7,5 GB, WebKitWebProcess 120 MB di swap, app 140 MB di swap; `rustc` 99% CPU (build sedang jalan) | saat gejala: `cat /proc/pressure/{memory,cpu,io}` + `vmstat 1` (si/so) + `ps -eo pcpu,rss,args --sort=-pcpu \| head`. Terbukti bila `some avg10` > 10 atau si/so > 0 dan hilang bersama gejala |
| H2 | Masa awal sesi: webview tersembunyi BotGuard/cipher dan badai retry | log: retry InnerTube + `rustypipe_botguard` berulang 07:56-07:59; re-roll 08:11; "torn down (idle)" baru 08:22; webhealth menit 17 menunjukkan web process kedua (204 MB) | catat jam gejala; `pidstat -p <pid web> 1`; bandingkan sebelum/sesudah baris "torn down" |
| H3 | Cache audio: `playcache::resume` 30 dtk setelah start (`src-tauri/src/offline.rs:134-136`) + unduhan tiap lagu (`state.rs:3990`), lalu lirik + terjemahan | worker berurutan, `audio-longcache` 1,0 GB; log "long-term cache fetch skipped" | jalankan dengan setelan mode offline (mematikan resume/unduhan); `iotop -o`; hitung baris `pending_cache` |
| H4 | `offline::sync` tiap 15 menit (`offline.rs:126`) + thumbcache | hanya 3 playlist, "changed=3 of=3" **setiap kali** (pembandingan selalu beda, menulis ulang; bug kecil) | cocokkan jam gejala dengan baris "offline: playlists compared"; selesai dalam detik, jadi kecil kemungkinannya |
| H5 | Rendering CPU pada build lama | `/dev/nvidiactl` basi masih ada; sebelum f97ccec3 ini memaksa CPU painting | **sudah tidak berlaku** pada proses yang berjalan: ada thread `SkiaGPUWorker`, tanpa `WEBKIT_SKIA_*`, fd `/dev/dri` terbuka. Cek ulang `webkit://gpu`. Premis "rendering CPU" perlu dikoreksi |

Dikesampingkan: Db mengunci thread utama (command sinkron yang menyentuh Db hanya statistik/riwayat/playlist_index/diagnostics, bukan jalur lirik); listener/animasi menumpuk (`ui health anims=0`, DOM 800-5000, unsubscribe ada); analisis karaoke/loudness (tak ada jejak di log aktif).

**Alat ukur (sekali pakai, di inspector):** rAF yang mencatat `{t, dt}` bila `dt > 25 ms` + jumlah `document.getAnimations()`; sandingkan stempel waktunya dengan `limusic.log` dan PSI. Tanpa ini H1-H4 tetap dugaan.

## B. Liner vs Limusic
| Perilaku | Liner (B) | Limusic sekarang |
|---|---|---|
| Scroll baris | braccato `dist/engine.js:57-62`: 750 ms + ln(n+2)*80 + (n+1)*20; posisi 0,37 (`:83`) | **sama** (`lib/lyricmotion.ts:69-85`). Tidak perlu diubah |
| Lead | `dist/styles/variables.css`: scroll 0,5 s, teks 0,115 s, per kata 0,150 s | scroll 500 ms; sweep tanpa lead |
| Setelah user scroll | `engine.js:26-27`: lanjut 25 s (5 s pasif); sweep tetap jalan | 3 s; sweep mati |
| Skala baris | `variables.css`: 0,95 -> 1, 166 ms (`:70`) ; drawer `src/app/globals.css:352-395`: 0,96 -> 1,03, 320 ms (0.22,1,0.36,1), opacity 0,35 -> 1 | 0,96 -> 1,03, 320 ms masuk / 700 ms keluar; opacity 45/85/70 |
| Highlight kata | fade-in 0,33 s, fade-out 0,5 s (`variables.css`) | warna langsung lepas saat baris selesai |
| Jeda instrumental | gelombang SVG terisi sesuai durasi, osilasi 1,25 s ease-in-out (`instrumental.css:40-88`); titik 0,8 s naik 4 px (`globals.css:340-350`) | ikon not berdenyut (`LyricsView.svelte:602`) |
| Visualizer | `visualizer/vizMath.ts:38-48`: attack 0,55-0,6 / decay 0,14 per frame, puncak jatuh 0,006; difusi antar bar; morph 480 ms | bars tanpa smoothing, digambar hanya saat event IPC (~33 ms, jitter); radial hanya decay 0,82 |
| Loop visual | satu ticker (`ambient/visualTicker.ts`), fps per tier, mati saat jendela tersembunyi | loop terpisah per komponen |
| Latar hidup | `ambient/AmbientBackground.tsx:17,60-125`: canvas 0,3x/0,22x/0,15x, 30 fps, blur 2D di canvas kecil, drift sin/cos (`scenes.ts:69-70`, periode ~50-70 s), warna lagu baru meluncur ~1,2 s, jeda = 0,35x kecepatan | wash buram 160 px sekali per lagu (`artroom.svelte.ts`) + mesh gradien, **diam**, crossfade 700 ms |
| Masuk layar penuh | `navigation/ui/FullscreenBurst.tsx:33-36,116-135`: disc `scale` 0->1 640 ms (0.3,0.1,0.1,1), ring, flash 460 ms; isi dipasang di 230 ms; tutup 1,45x lebih cepat | `clip-path` 420 ms pada seluruh section (`TheaterMode.svelte:113-120`): repaint seluruh layar tiap frame; tutup fade 120 ms |
| F1 | `globals.css:729-731`: opacity + scale 0,97, keluar 180 / masuk 260 ms; layar lirik: FLIP 360 ms, kolom kiri geser 56 px (`:764-780`) | sudah punya FLIP 360 ms + chrome geser 16 px berurutan (`TheaterMode.svelte:224`, blok style) |

## C. Desain (hanya transform/opacity; canvas kecil)

### C1. Lirik (`LyricsView.svelte`, `lyricmotion.ts`)
- Jam sweep **tetap jalan saat browsing**; biaya hanya gradien satu baris aktif. Cabut `|| browsing` di `:474`. Ukur ulang; bila scroll jadi berat, turunkan ke 30 Hz, bukan 4 Hz.
- `glide()` tidak boleh dihitung sebagai scroll: ekspor `selfScroll()` dari `scrolling.ts` yang mengabaikan event 1 frame berikutnya; panggil sebelum `scrollTo` (`:400`).
- Blur baris: tetap statis, jangan di-toggle saat browsing (biarkan redup lewat opacity saja bila A/B menunjukkan lebih murah). Transisi `filter` per kata (`transition-[filter] duration-700`) dihapus.
- Kembali dari browsing: 5 s (bukan 3), glide yang sama.
- Baris aktif: 0,96 -> 1,03 dengan 320 ms dipertahankan; keluar 500 ms (bukan 700) supaya baris lama tidak "menyeret". Baris lampau opacity 35-45, berikutnya 60.
- Bounce: hanya satu, pada baris yang baru aktif lewat kurva `cubic-bezier(0.34,1.3,0.64,1)` di `scale`. Tidak ada bounce lain.
- Jeda instrumental: 3 titik, `translate` -4 px 0,8 s, jeda 0,12 s antar titik, `opacity` terisi per sepertiga durasi jeda. Tanpa animasi path SVG `d`.

### C2. Wave dan spectrum
- `Spectrum.svelte`: simpan target dari event; satu rAF menggambar 30 fps (tiap frame kedua) dengan smoothing berbasis waktu: `v += (target - v) * (1 - exp(-dt/τ))`, τ naik 40 ms, turun 180 ms. Berhenti saat semua < 0,5 px atau tak terlihat. Radial: bass memakai nilai yang sudah dihaluskan; batasi radius disc 0,7-0,95 r0.
- `M3SeekWave.svelte`: ganti `GAP` 24 fps (pola 2/3 frame = judder) dengan 30 fps rata; panjang gelombang dan amplitudo tetap.
- `scrolling()` tetap dipakai untuk scroll user saja.

### C3. Latar hidup teater (`TheaterMode.svelte`, `artroom.svelte.ts`)
- Pakai bitmap wash 160 px yang sudah ada (blur sekali per lagu). **Tidak ada `filter` per frame, tidak perlu canvas animasi.**
- Dua `div` (ukuran 1/4 viewport, `scale(5)`, `will-change: transform`) berisi wash yang sama, opacity 0,55 dan 0,35; WAAPI `alternate infinite`: lapis 1 translate ±6% + scale 5->5,6 dalam 47 s; lapis 2 diputar 180°, arah lawan, 61 s. Compositor yang menggerakkan, nol JS.
- Bila terukur mahal (compositor harus mengkomposit layar penuh tiap vsync): ganti dengan canvas 192x108, `drawImage` dua kali, 24 fps, diregangkan CSS. Ukur dulu keduanya.
- Reaksi bass (opsional, tahap akhir): `opacity` satu lapis gradien 0->0,12 dari band bass, hanya bila spectrum sudah aktif.
- Berhenti: `animation.pause()` saat `!view.visible` (bukan hanya `visibilityState`), jeda lagu (playbackRate 0,35), `data-motion` calm/off atau reduced motion (diam), video tampil, cinema.
- Komentar "nothing full-screen animates" (`TheaterMode.svelte:28-35`) diperbarui; setelan "latar bergerak" bisa mematikan.

### C4. Teater masuk: luar vs dalam lingkaran
Ganti `clip-path` dengan **disc**: `div` bulat sewarna dominan cover, `scale` 0->1 dari titik klik (`from` yang sudah ada). Isi teater dipasang setelah disc menutup ~separuh layar.
| t (ms) | Luar lingkaran (aplikasi) | Dalam lingkaran |
|---|---|---|
| 0-520 | pembungkus app `scale` 1->0,96, opacity 1->0,6 (`+layout.svelte`) | disc scale 0->1, `cubic-bezier(.3,.1,.1,1)` |
| 0-420 | satu cincin tipis `scale` 0->1,04, opacity 0,6->0, lalu dicabut | - |
| 220-520 | - | section opacity 0->1; latar `scale` 1,08->1 |
| 240-640 | - | cover FLIP dari player (sudah ada, mulai 240) |
| 320-720 | - | header (turun 16 px), lirik (naik 24 px), antrean, dock (naik 24 px); jarak 50 ms |
Disc dan cincin dibuang di 720 ms. Tutup: kebalikan pada 1,45x (~360 ms), app kembali ke scale 1. Calm/off/reduced: fade 180 ms. Bila video native (lubang transparan): fade saja.

### C5. F1 "massive"
| Elemen | Hilang (mulai, durasi) | Kembali |
|---|---|---|
| header | 0, 220 ms, translate -100%, fade | 120, 320 |
| jam | 30, 220, translate x +64 px | 90, 320 |
| dock | 60, 260, translate +100% | 0, 360 |
| antrean | 0, 240, translate x +80 px, fade | 100, 320 |
| cover | 80, 520, FLIP ke posisi/ukuran baru, kurva (.34,1.2,.64,1) | 0, 480 |
| lirik | 140, 520, FLIP + scale 0,94->1 | 40, 480 |
| latar | 0, 700, scale 1->1,12 dan opacity wash +0,15 | kebalikan 500 |
| garis progres + petunjuk | 300, 700 (sudah ada) | langsung hilang |
Teks lirik yang membungkus ulang tidak bisa di-tween: sembunyikan dengan dip opacity 1->0,4->1 selama FLIP.

### C6. Anggaran per frame (target 60 Hz, 16,7 ms)
Sweep 1 baris <= 3 ms; spectrum 30 fps <= 2 ms; seek wave 30 fps <= 1 ms; latar compositor <= 2 ms; glide hanya baris terlihat (sudah). Transisi teater: tidak ada layout baru di tengah animasi (ukur semua dulu, lalu animasikan), `will-change` hanya selama animasi (kecuali dua lapis latar).

### Tidak bisa ditiru murah di WebKitGTK
- Blur/glow per baris dan per kata yang di-tween (`filter` transition, drop-shadow neon/glitch).
- Latar shader warp (Kawarp, WebGL; `webgl off` di app ini) dan blur 2D ulang 30 fps dengan scene prosedural.
- Wobble per huruf braccato dan animasi `d: path()` (repaint tiap frame; dukungan WebKit tak diandalkan).
- `backdrop-filter` kaca di atas latar bergerak.
- Morph antar mode visualizer: bisa, tapi tak sepadan (lewati).

## D. Rencana tugas (urut)
1. `lib/scrolling.ts` + `LyricsView.svelte`: `selfScroll()` (A2). Risiko kecil. Cek: `scrolling.check.ts` (self-scroll tidak menyalakan flag, scroll user menyalakan).
2. `LyricsView.svelte`: sweep tetap jalan saat browsing, 5 s, durasi keluar, hapus transisi filter (A1). Risiko: scroll lebih berat; ukur rAF `dt` p95 sebelum/sesudah.
3. `Spectrum.svelte`, `M3SeekWave.svelte`: smoothing + 30 fps (C2). Pisahkan fungsi smoothing ke `.ts` dengan `.check.ts`. Risiko: CPU idle naik; loop wajib berhenti saat diam.
4. `LyricsView.svelte` + `routes/layout.css`: titik instrumental, bounce baris aktif.
5. `TheaterMode.svelte` (+ `artroom.svelte.ts`): latar hidup (C3). Risiko: GPU/CPU konstan; ukur CPU web process diam 60 s, batas +5% satu core.
6. `TheaterMode.svelte`, `+layout.svelte`: disc masuk/keluar (C4). Risiko: overlay video native, `onintroend`/`pageCover`/`leave` bergantung pada transisi Svelte: pertahankan hook itu.
7. `TheaterMode.svelte`: F1 (C5). Risiko: fokus/`inert`, F1 ditekan berulang di tengah animasi.
8. Paralel dengan 1-2: jalankan alat ukur A saat user mengalami gejala; perbaikan H1-H4 hanya setelah terbukti. Sampingan: `offline.rs::store` "changed" selalu benar.

## Verifikasi
`cd ui && pnpm check && pnpm test` (setelah build deb selesai). Manual pada deb: putar lirik per kata, gulir 10 s (sweep mulus), perhatikan spectrum saat ganti baris, buka/tutup teater 10x, F1 beruntun, Gerak Tenang/Mati, minimize (CPU web process mendekati nol). `ui/perf/` (`renderprobe.py`, `framecost.py`) untuk angka frame.
