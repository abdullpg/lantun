// Plugins: install, run, sources and the activity log.

import type { Rack } from './audio';
import { invoke } from '@tauri-apps/api/core';

/** Plugins (`<app data>/plugins`, src-tauri/src/plugins/). */
export type PluginTrack = { id: string; title: string; artist: string; album?: string | null };
export type PluginEvent =
	| { type: 'run'; command: string; track: PluginTrack | null }
	| { type: 'track_changed'; track: PluginTrack }
	| { type: 'panel'; track: PluginTrack | null }
	| { type: 'input'; id: string; value: string; track: PluginTrack | null }
	| { type: 'lyrics'; track: PluginTrack; lines: string[] };
/** What is left for the screen; the app carries out the rest itself. */
export type PluginAction =
	| { type: 'toast'; message: string }
	| { type: 'copy'; text: string }
	| { type: 'skip' | 'toggle_pause' | 'previous' | 'open_panel' };
/** One row of a plugin's panel. */
export type PluginWidget =
	| { type: 'heading' | 'text'; text: string }
	| { type: 'button'; id: string; label: string }
	| { type: 'toggle'; id: string; label: string; on: boolean }
	| { type: 'slider'; id: string; label: string; min: number; max: number; step: number; value: number }
	| { type: 'choice'; id: string; label: string; value: string; options: { value: string; label: string }[] }
	| { type: 'divider' };
/** What a plugin asks for and who signed it. */
type PluginAbout = {
	id: string;
	name: string;
	version: string;
	author: string;
	description: string;
	permissions: string[];
	/** The sites it may ask. */
	hosts: string[];
	/** The publisher's key, shortened for reading. */
	signer: string;
	official: boolean;
};
export type PluginInfo = PluginAbout & {
	revoked: boolean;
	enabled: boolean;
	/** It was on, and its files are not what they were then. */
	changed: boolean;
	panel: boolean;
	code: boolean;
	styles: boolean;
	commands: { id: string; title: string }[];
	/** Cleaned by the host; empty while it is off. */
	css: string;
	vars: Record<string, string>;
	error: string | null;
};
/** What is inside a plugin, to be read (crates/plugin-host/src/scan.rs). */
export type PluginReport = {
	findings: { level: 'danger' | 'warn' | 'info'; kind: string; file: string; detail: string }[];
	addresses: string[];
	decoded: { file: string; encoding: string; encoded: string; text: string }[];
	texts: { file: string; text: string; truncated: boolean }[];
	strings: string[];
};
export type PluginReview = PluginAbout & {
	added: string[];
	replaces: string | null;
	code: boolean;
	styles: boolean;
	files: { name: string; size: number }[];
	sha256: string;
	other_source: boolean;
	report: PluginReport;
};
export type PluginSource = { url: string; official: boolean };
export type PluginListed = PluginAbout & { installed: string | null; update: boolean };
export type PluginCatalog = PluginSource & { name: string; plugins: PluginListed[]; error: string | null };
export type PluginDone = {
	plugin: string;
	name: string;
	actions: PluginAction[];
	panel: PluginWidget[] | null;
	vars: Record<string, string> | null;
	notes: string[] | null;
	/** The sound effects as they were before this plugin changed them. */
	undo: Rack | null;
};
export type PluginLogEntry = { at: number; plugin: string; what: string };
export const pluginsList = () => invoke<{ dir: string; plugins: PluginInfo[] }>('plugins_list');
export const pluginInspect = (id: string) => invoke<PluginReport>('plugin_inspect', { id });
export const pluginSetEnabled = (id: string, on: boolean) => invoke<void>('plugin_set_enabled', { id, on });
export const pluginEvent = (event: PluginEvent, only?: string, words?: { title: string; open: string; cancel: string }) =>
	invoke<PluginDone[]>('plugin_event', { event, only, words });
export const pluginsDisableAll = () => invoke<void>('plugins_disable_all');
export const pluginPick = (filter: string) => invoke<PluginReview | null>('plugin_pick', { filter });
export const pluginInstall = (sha256: string) => invoke<void>('plugin_install', { sha256 });
export const pluginRemove = (id: string) => invoke<void>('plugin_remove', { id });
export const pluginSources = () => invoke<PluginSource[]>('plugin_sources');
export const pluginSourceAdd = (url: string) => invoke<void>('plugin_source_add', { url });
export const pluginSourceRemove = (url: string) => invoke<void>('plugin_source_remove', { url });
export const pluginBrowse = () => invoke<PluginCatalog[]>('plugin_browse');
export const pluginFetch = (source: string, id: string) => invoke<PluginReview>('plugin_fetch', { source, id });
export const pluginLog = () => invoke<PluginLogEntry[]>('plugin_log');
export const pluginLogClear = () => invoke<void>('plugin_log_clear');
