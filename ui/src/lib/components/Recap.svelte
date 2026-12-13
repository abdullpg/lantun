<script lang="ts">
	// The Recap: one calendar year of the plays counted for the stats page, told as a story of
	// slides over the whole app below the titlebar, and a share card to take away. Opened from the
	// stats page's banner in December and January; mounted by +layout behind `ui.recapOpen`.
	// Every number is the stats page's own (`listening_stats` with an end), so the two never
	// disagree. The only network is the top artists' photos (the stats page's cache) and covers.
	//
	// COLOUR: each slide is a field of its own colour with its own ink, Limusic's lime and red and a
	// few loud friends, not the theme's: this is an event, and it should not look like a settings
	// page. Every colour here is set together with the text that sits on it (`--bg` with `--ink`,
	// `--pop` with `--pop-ink`), so no theme can make a word unreadable.
	//
	// SLIDES: this file is the stage (the list in order, moving between slides, colour, soundtrack,
	// chrome); each slide is a component in `recap/`. The contract (types in recap/types.ts):
	//  - `SlideDef` (an entry of `SLIDES` in recap/slides.ts, in story order): `id` (unique),
	//    `component`, `show(stats, data)` (falsy skips it), `pal` (a `Pal`, or one made from the stats),
	//    and optionally `sound(stats, r)`, the song its soundtrack plays (none keeps the last one).
	//  - The component gets one prop, `stats: ListeningStats` (`SlideProps`). The rest is
	//    `getRecap()` (recap/context.ts, a `RecapCtx`): year and window, `go`/`next`/`restart`,
	//    `data` (prefetched extras and cover fallbacks), `card`, `guess`.
	//  - Shared pieces: recap/parts.svelte (kicker, sticker, halftone), Cover.svelte, ui.ts,
	//    format.ts, palette.ts. The entrance classes (rise, pop, slap, drop, slide-in, spin-in,
	//    shake, grow-x, grow-y; `--d` is the order) and `.odometer` are styled here.
	// TO ADD A SLIDE: write recap/SlideName.svelte and add one entry to `SLIDES`. A palette goes in
	// the entry; data only that slide needs, in the slide (data.svelte.ts when it must be there
	// before the slide comes up).
	//
	// PERFORMANCE (docs/UI-PERFORMANCE.md): nothing behind the words repaints at rest except the
	// artist slide's name bands and the album slide's record, which loop as transforms of their own
	// layers, only while that slide is up, and not at all unless Motion is Full (Settings > Appearance). Everything else is
	// an entrance that ends: the colour wipe between slides (a clip-path, 0.7 s), the pieces popping
	// in, the minutes rolling, one confetti burst.
	import { onDestroy, onMount } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import { fade } from 'svelte/transition';
	import { cubicInOut } from 'svelte/easing';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		ArrowLeft01Icon,
		ArrowRight01Icon,
		Cancel01Icon,
		VolumeHighIcon,
		VolumeMute02Icon
	} from '@hugeicons/core-free-icons';
	import LogoMark from './LogoMark.svelte';
	import LimusicLoader from './LimusicLoader.svelte';
	import ErrorState from './ErrorState.svelte';
	import * as api from '$lib/api';
	import type { ListeningStats, SongItem } from '$lib/api';
	import { pageCover, playback, ui } from '$lib/player.svelte';
	import { inRoom } from '$lib/lt.svelte';
	import { link } from '$lib/link.svelte';
	import { typing } from '$lib/shortcuts';
	import { windowCorners } from '$lib/win.svelte';
	import { motionMs } from '$lib/theme.svelte';
	import { lengthOf, previewAt, RECAP_SEEN_KEY, recapYear, yearWindow } from '$lib/recap';
	import { t } from '$lib/i18n.svelte';
	import { createCard } from './recap/card.svelte';
	import { setRecap } from './recap/context';
	import { createData } from './recap/data.svelte';
	import { PAL } from './recap/palette';
	import { SLIDES } from './recap/slides';
	import type { Pal, RecapCtx } from './recap/types';

	const close = () => (ui.recapOpen = false);
	// A link out (a dialog's, say) lands on a page this would only hide.
	beforeNavigate(close);

	// Outside December and January there's no banner to open this from; whatever opens it then
	// gets the year so far.
	const year = recapYear() ?? new Date().getFullYear();
	const [since, until] = yearWindow(year);

	let stats = $state.raw<ListeningStats | null>(null);
	let error = $state<string | null>(null);
	// 50 top songs: a few for the slides and the card, all of them for the playlist.
	const load = () =>
		api.listeningStats(since, until, 50).then(
			(s) => ((stats = s), (error = null)),
			(e) => (error = String(e))
		);
	let view: HTMLElement;
	onMount(() => {
		load();
		// Seen it: Home's popup has nothing left to tell.
		localStorage.setItem(RECAP_SEEN_KEY, String(year));
		// Into the story, so a screen reader starts here and Tab walks its controls.
		view.focus();
	});

	// The page under this is taken out of rendering once the fade in is done (+layout), as under
	// theater mode. Mounted without a fade, there is no introend to wait for.
	$effect(() => {
		const frame = requestAnimationFrame(() => {
			if (!view.getAnimations().length) pageCover.recap = true;
		});
		return () => {
			cancelAnimationFrame(frame);
			pageCover.recap = false;
		};
	});

	const slides = $derived.by(() => {
		const s = stats;
		return s?.plays && recap.data.ready ? SLIDES.filter((d) => d.show(s, recap.data)) : [];
	});
	let index = $state(0);
	const slide = $derived(slides[index]);
	// The side the next slide comes in from: the one you moved toward.
	let forward = true;
	function go(i: number) {
		const to = Math.max(0, Math.min(slides.length - 1, i));
		if (to === index) return;
		forward = to > index;
		index = to;
	}

	// Captured, so it runs before the app's own arrows (seek) and marks the key handled, which the
	// app's handler then leaves alone. Not while a dialog over this (new playlist) or a field has it.
	function onKey(e: KeyboardEvent) {
		if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || typing(e.target)) return;
		const owner =
			e.target instanceof HTMLElement && e.target.closest('[role=dialog],[role=alertdialog],[role=menu]');
		if (owner && owner !== view) return;
		const step = { ArrowRight: 1, PageDown: 1, ArrowLeft: -1, PageUp: -1 }[e.key];
		if (step) go(index + step);
		else if (e.key === 'Escape') close();
		else return;
		e.preventDefault();
	}

	/** A page push: the next slide's colour sweeps in from the side it came from, and the last one
	 *  gives way a little underneath until it is covered. */
	const wipe = (_: Element) => ({
		duration: motionMs(620),
		easing: cubicInOut,
		css: (_t: number, u: number) =>
			`clip-path: inset(0 ${forward ? 0 : u * 100}% 0 ${forward ? u * 100 : 0}%)`
	});
	const hold = (_: Element) => ({
		duration: motionMs(620),
		easing: cubicInOut,
		css: (_t: number, u: number) =>
			`z-index: 0; pointer-events: none; translate: ${(forward ? -12 : 12) * u}% 0`
	});

	// --- Colour ---------------------------------------------------------------------------------
	const palOf = (d: (typeof SLIDES)[number], s: ListeningStats): Pal =>
		typeof d.pal === 'function' ? d.pal(s) : d.pal;
	const paint = (p: Pal) =>
		`--bg:${p.bg};--ink:${p.ink};--pop:${p.pop};--pop-ink:${p.popInk};color:${p.ink};background-color:${p.bg};background-image:${p.sky ?? 'none'}`;
	const pal = $derived(slide && stats ? palOf(slide, stats) : PAL.intro);

	// --- Shared with the slides ------------------------------------------------------------------
	// The guessing game: the top three in an order fixed for this opening.
	const order = [0, 1, 2].sort(() => Math.random() - 0.5);
	const choices = $derived<SongItem[]>(
		stats && stats.topSongs.length >= 3 ? order.map((i) => stats!.topSongs[i].song) : []
	);
	let picked = $state<number | null>(null);
	const recap: RecapCtx = {
		year,
		since,
		until,
		go,
		next: () => go(index + 1),
		restart: () => ((picked = null), go(0)),
		data: createData(() => stats, since, until),
		card: createCard(year),
		guess: {
			get choices() {
				return choices;
			},
			get picked() {
				return picked;
			},
			set picked(i) {
				picked = i;
			}
		}
	};
	setRecap(recap);
	// Drawn when the last slide first comes up.
	$effect(() => {
		if (slide?.id === 'outro' && stats) recap.card.ensure(stats, recap.data.yoy);
	});

	// --- Soundtrack ---------------------------------------------------------------------------
	// Each slide plays its own song on a preview player (`preview.rs`): the queue, the stats, the
	// scrobbles and YouTube's history never see it. What was playing is paused for it and resumed
	// after. Not in a Listen Together room or as a phone's remote, where pausing would pause the
	// room or the phone.
	// Live, not read once: a room joined or a phone linked from the titlebar while this is open
	// stops the soundtrack before it can pause the room or the phone.
	const canPlay = $derived(!inRoom() && !link.remote);
	let sound = $state(!inRoom() && !link.remote);
	/** The song on the preview player now. */
	let previewing: string | null = null;
	/** Whether we paused the main player, so closing resumes it. */
	let pausedMain = false;
	/** Bumped by every start and stop: a start that has been overtaken does nothing more. */
	let ask = 0;
	/** The song the slide asks for; `undefined` keeps the one already playing. */
	const soundtrack = $derived(stats ? slide?.sound?.(stats, recap) : undefined);
	async function startSong(song: SongItem) {
		const mine = ++ask;
		previewing = song.video_id;
		if (!pausedMain && playback.now && !playback.paused) {
			try {
				await api.togglePause();
				pausedMain = true;
			} catch {
				// The music we'd pause is still playing: don't play over it.
				if (mine === ask) previewing = null;
				return;
			}
		}
		if (mine !== ask) return;
		try {
			await api.previewPlay(
				song.video_id,
				!!song.is_upload,
				lengthOf(song.duration),
				previewAt(song.duration)
			);
		} catch (e) {
			console.warn('recap soundtrack', e);
			// Nothing plays in its place, so give the paused music back.
			if (mine === ask) stopSound();
		}
	}
	function stopSound() {
		ask++;
		previewing = null;
		api.previewStop().catch(() => {});
		if (pausedMain) {
			pausedMain = false;
			api.togglePause().catch(() => {});
		}
	}
	$effect(() => {
		if (!canPlay && sound) {
			sound = false;
			stopSound();
		}
	});
	// A beat after the slide lands, so flicking through doesn't start a song per slide.
	$effect(() => {
		const song = soundtrack;
		if (!sound || !canPlay || !song || song.video_id === previewing) return;
		const timer = setTimeout(() => startSong(song), 350);
		return () => clearTimeout(timer);
	});
	// Someone started the main player again (Space, a media key): their music wins.
	let wasPaused = playback.paused;
	$effect(() => {
		const paused = playback.paused;
		if (wasPaused && !paused && previewing) {
			ask++;
			pausedMain = false;
			sound = false;
			previewing = null;
			api.previewStop().catch(() => {});
		}
		wasPaused = paused;
	});
	function toggleSound() {
		sound = !sound;
		if (!sound) stopSound();
	}
	// Starts at the app's own level; moving it changes only the soundtrack's.
	let volume = $state(Math.round(playback.volume));
	function setVolume(v: number) {
		volume = v;
		api.previewVolume(v).catch(() => {});
	}
	onDestroy(stopSound);

</script>

<svelte:window onkeydowncapture={onKey} />

<!-- Below the titlebar, which keeps the window's controls and its drag area (it sits at z-50 and
     drew over a full-window version of this). z-40: under dialogs and toasts, so the new-playlist
     dialog and the save toast land on top. -->
<div
	bind:this={view}
	transition:fade={{ duration: motionMs(220) }}
	onintroend={() => (pageCover.recap = true)}
	onoutrostart={() => (pageCover.recap = false)}
	class="recap fixed inset-x-0 bottom-0 top-9 z-40 overflow-hidden outline-none {windowCorners()
		? 'rounded-b-[12px]'
		: ''}"
	style={paint(pal)}
	tabindex="-1"
	role="dialog"
	aria-modal="true"
	aria-label={t('recap.title', { year })}
>
	{#if error && !stats}
		<div class="flex h-full bg-background text-foreground">
			<div class="m-auto"><ErrorState message={error} onRetry={load} /></div>
		</div>
	{:else if !stats || (stats.plays && !recap.data.ready)}
		<div class="flex h-full"><LimusicLoader class="m-auto size-12" /></div>
	{:else if !slides.length}
		<div class="rise flex h-full flex-col items-center justify-center gap-4 px-10 text-center">
			<LogoMark class="size-16" />
			<h2 class="text-4xl font-black tracking-tight">{t('recap.empty_title')}</h2>
			<p class="max-w-md text-lg font-medium opacity-80">{t('recap.empty', { year })}</p>
		</div>
	{:else}
		{#key slide.id}
			{@const Slide = slide.component}
			<section in:wipe out:hold class="absolute inset-0 z-[1] flex overflow-y-auto" style={paint(palOf(slide, stats))}>
				<Slide {stats} />
			</section>
		{/key}

		{#each [-1, 1] as dir (dir)}
			<button
				type="button"
				class="absolute top-1/2 z-20 grid size-12 -translate-y-1/2 cursor-pointer place-items-center rounded-full bg-current/10 transition-colors hover:bg-current/20 {dir <
				0
					? 'left-5'
					: 'right-5'} {(dir < 0 ? index === 0 : index === slides.length - 1) ? 'invisible' : ''}"
				style="color:{pal.ink}"
				aria-label={dir < 0 ? t('recap.previous') : t('recap.next')}
				onclick={() => go(index + dir)}
			>
				<HugeiconsIcon icon={dir < 0 ? ArrowLeft01Icon : ArrowRight01Icon} class="size-6" />
			</button>
		{/each}
	{/if}
	<!-- === Chrome, in the current slide's ink: here in every state, so the way out is too. === -->
	<header class="absolute inset-x-0 top-0 z-20 flex h-14 items-center gap-4 px-5" style="color:{error && !stats ? 'var(--foreground)' : pal.ink}">
		<div class="flex shrink-0 items-center gap-2 text-sm font-extrabold">
			<LogoMark class="size-5" />{t('recap.title', { year })}
		</div>
		<nav class="flex min-w-0 flex-1 gap-1.5">
			{#each slides as s, i (s.id)}
				<button
					type="button"
					class="group flex-1 cursor-pointer py-2"
					aria-label={t('recap.go_to', { n: i + 1 })}
					aria-current={i === index ? 'step' : undefined}
					onclick={() => go(i)}
				>
					<span
						class="block h-1.5 rounded-full transition-colors {i <= index
							? 'bg-current'
							: 'bg-current/25 group-hover:bg-current/45'}"
					></span>
				</button>
			{/each}
		</nav>
		{#if canPlay}
			<!-- The soundtrack's own level, shown while the pointer is over the speaker or the
			     slider has focus. Always mounted and its width kept (docs/UI-PERFORMANCE.md:
			     nothing is inserted under the pointer), so the speaker never moves. -->
			<div class="group/vol flex shrink-0 items-center gap-1">
				<input
					type="range"
					class="range w-24 opacity-0 transition-opacity group-hover/vol:shown group-focus-within/vol:shown"
					style="--pct:{volume}%;--primary:{pal.ink};--muted:color-mix(in oklab, {pal.ink} 25%, transparent)"
					min="0"
					max="100"
					value={volume}
					oninput={(e) => setVolume(Number(e.currentTarget.value))}
					aria-label={t('recap.volume')}
				/>
			<button
				type="button"
				onclick={toggleSound}
				class="grid size-10 shrink-0 cursor-pointer place-items-center rounded-full transition-colors hover:bg-current/15"
				title={sound ? t('recap.sound_off') : t('recap.sound_on')}
				aria-label={sound ? t('recap.sound_off') : t('recap.sound_on')}
				aria-pressed={sound}
			>
				<!-- altIcon/showAlt, not a ternary: `icon` is read once at mount. -->
				<HugeiconsIcon icon={VolumeHighIcon} altIcon={VolumeMute02Icon} showAlt={!sound} class="size-5" />
			</button>
			</div>
		{/if}
		<button
			type="button"
			onclick={close}
			class="grid size-10 shrink-0 cursor-pointer place-items-center rounded-full transition-colors hover:bg-current/15"
			title="{t('recap.close')} (Esc)"
			aria-label={t('recap.close')}
		>
			<HugeiconsIcon icon={Cancel01Icon} class="size-5" />
		</button>
	</header>
</div>

<style>
	/* The Recap's own type: a poster face, whatever the theme sets. Montserrat ships with the app. */
	.recap {
		font-family: 'Montserrat Variable', ui-sans-serif, system-ui, sans-serif;
	}
	.recap :global(.odometer) {
		font-family: 'Oxanium Variable', 'Montserrat Variable', ui-sans-serif, sans-serif;
	}
	/* --- Entrances, each once. Global inside the view: snippets and the odometer share them.
	   `translate`, `scale` and `rotate` are animated as their own properties, so a piece with a
	   resting tilt keeps it. `--d` is the order the pieces arrive in. Durations are the motion
	   tokens' (layout.css) times a factor, so Calm shortens them and Off ends them at once; the
	   factors give today's values at Full (--dur-enter 480 ms, --step 40 ms). --- */
	.recap :global(:is(.rise, .pop, .slap, .drop, .slide-in, .spin-in, .grow-x, .grow-y)) {
		animation-duration: calc(var(--dur-enter) * 1.354); /* 650 ms */
		animation-timing-function: cubic-bezier(0.2, 0.8, 0.2, 1);
		animation-fill-mode: both;
		animation-delay: calc(var(--d, 0) * var(--step) * 2);
	}
	.recap :global(.rise) {
		animation-name: recap-rise;
	}
	.recap :global(.pop) {
		animation-name: recap-pop;
		animation-timing-function: cubic-bezier(0.3, 1.5, 0.5, 1);
	}
	.recap :global(.slap) {
		animation-name: recap-slap;
		animation-timing-function: cubic-bezier(0.3, 1.4, 0.5, 1);
		animation-duration: calc(var(--dur-enter) * 0.9375); /* 450 ms */
	}
	.recap :global(.drop) {
		animation-name: recap-drop;
		animation-timing-function: cubic-bezier(0.3, 1.45, 0.5, 1);
		animation-duration: calc(var(--dur-enter) * 1.667); /* 800 ms */
	}
	.recap :global(.slide-in) {
		animation-name: recap-slide-in;
	}
	.recap :global(.spin-in) {
		animation-name: recap-spin-in;
		animation-timing-function: cubic-bezier(0.25, 1.3, 0.5, 1);
		animation-duration: calc(var(--dur-enter) * 1.875); /* 900 ms */
	}
	.recap :global(.grow-x) {
		animation-name: recap-grow-x;
		transform-origin: left;
	}
	.recap :global(.grow-y) {
		animation-name: recap-grow-y;
		transform-origin: bottom;
	}
	.recap :global(.shake) {
		animation: recap-shake calc(var(--dur-enter) * 0.875) ease-in-out; /* 420 ms */
	}
	/* Out from behind its own baseline. Both ends are spelled out: inset() cannot interpolate to
	   `none`. The negative end leaves room for shadows. */
	@keyframes -global-recap-rise {
		from {
			clip-path: inset(0 -20% 100% -20%);
			translate: 0 1.75rem;
		}
		to {
			clip-path: inset(-50% -20% -50% -20%);
		}
	}
	@keyframes -global-recap-pop {
		from {
			opacity: 0;
			scale: 0.5;
		}
	}
	@keyframes -global-recap-slap {
		from {
			opacity: 0;
			scale: 2.2;
		}
	}
	@keyframes -global-recap-drop {
		from {
			opacity: 0;
			translate: 0 -0.6em;
		}
	}
	@keyframes -global-recap-slide-in {
		from {
			opacity: 0;
			translate: 3rem 0;
		}
	}
	@keyframes -global-recap-spin-in {
		from {
			opacity: 0;
			scale: 0.82;
			rotate: -9deg;
		}
	}
	@keyframes -global-recap-grow-x {
		from {
			scale: 0 1;
		}
	}
	@keyframes -global-recap-grow-y {
		from {
			scale: 1 0;
		}
	}
	@keyframes -global-recap-shake {
		25% {
			translate: -10px 0;
		}
		50% {
			translate: 8px 0;
		}
		75% {
			translate: -5px 0;
		}
	}

	/* The loops belong to Full alone: the tokens only shorten what ends. */
	:global(:root:is([data-motion='calm'], [data-motion='off'])) .recap :global(:is(.marquee, .spin)) {
		animation: none;
	}
	@media (prefers-reduced-motion: reduce) {
		.recap :global(:is(.marquee, .spin)) {
			animation: none;
		}
	}
</style>
