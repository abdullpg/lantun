// Wallpaper mode, the app's side: while it is on, serve the page and keep telling it what is playing,
// its lyrics and how the kinetic stage is set. The page is `components/shell/WallStage.svelte`.
import { wallDesktop, wallListen, wallPublish, wallStart, wallStop, wallWatchers } from '$lib/api/system';
import { playback, toast } from '$lib/player/player.svelte';
import { lyricsFor, nowLyrics, setNowLyrics } from '$lib/lyrics/nowlyrics.svelte';
import { appearance } from '$lib/theme/theme.svelte';
import { prefs } from '$lib/components/lyrics/LyricsView.svelte';
import { thumb } from '$lib/library/thumb';

/** The theme as the stage reads it: termasuk `--cover-light` dan `--secondary` agar bloom & warna sinkron penuh. */
const INK = [
	'--background',
	'--foreground',
	'--primary',
	'--primary-foreground',
	'--secondary',
	'--accent',
	'--accent-foreground',
	'--muted',
	'--muted-foreground',
	'--cover-light',
	'--font-heading',
	'--font-sans'
];

let coverScratch: HTMLCanvasElement | null = null;

async function carried(url: string): Promise<string> {
	const src = thumb(url, 600);
	if (!src) return url;
	try {
		const img = new Image();
		img.crossOrigin = 'anonymous';
		img.src = src;
		await img.decode();
		if (!img.naturalWidth || !img.naturalHeight) return url;
		const k = Math.min(1, 720 / img.naturalWidth);
		const w = Math.max(1, Math.round(img.naturalWidth * k));
		const h = Math.max(1, Math.round(img.naturalHeight * k));
		coverScratch ??= document.createElement('canvas');
		coverScratch.width = w;
		coverScratch.height = h;
		const ctx = coverScratch.getContext('2d');
		if (!ctx) return url;
		ctx.clearRect(0, 0, w, h);
		ctx.drawImage(img, 0, 0, w, h);
		return coverScratch.toDataURL('image/jpeg', 0.86);
	} catch {
		return url;
	}
}

export const wallAddress = (key: string) => `http://127.0.0.1:47615/wall?k=${key}`;

export function serveWallpaper(): () => void {
	return $effect.root(() => {
		const on = $derived(appearance.wallpaper && !!appearance.wallKey);
		$effect(() => {
			if (!on) return;
			wallStart(appearance.wallKey).catch((e) => toast.error(String(e)));
			return () => void wallStop().catch(() => {});
		});
		$effect(() => {
			if (!on || !appearance.wallDesktop) return;
			wallDesktop(appearance.wallKey).catch((e) => toast.error(String(e)));
			return () => void wallDesktop(null).catch(() => {});
		});
		// Kirim spektrum juga saat `theaterEffects` aktif agar aurora & bass bloom ikut berdenyut di wallpaper.
		const audible = $derived(
			on &&
				(appearance.kineticMode === 'max' ||
					appearance.theaterEffects ||
					appearance.wallRainOn ||
					appearance.backdrop !== 'auto')
		);
		$effect(() => {
			if (!audible) return;
			let [alive, sending] = [true, false];
			const ask = () =>
				wallWatchers().then(
					(n) => {
						if (alive && n > 0 !== sending) void wallListen((sending = n > 0)).catch(() => {});
					},
					() => {}
				);
			ask();
			const timer = setInterval(ask, 3000);
			return () => {
				alive = false;
				clearInterval(timer);
				if (sending) void wallListen(false).catch(() => {});
			};
		});
		$effect(() => {
			const now = playback.now;
			if (!on || !now || nowLyrics.id === now.videoId) return;
			let alive = true;
			const videoId = now.videoId;
			lyricsFor(now).then(
				(l) => alive && playback.now?.videoId === videoId && setNowLyrics(videoId, l),
				() => alive && playback.now?.videoId === videoId && setNowLyrics(videoId, null)
			);
			return () => {
				alive = false;
			};
		});
		let cover = $state<{ from: string; data: string } | null>(null);
		$effect(() => {
			const url = on ? playback.now?.thumbnail : undefined;
			if (!url) {
				cover = null;
				return;
			}
			let alive = true;
			carried(url).then((data) => alive && (cover = { from: url, data }));
			return () => {
				alive = false;
			};
		});
		let sent = '';
		let themed = $state(0);
		$effect(() => {
			const seen = new MutationObserver(() => themed++);
			seen.observe(document.documentElement, {
				attributes: true,
				attributeFilter: ['style', 'class', 'data-theme']
			});
			return () => seen.disconnect();
		});
		$effect(() => {
			if (!on) {
				sent = '';
				return;
			}
			void themed;
			const now = playback.now;
			const root = getComputedStyle(document.documentElement);
			const { className, dataset } = document.documentElement;
			const above = (screen as Screen & { availTop?: number }).availTop ?? 0;
			const screenH = screen.height || 1;
			const state = {
				covered: {
					top: above / screenH,
					bottom: Math.max(0, screenH - screen.availHeight - above) / screenH
				},
				root: {
					className,
					lang: document.documentElement.lang,
					data: { ...dataset, hidden: undefined, route: undefined, themeReveal: undefined }
				},
				now: now && cover && cover.from === now.thumbnail ? { ...now, thumbnail: cover.data } : now,
				theme: Object.fromEntries(
					INK.map((v) => [v, root.getPropertyValue(v).trim()]).filter(([, x]) => x)
				),
				lyrics: now && nowLyrics.id === now.videoId ? nowLyrics.lyrics : null,
				look: {
					kineticStyle: appearance.kineticStyle,
					kineticMode: appearance.kineticMode,
					kineticColor: appearance.kineticColor,
					kineticWide: appearance.kineticWide,
					kineticLive: appearance.kineticLive,
					kineticOwnBackground: appearance.kineticOwnBackground,
					kineticReactions: appearance.kineticReactions,
					theaterEffects: appearance.theaterEffects,
					vividBackground: appearance.vividBackground,
					livingBackground: appearance.livingBackground,
					lyricFont: appearance.lyricFont,
					motion: appearance.motion,
					smoothFrames: appearance.smoothFrames,
					backdrop: appearance.wallRainOn ? 'rain' : appearance.backdrop,
					rainView:
						appearance.rainView === 'video' || appearance.rainView === 'photo'
							? 'cover'
							: appearance.rainView,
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
			void wallPublish('state', frame).catch(() => {});
		});
		$effect(() => {
			if (!on) return;
			const { paused, position, speed, duration } = playback;
			void wallPublish('clock', JSON.stringify({ paused, position, speed, duration })).catch(() => {});
		});
	});
}