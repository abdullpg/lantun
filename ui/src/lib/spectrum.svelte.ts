// The spectrum analyzer's feed (src-tauri/src/spectrum.rs), and its only client: the Audio page and
// the theater backdrop both listen here. Nothing is filtered or sent while no view subscribes: the
// first subscriber turns the player's filters on, the last one turns them off.
import { setSpectrum } from './api';
import { holdCounter } from './hold';
import { t } from './i18n.svelte';
import { readViz } from './viz';
import { toast } from './player.svelte';

const listeners = new Set<(db: number[]) => void>();
/** The analyzer's settings on the Audio page. Every set of bars takes its floor and fall from here. */
export const VIZ_KEY = 'limusic:audio-viz';
export const viz = $state(readViz(typeof localStorage !== 'undefined' ? localStorage.getItem(VIZ_KEY) : null));
const FINE = 'limusic:spectrum-fine';
let on = false;
// One switch at a time, so a quick off-then-on reaches Rust in that order.
let switching = Promise.resolve();

const linux = typeof navigator !== 'undefined' && navigator.userAgent.includes('Linux');
const saved = typeof localStorage !== 'undefined' ? localStorage.getItem(FINE) : null;

/** 120 bands instead of 31. On by default on Linux, where an FFT makes them free (pwtap.rs);
 *  elsewhere each band is a filter in mpv, so it costs much more CPU and is the user's choice. */
export const detail = $state({ fine: saved === null ? linux : saved === '1' });

const RATE = 'limusic:anim-rate';
export const RATES = [30, 15, 0] as const;
const storedRate = typeof localStorage !== 'undefined' ? localStorage.getItem(RATE) : null;
/** How often the Audio page's moving parts redraw, a second; 0 stops them. Each redraw costs CPU. */
export const anim = $state({ rate: RATES.find((r) => String(r) === storedRate) ?? 30 });

// One byte per band: 0..255 is -90..0 dBFS.
// While the user is dragging, turning or typing, the moving parts slow down so the control under
// their hand stays quick: every redraw competes with it.
let held = false;
let nudged = 0;
if (typeof window !== 'undefined') {
	const hold = (on: boolean) => () => (held = on);
	const nudge = () => (nudged = performance.now() + 300);
	addEventListener('pointerdown', hold(true), true);
	for (const type of ['pointerup', 'pointercancel', 'blur']) addEventListener(type, hold(false), true);
	addEventListener('wheel', nudge, { capture: true, passive: true });
	addEventListener('keydown', nudge, true);
}
/** The least time between two redraws right now, in ms. */
export const redrawGap = () => 1000 / (held || performance.now() < nudged ? Math.min(anim.rate, 8) : anim.rate) - 4;

let drawn = 0;
function receive(bytes: ArrayBuffer) {
	// Silence always gets through: nothing follows it to bring the bars down.
	const now = performance.now();
	if (now - drawn < redrawGap() && new Uint8Array(bytes).some((b) => b > 0)) return;
	drawn = now;
	const db = Array.from(new Uint8Array(bytes), (b) => (b * 90) / 255 - 90);
	listeners.forEach((l) => l(db));
}

function send() {
	const [want, fine] = [on && anim.rate > 0, detail.fine];
	switching = switching.then(() =>
		setSpectrum(want, fine, want ? receive : undefined).catch((e) => {
			// mpv refused the filter: the music plays on (Rust remembers the refusal).
			console.warn('spectrum:', e);
			if (want) toast.error(t('player.spectrum_unavailable'));
		})
	);
}

const hold = holdCounter((next) => {
	on = next;
	send();
});

export function setAnimRate(rate: (typeof RATES)[number]) {
	anim.rate = rate;
	try {
		localStorage.setItem(RATE, String(rate));
	} catch {
		// A locked store only loses the choice for the next launch.
	}
	if (!rate) listeners.forEach((l) => l(Array.from({ length: 31 }, () => -90)));
	if (on) send();
}

export function setSpectrumDetail(fine: boolean) {
	detail.fine = fine;
	try {
		localStorage.setItem(FINE, fine ? '1' : '0');
	} catch {
		// A locked store only loses the choice for the next launch.
	}
	if (on) send();
}

/** Band levels while subscribed, low to high (`bandFreqs` of the length in viz.ts): RMS dBFS from
 * -90 (silence, pause) to 0, no tilt. Only when they change. Returns the unsubscribe. */
export function subscribeSpectrum(listener: (db: number[]) => void): () => void {
	listeners.add(listener);
	const release = hold();
	return () => {
		listeners.delete(listener);
		release();
	};
}

/** Listens without asking for the feed: levels arrive only while some view has subscribed. */
export function tapSpectrum(listener: (db: number[]) => void): () => void {
	listeners.add(listener);
	return () => void listeners.delete(listener);
}
