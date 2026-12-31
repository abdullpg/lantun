// Shared window-frame state: the resize borders hide when maximized, and the root container drops
// its rounded corners. `chrome` says whether the compositor is drawing the frame instead of us.
// One listener, initialized once by the root layout.
import { motionMs } from '../theme/theme.svelte';
import { enterWindow, returnWindow } from '../motion/winfx';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { getSettings, onUiVisible } from '$lib/api';
import { setUiVisible } from '$lib/theme/theme.svelte';
import { invoke } from '@tauri-apps/api/core';
import { viewUp } from '$lib/player/player.svelte';
import { setWindowVisible } from '$lib/system/video.svelte';

/** Who draws the window frame. `off` = our custom titlebar owns it (the default), `on` = the
 *  compositor does (the "system title bar" setting, Linux/Windows), `overlay` = macOS traffic
 *  lights float over our bar. Anything but `off` hides our window buttons and corner rounding.
 *  Derived in Rust (`native_chrome` in commands.rs) so the SPA needs no platform check. */
export const win = $state({
	maximized: false,
	chrome: 'off' as 'off' | 'on' | 'overlay',
	// The OS rounds our undecorated window itself (Windows 11, `os_corners` in commands.rs, #504).
	osCorners: false,
	// Which of our window buttons the desktop's GTK layout names (Linux, `BUTTON_LAYOUT` in
	// commands.rs, #481). Close always shows.
	minimize: true,
	maximize: true
});

/** The window's corner rounding, as a class. The root layout wears it, and so does every backdrop
 *  that paints the whole window: those portal to <body>, outside the root's clip, and squared the
 *  corners off while a dialog was open (#504). Theater mode counts as maximized (#139).
 *  12px, not `rounded-lg`: that resolves to --radius, which every theme sets differently. This is
 *  the GNOME/Adwaita value (#65). */
export function windowCorners(): string {
	return win.maximized || viewUp.theater || win.chrome !== 'off' || win.osCorners
		? ''
		: 'rounded-[12px]';
}

/** The loading screen's mark is flying to its corner (app.html): the app is put together outward
 *  from there as it lands. The title bar unrolls from the mark, its buttons following, the player
 *  drops from under it, and the page's cards settle one after another. One curve for all of it. */
function riseIn(): void {
	if (!motionMs(1)) return;
	const all = <T extends Element>(s: string) => [...document.querySelectorAll<T & HTMLElement>(s)];
	const run = (el: Element | null | undefined, from: Keyframe, delay: number, ms = 420, to: Keyframe = {}) =>
		el?.animate([from, { opacity: 1, translate: '0 0', scale: 1, ...to }], {
			duration: motionMs(ms),
			delay: motionMs(delay),
			easing: 'cubic-bezier(0.16, 1, 0.3, 1)',
			fill: 'backwards'
		});
	const unroll = (el: Element | null | undefined, hidden: string, delay: number, ms: number) =>
		el &&
		run(el, { clipPath: hidden }, delay, ms, { clipPath: `inset(0 0 0 0 round ${getComputedStyle(el).borderTopLeftRadius})` });

	const bar = document.querySelector('[data-titlebar-row]');
	unroll(bar, 'inset(0 100% 0 0 round 16px)', 200, 440);
	all('[data-titlebar-row] > :is(button, div), [data-titlebar-row] nav > *').forEach((el, i) =>
		run(el, { opacity: 0, translate: '-10px 0' }, 240 + i * 20, 300)
	);
	const stage = document.querySelector('[data-shell-row] > [data-stage]');
	unroll(stage, 'inset(0 0 100% 0 round 20px)', 260, 460);
	[...(stage?.children ?? [])].forEach((el, i) => run(el, { opacity: 0, translate: '0 -12px' }, 300 + i * 35, 340));
	run(document.querySelector('[data-app-main]'), { opacity: 0, translate: '0 14px' }, 250, 400);
	all('[data-app-main] [data-card], [data-app-main] [data-pick]')
		.filter((el) => el.getBoundingClientRect().top < innerHeight)
		.slice(0, 14)
		.forEach((el, i) => run(el, { opacity: 0, translate: '0 18px', scale: 0.96 }, 310 + i * 24, 360));
}

let started = false;

export function initWin(): () => void {
	if (started) return () => {};
	started = true;
	const w = getCurrentWindow();
	// The window is created hidden (tauri.conf.json) so the window-state plugin can restore the
	// saved size before anything is on screen: it only restores once the webview is ready, so a
	// visible window would flash at the config's 1200x800, white, then snap (#45). By here the SPA
	// has mounted, so showing it now costs nothing and skips the flash.
	//
	// Never swallow this one. The reveal used to be `w.show()`, which is ACL-gated, and a silent
	// catch here hid a missing `core:window:allow-show` for a week: it fell through to lib.rs's
	// safety net, so every launch sat on an empty desktop while the tray and the media keys already
	// worked (#122). `show_main` also keeps the window in the tray on a login launch with "Start
	// minimized to tray" on, and says which it did, so the page knows whether anyone can see it.
	// Settled before the reveal, so the window never flashes rounded corners and a second set of
	// window buttons on its way to the system frame. `finally`: the show must happen even if the
	// settings call fails, or a backend hiccup leaves the app with no window at all (#122).
	let shown = true;
	// At startup the loading screen is the entrance: a window one on top of it had the app still
	// shrunk at the taskbar when the screen's mark measured where to fly.
	const born = performance.now();
	const setVisible = (visible: boolean) => {
		// One entrance only, the whole window's (winfx.ts): a second one on the page made it blink.
		// Every way back plays it, the taskbar's too, not only after our own buttons.
		if (visible) {
			if (shown || performance.now() - born < 3000) returnWindow();
			else enterWindow();
		}
		shown = visible;
		setUiVisible(visible);
		setWindowVisible(visible);
	};
	getSettings()
		.then((s) => {
			if (s.native_chrome === 'on' || s.native_chrome === 'overlay') win.chrome = s.native_chrome;
			win.osCorners = s.os_corners === 'true';
			const layout = s.button_layout;
			if (layout !== undefined) {
				win.minimize = layout.includes('minimize');
				win.maximize = layout.includes('maximize');
			}
		})
		.catch(() => {})
		.finally(() =>
			invoke<boolean>('show_main')
				.then(setVisible)
				.catch((e) => console.error('window show failed', e))
				// The loading screen (app.html) opens onto the app.
				// It resolves as it leaves (the mark may still be assembling), then the app rises.
				.finally(() => Promise.resolve((window as { dismissSplash?: () => Promise<void> }).dismissSplash?.()).finally(riseIn))
		);
	const sync = () =>
		w
			.isMaximized()
			.then((m) => (win.maximized = m))
			.catch(() => {});
	sync();
	const un = w.onResized(sync);
	// Hidden to the tray is not a state the page can see for itself (WebKitGTK keeps reporting the
	// document as visible), and work done for a hidden window is memory the web process keeps until
	// it is shown again. See `theme.svelte.ts`.
	const unVis = onUiVisible(setVisible);
	return () => {
		un.then((u) => u());
		unVis.then((u) => u());
	};
}
