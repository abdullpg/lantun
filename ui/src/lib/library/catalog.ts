// Picking the app's own copy of a song another catalogue listed. Pure (`catalog.check.ts`).
import type { SongItem } from '../api';
import { clockSecs } from '../player/queue.ts';

/** The first result within 4 seconds of `secs`, else the first one: same name, closest cut. */
export function closest(found: SongItem[], secs: number | undefined): SongItem | undefined {
	return (secs && found.find((s) => Math.abs(clockSecs(s.duration) - secs) <= 4)) || found[0];
}
