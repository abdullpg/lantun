// Class strings and a sizing helper the slides share.

export const H2 = 'font-black leading-[1.02] tracking-[-0.03em]';
/** The text column beside a picture: a size container, so `fit` measures against it. */
export const COL = 'min-w-0 [container-type:inline-size]';
export const BTN =
	'inline-flex h-12 cursor-pointer items-center gap-2 rounded-full px-6 font-bold transition-transform active:scale-[0.98] disabled:pointer-events-none disabled:opacity-50';

/** A title's size, from its length, in its column's width (`cqi`): set to the window it ran to
 *  three lines in a narrow column and was cut off, short as it was. */
export function fit(text: string): string {
	const n = [...text].length;
	const cq = n <= 8 ? 16 : n <= 14 ? 12 : n <= 22 ? 9.5 : n <= 34 ? 7.5 : n <= 50 ? 6 : 5;
	return `font-size:clamp(1.75rem,${cq}cqi,6rem)`;
}
