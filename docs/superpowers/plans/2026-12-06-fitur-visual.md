# Fitur Visual Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Spectrum analyzer dari suara asli, jendela lirik mengambang, dan visualizer ringan; plus dua perbaikan kecil.

**Architecture:** Filter lavfi berlabel `@viz` di rantai audio mpv, dibaca lewat `af-metadata`, dikirim sebagai event ke UI dan digambar dengan Canvas2D. Jendela lirik adalah webview kedua mencontoh `mini.rs`.

**Spec:** `.superpowers/sdd/visual-features-research.md` (riset + keputusan pengguna di akhir).

## Global Constraints

- Tanpa dependensi baru (Rust, npm, maupun alat runtime).
- Hemat CPU di Intel UHD 630: tidak ada kerja sama sekali bila tidak ada yang menampilkan; sekitar 30 Hz.
- Spectrum dan visualizer mati secara bawaan.
- Kode yang diadaptasi dari ergosteur/YTMinamp-limusic (GPL-3.0-or-later) diberi atribusi di komentar kepala berkas; jangan menyalin skin atau kode vis_classic.
- Teks UI baru ada di `en.json` dan `id.json`.
- Commit di `main`, tanpa push. Build dan tes satu per satu. Jangan mematikan Limusic yang sedang jalan.

## Review Focus

- mpv menolak filter: audio tetap jalan, spectrum kosong, tidak ada error berulang (Task 2).
- Pause, ganti lagu, seek: batang turun ke nol dan pulih (Task 2).
- Crossfade/gapless: deck berikutnya juga berfilter (Task 2).
- Jendela lirik dibuka saat tidak ada lagu atau lagu tanpa lirik: tampil pesan, bukan kosong tak bisa ditutup (Task 3).
- Jendela utama disembunyikan ke tray saat jendela lirik terbuka: jendela lirik tetap hidup dan terbarui (Task 3).

---

### Task 1: Dua perbaikan kecil

**Files:** Modify `src-tauri/src/lib.rs` (sekitar baris 850-930), `src-tauri/src/db.rs` (`clear_stream_cache`)

**Interfaces:** Produces `fn nvidia_loaded(root: &Path) -> bool` di `lib.rs` (dipanggil dengan `/`).

- [ ] Tes dulu: `nvidia_loaded` false pada direktori kosong dan pada direktori yang hanya punya `dev/nvidiactl`; true bila ada `proc/driver/nvidia` atau `sys/module/nvidia`.
- [ ] `nvidia_draws` memakai `nvidia_loaded` sebagai ganti keberadaan `/dev/nvidiactl`; sisa logika tetap. Perbarui komentarnya (node bisa tertinggal setelah kartu dicabut). `diagnostics.rs` tidak diubah.
- [ ] `clear_stream_cache` mengosongkan lirik lewat `clear_lyrics_cache()` (jalur linear), tanpa memegang kunci DB saat memanggilnya. Tes: setelah `clear_stream_cache`, lirik tak ber-pin tidak ditemukan `search_lyrics`, yang ber-pin ditemukan sekali.
- [ ] `cargo test --lib`, lalu commit `fix: deteksi NVIDIA melihat driver yang dimuat; Clear caches tidak lambat`.

### Task 2: Spectrum analyzer

**Files:** Modify `crates/player/src/lib.rs`, `src-tauri/src/{commands.rs,lib.rs}`, `ui/src/lib/api.ts`, komponen tampilan pemutar (`NowPlaying.svelte`); Create `src-tauri/src/spectrum.rs`, `ui/src/lib/spectrum.svelte.ts`, `ui/src/lib/components/Spectrum.svelte`

**Interfaces — Produces:**
- Player: `AudioFilters.viz: bool`; `Player::band_levels(&self) -> Option<Vec<f32>>` (14 band, 0.0..1.0, dari deck aktif).
- Command `set_spectrum(on: bool)`; event `spectrum` payload `number[]` panjang 14.
- TS: `subscribeSpectrum(listener: (bands: number[]) => void): () => void` — pelanggan pertama menyalakan filter, pelanggan terakhir mematikannya.

- [ ] Tes dulu di crate player: mainkan sumber sinus 1 kHz (`av://lavfi:sine=frequency=1000`, `ao=null`) dengan `viz` menyala; band yang memuat 1 kHz adalah yang tertinggi. Dengan `viz` mati, `band_levels` = `None`.
- [ ] Segmen `@viz` ditambahkan paling akhir di `apply_filters`, untuk kedua deck. Pendekatan: lihat `viz.rs` dan `set_extra_af` di referensi (mono-copy, 14 `bandpass` log dari sekitar 60 Hz sampai 16 kHz, `astats` RMS per kanal, `pan` kembali ke stereo). Downmix sumber non-stereo saat menyala diterima. Bila mpv menolak, kembali ke rantai tanpa viz.
- [ ] `spectrum.rs`: satu thread/task hanya selama menyala, sekitar 30 Hz, tunda baca 200 ms agar selaras dengan keluaran, kirim nol bila data basi 150 ms atau pause, kirim hanya bila berubah.
- [ ] UI: `Spectrum.svelte` menggambar batang di Canvas2D, hanya saat terlihat (`document.visibilityState` dan elemen terpasang); tombol nyala/mati di tampilan pemutar, disimpan di setelan tampilan, bawaan mati.
- [ ] `cargo test` (crate player lalu `--lib` aplikasi), `pnpm check && pnpm test`, commit `feat(audio): spectrum analyzer dari suara asli`.

### Task 3: Jendela lirik mengambang

**Files:** Create `src-tauri/src/lyricswindow.rs` (atau generalisasi `mini.rs` bila lebih kecil), `ui/src/lib/components/FloatingLyrics.svelte`; Modify `src-tauri/capabilities/default.json`, `ui/src/routes/+layout.svelte`, `src-tauri/src/{lib.rs,commands.rs,tray.rs}`, `ui/src/lib/api.ts`, satu tombol di `PlayerBar.svelte`

**Interfaces — Produces:** command `toggle_lyrics_window()`; label webview `lyrics`.

- [ ] Webview tanpa dekorasi, transparan, `always_on_top(true)` (berlaku di X11/XWayland; di GNOME Wayland pengguna mem-pin manual lewat Alt+Space), bisa diubah ukurannya, **tidak menyembunyikan jendela utama**.
- [ ] Isi: baris aktif berikut terjemahannya (pakai ulang `CoverLyric`/`nowlyrics`), teks bergaris tepi agar terbaca di atas apa pun; area bisa diseret (`start_dragging`); tombol tutup muncul saat hover; judul jendela "Limusic — Lirik" agar menu jendela jelas. Tanpa lirik: judul lagu dan keterangan singkat.
- [ ] Buka/tutup dari tombol di bilah pemutar dan menu tray. Tanpa click-through.
- [ ] `cargo test --lib`, `pnpm check && pnpm test`, commit `feat(lyrics): jendela lirik mengambang`.

### Task 4: Visualizer ringan

**Files:** Create `ui/src/lib/components/Visualizer.svelte`; Modify tampilan pemutar tempat tombol spectrum berada

**Interfaces — Consumes:** `subscribeSpectrum` (Task 2).

- [ ] Canvas2D di jendela utama, digerakkan 14 band (bentuk radial yang berdenyut mengikuti bass, warna dari aksen tema). Tombol pilihan: mati / batang / visualizer. Menggambar maksimal 30 fps, hanya saat terlihat; hormati `prefers-reduced-motion` (diam).
- [ ] `pnpm check && pnpm test`, commit `feat(ui): visualizer ringan dari spectrum`.
