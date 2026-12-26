# Audit Lantun, 25 Desember 2026

Cabang `feat/latar-video-hujan` beserta perubahan yang belum di-commit. Audit baca saja: tidak ada kode sumber yang diubah.

Tanda di tiap temuan:
- **Diukur**: dijalankan dan ada angkanya.
- **Dibaca**: dipastikan dari jalur kode, tidak dijalankan.
- **Belum dipastikan**: dugaan yang masih perlu dibuktikan.

## 1. Nilai

| Bidang | Nilai | Alasan |
|---|---|---|
| Animasi dan gerak | 8 | Token durasi dan kurva rapi, buka-tutup bisa dibalik di tengah jalan. Namun 20 transisi mengabaikan setelan Motion. |
| Presisi visual | 7,5 | Umumnya rapi. Kartu rak bergeser 8 px dari judulnya, dua tombol kanan atas beda ukuran. |
| Konsistensi UI/UX | 7 | Menu dan toast seragam. Tiga dialog buatan tangan berperilaku lain dari dialog lainnya. |
| Kaca dan kedalaman | 7,5 | Terbaca sebagai satu sistem di gelap. Aturan "tanpa blur layar penuh" dilanggar di WebKitGTK. |
| Tipografi | 7 | Hierarki jelas, tetapi ada 22 ukuran huruf lepas, termasuk 9 dan 10 px. |
| Kecocokan dengan OS | 6 | Bingkai jendela, zoom, dan tray matang. Kontras tinggi Windows dan tombol Spasi rusak. |
| Mesin audio dan DSP | 7,5 | Rancangan dan tesnya kuat. Tempo/pitch bisa melewati 0 dBFS, dan format keluaran terkunci di Linux. |
| Struktur kode | 7 | Komentar dan tes sangat baik. `state.rs` 9.645 baris dan `player.svelte.ts` 2.506 baris terlalu besar. |
| Bug logika | 7,5 | Balapan antartrek ditangani hati-hati. Ada celah di rating, volume saat crossfade, dan WebGL. |
| Fisika air | 8 | Persamaan gelombang, apung, dan kuras benar. Satu kesalahan fase alun saat air naik atau surut. |
| Performa | 6 | Tanpa hujan sangat ringan. Air penuh memakai 46% main thread di PC cepat. |
| Keamanan dan privasi | 8,5 | IPC dibatasi, proxy bertoken, unduhan diperiksa hash-nya, log disensor. |
| Terjemahan | 7,5 | 32 teks Indonesia hilang, satu panel hanya berbahasa Indonesia. |
| Rilis | 6 | Bit eksekusi skrip hilang di pohon kerja, dan rilis tidak menjalankan tes. |
| Keindahan keseluruhan | 8,5 | Tampilan gelap dengan hujan sangat berkarakter. Tema terang tampak pucat. |

## 2. Temuan, diurutkan menurut dampak

### Tinggi

**T1. Tempo dan pitch bisa pecah (clipping).** *Diukur.* `crates/player/src/lib.rs`, `lavfi_stretch` (sekitar baris 1815)
- Skenario: pitch +2 semitone atau tempo 1,25× pada master yang keras. Rubber Band menaikkan puncak, dan tidak ada limiter sesudahnya.
- Angka, sinyal uji sintetis yang sengaja keras (puncak 0,98): menjadi 2,11 (+6,5 dB, 22,8% sampel di atas 1,0) pada pitch 1,12, dan 2,06 (+6,3 dB) pada tempo 1,25. Ini kasus terburuk. Musik biasa belum diukur.
- Paling terdengar di volume mendekati penuh, karena volume mpv dikalikan sesudah rantai ini.
- Perbaikan: tambahkan `alimiter=limit=1:level=disabled:latency=1` tepat setelah Rubber Band. Jalur reverb sudah punya limiter sendiri.

**T2. Spasi tidak menekan tombol yang sedang difokus.** *Diukur.* `ui/src/lib/shortcuts.ts`, blok `e.key !== ' '`
- Skenario: Tab ke tombol Settings lalu Spasi. Dialog tidak terbuka, musik malah berhenti. Hal yang sama terjadi pada tab di dalam dialog Settings. Enter tetap bekerja, sakelar juga.
- Dampak: pengguna keyboard dan pembaca layar.
- Perbaikan: bila `e.target` ada di dalam `button, a[href], summary, [role=button], [role=tab], [role^=menuitem], [role=option]`, biarkan tombol itu yang menerima. Klik mouse sudah melepas fokus (`onFocus`), jadi Spasi setelah klik tetap menjeda musik.

**T3. Beban hujan dan air di atas semua halaman.** *Diukur di Edge, 1280×800, Beranda hampir kosong.* `RainGlass.svelte:690` (`look`), `submerge.ts:55`
- Main thread terpakai: 1,3% tanpa latar, 25,8% dengan genangan, 46,1% dengan air penuh.
- Sumbernya sekitar 2.050 `getBoundingClientRect` dan 650 `getComputedStyle` per detik.
- Dengan CPU diperlambat 6×, air penuh hanya 5,5 fps.
- Governor hanya menurunkan resolusi GL, bukan pekerjaan CPU ini. WebKitGTK belum diukur, tetapi dokumen proyek mencatat biaya layout di sana jauh lebih tinggi.
- Perbaikan: simpan hasil ukur, lalu ukur ulang hanya saat gulir, perubahan DOM, ubah ukuran, atau ganti baris lirik. Biarkan governor juga menurunkan frekuensi `look()` dan jumlah benda terapung. Gerakkan per kartu, bukan per anak elemen.

**T4. Permukaan air tersentak saat air naik atau surut.** *Diukur.* `ui/src/lib/flood.ts:19` (`swellAt`), dipanggil di `RainGlass.svelte:456`
- Fase dihitung sebagai `omega(k, depth) * t` dengan `t` jam mutlak. Saat kedalaman berubah, fase melompat sebesar `t × Δomega`, sehingga makin lama aplikasi menyala makin parah.
- Lompatan maksimum per frame: 2 px pada detik ke-5, 15 px pada menit ke-10, 17 px pada jam pertama. Normalnya 1,9 px. Kartu yang terapung ikut tersentak.
- Perbaikan: simpan fase tiap rangkaian gelombang dan tambah `omega(k, depth) * dt` setiap frame. Tambah tes di `flood.check.ts`: ubah kedalaman pada `t = 3600`, lompatan harus di bawah 3 px.

**T5. Kontras tinggi Windows menghilangkan sakelar.** *Diukur dengan emulasi `forced-colors`.* `ui/src/routes/layout.css` (tidak ada satu pun aturan `forced-colors`)
- Skenario: tema Kontras Windows aktif. Semua sakelar di Settings hilang total, dan pilihan aktif pada kontrol segmen tidak terlihat.
- Perbaikan: blok `@media (forced-colors: active)` yang memberi border `ButtonText` pada sakelar dan knopnya, `Highlight` untuk keadaan aktif, dan garis tepi pada `.slide-mark` serta slider.

**T6. Linux: format keluaran terkunci pada lagu pertama.** *Diukur dengan libmpv bawaan dan keluaran null. PipeWire asli belum diuji.* `crates/player/src/lib.rs:377` (`gapless-audio=yes`)
- Skenario: antrean berkas lokal dimulai dengan lagu mono 22 kHz, lalu lanjut sendiri ke lagu stereo 48 kHz. Keluaran tetap mono 22 kHz.
- Skip manual mengatur ulang format karena memanggil `stop`. Windows tidak terdampak: WASAPI shared tetap 48 kHz stereo.
- Perbaikan: `gapless-audio=weak`, ditambah tes bahwa laju dan jumlah kanal mengikuti lagu. Pastikan lagu dengan format sama tetap tanpa jeda.

**T7. Bit eksekusi enam skrip hilang di pohon kerja.** *Diukur dengan `git diff --summary`.*
- Berkas: `announce.sh`, `appdir-foreign-check.sh`, `fix-appdir-tls.sh`, `release.sh`, `rpm-fedora.sh`, `stream-health-local.sh`.
- Skenario: bila ikut ter-commit, `lantun-release.yml:655` menjalankan `scripts/fix-appdir-tls.sh` langsung dan gagal dengan "Permission denied". AppImage tidak terbit. Ini mengulang bug yang diperbaiki di `40dce645`.
- Perbaikan: jangan stage keenamnya. Jalankan `git config core.filemode false` di klon Windows ini.

### Sedang

**S1. Hujan mati permanen setelah GPU reset.** *Diukur.* `RainGlass.svelte:995-999`
- Setelah konteks WebGL hilang lalu dipulihkan, kanvas hujan tetap 0 dan latar menjadi sampul polos. Penyebab nyata: pembaruan driver, atau laptop bangun dari tidur.
- Perbaikan: dengarkan `webglcontextrestored` dan pasang ulang adegannya. Saat dilepas, panggil `WEBGL_lose_context.loseContext()` seperti di `Ambient.svelte`. Terapkan juga pada konteks kedua di `rainwater.ts`.

**S2. Suara hujan tetap berbunyi saat jendela disembunyikan.** *Dibaca.* `RainGlass.svelte:983-990`
- `sound.level(0)` hanya dipanggil di dalam `requestAnimationFrame`, yang berhenti saat dokumen tersembunyi.
- Perbaikan: jalankan dari `visibilitychange` dan `$effect` pada `view.visible`.

**S3. Tiga dialog buatan tangan tidak menahan keyboard.** *Diukur pada ShortcutPicker, dibaca pada dua lainnya.* `ShortcutPicker.svelte:32`, `ShareDialog.svelte:150`, `AddToPlaylist.svelte:142`
- Tidak ada `role="dialog"`, `aria-modal`, atau penahan fokus. Tab keluar ke tombol di belakangnya, panah kanan memajukan lagu, dan F membuka pemutar di balik dialog.
- Perbaikan: pindah ke `Dialog` bits-ui yang sudah dipakai dialog lain.

**S4. 74 dari 95 sakelar tidak punya nama sendiri.** *Dihitung dari kode; di tab Motion dipastikan lewat DOM.*
- Pembaca layar hanya mengucapkan "sakelar, mati". Sebagian mungkin dinamai oleh `<label>` di sekitarnya, jadi periksa satu per satu.
- Perbaikan: di komponen baris, beri judul sebuah `id` dan pasang `aria-labelledby` pada kontrolnya.

**S5. Volume melompat bila diubah saat crossfade.** *Dibaca.* `crates/player/src/lib.rs:1070`
- `set_volume` langsung memberi deck yang baru masuk volume penuh. Thread crossfade baru menimpanya paling lambat 50 ms kemudian, sehingga terdengar hentakan.
- Perbaikan: selama `fading`, cukup simpan nilainya. Biarkan ramp dan `finish_fade` yang menerapkannya, termasuk pada akhir normal.

**S6. Loudness lagu berikutnya terlambat pada perpindahan gapless.** *Sebagian diukur.* `crates/player/src/lib.rs:1118-1131`
- Awal lagu memakai gain lagu sebelumnya sampai event kembali, lalu seluruh rantai dibangun ulang. Lama jedanya belum dipastikan.
- Ganti gain 0,5 dB lewat `af set`: 2 dari 6 pergantian menghasilkan diskontinuitas kecil. Lewat `af-command`: 0.
- Perbaikan: satu filter tetap berlabel `@gain`, diubah dengan `af-command`. Komentar di kode sudah menyarankan ini.

**S7. Menilai lagu bisa mengenai lagu lain.** *Dibaca.* `ui/src/lib/player.svelte.ts:1447` dan `1473`
- `isNow` dihitung sebelum menunggu jaringan. Tekan tidak suka di detik terakhir: lagu berganti sendiri, jawaban datang, lalu lagu baru yang di-skip. Bila permintaan gagal, rating lagu lama menempel pada lagu baru.
- Perbaikan: hitung ulang `playback.now?.videoId === song.video_id` setelah `await`.

**S8. Tahan Next: volume kembali penuh sebelum lagu berganti.** *Dibaca.* `ui/src/lib/player.svelte.ts:1283`
- Volume dipulihkan dulu, baru `nextTrack` dipanggil. Dengan crossfade aktif, lagu lama tetap main selama tautan baru dicari, jadi ia terdengar keras lagi.
- Perubahan volume dan pergantian lagu selama 1,2 detik itu juga diabaikan, sehingga bisa skip dua kali.
- Perbaikan: panggil `nextTrack` lebih dulu, pulihkan volume saat lagu baru mulai. Batalkan bila lagu atau volume berubah.

**S9. Blur satu halaman penuh saat dialog terbuka, juga di Linux.** *Dibaca.* `layout.css:2884-2897`
- `filter: blur(6px) brightness(.88)` dipasang pada seluruh `[data-shell-row]` tanpa syarat `html.chromium`. Di bawahnya lirik terus digambar ulang. Aturan proyek sendiri melarang filter layar penuh di WebKitGTK.
- Perbaikan: batasi blur ke `html.chromium`. Di Linux cukup skala dan peredupan.

**S10. Mask pada rak yang digulir, semua mesin.** *Dibaca.* `layout.css:2453`, `Shelf.svelte:226`
- Bertentangan dengan aturan lirik beberapa baris di bawahnya: WebKitGTK menyangga elemen bermask pada setiap frame gulir. Komentarnya menyebut ini disengaja agar Linux sama dengan Windows, tetapi biayanya belum diukur.
- Perbaikan: ukur di Linux. Bila berat, batasi ke `html.chromium`.

**S11. Setelan Motion "Off" tidak mematikan 20 transisi.** *Dibaca.*
- Durasinya angka tetap, bukan `motionMs()`: `AddToPlaylist` 6, `ShareDialog` 2, `ShortcutPicker` 2, `TrackInfo` 2, `+layout` 2, serta satu di `Ambient`, `QueueList`, `RecapPopup`, `Shortcuts`, `TrackSelectionBar`, `+page`.
- Setelan kurangi gerak milik OS tetap dihormati.
- Perbaikan: bungkus durasinya dengan `motionMs()`.

**S12. "Check for updates" selalu menjawab "sudah terbaru".** *Dibaca.* `ui/src/lib/updater.svelte.ts:24,42`
- Pembaruan dimatikan, jadi tidak ada yang diperiksa, tetapi pengguna diberi tahu sudah terbaru.
- `tauri.conf.json:84`, `commands.rs:4397`, `release.sh:30`, dan `announce.sh:15` masih menunjuk `SimoHypers/limusic`. Bila tanda itu suatu hari dinyalakan, Lantun akan memasang aplikasi hulu.
- Perbaikan: tombol membuka halaman rilis Lantun, dan ganti endpoint sebelum fitur dinyalakan.

**S13. Panggilan mpv yang memblokir berjalan sambil memegang kunci.** *Dibaca.* `crates/player/src/lib.rs:842`, `1729-1760`
- Dengan reverb atau pitch aktif, setiap preload menyalakan satu mpv penguji hingga 2 detik sambil memegang kunci `af` dan `pending`. Play dan pause ikut menunggu.
- Fungsi ini juga dipanggil langsung di worker async Tokio.
- Perbaikan: ingat rantai yang sudah lolos uji, lepas `pending` sebelum menguji, dan pakai `spawn_blocking` di sisi `state.rs`.

**S14. Panel "Penerjemah lirik" hanya berbahasa Indonesia.** *Dibaca.* `GroqLyricsSettings.svelte:96` dan seterusnya
- Pengguna 34 bahasa lain melihat teks Indonesia. Sebaliknya, beberapa pesan Rust selalu berbahasa Inggris: `lib.rs:2201`, `state.rs:2857`, `state.rs:4614`, `commands.rs:3130`.
- Perbaikan: pindahkan ke berkas bahasa. Rust mengirim `code`, UI yang menerjemahkan.

### Rendah

- **R1.** 32 teks belum ada di `id.json`: cadangan otomatis, `try_native.*`, dan `settings.themes.match`. Sapaan juga campur: "Anda" di 189 teks, "kamu" di 25. *Dihitung.*
- **R2.** Rak album mulai di x=532, sedangkan judul dan rak daftar putar di x=524. Penyebabnya `p-2` pada `MediaCard.svelte:66`. *Diukur dari tangkapan layar.*
- **R3.** Tombol riwayat Beranda 36 px tanpa garis, tombol tata letak 38 px bergaris. *Diukur dari tangkapan layar.*
- **R4.** Kepala halaman album dan daftar putar memakai susunan serta bentuk tombol Play yang berbeda. *Dilihat.*
- **R5.** Tema terang: kolom cari menjadi lempeng abu gelap (`bg-black/20`, `Titlebar.svelte`), kontras teksnya 3,7:1. Batasnya 4,5:1. *Diukur.*
- **R6.** Kontras tab di atas hujan: "Comments" 4,1:1 di terang, "Queue" 3,9:1 di gelap. *Diukur.* Baris lirik yang jauh juga rendah, tetapi itu sengaja dipudarkan.
- **R7.** Lintasan slider volume hampir tak terlihat di atas hujan, di terang dan gelap. *Dilihat.*
- **R8.** Kartu Beranda berisi tombol di dalam `role="button"` (16 kasus). Pembaca layar bisa melewatkan tombol dalamnya. *Diukur.*
- **R9.** Menu titik tiga di titlebar memakai `role="menu"` tanpa navigasi panah. `Ctrl K` ditulis tetap, juga di macOS. *Dibaca.*
- **R10.** Gambar diam hujan (gerak dimatikan) tidak digambar ulang saat jendela diubah ukurannya, sehingga meregang. `RainGlass.svelte:1003-1009`. *Dibaca.*
- **R11.** Slider EQ yang melewati tepat 0 membangun ulang rantai (`eq.rs:183`). Tes tidak menemukan bunyi klik. *Diukur.*
- **R12.** `@lead` (potong hening awal) tetap terpasang setelah crossfade. Seek ke bagian sangat pelan mungkin melompat. *Belum dipastikan.*
- **R13.** Mixer sistem menampilkan "Limusic" (`crates/player/src/lib.rs:375-376`). Discord, ListenBrainz, dan penyedia lirik juga mengirim nama hulu. *Dibaca.*
- **R14.** Rilis `lantun-v*` tidak menjalankan `cargo test` atau `pnpm test`, sedangkan `checks.yml` hanya untuk `master`, `dev`, dan PR. *Dibaca.*
- **R15.** Komentar usang di `layout.css` ("Nothing darkens the app behind a dialog") bertentangan dengan aturan kedalaman sesudahnya. *Dibaca.*

## 3. Yang sudah baik

- Hanya jendela utama, mini, dan lirik yang boleh memanggil perintah Rust (`only_ui`).
- Proxy audio dan video hanya di loopback dengan token acak 128 bit.
- Tautan luar disaring ke http(s). Di Windows dibuka lewat ShellExecute, bukan `cmd`.
- Kunci akun ada di keyring OS. Model dan runtime karaoke diperiksa SHA-256. Laporan diagnostik menyensor cookie, token, IP, dan folder pengguna.
- Crossfade berdaya sama dan memakai jam, bukan hitungan langkah.
- DSP berjalan di mpv/FFmpeg, jadi aplikasi tidak punya kunci atau alokasi di callback audio.
- Persamaan gelombang stabil (CFL ≤ 0,5), pegas apung teredam wajar, dan `drawer.ts` bersih untuk dibalik di tengah jalan.
- `pnpm test`: 64 dari 64 lulus. `svelte-check`: 0 galat, 0 peringatan.

## 4. Paket kerja

Himpunan berkas tiap paket tidak beririsan, jadi bisa dikerjakan bersamaan.

| Paket | Isi | Berkas |
|---|---|---|
| **A. Audio** | T1, T6, S5, S6, S13 (bagian player), R11, R12, `client-name` di R13 | `crates/player/src/*` |
| **B. Backend** | S13 (`spawn_blocking`), S14 (kirim `code`), URL beta di S12 | `src-tauri/src/state.rs`, `commands.rs`, `lib.rs` |
| **C. Hujan** | T3, T4, S1, S2, R10 | `RainGlass.svelte`, `flood.ts`, `flood.check.ts`, `submerge.ts`, `rainsolids.ts`, `rainwater.ts`, `rainmood.ts` |
| **D. Keyboard dan dialog** | T2, S3, S11 (tiga dialog) | `shortcuts.ts`, `AddToPlaylist.svelte`, `ShareDialog.svelte`, `ShortcutPicker.svelte` |
| **E. CSS** | T5, S9, S10, R6, R7, R15 | `ui/src/routes/layout.css` |
| **F. Nama sakelar** | S4 | `AppearanceSettings`, `SettingsDialog`, `DiscordSettings`, `GlobalHotkeysSettings`, `ScrobbleSettings`, `ListenTogether`, `audio/Visualizer` (`.svelte`), `routes/audio`, `routes/lyrics-editor`, `routes/review` |
| **G. Bahasa dan pembaruan** | S12 (UI), S14 (panel dan kunci pesan), R1 | `locales/*.json`, `GroqLyricsSettings.svelte`, `updater.svelte.ts` |
| **H. Status pemutar** | S7, S8, S14 (petakan `code` ke teks) | `player.svelte.ts` |
| **I. Tata letak** | R2, R3, R4, R5, R8, R9, sisa S11, S4 di dua berkas | `MediaCard`, `Shelf`, `Titlebar`, `QueueList`, `RecapPopup`, `Shortcuts`, `TrackSelectionBar`, `Ambient`, `player/TrackInfo` (`.svelte`), `routes/+layout`, `routes/+page`, `routes/album/[id]`, `routes/playlist/[id]` |
| **J. Rilis** | T7, S12 (endpoint, skrip), R13, R14 | `scripts/*.sh`, `lantun-release.yml`, `tauri.conf.json`, `discord.rs`, `listenbrainz.rs`, `lyrics.rs` |

Aturan antarpaket:
- **B, G, dan H berbagi satu kontrak.** Rust menambah field `code` tanpa menghapus `message`. Kodenya: `audio_device_lost`, `local_missing` (dengan `title`), `lt_host_controls`, `youtube_kept_copy`. Kunci bahasanya `errors.<code>`. UI memakai `message` bila `code` tidak dikenal.
- **Tunggu sesi lain dulu.** `shortcuts.ts` (D) sedang diubah oleh sesi F/T. `RainGlass`, `Titlebar`, `Shelf`, `+layout`, dan `layout.css` punya perubahan yang belum di-commit. Commit dulu sebelum paket C, D, E, dan I dimulai.
- **Paket C sebaiknya dikerjakan model yang lebih kuat.** T3 mengubah cara pengukuran, bukan tambalan kecil.

### Cara memeriksa tiap paket

- **A:** `cargo test -p player`. Tambah tes puncak ≤ 1,0 setelah pitch dan tempo, tes laju dan kanal 22 kHz mono ke 48 kHz stereo, dan tes `set_volume` di tengah fade. Contoh ukur: `.verif/opus/t3.py` dan `t4.py`.
- **B:** `cargo test -p limusic-app`. Dengan reverb aktif, tekan jeda berulang saat lagu berikutnya dimuat. Jeda harus langsung bereaksi.
- **C:** `pnpm test`, lalu `.verif/opus/swell.mjs` (lompatan < 3 px), `perf.py` (target air penuh < 20% main thread), dan `ctx.py` (kanvas kembali setelah konteks pulih).
- **D:** `.verif/opus/a11y2.py`: Spasi membuka Settings tanpa `toggle_pause`. `ctx.py`: Tab tetap di dalam dialog, F dan panah tidak bereaksi.
- **E:** tangkapan `forced` dari `a11y2.py` menampilkan sakelar. `.verif/contrast.py`: teks kecil ≥ 4,5:1. Periksa S9 dan S10 di Linux asli.
- **F:** daftar `unnamed sw` di `a11y2.py` kosong. Skrip itu baru membuka tab Motion, jadi tambahkan tab lain.
- **G:** kunci `en.json` dan `id.json` sama persis. Ganti ke Inggris, panel penerjemah ikut berganti.
- **H:** `pnpm test`, ditambah tes: tunda `api.rate`, ganti lagu, pastikan `nextTrack` tidak dipanggil.
- **I:** `svelte-check` 0 galat. Kartu dan judul rak mulai di x yang sama.
- **J:** `git diff --summary` tanpa `mode change`. Jalankan `lantun-release.yml` lewat `workflow_dispatch`.

## 5. Yang tidak diaudit

- **Tidak dijalankan di Linux asli.** Semua klaim WebKitGTK dan PipeWire berasal dari kode, dokumen proyek, atau keluaran null.
- **Aplikasi Tauri asli tidak dibuka.** Pengujian UI memakai pratinjau dengan backend tiruan di Edge. S2 dan snap layout Windows belum dicoba.
- **`cargo test` dan `cargo clippy` tidak dijalankan.**
- **Diperiksa ringan:** Recap, NowPlaying, dan TheaterMode, karena sedang dikerjakan sesi lain.
- **Hanya sekilas:** `sync-server`, Listen Together, tautan perangkat, karaoke, importir Spotify, cadangan, `innertube`, cipher/PoToken, editor lirik, dan halaman tinjauan.
- **Tidak dibuka:** paket macOS dan 33 bahasa selain Inggris dan Indonesia.
- **Galat konsol di Beranda** (`reading 'length'`, dua kali) berasal dari popup Recap yang menerima data tiruan. Tidak dihitung sebagai bug aplikasi.

Skrip dan tangkapan layar uji ada di `.verif/opus/`.
