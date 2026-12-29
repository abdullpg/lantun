// Self-check for `catalog.ts`, run by `pnpm test`. Prints "ok" or throws.
import { closest } from './catalog.ts';

const song = (video_id: string, duration: string) => ({ video_id, title: '', artists: '', duration });
const found = [song('remix', '4:20'), song('cut', '3:21')];
if (closest(found, 200)?.video_id !== 'cut') throw new Error('FAIL: the same length wins');
if (closest(found, 90)?.video_id !== 'remix') throw new Error('FAIL: no match keeps the top result');
if (closest([], 200) !== undefined) throw new Error('FAIL: nothing found');
console.log('ok');
