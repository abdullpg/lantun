// UI language. localStorage is the source of truth, for the same reason the theme lives there: the
// first paint has to be in the right language, and an async read paints English and flips a frame
// later. Rust gets a copy too, because YouTube's own text is part of the language: see
// `pushLocaleToRust`.
import { setWebPref } from './system/webprefs';
import { browser } from '$app/env';
import { invoke } from '@tauri-apps/api/core';
import { translations, LOCALES, type LocaleId, type Translations } from './locales';
import { coverage, pickLocale } from './lyrics/langlist';

export type { LocaleId };

/** Every dot path through the catalog: `'nav.home' | 'player.play' | …`. */
type NestedKeyOf<ObjectType extends object> = {
	[Key in keyof ObjectType & (string | number)]: ObjectType[Key] extends object
		? `${Key}` | `${Key}.${NestedKeyOf<ObjectType[Key]>}`
		: `${Key}`;
}[keyof ObjectType & (string | number)];

export type TranslationKey = NestedKeyOf<Translations>;

const LOCALE_STORAGE_KEY = 'limusic_locale';
const RTL_LOCALES = /^(?:ar|he)(?:$|[-_])/i;

/**
 * The saved language, else the system one if we have a catalog for it, else English.
 *
 * Read synchronously at module load so the first paint is already in the right language: an async
 * read paints English and flips a frame later, on every launch.
 */
function getInitialLocale(): LocaleId {
	if (!browser) return 'en'; // prerender pass: no window, and nothing it renders is kept
	let saved: string | null = null;
	try {
		saved = localStorage.getItem(LOCALE_STORAGE_KEY);
	} catch {
		saved = null;
	}
	// hasOwn, not `in`: localStorage is user-writable, and `in` would accept 'constructor'.
	if (saved && Object.hasOwn(translations, saved)) return saved as LocaleId;
	const hit = pickLocale(Object.keys(translations), navigator.language ?? '');
	return (hit as LocaleId) ?? 'en';
}

let activeLocale = $state<LocaleId>(getInitialLocale());

/** The page says which language and text direction it is in, for screen readers and RTL layouts. */
function announce(locale: string): void {
	if (!browser) return;
	const html = document.documentElement;
	html.lang = locale.replace('_', '-');
	html.dir = RTL_LOCALES.test(locale) ? 'rtl' : 'ltr';
}
announce(activeLocale);

/**
 * Tell Rust which language to ask YouTube for (`hl`). Home shelf titles, the mood chips, playlist
 * subtitles and auto-playlist names are YouTube's strings, not ours, so a Korean UI on `hl=en` reads
 * half English (#274). Stored in SQLite there: the first home fetch of the next launch happens before
 * this module could push anything, so Rust has to already know.
 *
 * `initApp` reconciles the two at startup, for the launches where nobody touched this picker.
 */
export function pushLocaleToRust(locale: LocaleId): Promise<void> {
	return invoke<void>('set_setting', { key: 'locale', value: locale }).catch(() => {});
}

export function setLocale(locale: LocaleId): Promise<void> {
	if (!Object.hasOwn(translations, locale)) return Promise.resolve();
	activeLocale = locale;
	announce(locale);
	setWebPref(LOCALE_STORAGE_KEY, locale);
	return pushLocaleToRust(locale);
}

/** Reactive: every `t()` in the markup re-runs when this changes. */
export const currentLocale = {
	get id() {
		return activeLocale;
	},
	/** For `Intl` and `toLocale*`, which throw on the catalog id's underscore (`pt_BR`). */
	get tag() {
		return activeLocale.replace('_', '-');
	}
};

function getNestedValue(obj: unknown, path: string): unknown {
	let acc: unknown = obj;
	for (const part of path.split('.')) {
		if (acc === null || typeof acc !== 'object' || !Object.hasOwn(acc, part)) return undefined;
		acc = (acc as Record<string, unknown>)[part];
	}
	return acc;
}

/**
 * Translate a key, falling back to English for anything the active catalog is missing or blank.
 *
 * `key` is typed against the English catalog, so a typo or a key that was never added is a build
 * error rather than a literal `home.remove_shortcut` rendered in the UI.
 *
 *   t('nav.home')
 *   t('settings.about.version', { version: '0.5.5' })
 */
export function t(key: TranslationKey, params?: Record<string, string | number>): string {
	let str = getNestedValue(translations[activeLocale], key);
	// Weblate writes an untranslated string as "", so empty counts as missing: a half-finished
	// catalog must render English, not a blank label.
	if (typeof str !== 'string' || str === '') str = getNestedValue(translations.en, key);
	if (typeof str !== 'string') return key;
	const text = brand(key, str);
	if (!params) return text;
	return text.replace(/\{(\w+)\}/g, (_, k) => (params[k] !== undefined ? String(params[k]) : `{${k}}`));
}

/** The app is Lantun; the catalogs stay upstream's so their translation updates merge clean. Keys
 *  about upstream's own services (Limusic Lyrics and its account, Discord, donations) keep theirs. */
function brand(key: string, str: string): string {
	const upstream = /^(limusic|lyrics|lyrics_editor|review|team)\.|contributing|discord|kofi/.test(key);
	return upstream ? str : str.replaceAll('Limusic', 'Lantun');
}

/** The English string whatever the active language: the settings search matches it too. */
export function tEn(key: TranslationKey): string {
	const str = getNestedValue(translations.en, key);
	return typeof str === 'string' ? brand(key, str) : key;
}

/**
 * How much of each catalog Weblate has actually landed, 0..1, so the picker can say a language is
 * half English before someone picks it and finds out the hard way.
 *
 * Counted once at module load: the catalogs are bundled and nothing here changes at runtime.
 */
export const COVERAGE: Record<LocaleId, number> = (() => {
	const ids = Object.keys(translations) as LocaleId[];
	return Object.fromEntries(
		ids.map((id) => [id, coverage(translations[id], translations.en)])
	) as Record<LocaleId, number>;
})();

export { LOCALES };