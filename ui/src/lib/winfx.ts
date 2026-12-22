// The window leaving and coming back. The native window is transparent and undecorated, so fading
// and shrinking the app shell reads as the window itself going.
import { motionMs } from './theme.svelte';

let away = false;
let leaving = false;
// The exit, held until the window is back: it returns already small, so entering never flashes.
let held: Animation | undefined;
const shell = () => document.querySelector<HTMLElement>('[data-app-shell]');
const SMALL = { opacity: 0, transform: 'scale(0.94) translateY(12px)' };
const FULL = { opacity: 1, transform: 'none' };

/** The window has just been shown. */
export function enterWindow(): void {
	away = false;
	held?.cancel();
	held = undefined;
	const ms = motionMs(260);
	if (ms) shell()?.animate([SMALL, FULL], { duration: ms, easing: 'cubic-bezier(0.16, 1, 0.3, 1)' });
}

/** Play the exit, then do `act` (close, minimize, open the mini player). */
export async function leaveWindow(act: () => unknown): Promise<void> {
	const ms = motionMs(160);
	const el = shell();
	if (!ms || !el) return void (await act());
	// One exit at a time: a second click would leave a first fill behind that nothing cancels,
	// and the shell stays invisible.
	if (leaving) return;
	leaving = true;
	const out = el.animate([FULL, SMALL], { duration: ms, easing: 'cubic-bezier(0.4, 0, 1, 1)', fill: 'forwards' });
	try {
		await out.finished;
		await act();
	} catch (e) {
		out.cancel();
		throw e;
	} finally {
		leaving = false;
	}
	away = true;
	held?.cancel();
	held = out;
	// Still here and in front a second later: the act did not hide us, so come back.
	setTimeout(() => held === out && !document.hidden && document.hasFocus() && enterWindow(), 1000);
}

/** The window may be back. Enters once, and only after `leaveWindow`. */
export function returnWindow(): void {
	if (away) enterWindow();
}

// Whichever comes first; the pointer is the last resort against a shell left invisible.
if (typeof window !== 'undefined')
	for (const type of ['focus', 'pointermove', 'keydown']) window.addEventListener(type, returnWindow);
