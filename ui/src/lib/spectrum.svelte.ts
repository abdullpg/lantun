// The spectrum analyzer (src-tauri/src/spectrum.rs): its on/off switch in the player view, and the
// band feed. Nothing is filtered or sent while no view subscribes: the first subscriber turns the
// player's filter on, the last one turns it off.
import { browser } from '$app/environment';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { onSpectrum, setSpectrum } from './api';
import { holdCounter } from './hold';
import { t } from './i18n.svelte';
import { toast } from './player.svelte';

// localStorage, like `sidebar_collapsed`: only the webview reads it. Off unless switched on.
// '1' is the bars (the value before the visualizer existed), 'viz' the radial pulse.
const KEY = 'limusic:spectrum';
export type SpectrumMode = 'off' | 'bars' | 'viz';

const saved = browser ? localStorage.getItem(KEY) : null;
export const spectrum = $state<{ mode: SpectrumMode }>({
	mode: saved === 'viz' ? 'viz' : saved === '1' ? 'bars' : 'off'
});

export function setSpectrumMode(mode: SpectrumMode) {
	spectrum.mode = mode;
	try {
		localStorage.setItem(KEY, mode === 'bars' ? '1' : mode === 'viz' ? 'viz' : '0');
	} catch {
		// A locked store only loses the choice for the next launch.
	}
}

/** off -> bars -> visualizer -> off: the one button's order. */
export const cycleSpectrum = () =>
	setSpectrumMode(spectrum.mode === 'off' ? 'bars' : spectrum.mode === 'bars' ? 'viz' : 'off');

const listeners = new Set<(bands: number[]) => void>();
let unlisten: Promise<UnlistenFn> | null = null;
// One switch at a time, so a quick off-then-on reaches Rust in that order.
let switching = Promise.resolve();

const hold = holdCounter((on) => {
	if (on) {
		unlisten = onSpectrum((bands) => listeners.forEach((l) => l(bands)));
	} else {
		unlisten?.then((stop) => stop());
		unlisten = null;
	}
	switching = switching.then(() =>
		setSpectrum(on).catch((e) => {
			// mpv refused the filter: the music plays on. Said once, and the switch goes back off,
			// so only the user switching it on again retries (Rust remembers the refusal and
			// fails that at once).
			console.warn('spectrum:', e);
			if (on && spectrum.mode !== 'off') {
				setSpectrumMode('off');
				toast.error(t('player.spectrum_unavailable'));
			}
		})
	);
});

/** Band levels while subscribed: 31 ISO 1/3-octave bands (`ISO_31` in eq-curve.ts), low to high,
 * RMS dBFS from -90 (silence, pause) to 0, no tilt. Returns the unsubscribe. */
export function subscribeSpectrum(listener: (bands: number[]) => void): () => void {
	listeners.add(listener);
	const release = hold();
	return () => {
		listeners.delete(listener);
		release();
	};
}

/** Listens without asking for the feed: levels arrive only while some view has subscribed. */
export function tapSpectrum(listener: (bands: number[]) => void): () => void {
	listeners.add(listener);
	return () => void listeners.delete(listener);
}
