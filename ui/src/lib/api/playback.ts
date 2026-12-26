// Queue, video surface and the playback snapshot.

import type { Reverb } from './effects';
import type { NowPlaying, QueueState } from './types';
import { invoke } from '@tauri-apps/api/core';

export const getQueue = () => invoke<QueueState>('get_queue');
/** A `limusicvideo://` URL for the track's music video, or null when there isn't one. `maxHeight`
 *  caps the picture at what the box on screen can actually show. The bytes are proxied through
 *  Rust; the webview never sees a googlevideo URL. */
export const videoStream = (videoId: string, maxHeight: number) =>
	invoke<string | null>('video_stream', { videoId, maxHeight });

/** Drop the backend's memory of this track's video URL, after the element failed to load it. */
export const forgetVideoStream = (videoId: string) =>
	invoke<void>('forget_video_stream', { videoId });

/** Linux and Windows: where the page's hole for the music video is (`[x, y, w, h]`, CSS pixels,
 *  relative to the viewport), or null when there is none. mpv draws the picture there, under the
 *  webview. Resolves whether the picture is up; `false` for a rect means it never will be (no
 *  surface), so fall back to the `<video>` element. `dpr` carries the page zoom to Windows. */
export const nativeVideoRect = (rect: [number, number, number, number] | null) =>
	invoke<boolean>('native_video_rect', { rect, dpr: devicePixelRatio, vw: innerWidth });

/** Linux and Windows: the newest small frame of mpv's picture other than `after`, for the ambient
 *  light, as `[seq, w, h]` little-endian u32s and then RGBA rows bottom-up. Empty when there is no
 *  new one (Linux waits a quarter second for it). Asking is also what keeps Rust grabbing them
 *  (nativevideo.rs; on Windows each ask is one grab, nativevideo_windows.rs).
 *  An ArrayBuffer, except once Tauri has fallen back from its custom protocol to postMessage (it
 *  does for the rest of the page's life after any IPC fetch fails): raw bytes then arrive as a
 *  plain array of numbers. */
export const ambientFrame = (after: number) =>
	invoke<ArrayBuffer | number[]>('ambient_frame', { after });

/** What the event stream already reported, for a webview that started after it did. */
export interface PlaybackSnapshot {
	speed: number;
	semitones: number;
	reverb: Reverb;
	now: NowPlaying | null;
	paused: boolean;
	position: number;
	duration: number;
	/** The level restored from last run (or the one another window already set). */
	volume: number;
}
export const getPlayback = () => invoke<PlaybackSnapshot>('get_playback');
