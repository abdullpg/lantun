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
const KEY = 'limusic:spectrum';

export const spectrum = $state({ shown: browser && localStorage.getItem(KEY) === '1' });

export function showSpectrum(on: boolean) {
	spectrum.shown = on;
	try {
		localStorage.setItem(KEY, on ? '1' : '0');
	} catch {
		// A locked store only loses the choice for the next launch.
	}
}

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
			if (on && spectrum.shown) {
				showSpectrum(false);
				toast.error(t('player.spectrum_unavailable'));
			}
		})
	);
});

/** Band levels (14, 0..1, low to high) while subscribed. Returns the unsubscribe. */
export function subscribeSpectrum(listener: (bands: number[]) => void): () => void {
	listeners.add(listener);
	const release = hold();
	return () => {
		listeners.delete(listener);
		release();
	};
}
