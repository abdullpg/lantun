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
	import { cursorPosition, getCurrentWindow } from '@tauri-apps/api/window';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Cancel01Icon, CursorPointer02Icon, NextIcon, PreviousIcon } from '@hugeicons/core-free-icons';
	import { fade } from 'svelte/transition';
	import { on } from 'svelte/events';
	import { artworkAccent, toAccent } from '$lib/theme/artcolor';
	import { thumb } from '$lib/library/thumb';
	import { motionMs } from '$lib/theme/theme.svelte';
	import * as api from '$lib/api';
	import { playback, prefs } from '$lib/player/player.svelte';
	import { nowLyrics } from '$lib/lyrics/nowlyrics.svelte';
	import { floatingView } from '$lib/lyrics/floatinglyrics';
	import { t } from '$lib/i18n.svelte';
	import CoverLyric from './CoverLyric.svelte';
	import PlayPauseIcon from '../player/PlayPauseIcon.svelte';
	import LimusicLoader from '../shell/LimusicLoader.svelte';
	import ResizeBorders from '../shell/ResizeBorders.svelte';

	// This window has its own JS state and `initApp(true)` stops short of the settings (same as the
	// mini player), so without this it would never ask for a translation.
	// Read again with every song, and at once when the app's switch is flipped (`lyrics_translate_live`).
	const askTranslate = () =>
		api.getSettings()
			.then((s) => {
				prefs.lyricsTranslate = s.lyrics_translate === 'true';
			})
			.catch(() => {});
	$effect(() => {
		void playback.now?.videoId;
		askTranslate();
	});
	$effect(() =>
		on(window, 'storage', (e) => {
			if (e.key === 'lyrics_translate_live') prefs.lyricsTranslate = e.newValue === '1';
		})
	);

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

	// The cover's colour, as a soft light behind the line being sung.
	let glow = $state<string | null>(null);
	$effect(() => {
		const url = thumb(playback.now?.thumbnail, 120);
		if (!url) return void (glow = null);
		let alive = true;
		artworkAccent(url).then((c) => alive && (glow = c && toAccent(c, true)));
		return () => void (alive = false);
	});

	// Click-through: the window stops taking the mouse except over its own controls, so there is a
	// way back. A window ignoring the mouse hears no pointer events, hence asking where it is. Where
	// the desktop won't say (Wayland) it stays click-through until closed from the app.
	let passing = $state(false);
	$effect(() => {
		if (!passing) return;
		let alive = true;
		let ignoring = false;
		let poll: ReturnType<typeof setInterval> | undefined;
		const ignore = (on: boolean) => {
			ignoring = on;
			win.setIgnoreCursorEvents(on).catch(() => (passing = false));
		};
		const check = async () => {
			const [p, at, size, scale] = await Promise.all([cursorPosition(), win.outerPosition(), win.outerSize(), win.scaleFactor()]);
			if (!alive) return;
			const x = p.x - at.x;
			const y = p.y - at.y;
			const edge = 48 * scale;
			const inside = x >= 0 && y >= 0 && x <= size.width && y <= size.height;
			// The bottom strip (the controls) and the top right corner (close).
			const onControls = inside && (y >= size.height - edge || (y <= edge && x >= size.width - edge));
			if (onControls) wake();
			if (onControls === ignoring) ignore(!onControls);
		};
		// Time to read the note before the window stops listening.
		const start = setTimeout(() => {
			rest();
			ignore(true);
			poll = setInterval(() => check().catch(() => {}), 200);
		}, 3500);
		return () => {
			alive = false;
			clearTimeout(start);
			clearInterval(poll);
			win.setIgnoreCursorEvents(false).catch(() => {});
		};
	});
	const CONTROL = 'flex size-8 cursor-pointer items-center justify-center rounded-full text-white transition-[background-color,scale] hover:bg-white/20';
	// Not `:hover`: a small transparent window is not always told the pointer has left it, and the
	// close button stayed. It shows while the pointer moves and goes on its own.
	let near = $state(false);
	let nearTimer: ReturnType<typeof setTimeout> | undefined;
	function wake() {
		near = true;
		clearTimeout(nearTimer);
		nearTimer = setTimeout(rest, 2200);
	}
	function rest() {
		clearTimeout(nearTimer);
		near = false;
	}
	function drag(e: MouseEvent) {
		if (e.button !== 0 || (e.target as Element).closest('[data-window-control]')) return;
		e.preventDefault();
		win.startDragging().catch(() => {});
	}
</script>

<!-- Coloured as in the player's lyrics: sung words near white with a hint of the theme's (or the
     cover's) hue, the ones still to come dimmed toward a dark of the same hue (`lyricmotion.ts`:
     lit = foreground, unsung = 38% of it over background). Fixed lightness, not the theme's own
     tokens: a light theme's dark text would vanish on the desktop. The outline is drop-shadow
     because the sung words are background-clipped text, which text-shadow and text-stroke don't
     follow. -->
<svelte:window onblur={rest} />
<svelte:document onpointerleave={rest} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<!-- The type size follows the window only, never the length of the line being sung. -->
<div
	class="relative flex h-screen select-none flex-col justify-center overflow-hidden rounded-[1.375rem] px-5 transition-[background-color,box-shadow] duration-300 {near
		? 'bg-[rgb(18_18_22/0.82)] shadow-[inset_0_1px_0_rgb(255_255_255/0.2),inset_0_0_0_1px_rgb(255_255_255/0.1)]'
		: ''}"
	onpointermove={wake}
	style="--foreground:oklch(from var(--primary) 0.97 0.015 h);--background:oklch(from var(--primary) 0.2 0.02 h);--muted-foreground:#fff;color:var(--foreground);font-size:clamp(14px, min(15vh, 5vw), 56px)"
	onmousedown={drag}
>
	{#key glow}
		{#if glow}
			<div
				aria-hidden="true"
				transition:fade={{ duration: motionMs(1200) }}
				class="pointer-events-none absolute inset-0"
				style="background:radial-gradient(60% 55% at 50% 50%, color-mix(in oklab, {glow} 34%, transparent), transparent 100%)"
			></div>
		{/if}
	{/key}
	<div
		class="relative min-w-0 text-center [&_button]:cursor-default"
		style="filter:drop-shadow(0 0 2px #000) drop-shadow(0 1px 4px rgb(0 0 0 / 0.9))"
	>
		<CoverLyric floating />
		{#if view !== 'lines'}
			{#if playback.now && view !== 'loading'}
				<p class="truncate font-heading font-bold text-foreground">{playback.now.title}</p>
			{/if}
			{#if view === 'loading'}
				<LimusicLoader class="mx-auto size-[1.6em]" />
			{/if}
			<p class="truncate text-[0.6em] font-medium text-muted-foreground">{note}</p>
		{/if}
	</div>
	<button
		type="button"
		data-window-control
		class="fixed top-2 right-2 flex size-7 items-center justify-center rounded-full bg-white/20 text-white transition-[opacity,scale,background-color] duration-300 hover:bg-white/35 focus-visible:scale-100 focus-visible:opacity-100 {near
			? 'scale-100 opacity-100'
			: 'pointer-events-none scale-75 opacity-0'}"
		onclick={() => win.close().catch(() => {})}
		aria-label={t('floating_lyrics.close')}
		title={t('floating_lyrics.close')}
	>
		<HugeiconsIcon icon={Cancel01Icon} class="ico-turn size-4" />
	</button>
	<!-- Too short a window has no room for them beside the line. -->
	<div
		data-window-control
		class="fixed bottom-1.5 left-1/2 flex -translate-x-1/2 items-center gap-1 rounded-full bg-black/55 p-0.5 shadow-[inset_0_1px_0_rgb(255_255_255/0.15)] transition-[opacity,translate] duration-300 focus-within:opacity-100 [@media(max-height:129px)]:hidden {near
			? 'opacity-100'
			: 'pointer-events-none translate-y-2 opacity-0'}"
	>
		<button type="button" class={CONTROL} onclick={() => api.prevTrack()} aria-label={t('floating_lyrics.previous')} title={t('floating_lyrics.previous')}>
			<HugeiconsIcon icon={PreviousIcon} class="ico-prev size-4" />
		</button>
		<button type="button" class={CONTROL} onclick={() => api.togglePause()} aria-label={t('a11y.play_pause')} title={t('a11y.play_pause')}>
			<PlayPauseIcon paused={playback.paused} class="size-4" />
		</button>
		<button type="button" class={CONTROL} onclick={() => api.nextTrack()} aria-label={t('floating_lyrics.next')} title={t('floating_lyrics.next')}>
			<HugeiconsIcon icon={NextIcon} class="ico-next size-4" />
		</button>
		<button type="button" class="{CONTROL} aria-pressed:bg-white/25" aria-pressed={passing} onclick={() => (passing = !passing)} aria-label={t('floating_lyrics.click_through')} title={t('floating_lyrics.click_through')}>
			<HugeiconsIcon icon={CursorPointer02Icon} class="size-4" />
		</button>
	</div>
	{#if passing && near}
		<p class="fixed top-2 left-1/2 -translate-x-1/2 rounded-full bg-black/70 px-3 py-1 text-xs whitespace-nowrap text-white">
			{t('floating_lyrics.click_through_note')}
		</p>
	{/if}
</div>
<ResizeBorders />
