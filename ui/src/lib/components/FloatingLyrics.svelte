<script lang="ts">
	// The whole UI of the floating lyrics window (Rust `lyricswindow.rs`): the line being sung, with
	// its translation, over whatever is on screen. The root layout picks this instead of the app
	// chrome when the window label is `lyrics`. It is CoverLyric's `floating` form: the sung line between
	// the one before and after (`nowlyrics`), so it fetches, translates and sweeps the same way.
	//
	// The window is transparent, so the text carries its own outline (white on a dark rim) to read
	// on any background, whatever the app's theme. It is never empty: with no line to show it says
	// why, so there is always something to grab, and the close button shows on hover. Every part
	// of it drags the window; the edges resize it, and the text follows the window's size.
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Cancel01Icon } from '@hugeicons/core-free-icons';
	import * as api from '$lib/api';
	import { playback, prefs } from '$lib/player.svelte';
	import { nowLyrics } from '$lib/nowlyrics.svelte';
	import { floatingView } from '$lib/floatinglyrics';
	import { t } from '$lib/i18n.svelte';
	import CoverLyric from './CoverLyric.svelte';
	import ResizeBorders from './ResizeBorders.svelte';

	// This window has its own JS state and `initApp(true)` stops short of the settings (same as the
	// mini player), so without this it would never ask for a translation.
	api.getSettings()
		.then((s) => {
			prefs.lyricsTranslate = s.lyrics_translate === 'true';
		})
		.catch(() => {});

	const view = $derived(floatingView(playback.now?.videoId, nowLyrics.id, nowLyrics.lyrics));
	const note = $derived(
		view === 'idle'
			? t('player.not_playing')
			: view === 'loading'
				? t('floating_lyrics.loading')
				: view === 'instrumental'
					? t('lyrics.instrumental')
					: t('floating_lyrics.none')
	);

	const win = getCurrentWindow();
	function drag(e: MouseEvent) {
		if (e.button !== 0 || (e.target as Element).closest('[data-window-control]')) return;
		e.preventDefault();
		win.startDragging().catch(() => {});
	}
</script>

<!-- Sung words take a vivid shade of the accent; the ones still to come stay near white. The
     lyric's colours are mixed from these tokens (`lyricmotion.ts`: lit = foreground, unsung =
     38% of it over background). The desktop behind can be any colour, so the outline is dark and
     drop-shadow because the sung words are background-clipped text, which text-shadow and
     text-stroke don't follow. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<!-- The type size follows the window only, never the length of the line being sung. -->
<div
	class="group relative flex h-screen select-none flex-col justify-center overflow-hidden rounded-xl px-5 transition-colors hover:bg-black/35"
	style="--foreground:oklch(from var(--primary) 0.76 0.23 h);--background:#fff;--muted-foreground:#fff;font-size:clamp(14px, min(15vh, 5vw), 56px)"
	onmousedown={drag}
>
	<div
		class="min-w-0 text-center [&_button]:cursor-default"
		style="filter:drop-shadow(0 0 2px #000) drop-shadow(0 1px 4px rgb(0 0 0 / 0.9))"
	>
		<CoverLyric floating />
		{#if view !== 'lines'}
			{#if playback.now && view !== 'loading'}
				<p class="truncate font-heading font-bold text-foreground">{playback.now.title}</p>
			{/if}
			<p class="truncate text-[0.6em] font-medium text-muted-foreground">{note}</p>
		{/if}
	</div>
	<button
		type="button"
		data-window-control
		class="fixed top-2 right-2 flex size-7 items-center justify-center rounded-md bg-black/50 text-white opacity-0 transition-opacity group-hover:opacity-100 hover:bg-black/70 focus-visible:opacity-100"
		onclick={() => win.close().catch(() => {})}
		aria-label={t('floating_lyrics.close')}
		title={t('floating_lyrics.close')}
	>
		<HugeiconsIcon icon={Cancel01Icon} class="size-4" />
	</button>
</div>
<ResizeBorders />
