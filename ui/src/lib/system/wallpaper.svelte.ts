// Wallpaper mode, the app's side: while it is on, serve the page and keep telling it what is playing,
// its lyrics and how the kinetic stage is set. The page is `components/shell/WallStage.svelte`.
import { wallDesktop, wallListen, wallPublish, wallStart, wallStop, wallWatchers } from '$lib/api/system';
import { playback, toast } from '$lib/player/player.svelte';
import { lyricsFor, nowLyrics, setNowLyrics } from '$lib/lyrics/nowlyrics.svelte';
import { appearance } from '$lib/theme/theme.svelte';
import { prefs } from '$lib/components/lyrics/LyricsView.svelte';
import { thumb } from '$lib/library/thumb';

/** The theme as the stage reads it: the page has no theme of its own to fall back on. */
const INK = ['--background', '--foreground', '--primary', '--primary-foreground', '--accent', '--accent-foreground', '--muted', '--muted-foreground', '--font-heading', '--font-sans'];

/** The cover as a picture the page can open: ours is often a file on this machine (`thumbcache`),
 *  which a browser outside the app cannot read. */
async function carried(url: string): Promise<string> {
	try {
		const img = new Image();
		img.crossOrigin = 'anonymous';
		img.src = thumb(url, 600)!;
		await img.decode();
		const k = Math.min(1, 720 / img.naturalWidth);
		const canvas = document.createElement('canvas');
		canvas.width = Math.round(img.naturalWidth * k);
		canvas.height = Math.round(img.naturalHeight * k);
		canvas.getContext('2d')!.drawImage(img, 0, 0, canvas.width, canvas.height);
		return canvas.toDataURL('image/jpeg', 0.86);
	} catch {
		return url; // offline or tainted: the page tries the address itself
	}
}

export const wallAddress = (key: string) => `http://127.0.0.1:47615/wall?k=${key}`;

export function serveWallpaper(): () => void {
	return $effect.root(() => {
		const on = $derived(appearance.wallpaper && !!appearance.wallKey);
		$effect(() => {
			if (!on) return;
			wallStart(appearance.wallKey).catch((e) => toast.error(String(e)));
			return () => void wallStop();
		});
		$effect(() => {
			if (!on || !appearance.wallDesktop) return;
			wallDesktop(appearance.wallKey).catch((e) => toast.error(String(e)));
			return () => void wallDesktop(null);
		});
		// The page can't hear the music: its levels are sent while a page is open and something
		// on it moves to them.
		const audible = $derived(on && (appearance.kineticMode === 'max' || appearance.wallRainOn || appearance.backdrop !== 'auto'));
		$effect(() => {
			if (!audible) return;
			let [alive, sending] = [true, false];
			const ask = () =>
				wallWatchers().then((n) => {
					if (alive && n > 0 !== sending) void wallListen((sending = n > 0));
				}, () => {});
			ask();
			const timer = setInterval(ask, 3000);
			return () => {
				alive = false;
				clearInterval(timer);
				if (sending) void wallListen(false);
			};
		});
		// The lyrics are otherwise fetched only for a panel that is open.
		$effect(() => {
			const now = playback.now;
			if (!on || !now || nowLyrics.id === now.videoId) return;
			lyricsFor(now).then(
				(l) => setNowLyrics(now.videoId, l),
				() => setNowLyrics(now.videoId, null)
			);
		});
		let cover = $state<{ from: string; data: string } | null>(null);
		$effect(() => {
			const url = on ? playback.now?.thumbnail : undefined;
			if (!url) return;
			let alive = true;
			carried(url).then((data) => alive && (cover = { from: url, data }));
			return () => {
				alive = false;
			};
		});
		let sent = '';
		// The theme is written onto the root element, where nothing reactive sees it change.
		let themed = $state(0);
		$effect(() => {
			const seen = new MutationObserver(() => themed++);
			seen.observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'class', 'data-theme'] });
			return () => seen.disconnect();
		});
		$effect(() => {
			if (!on) return;
			void themed;
			const now = playback.now;
			const root = getComputedStyle(document.documentElement);
			// Dark or light, the palette and the motion setting are written on the root element. The page
			// is another browser and would otherwise follow that one's idea of them.
			const { className, dataset } = document.documentElement;
			const above = (screen as Screen & { availTop?: number }).availTop ?? 0;
			const state = {
				// Shares of the screen's height that the taskbar (or a menu bar) covers.
				covered: {
					top: above / screen.height,
					bottom: Math.max(0, screen.height - screen.availHeight - above) / screen.height
				},
				// Without what is only true of this window: minimized, it says `data-hidden`, which holds
				// every CSS animation, and on the page words that arrive by animation never showed.
				root: { className, lang: document.documentElement.lang, data: { ...dataset, hidden: undefined, route: undefined, themeReveal: undefined } },
				now: now && cover && cover.from === now.thumbnail ? { ...now, thumbnail: cover.data } : now,
				theme: Object.fromEntries(INK.map((v) => [v, root.getPropertyValue(v).trim()]).filter(([, x]) => x)),
				lyrics: now && nowLyrics.id === now.videoId ? nowLyrics.lyrics : null,
				look: {
					kineticStyle: appearance.kineticStyle,
					kineticMode: appearance.kineticMode,
					kineticColor: appearance.kineticColor,
					kineticWide: appearance.kineticWide,
					kineticLive: appearance.kineticLive,
					kineticOwnBackground: appearance.kineticOwnBackground,
					kineticReactions: appearance.kineticReactions,
					vividBackground: appearance.vividBackground,
					livingBackground: appearance.livingBackground,
					lyricFont: appearance.lyricFont,
					motion: appearance.motion,
					smoothFrames: appearance.smoothFrames,
					backdrop: appearance.wallRainOn ? 'rain' : appearance.backdrop,
					// The user's own video and photo live in the app's storage, out of the page's reach.
					rainView: appearance.rainView === 'video' || appearance.rainView === 'photo' ? 'cover' : appearance.rainView,
					rainHeight: appearance.rainHeight,
					rainFps: appearance.rainFps,
					rainFall: appearance.rainFall,
					rainFill: appearance.rainFill,
					rainLightning: appearance.rainLightning,
					rainClock: appearance.rainClock,
					rainAuto: appearance.rainAuto,
					sceneSpeed: appearance.sceneSpeed,
					sceneSize: appearance.sceneSize,
					sceneIntensity: appearance.sceneIntensity,
					artworkBackground: appearance.artworkBackground,
					wallDim: appearance.wallDim,
					wallCard: appearance.wallCard,
					theaterClock: appearance.theaterClock,
					theaterClockSide: appearance.theaterClockSide,
					theaterClockFormat: appearance.theaterClockFormat
				},
				words: { romanized: prefs.romanized, translated: prefs.translated }
			};
			const frame = JSON.stringify(state);
			if (frame === sent) return;
			sent = frame;
			void wallPublish('state', frame);
		});
		$effect(() => {
			if (!on) return;
			const { paused, position, speed, duration } = playback;
			void wallPublish('clock', JSON.stringify({ paused, position, speed, duration }));
		});
	});
}
