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
	import { hueOf, indexAt, lookFor, poseOf, screenOf, timeline } from '$lib/lyrics/kinetic/core';
	import { artRoom } from '$lib/theme/artroom.svelte';
	import { thumb } from '$lib/library/thumb';
	import { subscribeSpectrum } from '$lib/audio/spectrum.svelte';
	import { prefs } from './LyricsView.svelte';
	import { SCENES, type Scene } from '$lib/lyrics/kinetic/styles';
	import '$lib/lyrics/kinetic/faces.css';

	let { lyrics, top, bottom, right, full }: { lyrics: Lyrics | null; top: string; bottom: string; right: string; full: boolean } =
		$props();

	const reduced = new MediaQuery('prefers-reduced-motion: reduce');
	const room = artRoom();
	/** The wheel angle the palettes turn from: the picked colour, else the cover's, else one of the
	 *  song's own so that two grey covers do not look alike. */
	const hue = $derived(
		hueOf(appearance.kineticColor || room.accent || '') ??
			[...(playback.now?.videoId ?? '')].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7)
	);
	/** A scene (rain and the like) is behind the words: the fields turn to glass so it shows. */
	const glass = $derived(appearance.backdrop !== 'auto');
	/** How far a style leans with its line: single words all the way, columns and sheets a little. */
	const LEAN: Record<string, number> = { roda: 1, layar: 0.15, senja: 0.3, putar: 0.5, kolase: 0.3, pop: 1, editorial: 0.4, paragraf: 0.35, halaman: 0.3, tulisan: 0.3 };
	let host: HTMLElement | undefined = $state();
	let leak: HTMLElement | undefined = $state();
	let flash: HTMLElement | undefined = $state();
	let beside: HTMLElement | undefined = $state();
	let echo: HTMLElement | undefined = $state();
	let stage: HTMLElement | undefined = $state();
	/** The styles with room to spare, where the line can stand huge and faint behind the words. */
	const ECHOED = ['roda', 'putar', 'pop'];
	/** The colour field behind the words, by verse: '0'-'3' flat posters, 'a'/'b' night with neon
	 *  glow, '' where the style brings its own paper. */
	let field = $state('');
	/** The surface the collage is laid on: a photograph of wood, brick or cork. */
	let desk = $state('kayu');
	let side = $state('left');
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
		let drawn = -1;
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
				// The old style leaves as the new one arrives: a copy of it, on its way out.
				if (changed && !still && !light) {
					const out = el.cloneNode(true) as HTMLElement;
					out.removeAttribute('data-rain');
					out.querySelector('[data-singing]')?.removeAttribute('data-singing');
					el.before(out);
					out
						.animate([{ opacity: 1 }, { opacity: 0, scale: 0.9, filter: 'blur(6px)' }], {
							duration: 260,
							easing: 'cubic-bezier(.4,0,1,1)',
							fill: 'forwards'
						})
						.finished.then(() => out.remove(), () => out.remove());
				}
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
							: [{ opacity: 0, scale: 1.16 }, { opacity: 1 }],
						{ duration: 520, delay: 90, fill: 'backwards', easing: 'cubic-bezier(.34,1.45,.64,1)' }
					);
			}
			el.toggleAttribute('data-chorus', !light && tl.chorus.has(row));
			// A new field every four lines, a hard cut like a new shot.
			const block = Math.floor(row / 4);
			desk = ['kayu', 'bata', 'gabus'][block % 3];
			const was = field;
			field =
				next === 'kolase' ? 'kertas'
				: next === 'halaman' || next === 'tulisan' ? ''
				: next === 'layar' ? screenOf(row)
				// Paper and ink change places every other line, the way a lamp is switched.
				: next === 'senja' ? (Math.floor(row / 2) % 2 ? 'malam' : 'senja')
				: next === 'roda' || glass ? (block % 2 ? 'b' : 'a')
				: String(block % 4);
			if (row !== drawn) {
				drawn = row;
				const line = tl.rows[row];
				const lasts = Math.max(900, line[line.length - 1].end - line[0].start);
				if (echo) {
					// The dusk page has it only behind its justified lines, where there is air.
					echo.textContent = (ECHOED.includes(next) || (next === 'senja' && row % 3 === 2)) && !light ? line.map((w) => w.text).join(' ') : '';
					if (!still)
						echo.animate([{ translate: '6cqw -50%', opacity: 0 }, { opacity: 1, offset: 0.12 }, { translate: '-22cqw -50%', opacity: 1 }], {
							duration: lasts + 900,
							easing: 'cubic-bezier(.2,.4,.6,.9)',
							fill: 'forwards'
						});
				}
				// Every new line is a small cut: the camera starts a step closer and settles back.
				if (!still && !light) el.parentElement!.animate([{ scale: 1.055 }, { scale: 1 }], { duration: 640, easing: 'cubic-bezier(.23,1,.32,1)' });
			}
			// A cut to a new field lets a beam of light across the lens.
			if (leak && was && field !== was && !still && !light)
				leak.animate(
					[{ translate: '-70% 0', opacity: 0 }, { opacity: 0.75, offset: 0.35 }, { translate: '70% 0', opacity: 0 }],
					{ duration: 1100, easing: 'cubic-bezier(.4,0,.2,1)' }
				);
			const [lean, shift] = poseOf(row);
			const by = still ? 0 : LEAN[next];
			el.style.rotate = `${lean * by}deg`;
			el.style.translate = `${shift * by}% 0`;
			// The translation takes the side the words leave free.
			side = shift > 0 ? 'left' : 'right';
			mark(scene!.show(at) || undefined);
			const line = lyrics?.lines[tl.at[row]];
			const said = line?.translation?.trim();
			gloss = glossed && said && said.toLowerCase() !== line!.text.trim().toLowerCase() ? said : '';
		};
		// The voices sung over the line on stage, each a slip of its own, lighting word by word.
		const others = new Map<(typeof tl.asides)[number], HTMLElement>();
		const sing = (ms: number) => {
			if (!beside) return;
			const on = tl.asides.filter((a) => ms >= a.start && ms < a.end + 300).slice(-3);
			for (const [a, p] of others) {
				if (on.includes(a)) continue;
				others.delete(a);
				p.animate([{}, { opacity: 0, translate: '0 -0.6em' }], { duration: still ? 0 : 260, easing: 'ease-in', fill: 'forwards' })
					.finished.then(() => p.remove(), () => p.remove());
			}
			for (const a of on) {
				let p = others.get(a);
				if (!p) {
					p = document.createElement('p');
					if (a.far) p.className = 'kx-far';
					for (const w of a.words) {
						p.appendChild(document.createElement('span')).textContent = w.text;
						p.append(' ');
					}
					beside.append(p);
					others.set(a, p);
					if (!still)
						p.animate([{ opacity: 0, scale: 0.7, translate: a.far ? '3em 0' : '-3em 0' }, {}], {
							duration: 380,
							easing: 'cubic-bezier(.34,1.5,.64,1)'
						});
				}
				for (let k = 0; k < a.words.length; k++) p.children[k].classList.toggle('kx-hit', ms >= a.words[k].start);
			}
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
			sing(ms);
			punch = Math.max(beat, punch * Math.exp(-dt * 10));
			beat = 0;
			// The chorus hits harder.
			const swell = 1 + punch * strength * (el.hasAttribute('data-chorus') ? 1.6 : 1);
			// The room lights up with the drum, in the chorus only.
			if (flash) flash.style.opacity = String(el.hasAttribute('data-chorus') ? Math.min(0.22, punch * 0.22) : 0);
			// The reel places its words by transform, so it takes the beat in with that.
			if (sung && look !== 'roda') sung.style.scale = String(swell);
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
		/** Build the style afresh: words are set by measurements, and these have changed. */
		const rebuild = () => {
			look = '';
			drawn = -1;
			if (scene) show();
			wake();
		};
		let size = `${el.clientWidth}x${el.clientHeight}`;
		let settle = 0;
		const resized = new ResizeObserver(() => {
			// The controls coming and going resize the stage over several frames: once it has settled.
			const now = `${el.clientWidth}x${el.clientHeight}`;
			if (now === size) return;
			size = now;
			clearTimeout(settle);
			settle = window.setTimeout(rebuild, 90);
		});
		resized.observe(el);
		wake();
		// Words are measured as they are placed: with a face still on its way they would be set on top
		// of each other, so the style is built again once they are all here.
		let gone = false;
		const faces = [
			'800 40px "Plus Jakarta Sans Variable"',
			'400 40px "Kx Display"',
			'400 40px "Kx Book"',
			'italic 500 40px "Kx Book"',
			'500 40px "Caveat Variable"',
			'400 40px "Kx Script"',
			...['Poster', 'Fat', 'Fell', 'Marker', 'Type', 'Retro', 'Quirk'].map((f) => `400 40px "Kx ${f}"`),
			'italic 400 40px "Kx Fell"',
			...(appearance.lyricFont ? [`700 40px ${appearance.lyricFont}`] : [])
		];
		if (!faces.every((f) => document.fonts.check(f)))
			Promise.allSettled(faces.map((f) => document.fonts.load(f))).then(() => gone || rebuild());
		return () => {
			gone = true;
			resized.disconnect();
			clearTimeout(settle);
			for (const out of el.parentElement?.querySelectorAll('.kx') ?? []) if (out !== el) out.remove();
			cancel?.();
			wake = () => {};
			el.replaceChildren();
			beside?.replaceChildren();
			if (echo) echo.textContent = '';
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
	data-field={intro || !field ? undefined : field}
	data-full={full ? '' : undefined}
	data-glass={glass ? '' : undefined}
	data-side={side}
	style:--kx-h={hue}
	style:--kx-desk={`url('/bahan/${desk}.webp')`}
	style:--kx-wash={room.wash ? `url("${room.wash}")` : 'none'}
	style:--kx-cover={playback.now?.thumbnail ? `url("${thumb(playback.now.thumbnail, 1200)}")` : 'none'}
	data-still={calm || playback.paused ? '' : undefined}
	style:--kx-top={top}
	style:--kx-bottom={bottom}
	style:--kx-right={right}
	style:--kx-lyric={appearance.lyricFont || null}
	style:--kx-weight={appearance.lyricFont ? 700 : null}
>
	<div class="kx-shade" aria-hidden="true"></div>
	<div class="kx-room">
	<p bind:this={echo} class="kx-echo" aria-hidden="true"></p>
	<!-- The words are drawn for the eye; the lyrics tab is where they are read. -->
	<div bind:this={host} class="kx" data-rain aria-hidden="true"></div>
	<div bind:this={beside} class="kx-asides" aria-hidden="true"></div>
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
	<!-- Over the words: the lamp, the beam at a cut, and the chorus light. -->
	<!-- A lamp on the move, so the light on the paper is never quite even. -->
	<div class="kx-lamps" aria-hidden="true"><i></i></div>
	<div bind:this={leak} class="kx-leak" aria-hidden="true"></div>
	<div bind:this={flash} class="kx-flash" aria-hidden="true"></div>
</div>

<style>
	/* The stage is the whole screen, so a field runs edge to edge under the controls; the words keep to
	   `.kx-room`, the part the controls leave free. */
	.kx-stage {
		position: absolute;
		inset: 0;
		z-index: 5;
		overflow: hidden;
		pointer-events: none;
		--kx-soft: color-mix(in oklab, var(--primary) 45%, var(--foreground));
		--kx-display: 'Kx Display', 'Sitka Display', Georgia, serif;
		--kx-book: 'Kx Book', 'Sitka Text', Georgia, serif;
	}
	.kx-room {
		position: absolute;
		top: var(--kx-top);
		right: var(--kx-right);
		bottom: var(--kx-bottom);
		left: 0;
		container-type: size;
		/* What keeps the words readable over whatever the backdrop is doing. */
		/* `closest-side`: it has faded out by the edges, so the stage shows no box. */
		background: radial-gradient(closest-side, color-mix(in oklab, var(--background) 55%, transparent), transparent);
	}
	.kx-stage[data-field] .kx-room {
		background: none;
	}
	.kx {
		position: absolute;
		inset: 0;
		transition:
			rotate 0.42s cubic-bezier(0.34, 1.4, 0.64, 1),
			translate 0.42s cubic-bezier(0.34, 1.4, 0.64, 1);
	}
	.kx-title {
		position: absolute;
		right: 12cqw;
		bottom: 24cqh;
		left: 7cqw;
		rotate: -5deg;
		font-size: min(2.4cqw, 4.4cqh);
	}
	.kx-title p:first-child {
		font: var(--kx-weight, 400) 3.4em/1.1 var(--kx-lyric, var(--kx-display));
	}
	.kx :global(.kx-word) {
		position: absolute;
		top: 50%;
		left: 50%;
		white-space: nowrap;
		will-change: transform, opacity;
	}

	/* Fields, every colour turned from one angle of the wheel (`--kx-h`): the ink its complement, the
	   second colour a third of the way round. Lightness is fixed per field, so contrast holds for any
	   cover. A style only asks for --foreground and --primary, so a field restyles them all. */
	.kx-stage[data-field] {
		--foreground: var(--kx-ink);
		--primary: var(--kx-alt);
		--primary-foreground: var(--kx-bg);
		background: url('/kertas/putih.webp') var(--kx-bg);
		background-blend-mode: multiply;
	}
	.kx-stage[data-field='0'] {
		--kx-bg: oklch(0.91 0.17 var(--kx-h));
		--kx-ink: oklch(0.32 0.2 calc(var(--kx-h) + 180));
		--kx-alt: oklch(0.46 0.21 calc(var(--kx-h) + 140));
	}
	.kx-stage[data-field='1'] {
		--kx-bg: oklch(0.47 0.23 calc(var(--kx-h) + 180));
		--kx-ink: oklch(0.97 0.03 var(--kx-h));
		--kx-alt: oklch(0.86 0.16 calc(var(--kx-h) + 25));
	}
	.kx-stage[data-field='2'] {
		--kx-bg: oklch(0.78 0.17 calc(var(--kx-h) + 35));
		--kx-ink: oklch(0.2 0.1 calc(var(--kx-h) + 215));
		--kx-alt: oklch(0.98 0.04 var(--kx-h));
	}
	/* The film shot: the cover itself, out of focus and pulled down. */
	.kx-stage[data-field='3'] {
		--kx-bg: oklch(0.2 0.06 var(--kx-h));
		--kx-ink: oklch(0.95 0.11 var(--kx-h));
		--kx-alt: oklch(0.83 0.18 calc(var(--kx-h) + 150));
		background:
			linear-gradient(rgb(0 0 0 / 0.38), rgb(0 0 0 / 0.55)),
			var(--kx-wash) center / cover,
			var(--kx-bg);
	}
	.kx-stage[data-field='a'],
	.kx-stage[data-field='b'] {
		--kx-bg: oklch(0.12 0.025 var(--kx-h));
	}
	.kx-stage[data-field='a'] {
		--kx-ink: oklch(0.91 0.2 calc(var(--kx-h) + 120));
		--kx-alt: oklch(0.8 0.13 calc(var(--kx-h) + 240));
		--kx-box: oklch(0.5 0.23 var(--kx-h));
	}
	.kx-stage[data-field='b'] {
		--kx-ink: oklch(0.76 0.23 var(--kx-h));
		--kx-alt: oklch(0.88 0.16 calc(var(--kx-h) + 180));
		--kx-box: oklch(0.38 0.22 calc(var(--kx-h) + 240));
	}
	.kx-stage[data-field][data-glass] {
		background: color-mix(in oklab, var(--kx-bg) 45%, transparent);
	}
	/* The screen's own glow, at its edges only. Painted once; only its strength breathes. */
	.kx-stage[data-field='a']::before,
	.kx-stage[data-field='b']::before {
		position: absolute;
		inset: 0;
		content: '';
		box-shadow:
			inset 0 0 5vmin 1vmin color-mix(in srgb, var(--kx-box) 85%, transparent),
			inset 0 0 20vmin color-mix(in srgb, var(--kx-alt) 24%, transparent);
		animation: kx-glow 2.4s ease-in-out infinite alternate;
	}
	@keyframes kx-glow {
		from {
			opacity: 0.6;
		}
	}
	/* The lens darkening at the corners, and shade where the controls sit on top of a field. */
	.kx-shade {
		position: absolute;
		inset: 0;
	}
	.kx-stage[data-field] .kx-shade {
		background: radial-gradient(130% 115% at 50% 45%, transparent 55%, rgb(0 0 0 / 0.3));
	}
	.kx-stage[data-field]:not([data-full]) .kx-shade {
		background:
			linear-gradient(color-mix(in oklab, var(--background) 82%, transparent), transparent 16%, transparent 62%, color-mix(in oklab, var(--background) 92%, transparent) 92%),
			linear-gradient(to left, color-mix(in oklab, var(--background) 80%, transparent) var(--kx-right), transparent calc(var(--kx-right) * 1.35));
	}
	.kx-leak,
	.kx-flash {
		position: absolute;
		inset: 0;
		opacity: 0;
	}
	.kx-leak {
		background: linear-gradient(105deg, transparent 32%, oklch(0.86 0.15 70 / 0.8) 46%, oklch(0.7 0.2 25 / 0.55) 54%, transparent 68%);
		mix-blend-mode: screen;
	}
	.kx-flash {
		background: radial-gradient(90% 80% at 50% 45%, oklch(0.97 0.06 var(--kx-h)), transparent 75%);
		mix-blend-mode: overlay;
	}

	/* Depth: the big words stand off the field, and the neon ones bloom into the dark. */
	.kx-stage[data-field] :global(.kx-mid > span),
	.kx-stage[data-field] :global(.kx-phrase) {
		text-shadow:
			0.02em 0.03em 0 color-mix(in oklab, var(--kx-bg) 45%, black),
			0.05em 0.09em 0.22em rgb(0 0 0 / 0.35);
	}
	.kx-stage[data-field='a'] :global(:is(.kx-reel.kx-now, .kx-turn)),
	.kx-stage[data-field='b'] :global(:is(.kx-reel.kx-now, .kx-turn)) {
		text-shadow:
			0 0 0.12em color-mix(in oklab, currentColor 65%, transparent),
			0 0 0.5em color-mix(in oklab, currentColor 35%, transparent);
	}
	.kx-stage[data-field] :global(.kx-reel.kx-now.kx-boxed) {
		text-shadow: none;
		box-shadow: 0.06em 0.09em 0 rgb(0 0 0 / 0.35);
	}

	/* Collage: a photographed desk across the whole screen. */
	.kx-stage[data-field='kertas'] {
		--kx-bg: #efe6d2;
		--kx-ink: #221b17;
		--kx-alt: oklch(0.43 0.15 var(--kx-h));
		background: var(--kx-desk) 0 0 / 70vmax #6b4a32;
		box-shadow: inset 0 0 22vmin rgb(0 0 0 / 0.55);
	}
	.kx :global(.kx-board) {
		position: absolute;
		inset: 0;
		will-change: transform;
	}
	.kx :global(.kx-print) {
		position: absolute;
		height: 68cqh;
		filter: drop-shadow(0 1.2cqh 1.6cqh rgb(0 0 0 / 0.5));
	}
	.kx :global(.kx-print img) {
		display: block;
		height: 100%;
		clip-path: polygon(1% 2%, 18% 0, 37% 1.6%, 58% 0.2%, 79% 1.8%, 99% 0.6%, 100% 24%, 98.6% 51%, 100% 77%, 98.8% 99%, 76% 98%, 53% 100%, 31% 98.4%, 12% 100%, 0 97.6%, 1.4% 72%, 0.2% 45%, 1.6% 20%);
	}
	.kx :global(.kx-first) {
		bottom: -4cqh;
		left: -2cqw;
		rotate: -7deg;
	}
	.kx :global(.kx-second-print) {
		top: -6cqh;
		right: -3cqw;
		height: 58cqh;
		rotate: 9deg;
	}
	/* The cover as a print from a lab, held on with tape. */
	.kx :global(.kx-photo) {
		position: absolute;
		top: 7cqh;
		left: 9cqw;
		width: 30cqh;
		aspect-ratio: 1;
		border: 1.4cqh solid #fbf8f1;
		border-bottom-width: 5.5cqh;
		background: #2a2420 var(--kx-cover) center / cover;
		box-shadow:
			0 1px 2px rgb(40 25 10 / 0.3),
			0 1.6cqh 3.4cqh rgb(40 25 10 / 0.28);
		rotate: -6deg;
	}
	.kx :global(.kx-photo)::before {
		position: absolute;
		top: -4cqh;
		left: 30%;
		width: 40%;
		height: 4.4cqh;
		content: '';
		background: rgb(214 196 140 / 0.62);
		rotate: 4deg;
	}
	.kx :global(.kx-cuts) {
		position: absolute;
		top: 50%;
		right: 11cqw;
		left: 30cqw;
		margin: 0;
		padding: 0.6em 0.9em 0.7em;
		translate: 0 -50%;
		background: url('/kertas/putih.webp') #f4ecd9;
		background-blend-mode: multiply;
		box-shadow: 0 1.6cqh 3cqh rgb(0 0 0 / 0.45);
		rotate: -1.2deg;
		text-align: center;
		text-wrap: balance;
		line-height: 1.5;
		font-size: min(6cqw, 12cqh);
	}
	.kx :global(.kx-cut) {
		display: inline-block;
		position: relative;
		margin: 0 0.06em;
		color: var(--kx-ink);
		opacity: 0;
		transform: translateY(-0.3em) scale(1.35) rotate(5deg);
		transition:
			transform 0.28s cubic-bezier(0.34, 1.5, 0.64, 1),
			opacity 0.14s ease-out;
	}
	.kx :global(.kx-cut.kx-hit) {
		opacity: 1;
		transform: rotate(var(--kx-tip, 0deg));
	}
	.kx :global(.kx-cut-label) {
		--kx-tip: -3deg;
		padding: 0 0.3em;
		font-family: var(--kx-book);
		font-style: italic;
		color: #fbf4e4;
		background: url('/kertas/putih.webp') var(--kx-alt);
		background-blend-mode: multiply;
		clip-path: polygon(1% 6%, 24% 0, 52% 5%, 78% 1%, 99% 4%, 100% 92%, 74% 99%, 47% 94%, 21% 100%, 0 93%);
	}
	.kx :global(.kx-cut-pen) {
		--kx-tip: 3deg;
		font: 700 1.35em/1 'Caveat Variable', cursive;
		color: var(--kx-alt);
	}
	.kx :global(.kx-cut-book) {
		--kx-tip: -1.5deg;
		font-family: var(--kx-book);
		font-style: italic;
	}
	.kx :global(.kx-cut-type) {
		--kx-tip: -2deg;
		padding: 0.05em 0.25em;
		font-family: var(--kx-lyric, 'Kx Type', var(--kx-book));
		background: #fffdf6;
		box-shadow: 0 0.3cqh 0.7cqh rgb(40 25 10 / 0.35);
	}
	.kx :global(.kx-cut-marker) {
		--kx-tip: 2.5deg;
		font: var(--kx-weight, 400) 1.15em/1.2 var(--kx-lyric, 'Kx Marker', cursive);
		color: var(--kx-ink);
	}
	.kx :global(.kx-cut-big) {
		--kx-tip: 1.5deg;
		font: 400 1.5em/1.05 var(--kx-lyric, var(--kx-display));
	}
	.kx :global(.kx-cut svg) {
		position: absolute;
		top: -6%;
		left: -12%;
		width: 124%;
		height: 112%;
		overflow: visible;
		fill: none;
		stroke: #b3262e;
		stroke-width: 2.6px;
		stroke-linecap: round;
	}
	.kx :global(.kx-cut.kx-hit svg) {
		animation: kx-draw 0.5s 0.25s cubic-bezier(0.35, 0.1, 0.45, 1) both;
	}

	/* On the sheet the translation is a slip of its own, clear of the prints. */
	.kx-stage[data-field='kertas'] .kx-gloss {
		right: auto;
		left: 50%;
		width: max-content;
		max-width: 60cqw;
		padding: 0.25em 0.8em;
		translate: -50% 0;
		text-align: center;
		color: var(--kx-ink);
		background: #fbf8f0;
		box-shadow: 0 0.6cqh 1.4cqh rgb(40 25 10 / 0.22);
		rotate: -1deg;
	}

	/* Film grain: one small noise tile, jumped about a few times a second. */
	.kx-stage[data-field]:not([data-mode='light'])::after {
		position: absolute;
		inset: -12%;
		z-index: 2;
		content: '';
		background: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='180' height='180'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.85' numOctaves='2' stitchTiles='stitch'/%3E%3CfeColorMatrix type='saturate' values='0'/%3E%3C/filter%3E%3Crect width='180' height='180' filter='url(%23n)'/%3E%3C/svg%3E");
		opacity: 0.14;
		mix-blend-mode: overlay;
		animation: kx-grain 0.6s steps(1) infinite;
	}
	@keyframes kx-grain {
		20% {
			transform: translate(-4%, 3%);
		}
		40% {
			transform: translate(5%, -2%);
		}
		60% {
			transform: translate(-2%, -5%);
		}
		80% {
			transform: translate(3%, 4%);
		}
	}
	.kx-stage[data-still]::before,
	.kx-stage[data-still]::after {
		animation-play-state: paused;
	}
	.kx-stage[data-mode='light']::before {
		animation: none;
	}

	/* The camera is never quite still: a slow drift in, the way a handheld shot sits. */
	.kx-stage:not([data-mode='light']) .kx-room {
		animation: kx-camera 17s ease-in-out infinite alternate;
	}
	.kx-stage[data-still] .kx-room,
	.kx-stage[data-still] .kx-lamps i {
		animation-play-state: paused;
	}
	@keyframes kx-camera {
		from {
			transform: translate(-0.8%, 0.5%) rotate(-0.55deg) scale(1.01);
		}
		50% {
			transform: translate(0.6%, -0.6%) rotate(0.35deg) scale(1.055);
		}
		to {
			transform: translate(0.9%, 0.6%) rotate(0.65deg) scale(1.02);
		}
	}
	.kx-echo {
		position: absolute;
		top: 50%;
		left: 0;
		margin: 0;
		translate: 0 -50%;
		white-space: nowrap;
		font: var(--kx-weight, 400) min(30cqw, 70cqh) / 1 var(--kx-lyric, 'Kx Poster', var(--font-heading));
		text-transform: uppercase;
		color: color-mix(in oklab, var(--foreground) 6%, transparent);
	}
	.kx-lamps {
		position: absolute;
		inset: 0;
		overflow: hidden;
	}
	.kx-lamps i {
		position: absolute;
		display: none;
		will-change: transform;
	}
	.kx-stage[data-field]:not([data-mode='light']) .kx-lamps i {
		display: block;
	}
	.kx-lamps i:only-child {
		top: -45%;
		left: -30%;
		width: 90%;
		height: 130%;
		background: radial-gradient(closest-side, oklch(0.9 0.14 calc(var(--kx-h) + 55) / 0.2), transparent);
		animation: kx-lamp 11s ease-in-out infinite alternate;
	}
	@keyframes kx-lamp {
		from {
			transform: translate(0, 0) scale(0.9);
		}
		50% {
			transform: translate(70%, 35%) scale(1.15);
		}
		to {
			transform: translate(115%, 5%) scale(1);
		}
	}
	/* Screens: a search field, a chat and a lock screen, each on a wallpaper turned from the cover. */
	.kx-stage[data-field='cari'] {
		--kx-bg: #202124;
		--kx-ink: #e8eaed;
		--kx-alt: oklch(0.78 0.13 var(--kx-h));
		background: var(--kx-bg);
	}
	.kx-stage[data-field='obrolan'] {
		--kx-ink: #1c1a17;
		--kx-alt: oklch(0.52 0.17 var(--kx-h));
		--kx-bg: oklch(0.93 0.02 var(--kx-h));
		background:
			linear-gradient(rgb(250 248 244 / 0.82), rgb(250 248 244 / 0.82)),
			var(--kx-wash) center / cover,
			var(--kx-bg);
	}
	.kx-stage[data-field='kunci'] {
		--kx-ink: #fff;
		--kx-alt: #fff;
		--kx-bg: #15130f;
		background:
			linear-gradient(rgb(0 0 0 / 0.3), rgb(0 0 0 / 0.55)),
			var(--kx-cover) center / cover,
			var(--kx-bg);
	}
	/* Pictures laid over one another as they are, not inked into each other like the paper fields. */
	.kx-stage[data-field='3'],
	.kx-stage[data-field='obrolan'],
	.kx-stage[data-field='kunci'] {
		background-blend-mode: normal;
	}
	.kx:global([data-look='layar']) {
		font-family: 'Plus Jakarta Sans Variable', var(--font-heading);
		color: var(--foreground);
	}
	.kx :global(.kx-screen) {
		position: absolute;
		inset: 0;
		transform-origin: 0 0;
		will-change: transform;
	}
	.kx :global(.kx-find) {
		position: absolute;
		top: 24cqh;
		left: 14cqw;
		width: 72cqw;
	}
	.kx :global(.kx-brand) {
		margin: 0 0 4cqh;
		text-align: center;
		font: 400 min(9cqw, 17cqh) / 1 var(--kx-display);
		color: var(--primary);
	}
	.kx :global(.kx-bar) {
		display: flex;
		align-items: center;
		gap: 0.7em;
		padding: 0.6em 1.1em;
		border-radius: 1.6em;
		background: #303134;
		box-shadow: 0 0.6cqh 1.6cqh rgb(0 0 0 / 0.45);
		font: 500 min(3.6cqw, 7cqh) / 1.3 'Plus Jakarta Sans Variable', var(--font-heading);
	}
	/* A magnifying glass: a ring and its handle. */
	.kx :global(.kx-lens) {
		position: relative;
		display: inline-block;
		flex: none;
		width: 0.55em;
		height: 0.55em;
		margin-right: 0.2em;
		border: 0.11em solid currentColor;
		border-radius: 50%;
		opacity: 0.65;
	}
	.kx :global(.kx-lens)::after {
		position: absolute;
		top: 88%;
		left: 82%;
		width: 0.11em;
		height: 0.3em;
		content: '';
		background: currentColor;
		rotate: -45deg;
	}
	.kx :global(.kx-field) {
		flex: 1;
		min-width: 0;
	}
	.kx :global(.kx-caret) {
		display: inline-block;
		width: 0.08em;
		height: 1.05em;
		vertical-align: -0.18em;
		background: var(--primary);
		animation: kx-blink 0.9s steps(1) infinite;
	}
	@keyframes kx-blink {
		50% {
			opacity: 0;
		}
	}
	.kx :global(.kx-suggest) {
		margin-top: 2cqh;
		padding: 0 1.4em;
		font-size: min(2.6cqw, 5cqh);
		opacity: 0.5;
	}
	.kx-stage[data-gloss] :global(.kx-suggest) {
		display: none;
	}
	.kx :global(.kx-suggest p) {
		display: flex;
		align-items: center;
		gap: 0.9em;
		margin: 0.35em 0;
	}
	/* The mouse arrow, at the end of what is being typed. */
	.kx :global(.kx-pointer) {
		position: absolute;
		top: 0;
		left: 0;
		width: 2.2cqh;
		height: 3.4cqh;
		margin: 0.4cqh 0 0 1cqh;
		background: #fff;
		clip-path: polygon(0 0, 100% 62%, 58% 66%, 80% 96%, 62% 100%, 40% 70%, 0 92%);
		filter: drop-shadow(0 1px 2px rgb(0 0 0 / 0.6));
		transition: translate 0.28s cubic-bezier(0.34, 1.3, 0.64, 1);
	}
	.kx :global(.kx-talk) {
		position: absolute;
		top: 30cqh;
		left: 16cqw;
		display: flex;
		flex-direction: column;
		gap: 2.4cqh;
		width: 68cqw;
		font: 600 min(3.6cqw, 7cqh) / 1.3 'Plus Jakarta Sans Variable', var(--font-heading);
	}
	.kx :global(.kx-msg) {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		animation: kx-pop 0.42s cubic-bezier(0.34, 1.55, 0.64, 1) both;
	}
	.kx :global(.kx-msg.kx-mine) {
		align-items: flex-end;
	}
	.kx :global(.kx-msg:not(:last-child)) {
		opacity: 0.62;
	}
	.kx :global(.kx-bubble) {
		max-width: 44cqw;
		min-width: 2.4em;
		padding: 0.5em 0.9em;
		border-radius: 1.1em;
		border-bottom-left-radius: 0.3em;
		color: var(--kx-ink);
		background: #fff;
		box-shadow: 0 0.4cqh 0.9cqh rgb(0 0 0 / 0.22);
	}
	.kx :global(.kx-mine .kx-bubble) {
		border-radius: 1.1em 1.1em 0.3em 1.1em;
		color: #fff;
		background: var(--kx-alt);
	}
	.kx :global(.kx-msg small) {
		margin: 0.3em 0.6em 0;
		font-size: 0.46em;
		color: color-mix(in oklab, var(--kx-ink) 70%, transparent);
	}
	.kx :global(.kx-clock) {
		position: absolute;
		top: 4cqh;
		width: 100%;
		margin: 0;
		text-align: center;
		font: 300 min(14cqw, 24cqh) / 1 'Plus Jakarta Sans Variable', var(--font-heading);
		font-variant-numeric: tabular-nums;
	}
	.kx :global(.kx-lock) {
		position: absolute;
		top: 38cqh;
		left: 20cqw;
		width: 60cqw;
		height: 0;
	}
	.kx-stage[data-gloss] :global(.kx-lock) {
		top: 30cqh;
	}
	/* Cards stack the way notifications do: the newest in front, older ones tucked under it. */
	.kx :global(.kx-note-card) {
		position: absolute;
		top: 0;
		left: 0;
		display: flex;
		gap: 1.6cqw;
		width: 100%;
		padding: 2.4cqh 1.8cqw;
		border-radius: 2.4cqh;
		color: #1c1a17;
		background: #f3f1ec;
		box-shadow: 0 1.2cqh 2.6cqh rgb(0 0 0 / 0.45);
		transform-origin: 50% 0;
		transition:
			transform 0.5s cubic-bezier(0.34, 1.35, 0.64, 1),
			opacity 0.35s,
			filter 0.35s;
		animation: kx-drop 0.55s cubic-bezier(0.34, 1.45, 0.64, 1) both;
	}
	.kx :global(.kx-note-card[data-age='1']) {
		transform: translateY(18cqh) scale(0.92);
		filter: brightness(0.72);
		z-index: -1;
	}
	.kx :global(.kx-note-card[data-age='2']) {
		transform: translateY(30cqh) scale(0.84);
		filter: brightness(0.5);
		z-index: -2;
	}
	.kx :global(.kx-note-card[data-age='3']) {
		opacity: 0;
	}
	.kx :global(.kx-art) {
		flex: none;
		width: 11cqh;
		height: 11cqh;
		border-radius: 2cqh;
		background: rgb(0 0 0 / 0.3) var(--kx-cover) center / cover;
	}
	.kx :global(.kx-note-card small) {
		font-size: min(1.6cqw, 2.8cqh);
		opacity: 0.75;
	}
	.kx :global(.kx-note-card p) {
		margin: 0.2em 0 0;
		font: 700 min(3.4cqw, 6.4cqh) / 1.25 'Plus Jakarta Sans Variable', var(--font-heading);
	}
	@keyframes kx-pop {
		from {
			opacity: 0;
			transform: translateY(2.4em) scale(0.6);
		}
	}
	@keyframes kx-drop {
		from {
			opacity: 0;
			transform: translateY(-16cqh) scale(1.08);
		}
	}

	/* Dusk: warm paper lit from the middle, and the same page with the lamp out. */
	.kx-stage[data-field='senja'],
	.kx-stage[data-field='malam'] {
		--kx-ink: #210807;
		--kx-alt: #210807;
		--kx-bg: #e7d3c0;
		background: url('/kertas/putih.webp') #f1e4d6;
		background-blend-mode: multiply;
		box-shadow: inset 0 0 30vmin 4vmin rgb(78 54 16 / 0.72);
	}
	.kx-stage[data-field='malam'] {
		--kx-ink: #f5dfcc;
		--kx-alt: #f5dfcc;
		--kx-bg: #1d0303;
		background: url('/kertas/putih.webp') #2b0b08;
		background-blend-mode: multiply;
		box-shadow: inset 0 0 26vmin #000;
	}
	.kx:global([data-look='senja']) {
		display: grid;
		place-items: center;
		color: var(--foreground);
	}
	.kx :global(.kx-dusk) {
		grid-area: 1 / 1;
		display: flex;
		flex-direction: column;
		width: max-content;
		max-width: 80cqw;
		font: 400 min(6.2cqw, 11.6cqh) / 1 var(--kx-lyric, 'Kx Fell', var(--kx-book));
	}
	.kx :global(.kx-dusk p) {
		margin: 0;
		text-align: center;
		text-wrap: balance;
	}
	.kx :global(.kx-lead) {
		align-self: flex-start;
		max-width: 7.5em;
		margin-bottom: -0.12em;
	}
	.kx :global(.kx-long :is(.kx-lead, .kx-tail)) {
		max-width: 13em;
	}
	.kx :global(.kx-up) {
		font-size: 1.55em;
		line-height: 0.95;
	}
	.kx :global(.kx-just .kx-up) {
		font-size: 1em;
	}
	.kx :global(.kx-hero) {
		font-size: 2.9em;
		line-height: 0.92;
		white-space: nowrap;
	}
	.kx :global(.kx-hero.kx-short) {
		font-size: 3.7em;
	}
	.kx :global(.kx-tail) {
		font-style: italic;
		align-self: flex-end;
		max-width: 10em;
		font-size: 0.86em;
	}
	.kx :global(.kx-script) {
		align-self: center;
		margin-top: -0.15em;
		padding-left: 2em;
		font: 400 1.7em/1 'Kx Script', 'Segoe Script', cursive;
		rotate: -5deg;
	}
	.kx :global(.kx-just) {
		width: 46cqw;
	}
	.kx :global(.kx-just .kx-set) {
		font-size: 1.25em;
		line-height: 1.12;
		text-align: justify;
		text-align-last: justify;
		text-wrap: wrap;
	}
	.kx :global(.kx-dusk span) {
		display: inline-block;
		opacity: 0;
		translate: 0 0.35em;
		scale: 1.12;
		filter: blur(0.12em);
		transition-property: opacity, translate, scale, filter;
		transition-timing-function: cubic-bezier(0.23, 1, 0.32, 1);
	}
	.kx :global(.kx-dusk span.kx-hit) {
		opacity: 1;
		translate: 0 0;
		scale: 1;
		filter: blur(0);
	}
	.kx-stage[data-field='senja'] .kx-echo,
	.kx-stage[data-field='malam'] .kx-echo {
		font-family: var(--kx-lyric, 'Kx Fell', var(--kx-book));
		text-transform: none;
		color: color-mix(in oklab, var(--foreground) 13%, transparent);
	}

	/* Flying letters. */
	.kx :global(.kx-ch) {
		display: inline-block;
		white-space: pre;
	}
	.kx :global(.kx-letters .kx-odd) {
		color: var(--primary);
	}

	/* Reel */
	.kx :global(.kx-reel) {
		padding: 0 0.14em 0.06em;
		font: 800 min(18cqw, 34cqh) / 1.08 var(--kx-lyric, 'Plus Jakarta Sans Variable', var(--font-heading));
		letter-spacing: -0.035em;
		color: var(--kx-alt);
	}
	.kx :global(.kx-reel.kx-now) {
		color: var(--kx-ink);
	}
	.kx :global(.kx-reel.kx-now.kx-boxed) {
		background: var(--kx-box);
		rotate: -1.5deg;
	}

	/* A new verse, a new face. */
	.kx :global(.kx-reel.kx-face-1) {
		font: var(--kx-weight, 400) min(20cqw, 38cqh) / 1.08 var(--kx-lyric, 'Kx Poster', var(--font-heading));
		letter-spacing: 0;
		text-transform: uppercase;
	}
	.kx :global(.kx-reel.kx-face-2) {
		font: var(--kx-weight, 400) min(18cqw, 34cqh) / 1.08 var(--kx-lyric, 'Kx Fat', var(--font-heading));
		letter-spacing: -0.01em;
	}

	/* Turn */
	.kx :global(.kx-world) {
		position: absolute;
		top: 50%;
		left: 50%;
		will-change: transform;
	}
	.kx :global(.kx-face) {
		display: inline-block;
	}
	.kx :global(.kx-turn) {
		position: absolute;
		top: 0;
		left: 0;
		white-space: nowrap;
		font: 800 min(7cqw, 14cqh) / 1 var(--kx-lyric, 'Plus Jakarta Sans Variable', var(--font-heading));
		letter-spacing: -0.035em;
		color: var(--foreground);
	}
	.kx :global(.kx-turn.kx-second) {
		color: var(--primary);
	}
	.kx :global(.kx-turn.kx-big) {
		font: var(--kx-weight, 400) min(12cqw, 24cqh) / 1 var(--kx-lyric, 'Kx Poster', var(--font-heading));
		letter-spacing: 0;
		text-transform: uppercase;
	}
	.kx :global(.kx-turn.kx-accent) {
		font-family: var(--kx-lyric, 'Kx Fat', var(--kx-display));
		font-weight: var(--kx-weight, 400);
		font-size: min(10cqw, 20cqh);
		color: var(--primary);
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
		font-weight: 800;
		letter-spacing: -0.03em;
		line-height: 1.1;
		color: var(--foreground);
	}
	.kx :global(.kx-solid > span) {
		font-size: min(24cqw, 52cqh);
		color: var(--primary);
	}
	.kx :global(.kx-solid > span) {
		font-family: var(--kx-lyric, 'Kx Poster', var(--font-heading));
		font-weight: var(--kx-weight, 400);
		letter-spacing: 0;
	}
	.kx :global(.kx-slide > span) {
		font-family: var(--kx-lyric, 'Kx Retro', var(--font-heading));
		font-weight: var(--kx-weight, 400);
		letter-spacing: 0;
	}
	.kx :global(.kx-letters > span) {
		font-family: var(--kx-lyric, 'Kx Quirk', var(--kx-display));
		font-weight: var(--kx-weight, 400);
		letter-spacing: 0;
	}
	.kx :global(.kx-pile) {
		position: absolute;
		top: 50%;
		left: 0;
		width: 100%;
		translate: 0 -50%;
		font-family: var(--kx-lyric, 'Plus Jakarta Sans Variable', var(--font-heading));
		font-size: min(11cqw, calc(62cqh / var(--rows, 1)));
		font-weight: 800;
		letter-spacing: -0.03em;
		line-height: 1.08;
		text-transform: uppercase;
		color: var(--foreground);
	}
	.kx :global(.kx-phrase) {
		width: max-content;
		margin-inline: auto;
		white-space: nowrap;
		font-size: 1.28em;
	}
	.kx :global(.kx-phrase:nth-child(even)) {
		translate: 0.5em 0;
		font-size: 0.82em;
		font-family: var(--kx-lyric, 'Kx Fat', var(--kx-display));
		font-weight: var(--kx-weight, 400);
		color: var(--primary);
	}
	.kx :global(.kx-phrase span) {
		display: inline-block;
		opacity: 0;
	}
	/* Each phrase on its own torn strip, slapped down askew. */
	.kx :global(.kx-strips) {
		font-family: var(--kx-lyric, 'Kx Poster', var(--font-heading));
		font-weight: var(--kx-weight, 400);
		letter-spacing: 0.01em;
		line-height: 1.2;
	}
	.kx :global(.kx-strips .kx-phrase) {
		padding: 0 0.1em 0 0.3em;
		rotate: -2.5deg;
		clip-path: polygon(0 4%, 100% 0, 98.5% 96%, 1% 100%);
	}
	.kx :global(.kx-strips .kx-phrase.kx-on) {
		background: var(--primary);
		color: var(--primary-foreground);
	}
	.kx :global(.kx-strips .kx-phrase.kx-on:nth-child(even)) {
		rotate: 3deg;
		background: var(--foreground);
		color: var(--kx-bg);
	}
	.kx :global(.kx-tall) {
		display: inline-block;
	}
	.kx :global(.kx-solid .kx-tall) {
		text-transform: uppercase;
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
	.kx :global(.kx-ink) {
		position: relative;
	}
	.kx :global(.kx-ink svg) {
		position: absolute;
		top: -6%;
		left: -12%;
		width: 124%;
		height: 112%;
		overflow: visible;
		fill: none;
		stroke: #b3262e;
		stroke-width: 2.4px;
		stroke-linecap: round;
	}
	.kx :global(.kx-ink svg.kx-under) {
		top: 16%;
	}
	.kx :global(.kx-ink.kx-hit svg) {
		animation: kx-draw 0.5s 0.3s cubic-bezier(0.35, 0.1, 0.45, 1) both;
	}
	@keyframes kx-draw {
		from {
			clip-path: inset(-25% 100% -25% -12%);
		}
		to {
			clip-path: inset(-25% -12% -25% -12%);
		}
	}

	/* On a flat field the faint lines need more ink than they do over the dark stage. */
	.kx-stage[data-field] :global(.kx-column p) {
		opacity: 0.3;
	}
	.kx-stage[data-field] :global(.kx-column p.kx-next) {
		opacity: 0.5;
	}
	.kx-stage[data-field] :global(.kx-column p.kx-now) {
		opacity: 1;
	}

	.kx-stage[data-field] :global(.kx-para span:not(.kx-line)) {
		color: color-mix(in oklab, var(--foreground) 55%, transparent);
	}

	/* The lime poster is set in the display serif, like a magazine cover. */
	.kx-stage[data-field='0'] :global(.kx-column),
	.kx-stage[data-field='0'] :global(.kx-mid > span) {
		font-family: var(--kx-lyric, var(--kx-display));
		font-weight: var(--kx-weight, 400);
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

	/* Whatever else is being sung, pinned above the line on stage. */
	.kx-asides {
		position: absolute;
		top: 4cqh;
		right: 6cqw;
		left: 6cqw;
		z-index: 1;
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 1cqh;
		font: italic 500 min(3.4cqw, 6.4cqh) / 1.25 var(--kx-book);
	}
	.kx-asides :global(p) {
		max-width: 62%;
		margin: 0;
		padding: 0.1em 0.7em 0.2em;
		color: var(--kx-bg, var(--background));
		background: color-mix(in oklab, var(--foreground) 92%, transparent);
		box-shadow: 0 0.5cqh 1.6cqh rgb(0 0 0 / 0.3);
		rotate: -1.6deg;
	}
	.kx-asides :global(p.kx-far) {
		align-self: flex-end;
		rotate: 1.8deg;
	}
	.kx-asides :global(span) {
		opacity: 0.35;
		transition: opacity 0.14s ease-out;
	}
	.kx-asides :global(span.kx-hit) {
		opacity: 1;
	}
	.kx-gloss {
		position: absolute;
		right: 36cqw;
		bottom: 11cqh;
		left: 7cqw;
		text-wrap: balance;
		font: italic 500 min(2.8cqw, 5cqh) / 1.25 var(--kx-book);
		color: color-mix(in oklab, var(--foreground) 82%, transparent);
		text-shadow:
			0 0 0.25em var(--kx-bg, var(--background)),
			0 0 0.7em var(--kx-bg, var(--background));
	}
	.kx-stage[data-side='right'] .kx-gloss {
		right: 7cqw;
		left: 36cqw;
		text-align: right;
	}
	/* Every style stops short of the translation under it. */
	.kx-stage[data-gloss] .kx {
		bottom: 19cqh;
	}
</style>
