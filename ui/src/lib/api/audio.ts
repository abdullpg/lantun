// The effects rack, equalizer presets, AutoEq, spectrum and meters.

import type { EqState } from '../audio/eq-curve';
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { UnlistenFn } from '@tauri-apps/api/event';

/** One module of the effects rack; at most one per kind, `id` equals `kind`. `balance` is -1..1. */
export type RackModule = { id: string; on: boolean } & (
	| { kind: 'equalizer'; params: EqState & { balance?: number } }
	| { kind: 'bass' | 'treble'; params: { gain: number; freq: number; q: number } }
	| { kind: 'compressor'; params: { threshold: number; ratio: number; attack: number; release: number; makeup: number } }
	| { kind: 'limiter'; params: { ceiling: number; release: number } }
	| { kind: 'stereo'; params: { width: number; balance: number } }
	| { kind: 'multiband'; params: { bands: import('../audio/rack').CompBand[] } }
	| {
			// Numbers only; `PARAMS` in rack.ts lists them with their ranges.
			kind: 'highpass' | 'lowpass' | 'gate' | 'deesser' | 'exciter' | 'bassenhancer' | 'crystalizer' | 'autogain' | 'crossfeed' | 'echo' | 'room' | 'clipper' | 'multiclipper';
			params: Record<string, number>;
	  }
);
/** `modules` in the order the audio goes through them. */
export type Rack = { v: number; modules: RackModule[]; loud?: boolean };
export const getRack = () => invoke<Rack>('get_rack');
/** Add, remove, switch, reorder or retune. Fine on every step of a drag; resolves to the rack as applied. */
export const setRack = (rack: Rack) => invoke<Rack>('set_rack', { rack });
/** Equalizer APO / AutoEq text file as the rack's equalizer; null if cancelled. `filter` names the dialog's file type. */
export const importEqApo = (filter: string, id?: string) => invoke<Rack | null>('import_eq_apo', { filter, id });
/** Save the equalizer as GraphicEQ.txt (`graphic`) or ParametricEQ.txt; false if cancelled. */
export const exportEqApo = (graphic: boolean, name: string, filter: string, id?: string) =>
	invoke<boolean>('export_eq_apo', { graphic, name, filter, id });
/** Loading a preset is `setRack({ v: 2, modules: preset.modules })`. */
export type EqPreset = EqState & { name: string; builtin: boolean; modules: RackModule[] };
export const getEqState = () => invoke<EqState>('get_eq_state');
/** Fine to call on every step of a drag; Rust saves once the calls stop. Resolves to the state as applied. */
export const setEqState = (eq: EqState) => invoke<EqState>('set_eq_state', { eq });
export const listEqPresets = () => invoke<EqPreset[]>('list_eq_presets');
/** Saves the rack as it is playing. */
export const saveEqPreset = (name: string) => invoke<void>('save_eq_preset', { name });
export const deleteEqPreset = (name: string) => invoke<void>('delete_eq_preset', { name });
export const renameEqPreset = (name: string, to: string) => invoke<void>('rename_eq_preset', { name, to });
export const duplicateEqPreset = (name: string, to: string) => invoke<void>('duplicate_eq_preset', { name, to });
/** The user's presets as one JSON file; false / null if the dialog was cancelled. */
export const exportEqPresets = (filter: string) => invoke<boolean>('export_eq_presets', { filter });
export const importEqPresets = (filter: string) => invoke<number | null>('import_eq_presets', { filter });
/** One AutoEq headphone profile. `path` goes back to `autoeqApply` as it came. */
export type AutoEqEntry = { name: string; source: string; path: string };
/** The saved list, downloaded from GitHub with `refresh` or when none is saved. `fetchedAt` is Unix seconds. */
export const autoeqIndex = (refresh: boolean) =>
	invoke<{ entries: AutoEqEntry[]; fetchedAt: number }>('autoeq_index', { refresh });
export const autoeqApply = (path: string, name: string, id?: string) => invoke<Rack>('autoeq_apply', { path, name, id });
/** The spectrum analyzer's filter and feed. Use `subscribeSpectrum` (spectrum.svelte.ts), which
 *  turns it on for the first viewer and off after the last. `onBytes` gets one byte per band
 *  (src-tauri/src/audio/spectrum.rs), at most about 30 times a second and only when something changed. */
export function setSpectrum(on: boolean, fine = false, onBytes?: (bytes: ArrayBuffer) => void) {
	const feed = new Channel<ArrayBuffer>();
	if (onBytes) feed.onmessage = onBytes;
	return invoke<void>('set_spectrum', { on, fine, feed });
}
/** The level meters before and after the rack. Turn on while shown, off after. */
export const setMeters = (on: boolean) => invoke<void>('set_meters', { on });
/** Left and right, dBFS -90..0. */
export type MeterLevels = { peak: [number, number]; rms: [number, number] };
/** About 18 times a second while on. */
/** `loudness` is of the output: momentary, short-term, integrated (LUFS), range (LU), true peak L
 *  and R (dBTP). Absent where the build cannot measure it. */
export type Meters = { input: MeterLevels; output: MeterLevels; loudness?: number[] | null };
export const onMeters = (cb: (m: Meters) => void): Promise<UnlistenFn> =>
	listen<Meters>('meters', (e) => cb(e.payload));
