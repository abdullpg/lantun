// Speed, pitch, reverb and crossfade hold.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface Reverb {
	enabled: boolean;
	preset: number;
	dry: number;
	wet: number;
	decay: number;
	preDelay: number;
	damping: number;
	reflections: number;
}
// Lives with the presets, which a Node self-check imports without this module's Tauri imports.
export { DEFAULT_REVERB } from '../audio/effect-presets';
/** Session-only tempo, pitch, and independent reverb controls. */
export const setPlaybackParams = (speed: number, semitones: number, reverb: Reverb) =>
	invoke<void>('set_playback_params', { speed, semitones, reverb });
/** The lyrics pages' session-only hold on crossfade (#694); the setting is untouched. */
export const setCrossfadeHold = (on: boolean) => invoke<void>('set_crossfade_hold', { on });
export const onPlaybackParams = (cb: (p: { speed: number; semitones: number; reverb: Reverb }) => void) =>
	listen<{ speed: number; semitones: number; reverb: Reverb }>('playback-params', (e) => cb(e.payload));
