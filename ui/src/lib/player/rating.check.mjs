// node src/lib/rating.check.mjs
// A rating answers after a network wait, by which time another song can be playing. Runs the real
// `setRating` source from state/rating.svelte.ts (which Node cannot import) against stubs.
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

function ok(condition, message) {
	if (!condition) throw new Error(message);
}

const source = readFileSync(new URL('./state/rating.svelte.ts', import.meta.url), 'utf8');
const start = source.indexOf('export async function setRating(');
const end = source.indexOf('// Library membership for songs', start);
ok(start >= 0 && end > start, 'setRating must be found');
const code = stripTypeScriptTypes(source.slice(start, end), { mode: 'strip' }).replaceAll(
	'export async function ',
	'async function '
);

function harness() {
	let answer;
	const skips = [];
	const playback = {
		now: { videoId: 'a' },
		rating: 'indifferent',
		queue: { items: [{ video_id: 'a' }, { video_id: 'b' }], currentIndex: 0 }
	};
	const ratings = {};
	const setRating = runInNewContext(code + '\nsetRating', {
		playback,
		ratings,
		ratingOf: () => 'indifferent',
		capOverrides() {},
		noteSavedIn() {},
		noteUnsavedFrom() {},
		invalidateCached() {},
		LIBRARY_SONGS_KEY: '',
		toast: { error() {} },
		api: {
			rate: () => new Promise((resolve, reject) => (answer = { resolve, reject })),
			removeFromQueue: () => Promise.resolve(),
			nextTrack: () => (skips.push(1), Promise.resolve())
		}
	});
	const moveOn = () => {
		playback.now = { videoId: 'b' };
		playback.rating = 'indifferent';
	};
	return { setRating, playback, ratings, skips, moveOn, answer: () => answer };
}

let h = harness();
let done = h.setRating({ video_id: 'a' }, 'dislike');
h.moveOn();
h.answer().resolve();
await done;
ok(h.skips.length === 0, 'A late dislike does not skip the song that followed');

h = harness();
done = h.setRating({ video_id: 'a' }, 'dislike');
h.answer().resolve();
await done;
ok(h.skips.length === 1 && h.playback.rating === 'dislike', 'Disliking the playing song skips it');

h = harness();
done = h.setRating({ video_id: 'a' }, 'like');
h.moveOn();
h.answer().reject('nope');
await done.catch(() => {});
ok(h.playback.rating === 'indifferent', "A failed rating does not land on the next song");
ok(h.ratings.a === 'indifferent', 'The override is reverted');
console.log('ok — ratings stay with their own song');
