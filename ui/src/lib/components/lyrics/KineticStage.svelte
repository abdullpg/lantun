<script lang="ts">
	// Theater mode's kinetic lyrics: the song's words drawn by one of the styles in `lyrics/kinetic`.
	// The styles build and move their own nodes; this is the clock, the choice of style and the look.
	// It follows the app's own settings: lyric font, romanization, translation, motion, frame rate.
	import { untrack } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { fade } from 'svelte/transition';
	import { cubicOut } from 'svelte/easing';
	import { getSettings, type Lyrics } from '$lib/api';
	import { playback } from '$lib/player/player.svelte';
	import { view } from '$lib/system/video.svelte';
	import { frameAfter } from '$lib/motion/pace';
	import { clockAt, reanchor, type Anchor } from '$lib/lyrics/lyricmotion';
	import { appearance } from '$lib/theme/theme.svelte';
	import { hueOf, indexAt, lookFor, poseOf, sectionsOf, Spring, timeline, STYLES } from '$lib/lyrics/kinetic/core';
	import { feelOf, gradeOf, moodOfLines, turnFor, TURNS, type Turn } from '$lib/lyrics/kinetic/feel';
	import { pour } from '$lib/lyrics/kinetic/live';
	import { lamp } from '$lib/lyrics/kinetic/light';
	import { artRoom } from '$lib/theme/artroom.svelte';
	import { thumb } from '$lib/library/thumb';
	import { prefs } from './LyricsView.svelte';
	import { SCENES, type Scene } from '$lib/lyrics/kinetic/styles';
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
	const ZOOM: Partial<Record<string, number>> = { editorial: 0.07, paragraf: 0.07, halaman: 0.03, tulisan: 0.03, layar: 0.07, kolase: 0.04, strip: 0.08, retro: 0.04, sinema: 0.05, cd: 0.04, brat: 0.05, senja: 0.08 };
	/** The longest a look takes to leave before the next one starts. */
	const LEAVE = 130;
	/** The longest a look takes to arrive: nothing to read for longer than this looks like a fault. */
	const ARRIVE = 340;
	/** How far a style leans with its line: single words all the way, columns and sheets a little. */
	/** How far a look with room to spare moves aside, in % of the stage, take by take. */
	const ASIDE: Partial<Record<string, number>> = { pop: 5, roda: 10, putar: 8, senja: 6, tulisan: 6 };
	const LEAN: Record<string, number> = { roda: 1, layar: 0, sorot: 0, bunga: 0, strip: 0, cd: 0, tipo: 0, bentuk: 0, sinema: 0, retro: 0, gelombang: 0, lensa: 0, ketik: 0, senja: 0.3, putar: 0.5, kolase: 0.3, pop: 1, editorial: 0.4, paragraf: 0.35, halaman: 0.3, tulisan: 0.3, brat: 0 };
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
	/** The record on the opening card waits for its cover, so it never arrives blank. */
	const art = $derived(thumb(playback.now?.thumbnail, 600) ?? '');
	let ready = $state('');
	$effect(() => {
		const url = art;
		const img = new Image();
		const done = () => {
			ready = url;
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
	/** From `from` times its size to its place, or from its place to there on the way out. */
	const grow = (_: Element, { from, ms }: { from: number; ms: number }) => ({
		duration: calm ? 0 : ms,
		easing: cubicOut,
		css: (t: number) => `opacity: ${t}; transform: scale(${from + (1 - from) * t})`
	});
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
		old.animate([{ opacity: 1, scale: 1, filter: 'blur(0)' }, { opacity: 0, scale: 1.08, filter: 'blur(12px)' }], {
			duration: fadeMs,
			easing: 'cubic-bezier(.45,0,.4,1)',
			fill: 'forwards'
		}).finished.then(() => old.remove(), () => old.remove());
	}
	/** The line's translation, under the words, when the lyrics panel shows translations. */
	let gloss = $state('');
	/** A silence this long puts the record up. */
	const PAUSE = 6000;
	/** The record is up because the next line is a while off. */
	let waiting = $state(false);
	let wake = () => {};
	/** A copy of the picture to leave behind. A canvas is cloned blank, so it is painted over. */
	const copy = (el: HTMLElement) => {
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
		const cam = { x: new Spring(0, 34, 11), s: new Spring(1, 26, 10) };
		/** The push in once a line is all read. Stiff and a touch short of damped, so it lands hard. */
		const punch = new Spring(0, 90, 14);
		const react = reactor(document.documentElement.lang.startsWith('id') ? 'id' : 'en');
		let reacted = -1;
		let closed = -1;
		/** How far the camera may close before a lit word touches the edge of the screen. */
		const spare = () => {
			const view = host!.closest('.kx-stage')!.getBoundingClientRect();
			const [cx, cy] = [view.left + view.width / 2, view.top + view.height / 2];
			let most = 1;
			for (const word of host!.querySelectorAll('.kx-hit, [data-singing]')) {
				const b = word.getBoundingClientRect();
				if (!b.width) continue;
				const wide = Math.max(cx - b.left, b.right - cx) / (view.width / 2);
				const tall = Math.max(cy - b.top, b.bottom - cy) / (view.height / 2);
				most = Math.min(most, 0.96 / Math.max(wide, tall, 0.01) - 1);
			}
			return Math.max(0, most);
		};
		let anchor: Anchor | undefined;
		let heard = NaN;
		let cancel: (() => void) | null = null;
		let last = 0;
		let idle = 0;
		/** What a section is about, read from its own lines once. */
		const moods = new Map<number, ReturnType<typeof moodOfLines>>();
		const moodAt = (part: number) => {
			let mood = moods.get(part);
			if (mood === undefined) moods.set(part, (mood = moodOfLines(tl.rows.filter((_, r) => sectionsOf(tl)[r] === part))));
			return mood;
		};
		const seed = [...(playback.now?.videoId ?? '')].reduce((a, c) => a + c.charCodeAt(0), 0);
		/** The way one look gives way to another, read from what is coming. */
		const turnInto = (row: number, part: number): Turn => {
			const rows = tl.rows.filter((_, r) => sectionsOf(tl)[r] === part);
			const secs = rows.reduce((n, r) => n + (r[r.length - 1].end - r[0].start) / 1000, 0);
			const before = tl.rows[row - 1];
			return turnFor({
				gap: before ? tl.rows[row][0].start - before[before.length - 1].end : 0,
				chorus: tl.chorus.has(row) && !tl.chorus.has(row - 1),
				mood: moodAt(part),
				speed: tl.timed && secs ? rows.flat().length / secs : 0,
				section: part
			});
		};

		const show = () => {
			const row = tl.words[Math.max(0, at)].row;
			const next = lookFor(style, row, tl);
			const part = sectionsOf(tl)[row];
			const changedPart = part !== shownPart;
			// Each section is another take of the look (`../../lyrics/kinetic/css/takes.css`), set before
			// the words are measured.
			const take = part % 3;
			const root = el.closest<HTMLElement>('.kx-stage');
			if (root) {
				root.dataset.take = String(take);
				// The pattern of light thrown over it: never the same two sections running.
				root.dataset.gobo = String((part + STYLES.indexOf(next)) % 4);
			}
			shownPart = part;
			// Only another look is built afresh: the same one carries on where it was, so a chat keeps
			// its messages and a page its writing.
			if (next !== look) {
				const turn = !!look && !still && !light ? TURNS[turnInto(row, part)] : undefined;
				// The old picture leaves as the new one arrives: a copy of it, on its way out.
				if (turn && !settling) {
					const out = copy(el);
					out.querySelector('[data-singing]')?.removeAttribute('data-singing');
					el.before(out);
					out.animate(turn.out, { duration: Math.min(turn.outMs, LEAVE), easing: 'cubic-bezier(.5,0,.9,.4)', fill: 'forwards' })
						.finished.then(() => out.remove(), () => out.remove());
				}
				look = next;
				el.replaceChildren();
				el.dataset.look = next;
				scene = SCENES[next]({ host: el, tl, light, calm: still, title: playback.now?.title ?? 'Lantun', artist: playback.now?.artists ?? '' });
				if (turn && !settling) {
					el.animate(turn.in, { duration: Math.min(turn.inMs, ARRIVE), delay: LEAVE - 30, fill: 'backwards', easing: turn.ease });
					// Some arrivals begin fully visible, so the new look is held out of sight meanwhile.
					el.animate([{ opacity: 0 }, { opacity: 0 }], { duration: LEAVE - 30 });
				}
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
				: next === 'roda' || next === 'layar' || next === 'sorot' || next === 'bunga' || glass || (appearance.kineticLive && FLOWS.has(next)) ? (block % 2 ? 'b' : 'a')
				: String(block % 3);
			if (was && field !== was) dissolve();
			flows = FLOWS.has(next);
			if (row !== drawn) {
				// A small move for each line, away from where its words lean.
				const k = still || light ? 0 : 1;
				cam.x.aim(-poseOf(row)[1] * 0.14 * k);
				cam.s.aim(1 + (row % 3) * 0.022 * k);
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
			if (at >= 0 && at !== reacted && reacts && appearance.kineticReactions && !still && !light) {
				reacted = at;
				const sung = tl.words[at];
				// A line timed as a whole is one "word": each of its words is asked in turn.
				for (const text of tl.timed ? [sung.text] : sung.text.split(/\s+/)) {
					const answer = react(text, sung.start, sung.n === tl.rows[sung.row].length - 1);
					if (answer) {
						reactWith(reacts, answer);
						break;
					}
				}
			}
			if (word && !still) untrack(() => beam)?.aim(word, !!tl.words[Math.max(0, at)].held);
			if (changedPart && !settling && !still && !light) untrack(() => beam)?.burst(0.8);
			flow?.stir(changedPart ? 3 : tl.words[Math.max(0, at)].held ? 1.4 : 0.7);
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
			if (playback.paused || playback.now?.streamClient === 'loading') anchor = undefined;
			else if (!anchor || playback.position !== heard)
				anchor = reanchor(anchor, (heard = playback.position), now, playback.speed);
			const ms = (anchor ? clockAt(anchor, now) : playback.position) * 1000 - offset;
			let i = indexAt(tl.words, ms);
			// A report a hair behind the running clock is no seek: the word stays, not sung twice.
			if (i === at - 1 && tl.words[at] && tl.words[at].start - ms < 300) i = at;
			if (i !== at || !scene) {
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
			if (waiting) veil?.parentElement?.style.setProperty('--kx-wait', String(Math.min(1, Math.max(0, (ms - from) / (next.start - from)))));
			if (card !== intro) {
				dissolve();
				intro = card;
			}
			sing(ms);
			scene!.frame(dt);
			if (living) flow?.frame(still ? 0 : dt, cover, tl.chorus.has(tl.words[Math.max(0, i)].row));
			// Before the first word, in a break and after the last one the camera goes looking around.
			const room = el.parentElement!;
			const quiet = !still && !light && (i < 0 || ms > tl.words[i].end + 1800);
			roam += ((quiet ? 1 : 0) - roam) * (1 - Math.exp(-dt * (quiet ? 0.9 : 5)));
			const t = now / 1000;
			// Held by hand: a little float under everything, even while the words are coming.
			const hold = still || light ? 0 : 1;
			const floatX = (Math.sin(t * 0.73) * 0.32 + Math.sin(t * 1.31) * 0.14) * hold;
			room.style.translate = `${cam.x.step(dt) + floatX + Math.sin(t * 0.42) * 3.2 * roam}% 0`;
			// A take that never stops: in through one line, out through the next, so it has no jump.
			const line = tl.words[Math.max(0, i)].row;
			const [from_, to] = [tl.rows[line][0].start, tl.rows[line][tl.rows[line].length - 1].end];
			const gone = Math.max(0, Math.min(1, (ms - from_) / Math.max(2500, to - from_)));
			const eased = gone * gone * (3 - 2 * gone);
			const push = 0.045 * (line % 2 ? eased : 1 - eased) * hold;
			// Read to the end (the last word mostly sung), the camera goes in on the line, and pulls back
			// as the next one starts. Pages and columns go in less: there is already plenty on them.
			const on = tl.words[Math.max(0, i)];
			const read = i >= 0 && on.n === tl.rows[on.row].length - 1 && ms >= on.start + (on.end - on.start) * (tl.timed ? 0.5 : 0.8);
			if (read && hold && !card) {
				// Measured once, as the line is finished, before the camera has moved.
				if (closed !== on.row) {
					closed = on.row;
					punch.aim(Math.min(ZOOM[look] ?? 0.14, spare()));
				}
			} else {
				closed = -1;
				punch.aim(0);
			}
			room.style.scale = String(cam.s.step(dt) + push + punch.step(dt) + (0.09 + 0.05 * Math.sin(t * 0.26)) * roam);
			room.style.rotate = `${Math.sin(t * 0.47) * 0.28 * hold + Math.sin(t * 0.19) * 1.4 * roam}deg`;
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
</script>

<div
	class="kx-stage"
	in:fade|global={{ duration: calm ? 0 : 450 }}
	data-kinetic
	data-mode={appearance.kineticMode}
	data-foot={gloss ? '' : undefined}
	data-auto={appearance.kineticStyle === 'auto' ? '' : undefined}
	data-field={follow ? undefined : intro ? 'a' : field || undefined}
	data-follow={follow ? '' : undefined}
	data-intro={intro ? '' : undefined}
	data-full={full ? '' : undefined}
	data-glass={glass || follow ? '' : undefined}
	data-live={living ? '' : undefined}
	data-side={side}
	data-grade={grade}
	style:--kx-h={hue}
	style:--kx-wide={appearance.kineticWide / 100}
	style:--kx-desk={`url('${desk}')`}
	style:--kx-wash={room.wash ? `url("${room.wash}")` : 'none'}
	style:--kx-cover={playback.now?.thumbnail ? `url("${thumb(playback.now.thumbnail, 1200)}")` : 'none'}
	data-still={calm || playback.paused ? '' : undefined}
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
	{#if intro && playback.now && ready === art}
		{#key playback.now.videoId}
			<!-- The record drops in from small; when the words start the camera goes through it. -->
			<div class="kx-title" in:grow={{ from: 0.3, ms: 900 }} out:grow={{ from: 2.1, ms: 520 }}>
				<div class="kx-disc">
					<div class="kx-spin">
						{#if art}<img src={art} alt="" />{/if}
					</div>
				</div>
				<p class="kx-name truncate">{playback.now.title}</p>
				<p class="truncate">{playback.now.artists}</p>
			{#if waiting}
				<p class="kx-wait" aria-hidden="true"><i style:--n={0}></i><i style:--n={1}></i><i style:--n={2}></i></p>
			{/if}
			</div>
		{/key}
	{/if}
	</div>
	<!-- Outside the camera: a zoom on the words never pushes these off the screen. -->
	{#if gloss && !intro}
		<div class="kx-foot">
			{#key gloss}
				<p class="kx-gloss" in:fade={{ duration: calm ? 0 : 250 }}>{gloss}</p>
			{/key}
		</div>
	{/if}
	<div bind:this={reacts} class="kx-reacts" aria-hidden="true"></div>
	<div bind:this={rig} class="kx-light" aria-hidden="true"><i class="kx-spot"></i><i class="kx-shafts"></i><i class="kx-glare"></i></div>
</div>
