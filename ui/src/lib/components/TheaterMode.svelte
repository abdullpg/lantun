<script module lang="ts">
	// Where the last press landed, for the wipe that opens theater (the button grows the stage).
	// One capture listener for the whole app; a press older than 600 ms (theater opened by key)
	// is not the button's, and the wipe grows from the bottom centre instead.
	let lastPress = { x: 0, y: 0, at: -1e9 };
	if (typeof document !== 'undefined')
		document.addEventListener(
			'pointerdown',
			(e) => (lastPress = { x: e.clientX, y: e.clientY, at: performance.now() }),
			true
		);
</script>

<script lang="ts">
	import PlayPauseIcon from './PlayPauseIcon.svelte';
	// Theater mode: the window goes fullscreen and the app is replaced by a stage. The stage holds
	// the picture (the cover, or the music video) and the words, nothing else; every control lives
	// in the dock along the bottom, and the dock, the top strip and the pointer fade out after a few
	// still seconds while the music plays. Beside the picture, the lyrics, the queue, or both (#297).
	// Neither is the spotlight, the picture alone in the middle of the screen.
	// Mounted by +layout behind `ui.theaterOpen`, so mounting is what turns fullscreen on and
	// unmounting is what turns it back off. That keeps the flag the only switch: nothing else has
	// to remember to undo the window state.
	//
	// PERFORMANCE, read before adding anything pretty. WebKitGTK re-runs a filter for the *damaged*
	// region on every repaint, and the region here holds lyrics that repaint every frame (the
	// karaoke sweep). Everything below has already been measured against that once, so the bans are
	// the design, not a preference:
	//   - no `filter` / `backdrop-filter` on anything full-screen (the cover wash is baked into a
	//     small canvas once per track instead, see `artroom.svelte.ts`, and upscaled, which is free);
	//   - no `mask-image` on the lyrics scroller on WebKitGTK (buffers it offscreen per frame);
	//   - no large-radius `box-shadow` over the backdrop (re-blurred on every repaint under it);
	//   - what moves full-screen is compositor-only and stops when it can't be seen: the backdrop's
	//     two drifting layers (TheaterBackdrop.svelte) and the short disc on the way in and out.
	// Depth comes from radial gradients, which are painted fills and cost nothing.
	import { onMount, tick } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { beforeNavigate, goto } from '$app/navigation';
	import { fade, fly, scale } from 'svelte/transition';
	import { cubicOut } from 'svelte/easing';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		Cancel01Icon,
		PaintBoardIcon,
		FavouriteIcon,
		FullScreenIcon,
		GoBackward15SecIcon,
		GoForward15SecIcon,
		Mic01Icon,
		MinimizeScreenIcon,
		PictureInPicture01Icon,
		ArrowShrink02Icon,
		NextIcon,
		PauseIcon,
		PlayIcon,
		PreviousIcon,
		Queue01Icon,
		RepeatIcon,
		RepeatOne01Icon,
		VolumeHighIcon,
		VolumeMute02Icon
	} from '@hugeicons/core-free-icons';
	import LogoMark from './LogoMark.svelte';
	import * as api from '$lib/api';
	import { Button } from '$lib/components/ui/button';
	import { openMiniPlayer } from '$lib/player.svelte';
	import { leaveWindow } from '$lib/winfx';
	import { spin, tuck } from '$lib/spin';
	import {
		commitVolume,
		cycleRepeat,
		dragVolume,
		openAddToPlaylist,
		pageCover,
		playback,
		prefs,
		SKIP_SECS,
		skipBy,
		toggleMute,
		toggleNowPlayingRating,
		trackLoading,
		ui,
		wheelVolume
	} from '$lib/player.svelte';
	import {
		canSwitch,
		cinema as cinemaOn,
		claimVideo,
		parkVideo,
		pickVersion,
		setHole,
		showVideo,
		video,
		videoSide,
		view as windowView
	} from '$lib/video.svelte';
	import { artRoom } from '$lib/artroom.svelte';
	import { BACKDROPS, appearance, motionMs, setAppearance } from '$lib/theme.svelte';
	import { isMissingThumb, thumb } from '$lib/thumb';
	import { t } from '$lib/i18n.svelte';
	import LiveBadge from './LiveBadge.svelte';
	import { keyOf, typing } from '$lib/shortcuts';
	import ArtistLine from './ArtistLine.svelte';
	import LyricsView from './LyricsView.svelte';
	import LimusicLoader from './LimusicLoader.svelte';
	import M3SeekWave from './M3SeekWave.svelte';
	import QueueList from './QueueList.svelte';
	import SpeedPicker from './SpeedPicker.svelte';
	import EffectsButton from './player/EffectsButton.svelte';
	import TrackMenu from './TrackMenu.svelte';
	import Ambient from './Ambient.svelte';
	import TheaterClock from './TheaterClock.svelte';
	import ShuffleMark from './ShuffleMark.svelte';
	import CoverLight from './CoverLight.svelte';
	import { flip } from '$lib/stage.svelte';
	import TheaterBackdrop from './TheaterBackdrop.svelte';
	import BackdropStyle from './BackdropStyle.svelte';

	const close = () => (ui.theaterOpen = false);

	// === Entering and leaving ===
	// A disc grows from the button that was pressed (or the bottom centre, opened by key). Outside it
	// the app steps back (smaller, dimmer); inside it the room, cover, title, words and dock arrive one
	// after the other (`data-in`, delays in the style block). Leaving runs the same backwards, shorter.
	// Transform and opacity only. Nothing waits for it: the way out is `inert` from its first frame.
	// Calm, and a native video (the stage is a hole), get a plain fade; off gets nothing.
	const press = performance.now() - lastPress.at < 600 ? lastPress : null;
	const ox = press?.x ?? innerWidth / 2;
	const oy = press?.y ?? innerHeight;
	// To the far corner of the screen, not the window: fullscreen lands while the disc is growing.
	const radius = Math.hypot(Math.max(ox, screen.width - ox), Math.max(oy, screen.height - oy));
	const wiped = () => appearance.motion === 'full' && motionMs(1) > 0 && !showVideo();
	let disc: HTMLElement;
	let ring: HTMLElement;
	let spark: HTMLElement;
	let running: Animation[] = [];
	function play(el: Element, frames: Keyframe[], options: KeyframeAnimationOptions) {
		running.push(el.animate(frames, options));
	}
	function stopRunning() {
		running.forEach((a) => a.cancel());
		running = [];
		document.documentElement.style.backgroundColor = '';
	}
	/** The app outside the circle, `back` from where it stepped to. */
	function stepApp(back: boolean, duration: number) {
		const shell = document.querySelector<HTMLElement>('[data-app-shell]');
		if (!shell) return;
		const here = { scale: 1, opacity: 1 };
		const away = { scale: 0.94, opacity: 0.4 };
		// The window is transparent: without this the shrunk app would show the desktop round it.
		document.documentElement.style.backgroundColor = 'var(--background)';
		play(shell, back ? [away, here] : [here, away], {
			duration,
			easing: 'cubic-bezier(0.3, 0.1, 0.1, 1)',
			fill: back ? 'none' : 'forwards'
		});
	}
	const arrive = (_: Element) =>
		wiped()
			? { delay: 260, duration: 300, css: (t: number) => `opacity:${t}` }
			: { duration: motionMs(180), css: (t: number) => `opacity:${t}` };
	const depart = (_: Element) =>
		wiped()
			? // Gone in the first half, so the disc is what closes.
				{ duration: 440, css: (t: number) => `opacity:${Math.max(0, t * 2 - 1)}` }
			: { duration: motionMs(150), css: (t: number) => `opacity:${t}` };

	let entering = true;
	let stage = $state<'in' | undefined>(motionMs(1) ? 'in' : undefined);
	onMount(() => {
		const timer = setTimeout(() => {
			entering = false;
			stage = undefined;
			// The stage covers the app now; give it back its own look underneath.
			stopRunning();
		}, motionMs(1300));
		const ms = motionMs(640);
		if (picBox && ms) {
			const box = picBox;
			// Hidden until the flight is armed, which waits two frames: the dock's height (and with it
			// where the picture sits) is only known after the first layout.
			box.style.opacity = '0';
			requestAnimationFrame(() =>
				requestAnimationFrame(() => {
					// The layout box, not getBoundingClientRect: the app, the title and the dock are
					// all mid-animation here, and a transform in flight would move what is measured.
					let left = 0;
					let top = 0;
					for (let n: HTMLElement | null = box; n; n = n.offsetParent as HTMLElement | null) {
						left += n.offsetLeft;
						top += n.offsetTop;
					}
					const to = { left, top, width: box.offsetWidth };
					// The stage's cover as it was when theater opened; else the player view's.
					const fromStage = flip.rect;
					const src =
						fromStage ??
						[...document.querySelectorAll('[data-flip-cover]')]
							.map((e) => e.getBoundingClientRect())
							.find((r) => r.width > 0 && r.bottom > 0 && r.top < innerHeight);
					box.animate(
						src && to.width
							? [
									{ translate: `${src.left - to.left}px ${src.top - to.top}px`, scale: src.width / to.width, opacity: 1 },
									{ translate: '0 0', scale: 1, opacity: 1 }
								]
							: [{ opacity: 0, scale: 0.86 }, { opacity: 1, scale: 1 }],
						{ duration: ms, delay: motionMs(120), easing: 'cubic-bezier(0.2, 0, 0, 1)', fill: 'backwards' }
					);
					box.style.removeProperty('opacity');
				})
			);
		}
		if (wiped()) {
			stepApp(false, 560);
			play(
				spark,
				[
					{ transform: 'scale(0.2)', opacity: 0.9 },
					{ transform: 'scale(2.2)', opacity: 0 }
				],
				{ duration: 420, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' }
			);
			play(disc, [{ transform: 'scale(0)' }, { transform: 'scale(1)' }], {
				duration: 640,
				easing: 'cubic-bezier(0.3, 0.1, 0.1, 1)',
				fill: 'forwards'
			});
			// A thin ring runs just ahead of the disc, once.
			play(
				ring,
				[
					{ transform: 'scale(0)', opacity: 0.8 },
					{ transform: 'scale(0.75)', opacity: 0 }
				],
				{ duration: 520, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' }
			);
		}
		return () => {
			clearTimeout(timer);
			stopRunning();
		};
	});

	// Clicking an artist goes to their page, and a fullscreen view over it would just hide it. Same
	// rule the now-playing view and the expanded lyrics panel use: navigating anywhere closes this.
	beforeNavigate(close);

	// Fullscreen goes through Rust, not `getCurrentWindow().setFullscreen`: on Windows the window
	// has to be un-maximized first and its frame recalculated after, in that order and on the main
	// thread, or it lands under the taskbar with a border around it (#139). Rust also puts the
	// maximized state back when theater closes.
	onMount(() => {
		api.theaterFullscreen(true).catch((e) => console.error('theater fullscreen failed', e));
		return () => {
			api.theaterFullscreen(false).catch(() => {});
			// Cinema is per opening, not a setting: theater always starts in its normal layout.
			video.cinema = false;
		};
	});

	// Calm: after a few still seconds the dock, the top strip and the pointer fade out and the stage
	// is all that is left, the way every full-screen player does it. Not while paused (a paused
	// screen with no controls on it reads as frozen) and not while the pointer rests on the dock.
	// Any movement or key brings it all back; Esc works whether the chrome is on screen or not.
	let idle = $state(false);
	let overDock = $state(false);
	let idleTimer: ReturnType<typeof setTimeout>;
	function wake() {
		idle = false;
		clearTimeout(idleTimer);
		idleTimer = setTimeout(() => (idle = true), 3500);
	}
	// Only a pointer that went somewhere wakes it. WebKit sends a pointermove of its own when content
	// scrolls under a still pointer, so every lyrics line brought the dock and the pointer back (#573).
	let lastX = NaN;
	let lastY = NaN;
	function onPointerMove(e: PointerEvent) {
		if (e.screenX === lastX && e.screenY === lastY) return;
		lastX = e.screenX;
		lastY = e.screenY;
		wake();
	}
	onMount(() => {
		wake();
		return () => clearTimeout(idleTimer);
	});
	// F1: hide every piece of chrome (dock, top strip, clock, pointer) and keep the lyrics and the
	// picture. It rides on `calm`, which already fades the chrome and hands the room to the lyrics,
	// but does not time out and does not wake on the pointer. F1 or Esc brings it back.
	let bare = $state(false);
	let footerHost = $state<HTMLElement | null>(null);
	let beforeBare: Element | null = null;
	// `fx` is on while the chrome moves out or back (that choreography is CSS, see the style block);
	// the picture, title and words change room instead, and FLIP covers that: measure, flip the state,
	// measure again, then animate the difference as translate/scale (never the layout). A second F1
	// in mid-flight measures where things are now, cancels, and goes from there.
	let fx = $state(false);
	let fxTimer: ReturnType<typeof setTimeout>;
	let titleBox: HTMLElement | undefined = $state();
	let line: HTMLElement | undefined = $state();
	let hint = $state(false);
	let hintTimer: ReturnType<typeof setTimeout>;
	let moving: Animation[] = [];
	onMount(() => () => {
		clearTimeout(hintTimer);
		clearTimeout(fxTimer);
		moving.forEach((a) => a.cancel());
	});
	function move(el: Element, frames: Keyframe[], delay: number, ms: number, easing: string) {
		moving.push(
			el.animate(frames, {
				duration: motionMs(ms),
				delay: motionMs(delay),
				easing,
				fill: 'backwards'
			})
		);
	}
	const OVERSHOOT = 'cubic-bezier(0.34, 1.35, 0.64, 1)';
	const SETTLE = 'cubic-bezier(0.2, 0, 0, 1)';
	const still = { translate: '0 0', scale: 1 };
	const titleSize = () => {
		const h = titleBox?.querySelector('h1');
		return h ? parseFloat(getComputedStyle(h).fontSize) : 0;
	};
	async function toggleBare() {
		const pic = picBox?.getBoundingClientRect();
		const title = titleBox?.getBoundingClientRect();
		const size = titleSize();
		const col = lyricsCol?.getBoundingClientRect();
		if (!bare) beforeBare = document.activeElement;
		bare = !bare;
		fx = true;
		clearTimeout(fxTimer);
		fxTimer = setTimeout(() => (fx = false), motionMs(900));
		await tick();
		moving.forEach((a) => a.cancel());
		moving = [];
		if (bare) {
			// The implicit end keyframe is the live value, so a tick during the draw is not a jump.
			if (line) move(line, [{ transform: 'scaleX(0)' }, {}], 320, 900, 'cubic-bezier(0.22, 1, 0.36, 1)');
			// A pointer to the way home, once: once the chrome has left, gone inside 2.3 s.
			clearTimeout(hintTimer);
			hint = true;
			hintTimer = setTimeout(() => (hint = false), 2300);
		} else hint = false;
		// Out: the words step aside as the chrome starts to leave, then the picture grows into their
		// room and the title after it. Back: the picture first.
		if (motionMs(1)) {
			if (picBox && pic) {
				const to = picBox.getBoundingClientRect();
				move(
					picBox,
					[
						{
							translate: `${pic.left - to.left}px ${pic.top - to.top}px`,
							scale: pic.width / (to.width || 1)
						},
						still
					],
					bare ? 100 : 0,
					bare ? 640 : 520,
					bare ? OVERSHOOT : SETTLE
				);
			}
			if (titleBox && title && size) {
				const to = titleBox.getBoundingClientRect();
				// Centred text grows from its middle, left-set text from its left edge.
				const mid = columns ? 0 : 0.5;
				titleBox.style.transformOrigin = `${mid * 100}% 0`;
				move(
					titleBox,
					[
						{
							translate: `${title.left + title.width * mid - to.left - to.width * mid}px ${title.top - to.top}px`,
							scale: size / (titleSize() || size)
						},
						still
					],
					bare ? 180 : 40,
					bare ? 620 : 480,
					bare ? OVERSHOOT : SETTLE
				);
			}
			if (lyricsCol && col) {
				const to = lyricsCol.getBoundingClientRect();
				// Wrapped text can't be tweened: it dips while the column moves.
				// The offsets are measured corner to corner, so it has to shrink from the corner too.
				lyricsCol.style.transformOrigin = '0 0';
				move(
					lyricsCol,
					[
						{
							translate: `${col.left - to.left}px ${col.top - to.top}px`,
							scale: 0.92,
							opacity: 1
						},
						{ opacity: 0.25, offset: 0.35 },
						{ ...still, opacity: 1 }
					],
					bare ? 0 : 60,
					bare ? 600 : 480,
					SETTLE
				);
			}
		}
		// The chrome is `inert` while hidden, which drops focus; put it back where it was.
		if (!bare && beforeBare instanceof HTMLElement && beforeBare.isConnected) beforeBare.focus();
	}
	const calm = $derived(bare || (idle && !playback.paused && !overDock));
	// Out faster than in. Opacity only.
	const dur = $derived(bare ? 'duration-(--dur-base)' : 'duration-(--dur-enter)');
	// Cinema: the picture fills the screen, the title, lyrics and queue step aside and the header
	// and dock float over it.
	const cinema = $derived(cinemaOn());
	// Over a video the ink has to be light whatever the theme: the scrims under the header and the
	// dock are black. Only the neutrals change, so the accent (custom, artwork or the theme's own)
	// stays what it is everywhere else. `.dark` would reset it to the default palette's.
	const CINEMA_INK =
		'[--foreground:oklch(0.985_0_0)] [--muted-foreground:oklch(0.985_0_0/0.8)] [--background:oklch(0.145_0_0)] [--muted:oklch(1_0_0/0.3)]';
	function toggleCinema() {
		video.cinema = !video.cinema;
		wake();
	}

	// The dock floats over the bottom of the stage. Once it has faded out, the lyrics and the queue
	// grow down into its room until they end as far from the bottom edge as they start from the top
	// (the header's height), instead of stopping over an empty band (#468). Not to the edge: that cut
	// lines in half against the progress line. The picture keeps its size. Growing the columns at
	// the bottom moves nothing already on screen, it only shows more of them. Waits out the dock's
	// fade so the two never overlap, and gives the room back the moment the dock comes back.
	let dockH = $state(0);
	let roomFree = $state(false);
	$effect(() => {
		if (!calm) {
			roomFree = false;
			return;
		}
		const timer = setTimeout(() => (roomFree = true), 500);
		return () => clearTimeout(timer);
	});

	function onKey(e: KeyboardEvent) {
		// On its way out: the keys are the app's again.
		if (released) return;
		wake();
		// A dialog or menu open over this one (the palette, the shortcut sheet, a track menu) already
		// took the key: bits-ui listens on the document and preventDefaults it, and its Escape should
		// only close itself, not the view underneath.
		if (e.defaultPrevented) return;
		if (e.key === 'F1' && !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && !e.repeat) {
			e.preventDefault();
			toggleBare();
			return;
		}
		if (e.key === 'Escape') {
			e.preventDefault();
			if (bare) toggleBare();
			else close();
		}
		// F toggles cinema. keyOf reads the physical key for non-Latin layouts, like the app-wide
		// shortcuts do.
		if (
			keyOf(e) === 'f' &&
			!e.ctrlKey &&
			!e.metaKey &&
			!e.altKey &&
			!e.repeat &&
			showVideo() &&
			!typing(e.target)
		) {
			e.preventDefault();
			toggleCinema();
		}
	}

	// Same stepped-down artwork as the now-playing view: Google's CDN doesn't serve every rewritten
	// size for every image, and at this size a broken glyph is the whole screen.
	let attempt = $state(0);
	$effect(() => {
		playback.now?.thumbnail; // re-arm on every track change
		attempt = 0;
	});
	const srcs = $derived([720, 400, 120].map((px) => thumb(playback.now?.thumbnail, px)));
	const src = $derived(srcs[attempt]);

	// The cover's colour and its baked wash (`artroom.svelte.ts`, shared with the player view).
	const room = artRoom();

	const fmt = (secs: number) => {
		if (!secs || secs < 0) return '0:00';
		const s = Math.floor(secs);
		const h = Math.floor(s / 3600);
		const m = Math.floor((s % 3600) / 60);
		const mm = h ? String(m).padStart(2, '0') : `${m}`;
		return `${h ? `${h}:` : ''}${mm}:${String(s % 60).padStart(2, '0')}`;
	};

	// Seek, same hold-while-dragging trick as the player bar: incoming mpv ticks must not yank the
	// thumb back out from under the pointer.
	let seekDrag = $state<number | null>(null);
	// Display playback seconds at the selected tempo; mpv seeks still take track seconds.
	const shownPosition = $derived((seekDrag ?? playback.position) / playback.speed);
	const shownDuration = $derived(playback.duration / playback.speed);
	const pct = $derived(shownDuration ? (shownPosition / shownDuration) * 100 : 0);

	const shuffleOn = $derived(playback.queue.shuffle ?? false);
	const dynamicOn = $derived(shuffleOn && !!playback.queue.dynamic);
	const shuffleLabel = $derived(t(dynamicOn ? 'player.dynamic_shuffle' : 'player.shuffle'));
	const repeat = $derived(playback.queue.repeat ?? 'off');
	// Same podcast transport as the player bar (#500): speed for shuffle, 15-second skips round play.
	const episode = $derived(!!playback.now?.isEpisode);
	const local = $derived(!!playback.now && api.isLocalId(playback.now.videoId));
	// The queue row for what's playing: it carries the album link and what the ⋮ menu needs, which
	// the now-playing event does not. Matched on videoId so a mid-advance mismatch can't point
	// either at the previous song.
	const currentSong = $derived.by(() => {
		const cur = playback.queue.items[playback.queue.currentIndex];
		return cur?.video_id === playback.now?.videoId ? cur : null;
	});
	const album = $derived(playback.now?.album ?? currentSong?.album);
	const albumId = $derived(!local ? currentSong?.album_id : undefined);
	const year = $derived(currentSong?.year);

	// Lyrics and queue, each a sticky switch (lyrics on by default). Below lg there is no room for
	// either beside a picture this size, so the spotlight is all there is and the switches hide.
	// Both fit only from 90rem: below that the lyrics column would be ~20 characters wide at this
	// size, so the two share one column and turning one on turns the other off. A pair saved on a
	// wider screen shows the queue here, the one that had to be asked for.
	const wide = new MediaQuery('(min-width: 64rem)');
	const roomy = new MediaQuery('(min-width: 90rem)');
	// A short screen (768 and 800px laptops) gets a slimmer dock and top strip: at full size the
	// two took a third of the height away from the picture and the lyrics (#469).
	const short = new MediaQuery('(max-height: 50rem)');
	const headerH = $derived(short.current ? '4rem' : '5rem');
	const queueShown = $derived(wide.current && appearance.theaterQueue);
	const lyricsShown = $derived(
		wide.current && appearance.theaterLyrics && (!queueShown || roomy.current)
	);
	// A song with nothing to read (no lyrics found, or instrumental) gets the spotlight instead of a
	// half-screen column with one line at its top. The lyrics stay mounted, hidden, to fetch the next
	// song's, and the layout moves only once a fetch has answered, never for the loading in between.
	// Forgotten while no lyrics are mounted to keep it current.
	let noLyrics = $state(false);
	$effect(() => {
		if (!lyricsShown) noLyrics = false;
	});
	const lyricsColumn = $derived(lyricsShown && !noLyrics);
	// The column rises in when it appears, as the queue does with `in:fly`, and again each time a
	// song with lyrics follows one without, which `in:` can't do for a column that was only hidden.
	// Transform and opacity only (tw-animate's `animate-in` also animates `filter`).
	let lyricsCol: HTMLElement | undefined = $state();
	$effect(() => {
		if (lyricsColumn && lyricsCol)
			lyricsCol.animate([{ opacity: 0, transform: 'translateY(24px)' }, {}], {
				duration: motionMs(entering ? 480 : 320),
				delay: entering ? motionMs(460) : 0,
				fill: 'backwards',
				easing: 'cubic-bezier(0.33, 1, 0.68, 1)' // cubicOut
			});
	});
	// F1 sends the queue off with the rest of the chrome: it steps out of the layout (see below).
	const both = $derived(lyricsColumn && queueShown && !bare);
	/** A column beside the picture: it moves over to the left and its title gets smaller. */
	const columns = $derived(lyricsColumn || (queueShown && !bare));
	/** With words to read the stage is theirs: the cover steps down to a small row over the dock.
	 *  A song with none, the lyrics switched off, bare or a music video keep the big picture. */
	const centered = $derived(lyricsColumn && !showVideo() && !bare);
	function toggleLyrics() {
		const on = !lyricsShown;
		setAppearance({ theaterLyrics: on, ...(on && !roomy.current && { theaterQueue: false }) });
	}
	function toggleQueue() {
		const on = !queueShown;
		setAppearance({ theaterQueue: on, ...(on && !roomy.current && { theaterLyrics: false }) });
	}

	// Header left textwidth on theater mode
	let headerTextEl = $state<HTMLElement | null>(null);
	let headerTextWidth = $state(0);

	$effect(() => {
		if (!headerTextEl || !appearance.theaterClock) {
			headerTextWidth = 0;
			return;
		}
		const ro = new ResizeObserver((entries) => {
			for (const entry of entries) {
				headerTextWidth = entry.borderBoxSize[0]?.inlineSize ?? entry.contentRect.width;
			}
		});
		ro.observe(headerTextEl);
		return () => ro.disconnect();
	});

	// The picture's side. A square spends whichever is smaller of its column's width and the height
	// the title block leaves; a video spends that height at 16:9 instead. The spotlight is bigger
	// and its title is set larger, so it budgets more for it.
	// ponytail: 8rem / 6.5rem are the title blocks at their largest, measured, not computed. Raise
	// them if the block under the picture grows.
	// A title too long for one line gets a second instead of an ellipsis (the "feat." credits are
	// what the ellipsis used to eat), and only then does the picture give up a line's height for it:
	// 2.25rem / 3rem at leading 1.15. Measured at one line (does it overflow?) or at two (did it
	// wrap?), so the answer can't flip back and forth: the room it takes only narrows the line.
	let titleEl: HTMLElement | undefined = $state();
	let twoLines = $state(false);
	$effect(() => {
		const el = titleEl;
		if (!el) return;
		const ro = new ResizeObserver(() => {
			twoLines = twoLines
				? el.scrollHeight > parseFloat(getComputedStyle(el).lineHeight) * 1.5
				: el.scrollWidth > el.clientWidth + 1;
		});
		ro.observe(el);
		return () => ro.disconnect();
	});
	// F1 sets the title larger, so it needs more room.
	const titleRoom = $derived(
		`${(columns ? 6.5 : 8) + (bare ? 1.5 : 0)}rem - ${twoLines ? (columns ? 2.6 : 3.5) : 0}rem`
	);
	// F1 makes the picture the centre of the stage: the header and dock's height are its to take.
	const side = $derived(
		columns
			? showVideo()
				? `min(100cqw, (100cqh - ${titleRoom}) * 16 / 9)`
				: `min(100cqw, 100cqh - ${titleRoom}, ${bare ? 56 : 34}rem)`
			: showVideo()
				? `min(100cqw, (100cqh - ${titleRoom}) * 16 / 9, 96rem)`
				: `min(100cqw, 100cqh - ${titleRoom}, ${bare ? 64 : 44}rem)`
	);
	const titleScale = $derived(columns ? (bare ? 0.08 : 0.065) : bare ? 0.085 : 0.07);
	const titleMax = $derived(bare ? '4rem' : columns ? '2.25rem' : '3rem');

	// "Theater effects": the heavy layer of motion, at full motion only.
	const reducedMotion = new MediaQuery('prefers-reduced-motion: reduce');
	const heavy = $derived(
		appearance.theaterEffects && appearance.motion === 'full' && !reducedMotion.current
	);

	// The backdrop moves only while someone can see it and the music is going.
	let pageVisible = $state(true);
	$effect(() => {
		const onVisibility = () => (pageVisible = document.visibilityState === 'visible');
		document.addEventListener('visibilitychange', onVisibility);
		onVisibility();
		return () => document.removeEventListener('visibilitychange', onVisibility);
	});

	// Clicking the picture toggles playback and flashes the action just taken over it. Read `paused`
	// before the toggle: the event that flips it is a round trip away.
	let flash: 'play' | 'pause' | null = $state(null);
	let flashTimer: ReturnType<typeof setTimeout>;
	function toggle() {
		flash = playback.paused ? 'play' : 'pause';
		clearTimeout(flashTimer);
		flashTimer = setTimeout(() => (flash = null), 220);
		api.togglePause();
	}

	// Scrolling the picture is the volume, as in Now Playing. Only the picture: on the whole view,
	// scrolling the lyrics or the empty backdrop changed the volume too (#344). It wakes the dock,
	// whose slider then shows the level.
	function onArtWheel(e: WheelEvent) {
		wheelVolume(e);
		wake();
	}

	let justLiked = $state(false);
	function toggleLike() {
		if (playback.rating !== 'like') justLiked = true;
		toggleNowPlayingRating();
	}

	// The last seconds of a track say what comes after it, in a corner, so a screen nobody is
	// touching still answers "what's next". Not with the queue on screen, which already says it,
	// and not on repeat-one, where nothing does come next.
	const next = $derived.by(() => {
		if (repeat === 'one') return null;
		const { items, currentIndex } = playback.queue;
		return items[currentIndex + 1] ?? (repeat === 'all' ? items[0] : null);
	});
	const upNext = $derived(
		!queueShown &&
			playback.duration > 30 &&
			playback.duration - playback.position <= 15
			? next
			: null
	);

	/** The picture's box, for the ambient light to glow around. */
	let picBox = $state<HTMLElement | null>(null);

	// Linux and Windows: mpv draws the music video under the page and the box below is a hole it
	// shows through (see `setHole` and the player view, which does the same). Not while the view
	// fades in: +layout hides the app under theater once there is a hole, and doing that while the
	// fade still shows the app through would flash the desktop. Taken away when the fade out starts,
	// for the same reason, and only by this view: by the time this is destroyed the player view
	// underneath may already hold the hole again.
	let view: HTMLElement;
	let settled = $state(false);
	let released = false;
	let holding = false;
	$effect(() => {
		// Mounted without a fade (none is coming), so no introend either.
		const frame = requestAnimationFrame(() => {
			if (!view.getAnimations().length) settled = pageCover.theater = true;
		});
		return () => {
			cancelAnimationFrame(frame);
			pageCover.theater = false;
		};
	});
	function leave() {
		released = true;
		pageCover.theater = false;
		if (holding) setHole(null);
		stopRunning();
		if (!wiped()) return;
		stepApp(true, 440);
		play(disc, [{ transform: 'scale(1)' }, { transform: 'scale(0)' }], {
			duration: 440,
			easing: 'cubic-bezier(0.6, 0, 0.4, 1)',
			fill: 'forwards'
		});
	}
	function holeFor(el: HTMLElement) {
		if (!settled || !windowView.visible) return;
		holding = true;
		const measure = () => {
			if (released) return;
			if (document.hidden) return setHole(null);
			const r = el.getBoundingClientRect();
			setHole({ x: r.left, y: r.top, w: r.width, h: r.height });
		};
		// The box, the window (fullscreen lands after mount), and the picture's column, whose size
		// changes with every switch of the side column and is what moves the box without resizing it.
		const ro = new ResizeObserver(measure);
		ro.observe(el);
		ro.observe(document.documentElement);
		const col = el.closest('[data-theater-pic]');
		if (col) ro.observe(col);
		document.addEventListener('visibilitychange', measure);
		return () => {
			ro.disconnect();
			document.removeEventListener('visibilitychange', measure);
			holding = false;
			if (!released) setHole(null);
		};
	}
</script>

<svelte:window onkeydown={onKey} onpointermove={onPointerMove} />

{#snippet likeAndMenu()}
				{#if playback.now && !local}
					<button
						type="button"
						onclick={toggleLike}
						class="flex size-10 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
						aria-label={t('common.like')}
						aria-pressed={playback.rating === 'like'}
					>
						<span
							class="inline-flex"
							class:animate-heart-pop={justLiked}
							onanimationend={() => (justLiked = false)}
						>
							<HugeiconsIcon
								icon={FavouriteIcon}
								class="ico-like h-5 w-5 {playback.rating === 'like' ? 'fill-current text-primary' : ''}"
							/>
						</span>
					</button>
				{/if}
				{#if currentSong}
					<TrackMenu
						song={currentSong}
						linksOnly
						playlistId={playback.queue.sourceId}
						queueIndex={playback.queue.currentIndex}
						onAdd={() => openAddToPlaylist(currentSong!)}
						triggerClass="flex size-10 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
					/>
				{/if}
{/snippet}

<!-- Above the whole app including the titlebar (the chrome tops out at z-20): fullscreen means
     fullscreen. Below the dialogs and menus (z-50 and up) and the toast/update banners (z-100),
     which have to stay reachable from in here: Ctrl+K opened the palette behind this view.
     Transparent while mpv's picture shows through it; `inert:` is the fade out, when Svelte stops
     updating classes here and the background has to come back on its own.
     Calm hides the pointer on everything inside, not just here: a `cursor-pointer` child (a lyrics
     line, the cover, cinema's play/pause) overrides an inherited `cursor-none` (#573).
     `select-none`: Ctrl+A painted a selection over the whole overlay, and nothing in theater is text
     anyone copies. Dragging that selection crashed the app (#976); `blockStrayDrag` stops that. -->
<!-- The disc and its ring, under the stage: see "Entering and leaving". At rest they are scaled to
     nothing, so they paint nowhere. -->
<div
	bind:this={disc}
	aria-hidden="true"
	class="pointer-events-none fixed z-40 rounded-full"
	style="left:{ox - radius}px;top:{oy - radius}px;width:{radius * 2}px;height:{radius *
		2}px;transform:scale(0);background:color-mix(in oklab, {room.tint} 38%, var(--background))"
></div>
<div
	bind:this={ring}
	aria-hidden="true"
	class="pointer-events-none fixed z-40 rounded-full border-2"
	style="left:{ox - radius}px;top:{oy - radius}px;width:{radius * 2}px;height:{radius *
		2}px;transform:scale(0);border-color:{room.tint}"
></div>

<div
	bind:this={spark}
	aria-hidden="true"
	class="pointer-events-none fixed z-[41] size-60 rounded-full opacity-0"
	style="left:{ox - 120}px;top:{oy - 120}px;background:radial-gradient(closest-side, {room.tint}, transparent)"
></div>

<section
	bind:this={view}
	in:arrive
	out:depart
	data-stage={stage}
	data-bare={bare || undefined}
	data-fx={fx || undefined}
	onintrostart={() => (released = false)}
	onintroend={() => (settled = pageCover.theater = true)}
	onoutrostart={leave}
	class="fixed inset-0 z-40 flex flex-col overflow-hidden text-foreground select-none inert:bg-background {video.hole
		? ''
		: cinema
			? 'bg-black'
			: 'bg-background'} {cinema ? CINEMA_INK : ''} {calm ? 'cursor-none [&_*]:cursor-none' : ''}"
>
	{#if showVideo()}
		<!-- The video lights the room itself (Settings > Video > ambient light), and nothing else
		     does: on Linux every layer here would paint over mpv's picture. -->
		{#if prefs.ambient && picBox && !cinema}<Ambient box={picBox} />{/if}
	{:else}
		<!-- === Backdrop: the cover's wash and light, drifting (TheaterBackdrop, no live filter), and
		     over it the still vignette and floor. Behind the artwork-background setting, so the wash is
		     still a one-click ablation. -->
		{#if appearance.backdrop !== 'auto'}
			<BackdropStyle
				kind={appearance.backdrop}
				aurora={room.aurora}
				live={windowView.visible && pageVisible && !playback.paused}
			/>
		{:else}
		<TheaterBackdrop
			wash={appearance.artworkBackground ? room.wash : null}
			washVars={room.washVars}
			mesh={room.mesh}
			glow={room.glow}
			live={windowView.visible && pageVisible && !playback.paused}
			boost={bare}
			{heavy}
			visible={windowView.visible && pageVisible}
			aurora={room.aurora}
		/>
		{/if}
		<!-- F1: the cover in a ring that plays the music. -->
		<!-- The window's light, as on every page: the lamp at the top left and the bloom. -->
		{#if appearance.backdrop === 'auto' && appearance.artworkBackground}
			<CoverLight ambient />
			<CoverLight corner />
		{/if}
		<!-- The vignette, centred on the picture, and the floor under the dock: the two things that
		        keep text legible over whatever the cover happened to be. -->
		<div
			class="pointer-events-none absolute inset-0"
			style="background-image:radial-gradient(110% 90% at {columns
				? '28%'
				: '50%'} 42%, transparent 25%, var(--background) 100%)"
		></div>
		<div
			class="pointer-events-none absolute inset-x-0 bottom-0 h-48 bg-gradient-to-t from-background to-transparent"
		></div>
	{/if}

	<!-- === Top strip: where the queue came from, and the way out. === -->
	<header
		class="{cinema
			? 'absolute inset-x-0 top-0 z-10 bg-gradient-to-b from-black/75 via-black/35 to-transparent'
			: 'relative z-10'} chrome flex shrink-0 items-center justify-between gap-6 px-8 transition-opacity {dur} xl:px-14 {calm
			? 'opacity-0'
			: ''}"
		style="height:{headerH};--i:5;--y:-24px;--cy:-100%;--k:1;--kb:3"
		data-in
		inert={bare}
	>
		<div
			bind:this={headerTextEl}
			class="min-w-0 {appearance.theaterClock ? 'w-fit max-w-[30vw]' : ''}"
		>
			<!-- The queue column says this itself. -->
			{#if centered}
				<!-- The lyrics' source and switches, seated here as an island by LyricsView (`footerHost`):
				     glass, rounded, attached to the corner like the rest of the chrome. Empty while there
				     is nothing to show, and then it is not drawn. -->
				<div bind:this={footerHost} class="glass flex w-fit max-w-full items-center rounded-full px-5 py-1.5 empty:hidden"></div>
			{:else if !queueShown}
				<p class="text-[10px] font-semibold uppercase tracking-[0.22em] text-muted-foreground">
					{playback.queue.sourceName ? t('player.playing_from') : t('player.now_playing')}
				</p>
				{#if playback.queue.sourceName}
					<p class="mt-1 truncate text-sm font-medium">{playback.queue.sourceName}</p>
				{/if}
			{/if}
		</div>
		<!-- Each click the next background, round to off and back. -->
		<button
			type="button"
			onclick={() =>
				setAppearance({ backdrop: BACKDROPS[(BACKDROPS.indexOf(appearance.backdrop) + 1) % BACKDROPS.length] })}
			class="ml-auto mr-2 flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
			title={t('settings.themes.backdrop_cycle', { name: t(`settings.themes.backdrop_${appearance.backdrop}`) })}
			aria-label={t('settings.themes.backdrop_cycle', { name: t(`settings.themes.backdrop_${appearance.backdrop}`) })}
		>
			<HugeiconsIcon icon={PaintBoardIcon} class="h-5 w-5" />
		</button>
		<button
			type="button"
			onclick={close}
			class="-mr-2.5 flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
			title="{t('player.exit_theater')} (Esc)"
			aria-label={t('player.exit_theater')}
		>
			<HugeiconsIcon icon={Cancel01Icon} class="ico-turn h-5 w-5" />
		</button>
	</header>

	{#if appearance.theaterClock}
		<div data-in style="--i:5;--y:-24px;--cx:4rem;--k:1.5;--kb:2" class="chrome pointer-events-none absolute inset-0 z-20 transition-opacity {dur} {bare ? 'opacity-0' : ''}">
			<TheaterClock
				height={headerH}
				{calm}
				hasHeaderText={centered || !queueShown}
				textWidth={headerTextWidth}
			/>
		</div>
	{/if}

	<!-- === The stage. The picture and what's playing, and beside it at most one column. ===
	     A stacking context of its own (z-10), so the light behind the picture (-z-10) stays above the
	     backdrop instead of sinking under it. -->
	{#if !cinema}
		<div
			class="relative z-10 mx-auto flex min-h-0 w-full flex-1 gap-10 px-8 {bare
				? ''
				: `max-w-[110rem] xl:px-14 ${both ? 'xl:gap-12' : 'xl:gap-20'}`}"
			style="margin-top:{bare ? `-${headerH}` : '0'}"
		>
			<!-- A size container, so the picture is sized against the space actually left for it
			     (cqw/cqh) instead of guessing at the window. -->
			<div
				class={centered
					? `absolute left-8 z-20 transition-opacity xl:left-14 ${dur} ${calm ? 'pointer-events-none opacity-0' : ''}`
					: 'flex min-w-0 flex-1 items-center justify-center [container-type:size]'}
				style={centered ? `bottom:${dockH}px` : `padding-block:${bare ? '3rem' : `0 ${dockH}px`}`}
				data-theater-pic
			>
				<div
					class={centered ? 'flex items-center gap-4' : ''}
					style={centered ? '--side:4.5rem;--s:4.5rem' : `--side:${side};width:var(--side)`}
				>
					<!-- svelte-ignore a11y_no_static_element_interactions -- wheel is the volume gesture -->
					<div bind:this={picBox} class="relative origin-top-left {centered ? 'w-(--side) shrink-0' : ''}" onwheel={onArtWheel}>
						{#if centered && appearance.vinyl}
							<div aria-hidden="true" use:spin={!playback.paused && windowView.visible && pageVisible} use:tuck={playback.now?.videoId} data-spinning={!playback.paused || undefined} class="stage-vinyl pointer-events-none absolute top-2 -right-[22%] -z-[5] rounded-full"></div>
						{/if}
						{#if !showVideo()}
							<!-- The light the cover sits in: bigger than it and behind it, so it reads as a
							     spill, where a shadow this size would be re-blurred on every repaint. -->
							<div
								class="pointer-events-none absolute -inset-[14%] -z-10 opacity-70"
								style="background-image:{room.glow}"
							></div>
						{/if}
						<button
							type="button"
							onclick={toggle}
							aria-label={t('a11y.play_pause')}
							class="relative block w-full cursor-pointer"
						>
							{#if flash}
								<!-- Transform and opacity only: no backdrop-blur on the plate. -->
								<div
									in:scale={{ start: 0.7, duration: motionMs(150), easing: cubicOut }}
									out:scale={{ start: 1.3, duration: motionMs(320), easing: cubicOut }}
									class="pointer-events-none absolute inset-0 z-10 flex items-center justify-center"
								>
									<div class="rounded-full bg-black/55 p-4 text-white">
										<!-- icon swap via altIcon/showAlt: `icon` is frozen at mount -->
										<HugeiconsIcon
											icon={PauseIcon}
											altIcon={PlayIcon}
											showAlt={flash === 'play'}
											class="h-8 w-8"
										/>
									</div>
								</div>
							{/if}
							<!-- The music video. VideoSurface owns the element (or mpv draws it, on Linux and
							     Windows) and this borrows it while theater is up, the same way the player
							     view does; the player view hands it over and takes it back. -->
							{#if prefs.nativeVideo}
								{#if showVideo()}
									<div
										class="aspect-video w-full rounded-2xl inert:bg-black {video.hole ? '' : 'bg-black'}"
										{@attach holeFor}
									></div>
								{/if}
							{:else}
								<div
									class="contents"
									{@attach (box: HTMLElement) => {
										claimVideo(box);
										return () => parkVideo(box);
									}}
								></div>
							{/if}
							{#if !showVideo()}
								<!-- A new track's cover settles in from a little smaller: the one motion on
								     the stage, and it says the song changed. -->
								{#key playback.now?.videoId}
									<div
										in:scale={{ start: 0.94, duration: motionMs(420), easing: cubicOut }}
										class="relative"
										class:breathe={heavy}
										class:breathing={heavy && !playback.paused && windowView.visible && pageVisible}
									>
										{#if src && attempt < srcs.length}
											<!-- The 120 underneath is the one the player bar already has, so it
											     paints on the frame the track changes (#77). -->
											<img
												{src}
												alt=""
												onerror={() => attempt++}
												onload={(e) => isMissingThumb(e) && attempt++}
												style={srcs[2] ? `background-image:url(${srcs[2]})` : undefined}
												class="aspect-square w-full rounded-2xl bg-cover object-cover"
											/>
										{:else}
											<div
												class="flex aspect-square w-full items-center justify-center rounded-2xl bg-muted text-muted-foreground/20"
											>
												<LogoMark class="size-3/4" />
											</div>
										{/if}
										<!-- A hairline round the edge, so a cover that is mostly the background's
										     colour still has one. A ring, not a shadow. -->
										<div
											class="pointer-events-none absolute inset-0 rounded-2xl ring-1 ring-inset ring-foreground/10"
										></div>
									</div>
								{/key}
							{/if}
						</button>
					</div>

					<!-- What's playing. The title scales with the picture so it reads as part of it, set
					     big enough to read from across the room. Rises in with each new track. -->
					{#key playback.now?.videoId}
						<div
							bind:this={titleBox}
							in:fly={{ y: 10, duration: motionMs(420), easing: cubicOut }}
							data-in
							style="--i:2;--y:28px"
							class={centered ? 'ml-3 max-w-[18rem] min-w-0' : columns ? 'mt-6' : 'mt-8 text-center'}
							class:stagger={heavy}
						>
							<h1
								bind:this={titleEl}
								class="focus-in lyric-font font-heading leading-[1.15] font-bold tracking-tight {twoLines && !centered
									? 'line-clamp-2 [overflow-wrap:anywhere]'
									: 'truncate'}"
								style="font-size:{centered ? '1rem' : `clamp(1.5rem, var(--side) * ${titleScale}, ${titleMax})`}"
								title={playback.now?.title}
							>
								{playback.now?.title ?? t('player.not_playing')}
							</h1>
							<p
								class="flex min-w-0 items-baseline gap-2 {centered
									? 'mt-0.5 text-sm'
									: columns
										? 'mt-2 text-base'
										: 'mt-2 justify-center text-lg'}"
							>
								<ArtistLine
									runs={playback.now?.artistRuns}
									text={playback.now?.artists ?? ''}
									class="text-foreground/75"
								/>
								{#if album && !centered}
									<span class="shrink-0 text-foreground/50" aria-hidden="true">•</span>
									<!-- There is no page per song, so the album is where "more about this" goes. -->
									{#if albumId}
										<button
											type="button"
											onclick={() => goto(`/album/${encodeURIComponent(albumId)}`)}
											class="min-w-0 cursor-pointer truncate text-foreground/70 transition-colors hover:text-foreground hover:underline"
										>
											{album}
										</button>
									{:else}
										<span class="min-w-0 truncate text-foreground/70">{album}</span>
									{/if}
									{#if year}
										<span class="shrink-0 text-foreground/50" aria-hidden="true">•</span>
										<span class="shrink-0 text-foreground/70">{year}</span>
									{/if}
								{/if}
							</p>
						</div>
					{/key}
					{#if centered}<div class="flex shrink-0 items-center">{@render likeAndMenu()}</div>{/if}
				</div>
			</div>

			<!-- === Lyrics, straight on the backdrop. No card: a panel on a screen with no other chrome
			     is the one thing that makes this look like a page instead of a stage. One size up on big
			     screens, where this is read from the sofa. That size is `em`, not `text-4xl`, so the
			     lyrics text size control still scales it.
			     The end fades are a `mask-image` on Chromium only (layout.css): WebKitGTK buffers the whole
			     masked scroller offscreen on every scroll frame. No `backdrop-filter` either (see the header).
			     The scrollbar is hidden from out here, since the child owns the scroller.
			     An entrance only, never an exit: one keeps this in the DOM after the stage has already
			     given its room back, and the picture recentres in two visible steps. The entrance is
			     `lyricsCol.animate` (script), since `noLyrics` hides this rather than unmounting it. === -->
			{#if lyricsShown}
				<div
					bind:this={lyricsCol}
					data-theater-centered={centered || undefined}
					class="min-h-0 min-w-0 flex-col overflow-hidden 2xl:[&_[data-line]]:text-[2.25em] {bare || centered
					? 'flex-1 [&_.mx-auto]:max-w-4xl xl:[&_[data-line]]:text-[2.25em]'
					: 'flex-[1.2]'} [&_*]:[scrollbar-width:none] [&_*::-webkit-scrollbar]:hidden {noLyrics
						? 'hidden'
						: 'flex'}"
					style="padding-block:{bare ? '3rem' : `0 ${centered ? (roomFree ? headerH : `calc(${dockH}px + 2.5rem)`) : roomFree ? headerH : `${dockH}px`}`}"
				>
					<LyricsView expanded bind:missing={noLyrics} footerHost={centered ? footerHost : null} />
				</div>
			{/if}
			<!-- === The queue, on the backdrop like the lyrics and for the same reason. It keeps its
			     scrollbar: a playlist queue runs to thousands of rows, and it is the only thing here you
			     scroll by hand. It hugs a track row's width rather than taking half the screen, and
			     narrows further when the lyrics are on screen too.
			     `relative z-0` gives it its own stacking context, and that is what keeps the scrollbar on
			     screen: without it, every transform transition on the stage (the cover settling in, the
			     flash) blanks the thumb on WebKitGTK for as long as it runs (#343, docs/UI-PERFORMANCE.md). -->
			{#if queueShown}
				<div
					in:fly={{ y: 24, duration: motionMs(320), easing: cubicOut }}
					data-in
					inert={bare}
					style="--i:4;--y:28px;--cx:5rem;--k:0;--kb:2.5;padding-bottom:{roomFree
						? headerH
						: `${dockH}px`}"
					class="chrome z-0 flex min-h-0 shrink-0 flex-col overflow-hidden {bare
						? 'absolute right-8 bottom-0 xl:right-14'
						: 'relative'} {lyricsColumn
						? 'w-[22rem]'
						: 'w-[28rem] xl:w-[34rem]'}"
					style:top={bare ? headerH : undefined}
				>
					<QueueList />
				</div>
			{/if}

			<!-- What comes next, in the last seconds of a track. Stays up through calm: it is for the
			     screen nobody is touching. -->
			{#if upNext && !bare}
				<button
					type="button"
					transition:fly={{ x: 24, duration: motionMs(350), easing: cubicOut }}
					onclick={() => api.nextTrack()}
					style="bottom:{dockH + 16}px"
					class="absolute right-8 z-20 flex w-80 cursor-pointer items-center gap-3 rounded-2xl border border-foreground/10 bg-background/80 p-2.5 pr-4 text-left transition-colors hover:bg-background xl:right-14"
					aria-label="{t('player.up_next')}: {upNext.title}"
				>
					{#if upNext.thumbnail}
						<img data-fallback
							src={thumb(upNext.thumbnail, 120)}
							alt=""
							class="size-12 shrink-0 rounded-lg bg-muted object-cover"
						/>
					{/if}
					<div class="min-w-0">
						<p class="text-[10px] font-semibold uppercase tracking-[0.2em] text-primary">
							{t('player.up_next')}
						</p>
						<p class="truncate text-sm font-semibold">{upNext.title}</p>
						<p class="truncate text-xs text-muted-foreground">{upNext.artists}</p>
					</div>
				</button>
			{/if}
		</div>
	{:else}
		<!--
			Cinema. This wrapper has to stay transparent while mpv draws under the page
			(video.hole), or its black would hide the picture.
		-->
		<!-- svelte-ignore a11y_no_static_element_interactions -- wheel is the volume gesture -->
		<div class="absolute inset-0 z-0 {video.hole ? '' : 'bg-black'}" onwheel={onArtWheel}>
			<button
				type="button"
				onclick={toggle}
				class="block h-full w-full cursor-pointer"
				aria-label={t('a11y.play_pause')}
			>
				{#if prefs.nativeVideo}
					<div class="h-full w-full inert:bg-black {video.hole ? '' : 'bg-black'}" {@attach holeFor}></div>
				{:else}
					<div
						class="contents"
						{@attach (box: HTMLElement) => {
							claimVideo(box);
							return () => parkVideo(box);
						}}
					></div>
				{/if}
			</button>
		</div>
	{/if}

	<!-- === The dock: every control on one strip along the bottom. The scrubber runs the full width,
	     the widest thing on screen to aim at; transport in the middle, what is playing on the left,
	     what the stage shows on the right. Fades with calm and floats over the stage, which lends its
	     room to the lyrics and the queue while it is gone (see `roomFree`). === -->
	{#if cinema}
		<!-- The floor under the dock, the full width of the screen (the dock itself stops at
		     110rem). Strong enough that the controls read over a white frame. -->
		<div
			class="pointer-events-none absolute inset-x-0 bottom-0 z-10 h-56 bg-gradient-to-t from-black/85 via-black/50 to-transparent transition-opacity {dur} {calm
				? 'opacity-0'
				: ''}"
		></div>
	{/if}
	<div
		role="group"
		data-in
		style="--i:6;--y:32px;--cy:100%;--k:0;--kb:0"
		bind:clientHeight={dockH}
		onpointerenter={() => (overDock = true)}
		onpointerleave={() => (overDock = false)}
		inert={bare}
		class="chrome absolute inset-x-0 bottom-0 z-10 mx-auto w-full max-w-[110rem] px-8 transition-opacity {dur} xl:px-14 {short.current
			? 'pt-2 pb-4'
			: 'pt-3 pb-7'} {calm ? 'opacity-0' : ''}"
	>
		<!-- Fixed-width slots for the times: the font may have no tabular figures, and the bar would
		     shift a few px per tick (#463). -->
		{#if playback.now?.live}
			<!-- The seek row's height (the range input's 16 px), so the dock keeps its size. -->
			<div class="flex h-4 items-center justify-center">
				<LiveBadge onArt={cinema} />
			</div>
		{:else}
			<div class="flex items-center gap-4 text-xs font-medium tabular-nums text-muted-foreground">
				<span class="min-w-[5ch] text-right">{fmt(shownPosition)}</span>
				<div
					class="m3-seek m3-seek-theater wavy relative flex min-w-0 flex-1 items-center {cinema ? 'on-art' : ''}"
					style="--pct:{pct}%"
				>
					<M3SeekWave
						pct={pct / 100}
						paused={playback.paused}
						duration={shownDuration}
						dragging={seekDrag !== null}
						strokeWidth={4.5}
						thumbWidth={5}
						thumbHeight={22}
						maxAmp={3.4}
						wavelength={24}
					/>
					<input
						type="range"
						class="range theater-range min-w-0 flex-1 {cinema ? 'on-art' : ''}"
						style="--pct:{pct}%"
						min="0"
						max={shownDuration || 0}
						value={shownPosition}
						oninput={(e) => (seekDrag = Number(e.currentTarget.value) * playback.speed)}
						onchange={(e) => {
							const v = Number(e.currentTarget.value) * playback.speed;
							playback.position = v;
							seekDrag = null;
							api.seek(v);
						}}
						aria-label={t('player.seek')}
					/>
					{#if seekDrag !== null}
						<span class="seek-bubble" style="left:{pct}%" aria-hidden="true">{fmt(shownPosition)}</span>
					{/if}
				</div>
				<span class="min-w-[5ch] text-right">{fmt(shownDuration)}</span>
			</div>
		{/if}

		<div
			class="grid grid-cols-[1fr_auto_1fr] items-center gap-6 {short.current ? 'mt-1.5' : 'mt-3'}"
		>
			<!-- What's playing: like, the player bar's own ⋮ menu, and Song/Video. -->
			<div class="flex min-w-0 items-center gap-1">
				<!-- One pill, so it reads as a view switch rather than two more actions. Not in cinema,
				     where there is no stage for either column. -->
				<div
					class="hidden items-center gap-0.5 rounded-full bg-foreground/[0.06] p-1 {cinema
						? ''
						: 'lg:flex'}"
				>
					<!-- Karaoke's switch is in the lyrics footer: with the column closed, the dot says
					     it's on, and where (as on the player bar's lyrics button). -->
					{@render sideButton(
						Mic01Icon,
						t('player.lyrics'),
						lyricsShown,
						toggleLyrics,
						playback.karaoke && !lyricsColumn
					)}
					{@render sideButton(Queue01Icon, t('player.queue'), queueShown, toggleQueue)}
				</div>
				<span class="contents" data-effects-toggle><EffectsButton /></span>
				{#if !centered}{@render likeAndMenu()}{/if}
				{#if canSwitch()}
					<div class="ml-2 flex rounded-full bg-foreground/[0.07] p-1" role="group">
						{@render mode(false, t('player.song'))}
						{@render mode(true, t('player.video'))}
					</div>
				{/if}
			</div>

			<!-- Transport. Bigger than the player bar's: at arm's length this is the only control
			     surface on screen, and play is the one you reach for without looking. -->
			<div class="flex items-center gap-2 xl:gap-3">
				{#if episode}
					<SpeedPicker
						class="flex h-10 min-w-10 items-center justify-center rounded-full px-1 text-sm transition-colors hover:bg-foreground/10 aria-expanded:bg-foreground/10"
					/>
				{:else}
					<button
						type="button"
						onclick={() => api.toggleShuffle()}
						class="flex size-10 cursor-pointer items-center justify-center rounded-full transition-colors hover:bg-foreground/10 {shuffleOn
							? 'text-primary'
							: 'text-muted-foreground hover:text-foreground'}"
						aria-label={shuffleLabel}
						title={shuffleLabel}
						aria-pressed={shuffleOn}
					>
						<ShuffleMark dynamic={dynamicOn} class="h-[18px] w-[18px]" />
					</button>
				{/if}
				<button
					type="button"
					onclick={() => api.prevTrack()}
					class="flex cursor-pointer items-center justify-center rounded-full text-foreground/90 transition-colors hover:bg-foreground/10 hover:text-foreground {short.current
						? 'size-10'
						: 'size-12'}"
					aria-label={t('player.previous')}
				>
					<HugeiconsIcon icon={PreviousIcon} class="ico-prev {short.current ? 'h-5 w-5' : 'h-6 w-6'}" />
				</button>
				{#if episode}
					<button
						type="button"
						onclick={() => skipBy(-SKIP_SECS)}
						class="flex size-10 cursor-pointer items-center justify-center rounded-full text-foreground/90 transition-colors hover:bg-foreground/10 hover:text-foreground"
						aria-label={t('player.skip_back', { seconds: SKIP_SECS })}
						title={t('player.skip_back', { seconds: SKIP_SECS })}
					>
						<HugeiconsIcon icon={GoBackward15SecIcon} class="ico-back h-5 w-5" />
					</button>
				{/if}
				<button
					type="button"
					data-lacquer
					data-theater-play
					data-playing={playback.paused ? 'false' : 'true'}
					onclick={() => api.togglePause()}
					class="mx-1 flex cursor-pointer items-center justify-center rounded-full bg-primary text-primary-foreground transition-transform duration-150 hover:scale-[1.06] active:scale-95 {short.current
						? 'size-12'
						: 'size-16'}"
					aria-label={playback.paused ? t('player.play') : t('player.pause')}
				>
					{#if trackLoading()}
						<LimusicLoader class="{short.current ? 'h-6 w-6' : 'h-7 w-7'} text-primary-foreground" />
					{:else}
						<PlayPauseIcon paused={playback.paused} class={short.current ? 'h-6 w-6' : 'h-7 w-7'} />
					{/if}
				</button>
				{#if episode}
					<button
						type="button"
						onclick={() => skipBy(SKIP_SECS)}
						class="flex size-10 cursor-pointer items-center justify-center rounded-full text-foreground/90 transition-colors hover:bg-foreground/10 hover:text-foreground"
						aria-label={t('player.skip_forward', { seconds: SKIP_SECS })}
						title={t('player.skip_forward', { seconds: SKIP_SECS })}
					>
						<HugeiconsIcon icon={GoForward15SecIcon} class="ico-fwd h-5 w-5" />
					</button>
				{/if}
				<button
					type="button"
					onclick={() => api.nextTrack()}
					class="flex cursor-pointer items-center justify-center rounded-full text-foreground/90 transition-colors hover:bg-foreground/10 hover:text-foreground {short.current
						? 'size-10'
						: 'size-12'}"
					aria-label={t('player.next')}
				>
					<HugeiconsIcon icon={NextIcon} class="ico-next {short.current ? 'h-5 w-5' : 'h-6 w-6'}" />
				</button>
				<button
					type="button"
					onclick={cycleRepeat}
					class="flex size-10 cursor-pointer items-center justify-center rounded-full transition-colors hover:bg-foreground/10 {repeat !==
					'off'
						? 'text-primary'
						: 'text-muted-foreground hover:text-foreground'}"
					aria-label={t('player.repeat_state', {
						state:
							repeat === 'off'
								? t('player.repeat_off')
								: repeat === 'one'
									? t('player.repeat_one')
									: t('player.repeat_all')
					})}
					aria-pressed={repeat !== 'off'}
				>
					<!-- icon swap via altIcon/showAlt: `icon` is frozen at mount -->
					<HugeiconsIcon
						icon={RepeatIcon}
						altIcon={RepeatOne01Icon}
						showAlt={repeat === 'one'}
						class="ico-spin h-[18px] w-[18px]"
					/>
				</button>
			</div>

			<!-- What the stage shows, and the volume. -->
			<div class="-mr-2.5 flex min-w-0 items-center justify-end gap-3">
				<!-- svelte-ignore a11y_no_static_element_interactions -- wheel is the volume gesture -->
				<div class="flex items-center gap-1" onwheel={wheelVolume}>
					<button
						type="button"
						class="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
						onclick={toggleMute}
						aria-label={playback.volume === 0 ? t('player.unmute') : t('player.mute')}
					>
						<!-- icon swap via altIcon/showAlt: `icon` is frozen at mount -->
						<HugeiconsIcon
							icon={VolumeHighIcon}
							altIcon={VolumeMute02Icon}
							showAlt={playback.volume === 0}
							class="ico-volume h-[18px] w-[18px]"
						/>
					</button>
					<input
						type="range"
						class="range w-24 xl:w-28 {cinema ? 'on-art' : ''}"
						style="--pct:{playback.volume}%"
						min="0"
						max="100"
						value={playback.volume}
						oninput={(e) => dragVolume(Number(e.currentTarget.value))}
						onchange={(e) => commitVolume(Number(e.currentTarget.value))}
						aria-label={t('player.volume')}
					/>
				</div>
				<Button variant="ghost" size="icon" onclick={() => leaveWindow(openMiniPlayer)} aria-label={t('a11y.toggle_mini')} title={t('a11y.toggle_mini')}>
					<HugeiconsIcon icon={PictureInPicture01Icon} class="ico-pip size-[1.125rem]" />
				</Button>
				<Button variant="ghost" size="icon" onclick={close} aria-label={t('player.exit_theater')} title="{t('player.exit_theater')} (Esc)">
					<HugeiconsIcon icon={ArrowShrink02Icon} class="ico-shrink size-[1.125rem]" />
				</Button>
				<!-- Last, where every video player keeps it. -->
				{#if showVideo()}
					<button
						type="button"
						onclick={toggleCinema}
						class="flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
						aria-label={cinema ? t('player.exit_fullscreen_video') : t('player.fullscreen_video')}
						title="{cinema ? t('player.exit_fullscreen_video') : t('player.fullscreen_video')} (F)"
					>
						<!-- icon swap via altIcon/showAlt: `icon` is frozen at mount -->
						<HugeiconsIcon
							icon={FullScreenIcon}
							altIcon={MinimizeScreenIcon}
							showAlt={cinema}
							class="ico-grow h-5 w-5"
						/>
					</button>
				{/if}
			</div>
		</div>
	</div>

	<!-- In calm, the dock's scrubber comes down to a hairline along the bottom edge: how far into the
	     song, with nothing to click. A transform, so a tick moves a layer instead of repainting. -->
	<div
		class="pointer-events-none absolute inset-x-0 bottom-0 z-10 h-[3px] bg-foreground/10 transition-opacity {dur} {calm
			? ''
			: 'opacity-0'}"
	>
		<div bind:this={line} class="h-full origin-left bg-primary" style="transform:scaleX({pct / 100})"></div>
	</div>
	<!-- The one thing F1 leaves: with the chrome gone the hairline draws itself in (scaleX from 0 to
	     where the song is) and is a plain progress line after that. -->
	{#if hint}
		<p
			role="status"
			in:fade={{ delay: motionMs(500), duration: motionMs(200) }}
			out:fade={{ duration: motionMs(160) }}
			class="pointer-events-none absolute inset-x-0 top-3 z-10 text-center text-xs font-medium tracking-wide text-muted-foreground"
		>
			{t('player.bare_hint')}
		</p>
	{/if}
</section>

{#snippet mode(on: boolean, label: string)}
	<button
		type="button"
		onclick={() => pickVersion(on)}
		aria-pressed={videoSide() === on}
		class="cursor-pointer rounded-full px-3.5 py-1 text-sm font-medium transition-colors {videoSide() ===
		on
			? 'bg-background text-foreground shadow-sm'
			: 'text-muted-foreground hover:text-foreground'}"
	>
		{label}
	</button>
{/snippet}

{#snippet sideButton(
	icon: typeof Mic01Icon,
	label: string,
	on: boolean,
	toggle: () => void,
	karaokeDot = false
)}
	<button
		type="button"
		onclick={toggle}
		class="relative flex size-8 cursor-pointer items-center justify-center rounded-full transition-colors {on
			? 'bg-foreground/10 text-primary'
			: 'text-muted-foreground hover:bg-foreground/10 hover:text-foreground'}"
		aria-label={label}
		aria-pressed={on}
		title={karaokeDot ? t('karaoke.lyrics_hint') : label}
	>
		<HugeiconsIcon {icon} class="ico-{icon === Queue01Icon ? 'queue' : 'mic'} h-4 w-4" />
		{#if karaokeDot}
			<span class="absolute right-1 top-1 size-1.5 rounded-full bg-primary" aria-hidden="true"></span>
		{/if}
	</button>
{/snippet}

<style>
	/* The rise of the entrance, once: `data-in` elements only animate while the section carries
	   `data-stage="in"` (about a second after it opens); `backwards` holds them hidden until their
	   turn so nothing flashes. They start when the disc has covered most of the screen, `--i` apart:
	   title 2, queue 4, header and clock 5, dock 6 (the cover and lyrics are timed in the script,
	   between them). The tokens make "calm" shorter and "off" instant. */
	[data-stage='in'] [data-in] {
		animation: rise var(--dur-enter) var(--ease-spring) backwards;
		animation-delay: calc(var(--dur-slow) * 0.7 + var(--i, 0) * var(--step) * 1.75);
	}
	/* F1: each piece of chrome leaves its own way (header up, clock and queue right, dock down), one
	   after the other (`--k`), and comes back in the other order (`--kb`). `visibility` flips at the
	   end so they leave the tab order and the hit test. Transitions, so a second F1 turns them round
	   where they are. */
	[data-bare] .chrome {
		opacity: 0;
		visibility: hidden;
		translate: var(--cx, 0) var(--cy, 0);
		scale: 0.96;
	}
	[data-fx] .chrome {
		--d: calc(var(--kb, 0) * var(--step) * 1.75);
		--t: calc(var(--dur-enter) * 0.9);
		transition:
			opacity var(--t) var(--ease-out) var(--d),
			translate var(--t) var(--ease-spring) var(--d),
			scale var(--t) var(--ease-spring) var(--d),
			visibility 0s linear var(--d);
	}
	[data-fx][data-bare] .chrome {
		--d: calc(var(--k, 0) * var(--step) * 1.75);
		--t: var(--dur-slow);
		transition:
			opacity var(--t) var(--ease-in) var(--d),
			translate var(--t) var(--ease-in) var(--d),
			scale var(--t) var(--ease-in) var(--d),
			visibility 0s linear calc(var(--t) + var(--d));
	}
	/* Theater effects: the cover breathes, and the artist line follows the title in. */
	.breathe {
		animation: breathe 4s steps(96) infinite alternate paused;
	}
	.breathing {
		animation-play-state: running;
	}
	.stagger > p {
		animation: late var(--dur-enter) var(--ease-out) 140ms backwards;
	}
	@keyframes breathe {
		to {
			transform: scale(1.022);
		}
	}
	@keyframes late {
		from {
			opacity: 0;
			translate: 0 0.75rem;
		}
	}
	@keyframes rise {
		from {
			opacity: 0;
			translate: 0 var(--y, 0);
			scale: 0.97;
		}
	}
</style>
