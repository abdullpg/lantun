// Self-check for `floatinglyrics.ts`. Plain node, like the other checks here:
//
//     node --experimental-strip-types ui/src/lib/lyrics/floatinglyrics.check.ts
//
// Prints "ok" and exits 0, or throws on the first broken invariant. Not imported by the app.
import { floatingView } from './floatinglyrics.ts';
import type { Lyrics } from '../api';

function ok(cond: boolean, what: string): void {
	if (!cond) throw new Error(`FAIL: ${what}`);
}

const lyric = (patch: Partial<Lyrics>) =>
	({ synced: true, instrumental: false, lines: [{ text: 'la', time_ms: 0 }], ...patch }) as Lyrics;

ok(floatingView(undefined, '', null) === 'idle', 'nothing playing says so');
ok(floatingView(undefined, 'a', lyric({})) === 'idle', 'old lyrics with nothing playing: idle');
ok(floatingView('b', 'a', lyric({})) === 'loading', "the previous song's lyrics are not shown");
ok(floatingView('a', 'a', null) === 'none', 'no lyrics found');
ok(floatingView('a', 'a', lyric({ synced: false })) === 'none', 'plain lyrics have no current line');
ok(floatingView('a', 'a', lyric({ lines: [] })) === 'none', 'synced but empty');
ok(floatingView('a', 'a', lyric({ instrumental: true })) === 'instrumental', 'instrumental');
ok(floatingView('a', 'a', lyric({})) === 'lines', 'synced lyrics for the playing song');

console.log('ok');
