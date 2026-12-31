// The library and which playlists hold a song.

import * as api from '../../api';
import * as pl from '../../library/personal';
import type { BrowseItem } from '../../api';
import { t } from '../../i18n.svelte';
import { isUnreachable } from '../../system/neterr';
import { whenBackOnline } from '../../system/reconnect';
import { personal, savePersonal } from './home.svelte';
import { auth } from './session.svelte';

// The signed-in user's library (playlists + liked), shared by the sidebar list and the Library page
// so a create reflects in both instantly (context/11 UI contract, optimistic updates).
export const library = $state({
	items: [] as BrowseItem[],
	loaded: false,
	loading: false,
	error: null as string | null,
	// Saved albums and artists. Only the Library page renders them, but they live here rather than in
	// that page's local state so leaving and coming back paints the cached grid instead of a skeleton
	// while the requests go out again.
	albums: [] as BrowseItem[],
	artists: [] as BrowseItem[],
	// Artists ▸ Subscriptions. `artists` is the artists behind your songs, which is a different list.
	subscriptions: [] as BrowseItem[],
	extrasLoaded: false,
	extrasLoading: false,
	extrasError: null as string | null,
	// Uploads ▸ Albums. Loaded only when that tab is opened, since most accounts have none.
	uploadAlbums: [] as BrowseItem[],
	uploadAlbumsLoaded: false,
	uploadAlbumsLoading: false,
	uploadAlbumsError: null as string | null
});

// Account switches can happen while a library request is still in flight. A generation lets the
// old response finish harmlessly instead of overwriting the newly selected channel's data.
let libraryGeneration = 0;
export const libraryGen = () => libraryGeneration;

export function resetLibraryForAccount() {
	libraryGeneration++;
	library.items = [];
	savedIn.map = {};
	savedIn.readOnly = [];
	library.loaded = false;
	library.loading = false;
	library.error = null;
	library.albums = [];
	library.artists = [];
	library.subscriptions = [];
	library.extrasLoaded = false;
	library.extrasLoading = false;
	library.extrasError = null;
	library.uploadAlbums = [];
	library.uploadAlbumsLoaded = false;
	library.uploadAlbumsLoading = false;
	library.uploadAlbumsError = null;
}

/** Fetch the library once (or force a refresh). No-op while a load is in flight. */
export async function loadLibrary(force = false) {
	if (library.loading || (library.loaded && !force)) return;
	const generation = libraryGeneration;
	library.loading = true;
	library.error = null;
	try {
		const items = await api.getLibrary();
		if (generation !== libraryGeneration) return;
		library.items = items;
		library.loaded = true;
	} catch (e) {
		if (generation !== libraryGeneration) return;
		library.error = String(e);
		// Run at startup, often before the network is up: without this the sidebar keeps only the
		// local playlists until something else asks again (#483).
		if (isUnreachable(String(e)))
			whenBackOnline(() => generation === libraryGeneration && loadLibrary());
		// The account's half failed (offline, most likely), and the playlists on this machine need
		// no network: show them anyway rather than an empty sidebar.
		void refreshLocalPlaylists();
	} finally {
		if (generation === libraryGeneration) library.loading = false;
	}
}

/** Saved albums, artists and subscriptions, same caching rules as `loadLibrary`. */
export async function loadLibraryExtras(force = false) {
	if (library.extrasLoading || (library.extrasLoaded && !force)) return;
	const generation = libraryGeneration;
	library.extrasLoading = true;
	library.extrasError = null;
	try {
		const [albums, artists, subscriptions] = await Promise.all([
			api.getLibraryAlbums(),
			api.getLibraryArtists(),
			api.getLibrarySubscriptions()
		]);
		if (generation !== libraryGeneration) return;
		library.albums = albums;
		library.artists = artists;
		library.subscriptions = subscriptions;
		library.extrasLoaded = true;
	} catch (e) {
		if (generation !== libraryGeneration) return;
		library.extrasError = String(e);
		if (isUnreachable(String(e)))
			whenBackOnline(() => generation === libraryGeneration && loadLibraryExtras());
	} finally {
		if (generation === libraryGeneration) library.extrasLoading = false;
	}
}

/** The user's own uploaded albums, same caching rules as `loadLibrary`. */
export async function loadUploadAlbums(force = false) {
	if (library.uploadAlbumsLoading || (library.uploadAlbumsLoaded && !force)) return;
	const generation = libraryGeneration;
	library.uploadAlbumsLoading = true;
	library.uploadAlbumsError = null;
	try {
		const albums = await api.getUploadAlbums();
		if (generation !== libraryGeneration) return;
		library.uploadAlbums = albums;
		library.uploadAlbumsLoaded = true;
	} catch (e) {
		if (generation === libraryGeneration) library.uploadAlbumsError = String(e);
	} finally {
		if (generation === libraryGeneration) library.uploadAlbumsLoading = false;
	}
}

/**
 * Create a playlist and put it in the library straight away, so every view has it. `local` keeps
 * it on this machine (#251), which is the only kind there is while signed out. Answers the new
 * library row, for a caller that goes on to add songs to it.
 */
export async function createLibraryPlaylist(title: string, local: boolean): Promise<BrowseItem> {
	const id = await api.createPlaylist(title, local);
	if (local) {
		// SQLite already has it, so read the real row back rather than guessing at one.
		await refreshLocalPlaylists();
		return (
			library.items.find((i) => i.id === id) ?? {
				kind: 'playlist',
				id,
				title,
				subtitle: t('library.local_playlist_subtitle', { count: 0 })
			}
		);
	}
	// YouTube's library browse is eventually-consistent and won't include a brand-new playlist for a
	// few seconds, so surface it immediately instead of refetching.
	const browseId = id.startsWith('VL') ? id : `VL${id}`;
	// The owner line in YouTube's own format ("<owner> • N tracks"), because that is what
	// `ownedByUser` reads to know this one is yours before the library reloads and says so itself.
	const subtitle = auth.account?.name ? `${auth.account.name} \u2022 0 tracks` : undefined;
	const item: BrowseItem = { kind: 'playlist', id: browseId, title, subtitle };
	library.items = [item, ...library.items];
	return item;
}

/**
 * Re-read the playlists on this machine into the library list, after anything that changed one
 * (its count and its artwork follow the tracks). One SQLite read, so this is cheaper and more
 * honest than patching a subtitle. They sit right after On Repeat, where `get_library` puts them.
 */
export async function refreshLocalPlaylists(): Promise<void> {
	let local: BrowseItem[];
	try {
		local = await api.getLocalPlaylists();
	} catch {
		return;
	}
	const rest = library.items.filter((i) => !api.isLocalPlaylist(i.id));
	const at = rest[0]?.id === api.ON_REPEAT_ID ? 1 : 0;
	library.items = [...rest.slice(0, at), ...local, ...rest.slice(at)];
}

/** Optimistically apply an edit to a library playlist's row (sidebar + Library grid), so a rename
 *  or a new cover shows up everywhere without a refetch. */
export function patchLibraryPlaylist(playlistId: string, patch: Partial<BrowseItem>) {
	library.items = library.items.map((it) => (it.id === playlistId ? { ...it, ...patch } : it));
}

/**
 * A playlist was deleted: out of the library, the Shortcuts grid, the pins and the recents, and out
 * of the saved-in index, so nothing is left pointing at a page that no longer opens.
 */
export function forgetPlaylist(playlistId: string) {
	library.items = library.items.filter((i) => i.id !== playlistId);
	for (const [videoId, ids] of Object.entries(savedIn.map)) {
		if (ids.includes(playlistId)) savedIn.map[videoId] = ids.filter((id) => id !== playlistId);
	}
	pl.forgetIds(personal, [playlistId]);
	savePersonal();
}

/** Optimistically bump the "N tracks" count in a library playlist's subtitle (sidebar + Library). */
export function bumpLibraryTrackCount(playlistId: string, delta: number) {
	// Ours to count exactly, in the UI's own words: re-read it rather than edit YouTube's text.
	if (api.isLocalPlaylist(playlistId)) {
		void refreshLocalPlaylists();
		return;
	}
	library.items = library.items.map((it) => {
		if (it.id !== playlistId || !it.subtitle) return it;
		// YouTube writes the count in the UI's language ("6 tracks", "12 композицій", "트랙 6개"), so
		// bump the last number and leave the words alone. English is the one plural we can fix up.
		const subtitle = it.subtitle
			.replace(/\d(?:[\d,.\s]*\d)?(?=\D*$)/, (m) =>
				Math.max(0, parseInt(m.replace(/\D/g, ''), 10) + delta).toLocaleString()
			)
			.replace(/\b([\d,]+) tracks?$/, (_, n) => `${n} track${n === '1' ? '' : 's'}`);
		return { ...it, subtitle };
	});
}

// --- Saved-in-playlists index (Rust commands::playlist_index) ---------------------------------

/**
 * videoId → the ids of your own playlists holding it, mirrored from SQLite. Track rows read it to
 * draw the "saved" checkmark, so every add and remove patches it in place: waiting for the next
 * crawl would leave the row lying about a playlist the user just put it in.
 */
export const savedIn = $state({
	map: {} as Record<string, string[]>,
	/** Library playlists the crawl found you can't edit, which the add-to-playlist picker hides. */
	readOnly: [] as string[]
});

/**
 * The playlists holding `videoId`, in library order. Resolved against `library.items` rather than
 * carrying titles of its own, so a playlist deleted or unsaved anywhere stops being named here the
 * moment the library list drops it.
 */
export function savedPlaylists(videoId: string): BrowseItem[] {
	const ids = savedIn.map[videoId];
	if (!ids?.length) return [];
	// Liked Music is indexed (it is what fills the heart on a search row) but never named here:
	// the thumbs-up next to the chip already says it.
	const holding = new Set(ids.filter((id) => id !== api.LIKED_MUSIC_ID));
	return library.items.filter((it) => holding.has(it.id));
}

// Module-level, so the whole list shares one answer: a per-row `Object.keys` over a five-figure
// map would be paid a thousand times a paint.
const indexHasAnything = $derived(Object.keys(savedIn.map).length > 0);

/** Whether anything is indexed at all, which is what decides if a row reserves the mark's slot. */
export const anySaved = () => indexHasAnything;

/**
 * Load the index: the stored one first so rows mark up immediately, then whatever a refresh crawl
 * turns up. Generation-guarded like the library itself, so an account switch mid-flight can't
 * paint the previous channel's playlists.
 */
export async function loadSavedIndex() {
	const generation = libraryGeneration;
	const apply = (map: Record<string, string[]>) => {
		if (generation === libraryGeneration) savedIn.map = map;
	};
	// Before the crawl as well as after: a stale index can take a while to re-walk, and the stored
	// list is right for every playlist that hasn't changed hands since.
	const applyReadOnly = () =>
		api
			.readonlyPlaylists()
			.then((ids) => {
				if (generation === libraryGeneration) savedIn.readOnly = ids;
			})
			.catch(() => {});
	await applyReadOnly();
	await api
		.playlistIndex()
		.then(apply)
		.catch(() => {});
	await api
		.syncPlaylistIndex()
		.then(apply)
		.catch(() => {});
	await applyReadOnly();
}

/** Every one of `videoIds` is now in `playlistId`, refused duplicates included: YouTube saying the
 *  playlist already holds a track is the same fact the mark shows. */
export function noteSavedIn(playlistId: string, videoIds: string[]) {
	for (const videoId of videoIds) {
		const ids = savedIn.map[videoId] ?? [];
		if (!ids.includes(playlistId)) savedIn.map[videoId] = [...ids, playlistId];
	}
}

export function noteUnsavedFrom(playlistId: string, videoId: string) {
	const ids = savedIn.map[videoId];
	if (ids?.includes(playlistId)) savedIn.map[videoId] = ids.filter((id) => id !== playlistId);
}