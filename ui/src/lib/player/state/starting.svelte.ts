// Starting a song, a list or a radio.

import * as api from '../../api';
import * as pl from '../../library/personal';
import type { BrowseItem, SongItem } from '../../api';
import { t } from '../../i18n.svelte';
import { lt } from '../../integrations/lt.svelte';
import { personal, savePersonal } from './home.svelte';
import { playback } from './now.svelte';
import { openPlayer } from './session.svelte';
import { toast } from './toasts.svelte';

/**
 * A play's source, until the queue it starts arrives. The sidebar sorts by last played and marks
 * the playing playlist off the queue (#646); recorded at the click, the row jumped to the top a
 * second or more before it turned the accent colour, since Rust sends the queue once the first
 * track has resolved. Recorded when that queue lands, both happen in the same update.
 */
let pendingRecent: { source: BrowseItem; sourceId: string } | null = null;

const pictureAsked = new Set<string>();
/** A recent artist stored with no picture gets theirs, once a session. */
export function fillArtistPicture(id: string): void {
	if (pictureAsked.has(id) || !personal.recent[id] || id.startsWith('local')) return;
	pictureAsked.add(id);
	api
		.getArtist(id)
		.then((a) => {
			const picture = a.avatar ?? a.thumbnail;
			const row = personal.recent[id];
			if (!picture || !row || row.thumbnail) return;
			row.thumbnail = picture;
			savePersonal();
		})
		.catch(() => pictureAsked.delete(id));
}

export function landRecent(sourceId?: string | null) {
	if (!pendingRecent || sourceId !== pendingRecent.sourceId) return;
	pl.noteRecent(personal, pendingRecent.source);
	pendingRecent = null;
	savePersonal();
}

/**
 * Play a playlist/album/artist and record that it was played, which is what sorts the sidebar and
 * seeds Shortcuts. Every "play these tracks from somewhere" call site goes through this.
 * `sourceId` (playlist/album pages only) points autoplay at that context's radio.
 * `continuation` (the playlist page's next-page token) hands the rest of a long playlist to the
 * backend to walk in the background, so playback starts on the tracks already loaded.
 */
export function playFrom(
	source: BrowseItem,
	items: SongItem[],
	start: number | null,
	sourceId?: string,
	shuffle?: boolean,
	continuation?: string,
	dynamic?: boolean
) {
	// No source id (On Repeat) or the queue already playing from it: no queue change to wait for.
	if (!sourceId || playback.queue.sourceId === sourceId) {
		pendingRecent = null;
		pl.noteRecent(personal, source);
	} else pendingRecent = { source, sourceId };
	pl.touchPick(personal, source.id);
	savePersonal();
	openPlayer();
	return api.playPlaylist(items, start, sourceId, source.title, shuffle, continuation, dynamic);
}

/**
 * A playlist or album page's shuffle menu pick. While the queue plays that page, the mode changes
 * in place and the song carries on (picking the mode it's already in is a no-op, like any radio
 * choice); otherwise the page starts, shuffled in that mode.
 */
export async function shuffleFrom(
	mode: 'on' | 'dynamic',
	source: BrowseItem,
	items: SongItem[],
	sourceId: string | undefined,
	continuation?: string
) {
	const current = shuffleModeFor(sourceId);
	if (current === mode) return;
	if (current !== null) return api.setShuffle(mode);
	return playFrom(source, items, null, sourceId, true, continuation, mode === 'dynamic');
}

/** The queue plays this page: started from it, and autoplay hasn't moved on past its end (#646). */
export function playingFrom(sourceId: string | null | undefined): boolean {
	const q = playback.queue;
	const current = q.items[q.currentIndex];
	return !!sourceId && !!current && !current.autoplay && q.sourceId === sourceId;
}

/** The shuffle mode the queue plays this page in, or null when it isn't the one playing. */
export function shuffleModeFor(sourceId: string | null | undefined): 'off' | 'on' | 'dynamic' | null {
	if (!playingFrom(sourceId)) return null;
	const q = playback.queue;
	return q.shuffle ? (q.dynamic ? 'dynamic' : 'on') : 'off';
}

/**
 * "Play next" / "Add to queue" from any surface (song menus, card menus, page headers). One
 * implementation so the wording is the same everywhere. Guests get their toast from the session
 * flow instead ("Added to the session queue."), so this one stays quiet for them.
 */
export async function enqueue(
	items: SongItem[],
	next: boolean,
	from?: string,
	continuation?: string
) {
	if (!items.length) return;
	try {
		// A "Play next" block is capped at the tracks the page has loaded: shoving 5000 in front of
		// what's playing isn't what anyone means by "next". "Add to queue" walks the rest.
		await (next ? api.playNext(items, from) : api.addToQueue(items, from, continuation));
	} catch (e) {
		toast.error(String(e));
		return;
	}
	if (lt.role === 'guest') return;
	const n = items.length;
	if (next)
		toast.success(n === 1 ? t('toasts.playing_next_one') : t('toasts.playing_next', { count: n }));
	else
		toast.success(
			n === 1 ? t('toasts.added_to_queue_one') : t('toasts.added_to_queue', { count: n })
		);
}

/**
 * Start a radio from any surface (song menus, card menus, page headers). One implementation so the
 * feedback is the same everywhere: radio is a network round trip before anything audibly happens,
 * so it says so up front rather than looking like the click was swallowed.
 */
export async function startRadio(
	kind: 'song' | 'artist' | 'album' | 'playlist',
	id: string,
	name?: string,
	start?: number
) {
	toast(t('toasts.starting_radio'));
	openPlayer();
	try {
		await api.startRadio(kind, id, name, start);
	} catch (e) {
		toast.error(String(e));
	}
}
