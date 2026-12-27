<script lang="ts">
	// Theater mode's kinetic lyrics: the song's words drawn by one of the styles in `lyrics/kinetic`.
	// The styles build and move their own nodes; this is the clock, the choice of style and the look.
	// It follows the app's own settings: lyric font, romanization, translation, motion, frame rate.
	import { untrack } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import type { Lyrics } from '$lib/api';
	import { playback } from '$lib/player/player.svelte';
	import { view } from '$lib/system/video.svelte';
	import { frameAfter } from '$lib/motion/pace';
	import { clockAt, reanchor, type Anchor } from '$lib/lyrics/lyricmotion';
	import { appearance } from '$lib/theme/theme.svelte';
	import { indexAt, lookFor, timeline } from '$lib/lyrics/kinetic/core';
	import { subscribeSpectrum } from '$lib/audio/spectrum.svelte';
	import { prefs } from './LyricsView.svelte';
	import { SCENES, type Scene } from '$lib/lyrics/kinetic/styles';

	let { lyrics, top, bottom, right }: { lyrics: Lyrics | null; top: string; bottom: string; right: string } =
		$props();

	const reduced = new MediaQuery('prefers-reduced-motion: reduce');
	let host: HTMLElement | undefined = $state();
	/** The title card: before the first word, and while there are no words to show yet. */
	let intro = $state(true);
	// In the romanization where the lyrics panel is set to show it, timed by its words where it has them.
	const sung = $derived(
		lyrics?.synced && !lyrics.instrumental
			? prefs.romanized
				? lyrics.lines.map((l) => (l.romanized?.trim() ? { ...l, text: l.romanized, words: l.romanized_words } : l))
				: lyrics.lines
			: null
	);
	const song = $derived(sung ? timeline(sung) : null);
	const calm = $derived(reduced.current || appearance.motion !== 'full');
	/** The line's translation, under the words, when the lyrics panel shows translations. */
	let gloss = $state('');
	/** The newest drum hit, 0 to 1, until a frame has taken it. */
	let beat = 0;

	// The sung word strikes on the drum. Listening turns mpv's analyzer filters on, so it is not done
	// at light detail, and it stops with the music and with the window out of sight.
	$effect(() => {
		if (appearance.kineticMode === 'light' || calm || playback.paused || !view.visible) return;
		let floor = -60;
		let before = -60;
		let hit = 0;
		return subscribeSpectrum((db) => {
			const low = db.slice(0, Math.ceil(db.length / 5));
			const level = low.reduce((a, b) => a + b, 0) / low.length;
			// A beat is the low end jumping up, not merely being loud: a held bass note hits once.
			const jump = level - before;
			before = level;
			floor += (level - floor) * 0.05;
			const now = performance.now();
			if (jump > 3 && level > floor + 2 && now - hit > 140) {
				hit = now;
				beat = Math.min(1, jump / 9);
			}
		});
	});

	let wake = () => {};

	$effect(() => {
		const el = host;
		const tl = song;
		if (!el || !tl?.words.length) {
			intro = true;
			return;
		}
		const style = appearance.kineticStyle;
		const light = appearance.kineticMode === 'light';
		const still = calm;
		const offset = lyrics?.offset_ms ?? 0;
		const glossed = prefs.translated;
		// Read so a new lyric font lays the words out again.
		void appearance.lyricFont;
		const gap = light ? 1000 / 30 : appearance.smoothFrames ? 0 : 1000 / 60;
		let punch = 0;
		let sung: HTMLElement | undefined;
		// A whole line needs far less of a strike than one word to be felt.
		const strength = (appearance.kineticMode === 'max' ? 0.11 : 0.07) * (tl.timed ? 1 : 0.35);
		// The rain reads this: it splashes on the word being sung and follows it.
		const mark = (word: HTMLElement | undefined) => {
			if (word === sung) return;
			sung?.removeAttribute('data-singing');
			if (sung) sung.style.scale = '';
			sung = word;
			sung?.setAttribute('data-singing', '');
		};
		gloss = '';
		let scene: Scene | undefined;
		let look = '';
		let at = -2;
		let anchor: Anchor | undefined;
		let heard = NaN;
		let cancel: (() => void) | null = null;
		let last = 0;
		let idle = 0;

		const show = () => {
			const row = tl.words[Math.max(0, at)].row;
			const next = lookFor(style, row, tl);
			if (next !== look) {
				const changed = !!look;
				look = next;
				el.replaceChildren();
				el.dataset.look = next;
				scene = SCENES[next]({ host: el, tl, light, calm: still });
				// A new style arrives rather than appearing: type comes in from nearer the eye, a sheet is
				// laid down on the desk.
				if (changed && !still)
					el.animate(
						next === 'halaman' || next === 'tulisan'
							? [{ opacity: 0, translate: '0 10cqh', rotate: '-2.5deg' }, { opacity: 1 }]
							: [{ opacity: 0, scale: 1.09 }, { opacity: 1 }],
						{ duration: 480, easing: 'cubic-bezier(.23,1,.32,1)' }
					);
			}
			el.toggleAttribute('data-chorus', !light && tl.chorus.has(row));
			mark(scene!.show(at) || undefined);
			const line = lyrics?.lines[tl.at[row]];
			const said = line?.translation?.trim();
			gloss = glossed && said && said.toLowerCase() !== line!.text.trim().toLowerCase() ? said : '';
		};
		const draw = (now: number) => {
			cancel = null;
			const dt = last ? Math.min(0.1, (now - last) / 1000) : 1 / 60;
			last = now;
			// Anchored only when mpv reports a new position (~4x a second): held against a stale one,
			// the clock would be pulled back between two reports.
			if (playback.paused) anchor = undefined;
			else if (!anchor || playback.position !== heard)
				anchor = reanchor(anchor, (heard = playback.position), now, playback.speed);
			const ms = (anchor ? clockAt(anchor, now) : playback.position) * 1000 - offset;
			const i = indexAt(tl.words, ms);
			if (i !== at || !scene) {
				at = i;
				idle = 0;
				show();
			}
			intro = i < 0;
			punch = Math.max(beat, punch * Math.exp(-dt * 10));
			beat = 0;
			// The chorus hits harder.
			const swell = 1 + punch * strength * (el.hasAttribute('data-chorus') ? 1.6 : 1);
			// The tunnel places its words by transform, so it takes the beat in with that.
			if (sung && look !== 'terowongan') sung.style.scale = String(swell);
			scene!.frame(dt, now / 1000, swell);
			// Paused and landed, or the window out of sight: nothing is left to draw.
			idle = playback.paused ? idle + dt : 0;
			if (idle < 2 && view.visible) cancel = frameAfter(gap, draw);
			else last = 0;
		};
		wake = () => {
			idle = 0;
			if (!cancel) cancel = frameAfter(0, draw);
		};
		const resized = new ResizeObserver(() => {
			if (scene) show();
			wake();
		});
		resized.observe(el);
		wake();
		return () => {
			resized.disconnect();
			cancel?.();
			wake = () => {};
			el.replaceChildren();
		};
	});

	// A pause, a seek while paused and the window coming back all need the loop again.
	$effect(() => {
		void view.visible;
		if (playback.paused) void playback.position;
		untrack(() => wake());
	});
</script>

<div
	class="kx-stage"
	data-kinetic
	data-mode={appearance.kineticMode}
	data-gloss={gloss ? '' : undefined}
	style:top
	style:bottom
	style:right
	style:--kx-lyric={appearance.lyricFont || null}
	style:--kx-weight={appearance.lyricFont ? 700 : null}
>
	<!-- The words are drawn for the eye; the lyrics tab is where they are read. -->
	<div bind:this={host} class="kx" data-rain aria-hidden="true"></div>
	{#if gloss && !intro}
		<p class="kx-gloss">{gloss}</p>
	{/if}
	{#if intro && playback.now}
		<div class="kx-title">
			<p class="truncate font-heading font-bold">{playback.now.title}</p>
			<p class="truncate text-muted-foreground">{playback.now.artists}</p>
		</div>
	{/if}
</div>

<style>
	@font-face {
		font-family: 'Kx Display';
		src: url('/fonts/dmserif-latin.woff2') format('woff2');
		unicode-range: U+0000-00FF, U+0131, U+0152-0153, U+2000-206F, U+20AC, U+2122;
		font-display: swap;
	}
	@font-face {
		font-family: 'Kx Display';
		src: url('/fonts/dmserif-latin-ext.woff2') format('woff2');
		unicode-range: U+0100-024F, U+1E00-1EFF;
		font-display: swap;
	}
	@font-face {
		font-family: 'Kx Book';
		src: url('/fonts/ebgaramond-latin.woff2') format('woff2');
		unicode-range: U+0000-00FF, U+0131, U+0152-0153, U+2000-206F, U+20AC, U+2122;
		font-display: swap;
	}
	@font-face {
		font-family: 'Kx Book';
		src: url('/fonts/ebgaramond-latin-ext.woff2') format('woff2');
		unicode-range: U+0100-024F, U+1E00-1EFF;
		font-display: swap;
	}
	@font-face {
		font-family: 'Kx Book';
		font-style: italic;
		src: url('/fonts/ebgaramond-miring-latin.woff2') format('woff2');
		unicode-range: U+0000-00FF, U+0131, U+0152-0153, U+2000-206F, U+20AC, U+2122;
		font-display: swap;
	}
	@font-face {
		font-family: 'Kx Book';
		font-style: italic;
		src: url('/fonts/ebgaramond-miring-latin-ext.woff2') format('woff2');
		unicode-range: U+0100-024F, U+1E00-1EFF;
		font-display: swap;
	}
	.kx-stage {
		position: absolute;
		left: 0;
		z-index: 5;
		overflow: hidden;
		pointer-events: none;
		container-type: size;
		--kx-soft: color-mix(in oklab, var(--primary) 45%, var(--foreground));
		--kx-display: 'Kx Display', 'Sitka Display', Georgia, serif;
		--kx-book: 'Kx Book', 'Sitka Text', Georgia, serif;
		/* What keeps the words readable over whatever the backdrop is doing. */
		/* `closest-side`: it has faded out by the edges, so the stage shows no box. */
		background: radial-gradient(closest-side, color-mix(in oklab, var(--background) 55%, transparent), transparent);
	}
	.kx {
		position: absolute;
		inset: 0;
	}
	.kx-title {
		position: absolute;
		inset: 8cqh 10cqw auto;
		text-align: center;
		font-size: min(2.4cqw, 4.4cqh);
	}
	.kx-title p:first-child {
		font-size: 1.8em;
	}
	.kx :global(.kx-word) {
		position: absolute;
		top: 50%;
		left: 50%;
		white-space: nowrap;
		will-change: transform, opacity;
	}

	/* Tunnel */
	.kx :global(.kx-queue) {
		/* The display face has one weight; a chosen lyric font needs the bold to carry this size. */
		font: var(--kx-weight, 400) min(12cqw, 26cqh) / 1.1 var(--kx-lyric, var(--kx-display));
		letter-spacing: -0.015em;
		color: var(--foreground);
	}
	.kx :global(.kx-far) {
		color: var(--kx-soft);
	}

	/* Paragraph */
	.kx:global([data-look='paragraf']) {
		mask-image: linear-gradient(transparent, #000 28%, #000 72%, transparent);
	}
	.kx :global(.kx-para) {
		position: absolute;
		top: 50%;
		left: 12cqw;
		width: 76cqw;
		text-align: center;
		font-family: var(--kx-lyric, var(--font-heading));
		font-size: min(4.4cqw, 9cqh);
		font-weight: 700;
		line-height: 1.75;
		will-change: transform;
	}
	.kx :global(.kx-para span) {
		display: inline-block;
		position: relative;
		z-index: 1;
		color: color-mix(in oklab, var(--foreground) 36%, transparent);
		transition: color 0.2s;
	}
	.kx :global(.kx-para span.kx-line) {
		color: var(--foreground);
	}
	.kx :global(.kx-para span.kx-hit) {
		color: var(--primary-foreground);
	}
	.kx :global(.kx-mark) {
		position: absolute;
		top: 0;
		left: 0;
		width: 100px;
		transform-origin: 0 0;
		background: var(--primary);
	}

	/* Pop */
	.kx :global(.kx-mid) {
		position: absolute;
		inset: 0;
		display: grid;
		place-content: center;
	}
	.kx :global(.kx-mid > span) {
		grid-area: 1 / 1;
		justify-self: center;
		white-space: nowrap;
		font-family: var(--kx-lyric, var(--font-heading));
		font-size: min(19cqw, 40cqh);
		font-weight: 700;
		line-height: 1.1;
		color: var(--foreground);
	}
	.kx :global(.kx-solid > span) {
		font-size: min(24cqw, 52cqh);
		color: var(--primary);
	}
	.kx :global(.kx-slide > span) {
		font-style: italic;
	}
	.kx :global(.kx-pile) {
		position: absolute;
		top: 50%;
		left: 10cqw;
		width: 80cqw;
		translate: 0 -50%;
		text-align: center;
		text-wrap: balance;
		font-family: var(--kx-lyric, var(--font-heading));
		font-size: min(8cqw, 17cqh);
		font-weight: 700;
		line-height: 1.2;
		color: var(--foreground);
	}
	.kx :global(.kx-pile > span) {
		display: inline-block;
		opacity: 0;
	}

	/* Paper: photographs of real sheets (CC0, `static/kertas`), with the light falling off toward the
	   binding and the edges as it does on a desk. */
	.kx:global([data-look='halaman']),
	.kx:global([data-look='tulisan']) {
		inset: 2cqh 5cqw;
		overflow: hidden;
		border-radius: 3px;
		background: #f7f5f0 url('/kertas/putih.webp');
		box-shadow:
			0 1px 1px rgb(0 0 0 / 0.3),
			0 18px 50px rgb(0 0 0 / 0.45);
	}
	.kx:global([data-look='halaman'])::after,
	.kx:global([data-look='tulisan'])::after {
		position: absolute;
		inset: 0;
		content: '';
		background:
			linear-gradient(90deg, rgb(70 50 30 / 0.22), transparent 7%, transparent 96%, rgb(70 50 30 / 0.08)),
			radial-gradient(130% 110% at 55% 40%, transparent 60%, rgb(60 40 20 / 0.16));
	}

	/* Lines scrolled past fade into the head of the sheet rather than being sliced by its edge. */
	.kx:global([data-look='tulisan'])::before {
		position: absolute;
		top: 0;
		right: 0;
		left: 0;
		z-index: 1;
		height: 16%;
		content: '';
		background: linear-gradient(#f7f5f0 25%, transparent);
	}

	/* Book page */
	.kx:global([data-paper='1']) {
		background-image: url('/kertas/manila.webp');
		background-color: #cfae7e;
	}
	.kx:global([data-paper='2']) {
		background-image: url('/kertas/cokelat.webp');
		background-color: #a98a68;
	}
	.kx :global(.kx-page) {
		position: absolute;
		top: 0;
		left: 0;
		width: 140cqw;
		font: 400 min(3.6cqw, 7.2cqh) / 1.5 var(--kx-book);
		text-align: justify;
		hyphens: auto;
		color: #2a241d;
		mix-blend-mode: multiply;
		will-change: transform;
	}
	.kx :global(.kx-page p) {
		margin: 0;
		text-indent: 1.6em;
	}
	.kx :global(.kx-page p.kx-lean) {
		font-style: italic;
	}
	.kx :global(.kx-page span) {
		font-weight: 400;
		color: #0d0a07;
		-webkit-text-stroke: 0.025em currentColor;
		/* A highlighter's stroke: uneven ends, ink showing through. */
		background: linear-gradient(100deg, transparent 1%, var(--kx-felt) 4%, var(--kx-felt) 95%, transparent 99%)
			no-repeat left 60% / 0% 78%;
		--kx-felt: color-mix(in oklab, var(--primary) 35%, #ffe14d);
		border-radius: 0.5em 0.2em;
		transition: background-size 0.22s cubic-bezier(0.23, 1, 0.32, 1);
	}
	.kx :global(.kx-page span.kx-hit) {
		background-size: 100% 78%;
	}

	/* Handwriting on ruled paper. The rules and the text share one pitch, so every line sits on one. */
	.kx:global([data-look='tulisan']) {
		rotate: -0.5deg;
	}
	.kx :global(.kx-note) {
		--kx-rule: min(13cqh, 8cqw);
		position: absolute;
		top: 0;
		left: 0;
		width: 100%;
		min-height: 100%;
		padding: var(--kx-rule) 5cqw calc(var(--kx-rule) * 8) 13cqw;
		background: repeating-linear-gradient(
			transparent 0 calc(var(--kx-rule) - 1px),
			rgb(70 110 170 / 0.38) calc(var(--kx-rule) - 1px) var(--kx-rule)
		);
		font: 500 calc(var(--kx-rule) * 0.86) / var(--kx-rule) 'Caveat Variable', cursive;
		color: #1b2350;
		will-change: transform;
	}
	/* The margin rule, red, the length of the sheet. */
	.kx :global(.kx-note)::before {
		position: absolute;
		top: -100cqh;
		bottom: -100cqh;
		left: 10cqw;
		width: 1.5px;
		content: '';
		background: rgb(190 60 60 / 0.55);
	}
	.kx :global(.kx-note p) {
		margin: 0;
	}
	.kx :global(.kx-ink) {
		display: inline-block;
		visibility: hidden;
	}
	.kx :global(.kx-ink.kx-hit) {
		visibility: visible;
	}

	/* Editorial column: the current line in full, the ones around it held back. */
	.kx:global([data-look='editorial']) {
		mask-image: linear-gradient(transparent, #000 22%, #000 78%, transparent);
	}
	.kx :global(.kx-column) {
		position: absolute;
		top: 0;
		left: 12cqw;
		width: 72cqw;
		font-family: var(--kx-lyric, var(--font-heading));
		font-size: min(6cqw, 12cqh);
		font-weight: 700;
		line-height: 1.25;
		letter-spacing: -0.01em;
		color: var(--foreground);
		will-change: transform;
	}
	.kx :global(.kx-column p) {
		margin: 0 0 0.4em;
		text-wrap: balance;
		opacity: 0.14;
		transition: opacity 0.3s ease-out;
	}
	.kx :global(.kx-column p.kx-next) {
		opacity: 0.32;
	}
	.kx :global(.kx-column p.kx-now) {
		opacity: 1;
	}
	.kx :global(.kx-slot) {
		display: inline-block;
		overflow: clip;
		padding-bottom: 0.08em;
		vertical-align: top;
		perspective: 4em;
	}
	.kx :global(.kx-roll) {
		display: inline-block;
		transform-origin: 50% 100%;
	}
	.kx :global(.kx-now .kx-roll:not(.kx-hit)) {
		/* Not there yet, for the rain too. */
		visibility: hidden;
		transform: translateY(105%) rotateX(40deg);
	}
	.kx :global(.kx-held) {
		font-family: var(--kx-book);
		font-style: italic;
		font-weight: 500;
		font-size: 1.14em;
		color: var(--kx-soft);
	}
	/* Only on the way up: a line that becomes current is emptied at once. */
	.kx :global(.kx-roll.kx-hit) {
		transition-property: transform;
		transition-timing-function: cubic-bezier(0.23, 1, 0.32, 1);
	}

	.kx-gloss {
		position: absolute;
		right: 12cqw;
		bottom: 12cqh;
		left: 12cqw;
		text-align: center;
		text-wrap: balance;
		font-size: min(2.2cqw, 4cqh);
		line-height: 1.35;
		color: color-mix(in oklab, var(--foreground) 75%, transparent);
	}
	/* Every style stops short of the translation under it. */
	.kx-stage[data-gloss] .kx {
		bottom: 19cqh;
	}
</style>
