<script lang="ts">
	// Theater mode's kinetic lyrics: the song's words drawn by one of the styles in `lyrics/kinetic`.
	import { flushSync, untrack } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { fade } from 'svelte/transition';
	import { cubicOut } from 'svelte/easing';
	import { getSettings, type LyricLine, type Lyrics } from '$lib/api';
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
	import { subscribeSpectrum, tapSpectrum } from '$lib/audio/spectrum.svelte';
	import { meanBetween } from '$lib/audio/viz';
	import { prefs } from './LyricsView.svelte';
	import { SCENES, type Scene } from '$lib/lyrics/kinetic/styles';
	import { repaint } from '$lib/lyrics/webgl/hall';
	import { repaintSky } from '$lib/lyrics/webgl/sky';
	import { repaintWheel } from '$lib/lyrics/kinetic/styles/dusk';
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

	let {
		lyrics,
		videoId,
		active = true,
		top,
		bottom,
		right,
		full
	}: {
		lyrics: Lyrics | null;
		videoId?: string;
		active?: boolean;
		top: string;
		bottom: string;
		right: string;
		full: boolean;
	} = $props();

	const currentId = $derived(videoId ?? playback.now?.videoId ?? '');
	const reduced = new MediaQuery('prefers-reduced-motion: reduce');
	const room = artRoom();
	const hue = $derived(
		hueOf(appearance.kineticColor || room.accent || '') ??
			[...currentId].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7)
	);
	const glass = false;

	const ZOOM: Partial<Record<string, number>> = {
		editorial: 0.07,
		paragraf: 0.07,
		halaman: 0.03,
		tulisan: 0.03,
		layar: 0.07,
		kolase: 0.04,
		strip: 0.08,
		retro: 0.04,
		sinema: 0.02,
		cd: 0.04,
		brat: 0.05,
		stiker: 0.05,
		senja: 0.02,
		blok: 0.04,
		cetak: 0.03,
		balon: 0.04,
		denyut: 0.03
	};
	const PAN: KeyframeAnimationOptions = { duration: 500, easing: 'cubic-bezier(.65,0,.25,1)' };
	const EARLY = 240;
	const ASIDE: Partial<Record<string, number>> = { pop: 5, roda: 10, putar: 8, tulisan: 6 };
	const LEAN: Record<string, number> = {
		roda: 0.5,
		layar: 0,
		sorot: 0,
		bunga: 0,
		strip: 0,
		cd: 0,
		tipo: 0,
		bentuk: 0,
		sinema: 0,
		retro: 0,
		gelombang: 0,
		lensa: 0,
		ketik: 0,
		senja: 0,
		putar: 0.4,
		kolase: 0.3,
		pop: 0.35,
		editorial: 0.4,
		paragraf: 0.35,
		halaman: 0.3,
		tulisan: 0.3,
		brat: 0,
		stiker: 0,
		blok: 0,
		cetak: 0,
		balon: 0,
		angkasa: 0,
		denyut: 0,
		gugus: 0,
		lorong: 0
	};
	const FIELDS = new Set(['brat', 'blok', 'cetak', 'balon', 'angkasa', 'denyut', 'lorong', 'senja', 'sinema', 'gelombang', 'gugus']);
	const NO_SPOT = new Set(['angkasa', 'lorong', 'sinema', 'gelombang', 'gugus', 'senja', 'ketik']);
	let host: HTMLElement | undefined = $state();
	let veil: HTMLElement | undefined = $state();
	let beside: HTMLElement | undefined = $state();
	let reacts: HTMLElement | undefined = $state();
	let field = $state('');
	const DESKS = ['/kertas/putih.webp', '/bahan/kayu.webp', '/kertas/manila.webp', '/bahan/gabus.webp', '/kertas/putih.webp', '/bahan/bata.webp'];
	let desk = $state(DESKS[0]);
	let grade = $state(0);
	let side = $state('left');
	let intro = $state(true);
	let pageVisible = $state(typeof document === 'undefined' || document.visibilityState === 'visible');

	const sung = $derived(
		lyrics?.synced && !lyrics.instrumental
			? prefs.romanized
				? lyrics.lines.map((l) => (l.romanized?.trim() ? { ...l, text: l.romanized, words: l.romanized_words } : l))
				: lyrics.lines
			: null
	);

	const songSig = (lines: LyricLine[] | null, id: string) => {
		if (!lines?.length) return '';
		let h = 2166136261;
		const mix = (n: number) => (h = Math.imul(h ^ n, 16777619));
		for (let i = 0; i < id.length; i++) mix(id.charCodeAt(i));
		mix(lines.length);
		for (let i = 0; i < lines.length; i++) {
			const l = lines[i];
			mix(l.time_ms ?? -1);
			mix(l.end_time_ms ?? -1);
			mix(l.words?.length ?? 0);
			mix(l.text.length);
			if (l.text.length) mix(l.text.charCodeAt(0) ^ (l.text.charCodeAt(l.text.length - 1) << 8));
			if (l.agent) mix(l.agent.charCodeAt(l.agent.length - 1));
		}
		return `${id}:${lines.length}:${h >>> 0}`;
	};
	let lastSig = '';
	let cachedSong: ReturnType<typeof timeline> | null = null;
	const song = $derived.by(() => {
		const sig = songSig(sung, currentId);
		if (!sig) {
			lastSig = '';
			cachedSong = null;
			return null;
		}
		if (sig !== lastSig) {
			lastSig = sig;
			cachedSong = timeline(sung!);
		}
		return cachedSong;
	});

	const late = $derived(lyrics?.offset_ms ?? 0);
	let offsetMs = 0;
	const calm = $derived(reduced.current || appearance.motion !== 'full');
	const art = $derived(thumb(playback.now?.thumbnail, 1000) ?? '');
	let ready = $state('');
	let cover: HTMLImageElement | undefined;
	$effect(() => {
		const url = art;
		const id = currentId;
		let alive = true;
		cover = undefined;
		if (!url) {
			ready = id;
			flow?.frame(0, undefined, false, 0);
			return;
		}
		const img = new Image();
		img.crossOrigin = 'anonymous';
		const done = () => {
			if (!alive) return;
			ready = id;
			cover = img.naturalWidth ? img : undefined;
			flow?.frame(0, cover, false, 0);
		};
		img.src = url;
		img.decode().then(done, done);
		return () => {
			alive = false;
		};
	});

	const FLOWS = new Set(['roda', 'layar', 'sorot', 'putar', 'pop', 'editorial', 'paragraf']);
	let pool: HTMLCanvasElement | undefined = $state();
	let flows = $state(true);
	const living = $derived(appearance.kineticLive && appearance.kineticMode !== 'light' && (intro || flows));
	const flow = $derived(pool && pour(pool));
	let rig: HTMLElement | undefined = $state();
	const beam = $derived(rig && lamp(rig));

	// Mode `max` berlangganan aktif spektrum agar bloom bereaksi ke musik meski TheaterBackdrop nonaktif;
	// mode `std` tetap pasif (`tapSpectrum`) tanpa beban filter ekstra.
	let audioPulse = 0;
	$effect(() => {
		if (calm || appearance.kineticMode === 'light' || !active || !view.visible || !pageVisible || playback.paused) {
			audioPulse = 0;
			return;
		}
		const onSpectrum = (db: number[]) => {
			const low = meanBetween(db, 50, 220);
			const norm = Math.min(1, Math.max(0, (low + 46) / 34));
			audioPulse += (norm - audioPulse) * (norm > audioPulse ? 0.35 : 0.12);
		};
		return appearance.kineticMode === 'max' ? subscribeSpectrum(onSpectrum) : tapSpectrum(onSpectrum);
	});

	const roll = (_: Element, { way, ms }: { way: number; ms: number }) => ({
		duration: calm ? 0 : ms,
		easing: cubicOut,
		css: (t: number) => `transform: translateX(${(1 - t) * way * 80}cqw) rotate(${(1 - t) * way * 420}deg)`
	});
	const from = $derived((currentId.charCodeAt(0) || 0) % 2 ? 1 : -1);
	function dissolve() {
		if (!veil || calm || appearance.kineticMode === 'light') return;
		const fromStyle = getComputedStyle(veil.parentElement!);
		veil.style.background = fromStyle.background;
		veil.style.backgroundBlendMode = fromStyle.backgroundBlendMode;
		veil.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 600, easing: 'cubic-bezier(.4,0,.2,1)' });
	}
	let fadeMs = 700;
	getSettings().then(
		(s) => s.crossfade === 'true' && (fadeMs = Math.min(2600, Math.max(700, (Number(s.crossfade_secs) || 5) * 450))),
		() => {}
	);
	let shownSong = '';
	$effect.pre(() => {
		const id = currentId;
		untrack(() => {
			const stage = host?.closest<HTMLElement>('.kx-stage');
			if (shownSong && id && id !== shownSong) {
				intro = true;
				gloss = '';
				if (stage && !calm && appearance.kineticMode !== 'light' && active) handOver(stage);
			}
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
		old.querySelectorAll('.kx, .kx-asides, .kx-foot').forEach((n) => n.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 250, fill: 'forwards' }));
		old.animate([{ opacity: 1, scale: 1, filter: 'blur(0)' }, { opacity: 0, scale: 1.08, filter: 'blur(10px)' }], {
			duration: fadeMs,
			easing: 'cubic-bezier(.45,0,.4,1)',
			fill: 'forwards'
		}).finished.then(() => old.remove(), () => old.remove());
	}

	let gloss = $state('');
	const PAUSE = 10000;
	let staged = $state('');
	const under = false;

	$effect(() => {
		const roomEl = veil?.parentElement?.parentElement;
		if (!roomEl || !active || under || glass) return;
		const timer = setTimeout(() => roomEl.setAttribute('data-kx-covers', ''), 700);
		return () => {
			clearTimeout(timer);
			roomEl.removeAttribute('data-kx-covers');
		};
	});

	const laps = new Map<string, { n: number; far: boolean }>();
	const lapOf = (ms: number) => {
		const id = currentId;
		if (laps.size > 32 && !laps.has(id)) laps.clear();
		const lap = laps.get(id) ?? { n: 0, far: false };
		laps.set(id, lap);
		if (ms > 30000) lap.far = true;
		else if (lap.far && ms < 8000) [lap.n, lap.far] = [lap.n + 1, false];
		return lap.n;
	};
	let waiting = $state(false);
	let dots: SVGElement | undefined = $state();
	let wake = () => {};
	let resyncVisual = () => {};
	const DRIFT = [[-0.8, 1.01], [0.6, 1.025], [0.9, 1.012]];

	const repaintAllWebgl = () => {
		repaint();
		repaintSky();
		repaintWheel();
	};

	const copy = (el: HTMLElement) => {
		repaintAllWebgl();
		const out = el.cloneNode(true) as HTMLElement;
		out.removeAttribute('data-rain');
		const drawn = el.querySelectorAll('canvas');
		out.querySelectorAll('canvas').forEach((c, k) => {
			const src = drawn[k];
			if (!src || !src.width || !src.height) return;
			c.width = src.width;
			c.height = src.height;
			try {
				c.getContext('2d')?.drawImage(src, 0, 0);
			} catch {
				// Tainted atau context hilang: biarkan kosong dengan aman.
			}
		});
		return out;
	};

	$effect(() => {
		offsetMs = late;
		untrack(() => wake());
	});

	$effect(() => {
		const el = host;
		const tl = song;
		const songId = currentId;
		if (!el || !tl?.words.length) {
			intro = true;
			gloss = '';
			return;
		}
		const style = appearance.kineticStyle;
		const light = appearance.kineticMode === 'light';
		const still = calm;
		const glossed = prefs.translated;
		void appearance.lyricFont;
		const gap = light ? 1000 / 30 : appearance.smoothFrames ? 0 : 1000 / 60;
		let sungEl: HTMLElement | undefined;
		let lastBloomWritten = -1;
		const mark = (word: HTMLElement | undefined) => {
			if (word === sungEl) return;
			sungEl?.removeAttribute('data-singing');
			sungEl?.style.removeProperty('--kx-bloom');
			sungEl = word;
			if (!sungEl) return;
			const w = tl.words[Math.max(0, at)];
			sungEl.dataset.feel = feelOf(w.text);
			sungEl.style.setProperty('--kx-lasts', `${Math.max(240, Math.min(900, w.end - w.start))}ms`);
			sungEl.setAttribute('data-singing', '');
			if (lastBloomWritten >= 0) sungEl.style.setProperty('--kx-bloom', lastBloomWritten.toFixed(2));
		};
		gloss = '';
		let scene: Scene | undefined;
		let look = '';
		let at = -2;
		let drawn = -1;
		let shownPart = -1;
		let settling = false;
		let roam = 0;
		const cam = { x: new Spring(0, 14, 7.5), s: new Spring(1, 26, 11) };
		const punch = new Spring(0, 90, 19);
		const react = reactor(document.documentElement.lang.startsWith('id') ? 'id' : 'en');
		let lap = 0;
		let reacted = -1;
		let closed = -1;
		const spare = () => {
			const stageBox = el.closest('.kx-stage')?.getBoundingClientRect();
			if (!stageBox || !stageBox.width || !stageBox.height) return 0;
			const [cx, cy] = [stageBox.left + stageBox.width / 2, stageBox.top + stageBox.height / 2];
			let most = 1;
			for (const word of el.querySelectorAll('.kx-hit, [data-singing], .kx-still, .kx-cd, .kx-set-kaset, .kx-phone')) {
				const b = word.getBoundingClientRect();
				if (!b.width) continue;
				const wide = Math.max(cx - b.left, b.right - cx) / (stageBox.width / 2);
				const tall = Math.max(cy - b.top, b.bottom - cy) / (stageBox.height / 2);
				most = Math.min(most, 0.92 / Math.max(wide, tall, 0.01) - 1);
			}
			return Math.max(0, most);
		};
		let anchor: Anchor | undefined;
		let heard = NaN;
		let cancel: (() => void) | null = null;
		let last = 0;
		let idle = 0;
		let age = 0;
		let rest = 0;
		const soft = gentle(tl);
		let energy = 0.45;
		let bloom = 0;
		let shouting = false;
		let lastMs = NaN;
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
			const isChorus = !light && shouting;
			const changedPart = part !== shownPart;
			const take = part % 3;
			const root = el.closest<HTMLElement>('.kx-stage');
			const mood = moodAt(part);
			const swaps = next !== look;
			if (swaps && el.parentElement) {
				el.parentElement.style.transition = 'none';
				punch.set(0);
				closed = -1;
			}
			const dress = (key: string, value: string) => {
				if (root && root.dataset[key] !== value) root.dataset[key] = value;
			};
			dress('take', String(take));
			dress('gobo', String((part + STYLES.indexOf(next)) % 4));
			dress('look', next);
			dress('tone', mood || 'cover');
			dress('angle', shouting ? 'low' : mood === 'sedih' || mood === 'pergi' || mood === 'malam' || take === 2 ? 'high' : 'eye');
			root?.toggleAttribute('data-chorus', isChorus);
			shownPart = part;
			if (next !== staged) {
				staged = next;
				flushSync();
			}
			if (next !== look) {
				const turn = !!look && !still && !light && !settling;
				const way = part % 3;
				const far = FIELDS.has(next) || FIELDS.has(look) ? 140 : 100;
				if (turn && el.parentElement) {
					for (const old of el.parentElement.querySelectorAll('.kx')) if (old !== el) old.remove();
					const out = copy(el);
					out.querySelector('[data-singing]')?.removeAttribute('data-singing');
					el.before(out);
					const to = way === 2 ? { transform: 'scale(1.35)', opacity: 0, filter: 'blur(0.12em)' } : { transform: `translateX(${way ? far : -far}cqw)`, filter: 'blur(0.12em)' };
					out.animate([{ transform: 'none', filter: 'blur(0)' }, to], way === 2 ? { ...PAN, duration: 260 } : PAN).finished.then(() => out.remove(), () => out.remove());
				}
				scene?.destroy?.();
				look = next;
				el.replaceChildren();
				el.dataset.look = next;
				el.toggleAttribute('data-sheet', false);
				scene = SCENES[next]({ host: el, tl, light, calm: still, title: playback.now?.title ?? 'Lantun', artist: playback.now?.artists ?? '', art, lap });
				if (turn)
					el.animate(
						[way === 2 ? { transform: 'scale(0.76)', opacity: 0, filter: 'blur(0.1em)' } : { transform: `translateX(${way ? -far : far}cqw)`, filter: 'blur(0.1em)' }, { transform: 'none', filter: 'blur(0)' }],
						way === 2 ? { ...PAN, delay: 160, fill: 'backwards' } : PAN
					);
			}
			el.toggleAttribute('data-chorus', isChorus);
			const block = sectionsOf(tl)[row];
			desk = DESKS[block % DESKS.length];
			grade = gradeOf[moodAt(block)] ?? block % 3;
			const was = field;
			field =
				next === 'kolase' ? 'kertas'
				: next === 'tulisan' ? 'polos'
				: next === 'halaman' ? ['polos', 'manila', 'cokelat'][block % 3]
				: next === 'strip' || next === 'tipo' ? 'putih'
				: next === 'bentuk' ? (block % 2 ? 'ungu' : 'putih')
				: next === 'retro' || next === 'lensa' || next === 'ketik' ? 'a'
				: next === 'cd' ? 'abu'
				: FIELDS.has(next) ? ''
				: next === 'roda' || next === 'layar' || next === 'sorot' || next === 'bunga' || (appearance.kineticLive && FLOWS.has(next)) ? (block % 2 ? 'b' : 'a')
				: String(block % 3);
			if (was && field !== was) dissolve();
			flows = FLOWS.has(next);
			if (row !== drawn) {
				const k = still || light ? 0 : 1;
				cam.x.aim(-poseOf(row)[1] * 0.14 * k);
				cam.s.aim(1 + (row % 3) * 0.012 * k);
				drawn = row;
			}
			const [lean, shift] = poseOf(row);
			const by = still ? 0 : LEAN[next];
			el.style.rotate = `${lean * by}deg`;
			el.style.translate = `${shift * by + (still ? 0 : [0, -1, 1][take] * (ASIDE[next] ?? 0))}% 0`;
			side = shift > 0 ? 'left' : 'right';
			const word = scene!.show(at) || undefined;
			mark(word);
			if (word && !still && !light && !NO_SPOT.has(next)) {
				const viewRect = el.closest('.kx-stage')?.getBoundingClientRect();
				const box = word.getBoundingClientRect();
				if (viewRect && viewRect.width && box.width) {
					const off = (box.x + box.width / 2 - viewRect.x) / viewRect.width - 0.5;
					cam.x.aim(-shift * 0.14 - Math.max(-0.35, Math.min(0.35, off)) * 5);
					untrack(() => beam)?.aim(word, !!tl.words[Math.max(0, at)].held, viewRect, box);
				}
			}
			if (at >= 0 && at !== reacted && reacts && appearance.kineticReactions && !still && !light && !soft && (next === 'brat' || !FIELDS.has(next))) {
				reacted = at;
				const currentWord = tl.words[at];
				for (const text of tl.timed ? [currentWord.text] : currentWord.text.split(/\s+/)) {
					const answer = react(text, currentWord.start);
					if (answer) {
						reactWith(reacts, answer);
						break;
					}
				}
			}
			flow?.stir(changedPart ? 3 : tl.words[Math.max(0, at)].held ? 1.4 : 0.7);
			const line = lyrics?.lines[tl.at[row]];
			const said = line?.translation?.trim();
			gloss = glossed && said && said.toLowerCase() !== line!.text.trim().toLowerCase() ? said : '';
			if (swaps) settleCamera();
		};
		const settleCamera = () => {
			const roomEl = el.parentElement;
			if (!roomEl) return;
			void roomEl.offsetWidth;
			roomEl.style.transition = '';
		};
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
			if (!active || !view.visible || !pageVisible) {
				last = 0;
				return;
			}
			if (playback.now?.videoId !== songId || playback.now?.streamClient === 'loading') {
				anchor = undefined;
				if (!intro) intro = true;
				cancel = frameAfter(1000 / 20, draw);
				return;
			}
			const dt = last ? Math.min(0.1, (now - last) / 1000) : 1 / 60;
			last = now;
			if (playback.paused) anchor = undefined;
			else if (!anchor || playback.position !== heard)
				anchor = reanchor(anchor, (heard = playback.position), now, playback.speed);
			const ms = (anchor ? clockAt(anchor, now) : playback.position) * 1000 - offsetMs;
			lap = lapOf(ms);
			let i = indexAt(tl.words, ms);
			const coming = indexAt(tl.words, ms + EARLY);
			if (
				scene && coming === i + 1 && i >= 0 && ms >= tl.words[i].end &&
				tl.words[coming].row !== tl.words[i].row && lookFor(style, tl.words[coming].row, tl, lap) !== look
			)
				i = coming;
			if (i === at - 1 && tl.words[at] && tl.words[at].start - ms < 300) i = at;
			const jumped = Math.abs(ms - lastMs) > 1500;
			lastMs = ms;
			if (jumped && scene && i !== at) {
				reacts?.replaceChildren();
				scene.destroy?.();
				scene = undefined;
				look = '';
				drawn = shownPart = reacted = -1;
				at = i;
				idle = 0;
				settling = true;
				show();
				settling = false;
				if (!still && !light)
					el.animate([{ opacity: 0, filter: 'blur(8px)' }, { opacity: 1, filter: 'blur(0)' }], {
						duration: 380,
						easing: 'cubic-bezier(.22,1,.36,1)'
					});
			} else if (i !== at || !scene) {
				at = i;
				idle = 0;
				show();
			}
			const currentWord = tl.words[i];
			const next = tl.words[i + 1];
			const fromMs = currentWord ? currentWord.end : 0;
			const long = !!next && next.start - fromMs > PAUSE && ms > fromMs + (currentWord ? 1800 : -1) && ms < next.start - 700;
			const card = (i < 0 && tl.words[0].start > 1500) || long || ms > tl.words[tl.words.length - 1].end + 5000;
			waiting = card && !!next && next.start - fromMs > PAUSE;
			if (waiting) dots?.style.setProperty('--kx-wait', Math.min(1, Math.max(0, (ms - fromMs) / (next.start - fromMs))).toFixed(2));
			if (card !== intro) {
				if (card) {
					scene?.destroy?.();
					scene = undefined;
					look = '';
				}
				dissolve();
				if (el.parentElement) el.parentElement.style.transition = 'none';
				intro = card;
				flushSync();
				settleCamera();
			}
			sing(ms);

			const hold = still || light ? 0 : 1;
			const aim = shouting ? (soft ? 0.72 : 1) : soft ? 0.34 : 0.46;
			energy += (aim - energy) * (1 - Math.exp(-dt / (aim > energy ? 0.7 : 2.4)));
			const heldBoost = currentWord?.held ? 0.16 : 0;
			const targetBloom = hold && !playback.paused && !card
				? Math.min(1, Math.max(0, (shouting ? 0.28 : 0.06) + heldBoost + audioPulse * 0.5))
				: 0;
			bloom += (targetBloom - bloom) * (1 - Math.exp(-dt * (targetBloom > bloom ? 6 : 2.5)));
			if (Math.abs(bloom - lastBloomWritten) >= 0.02) {
				lastBloomWritten = bloom;
				const v = bloom.toFixed(2);
				rig?.style.setProperty('--kx-bloom', v);
				sungEl?.style.setProperty('--kx-bloom', v);
			}

			scene?.frame(dt, bloom, playback.speed);
			if (living) flow?.frame(still ? 0 : dt, cover, tl.chorus.has(tl.words[Math.max(0, i)].row), bloom);

			const roomEl = el.parentElement;
			if (roomEl) {
				const quiet = !still && !light && (i < 0 || ms > tl.words[i].end + 1800);
				roam += ((quiet ? 1 : 0) - roam) * (1 - Math.exp(-dt * (quiet ? 0.9 : 5)));
				if (!playback.paused) age += dt;
				rest += ((playback.paused ? 1 : 0) - rest) * (1 - Math.exp(-dt * 3));
				const t = age;
				const e = 0.35 + 0.65 * energy;
				const [floatX, rollDeg] = handheld(t);
				const way = 1 - Math.abs(((t / 17) % 2) - 1);
				const leg = way < 0.5 ? 0 : 1;
				const k = way * 2 - leg;
				const [dx, grown] = DRIFT[leg].map((v, n) => v + (DRIFT[leg + 1][n] - v) * k * k * (3 - 2 * k));
				roomEl.style.rotate = `${rollDeg * hold * e}deg`;
				const line = tl.words[Math.max(0, i)].row;
				const from_ = tl.rows[line][0].start;
				const done = tl.rows[line][tl.rows[line].length - 1].end;
				const after = tl.rows[line + 1]?.[0].start ?? done;
				const to = after - done > PAUSE ? done : after;
				const gone = Math.max(0, Math.min(1, (ms - from_) / Math.max(2500, to - from_)));
				const eased = gone * gone * (3 - 2 * gone);
				const lined = tl.timed ? 0 : 1;
				const push = (0.022 * (1 + lined) * (line % 2 ? eased : 1 - eased) + 0.012 * lined) * hold * e;
				const slide = (line % 2 ? 1.1 : -1.1) * (gone - 0.5) * lined * e;
				roomEl.style.translate = `${cam.x.step(dt) + (floatX * e + dx * e + slide) * hold + Math.sin(t * 0.42) * 1.4 * roam}% 0`;
				const on = tl.words[Math.max(0, i)];
				const read = i >= 0 && on.n === tl.rows[on.row].length - 1 && ms >= on.start + (on.end - on.start) * (tl.timed ? 0.5 : 0.8);
				if (read && hold && !card) {
					if (closed !== on.row) {
						closed = on.row;
						punch.aim(Math.min((ZOOM[look] ?? 0.12) * 0.6, spare()));
					}
				} else {
					closed = -1;
					punch.aim(0);
				}
				roomEl.style.scale = String(cam.s.step(dt) + push + punch.step(dt) + ((grown - 1) * e - rest * 0.025) * hold + 0.03 * roam);
			}
			idle = playback.paused ? idle + dt : 0;
			if (idle < 2 && active && view.visible && pageVisible) cancel = frameAfter(gap, draw);
			else last = 0;
		};
		wake = () => {
			idle = 0;
			if (!cancel && active && view.visible && pageVisible) cancel = frameAfter(0, draw);
		};
		const rebuild = () => {
			scene?.destroy?.();
			scene = undefined;
			look = '';
			drawn = -1;
			shownPart = -1;
			if (at >= -1) {
				settling = true;
				show();
				settling = false;
				for (const a of el.getAnimations({ subtree: true }))
					if (a.effect?.getComputedTiming().iterations !== Infinity) a.finish();
			}
			repaintAllWebgl();
			if (living) flow?.frame(0, cover, shouting, bloom);
			wake();
		};
		resyncVisual = () => {
			if (!el.isConnected) return;
			if (!scene || !el.childElementCount) {
				rebuild();
				return;
			}
			repaintAllWebgl();
			if (living) flow?.frame(0, cover, shouting, bloom);
			wake();
		};
		let lastW = el.clientWidth;
		let lastH = el.clientHeight;
		let settle = 0;
		const resized = new ResizeObserver(() => {
			const w = el.clientWidth;
			const h = el.clientHeight;
			if (!w || !h || (Math.abs(w - lastW) <= 4 && Math.abs(h - lastH) <= 4)) return;
			lastW = w;
			lastH = h;
			clearTimeout(settle);
			settle = window.setTimeout(rebuild, 110);
		});
		resized.observe(el);
		wake();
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
			resyncVisual = () => {};
			const covered = el.closest('.kx-stage')?.parentElement?.querySelector('.kx-leaving');
			if (!still && !covered && active && el.isConnected && el.childElementCount) {
				const out = copy(el);
				el.before(out);
				out.animate([{}, { opacity: 0, transform: 'scale(.88)', filter: 'blur(4px)' }], { duration: 280, easing: 'ease-in', fill: 'forwards' })
					.finished.then(() => out.remove(), () => out.remove());
			}
			scene?.destroy?.();
			el.replaceChildren();
			beside?.replaceChildren();
			reacts?.replaceChildren();
		};
	});

	$effect(() => {
		const vis = active && view.visible && pageVisible;
		void living;
		if (playback.paused) void playback.position;
		if (vis) untrack(() => resyncVisual());
	});

	const glossIn = (_: Element, { calm }: { calm: boolean }) => ({
		duration: calm ? 0 : 320,
		easing: cubicOut,
		css: (t: number) => `opacity:${t};transform:translateY(${(1 - t) * 100}%)`
	});
	const glossOut = (_: Element, { calm }: { calm: boolean }) => ({
		duration: calm ? 0 : 240,
		easing: cubicOut,
		css: (t: number) => `opacity:${t};transform:translateY(${(1 - t) * -100}%)`
	});
</script>

<svelte:document onvisibilitychange={() => (pageVisible = document.visibilityState === 'visible')} />

<div
	class="kx-stage"
	in:fade|global={{ duration: calm ? 0 : 400 }}
	data-kinetic
	data-mode={appearance.kineticMode}
	data-foot={gloss && !intro ? '' : undefined}
	data-auto={appearance.kineticStyle === 'auto' ? '' : undefined}
	data-field={intro ? 'a' : field || undefined}
	data-intro={intro ? '' : undefined}
	data-full={full ? '' : undefined}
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
		<div bind:this={host} class="kx" data-rain aria-hidden="true"></div>
		<div bind:this={beside} class="kx-asides" aria-hidden="true"></div>
		{#if intro && playback.now && ready === currentId}
			{#key currentId}
				<div class="kx-title">
					<div class="kx-deck" in:roll|global={{ way: from, ms: 1000 }} out:roll|global={{ way: -from, ms: 520 }}>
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
					<div class="kx-credit" in:fade|global={{ duration: calm ? 0 : 480, delay: calm ? 0 : 400 }} out:fade|global={{ duration: calm ? 0 : 200 }}>
						<p class="kx-name">{playback.now.title}</p>
						<p>{playback.now.artists}</p>
					</div>
				</div>
			{/key}
		{/if}
	</div>
	<div class="kx-foot" data-shown={gloss && !intro ? '' : undefined} aria-hidden={!gloss || intro}>
		<div class="kx-gloss-slot">
			{#if gloss && !intro}
				{#key gloss}
					<p class="kx-gloss" in:glossIn={{ calm }} out:glossOut={{ calm }}>{gloss}</p>
				{/key}
			{/if}
		</div>
	</div>
	<div bind:this={reacts} class="kx-reacts" aria-hidden="true"></div>
	<div bind:this={rig} class="kx-light" aria-hidden="true"><i class="kx-spot"></i><i class="kx-shafts"></i><i class="kx-glare"></i><i class="kx-vignette"></i></div>
</div>