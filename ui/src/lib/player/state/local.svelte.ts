// Local music and blocked artists.

import * as api from '../../api';
import * as pl from '../../library/personal';
import type { BrowseItem, SongItem } from '../../api';
import { t } from '../../i18n.svelte';
import { personal, savePersonal } from './home.svelte';
import { toast } from './toasts.svelte';

// --- Local music (Rust local.rs) --------------------------------------------------------------
// Shared like `library` is: the Library page renders it, and the app rescans at startup so tiles
// pointing at deleted files disappear before anyone clicks one.

export const local = $state({
	folders: [] as string[],
	albums: [] as BrowseItem[],
	artists: [] as BrowseItem[],
	songs: [] as SongItem[],
	loading: false,
	scanned: false,
	error: null as string | null
});

/**
 * Music that is no longer on disk, from a scan or from a play attempt that found nothing there.
 * Everything holding those ids drops them in the same tick: the Local tab's lists, the Shortcuts
 * grid, sidebar pins, recents. Nothing waits for a refetch, and nothing is left to fail later.
 */
export function forgetLocal(removed: string[]) {
	if (!removed.length) return;
	const gone = new Set(removed);
	local.songs = local.songs.filter((s) => !gone.has(s.video_id));
	local.albums = local.albums.filter((a) => !gone.has(a.id));
	local.artists = local.artists.filter((a) => !gone.has(a.id));
	const dropped = pl.forgetIds(personal, removed);
	savePersonal();
	if (dropped)
		toast(
			dropped === 1
				? t('toasts.shortcuts_dropped_one')
				: t('toasts.shortcuts_dropped', { count: dropped })
		);
}

/** Take a scan result: replace the library, then prune whatever it reports as gone. */
function applyLocal(lib: api.LocalLibrary) {
	local.folders = lib.folders;
	local.albums = lib.albums;
	local.artists = lib.artists;
	local.songs = lib.songs;
	local.scanned = true;
	local.error = null;
	forgetLocal(lib.removed);
}

async function runLocal(call: () => Promise<api.LocalLibrary>) {
	local.loading = true;
	try {
		applyLocal(await call());
	} catch (e) {
		local.error = String(e);
	} finally {
		local.loading = false;
	}
}

/** No-op while a scan is already running: the startup scan and opening the Local tab overlap. */
export const scanLocal = () =>
	local.loading ? Promise.resolve() : runLocal(api.getLocalLibrary);
export const addLocalFolder = (path: string) => runLocal(() => api.addLocalFolder(path));
export const removeLocalFolder = (path: string) => runLocal(() => api.removeLocalFolder(path));

// --- Blocked artists (Rust blocked.rs, plan 046) -----------------------------------------------
// Rust owns the list: every mutator hands back the whole thing and we assign it, so there is no
// second copy to keep in sync. Loaded at startup because the toast copy and the settings pane both
// read it, not just whoever opens Settings.

export const blocked = $state({ artists: [] as api.BlockedArtist[] });

export const loadBlocked = () =>
	api.getBlockedArtists()
		.then((l) => (blocked.artists = l))
		.catch(() => {});

/** Block an artist. Rust also drops their upcoming tracks and skips off them if one is playing. */
export async function blockArtist(id: string | undefined, name: string) {
	try {
		blocked.artists = await api.blockArtist(id, name);
		toast(t('toasts.blocked_artist', { name }));
	} catch (e) {
		toast(String(e));
	}
}

export async function unblockArtist(entry: api.BlockedArtist) {
	try {
		blocked.artists = await api.unblockArtist(entry.id ?? entry.name);
		toast(t('toasts.unblocked_artist', { name: entry.name }));
	} catch (e) {
		toast(String(e));
	}
}
