// Device link with the phone.

import type { SearchState } from '../library/personal';
import type { LtTrack } from './together';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { UnlistenFn } from '@tauri-apps/api/event';

// Device link: the phone as a remote, and Continue here (src-tauri/src/services/devicelink.rs).
export interface LinkDevice {
	id: string;
	name: string;
	online: boolean;
	playing: boolean;
	/** History and searches shared with it; null until the user answered. */
	share: boolean | null;
	/** Its last hello said it shares history back; null until it said hello. */
	theyShare: boolean | null;
}
export interface LinkState {
	/** `off`: no link. `unsupported`: a server of the user's own predates linking and never
	 *  answered. `unreachable`: no code came back in time, the network is in the way. */
	status: 'off' | 'connecting' | 'connected' | 'unsupported' | 'unreachable';
	error: string | null;
	/** The server the link was made on; empty means the default. */
	server: string;
	/** This desktop's name as the other devices see it. */
	selfName: string;
	/** A live pairing code; `expiresAt` is unix ms on this machine's clock. */
	pairing: { code: string; expiresAt: number } | null;
	/** The other linked devices. */
	devices: LinkDevice[];
	/** Another device that is playing, or played last. */
	player: { id: string; name: string; online: boolean } | null;
	track: LtTrack | null;
	isPlaying: boolean;
	/** The player bar shows and controls the player's playback, not this desktop's. */
	remote: boolean;
	/** A device waiting on "share history and searches with it?". */
	prompt: { id: string; name: string } | null;
	/** Appearance's "Match my other devices". */
	matchTheme: boolean;
}

export const linkState = () => invoke<LinkState>('link_state');
export const linkStartPairing = () => invoke<void>('link_start_pairing');
export const linkCancelPairing = () => invoke<void>('link_cancel_pairing');
export const linkUnlink = (deviceId: string) => invoke<void>('link_unlink', { deviceId });
export const linkForget = () => invoke<void>('link_forget');
export const linkContinueHere = () => invoke<void>('link_continue_here');
/** The device picker: play on `deviceId`, or on this desktop when it is empty. */
export const linkPlayOn = (deviceId: string) => invoke<void>('link_play_on', { deviceId });
export const onLinkState = (cb: (s: LinkState) => void): Promise<UnlistenFn> =>
	listen<LinkState>('link-state', (e) => cb(e.payload));

// Ecosystem sync (src-tauri/src/services/devicelink/sync.rs): the webview owns searches and the look, so
// it pushes them on every change and applies what a linked device sends.
export const linkSetSharing = (deviceId: string, on: boolean) =>
	invoke<void>('link_set_sharing', { deviceId, on });
export const linkSetMatchTheme = (on: boolean) => invoke<void>('link_set_match_theme', { on });
export const linkSyncSearches = (searches: SearchState) =>
	invoke<void>('link_sync_searches', { searches });
/** The look as linked devices share it (`sync_theme` without `kind` and `at_ms`). */
export interface LinkLook {
	theme: string;
	accent: string | null;
	hue: number | null;
	radius_px: number | null;
	font_body: string | null;
	font_heading: string | null;
}
export const linkSyncLook = (look: LinkLook, user: boolean) =>
	invoke<void>('link_sync_look', { look, user });
export const onLinkSyncSearches = (cb: (s: Partial<SearchState>) => void): Promise<UnlistenFn> =>
	listen<Partial<SearchState>>('link-sync-searches', (e) => cb(e.payload));
export const onLinkSyncTheme = (cb: (l: Partial<LinkLook>) => void): Promise<UnlistenFn> =>
	listen<Partial<LinkLook>>('link-sync-theme', (e) => cb(e.payload));
