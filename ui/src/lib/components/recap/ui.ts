// Class strings and a sizing helper the slides share.

export const H2 = 'text-balance font-semibold leading-[1.05] tracking-[-0.025em]';
/** A headline set as a poster: tight, and on a slant (`.poster` in Recap.svelte). */
export const POSTER = 'poster text-balance font-bold';
export const LEAD = 'text-balance text-[clamp(1.25rem,2.2vw,1.75rem)] font-medium leading-snug tracking-[-0.01em]';
/** A picture and its words side by side. */
export const SPLIT =
	'relative m-auto grid w-full max-w-7xl items-center gap-10 px-[clamp(1.5rem,6vw,7rem)] py-4 md:grid-cols-2 md:gap-20';
/** One centred column. */
export const CENTER = 'relative m-auto flex w-full max-w-5xl flex-col items-center px-[clamp(1.5rem,6vw,6rem)] py-4 text-center';
/** The text column beside a picture: a size container, so `fit` measures against it. */
export const COL = 'min-w-0 [container-type:inline-size]';
export const BTN =
	'inline-flex h-12 cursor-pointer items-center gap-2 rounded-full px-6 font-semibold transition-transform active:scale-[0.98] disabled:pointer-events-none disabled:opacity-50';

/** A title's size, from its length, in its column's width (`cqi`): set to the window it ran to
 *  three lines in a narrow column and was cut off, short as it was. */
export function fit(text: string): string {
	const n = [...text].length;
	const cq = n <= 8 ? 23 : n <= 14 ? 17 : n <= 22 ? 13 : n <= 34 ? 10 : n <= 50 ? 8 : 6.5;
	return `font-size:clamp(2rem,min(${cq}cqi,15vh),7rem)`;
}
