// Notices.

import { getCurrentWindow } from '@tauri-apps/api/window';
import { t } from '../../i18n.svelte';
import { toastStack } from '../../motion/toaststack';
import { friendlyNetError } from '../../system/neterr';
import { ui } from './ui.svelte';
import type { Toast, ToastAction } from './ui.svelte';

let seq = 0;
const stack = toastStack<Toast>(
	() => ui.toasts,
	(list) => (ui.toasts = list)
);
export const dismissToast = stack.drop;
export const holdToasts = stack.hold;

function show(msg: string, kind: Toast['kind'], action?: ToastAction) {
	const id = ++seq;
	// The one chokepoint every `toast.error(String(e))` and every `playback-error` event goes
	// through, so a dead connection is worded once here instead of at forty call sites. Anything
	// that isn't a network failure (including every `t()` string passing through) is untouched.
	// One with a button stays long enough to reach it, and an error long enough to read.
	const ms = action ? 8000 : kind === 'error' ? 5000 : 2500;
	const said = friendlyNetError(msg, t('errors.unreachable'));
	stack.push({ id, ms, msg: said, kind, action });
	tellIsland(said);
}

/** A notice the window shows while it is not in front is one only the island can deliver. */
function tellIsland(msg: string) {
	try {
		const win = getCurrentWindow();
		if (win.label === 'main' && !document.hasFocus()) win.emitTo('mini', 'island-notice', msg).catch(() => {});
	} catch {
		// No Tauri here (the wallpaper page in a browser): there is no island either.
	}
}

/** Sonner-shaped. Bare `toast(msg)` is a neutral notice; .success/.error pick the icon. */
export const toast = Object.assign((msg: string) => show(msg, 'info'), {
	info: (msg: string, action?: ToastAction) => show(msg, 'info', action),
	success: (msg: string) => show(msg, 'success'),
	error: (msg: string) => show(msg, 'error')
});
