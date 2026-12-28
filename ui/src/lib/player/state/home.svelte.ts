// The home page's own picks, pins and recent searches.

import * as api from '../../api';
import * as pl from '../../library/personal';
import { browser } from '$app/env';
import type { BrowseItem } from '../../api';
import { t } from '../../i18n.svelte';
import type { Personal } from '../../library/personal';
import { setWebPref } from '../../system/webprefs';
import { toast } from './toasts.svelte';

// --- Personalization: the Shortcuts grid, sidebar pins, play recency (see personal.ts) ----------
// The Shortcuts grid holds what the user puts in it, plus the one tile the app suggests (On
// Repeat, via `seedOnRepeatPick`). See `personal.ts`.
// localStorage rather than SQLite: only the webview ever reads this, so a table + commands + a
// `UI_SETTINGS` allowlist entry would buy nothing. Loaded at module scope (guarded like the layout's
// `initTheme`) so the sidebar and home grid render sorted on the very first paint.
// ponytail: move to db.rs if it ever needs to be account-scoped or readable outside the webview.
const PERSONAL_KEY = 'limusic:personal';

export const personal = $state<Personal>(pl.empty());

/** Take in what is stored: at launch, and whenever another window of ours writes it (the island
 *  records its searches), so the next save here doesn't undo that. */
export function reloadPersonal() {
	try {
		Object.assign(personal, pl.hydrate(JSON.parse(localStorage.getItem(PERSONAL_KEY) ?? 'null')));
	} catch {
		// Unreadable blob — start clean rather than break startup.
	}
}

if (browser) {
	reloadPersonal();
	window.addEventListener('storage', (e) => e.key === PERSONAL_KEY && reloadPersonal());
}

export function savePersonal() {
	if (!browser) return;
	try {
		setWebPref(PERSONAL_KEY, JSON.stringify(personal));
	} catch {
		// Quota or a locked store: personalization is best-effort, never fatal.
	}
}

/** Recent searches out to linked devices (src-tauri/src/services/devicelink/sync.rs), 500 ms after the
 *  last change like the phone. `now` at startup, so the link has them before anyone says hello. */
let searchPush: ReturnType<typeof setTimeout> | undefined;
export function pushSearches(now = false) {
	clearTimeout(searchPush);
	const send = () => api.linkSyncSearches($state.snapshot(pl.searchState(personal))).catch(() => {});
	if (now) send();
	else searchPush = setTimeout(send, 500);
}

/** Add to Shortcuts (evicting the tile gone longest unplayed when the grid is full). */
export function addPick(item: BrowseItem) {
	const added = pl.addPick(personal, item);
	savePersonal();
	toast.success(t(added ? 'toasts.added_to_shortcuts' : 'toasts.already_in_shortcuts'));
}

/** Drop landed: move (or add) a tile so it sits before `beforeId` — null appends. No toast: the
 *  grid rearranging under the cursor is its own feedback. */
export function placePick(item: BrowseItem, beforeId: string | null) {
	pl.placePick(personal, item, beforeId);
	savePersonal();
}

export function removePick(id: string) {
	pl.removePick(personal, id);
	savePersonal();
}

/** How many songs On Repeat needs before it's worth a tile on the grid. */
const ON_REPEAT_SEED_MIN = 5;

/**
 * Put On Repeat on the Shortcuts grid once it has enough songs to be useful: the one tile the app
 * adds by itself. Called on every home visit; `seedPick` owns the "should this go on" decision, so
 * removing the tile is permanent no matter how many times this runs. Cheap to repeat: On Repeat is
 * built from local SQLite, so the fetch never touches the network.
 */
export async function seedOnRepeatPick() {
	try {
		const onRepeat = await api.getPlaylist(api.ON_REPEAT_ID);
		if (onRepeat.items.length < ON_REPEAT_SEED_MIN) return;
		const added = pl.seedPick(personal, {
			kind: 'playlist',
			id: api.ON_REPEAT_ID,
			title: onRepeat.title ?? 'On Repeat',
			// Not a track count: the tile is stored as-is, so a number here would go stale the next
			// time the playlist re-ranks itself.
			subtitle: 'Your most played'
		});
		if (added) savePersonal();
	} catch {
		// No tile this time; the next home visit tries again.
	}
}

/**
 * Edit home writes through this as you go: the page behind the panel is the preview. `order` is
 * every section key the panel listed, in display order, hidden ones included, so a hidden section
 * that keeps its slot comes back where it was.
 */
export function saveHome(patch: Partial<pl.HomeLayout>) {
	personal.home = { ...personal.home, ...patch };
	savePersonal();
}

export function resetHome() {
	pl.resetHome(personal);
	savePersonal();
}

/** Carry a pre-#476 arrangement over from shelf titles to kinds. See `pl.adoptKinds`. */
export function adoptHomeKinds(sections: { title: string; kind?: string }[]) {
	if (pl.adoptKinds(personal, sections)) savePersonal();
}

/** Called from every card click app-wide, so only persist when the id was actually on the grid. */
export function touchPick(id: string) {
	if (pl.touchPick(personal, id)) savePersonal();
}

/** The search page's history: a query it ran, one the user took out, or all of them. */
export function noteSearch(query: string) {
	if (!pl.noteSearch(personal, query)) return;
	savePersonal();
	pushSearches();
}
export function forgetSearch(query: string) {
	pl.forgetSearch(personal, query);
	savePersonal();
	pushSearches();
}
export function clearSearches() {
	pl.clearSearches(personal);
	savePersonal();
	pushSearches();
}

/**
 * Save a playlist/album/artist to the library from this machine, or take it back out. Returns the
 * new state. Not account-scoped and never cleared on sign-in: what a signed-out user saved is still
 * theirs afterwards, sitting next to whatever YouTube says their library holds.
 */
export function toggleSaved(item: BrowseItem): boolean {
	const saved = pl.toggleSaved(personal, item);
	savePersonal();
	return saved;
}
