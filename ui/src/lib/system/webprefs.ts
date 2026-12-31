// The webview's own preferences, which live in localStorage and nowhere else: the theme and
// appearance, the zoom, the locale, the lyrics and track-list choices. These are what a backup
// carries under Settings and what a restore writes back.
//
// An allow list, not everything localStorage holds: the mood-art covers and the page cache rebuild
// themselves, `lyrics_draft:*` was the lyric editor's drafts (files now), and the rest is where this
// session got to. Each key is written by the module named beside it, and `webprefs.check.ts` fails
// once a key stops being written anywhere, which is what renaming one looks like from here.
export const WEB_PREF_KEYS = [
	'primary-theme', // theme.svelte.ts
	'custom-theme', // theme.svelte.ts
	'appearance', // theme.svelte.ts
	'zoom', // zoom.svelte.ts
	'limusic_locale', // i18n.svelte.ts
	'limusic:personal', // player.svelte.ts: pinned playlists and saved items
	'stage_prefs', // stage.svelte.ts
	'stats_layout', // routes/stats/+page.svelte
	'np_side_hidden', // player/state/now.svelte.ts
	'sidebar_collapsed', // player.svelte.ts
	'sidebar_width', // player.svelte.ts
	'track_columns', // components/TrackColumns.svelte
	'lyrics_size', // components/LyricsView.svelte
	'lyrics_romanized', // components/LyricsView.svelte
	'lyrics_translated', // components/LyricsView.svelte
	'playlist_sort', // routes/playlist/[id]/+page.svelte
	'new_playlist_where', // components/NewPlaylistDialog.svelte
	'playlist_suggestions_hidden', // components/PlaylistSuggestions.svelte
	'limusic:effect-presets', // effect-presets.ts
	'limusic:audio-viz', // components/audio/Visualizer.svelte
	'limusic:audio-view', // routes/audio/+page.svelte
	'limusic:spectrum-fine', // spectrum.svelte.ts
	'lt_name', // components/ListenTogether.svelte
	'lyrics_editor_speed', // routes/lyrics-editor/+page.svelte
	'lyrics_editor_tap_offset' // routes/lyrics-editor/+page.svelte
] as const;

/** The preferences this webview holds now, keyed the way localStorage keys them. */
export function readWebPrefs(): Record<string, string> {
	try {
		return readStoredWebPrefs();
	} catch {
		// Private storage: nothing to read, and nothing to carry.
		return {};
	}
}

/** Automatic backups keep their previous snapshot if storage is temporarily unreadable. */
export function readStoredWebPrefs(): Record<string, string> {
	const out: Record<string, string> = {};
	for (const key of WEB_PREF_KEYS) {
		const value = localStorage.getItem(key);
		if (value !== null) out[key] = value;
	}
	return out;
}

const changes = new EventTarget();

export function setWebPref(key: string, value: string): void {
	try {
		localStorage.setItem(key, value);
		changes.dispatchEvent(new Event('change'));
	} catch {
		// Private or full storage: keep the in-memory UI working without crashing.
	}
}

export function watchWebPrefs(update: () => void): () => void {
	changes.addEventListener('change', update);
	return () => changes.removeEventListener('change', update);
}

/** Write a restored set back, and drop a preference the file does not have: a restore replaces
 *  rather than merges, as it does in the database. */
export function writeWebPrefs(values: Record<string, string>): void {
	for (const key of WEB_PREF_KEYS) {
		try {
			const value = values[key];
			if (value === undefined) localStorage.removeItem(key);
			else localStorage.setItem(key, value);
		} catch {
			// Private storage: the restore still lands in the database.
		}
	}
}