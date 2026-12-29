// Self-check for `catalog.ts`, run by `pnpm test`. Prints "ok" or throws.
import { closest } from './catalog.ts';

const song = (video_id: string, title: string, duration: string) => ({ video_id, title, artists: '', duration });
const found = [song('other', 'Another', '3:20'), song('remix', 'Home (Remix)', '4:20'), song('cut', 'Home', '3:21')];
if (closest(found, 'Home', 200)?.video_id !== 'cut') throw new Error('FAIL: the same length wins');
if (closest(found, 'Home', 90)?.video_id !== 'remix') throw new Error('FAIL: no length keeps the top namesake');
if (closest(found, 'Home - 2011 Remaster', 200)?.video_id !== 'cut') throw new Error('FAIL: a longer name is the same song');
if (closest(found, 'Missing', 200) !== undefined) throw new Error('FAIL: another song is not a match');
if (closest([], 'Home', 200) !== undefined) throw new Error('FAIL: nothing found');
console.log('ok');
