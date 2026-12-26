// The window leaving and coming back. The native window is transparent and undecorated, so fading
// and shrinking the app shell reads as the window itself going.
import { motionMs } from '../theme/theme.svelte';

let away = false;
let leaving = false;
// The exit, held until the window is back: it returns already small, so entering never flashes.
let held: Animation | undefined;
const shell = () => document.querySelector<HTMLElement>('[data-app-shell]');
/** Which way the window goes: down to the taskbar, into the corner the mini player takes, or away
 *  where it stands. It comes back the same way. */
export type Way = 'taskbar' | 'corner' | 'away';
let way: Way = 'taskbar';
const SMALL: Record<Way, Keyframe> = {
	taskbar: { opacity: 0, transform: 'translateY(38%) scale(0.3, 0.18)', transformOrigin: '50% 100%' },
	corner: { opacity: 0, transform: 'scale(0.28)', transformOrigin: '100% 100%' },
	away: { opacity: 0, transform: 'scale(0.86)', transformOrigin: '50% 50%' }
};
const full = (to: Way): Keyframe => ({ opacity: 1, transform: 'none', transformOrigin: SMALL[to].transformOrigin });

/** The window has just been shown: out of where it went, a touch past and back. */
export function enterWindow(): void {
	away = false;
	held?.cancel();
	held = undefined;
	const ms = motionMs(480);
	if (!ms) return;
	shell()?.animate(
		[SMALL[way], { opacity: 1, transform: 'scale(1.012)', transformOrigin: SMALL[way].transformOrigin, offset: 0.72 }, full(way)],
		{ duration: ms, easing: 'cubic-bezier(0.22, 0.9, 0.24, 1)' }
	);
	way = 'taskbar';
}

/** Play the exit, then do `act` (close, minimize, open the mini player). */
export async function leaveWindow(act: () => unknown, to: Way = 'taskbar'): Promise<void> {
	const ms = motionMs(260);
	const el = shell();
	if (!ms || !el) return void (await act());
	// One exit at a time: a second click would leave a first fill behind that nothing cancels,
	// and the shell stays invisible.
	if (leaving) return;
	leaving = true;
	way = to;
	const out = el.animate([full(to), SMALL[to]], { duration: ms, easing: 'cubic-bezier(0.55, 0, 0.85, 0.35)', fill: 'forwards' });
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
