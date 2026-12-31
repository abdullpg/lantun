<script lang="ts">
	import { onDestroy } from 'svelte';
	import { cursorPosition, getCurrentWindow } from '@tauri-apps/api/window';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Cancel01Icon, CursorPointer02Icon, NextIcon, PreviousIcon } from '@hugeicons/core-free-icons';
	import { on } from 'svelte/events';
	import * as api from '$lib/api';
	import { playback, prefs } from '$lib/player/player.svelte';
	import { nowLyrics } from '$lib/lyrics/nowlyrics.svelte';
	import { floatingView } from '$lib/lyrics/floatinglyrics';
	import { t } from '$lib/i18n.svelte';
	import CoverLyric from './CoverLyric.svelte';
	import PlayPauseIcon from '../player/PlayPauseIcon.svelte';
	import LimusicLoader from '../shell/LimusicLoader.svelte';
	import ResizeBorders from '../shell/ResizeBorders.svelte';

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
			const onControls = inside && (y >= size.height - edge || (y <= edge && x >= size.width - edge));
			if (onControls) wake();
			if (onControls === ignoring) ignore(!onControls);
		};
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
	let near = $state(false);
	let nearTimer: ReturnType<typeof setTimeout> | undefined;
	onDestroy(() => clearTimeout(nearTimer));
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

<svelte:window onblur={rest} />
<svelte:document onpointerleave={rest} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
	class="relative flex h-screen select-none flex-col justify-center overflow-hidden rounded-3xl px-6"
	onpointermove={wake}
	style="--foreground:oklch(from var(--primary) 0.97 0.015 h);--background:oklch(from var(--primary) 0.2 0.02 h);--muted-foreground:#fff;color:var(--foreground);font-size:clamp(14px, min(15vh, 5vw), 56px)"
	onmousedown={drag}
>
	<div
		class="relative min-w-0 text-center [&_button]:cursor-default"
		style="filter:drop-shadow(0 1px 2px rgb(0 0 0 / 0.95)) drop-shadow(0 0 8px rgb(0 0 0 / 0.55))"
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
	<div
		data-window-control
		class="fixed bottom-1.5 left-1/2 flex -translate-x-1/2 items-center gap-1 rounded-full bg-black/60 p-0.5 transition-[opacity,translate] duration-300 focus-within:opacity-100 [@media(max-height:129px)]:hidden {near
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