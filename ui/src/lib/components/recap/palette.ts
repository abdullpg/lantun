// Limusic's lime and red and a few loud friends, not the theme's: each slide is a field of its own
// colour with its own ink (see Recap.svelte).
import { burst } from '$lib/recap';
import type { Daypart } from '$lib/stats';
import type { Pal } from './types';

const LIME = '#B8F53A';
const RED = '#F21B3F';
const INK = '#0D0B14';
const CREAM = '#FFF6EA';
const VIOLET = '#5B2EFF';
const LEMON = '#FFE14D';
const PINK = '#FF5CA8';
export const CONFETTI = [LIME, RED, LEMON, VIOLET, PINK, CREAM];
/** The starburst of the stickers. */
export const BURST = burst(14, 0.8);

export const PAL = {
	intro: { bg: LIME, ink: INK, pop: RED, popInk: CREAM },
	first: { bg: VIOLET, ink: CREAM, pop: LEMON, popInk: INK },
	time: { bg: '#FF7A1A', ink: INK, pop: VIOLET, popInk: CREAM },
	months: { bg: '#1B1464', ink: CREAM, pop: LEMON, popInk: INK },
	streak: { bg: '#12C9A6', ink: INK, pop: CREAM, popInk: INK },
	repeat: { bg: VIOLET, ink: CREAM, pop: LIME, popInk: INK },
	weekdays: { bg: '#0F4C3A', ink: CREAM, pop: LIME, popInk: INK },
	yoy: { bg: CREAM, ink: INK, pop: VIOLET, popInk: CREAM },
	guess: { bg: INK, ink: CREAM, pop: LIME, popInk: INK },
	song: { bg: RED, ink: CREAM, pop: LIME, popInk: INK },
	artist: { bg: '#1F6BFF', ink: CREAM, pop: LEMON, popInk: INK },
	album: { bg: LEMON, ink: INK, pop: RED, popInk: CREAM },
	discovery: { bg: '#FF7AB8', ink: INK, pop: LIME, popInk: INK },
	decade: { bg: '#3B1252', ink: CREAM, pop: LEMON, popInk: INK },
	type: { bg: PINK, ink: INK, pop: VIOLET, popInk: CREAM },
	outro: { bg: INK, ink: CREAM, pop: LIME, popInk: INK }
} satisfies Record<string, Pal>;

// The listening clock wears the sky of the part of the day it found.
const STARS = Array.from({ length: 30 }, (_, i) => {
	const s = (1 + (i % 3) * 0.7).toFixed(1);
	return `radial-gradient(${s}px ${s}px at ${((i * 37.3) % 100).toFixed(1)}% ${((i * 61.7) % 75).toFixed(1)}%, #fff, transparent)`;
}).join(',');
export const SKY: Record<Daypart, Pal> = {
	morning: {
		bg: '#FFB38A',
		ink: '#2A0E00',
		pop: RED,
		popInk: CREAM,
		sky: 'radial-gradient(circle at 86% 18%, #FFE9A8 0 9vmin, rgb(255 233 168 / 0.35) 9.5vmin 15vmin, transparent 30vmin)'
	},
	afternoon: {
		bg: '#7CD4FF',
		ink: '#06213A',
		// Red, not the lemon the dark skies use: lemon on light blue is 1.3:1.
		pop: RED,
		popInk: CREAM,
		sky: 'radial-gradient(circle at 84% 16%, #FFF3B0 0 9vmin, rgb(255 243 176 / 0.4) 9.5vmin 15vmin, transparent 28vmin)'
	},
	evening: {
		bg: '#FF6B4A',
		ink: CREAM,
		pop: LEMON,
		popInk: INK,
		sky: 'radial-gradient(circle at 50% 108%, #FFD36E 0 18vmin, transparent 18.5vmin), linear-gradient(#FF6B4A, #C2307A 62%, #5B2EFF)'
	},
	night: {
		bg: '#0B1030',
		ink: '#EAF0FF',
		pop: LEMON,
		popInk: INK,
		sky: `radial-gradient(circle at 84% 20%, #FFF4D6 0 6vmin, rgb(255 244 214 / 0.18) 6.5vmin 13vmin, transparent 24vmin), ${STARS}`
	}
};
