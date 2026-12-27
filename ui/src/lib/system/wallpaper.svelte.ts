// Wallpaper mode, the app's side: while it is on, serve the page and keep telling it what is playing,
// its lyrics and how the kinetic stage is set. The page is `components/shell/WallStage.svelte`.
import { wallPublish, wallStart, wallStop } from '$lib/api/system';
import { playback, toast } from '$lib/player/player.svelte';
import { lyricsFor, nowLyrics, setNowLyrics } from '$lib/lyrics/nowlyrics.svelte';
import { appearance } from '$lib/theme/theme.svelte';
import { prefs } from '$lib/components/lyrics/LyricsView.svelte';

export const wallAddress = (key: string) => `http://127.0.0.1:47615/wall?k=${key}`;

export function serveWallpaper(): () => void {
	return $effect.root(() => {
		const on = $derived(appearance.wallpaper && !!appearance.wallKey);
		$effect(() => {
			if (!on) return;
			wallStart(appearance.wallKey).catch((e) => toast.error(String(e)));
			return () => void wallStop();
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
		$effect(() => {
			if (!on) return;
			const now = playback.now;
			const state = {
				now,
				lyrics: now && nowLyrics.id === now.videoId ? nowLyrics.lyrics : null,
				look: {
					kineticStyle: appearance.kineticStyle,
					kineticMode: appearance.kineticMode,
					kineticColor: appearance.kineticColor,
					kineticWide: appearance.kineticWide,
					kineticLive: appearance.kineticLive,
					lyricFont: appearance.lyricFont,
					motion: appearance.motion,
					smoothFrames: appearance.smoothFrames,
					backdrop: appearance.wallRain ? 'rain' : appearance.backdrop,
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
					artworkBackground: appearance.artworkBackground
				},
				words: { romanized: prefs.romanized, translated: prefs.translated }
			};
			void wallPublish('state', JSON.stringify(state));
		});
		$effect(() => {
			if (!on) return;
			const { paused, position, speed, duration } = playback;
			void wallPublish('clock', JSON.stringify({ paused, position, speed, duration }));
		});
	});
}
