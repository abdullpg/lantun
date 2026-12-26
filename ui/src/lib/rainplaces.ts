// What can be outside the rainy window. The places are night-time loops shipped in static/rain
// (credits and licences in static/rain/CREDITS.md); the user picks one, the clock never does.

export const PLACES = ['harbor', 'road', 'city', 'towers', 'window'] as const;
export type Place = (typeof PLACES)[number];
/** A place, the user's own video, the song's cover or the user's photo. */
export type RainView = Place | 'video' | 'cover' | 'photo';

export const isPlace = (v: unknown): v is Place => (PLACES as readonly unknown[]).includes(v);

/** A saved setting read back: anything unknown, the old drawn street included, opens on the harbour. */
export const savedView = (v: unknown): RainView => (isPlace(v) || v === 'video' || v === 'cover' || v === 'photo' ? v : 'harbor');

/** Shown under the picker; CC BY-SA asks for the name to be seen. */
export const CREDITS: Record<Place, string> = {
	harbor: 'Myousry6666 · Wikimedia Commons · CC BY-SA 4.0',
	road: 'Coverr',
	city: 'slavikfi · Wikimedia Commons · CC0',
	towers: 'Coverr',
	window: 'Mixkit'
};

/** How far the scene is faded into the page colour, 0 to 1, so the text over it can be read: little
 *  behind the player, more behind pages full of small print, and most under a light theme, whose
 *  text is dark while the scene is night. */
export function veil(filmed: boolean, pages: boolean, light: boolean): number {
	if (light) return pages ? 0.8 : 0.76;
	if (filmed) return pages ? 0.55 : 0.34;
	return pages ? 0.68 : 0.46;
}
