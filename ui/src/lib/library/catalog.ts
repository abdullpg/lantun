// Picking the app's own copy of a song another catalogue listed. Pure (`catalog.check.ts`).
import type { SongItem } from '../api';
import { clockSecs } from '../player/queue.ts';

const bare = (title: string) => title.toLowerCase().replace(/[([].*?[)\]]/g, '').replace(/[^\p{L}\p{N}]/gu, '');

/** Among the results named like `title`, the first within 4 seconds of `secs`, else the first. One
 *  with another name is another song. */
export function closest(found: SongItem[], title: string, secs: number | undefined): SongItem | undefined {
	const want = bare(title);
	if (!want) return undefined;
	const same = found.filter((s) => {
		const got = bare(s.title);
		return !!got && (got.includes(want) || want.includes(got));
	});
	return (secs && same.find((s) => Math.abs(clockSecs(s.duration) - secs) <= 4)) || same[0];
}