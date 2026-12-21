// The stage's remembered state (sizing rules: stage.ts) and what Play starts with nothing loaded.
import { library, personal } from './player.svelte';
import { freshen, recentItems } from './personal';
import { setWebPref } from './webprefs';
import { stageGroup, type StagePrefs, type StageSize } from './stage';

const KEY = 'stage_prefs';

function load(): StagePrefs {
	try {
		return JSON.parse(localStorage.getItem(KEY) ?? '{}') ?? {};
	} catch {
		return {};
	}
}

/** Where the stage's cover was the moment theater opened (it is taken down then), so theater can grow
 *  its picture from exactly there. Stage writes it; TheaterMode reads it once. */
export const flip: { rect: DOMRect | null; at: number } = { rect: null, at: -1e9 };

/** `tab` lives here so it survives the stage being taken down under the player view and theater. */
export const stage = $state({
	tab: 'lyrics' as 'lyrics' | 'queue' | 'comments',
	prefs: (typeof localStorage === 'undefined' ? {} : load()) as StagePrefs
});

export function rememberStage(path: string, size: StageSize): void {
	const group = stageGroup(path);
	if (group === 'seek') return;
	stage.prefs = { ...stage.prefs, [group]: size };
	setWebPref(KEY, JSON.stringify(stage.prefs));
}

/** A shortcut, else the last thing played, else the library. */
export function fallbackItem() {
	const item = personal.picks[0] ?? recentItems(personal, 1)[0] ?? library.items[0];
	return item && freshen(item, library.items);
}
