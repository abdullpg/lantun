import type { Component } from 'svelte';
import type { ListeningStats, SongItem } from '$lib/api';
import type { RecapCard } from './card.svelte';
import type { RecapData } from './data.svelte';

/** A slide's colours, set together: `ink` is the text on `bg`, `popInk` the text on `pop`. */
export type Pal = { bg: string; ink: string; pop: string; popInk: string; sky?: string };

/** What every slide component gets as props. Everything else comes from `getRecap()`. */
export interface SlideProps {
	stats: ListeningStats;
}

/** The Recap's shared state and actions, for the slides (`getRecap()` in context.ts). */
export interface RecapCtx {
	year: number;
	/** The year's window, unix secs: `[since, until)`. */
	since: number;
	until: number;
	/** Go to slide `i` (clamped). */
	go: (i: number) => void;
	next: () => void;
	/** Back to the first slide with the guessing game reset. */
	restart: () => void;
	/** Prefetched extras (the clock's songs, the song's days, artist photos), cover fallbacks. */
	data: RecapData;
	/** The share card: drawn once, when the last slide first comes up. */
	card: RecapCard;
	/** The guessing game: the top three in an order fixed for this opening, and the pick. */
	guess: { readonly choices: SongItem[]; picked: number | null };
}

/** One entry of the story (`SLIDES` in slides.ts). */
export interface SlideDef {
	id: string;
	component: Component<SlideProps>;
	/** Truthy when the slide has something to tell for these stats; otherwise it is skipped. */
	show: (s: ListeningStats, data: RecapData) => unknown;
	pal: Pal | ((s: ListeningStats) => Pal);
	/** The song its soundtrack plays; omitted or `undefined` keeps the one already playing. */
	sound?: (s: ListeningStats, r: RecapCtx) => SongItem | undefined;
}
