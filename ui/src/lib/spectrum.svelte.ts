// The spectrum analyzer (src-tauri/src/spectrum.rs): the band feed for the equalizer page and
// theater backdrop. Nothing is filtered or sent while no view subscribes: the first subscriber turns the
// player's filter on, the last one turns it off.
import type { UnlistenFn } from '@tauri-apps/api/event';
import { onSpectrum, setSpectrum } from './api';
import { holdCounter } from './hold';
import { t } from './i18n.svelte';
import { toast } from './player.svelte';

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
			// mpv refused the filter: the music plays on (Rust remembers the refusal).
			console.warn('spectrum:', e);
			if (on) toast.error(t('player.spectrum_unavailable'));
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
