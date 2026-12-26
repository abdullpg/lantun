<script lang="ts">
	// This year against the one before, both counted on this computer.
	import { t } from '$lib/i18n.svelte';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { movedLine, signedPercent, yoyLine } from './format';
	import { CENTER, POSTER } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// Only shown with something to compare (slides.ts).
	const y = $derived(r.data.yoy!);
	// The two years to the same scale, from the change between them.
	const bars = $derived.by(() => {
		const last = 100;
		const now = 100 + y.percent;
		const max = Math.max(last, now, 1);
		return [
			{ year: r.year - 1, share: (last / max) * 100, now: false },
			{ year: r.year, share: (now / max) * 100, now: true }
		];
	});
	const rows = $derived(
		[
			y.artist && { label: t('recap.artist_kicker'), line: movedLine('artist', y.artist.name, y.artist.moved) },
			y.song && {
				label: t('recap.song_kicker'),
				line: movedLine('song', stats.topSongs[0].song.title, y.song.moved)
			}
		].filter((x) => !!x)
	);
</script>

<div class={CENTER}>
	{@render kicker(t('recap.yoy_title'))}
	<!-- The number is for the eye; `yoyLine` says it whole to a screen reader. -->
	<p class="sr-only">{yoyLine(y)}</p>
	<p
		class="slap mt-2 -rotate-6 text-[min(27vh,19vw,16rem)] font-bold leading-none tracking-[-0.06em] tabular-nums text-(--pop)"
		style="--d:1"
		aria-hidden="true"
	>
		{signedPercent(y.percent)}
	</p>
	<h2 class="rise mt-3 {POSTER} origin-center!" style="--d:3;font-size:clamp(1.75rem,min(4vw,6vh),3.25rem)">
		{t(`recap.yoy_minutes_${y.dir}`, { year: r.year - 1 })}
	</h2>
	<div class="mt-6 flex w-full max-w-md flex-col gap-2" aria-hidden="true">
		{#each bars as b (b.year)}
			<div class="flex items-center gap-3 text-sm tabular-nums">
				<span class="w-10 shrink-0 text-right {b.now ? 'font-bold' : 'opacity-65'}">{b.year}</span>
				<span class="h-5 min-w-0 flex-1">
					<span class="grow-x block h-full rounded-md {b.now ? 'bg-(--pop)' : 'bg-white/25'}" style="width:{b.share}%;--d:{b.now ? 7 : 4}"></span>
				</span>
			</div>
		{/each}
	</div>
	<div class="mt-7 grid w-full max-w-3xl gap-4 sm:grid-cols-2">
		{#each rows as row, i (row.label)}
			<div class="rise plate rounded-3xl px-6 py-4 text-left {i ? 'rotate-2' : '-rotate-2'}" style="--d:{8 + i}">
				<p class="text-sm opacity-65">{row.label}</p>
				<p class="mt-2 line-clamp-3 text-lg font-medium leading-snug">{row.line}</p>
			</div>
		{/each}
	</div>
</div>
