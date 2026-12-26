import { ARM_PX, clampSwipe } from './swiperow.ts';

const eq = (got: number, want: number, why: string) => {
	if (got !== want) throw new Error(`${why}: ${got} !== ${want}`);
};
const act = () => {};
eq(clampSwipe(500, { right: act, left: act }), 96, 'capped to the right');
eq(clampSwipe(-500, { right: act, left: act }), -96, 'capped to the left');
eq(clampSwipe(50, { left: act }), 0, 'no right action');
eq(clampSwipe(-50, { right: act }), 0, 'no left action');
eq(clampSwipe(80, { right: act, off: true }), 0, 'off');
eq(Number(clampSwipe(80, { right: act }) >= ARM_PX), 1, 'arms');
console.log('ok');
