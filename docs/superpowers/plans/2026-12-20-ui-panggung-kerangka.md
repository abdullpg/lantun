# Panggung, tahap 1–2 (dasar + kerangka) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (eksekusi Native, di sesi ini). Langkah memakai checkbox.

**Goal:** Sidebar, titlebar, dan bar bawah diganti kapsul atas + panggung pemutar, tanpa fitur hilang.

**Architecture:** Kontrol di `PlayerBar` dipecah jadi komponen kecil yang dipakai bersama oleh bar dan panggung. `Titlebar` menjadi kapsul (efek samping dan menunya tetap). Sampai tahap 3, ukuran diperbesar masih memakai `NowPlaying` + bar lama.

**Tech Stack:** Svelte 5 (runes), Tailwind 4, Tauri 2.

**Spec:** `docs/superpowers/specs/2026-12-20-ui-panggung-design.md`

## Global Constraints
- Tidak ada `backdrop-filter`, mask besar, transisi pada baris daftar, atau bayangan diam pada kartu berulang.
- Warna diturunkan dari token tema; tidak ada warna jade yang ditulis mati.
- Teks baru lewat `t()` dan ada di semua `ui/src/lib/locales/*.json`.
- Tombol putar satu-satunya tombol berwarna. Teks minimal 12 px.
- Panggung: 38% lebar, dijepit 360–540 px. Rel 88 px. Di bawah 1100 px selalu rel.
- `LyricsView` tidak di-remount saat ukuran panggung berubah.
- Perangkat remote, tamu Dengar Bersama, dan berkas lokal menyembunyikan kontrol yang sama seperti sekarang.

## Review Focus
- Antrean habis / belum ada lagu: panggung tetap tampil dengan ajakan memutar, tidak kosong atau error.
- Jendela 640×620: kapsul tidak meluber, rel muat, tombol jendela terlihat.
- Teater atau pemutar lama terbuka: panggung tidak ikut merender lirik kedua di bawahnya.
- Berkas lokal saat tab Komentar aktif: pindah ke tab lain.
- Halaman Review dan editor lirik: selalu ada bilah geser.

---

### Task 1: Ukuran panggung (logika)
**Files:** Create `ui/src/lib/stage.ts`, `ui/src/lib/stage.check.ts`
**Produces:** `STAGE_MIN_WIDTH = 1100`; `type StageSize = 'full' | 'rail'`; `type StagePrefs = { home?: StageSize; browse?: StageSize }`; `stageGroup(path: string): 'home' | 'browse' | 'seek'`; `stageSize(path: string, width: number, prefs: StagePrefs): StageSize`
- [ ] Tulis self-check: `/`, `/search` → full; `/library`, `/stats`, `/playlist/x` → rail; `/review`, `/lyrics-editor` → full walau prefs rail; lebar 1099 → rail; prefs mengalahkan bawaan per kelompok.
- [ ] Jalankan `pnpm --dir ui test`, gagal; implementasi; lulus.

### Task 2: Pecah kontrol bar
**Files:** Create `ui/src/lib/components/player/{Transport,SeekBar,Volume}.svelte`; Modify `PlayerBar.svelte`
**Produces:** `<Transport />`, `<SeekBar />`, `<Volume />` tanpa prop wajib; membaca store yang sama.
- [ ] Pindahkan markup dan handler apa adanya (termasuk tahan "berikutnya", podcast, LIVE, `link.remote`).
- [ ] `pnpm --dir ui check` 0 error; tangkapan layar bar sama seperti sebelumnya.

### Task 3: Dasar visual
**Files:** Modify `ui/src/routes/layout.css`, `ui/src/lib/theme.svelte.ts` (`appearance.glass`, `.coverLight`, `.vinyl`, semua bawaan `true`), `AppearanceSettings.svelte`, `lib/locales/*.json`
**Produces:** kelas `.glass`; `html[data-glass='off']`; tiga sakelar di Pengaturan › Tampilan.
- [ ] Token `--glass`, `--glass-edge` dari `--popover`/`--foreground`; varian terang dan AMOLED (opak).
- [ ] Ganti aturan bentuk Material 3 untuk tombol (radius 1.25rem → 0.625rem, tanpa morph).
- [ ] `check` 0 error.

### Task 4: Kapsul
**Files:** Modify `Titlebar.svelte`, `AccountMenu.svelte`; Modify `+layout.svelte` (lepas `Sidebar`)
**Consumes:** `.glass`
- [ ] Navigasi Beranda, Pustaka, Statistik, Audio; kolom cari (membuka palet; di `/search` fokus ke kolom halaman); pil impor; Pengaturan; akun. Menu ⋯, teater, mini, mundur/maju, tombol jendela tetap. Di bawah 860 px ikon saja.
- [ ] Area geser: hanya `<header>` dan pembungkus kosong yang ber-`data-tauri-drag-region`.
- [ ] Hapus `Sidebar.svelte`, kunci `sidebar_*` di `webprefs`, `lib/sidebar.ts`, variabel `--sidebar-w`; `webprefs.check.mjs` disesuaikan.
- [ ] `check`, `test` lulus.

### Task 5: Panggung
**Files:** Create `Stage.svelte`, `CoverLight.svelte`; Modify `+layout.svelte`, `LyricsView.svelte` (prop `byLine?: boolean`)
**Consumes:** `stageSize`, `Transport`, `SeekBar`, `Volume`, `appearance.vinyl/coverLight`
- [ ] Ukuran penuh: tab Lirik/Antrean/Komentar (role `tablist`), sampul + piringan, judul/artis, suka, ⋯ (`TrackMenu`), `PlayerOverflow`, lirik per baris, SeekBar, Transport, karaoke, EQ (ke `/audio`), Volume, perbesar.
- [ ] Rel: sampul, judul tegak, volume (popover), sebelumnya/putar/berikutnya, cincin progres, buka.
- [ ] Kosong: ajakan memutar.
- [ ] `PlayerBar` hanya dirender saat `np.open`; panggung dilepas saat `np.open` atau teater.
- [ ] `check`, `test` lulus.

### Task 6: Verifikasi tampilan
**Files:** Create (scratchpad) harness mockIPC
- [ ] Tangkapan layar 1440×900, 1000×700, 640×620 di Chrome: Beranda, Pustaka, diperbesar; tanpa error konsol.
- [ ] Catat yang belum bisa dicek di sini: WebKitGTK, performa, geser jendela.

## Catatan eksekusi (2026-12-20)
- Task 1–6 dikerjakan, ditambah perapian agar panggung, kapsul, dan sebagian Beranda mengikuti mockup. Belum di-commit.
- Ruling: tidak ada commit per task (commit hanya atas permintaan). Review akhir oleh penulis sendiri, tanpa subagent.
- Ruling: `CoverLight` menjadi satu lapisan di belakang kapsul dan panggung; memakai sakelar "latar sampul" yang ada.
- Ruling: menu ⋯ panggung = `TrackMenu` penuh + `PlayerExtras`. Teater dan mini pindah ke menu ⋯ kapsul.
- Ruling: kaki lirik (sumber, terjemahan, romanisasi, ukuran) disembunyikan di panggung; ada di tampilan diperbesar.
- Ruling: `Sidebar.svelte` tidak dipasang tetapi belum dihapus (sumber logika "Tersemat", tahap 4).
- Ruling: sakelar "latar Beranda" di Ubah Beranda dihapus bersama pendar di header.
- Belum dicek: WebKitGTK, performa, geser jendela, data akun asli.

## Tahap 3, sebagian (2026-12-20)
- Tampilan diperbesar: tiga kolom (≥1100 px, tanpa video), dok kontrol (`player/Dock.svelte`), piringan.
- Dihapus (disetujui): `PlayerBar`, `PlayerOverflow`, `QueuePanel`, `LyricsPanel`, `CommentsPanel`, setelan klasik / tanpa tab / klik bar.
- `openPlayerOnPlay` bawaan mati, dipindahkan sekali untuk pengaturan tersimpan.
- Belum: teater dan pemutar mini bergaya baru.
