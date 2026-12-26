// What the floating lyrics window (Rust `lyricswindow.rs`) shows. Pure, so `floatinglyrics.check.ts`
// can pin it down: the window is transparent, and any state that drew nothing would leave the user
// an invisible window they cannot find to close.
import type { Lyrics } from '../api';

export type FloatingView = 'idle' | 'loading' | 'none' | 'instrumental' | 'lines';

/** `id` and `lyrics` are `nowLyrics`: whose lyrics this window holds, and what they are. */
export function floatingView(
	nowId: string | undefined,
	id: string,
	lyrics: Lyrics | null
): FloatingView {
	if (!nowId) return 'idle';
	if (id !== nowId) return 'loading';
	if (!lyrics) return 'none';
	if (lyrics.instrumental) return 'instrumental';
	// The line under the cover draws synced lyrics only; plain text has no "current line".
	return lyrics.synced && lyrics.lines.length ? 'lines' : 'none';
}
