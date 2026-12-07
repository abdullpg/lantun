// Numbers, dates and units in the app's language, for the Recap slides. Plain functions that read
// the locale when called, so a template that calls them follows a language change.
import { currentLocale, t } from '$lib/i18n.svelte';
import { tagOf } from '$lib/stats';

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
