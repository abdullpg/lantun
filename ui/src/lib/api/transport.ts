// Search, play, queue, seek and volume commands.

import type { BrowseItem, RepeatMode, SearchResults, SearchSuggestions, SongItem } from './types';
import { invoke } from '@tauri-apps/api/core';

// --- commands (context/11) -----------------------------------------------------------------
// `recordHistory` is true only for a query the user submitted: a signed-in search is written to the
// account's YouTube search history, so a typeahead preview must stay anonymous (#203).
export const search = (query: string, recordHistory = false) =>
	invoke<SongItem[]>('search', { query, recordHistory });
/** Songs on this machine matching the query, for when YouTube can't be reached. */
export const searchOffline = (query: string) => invoke<SongItem[]>('search_offline', { query });
/** A song as Deezer or Apple lists it (`search_catalogs`). */
export interface CatalogHit {
	source: 'deezer' | 'apple';
	title: string;
	artists: string;
	duration_secs: number | null;
	cover: string | null;
	url: string;
}
export const searchCatalogs = (query: string) => invoke<CatalogHit[]>('search_catalogs', { query });
export interface LyricHit {
	song: SongItem;
	line: string;
	translation: string | null;
	/** Seconds into the song where the line is sung; null for unsynced lyrics. */
	start: number | null;
}
/** Songs whose cached lyrics hold the query, one hit each. `playableOnly` for offline. */
export const searchLyrics = (query: string, playableOnly: boolean) =>
	invoke<LyricHit[]>('search_lyrics', { query, playableOnly });
/** Video uploads only: covers, live sets and remixes with no official release. Empty when the
 *  "hide music videos" setting is on. */
export const searchVideos = (query: string) => invoke<SongItem[]>('search_videos', { query });
/** One song or video by id, title and art included (a pasted YouTube link). */
export const song = (videoId: string) => invoke<SongItem>('song', { videoId });
/** Unfiltered search → categorized sections. */
export const searchAll = (query: string, recordHistory = false) =>
	invoke<SearchResults>('search_all', { query, recordHistory });
/** The typeahead. Signed in, yet never written to search history: it's the request YTM's own
 *  search box sends on every keystroke. */
export const searchSuggestions = (query: string) =>
	invoke<SearchSuggestions>('search_suggestions', { query });
/** Filtered "Show more" card search for one category (albums / artists / playlists). */
export const searchCards = (query: string, category: 'albums' | 'artists' | 'playlists') =>
	invoke<BrowseItem[]>('search_cards', { query, category });
/** `start` (seconds) opens the track that far in, for a lyric search hit. */
export const play = (item: SongItem, start?: number) => invoke<void>('play', { item, start });
/** `start` (seconds) opens the track that far in, for a timecode link. */
export const playIndex = (index: number, start?: number) =>
	invoke<void>('play_index', { index, start });
/** Play the current track's `counterpart` from the same position. Resolves once it plays. */
export const switchVersion = () => invoke<void>('switch_version');
/** Remove an upcoming track from the queue (a guest's goes to the host if the room allows it). */
export const removeFromQueue = (index: number) => invoke<void>('remove_from_queue', { index });
/** Drag-to-reorder: move the upcoming queue item at `from` to index `to` (both past the playing
 * track — the history and the playing row don't move). */
export const moveInQueue = (from: number, to: number) =>
	invoke<void>('move_in_queue', { from, to });
/**
 * "Play next": insert tracks right behind the playing one, behind any earlier "Play next" adds.
 * `from` is the album/playlist they came from.
 */
export const playNext = (items: SongItem[], from?: string) =>
	invoke<void>('play_next', { items, from });
/**
 * "Add to queue": the tracks go at the tail of the queue, behind the rest of the playing album or
 * playlist and anything added before, ahead of autoplay (#369). On a radio they go ahead of the
 * generated tracks instead. `continuation` is the source page's next-page token: the backend walks
 * the rest of a long playlist into the queue in the background.
 */
export const addToQueue = (items: SongItem[], from?: string, continuation?: string) =>
	invoke<void>('add_to_queue', { items, from, continuation });
/** Clear every upcoming track added by hand, with Play next or Add to queue. */
export const clearQueued = () => invoke<void>('clear_queued');
let wentBackAt = 0;
/** The song arriving now was asked for with Previous, so the covers move the other way. */
export const cameBack = () => Date.now() - wentBackAt < 4000;
export const nextTrack = () => ((wentBackAt = 0), invoke<void>('next_track'));
export const prevTrack = () => ((wentBackAt = Date.now()), invoke<void>('prev_track'));
/** Put back the queue a click replaced, at the track and position it was left at. Previous does
 *  this too, but only from the top of a track. */
export const backToPrevious = () => invoke<void>('back_to_previous');
export const toggleShuffle = () => invoke<void>('toggle_shuffle');
/** Set the playing queue's shuffle outright (the page shuffle menu), rather than cycling it. */
export const setShuffle = (mode: 'off' | 'on' | 'dynamic') => invoke<void>('set_shuffle', { mode });
export const setRepeat = (mode: RepeatMode) => invoke<void>('set_repeat', { mode });
export const togglePause = () => invoke<void>('toggle_pause');
export const seek = (position: number) => invoke<void>('seek', { position });
export const setVolume = (volume: number) => invoke<void>('set_volume', { volume });
export const setKaraoke = (enabled: boolean) => invoke<void>('set_karaoke', { enabled });
