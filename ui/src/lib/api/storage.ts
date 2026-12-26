// Caches, downloads, offline and disk usage.

import { song } from './transport';
import type { SongItem } from './types';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { UnlistenFn } from '@tauri-apps/api/event';

/** Wipe every cache tier (URL cache + long-term audio cache + mpv on-disk audio cache). */
export const clearCaches = () => invoke<void>('clear_caches');
/** Just the automatic long-term audio cache, without touching the URL cache or mpv's buffer. */
export const clearAudioLongCache = () => invoke<void>('clear_audio_long_cache');

// --- Downloads (offline playback) -----------------------------------------------------------

/** One row of the Downloads page. `state` walks queued -> downloading -> done, or -> failed. */
export interface DownloadRow {
	videoId: string;
	title: string;
	artists: string;
	thumbnail: string | null;
	durationSecs: number;
	state: 'queued' | 'downloading' | 'done' | 'failed';
	bytesDone: number;
	bytesTotal: number | null;
	filePath: string | null;
	error: string | null;
	queuedAt: number;
}
/** Queue a track for offline playback. A no-op for a local file or one already queued/downloading/done. */
export const downloadTrack = (song: SongItem) => invoke<void>('download_track', { song });
/** Queue every track of a playlist/album, in order. */
export const downloadTracks = (songs: SongItem[]) => invoke<void>('download_tracks', { songs });
export const cancelDownload = (videoId: string) => invoke<void>('cancel_download', { videoId });
/** Forget a finished or failed download and delete its file. */
export const removeDownload = (videoId: string) => invoke<void>('remove_download', { videoId });
export const listDownloads = () => invoke<DownloadRow[]>('list_downloads');
export const isDownloaded = (videoId: string) => invoke<boolean>('is_downloaded', { videoId });
/** A row changed state, or was added/removed — refetch `listDownloads`. */
export const keepAllOffline = () => invoke<void>('keep_all_offline');
export const cachedIds = () => invoke<string[]>('cached_ids');
/** What one kept song has beside its audio. `lyrics`: null not asked for yet, false none found. */
export type OfflineMark = { lyrics: boolean | null; sources: number; cover: boolean };
export const offlineMark = (videoId: string) => invoke<OfflineMark>('offline_mark', { videoId });
export const onDownloadsChanged = (cb: () => void): Promise<UnlistenFn> =>
	listen('downloads-changed', () => cb());
export const onDownloadProgress = (
	cb: (p: { videoId: string; bytesDone: number; bytesTotal: number | null }) => void
): Promise<UnlistenFn> =>
	listen<{ videoId: string; bytesDone: number; bytesTotal: number | null }>('download-progress', (e) =>
		cb(e.payload)
	);
/** Bytes on disk by kind, for Settings > Data & storage (#705). */
export type StorageUsage = Record<
	'library' | 'downloads' | 'audio' | 'longCache' | 'karaoke' | 'models' | 'web' | 'other',
	number
>;
export const storageUsage = () => invoke<StorageUsage>('storage_usage');
export interface OfflineStatus {
	songs: number;
	lyrics: number;
	no_lyrics: number;
	covers: number;
	running: boolean;
}
export const offlineReady = () => invoke<OfflineStatus>('offline_ready');
export const prepareOffline = () => invoke<void>('prepare_offline');
