# UI performance

Rules for any visual effect in `ui/`: blur, shadow, transition, animation, `will-change`,
`backdrop-filter`, a `requestAnimationFrame` loop, or a long list. Each one below was measured after
a lag report, and each cost real users frames before it was written down.

What following these rules has cost, and why they are hard to follow, is in
`UI-PERF-COMPLAINTS.md`. Add to it when an effect fights you.

## Price every effect against a page that is always repainting

A screenshot of the app is static; the running app never is. While a song plays the player bar
repaints four times a second (position ticks), the lyrics sweep repaints every frame, and a pointer
moving across a shelf hovers a new card every few frames. An effect costs whatever it adds to *those*
repaints, multiplied by how often they happen.

The app also ships on three engines that price the same CSS differently:

| Platform | Webview | Engine |
|---|---|---|
| Linux | WebKitGTK | WebKit |
| Windows | WebView2 | Chromium |
| macOS | WKWebView | WebKit |

Something cheap on one can be the lag report on another. Lag reports come from laptops with
integrated graphics, not from the machine the effect was written on.

## A pass is priced per mounted element, and WebKitGTK charges the most

A change the size of one card still walks what is mounted: style from the invalidated ancestor
down, layout from the document root (nothing in the app is a layout boundary), layers for the
whole page. So what a frame costs follows how much is mounted, not how much changed, and each
engine has its own rate. Rebuilding style and layout for the same Home feed, 3795 nodes, on one
desktop (i5-8400):

| | shelves skipped by `content-visibility` | every shelf forced visible |
|---|---|---|
| Chromium 158 | 10-13 ms | 35-47 ms |
| WebKitGTK 2.52.1 | 76 ms | 219 ms |

Six times, before any effect is involved. Where that time goes on WebKitGTK, by sampled stack
(the shares overlap): resolving `::before` and `::after` styles 19%, because Tailwind's
`*, ::before, ::after` reset matches every element and WebKit then resolves both for each one;
collecting matching rules 18%; cascade and apply 23%; building renderers 12%; layout 43%, of which
updating layer positions 18% and inline SVG icons 9%. Chromium scrolls and animates off
the main thread, so the same pass shows up there as CPU, not as dropped frames, until the CPU is
weak: at 6x throttle it drops them too.

Most of the lag fixed in this file was one trigger of a page-sized pass removed at a time. The
rules below that reduce what is mounted, or stop a small event asking for a pass, are the ones
that move every surface at once.

## Rules

**Mount what the screen shows.** A shelf renders the cards its rail can show plus two; the slots
past the right edge keep their box, so the rail's width, snap points and arrows don't change, and
get their card as the rail scrolls toward them (`Shelf.svelte`). Home went from 3795 nodes to
2275, and on WebKitGTK a wheel scroll went from 62-67% of the main thread with 32-41% of frames
over 20 ms to 42% and 23%; going back to Home, worst frame 204-220 ms to 130-148 ms. On Chromium
at 6x CPU, with the `shown` rule below as well, the same scroll produced 40% more frames (p95 84
ms to 50 ms) and going back to Home went from 600-700 ms to about 400. Lists do the same with
`rows.svelte.ts`. The queue is the exception still standing: up to 200 songs it mounts every row
so an edit can slide them, and with 150 that makes opening the player view one 281-291 ms block
on WebKitGTK (98-104 ms windowed) and about 800 ms on Chromium at 6x.

**A view that covers the page takes the page out of rendering.** The player view and theater mode
sit over `<main>`, and the page under them was still restyled whenever the document was, on every
song change included (the artwork accent writes custom properties on `<html>`), for nobody to see.
`+layout.svelte` sets `<main>` to `display: none` once either view's fly or fade in is done, parks
every scroll offset inside it, and puts both back as the view starts to leave. WebKitGTK 2.54, the
player view open over Home with a 192-song queue: a simulated song change went from about 210 ms of
main thread to about 135, one artwork accent restyle from 140-184 ms to 87, and the view sitting
open from 87 ms per 2 s to 24. Closing the view pays the rebuild instead, its first frame 98 ms to
139. `content-visibility: hidden` is no substitute: WebKitGTK still resolves style under it, 157-160
ms against 140-159 with the page shown.

**Something that appears on hover goes to `shown`, never `opacity-100`.** Write
`opacity-0 group-hover:shown`. WebKit gives an element below full opacity a layer of its own, and
the style change that creates or destroys that layer asks for a layout, which runs from the
document root: twice per card the pointer crosses, more with a play button and a menu button
fading too. `shown` is opacity 0.999 (`layout.css`), so the element never leaves its layer and the
pixels are the same. WebKitGTK, hovering along a shelf: 8.0% of the main thread to 6.4%; scrolling
under a resting pointer: 42% to 34%, frames over 20 ms 23% to 13%. Not for an element that is on
screen at rest, which would paint through an offscreen group every time.

**Nothing is inserted under the pointer.** A control that shows on hover is mounted from the start
and shown with `invisible`/`visible` or opacity. An insert dirties layout from the root, and a
shelf's arrows used to be inserted the first time each shelf was hovered or scrolled past.

**Hover animates colour.** `transition-colors` on hover is always fine. A transform animation
(`scale`, `translate`, `rotate`) on hover belongs only on a single element the pointer is directly
on, like one play button (`hover:scale-105`). On anything repeated (cards, rows, sidebar items, a
`group-hover:` target) the pointer starts one per item it crosses, and on Chromium each start and
end re-layerizes the whole page. Removing the card zoom, the stacked-sheet lift and the sidebar icon
zoom, together with the `.art-wash` change below, took Home from 46-52% of frames over 20 ms to 7-9%
(#341). Cards may keep a `transition-opacity` fade.

**Rows in a scrolling list carry no transition at all.** Reveal a row's buttons with `invisible
group-hover:visible group-focus-within:visible`. Rows stream under a stationary pointer while
scrolling, so every row takes and drops `:hover`: the row's `transition-colors` and its faded
controls were each about 30% of the queue's dropped frames, and together about 90% (#311,
`TrackRow.svelte`).

**Blur a small source, once.** A blurred artwork backdrop uses a 96px thumbnail
(`thumb(url, 96)`: a 40px blur discards everything finer). The image and the gradient that fades
it out sit together in one clipped wrapper that carries the `.art-wash` class; promoted separately,
the two layers land a pixel apart while scrolling and a line of raw wash flickers at the fade's
edge (`HomeHero.svelte`). Inside it, the image is clipped a few rem above the wrapper's bottom,
where the fade is already opaque: clipped at the same edge as the fade, a zoom like 90% puts that
edge on a fractional pixel, both half-cover the last row, and a steady line of artwork shows
through. `.art-wash` puts that wrapper on its own layer on WebKit only, because
the same promotion made the lyrics panel drop every frame on Chromium (#341, `layout.css`). A
full-screen blur is baked into a small canvas once per track and upscaled (`artroom.svelte.ts`,
the backdrop of theater mode and the player view).

**`backdrop-filter` goes on small elements over still content.** A backdrop filter re-runs whenever
anything under it repaints. Over the whole window that means four times a second while music plays,
which is why dialog overlays are plain `bg-black/80` (#341: Settings, idle with a song playing, from
15% of frames over 20 ms to 0%). A sticky header over scrolling content turns opaque when pinned (`routes/+page.svelte`).

The same goes for large dialogs: `dialog-content` carries `bg-popover` and must not get the frosted
popover rule, or its blur runs on every frame the page under it moves (Lantun 2.2.0). A held
switch's knob does blur: it is tiny, over a flat track, and only while pressed.

**Shadows on repeated cards fade in as a layer.** Cards have no resting shadow, and the hover shadow
is a pre-blurred element whose opacity changes (`MediaCard.svelte`). WebKit rasterizes in tiles and
re-blurs every shadow in a tile when one card in it repaints; a resting `shadow-sm` was three
quarters of the hover cost.

**Per-track and per-tick writes land on a leaf element.** Writing a custom property on `<html>`
restyles the whole document: 160-200 ms and about 10 MB that WebKitGTK never gives back, per write
(#217). Transitioning a registered (`@property`) custom property does that once a frame. Keep the
artwork tint to the fills listed in `layout.css`.

**A control that sets a root token previews on a leaf and commits on release.** A slider or colour
picker writing `<html>` per pointer move queues one whole-document restyle per move. The old
Appearance tint slider took 5.6-8.2 s of main thread to play out a 0.75 s drag on WebKitGTK 2.52
(~120 ms a frame). Now a drag only restyles `ThemeMock`, which carries its own `theme-<id>` class and
inline overrides, and `<html>` is written once on `onValueCommit`: the same drag runs at 16 ms frames
with nothing blocked. Keep the live preview to one miniature: seven gallery miniatures following
the drag cost 60 of 150 frames at 4x CPU on Chromium, the single preview none
(`AppearanceSettings.svelte`).

**A `requestAnimationFrame` loop runs only while its output is on screen and changing.** Gate it the
way `LyricsView.svelte` gates the karaoke clock (`needsFrameClock`), so the app reaches idle frames.

**Layout is read on demand, never at mount.** Reading `scrollWidth`, `clientWidth`,
`getBoundingClientRect()` and friends right after content is inserted forces the engine to lay out
everything just mounted, synchronously, before `content-visibility: auto` has skipped anything
off-screen. `Shelf`'s arrow check ran in a mount `$effect` and made going back to Home take ~870 ms
on WebKitGTK instead of ~250 ms, 640 ms of it in that one read. Measure from a `ResizeObserver` or
an `IntersectionObserver`: their callbacks run after layout, so the reads are free, and a
`ResizeObserver` also fires when `content-visibility` brings a skipped box back (`Shelf.svelte`,
one observer for every shelf). A scroll listener is the wrong place too: it runs before the
frame's layout, so a `scrollTop` read there forces one whenever anything is pending, which while
Home scrolled was a fifth of the main thread's samples. "Has this scrolled past 400px" is an
`IntersectionObserver` on a 400px strip (`routes/+page.svelte`).

**Long lists are windowed.** Use `rows.svelte.ts` for anything that can reach hundreds of rows.
`content-visibility: auto` pays off only on lists that genuinely mount thousands of rows
(`TrackRow`'s `lazy` prop); on a windowed or short list it costs more than it saves (#311).

**Wheel and touch listeners are passive.** One that must call `preventDefault` is bound only while
it is needed (`zoom.svelte.ts`): a non-passive `wheel` listener on the window takes every scroll in
the app off Chromium's compositor thread.

**Full-screen elements hold still.** A moving viewport-sized layer damages the whole viewport every
frame and drags every other repaint along with it (`TheaterMode.svelte`).

**A full-view canvas draws on a budget, not once per source frame.** Every draw of the ambient
glow repaints the whole player view, in the web process and again in GTK. The AppImage runs GTK on
X11, where repainting a window that holds a GL surface costs two GLX round trips and a pixmap
readback per paint, and GTK's buffer-age damage drags a full-view repaint into the next paint or two
as well. One draw per frame of a 24 fps video cost 34% of a core on the AppImage's WebKitGTK;
capped at 15 draws a second (`GAP` in `Ambient.svelte`) it costs 24%. The glow's frame blend
smooths over 0.3 s anyway, so the extra draws bought nothing visible.

**What repaints every frame neither moves nor carries a filter.** The karaoke sweep repaints the
word being sung every frame. A `drop-shadow` glow on each sung word made WebKitGTK run the filter
again on every one of those repaints: the lyrics tab went from 56% to 70% of a core, and frames
over 20 ms from 3% to 11% (WebKitGTK 2.52.1, a song playing). Raising each word two pixels as it
was sung cost 40% to 49% as a CSS transition and 46% to 57% written per frame. Both went; only a
held note, at most a word a line, crests and glows (`lyricmotion.ts`), which costs 37% to 49% on a
lyric where every line ends on one. Moving whole lines is cheap: the lyrics' cascading scroll, a
`translate` animation on every line on screen, measured within noise. The glow is a clear copy of
the letters under a fixed `text-shadow`, faded by opacity: a `drop-shadow` filter over the swept
letters glowed as a box.

The lyrics view blurs (`blur-[0.03em]`, so it is as thin on the widget as in theater mode) only the lines within five of the sung one, never the sung
line itself, and does not transition the blur, so a filtered line is not redrawn by the sweep. Its
cost has **not** been measured; measure it before widening the range or the radius.

**A scroller next to animated content gets its own stacking context.** On WebKitGTK, a transform
transition blanks the scrollbar of a scroller painted after it in the same stacking context, for as
long as the transition runs. The lyrics run one per sung word, so theater mode's queue scrollbar
blinked several times a second: missing in 10 of 30 screen captures, 0 of 30 with `relative z-0` on
the queue's column (#343, `TheaterMode.svelte`). `will-change: transform` fixes it too, but costs a
layer the stacking context doesn't.

## Linux: presenting a frame has its own price

On Windows and macOS a frame goes from the engine to the screen on the GPU. On Linux it goes
through GTK3 first, on the UI process's main thread, and what that costs depends on the window, not
on the page. A 60px animation that costs the web process 0.4 ms a frame, WebKitGTK 2.52.1, CPU per
frame:

| path | UI process | web compositor | Xwayland |
|---|---|---|---|
| Wayland, webview with an alpha channel, 1300x720 | 3.2 ms | 0.4 ms | |
| the same at 1900x1000 | 5.4 ms | 0.4 ms | |
| Wayland, opaque webview, 1300x720 | 1.1 ms | 0.4 ms | |
| the same at 1900x1000 | 1.4 ms | 0.4 ms | |
| X11 with the NVIDIA SHM path, 1300x720 | 1.7 ms | 2.0 ms | 2.8 ms |
| the same at 1900x1000 | 2.4 ms | 3.4 ms | 4.4 ms |

The alpha channel is the Wayland cost: with it, GTK uploads its own drawing of the whole window as
a second texture to blend the webview over, every frame. The window is transparent so the page can
round its corners and leave a hole for mpv's picture. 1.4.0 dropped the alpha channel whenever
neither was up (maximized, theater mode, a system frame) by giving the webview an opaque
background, and 1.4.1 took that back out: it had only ever been measured on NVIDIA. An opaque
background is not a free switch: WebKit moves its swap chain to a buffer format without alpha and
stops clearing it each frame, so test it on Intel or AMD before trying it again. Where GTK has no
GL, 2.54 cannot draw the transparent window at all (#728): WebKit turns acceleration off and draws
only what changed, so the rest of the window is see-through. There the webview is made opaque from
the start (`opaque_without_gl` in `lib.rs`; `GDK_GL=disable` reproduces it). Before that, on
Wayland, the app starts itself again on XWayland, where GTK gets GL through GLX instead
(`relaunch_on_x11`): painting on the CPU makes every hover lag at full HD. Rounding it in GTK instead
(clip the toplevel's `draw` to a region of pixel rows, which keeps the texture on its direct path)
measured 1.8 ms at 1900x1000, but the edge is stepped unless GTK also paints an anti-aliased fringe
in the theme's colour; not built.

So on Linux an animation is never free, however small: anything that presents sixty frames a
second costs the UI process 7-20% of a core by itself. Prefer an effect that ends over one that
loops, and see the rule about `requestAnimationFrame` loops above.

**Check which renderer a Linux build is on before you measure or tune for it.** Open
`webkit://gpu` in that stack. Debian, Ubuntu, openSUSE and Gentoo patch WebKitGTK to switch
hardware acceleration off when the GPU is NVIDIA (`Policy: never`, WebKit bug 262607), and the
AppImage bundles Ubuntu's. So on NVIDIA the AppImage, and the .deb on those distros, paint every
frame on the web process's main thread, on X11 or Wayland alike, and the NVIDIA renderer defaults
in `run()` did not apply there. Fedora and Arch don't carry the patch, so dev and the .rpm are
accelerated. Software painting is cheaper on a steady animation and much worse on a transition:
WebKitGTK 2.52, GTX 1060, `framecost.py`, the shipped AppImage against dev: navigating between
Home and Library p95 40 ms against 21-34 ms, opening the player 14% of frames over 20 ms against
4-6%, while hovering a shelf costs 31% of a core against 42%. A transition tuned in dev is untested
for NVIDIA AppImage users until it has run in the bundled stack. `WEBKIT_FORCE_DMABUF_RENDERER=1`
turns acceleration back on in a patched build and means nothing to an unpatched one; `run()` sets it
under NVIDIA on Wayland, which is also where the AppImage now runs on a Wayland session, and on X11
since #936: painted in software, a music video flickers wherever the page repaints over it. That
costs the 25 points of a core on a steady animation noted in `UI-PERF-COMPLAINTS.md`.

## Engine-specific CSS

`app.html` puts a `chromium` class on `<html>` under WebView2. Use it only for a difference you have
measured in both engines, and scope the WebKit-only side with `html:not(.chromium)`, as `.art-wash`
does.

## Measuring

Switch one effect off, re-measure, and compare. Every rule here came from that, and several
plausible culprits (scrollbar styling, border radius, cover images, SVG icons) measured as nothing.
So did, on WebKitGTK 2.52 with Home scrolling: `decoding="async"` and `loading="eager"` on covers,
`contain: strict` on the cover box, the sticky header, container queries, containing the seek bar
against its four layouts a second, and hiding the page under the open player view.
`content-visibility: auto` on shelves is worth keeping: without it the same scroll costs half
again as much.

When frames drop and no effect explains it, find out which pass is running and who asked for it.
Sample the web process's main thread (`eu-stack -1 -p <pid>` in a loop, with `DEBUGINFOD_URLS`
unset or every sample waits on a download; Fedora's WebKitGTK carries enough symbols to name
WebCore's functions) and bucket the stacks into style, layout, compositing, paint and script. A
scroll that is mostly layout is not a scroll problem. Then break on
`WebCore::RenderObject::markContainingBlocksForLayout` in `gdb` and read who dirtied it: that is
how the opacity rule and the inserted arrows were found, after three ablations had missed them.
Count CPU per thread from `/proc/<pid>/task/*/stat`, not per process: the web main thread, the
compositor thread and the UI process answer three different questions.
For the AppImage's own WebKitGTK, `framecost.py` runs on the extracted bundle's libraries: source
its AppRun hook with `APPDIR` set, put the AppDir's library directories first on
`LD_LIBRARY_PATH` as `AppRun.wrapped` does, and run from its `usr/`, where the bundled WebKit looks
for its helper processes. No build of the app is needed.
Measure in the engine the report comes from, with the CPU throttled to 4x or more, and with a song
playing. Put the before/after numbers in the comment next to the effect, so the next person can see
what removing it would cost.

## 2026-12-06, lyrics, spectrum and what stays banned

- **Lyrics motion** (`9a1d0453`): active line 320 ms ease-out-expo, fade-out 700 ms, scale 1.03, with an
  opacity hierarchy. On light themes the dim lines are lifted for contrast: next .85, upcoming .70,
  past .45 (`4efcebb6`). `CoverLyric` animates opacity and translate only, no blur filter (`5f146a28`).
- **Scrolling:** the wheel listener is passive; after a manual scroll the return to the active line is
  the same glide as auto-scroll, not WebKitGTK's smooth `scrollTo`. First placement is instant once the
  scroller has a size (ResizeObserver) and for 1.5 s after opening (`69ec9d6b`).
- **Floating lyrics window:** the font shrinks with the window and long lines wrap in full, with no
  line-clamp (`91527729`).
- **Spectrum** is event-driven from Rust (~30 Hz, only on change) with no rAF of its own; it subscribes
  only while visible. The radial visualizer smooths bands (fall at most 18%) and caches its colours
  (`d29b9aa2`). Lyrics glow now defaults to 0 (per-word drop-shadow is costly on the CPU).
- **Still banned:** large `blur`, `backdrop-filter` and big masks.
- **Untested suspect:** the gradient `mask-image` around `<LyricsView compact />` in
  `MiniPlayer.svelte` (~line 432). Not measured yet.
- **Caveat:** these changes were checked in Chromium, not WebKitGTK; numbers do not transfer. Measure in
  WebKitGTK before trusting them (see Measuring).

**Decoration yields to a scroll.** `scrolling()` (`lib/scrolling.ts`) is true for 150 ms after any scroll event; the spectrum canvas, the M3 seek wave and the cover-lyric sweep clock skip their frame while it is. Chromium at 8x throttle, playing, scrolling the lyrics fast: median 27.7 -> 17.5 ms, p95 65 -> 42, frames >33 ms 35 -> 16. Chromium, not WebKitGTK.

## 2026-12-12, loops added in 1.2

Three loops, all `translate`/`scale` on one layer each, none measured on WebKitGTK yet:

- Home's wave (`HeroWave.svelte`): runs only while music plays, the hero is on screen, the window is
  visible and Motion is Full.
- Living cover (`.living-cover`, off by default): a 24s drift of the artwork, paused with playback.
- Mono theme is not a loop, but puts a static `grayscale` filter on every picture. Check scroll frame
  times with it on before making it anyone's default.

The sidebar opens and closes by snapping its width once and animating `translate`/`opacity` only.

## 2026-12-23, loops and timers added in 2.2.1

None of these has been measured, on any webview.

- **Moving background** (`[data-flow]`, on by default, Settings > Appearance): the window's cover light
  drifts with `transform` only, stepped to about 15 frames a second. It runs only while music plays, at
  full motion, with the window visible. This breaks the "nothing loops while a track plays" habit of
  the queue rows on purpose (asked for). Measure it first if playback CPU or GPU goes up, above all on
  WebKitGTK and under glass surfaces.
- **Floating lyrics click-through** asks for the cursor position every 200 ms while it is on.
- **One-shot blur:** a new track's title animates `filter: blur` once (`.focus-in`). Small text, one
  element; keep it off rows and large areas.
- **Vinyl sheen** is a second animation on the record's `::after`, turning with the first.

## 2026-12-29, the cinematic lens stack and the angkasa sky

The per-scene lens stack (directional key light, anamorphic flare, vignette, chromatic rim, depth-of-field,
grain) reuses the single existing `.kx-light` rig in `kinetic/css/light.css`; it adds **no** new full-screen
layer. DoF is a static `filter` on the still cover/scope only, and it transitions solely when the chorus
racks focus, so nothing is re-painted per frame. Motion blur is a short one-shot `filter` smear on word/line
swaps (`styles/common.ts`), never a looping filter on moving objects.

`angkasa` gains one shared WebGL canvas (`webgl/sky.ts`, analytic stars, no texture fetches) with the same
adaptive render-scale governor as the hall; it is skipped in light/calm mode and falls back to the CSS night
when WebGL is refused. The 3D word icons are static `background-image` cut-outs with a transform-only breathe.
Not measured on real hardware beyond the existing UHD 630 passes; keep the one-canvas-per-style rule.

## 2026-12-24, the rain background (2.2.2)

Off by default, and **not measured on real hardware** (only software GL in headless Edge, which says
nothing about a GPU). While it shows, per frame (30 or 60 fps): a full-window WebGL2 pass, two texture
uploads (fog at half the window's size, drops at full), and a 2D canvas over the view. About every 30 ms
it also reads the layout of what rain can land on (`querySelectorAll` plus rects, every 80 ms where no
lyrics show). It stops while the window is hidden. "Auto resolution" drops the render scale after 3 s of
late frames. Measure before making it anyone's default, above all on WebKitGTK.

## 2026-12-13, motion in 1.2.0

Curves are Apple's sheet curve and a light spring (`--ease-spring`, a CSS `linear()`), set once in the
motion tokens. Popups animate `scale` and `opacity` only; there is no `backdrop-filter`, which
WebKitGTK re-runs on every repaint under it. A press scales a button to 0.96 (`@layer base`, so a
control's own `scale` wins). Not measured separately on WebKitGTK.

## 2026-12-13, the Audio page stutter

Measured in WebKitGTK 2.52.6 on Intel UHD 630, the page loaded with a stand-in backend feeding the
spectrum and meters. One core; "before" is the 1.1.2 layout.

| | before | after |
|---|---|---|
| Playing, idle | 94%, 41 fps, p95 53 ms | 13-18%, 60 fps, p95 17 ms |
| Scrolling | 91%, 41 fps | 14-21%, 60 fps |

What cost it, in the order found:

- **A scrolled box without a layer is repainted on the CPU every frame.** `.scroll-layers > *`
  (`layout.css`) gives the content one. Alone this took scrolling from 80-90% to under 30%, feeds off.
- **A CSS transition on a bar that updates 15 times a second redraws at every screen frame**, and a
  script animation on text repaints what is around it. Both removed.
- **Many small elements that change a dozen times a second cost a repaint each.** The meters,
  loudness rows and the level behind each EQ fader are canvases now (`meterdraw.ts`, `EqBands.svelte`).

A canvas in normal flow takes its size from its own bitmap and grows with each redraw: position it
absolutely inside a sized box. This replaces the old "drop frames while scrolling or dragging" rule
on this page.

## 2026-12-13, sweep rate and the FFT spectrum

- **Lyric sweep at 30 a second** (`lib/frames.ts`), every display frame with Settings > Motion >
  Smooth animation. Sampled on an installed build before the change (5 s, WebKitGTK 2.52.6, screen
  not recorded): web main thread 40% of a core, two Skia GPU workers 18%. The saving has not been
  measured yet.
- **Spectrum on Linux** (`src-tauri/src/audio/pwtap.rs`): `pw-record` on the app's own PipeWire stream and
  a 4096-point FFT in Rust (8192 was visibly late), 30 times a second, sent as one byte a band over an IPC channel; nothing
  while paused, silent or unwatched. It replaces the per-band filters in mpv, which cost about 10%
  of a core for 31 bands and 40% for 120 (ffmpeg CLI). Windows, macOS and Linux without PipeWire
  still use the filters. CPU of the FFT path has not been measured in the app.
- **EQ slider bars** move by `transform` set straight on the element, no re-render.
- **Audio page rate** (30, 15, off; `anim` in `spectrum.svelte.ts`) drops frames before they are drawn.
  Off also stops the analyzer. Not measured in the app yet.

## Measure animation on the GPU, not on a virtual display

A virtual X display with `LIBGL_ALWAYS_SOFTWARE=1` repaints on the CPU what the real compositor only
composites, so it prices a turning record or a drifting layer far too high (a rotate that measured 44%
of the page was free on the GPU, `UI-PERF-COMPLAINTS.md`, 2026-12-21). Use it to look at the app and
click through it, not to count CPU.

To count CPU with the real GPU, without touching the desktop: a headless KWin in a private session
bus, Lantun on native Wayland, the song started over MPRIS, the processes read from `/proc`.

```sh
# session.sh, started as the headless KWin's session application
export GDK_BACKEND=wayland XDG_DATA_HOME=... XDG_CONFIG_HOME=... XDG_CACHE_HOME=...   # a scratch profile
unset LIBGL_ALWAYS_SOFTWARE WEBKIT_DISABLE_DMABUF_RENDERER DISPLAY
target/debug/limusic-app &  APP=$!                       # vite dev must be up (devUrl)
sleep 30
total() { t=0; for p in $APP $(pgrep -P $APP); do t=$((t+$(awk '{print $14+$15}' /proc/$p/stat))); done; echo $t; }
a=$(total); sleep 15; b=$(total); echo "paused: $((b-a)) ticks / 15 s"
playerctl play; sleep 8
a=$(total); sleep 15; b=$(total); echo "playing: $((b-a)) ticks / 15 s"   # 1500 ticks = one core
ls -l /proc/$APP/fd | grep -c /dev/dri                   # nonzero: the client is on the GPU
kill $APP

# the host, in a shell of its own:
dbus-run-session -- kwin_wayland --virtual --width 1440 --height 900 --socket gpu-test --exit-with-session ./session.sh
```

Count the UI process as well as the web one (every child of the app), start from a scratch profile with
the in-app volume at zero so the run is silent, and compare variants on the same track and the same
stretch of it. Noise between runs of one variant was about 1%; between tracks, far more.

Rules learned from the same runs:

- **No `backdrop-filter` anywhere** (menus, popups, dialogs, pinned bars). Glass is a near-opaque fill, a
  hairline and a lit top edge. The Panggung spec says so; the code now agrees. **Exception,
  2026-12-22:** on Chromium, with the Glass switch on, menus, popups and the pinned bar are frosted,
  and the lyric lines blur by depth again. Not measured: re-run `perf/scroll.mjs` on integrated
  graphics, and turn these off first if it stutters.
- **A finite animation beats an endless one** wherever the endless one is decoration. An endless one
  on a composited layer (the record) is fine on a GPU; an endless one that repaints is not.
- **A tab marker that is pulled (`slidemark.ts`) is for small groups.** A group whose pick also swaps a
  page (`pull: false`) keeps the plain slide.

## 2026-12-25, the player view and theater as drawers

Both run one Web Animations timeline (`lib/drawer.ts`): the panel slides in from the left, its parts
(`data-reveal`) follow, and closing is the same played backwards. `transform`, `translate` and
`opacity` only, all one-shot, under a second. At full motion the page underneath also scales to 0.94
and dims, and a painted gradient lights the panel's leading edge; calm and off drop both. The panel
is a viewport-sized moving layer for that long, which "Full-screen elements hold still" otherwise
rules out. **Not measured on WebKitGTK.** If opening stutters there, drop `recede()` first.

## 2026-12-26, `:has()` membuat seluruh halaman dihitung ulang

Selektor `:has()` yang subjeknya menurun, termasuk varian Tailwind `group-has-*`, memaksa
Chromium menghitung ulang gaya 1.700 sampai 2.200 elemen pada setiap perubahan DOM. Biangnya
satu aturan scroll reveal di `layout.css` ditambah beberapa komponen UI. Sekarang penandaannya
lewat atribut (`data-rise`, `scrollreveal.ts`). Buka teater turun dari 194 ms ke sekitar 70 ms.
Sebelum menambah `:has()` atau `group-has-*`, ukur dulu.

## 2026-12-27, frame loops, rain and WebView memory

Headless Edge 60 Hz, Windows, a song playing, medians of five.

- **A loop sleeps between draws** (`lib/motion/pace.ts`): `requestAnimationFrame` asked every refresh and
  returned early still built a frame each time. Total CPU at 60 Hz did not change measurably; the gain is
  on faster screens and was not measured.
- **The rain** no longer reads the video frame back to blur it, and measures the page less often: main
  thread script 226 -> 147 ms/s on Home, 202 -> 127 in theater. Total CPU stayed within noise.
- **WebView2 flags** (`boot.rs`): renderer about 206 -> 169 MB, GPU peak 447 -> 408.
  `--enable-low-end-device-mode` saved more and banded every gradient: not used.
- **No leak** over 20 rounds of every page and both player views: nodes and listeners flat.


## 2026-12-28, lirik kinetik

Diukur di Intel UHD 630, i5-10400, Edge headless dengan GPU asli, 1080p. Angka GPU bergeser menurut
waktu, jadi versi lama dan baru selalu diukur berselang-seling.

Yang mahal, masing-masing di atas latar yang terus bergerak:

| Penyebab | Beban | Yang dilakukan |
|---|---|---|
| Satu lapisan tembus pandang seluas layar | sekitar 10% GPU | tidak menambah lapisan; bayangan dan vignette hanya di gaya yang memerlukan |
| `@property` dengan `inherits: true` yang ditransisikan | seluruh panggung dihitung ulang tiap frame (`editorial` 257 ms/s) | dihapus (41 ms/s) |
| Lapisan lebih besar dari layar yang dimiringkan 3D (`brat`) | sekitar 27% GPU | `brat` tanpa lensa |
| Grain dengan `mix-blend-mode: overlay` | sekitar 11% GPU | tidak di gaya yang penuh layar di atas theater |
| Latar theater tetap beranimasi padahal tertutup penuh | sekitar 12% GPU | `data-kx-covers` menyembunyikan `[data-beneath]` |
| Banyak bentuk kecil yang masing-masing beranimasi (`bentuk`) | GPU 39%, CPU 65% | dua bidang besar diam, dua kecil berputar: GPU 24%, CPU 35% |
| Meja `putar`: kata terlempar jauh, kamera memperbesar penuh | GPU 34%, CPU 45% | susunan rapat dan zoom memperhitungkan kata sebelumnya: GPU 24%, CPU 31% |

Sisa yang memang lebih mahal dari sebelumnya: `halaman`, `tulisan`, dan `kolase` naik 13 sampai 23
poin GPU karena sekarang mengisi layar penuh, bukan kartu di tengah. Mode Ringan lebih hemat dari
versi sebelumnya (rata-rata enam gaya: GPU 31,9 ke 26,1%, CPU 30,3 ke 28,1%).
