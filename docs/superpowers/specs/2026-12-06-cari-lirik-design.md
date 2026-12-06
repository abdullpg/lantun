# Cari lagu lewat lirik (desain singkat, 2026-12-06)

## Tujuan
Ingat sepotong lirik, ketik, dapat lagunya, putar dari baris itu. Jalan offline.

## Pendekatan
- **A. Pindai langsung** semua `lyrics_cache` tiap pencarian: kode paling sedikit, melambat seiring koleksi.
- **B. Indeks FTS5** (dipilih pemilik proyek): tetap cepat untuk koleksi besar, butuh tabel indeks dan isi awal.

## Indeks (`src-tauri/src/db.rs`)
- Tabel `lyrics_fts` (FTS5): `video_id` dan `time_ms` (UNINDEXED), `text`, `translation`, `romanized`; satu baris per baris lirik.
- `tokenize = 'trigram remove_diacritics 1'`: cocok sebagian kata, juga Jepang/Mandarin.
- Diperbarui oleh **trigger SQLite** pada `lyrics_cache` (insert, update kolom `lyrics`, delete), isinya dari `json_each(lyrics, '$.lines')`. Semua jalur tulis ikut tanpa mengubah kode Rust. Lirik NULL atau JSON rusak dilewati, tidak boleh menggagalkan penyimpanan.
- Isi awal sekali, saat tabel pertama dibuat.

## Pencarian
- Perintah `search_lyrics(query)`: kata minimal 3 karakter (batas trigram), semua kata harus ada di **satu baris**. Input dikutip agar tidak terbaca sebagai sintaks FTS.
- Satu hasil per lagu (baris dengan peringkat terbaik), maksimal 20.
- Info lagu dari sumber yang sama dengan `offline::songs`; lagu tanpa info dilewati. Saat pencarian online semua lagu itu tampil, saat offline hanya yang audionya tersimpan (revisi saat menyusun rencana).

## Tampilan (`ui/src/routes/search/+page.svelte`)
- Bagian "Di lirik" di halaman Search, online maupun offline: judul, artis, baris yang cocok.
- Klik: putar dari `time_ms + offset_ms` lagu itu. Lirik tanpa waktu diputar dari awal.
- Tidak ada hasil: bagian disembunyikan.

## Bukan cakupan
Mencari lirik di internet, frasa yang terpotong dua baris, toleransi salah ketik, Ctrl+K.

## Cek
Tes Rust: isi awal, simpan/timpa/hapus tersinkron, pencarian teks, terjemahan, Jepang, dan input bertanda kutip.

## Diserahkan ke pelaksana
Cara melompat ke posisi setelah lagu termuat; rupa baris hasil (ikuti baris lagu yang ada); kunci i18n.
