// Self-check: a drag whose release never arrives (a screenshot tool took the window) must not leave
// the knob where the pointer was.
//
//     node --experimental-strip-types ui/src/lib/motion/dragswitch.check.ts
import { dragSwitch } from './dragswitch.ts';

function ok(cond: boolean, what: string): void {
	if (!cond) throw new Error(`FAIL: ${what}`);
}

const win = new EventTarget();
Object.assign(globalThis, { window: win, getComputedStyle: () => ({ direction: 'ltr' }) });

const knob = { offsetWidth: 22, style: { transform: '', transition: '' } };
const root = Object.assign(new EventTarget(), {
	dataset: { state: 'checked' } as Record<string, string>,
	style: {
		fill: '',
		setProperty(_: string, v: string) {
			this.fill = v;
		},
		removeProperty() {
			this.fill = '';
		}
	},
	clientWidth: 44,
	hasAttribute: () => false,
	setPointerCapture: () => {},
	querySelector: () => knob
});
const send = (to: EventTarget, type: string, props: object = {}) =>
	to.dispatchEvent(Object.assign(new Event(type), { pointerId: 1, button: 0, buttons: 1, ...props }));
const drag = () => {
	send(root, 'pointerdown', { clientX: 100 });
	send(root, 'pointermove', { clientX: 80 });
	ok(knob.style.transform !== '', 'the knob follows the pointer');
	ok(root.style.fill !== '', 'the colour follows it');
};

dragSwitch(root as unknown as HTMLElement);
for (const [what, lose] of [
	['the window losing focus', () => send(win, 'blur')],
	['a move with no button held', () => send(root, 'pointermove', { clientX: 70, buttons: 0 })],
	['the capture being taken', () => send(root, 'lostpointercapture')]
] as const) {
	drag();
	lose();
	ok(knob.style.transform === '', `${what} lets the knob go`);
	ok(root.style.fill === '', `${what}: the colour settles too`);
	send(root, 'pointermove', { clientX: 60, buttons: 0 });
	ok(knob.style.transform === '', `${what}: it does not follow afterwards`);
}
console.log('ok');
