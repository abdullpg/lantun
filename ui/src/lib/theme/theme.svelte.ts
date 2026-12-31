// The theme presets, selected from one picker and persisted to localStorage (a pure UI preference,
// no backend round-trip). Each is a full token set (background, card, sidebar, radius, …) for light
// AND dark, defined as a `.theme-<id>` class in layout.css and applied by toggling that class on
// <html>. 'default' is the exception: its tokens are the :root/.dark block itself, so `theme-default`
// is on <html> with no rule behind it.
//
// There used to be a second kind, five accent presets that only overrode --primary/--accent. The
// Primary Accent picker below does that with every colour instead of five, so they are gone (see
// LEGACY_ACCENTS for what happens to a stored one).
//
// On top of whichever preset is selected sits the *custom* layer (accent colour, background tint,
// roundness, fonts). It's inline styles too, applied after the preset, so it wins over the class
// and survives switching presets. Anything the user hasn't touched stays null and the preset shows
// through — the customization is a set of overrides, not a rival theme to maintain.

import { MODES, STYLES, type KineticMode, type KineticStyle } from '$lib/lyrics/kinetic/core';
import { SCENE_IDS } from '../rain/scenes';
import { savedView, type RainView } from '../rain/rainplaces';
import { setWebPref } from '../system/webprefs';
import { convertFileSrc } from '@tauri-apps/api/core';
import { logUi } from '../system/errlog';
import { hexToHsv, hexToOklch, isLight } from './color';
import { artworkAccent, toAccent, warmAccent } from './artcolor';
import { M3_VARS, fillVars, themeVars } from './material';
import {
	allowFontFile,
	getMatugenTheme,
	linkSyncLook,
	onMatugenThemeChanged,
	startMatugenWatcher,
	stopMatugenWatcher,
	type LinkLook
} from '../api';

export type ThemeId =
	| 'default'
	| 'catppuccin'
	| 'tokyonight'
	| 'caffeine'
	| 'neon'
	| 'breeze'
	| 'amoled'
	| 'mono'
	| 'material';

// `color` is just the picker swatch.
type Theme = { id: ThemeId; label: string; color: string };

export const THEMES: Theme[] = [
	{ id: 'default', label: 'Lantun', color: 'oklch(0.66 0.115 172)' },
	{ id: 'catppuccin', label: 'Senja', color: 'oklch(0.66 0.115 32)' },
	{ id: 'tokyonight', label: 'Samudra', color: 'oklch(0.66 0.115 262)' },
	{ id: 'caffeine', label: 'Kopi', color: 'oklch(0.66 0.092 68)' },
	{ id: 'neon', label: 'Gemerlap', color: 'oklch(0.66 0.167 340)' },
	{ id: 'breeze', label: 'Embun', color: 'oklch(0.66 0.115 228)' },
	{ id: 'amoled', label: 'AMOLED', color: 'oklch(0 0 0)' },
	{ id: 'mono', label: 'Mono', color: 'oklch(0.55 0 0)' },
	{ id: 'material', label: 'Material You', color: 'oklch(0.4955 0.1305 293.7091)' }
];

// A removed accent preset falls back to the default palette, carrying its colour over as a custom
// accent so someone who picked Blue stays blue. Rose was the default palette's own colour, so it
// carries nothing over. Hex, because that is what the custom accent layer stores.
const LEGACY_ACCENTS: Record<string, string | null> = {
	rose: null,
	blue: '#1a4eda',
	lime: '#85cc23',
	purple: '#9336ea',
	teal: '#54e9d2'
};

/** Font stacks bundled with the app (imported in layout.css). "System" needs no download. */
export const FONTS: { label: string; value: string }[] = [
	{ label: 'Google Sans', value: "'Google Sans Variable', sans-serif" },
	{ label: 'Plus Jakarta Sans', value: "'Plus Jakarta Sans Variable', sans-serif" },
	{ label: 'Manrope', value: "'Manrope Variable', sans-serif" },
	// Handwriting: for a personal feel, not for long reading. Caveat is the lightest of the three,
	// Patrick Hand the plainest, Kalam the roundest (and the only one with a real bold).
	{ label: 'Caveat', value: "'Caveat Variable', cursive" },
	{ label: 'Patrick Hand', value: "'Patrick Hand', cursive" },
	{ label: 'Kalam', value: "'Kalam', cursive" },
	{ label: 'System', value: 'ui-sans-serif, system-ui, sans-serif' }
];

/** The custom layer. `null` = untouched, so the selected preset decides. */
export type Custom = {
	accent: string | null; // hex
	hue: number | null; // 0–360, tints the default palette's neutrals
	radius: number | null; // rem
	fontSans: string | null; // a CSS font-family value
	fontHeading: string | null;
	// Font files the user loaded from disk, by absolute path. Not an override — a small library that
	// both font rows can then choose from, which is why `resetCustom` leaves it alone.
	fontFiles: string[];
};

const KEY = 'primary-theme';
const CUSTOM_KEY = 'custom-theme';
const APPEARANCE_KEY = 'appearance';
const PALETTE_CLASSES = THEMES.map((t) => `theme-${t.id}`);
/** Set on <html> while the artwork tint is live; the fill rules in layout.css hang off it. */
const TINT_CLASS = 'art-tint';
const MATUGEN_STYLE_ID = 'limusic-matugen';
const ACCENT_VARS = ['--primary', '--primary-foreground', '--accent', '--accent-foreground'];
const CUSTOM_VARS = ['--hue', '--radius', '--font-sans', '--font-heading'];
// Same two neutrals the preset accent themes pick between.
const ON_DARK = 'oklch(0.985 0 0)';
const ON_LIGHT = 'oklch(0.205 0 0)';
const HEX = /^#[0-9a-f]{6}$/i;
const HEX_ANY = /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i;
const wrapHue = (h: number) => ((h % 360) + 360) % 360;
const clampRadius = (r: number) => Math.min(4, Math.max(0, r));
const safeFont = (v: unknown): v is string => typeof v === 'string' && v.trim().length > 0 && !/[;{}]/.test(v);

function readLocal(key: string): string | null {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

/** Reactive current selection, so the picker reflects it. */
export const theme = $state<{ id: ThemeId }>({ id: 'default' });
export const custom = $state<Custom>({
	accent: null,
	hue: null,
	radius: null,
	fontSans: null,
	fontHeading: null,
	fontFiles: []
});

/** Enhanced lyrics' tuning (#591), what each reset icon in its settings card puts back. */
export const LYRICS_DEFAULTS = {
	lyricsAnim: 'none' as LyricsAnim,
	lyricsStyle: 'feather' as LyricsStyle,
	lyricsAnimStrength: 100,
	lyricsGlow: 0
};

/**
 * Looks the UI reads directly rather than through a CSS token. Same store and same reasoning as
 * the theme above (a pure UI preference, no backend round-trip), which also means a component can
 * read it during its first render instead of flashing the default while a command round-trips.
 */
export const appearance = $state({
	/** Blur the playing track's artwork behind the now-playing view. */
	artworkBackground: true,
	/** That background in all the cover's colours, rather than one faint light. */
	vividBackground: true,
	/** The background's colours drift while music plays. Full motion only. */
	livingBackground: true,
	/** Popups carry the cover's light at their top left, like the stage does (layout.css). */
	popupLight: true,
	/** The stage's glass surfaces have a lit top edge and a soft shadow. Off, they are flat. */
	glass: true,
	/** A vinyl record peeking out from behind the stage's cover. */
	vinyl: true,
	/** The wallpaper page rains whatever the app's own backdrop is. */
	wallRainOn: false,
	/** What is behind the player view and theater mode. 'auto' is the cover's wash. */
	backdrop: 'auto' as Backdrop,
	/** The moving backgrounds' strength, pace and shape size, 0..100 (`scenes.ts`). */
	/** How the sung line shows itself (layout.css, `data-lyric-fx`). */
	lyricFx: 'none' as LyricFx,
	/** The lyrics' own font stack; '' follows the theme's heading font. */
	lyricFont: '',
	/** Which side lyrics sit on, in every lyric view. 'auto' leaves each view its own. */
	lyricAlign: 'auto' as LyricAlign,
	sceneIntensity: 70,
	sceneSpeed: 45,
	sceneSize: 55,
	/** The rain's render height in pixels; 0 follows the screen. */
	rainHeight: 0 as 0 | 720 | 1080 | 1440 | 2160,
	rainFps: 30 as 30 | 60,
	/** What is outside the rainy window: one of the night places, the user's own video, the song's
	 *  cover, or a photo (`rainplaces.ts`). */
	rainView: 'harbor' as RainView,
	/** Off, the window is clear: the view alone, with no water and no sound. */
	rainFall: true,
	/** How high the rain water may rise in the window. */
	rainFill: 'puddle' as 'puddle' | 'half' | 'full',
	/** The rain behind Home, Library and the other pages too. */
	rainEverywhere: false,
	/** The rain's own sound, 0..100; 0 is off. */
	rainVolume: 0,
	rainLightning: true,
	/** Colour a cover or a photo by the time of day; the videos are left as they are. */
	rainClock: true,
	/** Lower the render resolution when frames fall behind. */
	rainAuto: true,
	/** Blur the cover behind a playlist's header. Sharp, a square cover stretched to the page's
	 *  width is often too small for it and shows its pixels (#461). */
	blurPlaylistHeader: false,
	/** The "Now playing" pill a list floats over its rows while the playing one is off screen, in
	 *  the queue and on a playlist (#366). Off for whoever finds it in the way. */
	nowPlayingPill: true,
	/** The new layout's lyric line under the cover. Off, the title sits where it did before the
	 *  line existed, and the song's lyrics are only fetched when a lyrics view asks. */
	coverLyric: true,
	/** The new layout's line under the cover reads in its romanization instead of the original
	 *  script. Apart from the lyrics tab's Romanized switch: that one adds a reading under each line,
	 *  this one swaps a line that only has room for one. */
	coverLyricRomanized: false,
	/** The new layout's album and release year after the artists (#664). */
	playerAlbum: true,
	/** Starting playback opens the now-playing view. Off, it plays and leaves you where you are (#64). */
	openPlayerOnPlay: false,
	/** Set once a saved setup has moved to the stage's defaults (see the load below). */
	stageDefaults: true,
	/** Take the accent colour from the playing track's cover, crossfading on each change. */
	artworkAccent: false,
	/** Theater mode's second and third columns (#297). Sticky, like every view toggle. */
	theaterLyrics: true,
	theaterQueue: false,
	/** Theater mode: the song's words take the stage (`KineticStage`), in the chosen style and weight. */
	theaterKinetic: false,
	kineticStyle: 'auto' as KineticStyle,
	/** The colour the kinetic palettes are turned from, as hex; '' takes it from the cover. */
	kineticColor: '',
	kineticMode: 'std' as KineticMode,
	/** How wide the lens on the stage is: 0 flat on, 100 well to one side. */
	kineticWide: 30,
	/** The cover flows behind the words instead of a flat field. */
	kineticLive: true,
	/** The kinetic styles' own pictures and fields, in place of theater's background. */
	kineticOwnBackground: false,
	/** Pictures and a few words that answer what is sung (`lyrics/kinetic/reactions.json`). */
	kineticReactions: true,
	/** Serve the kinetic stage to Wallpaper Engine or Lively on this computer; `wallKey` is in its address. */
	wallpaper: false,
	wallKey: '',
	/** The wallpaper behind the desktop icons, by Lantun itself. */
	wallDesktop: false,
	/** Darkens the wallpaper, percent. */
	wallDim: 0,
	/** A now-playing card on the wallpaper, in this corner. */
	wallCard: 'off' as 'off' | 'tl' | 'tr' | 'bl' | 'br',
	/** Derive the whole palette from Matugen. Off by default. */
	matugen: false,
	/** Theater mode: a small clock in a top corner, for a screen that hides the system clock. */
	theaterClock: true,
	theaterClockSide: 'left' as 'left' | 'right',
	/** How much the interface moves: all of it, a shorter and quieter version, or none. Drives the
	 *  `--dur-*` tokens (layout.css) through `data-motion` on <html>, and `motionMs` for JS motion. */
	motion: 'full' as 'full' | 'calm' | 'off',
	/** The lyric sweep draws every display frame instead of 30 a second (`frames.ts`). */
	smoothFrames: false,
	/** Lantun's own pointer, a tonearm head, in place of the system arrow (layout.css). */
	customCursor: false,
	/** Theater mode's heavier effects (aurora, bass bloom, breathing cover). Needs full motion. */
	theaterEffects: true,
	/** The player view's cover drifts slowly while music plays, like a looping canvas. Full motion only. */
	livingCover: false,
	theaterClockFormat: 'auto' as 'auto' | '12' | '24',
	enhancedLyrics: false,
	/** Light line-synced lyrics word by word on estimated timings. */
	lyricsWordByWord: true,
	...LYRICS_DEFAULTS,
	/** Lyrics highlight the whole line as it is sung instead of sweeping word by word. */
	lyricsWholeLine: false
});

export const LYRIC_ALIGNS = ['auto', 'left', 'center', 'right'] as const;
export type LyricAlign = (typeof LYRIC_ALIGNS)[number];

export const BACKDROPS = ['auto', ...SCENE_IDS, 'rain', 'cover', 'off'] as const;
export type Backdrop = (typeof BACKDROPS)[number];
export const LYRIC_FX = ['none', 'focus', 'pop', 'wave', 'glitch', 'glow', 'neon'] as const;
export type LyricFx = (typeof LYRIC_FX)[number];
export type LyricsAnim = 'bounce' | 'float' | 'wave' | 'pop' | 'slide' | 'none';
export type LyricsStyle = 'feather' | 'accent' | 'crisp' | 'word';
export const LYRICS_ANIMS: LyricsAnim[] = ['bounce', 'float', 'wave', 'pop', 'slide', 'none'];
export const LYRICS_STYLES: LyricsStyle[] = ['feather', 'accent', 'crisp', 'word'];

export function setAppearance(patch: Partial<typeof appearance>): void {
	Object.assign(appearance, patch);
	setWebPref(APPEARANCE_KEY, JSON.stringify(appearance));
	if (patch.motion || patch.lyricFx || patch.lyricFont !== undefined || patch.lyricAlign || patch.glass !== undefined || patch.popupLight !== undefined || patch.customCursor !== undefined) applyMotion();
}


const MOTION_LEVELS = ['full', 'calm', 'off'];
/** `data-motion` on <html>: the CSS tokens read it. */
export function applyMotion(): void {
	document.documentElement.dataset.motion = appearance.motion;
	document.documentElement.dataset.lyricFx = appearance.lyricFx;
	const root = document.documentElement;
	if (appearance.lyricFont) {
		root.style.setProperty('--font-lyrics', appearance.lyricFont);
		root.dataset.lyricFont = '';
	} else {
		root.style.removeProperty('--font-lyrics');
		delete root.dataset.lyricFont;
	}
	if (appearance.lyricAlign === 'auto') delete root.dataset.lyricAlign;
	else root.dataset.lyricAlign = appearance.lyricAlign;
	document.documentElement.dataset.glass = appearance.glass ? 'on' : 'off';
	document.documentElement.dataset.popupLight = appearance.popupLight ? 'on' : 'off';
	document.documentElement.dataset.cursor = appearance.customCursor ? 'on' : 'off';
}
/** A duration for motion done in JS (Svelte transitions, WAAPI): scaled by the setting, 0 when the
 *  setting is off or the OS asks for reduced motion. The CSS tokens do the same for CSS motion. */
export function motionMs(ms: number): number {
	if (appearance.motion === 'off') return 0;
	if (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches)
		return 0;
	return appearance.motion === 'calm' ? Math.round(ms * 0.6) : ms;
}

/**
 * What the tokens resolve to *after* the preset and the overrides are applied. The controls read
 * this so their starting position is wherever the current theme actually sits, instead of a
 * hardcoded default that goes stale the moment a preset moves it.
 */
export const effective = $state({
	hue: 326,
	radius: 0.45,
	accent: '#000000',
	fontSans: '',
	fontHeading: ''
});

/**
 * oklch/oklab/rgb/anything CSS -> hex. Painted and read back rather than taken from `fillStyle`,
 * which WebKitGTK hands straight back in whatever space it was given: reading the string only ever
 * worked for the hex accents, so every palette theme's picker opened on black. It matters more now
 * that `--primary` is a registered property (layout.css) and therefore computes to `oklab()` even
 * when it was written as a hex. '#000000' if the colour won't parse, same as before.
 */
let scratch: CanvasRenderingContext2D | null | undefined;
function toHex(color: string): string {
	// One scratch canvas, reused. A fresh 2D context per call is a native allocation the JS heap
	// measurement cannot see, and this runs on most track changes (via `applyArtworkAccent`).
	if (scratch === undefined) {
		const c = document.createElement('canvas');
		c.width = c.height = 1;
		scratch = c.getContext('2d', { willReadFrequently: true });
	}
	const ctx = scratch;
	if (!ctx) return '#000000';
	ctx.fillStyle = '#000000'; // stays, if the engine can't parse what comes next
	ctx.fillStyle = color;
	ctx.fillRect(0, 0, 1, 1);
	const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data;
	return '#' + [r, g, b].map((c) => c.toString(16).padStart(2, '0')).join('');
}

/**
 * Re-read the tokens. Called after every apply, and by the settings modal on open: toggling
 * light/dark doesn't route through here, and a palette's --primary differs between the two.
 */
export function readBack(): void {
	const cs = getComputedStyle(document.documentElement);
	const g = (n: string) => cs.getPropertyValue(n).trim();
	effective.hue = parseFloat(g('--hue')) || 0;
	effective.radius = parseFloat(g('--radius')) || 0;
	effective.accent = toHex(g('--primary'));
	effective.fontSans = g('--font-sans');
	effective.fontHeading = g('--font-heading');
}

/** Text colour for an accent fill. Also used by `ThemeMock`, which mirrors `apply` on a leaf. */
export const onAccent = (color: string) => (isLight(color) ? ON_LIGHT : ON_DARK);

export function m3Seed(color: string | null): { h: string; c: string } | null {
	const ok = color ? hexToOklch(color) : null;
	if (!ok) return null;
	return {
		h: ok.h.toFixed(1),
		c: Math.min(1.35, Math.max(0.15, ok.c / 0.1305)).toFixed(3)
	};
}

/** Write the accent quartet as inline vars on <html>, foreground picked for legibility on it. */
function setAccentVars(color: string): void {
	const root = document.documentElement;
	if (theme.id === 'material') {
		// A hue the user picked keeps the surfaces; the cover overrides it while it plays.
		const own = custom.hue !== null && !art;
		const seed = toHex(color);
		setVars(themeVars(seed, darkMode, !own));
		const hue = m3Seed(seed)?.h;
		if (hue && !own) root.style.setProperty('--hue', hue);
		return;
	}
	const fg = onAccent(color);
	root.style.setProperty('--primary', color);
	root.style.setProperty('--primary-foreground', fg);
	root.style.setProperty('--accent', color);
	root.style.setProperty('--accent-foreground', fg);
}

function setVars(vars: Record<string, string>): void {
	for (const [k, v] of Object.entries(vars)) document.documentElement.style.setProperty(k, v);
}

function apply(): void {
	const t = THEMES.find((x) => x.id === theme.id) ?? THEMES[0];
	const root = document.documentElement;
	// Reset first, so switching palettes (or clearing a custom override) never leaves the previous
	// choice's inline vars or class behind.
	[...ACCENT_VARS, ...M3_VARS, ...CUSTOM_VARS, '--art-h'].forEach((v) =>
		root.style.removeProperty(v)
	);
	root.classList.remove(...PALETTE_CLASSES, TINT_CLASS);
	root.classList.add(`theme-${t.id}`); // 'default' has no rule: :root/.dark are its tokens

	// The Matugen palette brings its own accent (its stylesheet sets it), so the custom one steps aside.
	// Mono stays black and white: a custom accent waits until another theme is picked.
	if (custom.accent && !appearance.matugen && theme.id !== 'mono') setAccentVars(custom.accent);
	// Last, so the artwork wins while it's on and the user's own theme is back the moment it isn't.
	if (art) setArtVars(art);
	if (custom.hue !== null && !(art && theme.id === 'material')) {
		root.style.setProperty('--hue', String(custom.hue));
	}
	if (custom.radius !== null) root.style.setProperty('--radius', `${custom.radius}rem`);
	if (custom.fontSans) root.style.setProperty('--font-sans', custom.fontSans);
	if (custom.fontHeading) root.style.setProperty('--font-heading', custom.fontHeading);

	readBack();
}

export function applyTheme(id: ThemeId): void {
	theme.id = THEMES.some((t) => t.id === id) ? id : THEMES[0].id;
	apply();
	setWebPref(KEY, theme.id);
	pushLook(true);
}

const persist = () => setWebPref(CUSTOM_KEY, JSON.stringify(custom));

export function setCustom(patch: Partial<Custom>): void {
	Object.assign(custom, patch);
	apply();
	persist();
	pushLook(true);
}

// --- Linked devices (src-tauri/src/services/devicelink/sync.rs) -----------------------------------------
// With "Match my other devices" on, the look travels between linked devices: the preset, the
// custom accent, hue and roundness, and the bundled fonts by the label both apps show. Font files
// stay on their own device, so one of them goes as null (the theme's own).

const fontLabel = (value: string | null) => FONTS.find((f) => f.value === value)?.label ?? null;

/** The look as linked devices share it. Radius travels in px, the phone's unit. */
export function linkLook(): LinkLook {
	return {
		theme: theme.id,
		accent: custom.accent && HEX.test(custom.accent) ? custom.accent.toLowerCase() : null,
		hue: custom.hue,
		radius_px: custom.radius === null ? null : custom.radius * 16,
		font_body: fontLabel(custom.fontSans),
		font_heading: fontLabel(custom.fontHeading)
	};
}

let lookPush: ReturnType<typeof setTimeout> | undefined;
/**
 * Tell the link what the look is. `user`: changed here by hand, so the link stamps and sends it,
 * once a dragged slider settles. Otherwise (startup, a look applied from another device) it is only
 * kept for the next device that says hello.
 */
export function pushLook(user = false): void {
	clearTimeout(lookPush);
	const send = () => linkSyncLook(linkLook(), user).catch(() => {});
	if (user) lookPush = setTimeout(send, 500);
	else send();
}

/** Another device's look, newer than ours. An unknown theme or font keeps ours; font files stay. */
export function applyLinkedLook(look: Partial<LinkLook>): void {
	if (THEMES.some((t) => t.id === look.theme)) theme.id = look.theme as ThemeId;
	const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : null);
	const font = (label: unknown, mine: string | null) =>
		typeof label === 'string' ? (FONTS.find((f) => f.label === label)?.value ?? mine) : null;
	const rawHue = num(look.hue);
	const px = num(look.radius_px);
	Object.assign(custom, {
		accent: typeof look.accent === 'string' && HEX.test(look.accent) ? look.accent.toLowerCase() : null,
		hue: rawHue === null ? null : wrapHue(rawHue),
		radius: px === null ? null : clampRadius(px / 16),
		fontSans: font(look.font_body, custom.fontSans),
		fontHeading: font(look.font_heading, custom.fontHeading)
	});
	apply();
	setWebPref(KEY, theme.id);
	persist();
	pushLook();
}

/** Drops the overrides. Loaded font *files* stay: they're assets, not a setting. */
export function resetCustom(): void {
	setCustom({ accent: null, hue: null, radius: null, fontSans: null, fontHeading: null });
}

/** True when nothing is overridden, so the UI can disable the reset. */
export function isDefaultCustom(): boolean {
	return !custom.accent && custom.hue === null && custom.radius === null && !custom.fontSans && !custom.fontHeading;
}

// --- Font files loaded from disk -------------------------------------------------------------
// Each file becomes an @font-face keyed on its filename, so it shows up in both font dropdowns
// like a bundled family. Only the path is stored: re-reading the file each launch keeps a 4 MB
// variable font out of localStorage, at the cost of the entry going dead if the file moves.

const FONT_STYLE_ID = 'custom-font-files';
let fontQueue: Promise<void> = Promise.resolve();

/** Family name for a loaded file: its base name, minus extension and anything CSS-unsafe. */
export function fileFamily(path: string): string {
	const base = path.split(/[\\/]/).pop() ?? path;
	// ponytail: two files with the same name collide on one family — last one registered wins.
	return base.replace(/\.[^.]+$/, '').replace(/[^\w \-]/g, '').trim() || 'Custom font';
}

/** Loaded files as font-dropdown entries, so they sit alongside the bundled ones. */
export function fileFonts(): { label: string; value: string }[] {
	return custom.fontFiles.map((p) => ({
		label: fileFamily(p),
		value: `'${fileFamily(p)}', sans-serif`
	}));
}

/** Drop a path from the library, and clear any font row still pointing at its family. */
function forget(path: string): void {
	custom.fontFiles = custom.fontFiles.filter((p) => p !== path);
	const gone = `'${fileFamily(path)}', sans-serif`;
	if (custom.fontSans === gone) custom.fontSans = null;
	if (custom.fontHeading === gone) custom.fontHeading = null;
}

/**
 * (Re)build the `@font-face` rules, and forget any file that has since been deleted or moved —
 * the grant is what tells us, since it checks the file exists. Without the pruning, a font that is
 * no longer on disk keeps its dropdown entry and its row keeps *claiming* to use it while the app
 * silently renders the fallback. Runs at startup and whenever the settings modal opens.
 */
export function registerFontFiles(): Promise<void> {
	const run = fontQueue
		.catch(() => {})
		.then(async () => {
			if (typeof document === 'undefined') return;
			const files = [...custom.fontFiles];
			const entries: { path: string; rule: string }[] = [];
			const missing: string[] = [];
			for (const path of files) {
				try {
					// Grant the URL before the rule exists: a font that 403s once is never retried.
					await allowFontFile(path);
				} catch {
					missing.push(path);
					continue;
				}
				entries.push({
					path,
					rule: `@font-face { font-family: '${fileFamily(path)}'; src: url(${JSON.stringify(convertFileSrc(path))}); }`
				});
			}
			const existingMissing = missing.filter((p) => custom.fontFiles.includes(p));
			if (existingMissing.length) {
				existingMissing.forEach(forget);
				persist();
				apply(); // a row that pointed at a missing font falls back to the preset's, visibly
			}
			const currentSet = new Set(custom.fontFiles);
			let el = document.getElementById(FONT_STYLE_ID);
			if (!el) {
				el = document.createElement('style');
				el.id = FONT_STYLE_ID;
				document.head.append(el);
			}
			el.textContent = entries
				.filter((e) => currentSet.has(e.path))
				.map((e) => e.rule)
				.join('\n');
		});
	fontQueue = run;
	return run;
}

/** Load a font file the user picked. Throws (for the caller to report) if it can't be granted. */
export async function addFontFile(path: string): Promise<string> {
	await allowFontFile(path);
	if (!custom.fontFiles.includes(path)) custom.fontFiles.push(path);
	persist();
	await registerFontFiles();
	return fileFamily(path);
}

export function removeFontFile(path: string): void {
	forget(path);
	persist();
	apply();
	void registerFontFiles();
}

/** First family in a font stack, unquoted — what the UI shows and matches on. */
export function familyName(stack: string): string {
	return (stack.split(',')[0] ?? '').replace(/["']/g, '').trim();
}

/**
 * Is this font family installed? Renders a string in it and compares the width against a fallback.
 * ponytail: a custom font that happens to measure exactly like monospace reads as missing. It's a
 * hint next to the input, not a gate — the font is applied either way.
 */
let fontScratch: CanvasRenderingContext2D | null | undefined;
export function fontAvailable(name: string): boolean {
	if (fontScratch === undefined) fontScratch = document.createElement('canvas').getContext('2d');
	const ctx = fontScratch;
	if (!ctx || !name.trim()) return true;
	const probe = 'mmmmmmmmmmlli';
	ctx.font = '72px monospace';
	const base = ctx.measureText(probe).width;
	ctx.font = `72px "${name}", monospace`;
	return ctx.measureText(probe).width !== base;
}

// --- Artwork colours --------------------------------------------------------------------------
// The playing cover's colour, layered on top of the preset and the custom accent, so switching it
// off puts the user's own theme straight back. Not persisted: it's derived from whatever is
// playing, and the next track overwrites it.
//
// Two things come out of one colour: the accent quartet (inline vars, as everywhere else) and
// --art-h, the hue the fill rules in layout.css are derived from.
//
// Only fills are tinted. Tinting text and borders too is what made the app unusable after a night
// of playback (#217): a root custom property invalidates every element that inherits it, and
// repainting every text run in a new colour cost ~20 MB per track change that WebKitGTK never gave
// back. Measurements are in the `--- Artwork tint ---` comment in layout.css.
//
// The accent changes in one step. It used to crossfade (first a requestAnimationFrame loop, then a
// CSS transition over @property-registered vars), and both spent whole-document restyles on a
// decoration: see the comment where those registrations used to be in layout.css.

let art: { h: number; hex: string } | null = null;
let wanted = '';
// Light or dark, as mode-watcher reports it. Not read off the `.dark` class: mode-watcher flips that
// a frame after `mode.current` changes, so a re-band on the toggle read the old mode and gave light
// mode the dark accent and dark mode the light one until the next track.
let darkMode = false;

// The window can be closed to the tray with playback carrying on, and WebKitGTK does not tell the
// page (`document.visibilityState` stays "visible"), so Rust does: `ui-visible`, from tray.rs.
// Restyling the document for a window nobody can see is not just wasted work: the web process
// holds on to every one of those restyles until the window is mapped again, so a night in the tray
// grows unbounded and then hands it all back the moment the user opens the app.
let uiVisible = true;
let restyleWanted = false;

/** Skip the artwork restyle while the window is hidden; run the last one when it comes back. */
function restyle(): void {
	if (!uiVisible) {
		restyleWanted = true;
		return;
	}
	apply();
}

export function setUiVisible(visible: boolean): void {
	uiVisible = visible;
	if (visible && restyleWanted) {
		restyleWanted = false;
		apply();
	}
}

/**
 * Push the current artwork colour into the accent vars and the tint hue. The cover's colour is
 * stored raw and banded here, so the light/dark decision is re-made on every apply instead of being
 * frozen into the cache at decode time (#137).
 */
function setArtVars(c: { h: number; hex: string }): void {
	if (theme.id === 'material') return setAccentVars(c.hex);
	// AMOLED stays black in light mode (layout.css), so the tint and the accent band stay dark too.
	const dark = darkMode || theme.id === 'amoled';
	setAccentVars(toAccent(c.hex, dark));
	setVars(fillVars(c.hex, dark));
	document.documentElement.style.setProperty('--art-h', c.h.toFixed(1));
	document.documentElement.classList.add(TINT_CLASS);
}

/**
 * Point the theme at a cover URL. `null`/undefined (setting off, nothing playing) drops the layer
 * immediately. An unreadable or colourless cover drops it too once decoded: keeping the last
 * track's colour paints this one in a cover it doesn't have (#522).
 */
export function applyArtworkAccent(url: string | undefined | null): void {
	wanted = url ?? '';
	if (!url) {
		if (art) {
			art = null;
			restyle();
		}
		return;
	}
	artworkAccent(url)
		.then((hex) => {
			if (wanted !== url) return; // a faster track change already won
			const hsv = hex ? hexToHsv(hex) : null;
			const next = hsv ? { h: hsv.h, hex: hex! } : null;
			if (art?.hex === next?.hex) return; // same colour (a repeat, the queue moved), or theme already
			art = next;
			restyle(); // through the normal path, so `effective` and the pickers agree
		})
		.catch(() => {});
}

/** Re-band the artwork accent after a light/dark flip. No restyle when the setting is off. */
export function refreshArtworkAccent(dark: boolean): void {
	darkMode = dark;
	// Material's inline roles are per mode, so a custom accent needs them again too.
	if (art || theme.id === 'material') restyle();
}

/** Decode a cover the user is about to hear, so its colour is ready the instant the track flips. */
export function prewarmArtworkAccent(url: string | undefined | null): void {
	if (url) warmAccent(url);
}

function applyMatugenTheme(css: string | null): void {
	let style = document.getElementById(MATUGEN_STYLE_ID) as HTMLStyleElement | null;
	if (!css) {
		style?.remove();
		document.documentElement.classList.remove('matugen-theme');
		apply();
		return;
	}
	if (!style) {
		style = document.createElement('style');
		style.id = MATUGEN_STYLE_ID;
		document.head.prepend(style);
	}
	style.textContent = css;
	document.documentElement.classList.add('matugen-theme');
	apply();
}

let matugenUnlisten: (() => void) | null = null;
let matugenQueue = Promise.resolve();

/** Start or stop following the Matugen file to match the switch. Queued, so a fast off/on can't interleave. */
export function syncMatugen(): Promise<void> {
	matugenQueue = matugenQueue
		.then(async () => {
			if (appearance.matugen && !matugenUnlisten) {
				const unlisten = await onMatugenThemeChanged(applyMatugenTheme);
				matugenUnlisten = unlisten;
				try {
					await startMatugenWatcher();
					applyMatugenTheme(await getMatugenTheme());
				} catch (e) {
					unlisten();
					if (matugenUnlisten === unlisten) matugenUnlisten = null;
					throw e;
				}
			} else if (!appearance.matugen && matugenUnlisten) {
				matugenUnlisten();
				matugenUnlisten = null;
				await stopMatugenWatcher();
				applyMatugenTheme(null);
			}
		})
		.catch((e) => logUi('error', `Matugen: ${String(e)}`));
	return matugenQueue;
}

/** Apply the stored theme + customization on startup (defaults to the default palette, no overrides). */
export function initTheme(): void {
	readStored();
	applyMotion();
	apply();
	if (appearance.matugen) void syncMatugen();
	// Async (each file needs its URL granted first), so the app paints in the fallback font for a
	// frame or two before a loaded font swaps in.
	if (custom.fontFiles.length) void registerFontFiles();
}

// The floating lyrics and the mini player are windows of their own on the same storage: a theme,
// colour, font or lyric look changed in the app reaches them as it is changed.
if (typeof window !== 'undefined')
	window.addEventListener('storage', (e) => {
		if (e.key !== KEY && e.key !== CUSTOM_KEY && e.key !== APPEARANCE_KEY) return;
		const matugen = appearance.matugen;
		const fonts = custom.fontFiles.join();
		// Saved `null` means "back to the theme's own", which reading alone would skip.
		Object.assign(custom, { accent: null, hue: null, radius: null, fontSans: null, fontHeading: null });
		readStored();
		applyMotion();
		apply();
		if (appearance.matugen !== matugen) void syncMatugen();
		if (custom.fontFiles.join() !== fonts) void registerFontFiles();
	});

function readStored(): void {
	const stored = readLocal(KEY);
	theme.id = THEMES.some((t) => t.id === stored) ? (stored as ThemeId) : 'default';
	try {
		const saved = JSON.parse(readLocal(CUSTOM_KEY) ?? '{}');
		// Only keys we know about, only the shape we expect: a hand-edited or older localStorage
		// entry must not be able to write arbitrary properties into the inline style.
		if (typeof saved?.accent === 'string' && HEX_ANY.test(saved.accent.trim())) {
			custom.accent = saved.accent.trim().toLowerCase();
		}
		for (const k of ['fontSans', 'fontHeading'] as const) {
			if (safeFont(saved?.[k])) custom[k] = saved[k];
		}
		if (typeof saved?.hue === 'number' && Number.isFinite(saved.hue)) {
			custom.hue = wrapHue(saved.hue);
		}
		if (typeof saved?.radius === 'number' && Number.isFinite(saved.radius)) {
			custom.radius = clampRadius(saved.radius);
		}
		if (Array.isArray(saved?.fontFiles)) {
			custom.fontFiles = saved.fontFiles.filter((p: unknown) => typeof p === 'string');
		}
	} catch {
		// unparseable — start clean
	}
	if (stored && stored in LEGACY_ACCENTS) {
		const hex = LEGACY_ACCENTS[stored];
		if (hex && !custom.accent) {
			custom.accent = hex;
			persist();
		}
		setWebPref(KEY, theme.id); // migrated once, not on every launch
	}
	try {
		const saved = JSON.parse(readLocal(APPEARANCE_KEY) ?? '{}');
		for (const k of [
			'artworkBackground',
			'vividBackground',
			'livingBackground',
			'popupLight',
			'blurPlaylistHeader',
			'nowPlayingPill',
			'coverLyric',
			'coverLyricRomanized',
			'playerAlbum',
			'openPlayerOnPlay',
			'artworkAccent',
			'theaterLyrics',
			'theaterQueue',
			'theaterKinetic',
			'wallpaper',
			'matugen',
			'glass',
			'vinyl',
			'stageDefaults',
			'theaterClock',
			'theaterEffects',
			'livingCover',
			'enhancedLyrics',
			'lyricsWordByWord',
			'lyricsWholeLine',
			'smoothFrames',
			'wallRainOn', 'wallDesktop', 'kineticLive', 'kineticOwnBackground', 'kineticReactions',
			'customCursor',
			'rainFall', 'rainEverywhere', 'rainLightning', 'rainClock', 'rainAuto'
		] as const) {
			if (typeof saved?.[k] === 'boolean') appearance[k] = saved[k];
		}
		// Not booleans, so they are not in the list above: one value each, checked on its own.
		if (saved?.theaterClockSide === 'left' || saved?.theaterClockSide === 'right')
			appearance.theaterClockSide = saved.theaterClockSide;
		if (MOTION_LEVELS.includes(saved?.motion)) appearance.motion = saved.motion;
		if (STYLES.includes(saved?.kineticStyle)) appearance.kineticStyle = saved.kineticStyle;
		if (typeof saved?.kineticColor === 'string' && (saved.kineticColor === '' || HEX.test(saved.kineticColor)))
			appearance.kineticColor = saved.kineticColor;
		if (MODES.includes(saved?.kineticMode)) appearance.kineticMode = saved.kineticMode;
		if (typeof saved?.kineticWide === 'number' && Number.isFinite(saved.kineticWide))
			appearance.kineticWide = Math.min(100, Math.max(0, saved.kineticWide));
		if (typeof saved?.wallDim === 'number' && Number.isFinite(saved.wallDim))
			appearance.wallDim = Math.min(90, Math.max(0, saved.wallDim));
		if (['off', 'tl', 'tr', 'bl', 'br'].includes(saved?.wallCard)) appearance.wallCard = saved.wallCard;
		if (typeof saved?.wallKey === 'string' && /^[0-9a-f]{32}$/.test(saved.wallKey)) appearance.wallKey = saved.wallKey;
		if (BACKDROPS.includes(saved?.backdrop)) appearance.backdrop = saved.backdrop;
		// The scenes that were replaced, to the one nearest each.
		else if (saved?.backdrop === 'aurora') appearance.backdrop = 'ridges';
		else if (saved?.backdrop === 'pulse') appearance.backdrop = 'groove';
		else if (saved?.backdrop === 'orbs' || saved?.backdrop === 'blobs') appearance.backdrop = 'sand';
		else if (saved?.backdrop === 'mesh') appearance.backdrop = 'halftone';
		if (LYRIC_FX.includes(saved?.lyricFx)) appearance.lyricFx = saved.lyricFx;
		if (saved?.lyricFont === '' || safeFont(saved?.lyricFont)) appearance.lyricFont = saved.lyricFont;
		if (LYRIC_ALIGNS.includes(saved?.lyricAlign)) appearance.lyricAlign = saved.lyricAlign;
		if ([0, 720, 1080, 1440, 2160].includes(saved?.rainHeight)) appearance.rainHeight = saved.rainHeight;
		if (saved?.rainFps === 30 || saved?.rainFps === 60) appearance.rainFps = saved.rainFps;
		appearance.rainView = savedView(saved?.rainView);
		if (['puddle', 'half', 'full'].includes(saved?.rainFill)) appearance.rainFill = saved.rainFill;
		if (typeof saved?.rainVolume === 'number' && Number.isFinite(saved.rainVolume))
			appearance.rainVolume = Math.min(100, Math.max(0, saved.rainVolume));
		for (const k of ['sceneIntensity', 'sceneSpeed', 'sceneSize'] as const) {
			if (typeof saved?.[k] === 'number' && Number.isFinite(saved[k]))
				appearance[k] = Math.min(100, Math.max(0, saved[k]));
		}
		if (['auto', '12', '24'].includes(saved?.theaterClockFormat))
			appearance.theaterClockFormat = saved.theaterClockFormat;
		if (LYRICS_ANIMS.includes(saved?.lyricsAnim)) appearance.lyricsAnim = saved.lyricsAnim;
		if (LYRICS_STYLES.includes(saved?.lyricsStyle)) appearance.lyricsStyle = saved.lyricsStyle;
		if (typeof saved?.lyricsAnimStrength === 'number' && Number.isFinite(saved.lyricsAnimStrength)) {
			appearance.lyricsAnimStrength = Math.min(200, Math.max(25, saved.lyricsAnimStrength));
		}
		if (typeof saved?.lyricsGlow === 'number' && Number.isFinite(saved.lyricsGlow)) {
			appearance.lyricsGlow = Math.min(100, Math.max(0, saved.lyricsGlow));
		}
		// Once: the stage shows what is playing, so a setup saved before it no longer jumps to the
		// player view on play. Settings can turn that back on.
		if (saved && !saved.stageDefaults) {
			appearance.openPlayerOnPlay = false;
			appearance.stageDefaults = true;
		}
	} catch {
		// unparseable — keep the defaults
	}
}