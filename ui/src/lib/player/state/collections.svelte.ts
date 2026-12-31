// Saving albums, artists and playlists, here and on YouTube.

import * as api from '../../api';
import * as pl from '../../library/personal';
import { isCountOnly } from '../../library/trackcount';
import type { BrowseItem } from '../../api';
import { t } from '../../i18n.svelte';
import { personal, savePersonal } from './home.svelte';
import { library, libraryGen, loadLibrary } from './library.svelte';
import { auth } from './session.svelte';
import { toast } from './toasts.svelte';

export const isSaved = (id: string): boolean => pl.isSaved(personal, id);

/** Saved here and pushed to the account: while signed in, unsaving it belongs on the item's page,
 *  where the button knows which write to send. Signed out, this row is the only library there is. */
export const isSynced = (id: string): boolean => pl.isSynced(personal, id);

/**
 * Put one saved card on the account. `known` is the library's playlist grid when the caller already
 * has it. Answers what happened: 'saved', 'already' when YouTube's own copy made it a no-op, or
 * 'unsupported' for a kind YouTube has nothing to save (a song, which lives in Liked Music).
 */
async function pushSaved(
	item: BrowseItem,
	known?: Set<string>
): Promise<'saved' | 'already' | 'unsupported'> {
	if (item.kind === 'album') {
		// YouTube's own answer, so it can't be liked twice. The album's audio playlist is the like
		// target and only its page carries it, which is what this fetch is for.
		const album = await api.getAlbum(item.id);
		if (album.inLibrary) return 'already';
		if (!album.playlistId) throw new Error('no album playlist');
		await api.setAlbumSaved(album.playlistId, true);
	} else if (item.kind === 'artist') {
		// The subscribe button's channel is often not the browseId (#193), and only the artist page
		// carries it. The page also answers "already subscribed", which the library's artist grid
		// can't: it is built from the songs in your library, not from subscriptions.
		const artist = await api.getArtist(item.id);
		if (artist.subscribed) return 'already';
		await api.subscribe(artist.channelId, true);
	} else if (item.kind === 'playlist') {
		// A playlist is liked by its browseId (Rust strips the `VL`), and it lands in the same grid
		// `known` was built from, so a hit there means it is already saved.
		if (known?.has(item.id)) return 'already';
		await api.setAlbumSaved(item.id, true);
	} else {
		return 'unsupported';
	}
	return 'saved';
}

/**
 * Is this card in the library, wherever the library happens to live: saved on this machine, or on
 * the signed-in account. Albums and artists only answer once `loadLibraryExtras` has run, which is
 * why it runs with the library at startup and on sign-in, and again from a menu if that failed.
 *
 * Songs are not here: their library is Liked Music (Library ▸ Songs browses `FEmusic_liked_videos`),
 * so `isLiked` is the answer and TrackMenu uses it.
 */
export function inLibrary(item: BrowseItem): boolean {
	if (pl.isSaved(personal, item.id)) return true;
	if (!auth.account?.signedIn) return false;
	const has = (list: BrowseItem[]) => list.some((i) => i.id === item.id);
	if (item.kind === 'artist') return has(library.artists) || has(library.subscriptions);
	return has(item.kind === 'album' ? library.albums : library.items);
}

/**
 * The menu's "Save to library": the local row always (it is the whole library signed out, and it is
 * what makes the indicator flip everywhere at once), plus the matching write on the account when
 * signed in, flagged `synced` so the Library's sync button has nothing left to push for it.
 */
export async function addToLibrary(item: BrowseItem): Promise<'saved' | 'already'> {
	// Whatever the menu was showing, say so instead of writing again: the card can have landed in
	// the account library from another device since this view was fetched.
	if (inLibrary(item)) return 'already';
	const known = item.kind === 'playlist' ? new Set(library.items.map((i) => i.id)) : undefined;
	pl.toggleSaved(personal, item);
	savePersonal(); // before the write: a rejected push must not lose the local row too
	if (!auth.account?.signedIn) return 'saved';
	const result = await pushSaved(item, known);
	if (result !== 'unsupported') {
		pl.markSynced(personal, [item.id]);
		savePersonal();
	}
	return result === 'already' ? 'already' : 'saved';
}

/**
 * Yours by definition, so there is no "remove from library" to offer: a playlist you made (YTM's
 * library subtitle is "<owner> • N tracks", and on your own it names you), your uploads, Liked
 * Music and the locally-built On Repeat. Everything else in the library got there by being saved,
 * and can be unsaved.
 *
 * ponytail: the owner name, because the grid browse carries no ownership flag (only a playlist's
 * own page does, via `musicEditablePlaylistDetailHeaderRenderer`). If this ever reads wrong, the
 * removal it wrongly offers is a no-op and `loadLibrary(true)` puts the row straight back.
 */
export function ownedByUser(item: BrowseItem): boolean {
	if (item.id === api.LIKED_MUSIC_ID || item.id === api.ON_REPEAT_ID || api.isLocalId(item.id))
		return true;
	if (item.isUpload) return true;
	// Library ▸ Artists is built from your songs, so an artist there has no write that takes it out.
	// A subscription can be undone, and so can a save from here (a menu's save, the page's Subscribe).
	if (item.kind === 'artist')
		return !pl.isSaved(personal, item.id) && !library.subscriptions.some((i) => i.id === item.id);
	if (item.kind !== 'playlist') return false;
	const me = auth.account?.name?.trim();
	if (!me) return false;
	// The library's own row wins: a card from a home shelf carries a different subtitle. It names
	// no owner on some playlists of your own, and removing one of those is refused (403).
	const row = library.items.find((i) => i.id === item.id);
	if (row && isCountOnly(row.subtitle)) return true;
	return ((row ?? item).subtitle ?? '').split('\u2022')[0].trim() === me;
}

/**
 * Take a card back out of the library: the local row, and the account's own copy when signed in
 * (an album's like, an artist's subscription, a saved playlist's like). Optimistic, like every
 * other library write here, and reverted if YouTube says no. Not for the kinds `ownedByUser`
 * covers, which have nothing to undo.
 */
export async function removeFromLibrary(item: BrowseItem): Promise<void> {
	const wasSaved = pl.isSaved(personal, item.id);
	if (wasSaved) {
		pl.toggleSaved(personal, item);
		savePersonal();
	}
	if (!auth.account?.signedIn) return;
	// Not `library.artists`: an unsubscribe doesn't take an artist's songs out of the library.
	const generation = libraryGen();
	const removed = (['items', 'albums', 'subscriptions'] as const).map((key) => {
		const at = library[key].findIndex((i) => i.id === item.id);
		return { key, at, row: library[key][at] };
	});
	for (const { key } of removed) library[key] = library[key].filter((i) => i.id !== item.id);
	try {
		if (item.kind === 'album') {
			// The like sits on the album's audio playlist, which only its page carries.
			const album = await api.getAlbum(item.id);
			if (album.inLibrary && album.playlistId) await api.setAlbumSaved(album.playlistId, false);
		} else if (item.kind === 'artist') {
			// Same channel lookup as `pushSaved`. Unsubscribing the browseId was a 400 for every
			// artist, and an artist the account never subscribed to has nothing to undo.
			const artist = await api.getArtist(item.id);
			if (artist.subscribed) await api.subscribe(artist.channelId, false);
		} else if (item.kind === 'playlist') {
			await api.setAlbumSaved(item.id, false);
		}
	} catch (e) {
		// Put back only this row: the lists may have changed, or be another account's by now.
		for (const { key, at, row } of generation === libraryGen() ? removed : []) {
			if (!row || library[key].some((i) => i.id === item.id)) continue;
			library[key] = [...library[key].slice(0, at), row, ...library[key].slice(at)];
		}
		if (wasSaved) {
			pl.toggleSaved(personal, item);
			savePersonal();
		}
		throw e;
	}
}

/**
 * Mirror an account-side save into the local library row: the artist page's Subscribe, the album
 * page's Save. Without it a card's ⋯ menu would keep offering "Save to library" for something the
 * account already holds, since the library's artist grid is built from songs, not subscriptions.
 * Flagged `synced`, so the Library's sync button doesn't count it and no menu offers a local-only
 * removal of a row YouTube owns.
 */
export function noteLibrary(item: BrowseItem, saved: boolean) {
	if (saved !== pl.isSaved(personal, item.id)) pl.toggleSaved(personal, item);
	if (saved) pl.markSynced(personal, [item.id]);
	savePersonal();
}

/**
 * Push everything saved on this machine into the signed-in account. The local rows stay put and are
 * only flagged `synced`: they are the whole library again the moment the user signs out, and
 * `mergeSaved` dedupes the two copies into one card while signed in. Sequential, like every other
 * bulk write here (a library is a handful of requests, don't hammer). Anything that fails keeps its
 * flag off, so pressing the button again retries exactly what's left.
 */
export async function syncSavedToYouTube(): Promise<{ synced: number; failed: number }> {
	// Fresh: "is this already in the account" is the whole duplicate check.
	await loadLibrary(true);
	const known = new Set(library.items.map((i) => i.id));
	const done: string[] = [];
	let failed = 0;
	for (const item of pl.unsynced(personal)) {
		try {
			if ((await pushSaved(item, known)) === 'unsupported') continue;
			done.push(item.id);
		} catch {
			failed++;
		}
	}
	if (done.length) {
		pl.markSynced(personal, done);
		savePersonal();
		// No refetch: YouTube's library browse is eventually consistent and won't list a just-liked
		// album for a few seconds (same reason `createLibraryPlaylist` prepends). The local rows are
		// still on screen through `mergeSaved`, so there is nothing to bridge.
	}
	return { synced: done.length, failed };
}

export function togglePin(id: string) {
	const result = pl.togglePin(personal, id);
	if (result === 'full') toast.error(t('toasts.pins_full', { max: pl.MAX_PINS }));
	else savePersonal();
	return result;
}
