// What's new, in Settings > About. This fork no longer asks GitHub for SimoHypers/limusic's own
// release notes (`Changelog.svelte` used to) — those describe someone else's builds, not this
// one's. Entries here are written by hand, grouped by this fork's own version bumps, same markdown
// subset `Changelog.svelte` already renders (headings, bullets, bold, code, links).
//
// Add a new entry (newest first) whenever a version bump lands a batch of real changes worth
// telling the person using this build about — not every commit, the same editorial line a GitHub
// release description would draw.

export interface ReleaseNote {
	version: string;
	/** `YYYY-MM-DD` */
	date: string;
	body: string;
}

export const FORK_CHANGELOG: ReleaseNote[] = [
	{
		version: '3.101.1433',
		date: '2027-01-01',
		body: `Build 3.101.1433

**One installer that asks first, a gamelan hello, lyrics controls back in kinetic mode**

- Windows updates stop at what's new: pick Update now or Maybe later.
- A short gamelan phrase plays when Lantun opens. Turn it off in Settings.
- LantunSetup can install for everyone on the PC; Windows asks for your OK first.
- The installer plays a note per step, and its objects can be picked up. The duck also shows up on an empty queue or offline.
- Fixed: change lyrics source, translation and karaoke while kinetic lyrics are on.
- Fixed: the dark band behind translations, the clipped island tooltip, the strong hover light.
- Windows ships LantunSetup only. Still on the old .msi? Uninstall it first.

**Bahasa Indonesia**

- Update berhenti dulu di halaman yang baru: Perbarui sekarang atau Nanti aja.
- Ada bunyi gamelan pendek pas Lantun dibuka. Bisa dimatiin di Settings.
- LantunSetup bisa masang buat semua orang di PC; Windows minta izinmu dulu.
- Installernya bunyi tiap langkah dan bendanya bisa diangkat. Bebeknya juga nongol pas antrean kosong atau offline.
- Dibenerin: sumber lirik, terjemahan, dan karaoke bisa diganti pas lirik kinetik nyala.
- Dibenerin: pita gelap di belakang terjemahan, tooltip island kepotong, kilau hover kelewat terang.
- Windows cuma LantunSetup sekarang. Masih pakai .msi lama? Copot dulu.`
	},
	{
		version: '3.101.1235',
		date: '2027-01-01',
		body: `Build 3.101.1235

**Full-screen kinetic lyrics, lyrics on the progress bar, lighter island**

- Every kinetic style brings its own background again and fills the screen. No more cards, dark bands or soft letters.
- Hover any progress bar to read what is sung there. The chorus (or most replayed part) has its own colour.
- The style picker shows a real preview of every style.
- A thin light follows your mouse over panels and cards. The resting island redraws half as often.
- Fixed: blank covers after the rename, lyrics twitching after an animation, blur popping back while scrolling.
- Windows updates now run LantunSetup, our own installer, which reopens the app when it's done.

**Bahasa Indonesia**

- Tiap gaya lirik kinetik pakai latarnya sendiri lagi, penuh selayar.
- Sorot progress bar buat baca lirik di detik itu. Reff atau yang paling sering diulang warnanya beda.
- Pilihan gaya ada pratinjaunya.
- Ada kilau tipis yang ngikutin mouse. Island yang lagi tidur lebih hemat.
- Dibenerin: sampul kosong habis ganti nama, lirik geser dikit habis animasi, blur muncul-hilang pas di-scroll.
- Update di Windows sekarang lewat LantunSetup, installer sendiri, dan aplikasinya kebuka lagi sendiri.`
	},
	{
		version: '3.101.724',
		date: '2027-01-01',
		body: `Build 3.101.724

**Big Update: new logo, cover colours, and a pile of bugs squashed**

- A new logo that moves, a cartoon splash and a fresh loading sticker.
- Colours follow your cover art. Pinned bars are clean glass, buttons went round, cards slide in with a bit of motion blur.
- Theater: lyric lines sharpen as they rise, kinetic lyrics stay put when controls show up, controls are frosted glass, **F1** clears the screen.
- Audio page tidied: two-way knobs fill from the middle, gain numbers match, meters read easier.
- Windows updates download in the background, get signature-checked, then ask **Install and restart** or **Later**.
- Your data is copied into Lantun's own folder on first launch (the old one is left alone). Keep that much disk space free.
- Linux is on pause; Windows and macOS first.

**Bahasa Indonesia**

- Logo baru yang bergerak, layar pembuka ala kartun, dan indikator muat baru.
- Warna mengikuti sampul lagu. Bar tempel jadi kaca, tombol dan chip membulat, kartu masuk dengan blur gerak tipis.
- Teater: baris lirik naik sambil menajam, lirik kinetik diam di tempat saat kontrol muncul, kontrol jadi kaca buram, **F1** menyembunyikan semuanya.
- Halaman Audio dirapikan: knob dua arah dari tengah, angka gain seragam, meter lebih jelas.
- Update di Windows diunduh di latar, tanda tangannya dicek, lalu ditanya **Pasang dan Mulai Ulang** atau **Nanti**.
- Data dipindahkan ke folder Lantun sendiri saat pertama dibuka (folder lama dibiarkan). Siapkan ruang disk sebesar data lama.
- Linux dihentikan sementara; fokus Windows dan macOS dulu.`
	},
	{
		version: '2.2912.230122',
		date: '2026-12-29',
		body: `Build 2.2912.230122

**Motion blur, lensa sinematik per scene, Angkasa WebGL**

- Motion blur pada setiap pergantian baris/kata dan terjemahan; terasa saat transisi.
- Lens flare anamorfik, vignette mengikuti arah cahaya, chromatic aberration di bloom reff, depth-of-field dengan autofocus, film grain; arah cahaya beda tiap scene.
- **Angkasa**: langit bintang WebGL dengan parallax kamera, banyak kata membawa tanda SVG bertinta sama seperti mata/bulan/hati, kamera handheld, bayangan lembut pada kata.
- **Sinema**: foto Ken Burns perlahan, sheen dan bayangan mengikuti arah cahaya, sedikit terang saat reff.
- Neon/ungu diganti tinta cetak; gerak naik-turun kata dihapus; kelopak asli melayang di **Balon**.
- Bloom hanya kata yang dinyanyikan saat reff; rim hanya huruf polos.`
	},
	{
		version: '2.2912.221146',
		date: '2026-12-29',
		body: `Build 2.2912.221146

**Lorong: galeri malam, bloom lensa**

- Gaya baru **Lorong**: koridor galeri WebGL, sampul di bingkai kayu, lantai basah, lampu lukisan.
- Tiga komposisi dan tiga transisi bergilir; bloom hangat pada kata yang dinyanyikan saat reff.
- Hujan/scene tidak lagi ditimpa Lorong: hujan tinggal hujan, teks menggantung di atasnya.
- Tanpa WebGL: plester dan bingkai kayu sungguhan, bukan gradien.
- Barang: foto benda asli; Bunga: kelopak anggrek asli yang jatuh berputar.
- 60 fps di UHD 630 pada resolusi penuh.`
	},
	{
		version: '2.2912.122751',
		date: '2026-12-29',
		body: `Build 2.2912.122751

**Gaya Gugus, lagu lambat lebih tenang**

- Gaya kinetik baru **Gugus**: kata yang dinyanyikan besar di tengah, kata sebelumnya kecil di atasnya.
- Lagu lambat tidak lagi mendapat gaya ramai atau stiker di mode Otomatis.
- Lirik per baris: kamera terus bergerak, kata masuk bertahap.
- Terjemahan jadi satu bilah di bawah.
- Kontras, tumpang tindih, dan sisa lirik saat ganti lagu diperbaiki.`
	},
	{
		version: '2.2812.181500',
		date: '2026-12-28',
		body: `Build 2.2812.181500

- **Calmer:** no more drum hits, shakes, flashes or pulsing words.
- **A camera that feels held:** it drifts and turns a little toward the word being sung, with a new angle for each line.
- **Space is rebuilt:** words travel a curving thread and the camera turns to keep the sung one level.
- **One word big, the rest small** in Space, Pulse and Cinema: the one the singer holds.
- **Softer light,** and an emoji only appears when a word asks for it.
- **Fixed:** words bunching up on the first open.
- **A repeated song looks different,** and sung words stay on screen.`
	},
	{
		version: '2.2812.173200',
		date: '2026-12-28',
		body: `Build 2.2812.173200

- **Five new lyric looks:** Block, Print, Trinkets (real photographs), Space and Pulse, which gives every line its own shot.
- **Automatic is smarter:** it reads repeated words, short lines and the mood.
- **Shapes is now Objects**, with photographs in place of drawn circles.
- **brat comes in two shapes:** full screen, or a sticker.
- **Smoother changes:** looks and lines pan like a camera; the shrinking brat look and the cut cassette text are fixed.
- **Island:** dragging a tab keeps its size and follows the pointer.`
	},
	{
		version: '2.2812.150602',
		date: '2026-12-28',
		body: `Build 2.2812.150602

- **Smaller island**, panel included.
- **It tucks away:** left alone for 10 seconds, or while another program is full screen (Windows), it becomes a thin glowing rainbow line in the top corner. Hover or click the line to open it.
- **Softer glow** round the island's cover.`
	},
	{
		version: '2.2812.85904',
		date: '2026-12-28',
		body: `Build 2.2812.85904

- **Island search works like Ctrl+K:** recent searches, saved lines, songs, artists and albums as you type, then every result in the panel.
- **The panel stays open** until you click elsewhere, press Esc or pick a song.
- **Drop or paste a link** on the island: YouTube and Spotify open straight away, anything else asks first.
- **New Island settings tab:** size (normal, small, line), position, hover or click to open, and whether it opens on a new song. A passing pointer no longer opens it, and no tooltips inside it.
- **Settings regrouped:** Lyrics and Screens groups, theater clock in its own section.
- **Kinetic lyrics:** photos and paper fill the screen, camera angles and coloured light by section, soft window shadows; Shapes recomposed and Turn keeps words on screen, both much lighter.
- **Fixed:** blank wallpaper after the app went to the tray, white text on white paper, clipped and bobbing words, the camera jumping after pause, and the island switch that never saved.`
	},
	{
		version: '2.2812.4128',
		date: '2026-12-28',
		body: `Build 2.2812.4128

- **Emoji reactions** on the kinetic lyrics: a 3D emoji and a short word pop into a corner on certain words and in long pauses. Switch them off in the kinetic menu.
- **A style stays for 3 to 6 lines**, and the old one has left before the next arrives.
- **Mini island, the macOS way:** a progress ring round the cover when closed; open, a water line that ripples under the pointer with time run and left, and animated segmented tabs.
- **Under the words** there is only the translation now.
- **Fixed:** words cut off as the camera closes in or on long lines, the wallpaper hidden behind the Windows taskbar, the island's pieces piling up as it opens, and blank moments in the film style.`
	},
	{
		version: '2.2712.225617',
		date: '2026-12-27',
		body: `Build 2.2712.225617

- **Kinetic lyrics stand on your theater backdrop** (rain, cover or moving background). Paper and photo styles arrive as sheets on it.
- **New style, Brat:** one flat colour and small lower-case type, a new colour with every line, led by the green and the white.
- **Under the words:** the line just sung on a slip of paper, and a small handwritten translation.
- **Translation through Groq** also reads the album description and is told to invent nothing.
- **Mini island:** sits flush with the top edge, has a progress bar and panels for search, library, queue and lyric sources.
- **Theater & wallpaper** has its own Settings tab. The meme stickers are gone.
- **Fixed:** black bands under picture styles, words cut off or leaving the screen, and hard 3D shadows.
- **Engine fixes from Limusic 2.0.1:** a silent audio server no longer empties the queue, pause keeps its place, search suggestions for accounts that never got any, and sign-in surviving a session renewal.`
	},
	{
		version: '2.2712.213626',
		date: '2026-12-27',
		body: `Build 20261227-213626

- **Meme stickers** with each section of a song, captioned from what the lyrics are about, placed where they cover the fewest words. Switch them off in the kinetic menu.
- **The stage reads the lyrics:** the lamp's colour, the glow on a word that names a feeling, and how one scene turns into the next.
- **Song changes** dissolve the whole picture in step with your crossfade, and the words wait while the next track loads.
- **Fixed:** hyphenated words breaking apart, long lines cut off, type bobbing up and down, redraws when the controls came and went, and the wallpaper not matching theater mode.
- **Automatic** varies more, and a chorus takes a new look each time it returns.`
	},
	{
		version: '2.2712.193939',
		date: '2026-12-27',
		body: `Build 20261227-193939

- **Eleven new kinetic styles:** Spotlight, Flowers, Strips, CD, Type, Shapes, Cinema, Retro, Waves, Wide lens and Typed, each built on its own.
- **Light and colour:** a window falls across the paper looks, two colours from the cover pool behind the soft ones, and a lamp follows the sung word. Type leans a little, line by line.
- **Living background** and a **camera width** slider in theater's kinetic menu. Automatic also reads what a verse is about.
- **Rain in wallpaper mode**, with the full pictures thinning out so it shows through.
- **The island** appears by itself when the main window is minimised, closed to tray or out of focus. You can switch that off.
- **Fixed:** words cut at the edges, lyrics running off the disc, a second typing cursor, a hard dark panel while the camera moved.`
	},
	{
		version: '2.3.1645+1226',
		date: '2026-12-27',
		body: `Build 20261227-1645

- **Two new kinetic styles:** Screens (a search field, a chat, a lock screen, the lyrics typed in) and Dusk (paper and old print type). The tunnel gave way to Reel, Turn and Collage.
- **Real material** instead of computed gradients: photographed paper, wood, brick and cork, and the song's own cover. Eight more faces.
- **Automatic reads each verse** (how fast, how many words, how long) before picking a style.
- **Duets, background vocals and held notes** stand in their own slips and light word by word.
- **Wallpaper mode:** the kinetic stage in Wallpaper Engine or Lively. Switch it on in Settings > Appearance or in theater's kinetic menu.
- **F1 only hides** the controls now: nothing grows or moves, the clock and the words stay put.
- **The queue** no longer sits under the kinetic words, and words no longer land on each other.`
	},
	{
		version: '2.3.1522+1226',
		date: '2026-12-27',
		body: `Build 20261227-1522

- **Rain lands on the kinetic lyrics**, and splashes on the word being sung.
- **The sung word strikes on the drum**, harder in the chorus.
- **Theater mode uses the whole screen** once the controls fade, with no faint box or smeared word.
- **A new style opens at the line being sung** instead of running down to it, and arrives with a short entrance.
- **Lyrics without word timing** are shown a line at a time rather than guessed word by word.
- **Words no longer fade out** during instrumental breaks.
- **Lyrics of a longer version** are no longer highlighted over a shorter cut; they show as plain text until you nudge their timing.`
	},
	{
		version: '2.3.1435+1226',
		date: '2026-12-27',
		body: `Build 20261227-1435

- **Kinetic lyrics in theater mode:** tunnel, paragraph, pop, book page, handwriting and editorial, or left to the song. Light, standard and full detail; full swells with the bass. Choose from the text button at the top of theater mode.
- **It follows your settings:** lyric font, romanization, translation, motion and smooth frames.
- **The screen stays on** while theater mode or a music video is playing.
- **"Up next" is a small pill** for the last ten seconds.
- **The seek line** no longer breaks up when paused in the rain, and springs back to the start on a new song.
- **Island:** the mouse wheel over it changes the volume.`
	},
	{
		version: '2.3.1410+1226',
		date: '2026-12-27',
		body: `Build 20261227-1410

- **Floating lyrics move like they mean it:** a long line now glides on a spring, and a new line follows the old one out a tenth of a second later, with a small overshoot.
- **Translations say it once:** Groq sometimes answered with the original line in front of the translation; only the translation is shown, cached ones included.
- **Music videos with a break in the middle** are shifted part by part, lyrics cached before are matched again once, and the manual nudge now reaches 60 seconds.`
	},
	{
		version: '2.3.1319+1226',
		date: '2026-12-27',
		body: `Build 20261227-1319

- **Music videos keep their lyrics in time:** when YouTube says nothing about where the song falls in the video, the lyrics are lined up with the video's captions
- **Lighter:** less memory for the window, less work for the rain background, and animations no longer wake the app on every screen refresh`
	},
	{
		version: '2.3.1115+1226',
		date: '2026-12-27',
		body: `Build 20261227-1115

- **Floating island:** the mini player can sit at the top of the screen as a small pill that opens under the pointer
- **Small lyrics stay on one line** and slide with the words being sung
- Two or three lines sung together are centred as one block, with clearer translations
- Calmer transitions for the player and theater, and a plain Lantun pointer
- Popups follow your theme, and Last.fm asks for its API key in Settings instead of showing an error`
	},
	{
		version: '2.3.2227+1226',
		date: '2026-12-26',
		body: `Build 20261226-2056

- **Plugins:** themes, panels, sound moods, lyric notes and more, written in Rust and run sealed off. Get them from Ctrl+K > Plugins; each is signed, and asks before it does anything
- **Saved lines** have their own tab in the library, and can be deleted (with undo)
- **A livelier Lantun pointer** when the custom cursor is on
- **Water behaves:** drops merge, grow and fall, and splashes land on the wavy surface
- The player and theater grow from where you click; finishing the loading screen settles into place
- Faster theater and settings, and a memory leak on pages with cards is gone
- Fixed: the preset list jumping back while scrolling, and missing artist pictures`
	},
	{
		version: '2.2.1614',
		date: '2026-12-26',
		body: `Build 20261226-1614

- **The flood looks like open sea:** shafts of sunlight, a layered surface and deeper water
- Cards under water float in one piece and hold still under the pointer, with far less cut off by their frames
- The progress line moves by the same water physics as the flood, and floats with it
- Every icon answers the pointer and the press; choice pills slide the same way everywhere
- Less memory held after visiting pages and Stats`
	},
	{
		version: '2.2.1252',
		date: '2026-12-25',
		body: `- **Rain over real places:** looping night videos (harbor, road, city, towers, window) or your own, with deeper water and things that float in it
- **Player and theater:** F slides in from the left and its parts arrive after it; both reverse cleanly when pressed repeatedly
- **Recap** redesigned as tilted posters
- A taller travelling wave on the progress line
- Audio: no clipping when changing tempo or pitch, steadier loudness and volume between songs
- Fixed: Space on a focused button, Windows high contrast, dialogs keeping the keyboard, recovery after a graphics reset`
	},
	{
		version: '2.2.3',
		date: '2026-12-24',
		body: `- **A street outside the rainy window:** houses that follow the hour, with a walker, a cat on the fence, passing motorbikes and a noodle cart. The song's cover or your own photo still work
- **Water level:** puddle, half or full, with a drain button. When it rises the street floods and the power goes out
- Rain effects can be switched off for a clear window. A few small surprises answer a double-click
- Water now falls from edges instead of vanishing, is thrown by scrolling, and can be pushed and drawn on with the mouse
- The progress line ripples when drops land, paused too
- Fixed: title bar in the player view, native sliders and selects in settings`
	},
	{
		version: '2.2.2',
		date: '2026-12-24',
		body: `- **Rain on glass:** a new background. Drops bend the cover, rain lands on buttons and on the letters of the lyrics, and each sung word shakes it off
- The new song's title is written in the fog; distant lightning, time-of-day colour and an optional rain sound
- Aurora and the blob backgrounds are replaced by Ridges, Halftone, Record groove and Sand plate
- **Lyrics offline:** downloads keep every source's lyrics; Automatic now picks by measuring them
- Storage: the web engine's cache is capped and cleaned up
- Fixed: stacked play/pause icons and a cover blink`
	},
	{
		version: '2.2.1',
		date: '2026-12-23',
		body: `- **Moving background:** the cover's colours drift while music plays (Settings > Appearance to turn it off)
- Album and playlist pages keep their name pinned while you scroll, like artist pages
- Mini player and floating lyrics: a direct way back to the app, darker hover glass, controls reachable in click-through
- Vinyl light stays still as the record turns; flick notifications away; missing covers get a placeholder
- Cleaner search, library, audio page and collapsed side rail`
	},
	{
		version: '2.2.0',
		date: '2026-12-23',
		body: `- **Offline:** changing audio quality no longer wipes what was saved; saved songs carry a dot; "Save everything for offline" in Settings
- **Karaoke:** vocals are turned down while the instrumental is still being made
- **Colourful background** from the playing cover, behind the titlebar too
- New Tempo, Pitch & Reverb panel, iOS-style switches, sliding pills, stacked notifications
- Fixed: stuck drags, a theme marker left behind, heavy dialogs`
	},
	{
		version: '2.1.1-beta.1',
		date: '2026-12-22',
		body: `- **Drag to choose:** every pill selector can be dragged or wheel-scrolled, and switches can be swiped
- **Lyrics position:** Auto, Left, Center or Right, in Settings or the Aa menu; lines sharing a cue light together
- **Floating lyrics** look like the player and follow your settings without reopening
- Instrumental breaks show one note that fills up; a refused Groq key now says why
- An iOS/macOS motion and material pass: glass pills, popups growing from their button, springy notifications, tilting covers
- \`F\` opens the player; theater mode is \`T\`
- Fixed: a missing seek bar, switch knobs leaving their track, clipped hovered cards, Escape not closing some menus`
	},
	{
		version: '2.0.0',
		date: '2026-12-22',
		body: `- **Saved lyric lines:** right-click a synced line to keep it; the newest are in search (Ctrl+K) and play from that line
- **Carry on from the verse:** after reopening on a song cut off mid-line, Lantun offers to start that line again
- **Swipe a track row** with two fingers or on a touchscreen: right to queue, left to like
- **Plays that could not be reported** to YouTube Music are kept and retried
- **Floating lyrics:** cover light, play controls on hover, click-through, and a close button that no longer sticks
- The cover flies into the player, the player view opens and closes piece by piece, dialogs rise like sheets, the seek bar grows under the pointer
- Cleaner cards and buttons, frosted menus on Windows, softer lyric blur and fades
- Fixed: search and settings reopening when clicked again, the corner light blinking between songs, a failed song loading for ever
- The timeline and volume are flat iOS bars (the wave stays, as one round line with no handle), settings switches and sliders match, and the active tab pill can be dragged
- Recap type and short-window layout; page changes move as one; the corner light no longer disappears
- An optional Lantun pointer (Settings > Appearance, off by default), lyric translations that ease in and read right-to-left where needed, and the tab pill no longer misplaced on first open
- Home shows what you usually play around this time; a short tour for new listeners and What's new after updates; theme changes spread from the button; the Liner highlight style is gone (Smooth sweep is the default); rarely used settings fold under Advanced
- Audio: hold to compare with the untouched sound, undo for removing or resetting an effect; the top tab pill can be dragged to another page
- Pictures come into focus as they first load, the app rises in from the loading screen and from the tray, and the volume figure rolls
- A shorter track menu with quick actions on top; the record slides out while playing, Previous moves the covers the other way, and the background colour follows your crossfade length
- Instrumental breaks show a changing music mark and say so; every button icon dips and springs when pressed
- Artist pages: your own plays and top songs for the artist, a picture that trails the scroll, a name bar that stays, and the artist's colour; icons lift on hover
- Sliding transitions in Listen Together, between lyrics, queue and comments, and when picking a Home filter
- A welcome tour for new users and a What's new notice after updates
- Notices show how long they will stay and close when clicked`
	},
	{
		version: '2.0.0-beta.2',
		date: '2026-12-21',
		body: `- **Stats you can arrange:** a Customize button on the range bar lets you move sections up or down and hide the ones you don't want. The total and the activity chart now flow together instead of sitting in separate cards
- **Tabs move like a drop of water:** the marker stretches towards the new tab, settles, and tabs light up under the pointer and when pressed. Mood chips on Home and Search keep the plain slide, which is lighter while the feed changes
- **Lyrics have depth:** lines farther from the one being sung get a little smaller and softer, in three steps
- **Menus, popups and dialogs are plain sheets** with a lit top edge instead of blurred glass, so nothing re-blurs while you scroll; tooltips match
- Theater: the clock no longer sits on the lyrics source pill, the backdrop keeps to one colour family instead of green and magenta patches, and F1 no longer draws a ring of bars round the cover
- The stage cover is a little smaller so the lyrics get about four lines instead of two; artist and album have a line each in the player view
- Better icons: picture-in-picture for the mini player, a presentation screen for theater
- Fixed: Audio on a narrow window keeps more room for the equalizer, and the time-of-day legend in Stats is no longer cut off
- From Limusic 1.6.0-rc.5: lyric editor drafts are now one file per song and an unreadable draft is never written over, a backup no longer carries the device link (a second computer restored from it used to pose as the first), and updated translations`
	},
	{
		version: '2.0.0-beta.1',
		date: '2026-12-21',
		body: `- **A new look, Panggung:** the player stays on the left (sleeve, record, lyrics, queue, comments, controls), pages sit on the right, and on narrow windows the player moves to the bottom
- One glass **top bar** replaces the sidebar; every page takes its colour from the playing cover
- Popups, menus and dialogs in one frosted style; Home, Stats, Library, Audio, Search, album, artist and playlist pages rearranged
- An **EQ panel** straight from the player, with a curve you can drag
- Theater mode rearranged, with a small spinning record beside lyrics or the queue
- **Recap** redrawn, full screen, with a download button and a matching share image
- **New logo** and a loading screen instead of an empty window
- Fixed: lyrics scrolling again by themselves`
	},
	{
		version: '1.3.0',
		date: '2026-12-19',
		body: `- **Offline:** lyrics for downloads are saved automatically, an **Offline ready** panel sits under Settings > Data, and the app gives up quickly when the network is down
- Animated **player backdrops** (Aurora, Orbs, Blobs, Pulse, Mesh, Cover, Auto) with strength, speed and size controls, switchable from theater mode
- **Lyric line effects**: Focus, Pop, Wave, Glitch, Glow, Neon
- Window close, minimize and mini player animations, sections that ease in as you scroll, one scrollbar style
- Fixed: switches without a knob, track rows shrinking when clicked, ghosting while scrolling on some Linux systems
- From Limusic 1.6.0-rc.4: a starving stream reloads from a fresh link, synced plays count once, a crash when dragging a Ctrl+A selection, oversized windows, and new translations`
	},
	{
		version: '1.2.1',
		date: '2026-12-13',
		body: `- The Audio page has a **Simple** view: presets, bass, treble and balance. Faders are one colour, the picked band's gain can be typed, the spectrum is smaller and can be hidden, and a clipped meter says CLIP
- Equalizer presets can be **renamed** and **duplicated**
- Mini player: a full-width seek bar with times and a preview, shuffle, repeat and like on the card, the cover takes you back to Lantun, and the queue's source is named
- Player bar: a bigger Play button, tooltips with their shortcuts, a longer seek bar
- Home: a compact header with the cover beside the track title, and row arrows that show without hovering
- Search: a left-aligned heading, three columns of For you, recent searches as chips and an Esc hint in the overlay
- Brighter secondary text on the dark themes, bigger comment like buttons`
	},
	{
		version: '1.2.0',
		date: '2026-12-13',
		body: `- A new Lantun colour, **jade**, built on the colour wheel, and a matching app icon
- The other themes use the same formula under new names: Senja, Samudra, Kopi, Gemerlap, Embun. Material You and Mono are unchanged; AMOLED stays black with a jade accent
- Floating rounded panels on every theme, set in Google Sans
- iOS-like motion: popups spring, the tab marker slides, buttons give a little when pressed. The Motion setting still applies
- Stats are laid out as cards, and their numbers count up
- YouTube Music's charts sit under the moods on the Search page`
	},
	{
		version: '1.1.3',
		date: '2026-12-13',
		body: `- The Audio page no longer stutters while music plays or while you scroll, and the spectrum keeps moving during a scroll
- Equalizer: a fader per band with the sound's level behind it, one panel for the picked band, and **Mute, Solo and Bypass** per band
- The equalizer's curve and band points are drawn over the spectrum
- Box meters for Input and Output, plus loudness and true peak; the numbers run to their next value
- Multiband compressor: 2 to 8 bands, Mute, Solo, Bypass, upward mode and dry/wet mix
- Multiband clipper: Bypass per band
- Knobs and faders turn with the mouse wheel without a click first
- Long preset lists scroll`
	},
	{
		version: '1.1.2',
		date: '2026-12-13',
		body: `- Crossfade no longer drops to silence between songs: the silent start of the next one is skipped`
	},
	{
		version: '1.1.1',
		date: '2026-12-13',
		body: `- Home: the animated logo on the right is now the cover of what is playing; click it to open the player
- Switching tabs no longer animates twice
- A new Audio icon in the sidebar, and an icon for each effect on the Audio page
- Audio page: a **Full boost** switch removes the safety limiter, so EQ and bass hit as hard as set (loud peaks may distort)
- Audio page: stack effects as you like, including several equalizers, each with its own bands
- Ten new effects: high-pass, low-pass, noise gate, de-esser, exciter, bass enhancer, crystalizer, auto gain, crossfeed and echo
- Effect graphs for filters and dynamics, and you choose what the page shows
- Spectrum: a 120-band detail option, a hover readout, floor, fill and grid settings; it now draws only when something changes
- On Linux with PipeWire the spectrum reads the app's own sound and runs an FFT: 120 bands by default, much lighter and finer in the bass
- Effects are now rotary knobs grouped in boxes: drag, scroll, arrow keys or type; double-click for the default
- New: a **room reverb** with 10 rooms to start from, a three-band compressor with knee, solo and mute, a soft clipper and a three-band clipper
- Audio page: an on/off switch beside the effect name, one column per band, and effect names that are no longer cut off
- Equalizer: Graphic and Parametric now look different, and live level bars sit behind the sliders
- Theater and mini player have their own buttons in the title bar
- Floating lyrics show the line before and after, at one steady text size
- Stats page and Recap redesigned; the Recap card shows covers of downloaded songs and the Lantun name
- Home: the chip row no longer blinks while scrolling
- The equalizer is laid out like a hardware one: presets inside it, a column per band with dials, a wave of the sound under them, and balance, bass and treble dials
- Headphone correction (AutoEQ) is its own effect, and its bands can be changed
- Choose the Audio page\'s animation rate (30, 15 or off); the spectrum follows the sound sooner
- Editing is lighter: sliders follow the pointer, the moving parts slow down while you drag, and the spectrum no longer scrolls away
- The lyric sweep draws 30 times a second to save CPU; **Smooth animation** in Settings brings back every frame`
	},
	{
		version: '1.1.0',
		date: '2026-12-13',
		body: `- A new look: a slim icon sidebar, a home with large headings, an L logo that plays along with the music, and quick picks
- A clean title bar: the buttons at the top right are now one **...** menu
- Search is a centred popup (**Ctrl+K**), and the Search page is centred too
- Settings rebuilt: six groups, smaller tabs, and an account card
- Tidier player and mini player; the right panel folds; the sidebar width can be dragged
- A **Mono** theme and a **living cover** option
- Animation: lyric breaks that fill, a storage ring, tab transitions and content that reveals on scroll, all following the Motion setting
- A new Lantun logo
- Security updates to dependencies`
	},
	{
		version: '1.0.0',
		date: '2026-12-12',
		body: `- The app is now **Lantun**. Your settings, library and sign-in carry over
- Includes everything in Limusic 1.6.0-rc.3: automatic backups, whole-line lyrics, tempo and pitch above the player bar, and many fixes
- A new song shows at once on Play and Next: the bar and lyrics no longer wait on the previous one
- The visualizer in the player view is gone; the analyzer on the Audio page stays`
	},
	{
		version: '1.2.0-rc.20261208052452',
		date: '2026-12-08',
		body: `- Theater mode opens and closes with a growing disc, and the app behind it steps back
- **F1** now turns the cover and lyrics into the stage, hiding the controls and queue in sequence
- A slowly moving background made from the cover; it stops when the song is paused, the window is hidden, or Motion is Calm or Off`
	},
	{
		version: '1.2.0-rc.20261207201350',
		date: '2026-12-07',
		body: `- **Headphone (AutoEQ)** on the Audio page: search about 8,850 headphone and earbud profiles and apply one. The list is downloaded from GitHub once; your search stays on this computer
- Every built-in preset now also comes in a 31-band version, with new Electronic and Night presets, and your presets can be exported and imported as a file
- Switching between the player and the mini player no longer shows an empty window while the other one loads
- A background sign-in refresh for the same account no longer redraws the whole app
- The app stops retrying a session refresh that does not help`
	},
	{
		version: '1.2.0-rc.20261207193645',
		date: '2026-12-07',
		body: `- **Audio page** rebuilt as an effects rack: equalizer, bass, treble, compressor, limiter and stereo, each switchable, removable and reorderable
- 5 to 32 equalizer bands with vertical sliders, balance, input and output meters, and **APO / AutoEq** preset import and export
- A full-width filled visualizer with its own style, height, smoothing, peak hold, colour and range settings
- Fixed: seeking no longer puts back the equalizer values from before your last change
- Lyrics keep their word sweep while you scroll; line motion is softer; the player spectrum is a smooth filled shape
- **F** or **T** opens and closes theater mode
- From upstream 1.6.0: back up and restore your data (Settings > Data & storage), seek from the lyrics editor timeline, and six fixes`
	},
	{
		version: '1.2.0-rc.20261207153705',
		date: '2026-12-07',
		body: `- **Audio page**: the equalizer popup is now a full page with 10, 15 or 31 bands or parametric filters, a draggable response curve, preamp and output gain, bypass and your own presets. Your old 10-band settings carry over
- The spectrum analyzer reads **31 bands** from the sound you hear
- **Recap** has new pages: months, best streak, most repeated song, days of the week, new artists, favourite decade and a comparison with last year, all from this machine's history
- Recap follows the Motion setting
- The visualizer button shows which mode is on
- Offline, pages and searches that have nothing saved now say so and link to your Library; likes and playlist changes say they need a connection
- Indonesian translation completed`
	},
	{
		version: '1.2.0-rc.20261206204930',
		date: '2026-12-06',
		body: `- **Motion**: a new Motion setting (Full, Calm, Off) in Settings > Appearance drives every animation; the system's reduced-motion setting always wins
- Active tabs, sidebar links, filter chips and the Song/Video switch now slide to the new item instead of switching in place
- Theater mode opens with a circular wipe from the button, and **F1** hides the controls in sequence while a thin progress line draws itself
- The mini player is bigger and quieter: **600x200** (360x104 compact), only previous, play and next on the card, everything else in a ... menu
- Playlist, album and artist covers are saved on this machine and show offline; a picture that fails to load no longer shows a broken-image mark
- Scrolling lyrics or the queue while a song plays is smoother: the spectrum, the seek wave and the cover lyric sweep pause while you scroll
- Lyrics open on the line being sung, not at the top
- Clicking empty space around the player no longer closes it; the arrow, **E** and **Esc** still do
- The song title is no longer pushed off the bottom when the visualizer is on`
	},
	{
		version: '1.2.0-rc.20261206195343',
		date: '2026-12-06',
		body: `**Offline**
- Home, Library, Liked, playlists and Search now show the saved copy within about 6 seconds instead of ~30 when the network is down
- A quiet **Offline** pill in the title bar; the page refreshes by itself when the network returns
- Offline pages only list songs you can actually play, with their cover saved on this device; search looks through those songs locally
- A fetch that is merely slow still finishes in the background and refreshes the page

**Lyrics**
- Search finds songs by what they sing, on the Search page (indexed lyric lines)
- A floating lyrics window that no longer cuts long lines: text wraps and the font shrinks with the window
- Lyrics open on the line being sung, not the top; scrolling by hand is passive, and the way back to the active line glides
- New hierarchy and easing for lyric lines, with more readable dim lines on light themes

**Player**
- Spectrum analyzer from the real audio, with three modes: off, bars, visualizer
- **F1** hides the UI for a full-screen lyrics view
- Three-zone player bar; secondary controls move into a "..." menu below 1100px
- Bigger click area for the seek and volume sliders

**Look**
- Better contrast on Tokyo Night, Breeze, Neon and the dark Default theme
- Sentence-case labels, no grow-on-hover, calmer shadows
- Lyrics glow is off by default (it was costly on the CPU)
- Search results are capped in width

**Fixes**
- NVIDIA detection now sees the loaded driver
- Clear caches is no longer slow
- Recap share card no longer blank (CSP)`
	},
	{
		version: '1.2.0-rc.20261205143346',
		date: '2026-12-05',
		body: `- Fixed the Recap's share card showing blank
- A song that failed to cache, or was cut off by quitting, is fetched again later
- Songs are translated as they play, so the translation is there offline
- Untimed lyrics are looked up again after a few days for a timed version`
	},
	{
		version: '1.2.0-rc.20261205141442',
		date: '2026-12-05',
		body: `- Offline: your playlists, Liked and Library songs are saved in full while you are online and refreshed every 15 minutes; search finds the songs stored on this device
- Fixed the lyrics jumping when the window came back, and after a click beside a line
- Offline Mode no longer sends lyrics to be translated`
	},
	{
		version: '1.2.0-rc.20261204234150',
		date: '2026-12-04',
		body: `- The line under the cover now follows your lyric style and shows the translation, like the lyrics views
- The light blur scales with the text, so the widget is as readable as theater mode`
	},
	{
		version: '1.2.0-rc.20261204223432',
		date: '2026-12-04',
		body: `- **Fixed: your sign-in and Groq key were lost at every restart.** The key that encrypts them was never really saved. Sign in and enter the Groq key **once more**; they stay from then on
- Indonesian lyrics are recognised more reliably, so they are translated to English instead of back into Indonesian
- Opening the lyrics tab scrolls smoothly to the sung line`
	},
	{
		version: '1.2.0-rc.20261204220948',
		date: '2026-12-04',
		body: `- This build is now **1.2.0**
- Brought in upstream Limusic 1.5.0: crossfade when you change songs, a playlist hotkey, Listen Together room links, Lrc.Red as a lyrics source in Boidu's place, and lyric editor drafts. Genius and lyrics.ovh stay
- Scrolling lyrics by hand is lighter, and the way back to the sung line is a smooth scroll
- Lyric lines are rebuilt when the window appears, for the blur and scroll that stayed off after starting into the tray`
	},
	{
		version: '1.0.0-rc.20261204214554',
		date: '2026-12-04',
		body: `- Offline: Home, the library, playlists, albums, artists and history now show the copy from the last time you opened them online, and your account photo stays
- **Library ▸ Downloads** is a song list like **Songs**: play all, shuffle, search and remove, with downloads in progress above it`
	},
	{
		version: '1.0.0-rc.20261203053805',
		date: '2026-12-03',
		body: `- Fixed a lyrics source picked by hand going back to Automatic: a translation still running for the old source wrote over the pick
- A pick that could not be saved now says so`
	},
	{
		version: '1.0.0-rc.20261203051308',
		date: '2026-12-03',
		body: `- Brought in upstream Limusic 1.5.0-rc.5: **Limusic Recap** (your year in listening), a window that crashes or freezes reloads itself, and fixes for skipping, crossfade, the queue and collaborative playlists
- Scrolling the lyrics by hand is smooth again: the line blur steps aside while you scroll`
	},
	{
		version: '1.0.0-rc.20261203050033',
		date: '2026-12-03',
		body: `- Translation sits under each line, with a direction per language (Indonesian to English, others to Indonesian by default); the per-word translation is gone
- Groq now gets the song's title, artist and album and the whole lyric; Google is told the source language and retries lines it left untouched
- Word highlighting fills the way Liner does it, lines fade out slowly and nearby lines have a light blur
- Kugou works again and times lyrics word by word where it can; search hits must match by title and length
- Every song that starts playing is cached for offline replay
- Fixed: Genius lyrics crashed the lookup, a resumed download could corrupt a file, equalizer boosts clipped, and encrypted credentials are handled more safely`
	},
	{
		version: '1.0.0-rc.202612022026',
		date: '2026-12-02',
		body: `- Downloads and the automatic long-term cache always keep the best audio available (Opus over AAC where YouTube offers both), regardless of the streaming quality you've picked to save data while listening
- Library ▸ Songs has a toggle to show only what's downloaded or local
- A broken or expired account photo now falls back to a plain person icon instead of the browser's broken-image glyph`
	},
	{
		version: '1.0.0-rc.202612020521',
		date: '2026-12-02',
		body: `- Tracks you actually listen to are cached automatically, so a replay — even offline — never re-downloads them. Capped and adjustable in **Settings ▸ Data & storage**
- Clicking Download on an already-cached track promotes the file instead of fetching it again
- A small dot marks a downloaded track's cover wherever it's listed
- A persistent "Offline Mode" badge sits next to the track title while that mode is on`
	},
	{
		version: '1.0.0-rc.202612012313',
		date: '2026-12-01',
		body: `- Fixed covers and downloaded thumbnails failing to load (empty asset-protocol scope)
- Library ▸ Downloads: the same list Settings has, with toasts on delete/cancel
- The Download button disables itself while offline, with a tooltip saying why
- A clicked track shows a loading spinner instead of sitting inert until it starts
- Local thumbnail paths no longer leak to Discord presence, device link or Listen Together; thumbnail fetches are host-allowlisted and size-capped`
	},
	{
		version: 'fork import',
		date: '2025-01-01',
		body: `Forked from [SimoHypers/limusic](https://github.com/SimoHypers/limusic) with offline downloads and lyric/player work already in place, then extended with:

- Playlist and album download, with instant download cancellation
- Lyric translation via Google Translate, and update checking turned off for this build
- A 10-band graphic equalizer, Poweramp-style
- The accounts table's session cookie encrypted at rest`
	}
];
