// Listening stats and the recap.

import type { SongItem } from './types';
import { invoke } from '@tauri-apps/api/core';

/**
 * videoId → times played, from the local listening history, over the trailing window On Repeat uses
 * (a month). A videoId that isn't in the map has not been played inside the window.
 */
export const getPlayCounts = () => invoke<Record<string, number>>('play_counts');

/** The stats page's lists (#396): times played and seconds heard, inside the window. */
export interface TopSong {
	song: SongItem;
	plays: number;
	secs: number;
}
export interface TopArtist {
	name: string;
	/** Their channel (`UC…`) or a local artist (`LOCALARTIST:…`); null when the credit links none. */
	id: string | null;
	/** The cover of their most-heard song, for when there's no photo. */
	thumbnail: string | null;
	plays: number;
	secs: number;
}
export interface TopAlbum {
	id: string;
	title: string;
	artist: string;
	thumbnail: string | null;
	plays: number;
	secs: number;
}
/** Everything the stats page shows for one window, counted on this device. */
export interface ListeningStats {
	secs: number;
	/** Seconds in the window of the same length just before this one; null for all time. */
	prevSecs: number | null;
	plays: number;
	songs: number;
	/** Songs played for the first time ever inside the window. */
	newSongs: number;
	artists: number;
	/** Seconds per local day (`2026-10-17`), oldest first, days with nothing left out. */
	days: [string, number][];
	/** Seconds per local weekday (0 = Sunday) and hour: `hours[day * 24 + hour]`. */
	hours: number[];
	topSongs: TopSong[];
	topArtists: TopArtist[];
	topAlbums: TopAlbum[];
	/** Artists first ever heard inside the window, most heard first, at most 5. Empty when the
	 *  window takes in the start of the history. `firstAt` is unix secs. */
	newArtists: { name: string; id: string | null; firstAt: number; plays: number; secs: number }[];
	/** The first song heard in the window and when (unix secs). The Recap opens on it. */
	firstSong: { song: SongItem; at: number } | null;
	/** Unix secs of the oldest play on record; null when nothing has been counted yet. */
	firstAt: number | null;
	/** Days in a row with a play, up to today, and the longest run ever. Whole history. */
	streak: number;
	bestStreak: number;
}
/** `since`: unix secs where the window starts, 0 for all time. It ends at `until`, or now. `top`:
 *  how many top songs to answer (10 by default, at most 100). */
/** Songs usually played around this time of day, from this device's history. */
export const songsForHour = () => invoke<SongItem[]>('songs_for_hour');
export const artistListens = (artistId: string) =>
	invoke<{ plays: number; secs: number; top: [SongItem, number][] }>('artist_listens', { artistId });
export const listeningStats = (since: number, until?: number, top?: number) =>
	invoke<ListeningStats>('listening_stats', { since, until, top });
/** The Recap's listening clock: the three songs played most in `[since, until)` at a local hour
 *  from `from` up to `to` (round past midnight when `from` is the larger). */
export const recapHourSongs = (since: number, until: number, from: number, to: number) =>
	invoke<TopSong[]>('recap_hour_songs', { since, until, from, to });
/** The Recap's song of the year, day by day: its plays per local day (`2026-10-17`) in
 *  `[since, until)`, oldest first, days without one left out. */
export const recapSongDays = (videoId: string, since: number, until: number) =>
	invoke<[string, number][]>('recap_song_days', { videoId, since, until });
/** The Recap's share card (a PNG) through a save dialog; `false` when it was cancelled. */
export const saveRecapCard = (png: Uint8Array, name: string) =>
	invoke<boolean>('save_recap_card', png, { headers: { 'x-file-name': encodeURIComponent(name) } });
/** The Recap's share card onto the clipboard as an image. */
export const copyRecapCard = (png: Uint8Array) => invoke<void>('copy_recap_card', png);
/** The Recap's soundtrack: `videoId` from `at` seconds on a preview player of its own, which no
 *  queue, stat, scrobble or watch history sees. */
export const previewPlay = (videoId: string, isUpload: boolean, durationSecs: number, at: number) =>
	invoke<void>('preview_play', { videoId, isUpload, durationSecs, at });
export const previewStop = () => invoke<void>('preview_stop');
/** The soundtrack's own level, 0-100. The main player's volume is left alone. */
export const previewVolume = (volume: number) => invoke<void>('preview_volume', { volume });
/** The `limit` most played artists of all time, on the stats page's counts. Home's Familiar Artists. */
export const topArtists = (limit: number) => invoke<TopArtist[]>('top_artists', { limit });
/** Forget every counted play. On Repeat empties with it. */
export const clearListeningHistory = () => invoke<void>('clear_listening_history');
