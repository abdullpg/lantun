<script lang="ts">
	// The lyric under the pointer, on any seek bar: put it inside the bar's wrapper. Word-timed
	// lyrics light up to the pointed moment; line-timed ones show how far into the line it is.
	// It wears the theme's colours, dynamic ones included.
	import { playback } from '$lib/player/player.svelte';
	import { prefs } from '$lib/components/lyrics/LyricsView.svelte';
	import { fmtClock } from '$lib/player/clock';
	import { lyricAt } from '$lib/lyrics/lyricat';
	import { seekMarks } from '$lib/lyrics/seekmarks.svelte';
	import { t } from '$lib/i18n.svelte';

	let at = $state<{ part: number; x: number; top: number; bottom: number } | null>(null);
	let tip: HTMLElement;

	const marks = $derived(seekMarks());
	/** The pointed moment in the track, and in the lyrics' own time. */
	const time = $derived(at ? at.part * playback.duration * 1000 : 0);
	const ms = $derived(time - (marks.lyrics?.offset_ms ?? 0));
	const found = $derived(at && marks.lyrics ? lyricAt(marks.lyrics.lines, ms, prefs.romanized) : null);
	const within = (spans: [number, number][]) => !!at && spans.some(([from, to]) => time >= from && time < to);

	function watch(node: HTMLElement) {
		const bar = node.parentElement!;
		const move = (e: PointerEvent) => {
			if (!playback.now || playback.now.live || !(playback.duration > 0)) return;
			const r = bar.getBoundingClientRect();
			// The stage's upright bar fills from its foot.
			const upright = r.height > r.width;
			const part = upright ? (r.bottom - e.clientY) / r.height : (e.clientX - r.left) / r.width;
			at = {
				part: Math.min(1, Math.max(0, part)),
				x: e.clientX,
				top: upright ? e.clientY : r.top,
				bottom: upright ? e.clientY : r.bottom
			};
			// The top layer: no bar's overflow or transform can clip it, fullscreen included.
			if (!node.matches(':popover-open')) node.showPopover();
		};
		const leave = () => {
			at = null;
			if (node.matches(':popover-open')) node.hidePopover();
		};
		bar.addEventListener('pointermove', move);
		bar.addEventListener('pointerleave', leave);
		return () => {
			bar.removeEventListener('pointermove', move);
			bar.removeEventListener('pointerleave', leave);
		};
	}

	// A short window (the closed island) has no room for the tall tip on either side of the bar: one line.
	const tight = $derived(!!at && at.top < 70 && window.innerHeight - at.bottom < 70);

	// Kept inside the window: above the bar, under it when there is no room, never past an edge.
	const place = $derived.by(() => {
		if (!at) return { x: 0, y: 0 };
		void found;
		void tight;
		// The island is drawn with CSS zoom: the pointer is in window pixels, the tip's own box is not.
		const zoom = tip?.currentCSSZoom ?? 1;
		const half = ((tip?.offsetWidth ?? 0) * zoom) / 2;
		const high = (tip?.offsetHeight ?? 0) * zoom;
		const above = at.top - 6 - high;
		const y = above >= 2 ? above : Math.min(at.bottom + 8, window.innerHeight - high - 2);
		return {
			x: Math.min(window.innerWidth - half - 6, Math.max(half + 6, at.x)) / zoom,
			y: Math.max(2, y) / zoom
		};
	});
</script>

<div
	bind:this={tip}
	popover="manual"
	aria-hidden="true"
	{@attach watch}
	class="pointer-events-none fixed inset-auto m-0 w-max max-w-[min(18rem,calc(100vw-12px))] -translate-x-1/2 overflow-hidden rounded-lg border border-border bg-popover px-2 py-1 text-center text-[11px] leading-snug text-popover-foreground shadow-lg {tight
		? 'open:flex open:items-baseline open:gap-1.5'
		: ''}"
	style="left:{place.x}px;top:{place.y}px"
>
	{#if at}
		<div class="shrink-0 tabular-nums opacity-60">
			{fmtClock((at.part * playback.duration) / playback.speed)}
			{#if within(marks.chorus)}<span class="font-semibold"> · {t('player.chorus')}</span>{/if}
			{#if within(marks.hot)}<span class="font-semibold"> · {t('player.most_replayed')}</span>{/if}
		</div>
		{#if found}
			<div class={tight ? 'min-w-0 truncate' : 'line-clamp-2'}>
				{#if found.words}
					{#each found.words as w, i (i)}<span class={w.start_ms <= ms ? '' : 'opacity-35'}>{w.text}</span>{/each}
				{:else}
					{found.text || '♪'}
				{/if}
			</div>
			{#if !tight && !found.words && found.text}
				<div class="mt-1 h-0.5 rounded-full bg-popover-foreground/15">
					<div class="h-full rounded-full bg-primary" style="width:{found.done * 100}%"></div>
				</div>
			{/if}
		{/if}
	{/if}
</div>
