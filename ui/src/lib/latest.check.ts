// node --experimental-strip-types latest.check.ts
import { latest } from './latest.ts';

const sent: boolean[] = [];
let running = 0;
let most = 0;
const set = latest(async (on) => {
	most = Math.max(most, ++running);
	await new Promise((r) => setTimeout(r, 5));
	sent.push(on);
	running--;
});

const is = (expected: boolean[], msg: string) => {
	if (String(sent) !== String(expected)) throw new Error(`${msg}: sent ${sent}`);
};

// A burst before the first call has gone out: only where it ended.
set(true);
set(false);
await set(true);
is([true], 'burst');
// Turned round while a call is in flight: that one finishes, then the last wish.
const off = set(false);
await Promise.resolve();
await Promise.all([off, set(true)]);
is([true, false, true], 'in flight');
if (most !== 1) throw new Error('calls overlapped');
await set(false);
is([true, false, true, false], 'ends off');
console.log('ok');
