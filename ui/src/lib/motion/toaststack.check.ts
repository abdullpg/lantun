// Self-check: notices stack up to a limit, a repeat replaces itself, and hovering one stops its clock only.
//
//     node --experimental-strip-types ui/src/lib/motion/toaststack.check.ts
import { MAX_TOASTS, toastStack } from './toaststack.ts';

function ok(cond: boolean, what: string): void {
	if (!cond) throw new Error(`FAIL: ${what}`);
}
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

let list: { id: number; ms: number; msg: string; kind: string }[] = [];
const stack = toastStack(
	() => list,
	(l) => (list = l)
);
let id = 0;
const say = (msg: string, ms = 60) => stack.push({ id: ++id, ms, msg, kind: 'info' });
const shown = () => list.map((t) => t.msg).join();

for (const m of ['a', 'b', 'c', 'd']) say(m);
ok(list.length === MAX_TOASTS && shown() === 'b,c,d', 'the oldest makes room');
say('c');
ok(shown() === 'b,d,c', 'a repeat replaces itself');
const kept = list[0].id;
stack.hold(kept, true);
await wait(120);
ok(list.length === 1 && list[0].id === kept, 'only the held notice stays');
stack.hold(kept, false);
await wait(120);
ok(list.length === 0, 'released, it leaves');
console.log('ok');
