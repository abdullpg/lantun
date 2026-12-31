// Updates, diagnostics, windows and theme files.

import { invoke } from '@tauri-apps/api/core';
import type { Channel } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { UnlistenFn } from '@tauri-apps/api/event';

/** False on Linux builds that aren't the AppImage (.rpm, the AUR package): they update through the
 *  package manager, so the UI offers a download link instead of an install button. */
export const canSelfUpdate = () => invoke<boolean>('can_self_update');
/** Download the update behind `rid` to disk, or reuse the verified copy already there. */
export const stageUpdate = (rid: number, progress: Channel<number>) =>
	invoke<void>('stage_update', { rid, progress });
/** Run the staged package. On Windows the app closes for the installer. */
export const installStagedUpdate = (rid: number) => invoke<void>('install_update', { rid });
/** Turn WebGL on where the app keeps it off (Linux). */
export const webglOn = () => invoke<void>('webgl_on');
/** The updater plugin's `check()` against the beta channel's manifest, as the metadata the
 *  plugin's `Update` class is built from. `null` when this build is what the channel offers. */
export const checkBetaUpdate = () =>
	invoke<ConstructorParameters<typeof import('@tauri-apps/plugin-updater').Update>[0] | null>(
		'check_beta_update'
	);
/** Open an http(s) link in the real browser, never in the webview itself. */
export const openExternal = (url: string) => invoke<void>('open_external', { url });
/** Real quit (not close-to-tray). Same path as the tray's Quit item. */
export const quitApp = () => invoke<void>('quit_app');

/** Environment + the redacted tail of `lantun.log`, for pasting into a bug report. */
export const diagnostics = () => invoke<string>('diagnostics');
/** Just the environment block, for prefilling the GitHub bug form. */
export const diagnosticsSummary = () => invoke<string>('diagnostics_summary');
/** The same text, written to a path the user picked in a save dialog. */
export const saveDiagnostics = (path: string) => invoke<void>('save_diagnostics', { path });

// --- mini player (Rust mini.rs) ---------------------------------------------------------------
/** Hide the app to the tray and open the floating widget (a second window running this same SPA). */
export const openMini = () => invoke<void>('open_mini');
/** The widget's page has drawn: Rust shows it and hides the app (mini.rs `reveal`). */
export const miniReady = () => invoke<void>('mini_ready');
/** Wallpaper mode (`services/wallpaper.rs`): serve the page, stop, and tell it what is playing. */
export const wallStart = (key: string) => invoke<string>('wall_start', { key });
export const wallExport = (key: string) => invoke<string>('wall_export', { key });
export const wallDesktop = (key: string | null) => invoke<void>('wall_desktop', { key });
export const wallStop = () => invoke<void>('wall_stop');
/** How many wallpaper pages are connected right now. */
export const wallWatchers = () => invoke<number>('wall_watchers');
export const wallListen = (on: boolean) => invoke<void>('wall_listen', { on });
export const wallPublish = (kind: 'state' | 'clock', data: string) => invoke<void>('wall_publish', { kind, data });
/** Close the widget and bring the app back. */
export const closeMini = () => invoke<void>('close_mini');
/** Shrink the widget to its compact size, or back (#301). Remembered for the next open. */
export const setMiniIsland = (island: boolean) => invoke<void>('set_mini_island', { island });
export const setMiniIslandPanel = (open: boolean, typing: boolean) =>
	invoke<void>('set_mini_island_panel', { open, typing });
export const islandFullscreen = () => invoke<boolean>('island_fullscreen');
export const setMiniCompact = (compact: boolean) => invoke<void>('set_mini_compact', { compact });
/** Keep an island that came by itself from leaving while it has a question open. */
export const holdMiniIsland = (on: boolean) => invoke<void>('hold_mini_island', { on });
/** Open the floating lyrics window (Rust lyricswindow.rs), or close it. The app stays as it is. */
export const toggleLyricsWindow = () => invoke<void>('toggle_lyrics_window');

// --- Window ------------------------------------------------------------------------------------
/** Theater mode's fullscreen. Not `getCurrentWindow().setFullscreen` (#139): Windows needs the
 *  maximized state undone first and the frame recalculated after, in that order, on the main
 *  thread. Rust also puts the maximized state back when theater closes. */
export const theaterFullscreen = (on: boolean) => invoke<void>('theater_fullscreen', { on });

export const getMatugenTheme = () => invoke<string | null>('get_matugen_theme');
export const onMatugenThemeChanged = (cb: (css: string | null) => void): Promise<UnlistenFn> =>
	listen<string | null>('matugen-theme-changed', (event) => cb(event.payload));
export const startMatugenWatcher = () => invoke<void>('start_matugen_watcher');
export const stopMatugenWatcher = () => invoke<void>('stop_matugen_watcher');
