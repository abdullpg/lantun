// Material 3 colour roles from one seed, for the Material theme and the artwork tint
// (theme.svelte.ts). Pinned to 0.3.0: 0.4.0's ESM imports have no extensions, so node can't load it.
import {
	Hct,
	SchemeTonalSpot,
	SchemeVibrant,
	argbFromHex,
	hexFromArgb
} from '@material/material-color-utilities';

const hct = (seed: string) => Hct.fromInt(argbFromHex(seed));

/** Every token of the Material theme. `surfaces: false` keeps to the accent, for a user's own hue. */
export function themeVars(seed: string, dark: boolean, surfaces = true): Record<string, string> {
	const s = new SchemeTonalSpot(hct(seed), dark, 0);
	const accent = {
		'--primary': s.primary,
		'--primary-foreground': s.onPrimary,
		'--ring': s.primary,
		'--chart-1': s.primary,
		'--sidebar-primary': s.primary,
		'--sidebar-primary-foreground': s.onPrimary,
		'--sidebar-ring': s.primary
	};
	const rest = {
		'--background': s.surface,
		'--foreground': s.onSurface,
		'--card': s.surfaceContainer,
		'--card-foreground': s.onSurface,
		'--popover': s.surfaceContainerHigh,
		'--popover-foreground': s.onSurface,
		'--secondary': s.secondaryContainer,
		'--secondary-foreground': s.onSecondaryContainer,
		'--muted': s.surfaceContainerHigh,
		'--muted-foreground': s.onSurfaceVariant,
		'--accent': s.secondaryContainer,
		'--accent-foreground': s.onSecondaryContainer,
		'--border': s.outlineVariant,
		'--input': s.outlineVariant,
		'--outline': s.outline,
		'--sidebar': s.surfaceContainerLow,
		'--sidebar-foreground': s.onSurface,
		'--sidebar-accent': s.surfaceContainerHigh,
		'--sidebar-accent-foreground': s.onSurface,
		'--sidebar-border': s.outlineVariant,
		'--m3-surface-container-low': s.surfaceContainerLow,
		'--m3-surface-container': s.surfaceContainer,
		'--m3-surface-container-high': s.surfaceContainerHigh
	};
	return hexed(surfaces ? { ...rest, ...accent } : accent);
}

/** The fills the artwork tint paints in the other themes (theme.css, `.art-tint`). Fills only:
 *  text and borders stay put (#217). Vibrant, because TonalSpot's neutrals read as grey. */
export function fillVars(seed: string, dark: boolean): Record<string, string> {
	const s = new SchemeVibrant(hct(seed), dark, 0);
	const card = dark ? s.surfaceContainer : s.surfaceContainerLowest;
	return hexed({
		'--art-card': card,
		'--art-popover': card,
		'--art-secondary': s.surfaceContainerHighest,
		'--art-muted': s.surfaceContainerHigh,
		'--art-sidebar': s.surfaceContainerLow,
		'--art-sidebar-accent': s.surfaceContainerHigh
	});
}

const hexed = (vars: Record<string, number>): Record<string, string> =>
	Object.fromEntries(Object.entries(vars).map(([k, v]) => [k, hexFromArgb(v)]));

/** Every inline var the two above can set, for the reset in `apply`. */
export const M3_VARS = Object.keys({ ...themeVars('#6750a4', false), ...fillVars('#6750a4', false) });
