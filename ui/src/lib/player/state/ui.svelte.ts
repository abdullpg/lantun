// UI state, the sidebar and language.

import * as api from '../../api';
import { browser } from '$app/env';
import type { AccountIdentity, BrowseItem, SongItem, WebRecovery } from '../../api';
import { clearCached } from '../../library/pagecache';
import { holdCounter } from '../../motion/hold';
import { clampSidebar } from '../../system/sidebar';
import { setWebPref } from '../../system/webprefs';
import { library, loadLibrary, loadLibraryExtras, loadUploadAlbums } from './library.svelte';

function readStorage(key: string): string | null {
	if (!browser) return null;
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

// Transient UI state for write actions.
export const ui = $state({
	addSongs: null as SongItem[] | null, // add-to-playlist picker target(s), full items for optimistic appends
	newPlaylist: null as { songs: SongItem[]; title?: string } | null, // the create-playlist dialog, what to add to it, a name to start from
	addPending: false, // one playlist batch at a time, even after the picker closes
	share: null as BrowseItem | null, // the share modal's target
	toasts: [] as Toast[],
	settingsOpen: false, // the settings modal
	pluginsOpen: false, // the plugin window
	pluginPanel: '', // the plugin whose own controls are up, by id
	tempoPitchOpen: false, // playback effects stay open when the current track menu is replaced
	settingsFocus: null as 'lyrics' | 'limusic' | 'scrobbling' | 'devices' | 'karaoke' | null, // a section to open settings on, once
	scrobbleTrack: null as SongItem | null, // "Edit scrobble" from a track menu: the track to edit
	ltOpen: false, // the Listen Together modal
	ltPendingInvite: null as string | null, // pre-filled invite from a `limusic://listen/...` deep link
	linkOpen: false, // the "open a pasted link" modal
	backupMode: null as 'export' | 'restore' | null, // the backup dialog, in the direction it was opened
	paletteOpen: false, // the Ctrl+K search palette
	pinnedTitle: false, // a page's name is pinned under the title bar (PinnedTitle.svelte)
	theaterOpen: false, // fullscreen theater view (artwork + lyrics and/or queue)
	recapOpen: false, // the year's Recap, a full-window story over the app (Recap.svelte)
	shortcutsOpen: false, // the Ctrl+H (⌘/ on macOS) keyboard-shortcuts list
	channelPickerOpen: false,
	channelPickerRequired: false, // true while a multi-channel login is not finalized yet
	channelIdentities: [] as AccountIdentity[],
	crossfadeHeld: false, // a lyrics page is holding crossfade off (#694), Settings says so
	// A window's web process crashed or hung and the page was reloaded (#807): the main window's
	// notice, until the user closes it.
	webRecovery: null as WebRecovery | null,
	// Bumped by `refreshView`. The root layout keys the page on it alongside `auth.epoch`, so a
	// refresh remounts the current route the same way a sign-in does.
	epoch: 0,
	// Manual sidebar collapse, lg and up (below that the rail is already collapsed by the
	// breakpoint). Here rather than in Sidebar because the now-playing view and the fullscreen
	// lyrics panel are overlays that offset themselves by the sidebar's width.
	// The icon rail is the default look; widened only by choice.
	sidebarCollapsed: !browser || readStorage('sidebar_collapsed') !== '0',
	sidebarWidth: clampSidebar(Number(readStorage('sidebar_width')))
});

// One promise chain, so the hold and release calls reach Rust in the order they were decided.
let chain: Promise<unknown> = Promise.resolve();

/**
 * Hold crossfade off while a lyrics page needs a song's last seconds (#694): the lyric editor for
 * as long as it is open, /review while its song plays. Returns the release. Counted, because one
 * page's release and the next one's hold can come in either order.
 */
export const holdCrossfade = holdCounter((on) => {
	ui.crossfadeHeld = on;
	chain = chain.then(() => api.setCrossfadeHold(on)).catch(() => {});
});

/**
 * Reload whatever page is on screen (the titlebar's refresh button, F5). Browse responses are
 * cached for five minutes, so dropping the cache is half of it and remounting the route is the
 * other half: every page fetches in `onMount`, so a remount is what re-runs the load.
 *
 * YouTube rotates the home feed per request (about a third of "Quick picks" comes back different),
 * which is what #177 was asking for; there is no per-shelf endpoint to refresh less than this.
 */
export function refreshView() {
	clearCached();
	ui.epoch++;
}

/**
 * After a language change. The page remount alone leaves the sidebar and Library on YouTube's text
 * in the old language ("43 itens", "Playlist automática"), since the library store outlives routes.
 */
export function refreshLanguage() {
	refreshView();
	loadLibrary(true);
	if (library.extrasLoaded) loadLibraryExtras(true);
	if (library.uploadAlbumsLoaded) loadUploadAlbums(true);
}

export function openChannelPicker(required = false) {
	ui.channelPickerRequired = required;
	ui.channelIdentities = [];
	ui.channelPickerOpen = true;
}

/** `save` false while the edge is still being dragged. */
export function setSidebarWidth(width: number, save = true) {
	ui.sidebarWidth = clampSidebar(width);
	if (save) setWebPref('sidebar_width', String(ui.sidebarWidth));
}

export function toggleSidebar() {
	ui.sidebarCollapsed = !ui.sidebarCollapsed;
	setWebPref('sidebar_collapsed', ui.sidebarCollapsed ? '1' : '0');
}

export type Toast = { id: number; ms: number; msg: string; kind: 'info' | 'success' | 'error'; action?: ToastAction };
export type ToastAction = { label: string; run: () => void };