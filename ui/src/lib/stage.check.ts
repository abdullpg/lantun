// node --experimental-strip-types stage.check.ts
import { STAGE_MIN_WIDTH, stageGroup, stageSize } from './stage.ts';

const assert = {
	equal(a: unknown, b: unknown, msg = '') {
		if (a !== b) throw new Error(`${msg} expected ${String(b)}, got ${String(a)}`);
	}
};

assert.equal(STAGE_MIN_WIDTH, 1100);
for (const p of ['/', '/search']) assert.equal(stageSize(p, 1440, {}), 'full', p);
for (const p of ['/library', '/stats', '/audio', '/playlist/x', '/artist/x'])
	assert.equal(stageSize(p, 1440, {}), 'rail', p);
// Review and the lyrics editor need a seek bar, so a remembered collapse does not apply.
for (const p of ['/review', '/lyrics-editor']) {
	assert.equal(stageGroup(p), 'seek');
	assert.equal(stageSize(p, 1440, { home: 'rail', browse: 'rail' }), 'full', p);
}
// Too narrow: always the rail.
assert.equal(stageSize('/', 1099, {}), 'rail');
assert.equal(stageSize('/review', 640, {}), 'rail');
// A choice sticks to its group only.
assert.equal(stageSize('/', 1440, { home: 'rail' }), 'rail');
assert.equal(stageSize('/library', 1440, { home: 'rail' }), 'rail');
assert.equal(stageSize('/library', 1440, { browse: 'full' }), 'full');
assert.equal(stageSize('/', 1440, { browse: 'rail' }), 'full');
console.log('ok');
