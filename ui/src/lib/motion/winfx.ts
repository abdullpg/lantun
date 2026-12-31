// The window leaving and coming back, for the two ways the desktop has no animation of its own:
// closing to the tray and swapping to the mini player. The native window is transparent and
// undecorated, so fading the app shell reads as the window itself going.
//
// Minimize and restore are left to the desktop. It animates them already, and a second animation on
// the page showed the window at full size for a frame, then jumped small and grew again.
import { motionMs } from '../theme/theme.svelte';

let away = false;
let leaving = false;
// The exit, held until the window is back: it returns already faded, so entering never flashes.
let held: Animation | undefined;
let fallbackTimer: ReturnType<typeof setTimeout> | undefined;
const WAKE_EVENTS = ['focus', 'pointermove', 'keydown'] as const;
const shell = () => document.querySelector<HTMLElement>('[data-app-shell]');
/** `taskbar`: the desktop's own minimize. `corner`: the mini player takes over. `away`: closed. */
export type Way = 'taskbar' | 'corner' | 'away';
const GONE: Keyframe = { opacity: 0, transform: 'scale(0.97)' };
const HERE: Keyframe = { opacity: 1, transform: 'none' };

function listenWake(on: boolean): void {
	if (typeof window === 'undefined') return;
	for (const type of WAKE_EVENTS) {
		if (on) window.addEventListener(type, returnWindow, { passive: true });
		else window.removeEventListener(type, returnWindow);
	}
}

/** The window has been shown again after one of our exits: fade back in. */
export function enterWindow(): void {
	if (!away) return;
	away = false;
	clearTimeout(fallbackTimer);
	fallbackTimer = undefined;
	listenWake(false);
	held?.cancel();
	held = undefined;
	const ms = motionMs(200);
	if (ms) shell()?.animate([GONE, HERE], { duration: ms, easing: 'cubic-bezier(0.32, 0.72, 0, 1)' });
}

/** Play the exit, then do `act` (close, minimize, open the mini player). */
export async function leaveWindow(act: () => unknown, to: Way = 'taskbar'): Promise<void> {
	const ms = motionMs(150);
	const el = shell();
	if (to === 'taskbar' || !ms || !el) return void (await act());
	// One exit at a time: a second click would leave a first fill behind that nothing cancels,
	// and the shell stays invisible.
	if (leaving) return;
	leaving = true;
	const out = el.animate([HERE, GONE], { duration: ms, easing: 'ease-in', fill: 'forwards' });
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
	listenWake(true);
	// Still here and in front a second later: the act did not hide us, so come back.
	clearTimeout(fallbackTimer);
	fallbackTimer = setTimeout(() => {
		fallbackTimer = undefined;
		if (held === out && !document.hidden && document.hasFocus()) enterWindow();
	}, 1000);
}

/** The window may be back. Enters once, and only after `leaveWindow`. */
export const returnWindow = enterWindow;