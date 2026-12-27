// Self-check for `pace.ts`: `node --experimental-strip-types ui/src/lib/motion/pace.check.ts`
import { frameAfter } from './pace.ts';

function ok(cond: boolean, what: string) {
	if (!cond) throw new Error(`broken: ${what}`);
}

let asked = 0;
let cancelled = 0;
globalThis.requestAnimationFrame = () => ++asked;
globalThis.cancelAnimationFrame = () => void cancelled++;
const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

frameAfter(0, () => {});
ok(asked === 1, 'no gap asks for the very next frame');

frameAfter(60, () => {});
ok(asked === 1, 'with a gap nothing is asked of the browser yet');
await wait(90);
ok(asked === 2, 'the frame is asked for once the gap is nearly over');

frameAfter(60, () => {})();
await wait(90);
ok(asked === 2, 'a cancelled wait never asks');
ok(cancelled === 1, 'cancel also drops a frame already asked for');
