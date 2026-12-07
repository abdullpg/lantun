<script lang="ts">
	// This year against the one before, both counted on this computer.
	import { t } from '$lib/i18n.svelte';
	import { halftone, kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { movedLine, signedPercent, yoyLine } from './format';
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

{@render halftone('-left-[10%] -bottom-[22%] size-[62vmin]')}
<div class="relative m-auto flex w-full max-w-4xl flex-col items-center px-24 py-20 text-center">
	{@render kicker(t('recap.yoy_title'))}
	<!-- The number is for the eye; `yoyLine` says it whole to a screen reader. -->
	<p class="sr-only">{yoyLine(y)}</p>
	<p
		class="odometer pop mt-5 text-[min(22vh,15vw,12rem)] font-bold leading-none tracking-tight"
		style="--d:1;color:var(--pop)"
		aria-hidden="true"
	>
		{signedPercent(y.percent)}
	</p>
	<h2 class="rise mt-3 text-[clamp(1.5rem,3vw,2.5rem)] font-black tracking-tight" style="--d:3">
		{t(`recap.yoy_minutes_${y.dir}`, { year: r.year - 1 })}
	</h2>
	<div class="mt-8 grid w-full gap-4 sm:grid-cols-2">
		{#each rows as row, i (row.label)}
			<div
				class="rise rounded-2xl px-5 py-4 text-left"
				style="background:var(--ink);color:var(--bg);rotate:{i ? 1 : -1}deg;--d:{5 + i}"
			>
				<p class="text-xs font-bold uppercase tracking-wider opacity-75">{row.label}</p>
				<p class="mt-1.5 line-clamp-3 text-lg font-extrabold leading-snug">{row.line}</p>
			</div>
		{/each}
	</div>
</div>
