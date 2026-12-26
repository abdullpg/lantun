// Numbers, dates and units in the app's language, for the Recap slides. Plain functions that read
// the locale when called, so a template that calls them follows a language change.
import { currentLocale, t } from '$lib/i18n.svelte';
import { tagOf } from '$lib/library/stats';
import type { Yoy } from '$lib/library/recap';

/** The BCP 47 tag of the app's language. */
export const tag = () => tagOf(currentLocale.id);

const cache = new Map<string, Intl.NumberFormat>();
const nf = (style?: 'percent') => {
	const key = `${tag()}|${style ?? ''}`;
	let f = cache.get(key);
	if (!f) cache.set(key, (f = new Intl.NumberFormat(tag(), { style })));
	return f;
};
export const num = (n: number) => nf().format(n);
export const percent = (n: number) => nf('percent').format(n);
export const fmt = (opts: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(tag(), opts);
export const long = (unit: 'minute' | 'hour' | 'day', n: number) =>
	new Intl.NumberFormat(tag(), { style: 'unit', unit, unitDisplay: 'long' }).format(n);
/** The word of "18,572 minutes", to set under the big number. */
export const unitWord = (unit: 'minute', n: number) =>
	new Intl.NumberFormat(tag(), { style: 'unit', unit, unitDisplay: 'long' })
		.formatToParts(n)
		.filter((p) => p.type === 'unit')
		.map((p) => p.value)
		.join('');
export const hourName = (h: number) => fmt({ hour: 'numeric' }).format(new Date(2026, 0, 4, h));
export const plays = (n: number) => t('library.play_count', { count: num(n) });
/** "+24%", "-12%", "0%" from a whole percent. */
export const signedPercent = (n: number) =>
	new Intl.NumberFormat(tag(), { style: 'percent', signDisplay: 'exceptZero' }).format(n / 100);
/** The year against the last one, in a sentence (the slide and the share card). */
export const yoyLine = (y: Yoy) =>
	y.dir === 'same'
		? t('recap.yoy_same')
		: t(y.dir === 'up' ? 'recap.yoy_more' : 'recap.yoy_less', { n: num(Math.abs(y.percent)) });
/** Where this year's #1 came from in last year's list (`Yoy.artist.moved`). */
export function movedLine(kind: 'artist' | 'song', name: string, moved: number | null): string {
	const how = moved === null ? 'new' : moved === 0 ? 'same' : moved === 1 ? 'up_one' : 'up';
	return t(`recap.yoy_${kind}_${how}`, { [kind]: name, n: num(moved ?? 0) });
}
