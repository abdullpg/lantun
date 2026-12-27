// Last.fm and ListenBrainz.

import type { ArtistRun } from './types';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { UnlistenFn } from '@tauri-apps/api/event';

// --- Last.fm scrobbling ---------------------------------------------------------------------
export interface LastfmState {
	/** Only on `lastfmStatus`: whether there is an API key to sign in with. */
	configured?: boolean;
	connected: boolean;
	username?: string | null;
	/** Set when a connect attempt failed (timeout, network, rejected) — show it as a toast. */
	error?: string | null;
}
export const lastfmStatus = () => invoke<LastfmState>('lastfm_status');
/** Opens the browser auth flow; the outcome arrives via onLastfmState, not this promise. */
export const lastfmConnect = () => invoke<void>('lastfm_connect');
/** Also cancels an in-flight connect (the auth poll checks and bails). */
export const lastfmSetKeys = (key: string, secret: string) => invoke<void>('lastfm_set_keys', { key, secret });
export const lastfmDisconnect = () => invoke<void>('lastfm_disconnect');
export const onLastfmState = (cb: (s: LastfmState) => void): Promise<UnlistenFn> =>
	listen<LastfmState>('lastfm-state', (e) => cb(e.payload));
/** `Profile` in lastfm.rs. Counts are 0 when Last.fm left them out. */
export interface LastfmProfile {
	image: string | null;
	url: string | null;
	scrobbles: number;
	artists: number;
	tracks: number;
	/** Epoch seconds the account was created. */
	since: number;
}
/** `null` when not connected or Last.fm didn't answer. */
export const lastfmProfile = () => invoke<LastfmProfile | null>('lastfm_profile');
/** The track fields the scrobbler reads. A `SongItem` is one. */
export interface ScrobbleTrack {
	video_id: string;
	title: string;
	artists: string;
	album?: string | null;
	is_video?: boolean;
	/** Tells `resolve` which word YouTube joined the artists with in this language (#439). */
	artist_runs?: ArtistRun[];
}
/** `Resolved` in lastfm.rs: what a track scrobbles as, and which settings made it so. */
export interface ScrobblePreview {
	artist: string;
	title: string;
	album: string;
	skip: 'edit' | 'incomplete' | null;
	edit: number | null;
	split: boolean;
	rules: number[];
	errors: [number, string][];
}
/** `config` is the Scrobbling tab's state as JSON, saved or not. */
export const lastfmPreview = (config: string, track: ScrobbleTrack) =>
	invoke<ScrobblePreview>('lastfm_preview', { config, track });

// --- ListenBrainz scrobbling ----------------------------------------------------------------
// Same `ScrobbleTrack`/`ScrobblePreview` shapes as Last.fm: both services send what `resolve`
// in lastfm.rs computes. Only the account calls differ.
export interface ListenBrainzState {
	connected: boolean;
	username?: string | null;
	error?: string | null;
}
export const listenbrainzStatus = () => invoke<ListenBrainzState>('listenbrainz_status');
/** Validates the pasted user token and stores it. Rejects on a bad token or no network. */
export const listenbrainzConnect = (token: string, url?: string) =>
	invoke<void>('listenbrainz_connect', { token, url });
export const listenbrainzDisconnect = () => invoke<void>('listenbrainz_disconnect');
export const onListenBrainzState = (cb: (s: ListenBrainzState) => void): Promise<UnlistenFn> =>
	listen<ListenBrainzState>('listenbrainz-state', (e) => cb(e.payload));
/** Why ListenBrainz refuses listens (`problem` in listenbrainz.rs): `email` until the MetaBrainz
 *  email is verified, `rejected` for a token it no longer takes. `null` once one goes through. */
export type ListenBrainzProblem = 'email' | 'rejected';
export const onListenBrainzProblem = (
	cb: (p: ListenBrainzProblem | null) => void
): Promise<UnlistenFn> =>
	listen<ListenBrainzProblem | null>('listenbrainz-problem', (e) => cb(e.payload));
/** `Profile` in listenbrainz.rs. */
export interface ListenBrainzProfile {
	username: string;
	url: string;
	listens: number;
}
/** `null` when not connected or ListenBrainz didn't answer. */
export const listenbrainzProfile = () => invoke<ListenBrainzProfile | null>('listenbrainz_profile');
