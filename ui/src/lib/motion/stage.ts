// How much room the player stage takes (docs/superpowers/specs/2026-12-20-ui-panggung-design.md).
export const STAGE_MIN_WIDTH = 1100;
export type StageSize = 'full' | 'rail';
export type StagePrefs = { home?: StageSize; browse?: StageSize };

/** `seek` pages drive playback from the stage's seek bar, so they always get the full one. */
export const stageGroup = (path: string): 'home' | 'browse' | 'seek' =>
	path === '/' || path === '/search'
		? 'home'
		: path === '/review' || path === '/lyrics-editor'
			? 'seek'
			: 'browse';

export function stageSize(path: string, width: number, prefs: StagePrefs): StageSize {
	if (width < STAGE_MIN_WIDTH) return 'rail';
	const group = stageGroup(path);
	if (group === 'seek') return 'full';
	return prefs[group] ?? (group === 'home' ? 'full' : 'rail');
}
