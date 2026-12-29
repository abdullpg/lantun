<script lang="ts">
	// Theater mode's kinetic lyrics: the song's words drawn by one of the styles in `lyrics/kinetic`.
	// The styles build and move their own nodes; this is the clock, the choice of style and the look.
	// It follows the app's own settings: lyric font, romanization, translation, motion, frame rate.
	import { flushSync, untrack } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { fade } from 'svelte/transition';
	import { cubicOut } from 'svelte/easing';
	import { getSettings, type Lyrics } from '$lib/api';
	import { playback } from '$lib/player/player.svelte';
	import { view } from '$lib/system/video.svelte';
	import { frameAfter } from '$lib/motion/pace';
	import { clockAt, reanchor, type Anchor } from '$lib/lyrics/lyricmotion';
	import { appearance } from '$lib/theme/theme.svelte';
	import { gentle, handheld, hueOf, indexAt, lookFor, poseOf, sectionsOf, Spring, timeline, STYLES } from '$lib/lyrics/kinetic/core';
	import { feelOf, gradeOf, moodOfLines } from '$lib/lyrics/kinetic/feel';
	import { pour } from '$lib/lyrics/kinetic/live';
	import { lamp } from '$lib/lyrics/kinetic/light';
	import { artRoom } from '$lib/theme/artroom.svelte';
	import { thumb } from '$lib/library/thumb';
	import { prefs } from './LyricsView.svelte';
	import { SCENES, type Scene } from '$lib/lyrics/kinetic/styles';
	import { repaint } from '$lib/lyrics/webgl/hall';
	import { reactor, show as reactWith } from '$lib/lyrics/kinetic/react';
	import '$lib/lyrics/kinetic/faces.css';
	// In this order: later files win.
	import '$lib/lyrics/kinetic/css/stage.css';
	import '$lib/lyrics/kinetic/css/fields.css';
	import '$lib/lyrics/kinetic/css/collage.css';
	import '$lib/lyrics/kinetic/css/camera.css';
	import '$lib/lyrics/kinetic/css/screens.css';
	import '$lib/lyrics/kinetic/css/dusk.css';
	import '$lib/lyrics/kinetic/css/words.css';
	import '$lib/lyrics/kinetic/css/paper.css';
	import '$lib/lyrics/kinetic/css/column.css';
	import '$lib/lyrics/kinetic/css/extras.css';
	import '$lib/lyrics/kinetic/css/baru.css';
	import '$lib/lyrics/kinetic/css/retro.css';
	import '$lib/lyrics/kinetic/css/gelombang.css';
	import '$lib/lyrics/kinetic/css/lensa.css';
	import '$lib/lyrics/kinetic/css/ketik.css';
	import '$lib/lyrics/kinetic/css/light.css';
	import '$lib/lyrics/kinetic/css/takes.css';
	import '$lib/lyrics/kinetic/css/brat.css';
	import '$lib/lyrics/kinetic/css/posters.css';
	import '$lib/lyrics/kinetic/css/denyut.css';
	import '$lib/lyrics/kinetic/css/gugus.css';
	import '$lib/lyrics/webgl/lorong.css';
	import '$lib/lyrics/kinetic/css/fx.css';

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
	/** Theater's own background shows behind every look, unless the looks' own are asked for. */
	const follow = $derived(!appearance.kineticOwnBackground);
	/** A scene (rain and the like) is behind the words: the fields turn to glass so it shows. */
	const glass = $derived(appearance.backdrop !== 'auto');
	/** How far the camera goes in on a line that has been read, where it is not the usual. */
	const ZOOM: Partial<Record<string, number>> = { editorial: 0.07, paragraf: 0.07, halaman: 0.03, tulisan: 0.03, layar: 0.07, kolase: 0.04, strip: 0.08, retro: 0.04, sinema: 0.05, cd: 0.04, brat: 0.05, stiker: 0.05, senja: 0.08, blok: 0.04, cetak: 0.03, balon: 0.04, denyut: 0.03 };
	/** The camera's move from one look to the next. */
	const PAN: KeyframeAnimationOptions = { duration: 520, easing: 'cubic-bezier(.65,0,.25,1)' };
	/** How long before its first word a new look sets off, about what it takes to be readable. */
	const EARLY = 240;
	/** The longest a look takes to arrive: nothing to read for longer than this looks like a fault. */
	const ARRIVE = 340;
	/** How far a style leans with its line: single words all the way, columns and sheets a little. */
	/** How far a look with room to spare moves aside, in % of the stage, take by take. */
	const ASIDE: Partial<Record<string, number>> = { pop: 5, roda: 10, putar: 8, senja: 6, tulisan: 6 };
	const LEAN: Record<string, number> = { roda: 0.5, layar: 0, sorot: 0, bunga: 0, strip: 0, cd: 0, tipo: 0, bentuk: 0, sinema: 0, retro: 0, gelombang: 0, lensa: 0, ketik: 0, senja: 0.3, putar: 0.5, kolase: 0.3, pop: 0.5, editorial: 0.4, paragraf: 0.35, halaman: 0.3, tulisan: 0.3, brat: 0, stiker: 0, blok: 0, cetak: 0, balon: 0, angkasa: 0, denyut: 0, gugus: 0, lorong: 0 };
	/** Looks that are one field wider than the screen. */
	const FIELDS = new Set(['brat', 'blok', 'cetak', 'balon', 'angkasa', 'denyut', 'lorong']);
	let host: HTMLElement | undefined = $state();
	let veil: HTMLElement | undefined = $state();
	let beside: HTMLElement | undefined = $state();
	let reacts: HTMLElement | undefined = $state();
	/** The colour field behind the words, by verse: '0'-'3' flat posters, 'a'/'b' night with neon
	 *  glow, '' where the style brings its own paper. */
	let field = $state('');
	/** What the collage is laid on, photographs all: a full sheet of paper, then a desk, by section. */
	const DESKS = ['/kertas/putih.webp', '/bahan/kayu.webp', '/kertas/manila.webp', '/bahan/gabus.webp', '/kertas/putih.webp', '/bahan/bata.webp'];
	let desk = $state(DESKS[0]);
	/** The colour grade of the section: warm, cool or rose. */
	let grade = $state(0);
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
	// By what the words are, not by which object holds them: a cache refreshed or a translation
	// arriving in mid-song must not start the stage over.
	const heardAs = $derived(sung ? JSON.stringify(sung, (k, v) => (k === 'translation' ? undefined : v)) : '');
	const song = $derived(heardAs ? timeline(JSON.parse(heardAs)) : null);
	const late = $derived(lyrics?.offset_ms ?? 0);
	const calm = $derived(reduced.current || appearance.motion !== 'full');
	/** The record on the opening card waits for its cover, so it never arrives blank. 1000px: the
	 *  gallery walls (`lorong`) hang it larger than the record ever shows it. */
	const art = $derived(thumb(playback.now?.thumbnail, 1000) ?? '');
	/** The song whose cover has been decoded. */
	let ready = $state('');
	$effect(() => {
		const url = art;
		const id = playback.now?.videoId ?? '';
		const img = new Image();
		const done = () => {
			ready = id;
			cover = img;
			flow?.frame(0, cover, false);
		};
		img.src = url;
		img.decode().then(done, done);
	});
	/** The cover, flowing behind the styles that have no picture of their own. */
	const FLOWS = new Set(['roda', 'layar', 'sorot', 'putar', 'pop', 'editorial', 'paragraf']);
	let pool: HTMLCanvasElement | undefined = $state();
	let cover: HTMLImageElement | undefined;
	let flows = $state(true);
	const living = $derived(appearance.kineticLive && !follow && !glass && appearance.kineticMode !== 'light' && (intro || flows));
	const flow = $derived(pool && pour(pool));
	let rig: HTMLElement | undefined = $state();
	const beam = $derived(rig && lamp(rig));
	/** The record rolls in from one side and off to the other, turning as far as it travels. */
	const roll = (_: Element, { way, ms }: { way: number; ms: number }) => ({
		duration: calm ? 0 : ms,
		easing: cubicOut,
		css: (t: number) => `transform: translateX(${(1 - t) * way * 80}cqw) rotate(${(1 - t) * way * 420}deg)`
	});
	/** Which side this song's record comes from. */
	const from = $derived((playback.now?.videoId ?? '').charCodeAt(0) % 2 ? 1 : -1);
	/** The picture left behind stays a moment over the new one, under the words, and dissolves. */
	function dissolve() {
		if (!veil || calm || appearance.kineticMode === 'light') return;
		const from = getComputedStyle(veil.parentElement!);
		veil.style.background = from.background;
		veil.style.backgroundBlendMode = from.backgroundBlendMode;
		veil.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 650, easing: 'cubic-bezier(.4,0,.2,1)' });
	}
	/** How long one song's picture takes to become the next: in step with the audio crossfade. */
	let fadeMs = 700;
	getSettings().then(
		(s) => s.crossfade === 'true' && (fadeMs = Math.min(2600, Math.max(700, (Number(s.crossfade_secs) || 5) * 450))),
		() => {}
	);
	let shownSong = '';
	// Before the page changes: the picture as it stands, field, light and all, is laid over the stage.
	$effect.pre(() => {
		const id = playback.now?.videoId ?? '';
		untrack(() => {
			const stage = host?.closest<HTMLElement>('.kx-stage');
			if (shownSong && id !== shownSong && stage && !calm && appearance.kineticMode !== 'light') handOver(stage);
			shownSong = id;
		});
	});
	function handOver(stage: HTMLElement) {
		stage.parentElement?.querySelectorAll('.kx-leaving').forEach((old) => old.remove());
		const old = copy(stage);
		old.classList.add('kx-leaving');
		old.removeAttribute('data-kinetic');
		old.querySelectorAll('[data-rain]').forEach((n) => n.removeAttribute('data-rain'));
		old.setAttribute('aria-hidden', 'true');
		stage.after(old);
		// The last song's words leave ahead of its picture: fading with it, they sat on the new title.
		old.querySelectorAll('.kx, .kx-asides, .kx-foot').forEach((n) => n.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 250, fill: 'forwards' }));
		old.animate([{ opacity: 1, scale: 1, filter: 'blur(0)' }, { opacity: 0, scale: 1.08, filter: 'blur(12px)' }], {
			duration: fadeMs,
			easing: 'cubic-bezier(.45,0,.4,1)',
			fill: 'forwards'
		}).finished.then(() => old.remove(), () => old.remove());
	}
	/** The line's translation, under the words, when the lyrics panel shows translations. */
	let gloss = $state('');
	/** A silence this long puts the record up. */
	const PAUSE = 10000;
	/** Looks that are a picture or a surface of their own: over theater's plain backdrop they fill
	 *  the screen. With a rain or a scene chosen they lie on it as a sheet, so it stays in sight. */
	const FULL = new Set(['retro', 'halaman', 'tulisan', 'kolase', 'brat', 'blok', 'cetak', 'balon', 'angkasa', 'denyut', 'lorong', 'bunga', 'sinema', 'gelombang', 'lensa', 'ketik']);
	/** The look on stage, and whether theater's background is what stands behind it. */
	let staged = $state('');
	const under = $derived(follow && (glass || intro || !FULL.has(staged)));
	// Theater's background and a look's own change places softly, whichever way it goes.
	let wasUnder: boolean | undefined;
	$effect.pre(() => {
		const now = under;
		untrack(() => {
			const stage = veil?.parentElement;
			if (stage && wasUnder !== undefined && now !== wasUnder && !calm && appearance.kineticMode !== 'light') {
				if (now) dissolve();
				else stage.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 450, easing: 'ease-out' });
			}
			wasUnder = now;
		});
	});
	// A stage that covers the screen hides the layers theater lays under it: they were animated
	// unseen. Set once it has faded in over them, lifted the moment they are wanted again.
	$effect(() => {
		const room = veil?.parentElement?.parentElement;
		if (!room || under || glass) return;
		const timer = setTimeout(() => room.setAttribute('data-kx-covers', ''), 700);
		return () => {
			clearTimeout(timer);
			room.removeAttribute('data-kx-covers');
		};
	});
	/** How many times each song has come round again: every time it is filmed differently. */
	const laps = new Map<string, { n: number; far: boolean }>();
	const lapOf = (ms: number) => {
		const id = playback.now?.videoId ?? '';
		const lap = laps.get(id) ?? { n: 0, far: false };
		laps.set(id, lap);
		if (ms > 30000) lap.far = true;
		else if (lap.far && ms < 8000) [lap.n, lap.far] = [lap.n + 1, false];
		return lap.n;
	};
	/** The record is up because the next line is a while off. */
	let waiting = $state(false);
	let dots: SVGElement | undefined = $state();
	let wake = () => {};
	/** The camera's own drift: [x in %, scale], in and back over 34 seconds. Sideways and in only: a
	 *  turn or a rise moves every word on screen up or down. */
	const DRIFT = [[-0.8, 1.01], [0.6, 1.025], [0.9, 1.012]];
	/** A copy of the picture to leave behind. A canvas is cloned blank, so it is painted over. */
	const copy = (el: HTMLElement) => {
		// The WebGL hall's buffer is gone once compositing has taken it: draw it again this instant.
		repaint();
		const out = el.cloneNode(true) as HTMLElement;
		out.removeAttribute('data-rain');
		const drawn = el.querySelectorAll('canvas');
		out.querySelectorAll('canvas').forEach((c, k) => c.getContext('2d')?.drawImage(drawn[k], 0, 0));
		return out;
	};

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
		const offset = late;
		const sheeted = follow;
		const scened = glass;
		const glossed = prefs.translated;
		// Read so a new lyric font lays the words out again.
		void appearance.lyricFont;
		const gap = light ? 1000 / 30 : appearance.smoothFrames ? 0 : 1000 / 60;
		let sung: HTMLElement | undefined;
		// The rain reads this: it splashes on the word being sung and follows it.
		const mark = (word: HTMLElement | undefined) => {
			if (word === sung) return;
			sung?.removeAttribute('data-singing');
			sung = word;
			if (!sung) return;
			const w = tl.words[Math.max(0, at)];
			// A word that names a feeling gives off its colour.
			sung.dataset.feel = feelOf(w.text);
			sung.style.setProperty('--kx-lasts', `${Math.max(240, Math.min(900, w.end - w.start))}ms`);
			sung.setAttribute('data-singing', '');
		};
		gloss = '';
		let scene: Scene | undefined;
		let look = '';
		let at = -2;
		let drawn = -1;
		let shownPart = -1;
		let settling = false;
		/** 0 while the lines are being sung, easing to 1 when nothing is: the camera wanders. */
		let roam = 0;
		// Soft and just short of swinging past: a hand reframing, not a motor.
		const cam = { x: new Spring(0, 14, 7.5), s: new Spring(1, 26, 11) };
		/** The push in once a line is all read. Stiff and damped: it arrives fast and stays, never past. */
		const punch = new Spring(0, 90, 19);
		const react = reactor(document.documentElement.lang.startsWith('id') ? 'id' : 'en');
		let lap = 0;
		let reacted = -1;
		let closed = -1;
		/** How far the camera may close before a lit word, or the thing it is written beside, touches
		 *  the edge of the screen. */
		const spare = () => {
			const view = host!.closest('.kx-stage')!.getBoundingClientRect();
			const [cx, cy] = [view.left + view.width / 2, view.top + view.height / 2];
			let most = 1;
			for (const word of host!.querySelectorAll('.kx-hit, [data-singing], .kx-still, .kx-cd, .kx-set-kaset, .kx-phone')) {
				const b = word.getBoundingClientRect();
				if (!b.width) continue;
				const wide = Math.max(cx - b.left, b.right - cx) / (view.width / 2);
				const tall = Math.max(cy - b.top, b.bottom - cy) / (view.height / 2);
				most = Math.min(most, 0.92 / Math.max(wide, tall, 0.01) - 1);
			}
			return Math.max(0, most);
		};
		let anchor: Anchor | undefined;
		let heard = NaN;
		let cancel: (() => void) | null = null;
		let last = 0;
		let idle = 0;
		/** The camera's own clock: it stands still with the music, so nothing jumps on the way back. */
		let age = 0;
		/** 0 while playing, easing to 1 in a pause: the camera steps back. */
		let rest = 0;
		/** Shout, then whisper: the chorus drives the camera harder, and once it is over the stage
		 *  breathes out over a few seconds — float, drift and push all settle. A ballad never shouts. */
		const soft = gentle(tl);
		let energy = 0.45;
		let shouting = false;
		let lastMs = NaN;
		/** What a section is about, read from its own lines once. */
		const moods = new Map<number, ReturnType<typeof moodOfLines>>();
		const moodAt = (part: number) => {
			let mood = moods.get(part);
			if (mood === undefined) moods.set(part, (mood = moodOfLines(tl.rows.filter((_, r) => sectionsOf(tl)[r] === part))));
			return mood;
		};
		const show = () => {
			const row = tl.words[Math.max(0, at)].row;
			const next = lookFor(style, row, tl, lap);
			const part = sectionsOf(tl)[row];
			shouting = tl.chorus.has(row);
			const changedPart = part !== shownPart;
			// Each section is another take of the look (`../../lyrics/kinetic/css/takes.css`), set before
			// the words are measured.
			const take = part % 3;
			const root = el.closest<HTMLElement>('.kx-stage');
			const mood = moodAt(part);
			const swaps = next !== look;
			if (swaps) {
				el.parentElement!.style.transition = 'none';
				// The last look's push in would carry the new one past the edges.
				punch.set(0);
				closed = -1;
			}
			// Written only when it changes: each one is a restyle of everything on the stage.
			const dress = (key: string, value: string) => {
				if (root && root.dataset[key] !== value) root.dataset[key] = value;
			};
			dress('take', String(take));
			// The pattern of light thrown over it: never the same two sections running.
			dress('gobo', String((part + STYLES.indexOf(next)) % 4));
			// For the rules that dress the whole stage by the look: a `:has()` there is re-asked on every
			// change in the page (docs/UI-PERFORMANCE.md).
			dress('look', next);
			dress('tone', mood || 'cover');
			dress('angle', tl.chorus.has(row) ? 'low' : mood === 'sedih' || mood === 'pergi' || mood === 'malam' || take === 2 ? 'high' : 'eye');
			shownPart = part;
			// Which background stands behind depends on the look, and `brat` measures itself against it.
			if (next !== staged) {
				staged = next;
				flushSync();
			}
			// Only another look is built afresh: the same one carries on where it was, so a chat keeps
			// its messages and a page its writing.
			if (next !== look) {
				// The camera travels from one picture to the next: both are on screen the whole way, the
				// new one over the old. Aside one way, the other, or straight through, by section.
				const turn = !!look && !still && !light && !settling;
				const way = part % 3;
				const far = FIELDS.has(next) || FIELDS.has(look) ? 180 : 100;
				if (turn) {
					for (const old of el.parentElement!.querySelectorAll('.kx')) if (old !== el) old.remove();
					const out = copy(el);
					out.querySelector('[data-singing]')?.removeAttribute('data-singing');
					el.before(out);
					const to = way === 2 ? { transform: 'scale(1.5)', opacity: 0, filter: 'blur(0.12em)' } : { transform: `translateX(${way ? far : -far}cqw)`, filter: 'blur(0.12em)' };
					// Straight through, the two stand in the same place: the old one is gone before the
					// new one shows, or both are read on top of each other. The swap carries motion blur.
					out.animate([{ transform: 'none', filter: 'blur(0)' }, to], way === 2 ? { ...PAN, duration: 240 } : PAN).finished.then(() => out.remove(), () => out.remove());
				}
				look = next;
				el.replaceChildren();
				el.dataset.look = next;
				el.toggleAttribute('data-sheet', sheeted && (scened || !FULL.has(next)));
				scene = SCENES[next]({ host: el, tl, light, calm: still, title: playback.now?.title ?? 'Lantun', artist: playback.now?.artists ?? '', art, lap });
				if (turn)
					el.animate(
						[way === 2 ? { transform: 'scale(0.6)', opacity: 0, filter: 'blur(0.12em)' } : { transform: `translateX(${way ? -far : far}cqw)`, filter: 'blur(0.12em)' }, { transform: 'none', filter: 'blur(0)' }],
						way === 2 ? { ...PAN, delay: 180, fill: 'backwards' } : PAN
					);
			}
			el.toggleAttribute('data-chorus', !light && tl.chorus.has(row));
			// A new field with each section of the song.
			const block = sectionsOf(tl)[row];
			desk = DESKS[block % DESKS.length];
			grade = gradeOf[moodAt(block)] ?? block % 3;
			const was = field;
			field =
				next === 'kolase' ? 'kertas'
				// Paper fills the whole screen; a book page changes stock with the section.
				: next === 'tulisan' ? 'polos'
				: next === 'halaman' ? ['polos', 'manila', 'cokelat'][block % 3]
				// Paper and ink change places from one section to the next, the way a lamp is switched.
				: next === 'senja' ? (block % 2 ? 'malam' : 'senja')
				: next === 'strip' || next === 'tipo' ? 'putih'
				: next === 'bentuk' ? (block % 2 ? 'ungu' : 'putih')
				: next === 'sinema' || next === 'retro' || next === 'gelombang' || next === 'lensa' || next === 'ketik' ? 'a'
				: next === 'cd' ? 'abu'
				: FIELDS.has(next) ? ''
				: next === 'roda' || next === 'layar' || next === 'sorot' || next === 'bunga' || glass || (appearance.kineticLive && FLOWS.has(next)) ? (block % 2 ? 'b' : 'a')
				: String(block % 3);
			if (was && field !== was) dissolve();
			flows = FLOWS.has(next);
			if (row !== drawn) {
				// A small move for each line, away from where its words lean.
				const k = still || light ? 0 : 1;
				cam.x.aim(-poseOf(row)[1] * 0.14 * k);
				cam.s.aim(1 + (row % 3) * 0.012 * k);
				drawn = row;
			}
			const [lean, shift] = poseOf(row);
			const by = still ? 0 : LEAN[next];
			el.style.rotate = `${lean * by}deg`;
			el.style.translate = `${shift * by + (still ? 0 : [0, -1, 1][take] * (ASIDE[next] ?? 0))}% 0`;
			// The translation takes the side the words leave free.
			side = shift > 0 ? 'left' : 'right';
			const word = scene!.show(at) || undefined;
			mark(word);
			// The camera turns a little toward the word being sung, wherever it stands.
			if (word && !still && !light) {
				const view = el.closest('.kx-stage')!.getBoundingClientRect();
				const box = word.getBoundingClientRect();
				if (box.width) {
					const off = (box.x + box.width / 2 - view.x) / view.width - 0.5;
					cam.x.aim(-shift * 0.14 - Math.max(-0.35, Math.min(0.35, off)) * 5);
				}
			}
			if (at >= 0 && at !== reacted && reacts && appearance.kineticReactions && !still && !light && !gentle(tl) && (next === 'brat' || !FIELDS.has(next))) {
				reacted = at;
				const sung = tl.words[at];
				// A line timed as a whole is one "word": each of its words is asked in turn.
				for (const text of tl.timed ? [sung.text] : sung.text.split(/\s+/)) {
					const answer = react(text, sung.start);
					if (answer) {
						reactWith(reacts, answer);
						break;
					}
				}
			}
			// Light detail draws no lamp: nothing to aim, nothing to measure.
			if (word && !still && !light) untrack(() => beam)?.aim(word, !!tl.words[Math.max(0, at)].held);
			flow?.stir(changedPart ? 3 : tl.words[Math.max(0, at)].held ? 1.4 : 0.7);
			const line = lyrics?.lines[tl.at[row]];
			const said = line?.translation?.trim();
			gloss = glossed && said && said.toLowerCase() !== line!.text.trim().toLowerCase() ? said : '';
			if (swaps) settleCamera();
		};
		/** Take up the new camera pose at once: reading a size applies the styles without a transition. */
		const settleCamera = () => {
			const room = el.parentElement!;
			void room.offsetWidth;
			room.style.transition = '';
		};
		// The voices sung over the line on stage, each a slip of its own, lighting word by word.
		const others = new Map<(typeof tl.asides)[number], HTMLElement>();
		const sing = (ms: number) => {
			if (!beside) return;
			const on = tl.asides.filter((a) => ms >= a.start && ms < a.end + 300).slice(-3);
			for (const [a, p] of others) {
				if (on.includes(a)) continue;
				others.delete(a);
				p.animate([{}, { opacity: 0, translate: '-0.6em 0' }], { duration: still ? 0 : 260, easing: 'ease-in', fill: 'forwards' })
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
			if (playback.paused || playback.now?.streamClient === 'loading') anchor = undefined;
			else if (!anchor || playback.position !== heard)
				anchor = reanchor(anchor, (heard = playback.position), now, playback.speed);
			const ms = (anchor ? clockAt(anchor, now) : playback.position) * 1000 - offset;
			lap = lapOf(ms);
			let i = indexAt(tl.words, ms);
			const coming = indexAt(tl.words, ms + EARLY);
			if (
				scene && coming === i + 1 && i >= 0 && ms >= tl.words[i].end &&
				tl.words[coming].row !== tl.words[i].row && lookFor(style, tl.words[coming].row, tl, lap) !== look
			)
				i = coming;
			// A report a hair behind the running clock is no seek: the word stays, not sung twice.
			if (i === at - 1 && tl.words[at] && tl.words[at].start - ms < 300) i = at;
			// A seek, "back" to the start, the window coming back far on: built again from there, so
			// nothing of the other place is left on it, and brought in through a short blur.
			const jumped = Math.abs(ms - lastMs) > 1500;
			lastMs = ms;
			if (jumped && scene && i !== at) {
				reacts?.replaceChildren();
				look = '';
				drawn = shownPart = reacted = -1;
				at = i;
				idle = 0;
				settling = true;
				show();
				settling = false;
				if (!still && !light)
					el.animate([{ opacity: 0, filter: 'blur(10px)' }, { opacity: 1, filter: 'blur(0)' }], {
						duration: 420,
						easing: 'cubic-bezier(.22,1,.36,1)'
					});
			} else if (i !== at || !scene) {
				at = i;
				idle = 0;
				show();
			}
			// The record again where nothing is sung for long: before the first line, in a long break and
			// once the singing is over. Its three dots fill as the next line comes near.
			const sung = tl.words[i];
			const next = tl.words[i + 1];
			const from = sung ? sung.end : 0;
			const long = !!next && next.start - from > PAUSE && ms > from + (sung ? 1800 : -1) && ms < next.start - 700;
			// A song that opens on its words goes straight to them: no record card for a moment.
			const card = (i < 0 && tl.words[0].start > 1500) || long || ms > tl.words[tl.words.length - 1].end + 5000;
			waiting = card && !!next && next.start - from > PAUSE;
			// Written on the dots themselves: on the stage it restyled every word of it, every frame.
			if (waiting) dots?.style.setProperty('--kx-wait', Math.min(1, Math.max(0, (ms - from) / (next.start - from))).toFixed(2));
			if (card !== intro) {
				// The record covers a scene that is over: built again after it, or its last line slid
				// out from behind the record as the next one came.
				if (card) look = '';
				dissolve();
				el.parentElement!.style.transition = 'none';
				intro = card;
				flushSync();
				settleCamera();
			}
			sing(ms);
			scene!.frame(dt);
			if (living) flow?.frame(still ? 0 : dt, cover, tl.chorus.has(tl.words[Math.max(0, i)].row));
			// Before the first word, in a break and after the last one the camera goes looking around.
			const room = el.parentElement!;
			const quiet = !still && !light && (i < 0 || ms > tl.words[i].end + 1800);
			roam += ((quiet ? 1 : 0) - roam) * (1 - Math.exp(-dt * (quiet ? 0.9 : 5)));
			if (!playback.paused) age += dt;
			rest += ((playback.paused ? 1 : 0) - rest) * (1 - Math.exp(-dt * 3));
			const t = age;
			// Held by hand: a little float under everything, even while the words are coming.
			const hold = still || light ? 0 : 1;
			// The shout comes in quickly; the whisper it leaves behind takes its time.
			const aim = shouting ? (soft ? 0.72 : 1) : soft ? 0.34 : 0.46;
			energy += (aim - energy) * (1 - Math.exp(-dt / (aim > energy ? 0.7 : 2.4)));
			const e = 0.35 + 0.65 * energy;
			const [floatX, roll] = handheld(t);
			// Out along the drift and back the same way, so it never jumps.
			const way = 1 - Math.abs(((t / 17) % 2) - 1);
			const leg = way < 0.5 ? 0 : 1;
			const k = way * 2 - leg;
			const [dx, grown] = DRIFT[leg].map((v, n) => v + (DRIFT[leg + 1][n] - v) * k * k * (3 - 2 * k));
			room.style.rotate = `${roll * hold * e}deg`;
			// A take that never stops: in through one line, out through the next, so it has no jump.
			// It lasts until the next line takes over, sung or not, so a held line keeps moving.
			const line = tl.words[Math.max(0, i)].row;
			const from_ = tl.rows[line][0].start;
			// Before a break long enough for the record, only until this one is done.
			const done = tl.rows[line][tl.rows[line].length - 1].end;
			const after = tl.rows[line + 1]?.[0].start ?? done;
			const to = after - done > PAUSE ? done : after;
			const gone = Math.max(0, Math.min(1, (ms - from_) / Math.max(2500, to - from_)));
			const eased = gone * gone * (3 - 2 * gone);
			// Without word times little else moves for seconds on end: the camera does more, and it
			// also travels sideways, one way on a line and back on the next.
			const lined = tl.timed ? 0 : 1;
			const push = (0.025 * (1 + lined) * (line % 2 ? eased : 1 - eased) + 0.014 * lined) * hold * e;
			const slide = (line % 2 ? 1.2 : -1.2) * (gone - 0.5) * lined * e;
			room.style.translate = `${cam.x.step(dt) + (floatX * e + dx * e + slide) * hold + Math.sin(t * 0.42) * 1.5 * roam}% 0`;
			// Read to the end (the last word mostly sung), the camera goes in on the line, and pulls back
			// as the next one starts. Pages and columns go in less: there is already plenty on them.
			const on = tl.words[Math.max(0, i)];
			const read = i >= 0 && on.n === tl.rows[on.row].length - 1 && ms >= on.start + (on.end - on.start) * (tl.timed ? 0.5 : 0.8);
			if (read && hold && !card) {
				// Measured once, as the line is finished, before the camera has moved.
				if (closed !== on.row) {
					closed = on.row;
					punch.aim(Math.min((ZOOM[look] ?? 0.14) * 0.6, spare()));
				}
			} else {
				closed = -1;
				punch.aim(0);
			}
			room.style.scale = String(cam.s.step(dt) + push + punch.step(dt) + ((grown - 1) * e - rest * 0.025) * hold + 0.03 * roam);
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
			shownPart = -1;
			if (scene) {
				settling = true;
				show();
				settling = false;
				// Everything is set where it would have landed: a change of size is not a new entrance.
				for (const a of el.getAnimations({ subtree: true }))
					if (a.effect?.getComputedTiming().iterations !== Infinity) a.finish();
			}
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
			'800 40px "Kx Grot"',
			'900 40px "Kx Lebar"',
			'400 40px "Kx Display"',
			'400 40px "Kx Book"',
			'italic 500 40px "Kx Book"',
			'400 40px "Kx Hand"',
			'400 40px "Kx Note"',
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
			// A song that changes takes its words with it gently.
			// A change of song has already laid the whole picture over the stage.
			const covered = el.closest('.kx-stage')?.parentElement?.querySelector('.kx-leaving');
			if (!still && !covered && el.isConnected && el.childElementCount) {
				const out = copy(el);
				el.before(out);
				out.animate([{}, { opacity: 0, transform: 'scale(.84)', filter: 'blur(5px)' }], { duration: 320, easing: 'ease-in', fill: 'forwards' })
					.finished.then(() => out.remove(), () => out.remove());
			}
			el.replaceChildren();
			beside?.replaceChildren();
			reacts?.replaceChildren();
		};
	});

	// A pause, a seek while paused and the window coming back all need the loop again.
	$effect(() => {
		void view.visible;
		if (playback.paused) void playback.position;
		untrack(() => wake());
	});

	// The translation at the foot does not just appear: it is carried in from the side with a
	// shutter smear that resolves as it lands, like every other line on the stage.
	const glossIn = (_: Element, { calm }: { calm: boolean }) => ({
		duration: calm ? 0 : 340,
		easing: (t: number) => 1 - Math.pow(1 - t, 3),
		css: (t: number) => `opacity:${t};translate:${(1 - t) * -3}em 0;filter:blur(${(1 - t) * 0.12}em)`
	});
</script>

<div
	class="kx-stage"
	in:fade|global={{ duration: calm ? 0 : 450 }}
	data-kinetic
	data-mode={appearance.kineticMode}
	data-foot={gloss ? '' : undefined}
	data-auto={appearance.kineticStyle === 'auto' ? '' : undefined}
	data-field={under ? undefined : intro ? 'a' : field || undefined}
	data-follow={under ? '' : undefined}
	data-intro={intro ? '' : undefined}
	data-full={full ? '' : undefined}
	data-glass={glass || under ? '' : undefined}
	data-scene={glass ? '' : undefined}
	data-fill={follow && !under ? '' : undefined}
	data-live={living ? '' : undefined}
	data-side={side}
	data-grade={grade}
	style:--kx-h={hue}
	style:--kx-wide={appearance.kineticWide / 100}
	style:--kx-desk={`url('${desk}')`}
	style:--kx-wash={room.wash ? `url("${room.wash}")` : 'none'}
	style:--kx-cover={playback.now?.thumbnail ? `url("${thumb(playback.now.thumbnail, 1200)}")` : 'none'}
	data-still={calm || playback.paused ? '' : undefined}
	data-paused={playback.paused ? '' : undefined}
	data-calm={calm ? '' : undefined}
	data-flat={appearance.kineticWide ? undefined : ''}
	style:--kx-top={top}
	style:--kx-bottom={bottom}
	style:--kx-right={right}
	style:--kx-lyric={appearance.lyricFont || null}
	style:--kx-weight={appearance.lyricFont ? 700 : null}
>
	<canvas bind:this={pool} class="kx-live" hidden={!living} aria-hidden="true"></canvas>
	<div bind:this={veil} class="kx-veil" aria-hidden="true"></div>
	<div class="kx-shade" aria-hidden="true"></div>
	<div class="kx-room">
	<!-- The words are drawn for the eye; the lyrics tab is where they are read. -->
	<div bind:this={host} class="kx" data-rain aria-hidden="true"></div>
	<div bind:this={beside} class="kx-asides" aria-hidden="true"></div>
	{#if intro && playback.now && ready === playback.now.videoId}
		{#key playback.now.videoId}
				<!-- The record rolls in; while it waits, a ring round it fills until the next line. -->
				<div class="kx-title">
					<div class="kx-deck" in:roll|global={{ way: from, ms: 1100 }} out:roll|global={{ way: -from, ms: 560 }}>
						<div class="kx-disc">
							<div class="kx-spin">
								{#if art}<img src={art} alt="" />{/if}
							</div>
						</div>
						{#if waiting}
							<svg bind:this={dots} class="kx-orbit" viewBox="0 0 100 100" aria-hidden="true" transition:fade={{ duration: calm ? 0 : 400 }}>
								<circle cx="50" cy="50" r="48" pathLength="1" />
								<circle class="kx-fill" cx="50" cy="50" r="48" pathLength="1" />
							</svg>
						{/if}
					</div>
					<div class="kx-credit" in:fade|global={{ duration: calm ? 0 : 500, delay: calm ? 0 : 450 }} out:fade|global={{ duration: calm ? 0 : 200 }}>
						<p class="kx-name">{playback.now.title}</p>
						<p>{playback.now.artists}</p>
					</div>
				</div>
			{/key}
	{/if}
	</div>
	<!-- Outside the camera: a zoom on the words never pushes these off the screen. -->
	{#if gloss && !intro}
		<div class="kx-foot">
			{#key gloss}
				<p class="kx-gloss" in:glossIn={{ calm }} out:fade={{ duration: calm ? 0 : 160 }}>{gloss}</p>
			{/key}
		</div>
	{/if}
	<div bind:this={reacts} class="kx-reacts" aria-hidden="true"></div>
	<div bind:this={rig} class="kx-light" aria-hidden="true"><i class="kx-spot"></i><i class="kx-shafts"></i><i class="kx-glare"></i><i class="kx-vignette"></i></div>
</div>
