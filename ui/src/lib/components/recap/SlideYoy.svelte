<script lang="ts">
	// This year against the one before, both counted on this computer.
	import { t } from '$lib/i18n.svelte';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { movedLine, signedPercent, yoyLine } from './format';
	import { CENTER, H2 } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// Only shown with something to compare (slides.ts).
	const y = $derived(r.data.yoy!);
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
		class="pop mt-4 text-[min(22vh,15vw,12rem)] font-semibold leading-none tracking-[-0.04em] tabular-nums text-(--pop)"
		style="--d:1"
		aria-hidden="true"
	>
		{signedPercent(y.percent)}
	</p>
	<h2 class="rise mt-3 text-[clamp(1.5rem,3vw,2.25rem)] {H2}" style="--d:3">
		{t(`recap.yoy_minutes_${y.dir}`, { year: r.year - 1 })}
	</h2>
	<div class="mt-8 grid w-full max-w-3xl gap-4 sm:grid-cols-2">
		{#each rows as row, i (row.label)}
			<div class="rise plate rounded-3xl px-6 py-5 text-left" style="--d:{5 + i}">
				<p class="text-sm opacity-65">{row.label}</p>
				<p class="mt-2 line-clamp-3 text-lg font-medium leading-snug">{row.line}</p>
			</div>
		{/each}
	</div>
</div>
