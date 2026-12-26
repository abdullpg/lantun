# Latar video malam dan air sinematik: rencana

> Dikerjakan langsung di satu sesi (superpowers:executing-plans). Tanpa commit; pemilik belum meminta.

**Goal:** Ganti jalan gambar kode dengan video malam pilihan, dan buat air serta UI yang tenggelam terasa nyata.
**Architecture:** Video lokal menjadi tekstur `uSharp` shader yang sudah ada. Fisika air murni ada di `flood.ts`, gambarnya di kanvas WebGL2 kedua (`rainwater.ts`), goyangan DOM di `submerge.ts`.
**Tech Stack:** Svelte 5, WebGL2, TypeScript; ffmpeg hanya untuk menyiapkan aset.
**Spec:** `docs/superpowers/specs/2026-12-24-latar-video-banjir-design.md`

## Global Constraints
- Tanpa dependensi baru di aplikasi.
- Video: VP8 `.webm`, maksimal 1280x720, tanpa audio, loop mulus, total folder `ui/static/rain` di bawah 30 MB.
- Video diputar dari blob URL (WebKitGTK tidak bisa memutar dari protokol aplikasi).
- Teks UI baru: `en.json` dan `id.json`.

## Review Focus
- Setelan lama `rainView: 'street'` atau nilai ngawur: jatuh ke `harbor`.
- Video gagal dimuat atau codec tidak ada: poster tetap tampil, hujan tetap jalan.
- "Video sendiri" belum dipilih, bukan video, atau lebih dari 200 MB: pesan, latar lama bertahan.
- Elemen UI yang sudah memakai `translate`/`rotate` (Tailwind): tidak boleh bergeser dari tempatnya.
- Air surut atau efek ditutup: semua elemen kembali persis, tanpa sisa gaya.

---

### Task 1: Aset
**Files:** Create `ui/static/rain/{harbor,road,city,towers,window}.{webm,jpg}`, `ui/static/rain/CREDITS.md`
- [ ] Potong 8–12 dtk bagian stabil, skala 1280x720, crossfade 1 dtk ekor ke kepala, VP8 ~1,5 Mbps, poster dari frame awal.
- [ ] Verifikasi: ffmpeg membaca tiap file sebagai vp8 1280x720 tanpa audio; total < 30 MB; lihat poster.

### Task 2: Daftar tempat dan setelan
**Files:** Create `ui/src/lib/rainplaces.ts`, `rainplaces.check.ts`, `ownvideo.ts`; Modify `theme.svelte.ts`, `components/AppearanceSettings.svelte`, `locales/{en,id}.json`
**Produces:** `PLACES`, `type Place`, `type RainView`, `isPlace(v)`, `savedView(v: unknown): RainView`, `CREDITS: Record<Place,string>`; `saveOwnVideo(file: Blob)`, `loadOwnVideo(): Promise<Blob | null>`, `OWN_MAX = 200e6`; event `rain-photo` juga dipakai untuk video sendiri.
- [ ] Tes: `savedView('street') === 'harbor'`, `savedView(undefined) === 'harbor'`, `'cover'|'photo'|'video'|'road'` dipertahankan. Gagal dulu, lalu lulus.
- [ ] Pilihan "Tempat", tombol pilih video, baris kredit; sakelar "Ikuti jam" hanya untuk sampul/foto.

### Task 3: Fisika air
**Files:** Create `ui/src/lib/flood.ts`, `flood.check.ts`
**Produces:** `omega(k, depth)`, `swellAt(x, t, depth, storm)`, `bob(s: {y:number; v:number}, target, dt)`, `interface Bubble {x;y;r;phase}`, `stepBubbles(list, dt, surface: (x)=>number): Bubble[]`.
- [ ] Tes: `omega` = sqrt(g·k·tanh(k·h)) (air dalam ≈ sqrt(gk)); `swellAt` 0 saat depth 0 dan terbatas < 14 px; `bob` konvergen ke target tanpa meledak pada dt 0.2; gelembung naik dan hilang di permukaan.

### Task 4: Video di balik kaca, jalan lama dihapus
**Files:** Modify `components/RainGlass.svelte`; Delete `lib/rainscene.ts`, `rainscene.check.ts`
- [ ] Muat klip sebagai blob, unggah frame video tiap paint, kabut dari salinan kecil tiap ~100 ms, jeda saat tersembunyi, poster bila gagal atau gerak mati.
- [ ] Buang semua kode jalan, warga, talang, listrik, klik kucing.

### Task 5: Air sinematik
**Files:** Create `ui/src/lib/rainwater.ts`; Modify `components/RainGlass.svelte`
**Produces:** `makeWater(canvas): { draw(s: WaterFrame): void; dispose(): void } | null`, `interface WaterFrame { w; h; dpr; time; surface: Float32Array /* y permukaan CSS px per 4 px */; bubbles: Bubble[]; alpha }`
- [ ] Kanvas depan: tubuh air (Beer–Lambert), kaustik, sinar, garis permukaan Fresnel, busa, gelembung. Shader belakang: biasan dan pantulan di bawah permukaan memakai tekstur tinggi yang sama.
- [ ] Tanpa WebGL2 kedua: genangan 2D lama.

### Task 6: UI tenggelam
**Files:** Create `ui/src/lib/submerge.ts`; Modify `components/RainGlass.svelte`
**Produces:** `submerger(room: HTMLElement): { step(frame: DOMRect, surfaceAt: (x:number)=>number, dt:number): { x; y; w }[] /* atap elemen terendam */; release(): void }`
- [ ] Hanya `translate`/`rotate` inline, lewati elemen yang sudah memakainya atau yang anaknya akan salah posisi; gelembung lahir dari elemen terendam.

### Task 7: Verifikasi
- [ ] `pnpm test`, `pnpm check`, `pnpm build` lulus.
- [ ] Di browser dengan backend tiruan: tiap tempat tampil, air Penuh menenggelamkan UI, klik tetap kena, ganti ke Tipis membersihkan gaya, tanpa error konsol. Tangkapan layar diperiksa.
