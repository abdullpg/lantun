// Likes, dislikes and the song library.

import * as api from '../../api';
import type { Rating, SongItem } from '../../api';
import { t } from '../../i18n.svelte';
import { LIBRARY_SONGS_KEY, invalidateCached } from '../../library/pagecache';
import { noteSavedIn, noteUnsavedFrom, savedIn } from './library.svelte';
import { playback } from './now.svelte';
import { auth } from './session.svelte';
import { toast } from './toasts.svelte';

// Rating state that outlives one row. A song's `rating` is a snapshot from whenever its page was
// fetched, and the same song shows up in several places at once (a list row, its ⋯ menu, the player
// bar). One override map keyed by videoId keeps them all telling the same story; the current track
// stays owned by `playback.rating`, which the Rust side reseeds on every track change.
export const ratings = $state<Record<string, Rating>>({});

/** Overrides only: a dropped entry falls back to whatever the row was fetched with, which is right.
 *  So a hard clear on overflow is enough (the shape `artcolor.ts` uses) and there is no need for
 *  real LRU book-keeping: past MAX_OVERRIDES entries the whole map goes. */
const MAX_OVERRIDES = 500;
export function capOverrides(map: Record<string, unknown>): void {
	if (Object.keys(map).length > MAX_OVERRIDES) for (const k in map) delete map[k];
}

export function ratingOf(song: SongItem): Rating {
	if (playback.now?.videoId === song.video_id) return playback.rating;
	// The saved-in index is the fallback, not an override: a `search` response carries no
	// `likeStatus` on any row (live-checked 2026-08-28), so without it every search result drew
	// itself unrated. A row that does state its rating still wins, since it is fresher than a
	// crawl up to six hours old.
	return (
		ratings[song.video_id] ??
		song.rating ??
		(savedIn.map[song.video_id]?.includes(api.LIKED_MUSIC_ID) ? 'like' : 'indifferent')
	);
}

export const isLiked = (song: SongItem): boolean => ratingOf(song) === 'like';

/** Rate whatever is playing. Thin wrapper so the player bar and the mini player share one
 *  implementation (and one optimistic path) with every list row. */
export function toggleNowPlayingRating(want: 'like' | 'dislike' = 'like'): Promise<void> {
	const n = playback.now;
	if (!n) return Promise.resolve();
	return toggleRating({ video_id: n.videoId, title: n.title, artists: n.artists }, want);
}

// A function, not a const map: a map built at module load freezes whatever language was active
// then, and the language can be changed without a reload.
const rated = (r: Rating) =>
	t(r === 'like' ? 'toasts.liked' : r === 'dislike' ? 'toasts.disliked' : 'toasts.rating_removed');

/** Optimistic rating change, reverted if YouTube rejects it. `msg` overrides the toast, for the
 *  callers that clear a like by another name (out of Library ▸ Songs, which is that same list). */
async function rate(song: SongItem, next: Rating, msg?: string) {
	if (ratingOf(song) === next) return;
	try {
		await setRating(song, next);
		toast.success(msg ?? rated(next));
	} catch (e) {
		toast.error(String(e));
	}
}

/**
 * The rating write and everything that has to move with it: the override every list and ⋯ menu
 * reads, the player bar's own rating, the saved-in index and the Library ▸ Songs cache. A caller
 * that skips this (the playlist page's unlike, which is a removal to the user) leaves the rest of
 * the UI showing the old answer until a reload.
 *
 * Throws whatever the write threw, with the override already put back, so a caller removing
 * several rows can tell which ones survived. It toasts nothing: that is the caller's, because one
 * toast per row is not a bulk removal.
 */
export async function setRating(song: SongItem, next: Rating): Promise<void> {
	const prev = ratingOf(song);
	// Asked afresh each time: the write is a network wait, long enough for the song to change.
	const isNow = () => playback.now?.videoId === song.video_id;
	ratings[song.video_id] = next;
	capOverrides(ratings);
	if (isNow()) playback.rating = next;
	try {
		await api.rate(song.video_id, next);
	} catch (e) {
		ratings[song.video_id] = prev;
		if (isNow()) playback.rating = prev;
		throw e;
	}
	// Keep the index in step: it outlives this override on a reload, and the crawl that would
	// otherwise correct it runs at most every six hours.
	if (next === 'like') noteSavedIn(api.LIKED_MUSIC_ID, [song.video_id]);
	else noteUnsavedFrom(api.LIKED_MUSIC_ID, song.video_id);
	// Library ▸ Songs *is* the liked-videos browse, and its tab paints from the cache without
	// revalidating, so a like from anywhere else has to drop it or the row is missing for 5 min.
	invalidateCached(LIBRARY_SONGS_KEY);
	if (next === 'dislike') dropDisliked(song.video_id);
}

/** A disliked track shouldn't keep playing, or sit waiting to. Skip it if it's playing, and drop
 *  every upcoming copy of it from the queue (back to front, so the indices stay valid).
 *  Already-played entries stay: the history is what happened, not what you'd pick again. */
async function dropDisliked(videoId: string) {
	// Removals first, and only above the playing row, so `currentIndex` never shifts under us and
	// the skip lands on a track that survived. Sequential: each one renumbers the backend's queue.
	// The queue is read again at every step: a skip or a reorder can land during an await.
	for (let i = playback.queue.items.length - 1; i > playback.queue.currentIndex; i--) {
		if (playback.queue.items[i]?.video_id === videoId) await api.removeFromQueue(i).catch(() => {});
	}
	if (playback.now?.videoId === videoId) api.nextTrack().catch((e) => toast.error(String(e)));
}

// Library membership for songs, overriding what the row was fetched with — the same trick as
// `ratings` above and for the same reason: one song shows up in a list, its ⋯ menu and the queue at
// once, and all three have to agree the moment one of them writes.
const songLibrary = $state<Record<string, boolean>>({});

type LibraryToggle = NonNullable<SongItem['library']>;

// The toggle for songs whose row came without one, fetched when their menu opens (#680): a search
// row comes from an anonymous request and has no account to carry one for, and neither do home
// and artist cards. `null` once YouTube answered without one. Keyed by account as well, since the
// tokens are the account's.
const lookedUp = $state<Record<string, LibraryToggle | null>>({});
const lookingUp = $state<Record<string, true>>({});
const lookupKey = (song: SongItem) => `${auth.epoch}:${song.video_id}`;

/** The row's own toggle, or one looked up for it. */
function libraryOf(song: SongItem): LibraryToggle | undefined {
	return song.library ?? lookedUp[lookupKey(song)] ?? undefined;
}

/**
 * Fetch the toggle for a song whose row had none: one signed-in `/next` for the song, whose row for
 * it carries the same menu as a playlist row. Videos are skipped, since YouTube gives no video one
 * (0 of 50 radio rows, live-checked 2026-11-16), and so is anything without an account to save to.
 * A failed lookup is not recorded, so the next open asks again.
 */
export async function lookUpSongLibrary(song: SongItem): Promise<void> {
	const k = lookupKey(song);
	if (song.library || song.is_video || song.is_upload || api.isLocalId(song.video_id)) return;
	if (!auth.account?.signedIn || k in lookedUp || lookingUp[k]) return;
	lookingUp[k] = true;
	try {
		lookedUp[k] = (await api.song(song.video_id)).library ?? null;
		capOverrides(lookedUp);
	} catch {
		// Unrecorded: see above.
	} finally {
		delete lookingUp[k];
	}
}

/** A lookup for this song is in flight: the menu holds the item's place meanwhile. */
export function songLibraryPending(song: SongItem): boolean {
	return !!lookingUp[lookupKey(song)];
}

/** The token for the direction this song can move in, if the row carried one. A menu that offered
 *  only one way (see `LibraryToggle`) runs out after that one write, and the row hides the action
 *  until the list is fetched again — better than a button that answers "token expired". */
export function songLibraryToken(song: SongItem): string | undefined {
	const library = libraryOf(song);
	return inSongLibrary(song) ? library?.remove_token : library?.add_token;
}

/**
 * How a row in Library ▸ Songs can be taken back out, if it can at all.
 *
 * `token` when YouTube sent one with the row, which is the individually-saved case. Otherwise a
 * like is what put the song in that list (it browses `FEmusic_liked_videos`), so clearing the like
 * is the removal. A song that is only there because its album is saved has neither, and gets no
 * option: YouTube sends those rows without a menu, which is its own way of saying the album is
 * what holds them.
 */
export function songLibraryRemoval(song: SongItem): 'token' | 'like' | undefined {
	if (song.library?.remove_token) return 'token';
	return isLiked(song) ? 'like' : undefined;
}

/** Take a song out of Library ▸ Songs by whichever route it has. Answers whether it worked, so the
 *  list only drops the row on success. Toasts either way. */
export async function removeSongFromLibrary(song: SongItem): Promise<boolean> {
	const how = songLibraryRemoval(song);
	if (!how) return false;
	if (how === 'like') {
		await rate(song, 'indifferent', t('toasts.removed_from_library'));
		return ratingOf(song) !== 'like';
	}
	try {
		await api.setSongSaved(song.library!.remove_token!);
		songLibrary[song.video_id] = false;
		capOverrides(songLibrary);
		toast.success(t('toasts.removed_from_library'));
		return true;
	} catch (e) {
		toast.error(String(e));
		return false;
	}
}

/** In Library ▸ Songs? The row's own menu is the fallback; a write in this session wins. */
export function inSongLibrary(song: SongItem): boolean {
	return songLibrary[song.video_id] ?? libraryOf(song)?.in_library ?? false;
}

/**
 * Add a song to the library, or take it out. Nothing to do with the rating: Library ▸ Songs and
 * Liked Music are separate lists, and this write is a feedback token minted on the row itself, so
 * only songs YouTube sent a menu with can offer it (`song.library`).
 */
export async function toggleSongLibrary(song: SongItem): Promise<void> {
	const next = !inSongLibrary(song);
	const token = songLibraryToken(song);
	if (!token) return;
	songLibrary[song.video_id] = next; // optimistic
	capOverrides(songLibrary);
	try {
		await api.setSongSaved(token);
		invalidateCached(LIBRARY_SONGS_KEY); // the tab paints from cache; this changed what's in it
		toast.success(next ? t('library.saved_to_library') : t('toasts.removed_from_library'));
	} catch (e) {
		delete songLibrary[song.video_id];
		toast.error(String(e));
	}
}

/** Click the rating you already have to clear it, the way YouTube Music's own buttons work.
 *  One call either way: YouTube's states are exclusive, so a dislike un-likes on its own. */
export function toggleRating(song: SongItem, want: 'like' | 'dislike') {
	return rate(song, ratingOf(song) === want ? 'indifferent' : want);
}

/** Drop every account-scoped rating and song-library override on sign-out or account switch. */
export function resetRatingsForAccount(): void {
	for (const k in ratings) delete ratings[k];
	for (const k in songLibrary) delete songLibrary[k];
	for (const k in lookedUp) delete lookedUp[k];
	for (const k in lookingUp) delete lookingUp[k];
	playback.rating = 'indifferent';
}