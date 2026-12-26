// Home, albums, artists, moods and starting a list.

import type { AlbumPage, ArtistPage, BrowseItem, HomePage, SongItem } from './types';
import { invoke } from '@tauri-apps/api/core';

// --- browse / library (context/08) ---------------------------------------------------------
/** `params` is a `HomeChip.params` token — omit for the unfiltered feed. */
export const getHome = (params?: string) => invoke<HomePage>('get_home', { params });
/** Home's Live section: broadcasts on air from official artist channels, most watched first (#424). */
export const getLiveNow = () => invoke<BrowseItem[]>('get_live_now');
export const getHomeMore = (token: string) => invoke<HomePage>('get_home_more', { token });
/**
 * `start`: the clicked track index, or `null` for "just play it" (random opener under shuffle).
 * `sourceId`: the page's playlist/album playlist id — makes autoplay continue with that
 * context's radio (omit to fall back to song radio seeded from the queue's last track).
 * `sourceName`: the page title, for the queue panel's "Next from" header.
 * `shuffle`: turn shuffle on for this queue — pass items in their real order, Rust shuffles.
 */
export const playPlaylist = (
	items: SongItem[],
	start: number | null,
	sourceId?: string,
	sourceName?: string,
	shuffle?: boolean,
	continuation?: string,
	/** The page shuffle menu's pick: true for dynamic shuffle, false for plain. Omitted, sticky
	 *  shuffle decides. */
	dynamic?: boolean
) =>
	invoke<void>('play_playlist', { items, start, sourceId, sourceName, shuffle, continuation, dynamic });
/**
 * Start a radio: an endless YouTube-generated queue seeded on this item. `id` is the videoId
 * (song) or browseId/playlistId (everything else) — Rust resolves it to a radio playlist, so the
 * UI never builds one. `name` titles the queue ("<name> Radio").
 *
 * A song radio on the track that's already playing splices in behind it (no re-buffer); every
 * other case replaces the queue. Rejects when YouTube has no radio for the item.
 */
/** `start` (seconds) only applies to a song radio: the seed song opens at that offset. */
export const startRadio = (
	kind: 'song' | 'artist' | 'album' | 'playlist',
	id: string,
	name?: string,
	start?: number
) => invoke<void>('start_radio', { kind, id, name, start });
export const getAlbum = (id: string) => invoke<AlbumPage>('get_album', { id });
export const getArtist = (id: string) => invoke<ArtistPage>('get_artist', { id });
/** Other artists' releases this one is featured on (#456). `songsId` is the page's `topSongsId`. */
export const getArtistAppearsOn = (id: string, songsId: string) =>
	invoke<BrowseItem[]>('get_artist_appears_on', { id, songsId });
/** A Moods & Genres tile. `params` browses `MOODS_CATEGORY_ID` into that mood's playlists. */
export interface Mood {
	title: string;
	params: string;
	/** YouTube's own colour for the tile, `#rrggbb`. */
	color: string;
}
export interface MoodSection {
	title: string;
	items: Mood[];
}
export const MOODS_CATEGORY_ID = 'FEmusic_moods_and_genres_category';
export const getMoods = () => invoke<MoodSection[]>('get_moods');
export const getCharts = () => invoke<HomePage>('get_charts');
/** A cover per tile (the first playlist in its category), keyed by the tile's `params`. */
export const getMoodArt = (params: string[]) =>
	invoke<Record<string, string>>('get_mood_art', { params });
export const getBrowseGrid = (id: string, params?: string) =>
	invoke<BrowseItem[]>('get_browse_grid', { id, params });
