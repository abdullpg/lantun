// What plugins there are, and carrying out what they answer (src-tauri/src/plugins/mod.rs).
import {
	nextTrack,
	prevTrack,
	togglePause,
	pluginEvent,
	pluginsDisableAll,
	pluginsList,
	pluginSetEnabled,
	setRack,
	type Lyrics,
	type NowPlaying,
	type PluginEvent,
	type PluginInfo,
	type PluginTrack,
	type PluginWidget
} from '../api';
import { copyText } from '../system/clipboard';
import { t } from '../i18n.svelte';
import { toast, ui } from '../player/player.svelte';

export const plugins = $state<{
	dir: string;
	list: PluginInfo[];
	panels: Record<string, PluginWidget[]>;
	/** A consent dialog is up: no plugin may style it (PluginStyles.svelte). */
	guard: boolean;
}>({ dir: '', list: [], panels: {}, guard: false });

export async function loadPlugins(): Promise<void> {
	try {
		const { dir, plugins: list } = await pluginsList();
		plugins.dir = dir;
		plugins.list = list;
	} catch {
		// No plugins is a working app.
		plugins.list = [];
	}
}

export async function setPlugin(id: string, on: boolean): Promise<void> {
	try {
		await pluginSetEnabled(id, on);
	} catch (e) {
		toast.error(String(e));
	}
	delete plugins.panels[id];
	await loadPlugins();
}

/** The way out when a plugin's look makes the window hard to use. */
export async function disablePlugins(): Promise<void> {
	await pluginsDisableAll();
	plugins.panels = {};
	await loadPlugins();
	toast.success(t('settings.plugins.all_off'));
}

export const pluginTrack = (s: NowPlaying): PluginTrack => ({ id: s.videoId, title: s.title, artist: s.artists, album: s.album ?? null });

/** Skips in a row a plugin asked for: one that skips everything must not run through the queue. */
let skipped = 0;
const MOST_SKIPS = 5;

export async function sendPlugins(event: PluginEvent, only?: string): Promise<void> {
	if (!plugins.list.some((p) => p.enabled)) return;
	let done;
	try {
		done = await pluginEvent(event, only, {
			title: t('settings.plugins.link_title'),
			open: t('settings.plugins.link_open'),
			cancel: t('settings.plugins.cancel')
		});
	} catch {
		return;
	}
	let skip = false;
	for (const { plugin, name, actions, panel, vars, undo } of done) {
		if (undo) toast.info(t('settings.plugins.sound_set', { name }), { label: t('quotes.undo'), run: () => setRack(undo).catch((e) => toast.error(String(e))) });
		if (panel) plugins.panels[plugin] = panel;
		const info = plugins.list.find((p) => p.id === plugin);
		if (vars && info) info.vars = vars;
		for (const action of actions) {
			// Under its own name, so a plugin cannot pass for the app.
			if (action.type === 'toast') toast(`${name}: ${action.message}`);
			else if (action.type === 'copy') await copyText(action.text).catch((e) => toast.error(String(e)));
			else if (action.type === 'toggle_pause') await togglePause().catch(() => {});
			else if (action.type === 'previous') await prevTrack().catch(() => {});
			else if (action.type === 'open_panel') ui.pluginPanel = plugin;
			else skip = true;
		}
	}
	if (event.type === 'track_changed' && !skip) skipped = 0;
	else if (skip && skipped++ < MOST_SKIPS) await nextTrack().catch(() => {});
}

const NOTES_WAIT = 1500;

/** A plugin's second line under each lyric line, shown where a translation would be. */
export async function annotate(lyrics: Lyrics | null, now: NowPlaying): Promise<Lyrics | null> {
	if (!lyrics?.lines.length || !plugins.list.some((p) => p.enabled && p.permissions.includes('lyrics'))) return lyrics;
	const asked = pluginEvent({ type: 'lyrics', track: pluginTrack(now), lines: lyrics.lines.slice(0, 400).map((l) => l.text) });
	// A slow plugin does not hold the lyrics back: past this, they are shown without its notes.
	const late = new Promise<never[]>((done) => setTimeout(() => done([]), NOTES_WAIT));
	try {
		for (const { notes } of await Promise.race([asked, late])) notes?.forEach((note, i) => note && (lyrics.lines[i].translation = note));
	} catch {
		// the lyrics as they came
	}
	return lyrics;
}
