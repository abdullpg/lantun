// The window leaving and coming back. The native window is transparent and undecorated, so fading
// and shrinking the app shell reads as the window itself going.
import { motionMs } from './theme.svelte';

let away = false;
const shell = () => document.querySelector<HTMLElement>('[data-app-shell]');
const SMALL = { opacity: 0, transform: 'scale(0.94) translateY(12px)' };
const FULL = { opacity: 1, transform: 'none' };

/** The window has just been shown. */
export function enterWindow(): void {
	away = false;
	const ms = motionMs(260);
	if (ms) shell()?.animate([SMALL, FULL], { duration: ms, easing: 'cubic-bezier(0.16, 1, 0.3, 1)' });
}

/** Play the exit, then do `act` (close, minimize, open the mini player). */
export async function leaveWindow(act: () => unknown): Promise<void> {
	const ms = motionMs(160);
	const el = shell();
	if (!ms || !el) return void (await act());
	const out = el.animate([FULL, SMALL], { duration: ms, easing: 'cubic-bezier(0.4, 0, 1, 1)', fill: 'forwards' });
	try {
		await out.finished;
		await act();
		away = true;
	} finally {
		// Held a moment so the window is gone first, then always dropped: a shell left at opacity 0
		// (the act failed, or no focus event on the way back) would be an invisible app.
		setTimeout(() => out.cancel(), 250);
	}
}

if (typeof window !== 'undefined') window.addEventListener('focus', () => away && enterWindow());
