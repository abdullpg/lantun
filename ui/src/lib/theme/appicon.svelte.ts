// The app icon the user picked (#173). Rust owns the OS-facing surfaces (window, taskbar, tray);
// this is only the copy the SPA draws in the titlebar, so the two never disagree.

import { convertFileSrc } from '@tauri-apps/api/core';
import { appIconPath, setAppIcon } from '../api';
import fallback from '$lib/assets/favicon.svg';

export const appIcon = $state({ src: fallback });

let loadSeq = 0;

/**
 * Re-read the icon from Rust. The cache-buster matters: replacing the icon keeps the same path,
 * and the webview would otherwise redraw the image it already has.
 */
export async function loadAppIcon(): Promise<void> {
	const seq = ++loadSeq;
	try {
		const path = await appIconPath();
		if (seq !== loadSeq) return;
		appIcon.src = path ? `${convertFileSrc(path)}?v=${Date.now()}` : fallback;
	} catch {
		if (seq === loadSeq) appIcon.src = fallback;
	}
}

export async function chooseAppIcon(path: string | null): Promise<void> {
	await setAppIcon(path);
	await loadAppIcon();
}