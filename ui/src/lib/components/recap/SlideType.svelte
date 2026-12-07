<script lang="ts">
	// Which kind of listener the year made.
	import { t } from '$lib/i18n.svelte';
	import { burst } from '$lib/recap';
	import { halftone, kicker } from './parts.svelte';
	import { kindOf } from './derive';
	import { num, percent, plays } from './format';
	import { COL } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const KINDS = ['loyalist', 'replayer', 'explorer', 'curator'] as const;
	const kind = $derived(kindOf(stats));
	const kindLine = $derived.by(() => {
		const artist = stats.topArtists[0];
		const topSong = stats.topSongs[0];
		return t(`recap.types.${kind}.line`, {
			artist: artist?.name ?? '',
			percent: percent(stats.secs ? (artist?.secs ?? 0) / stats.secs : 0),
			song: topSong?.song.title ?? '',
			plays: plays(topSong?.plays ?? 0),
			songs: num(stats.songs),
			artists: num(stats.artists)
		});
	});
</script>

{@render halftone('-left-[10%] -top-[15%] size-[55vmin]')}
{@render halftone('-bottom-[20%] -right-[10%] size-[55vmin]')}
<div class="relative m-auto grid w-full max-w-7xl items-center gap-14 px-24 py-20 md:grid-cols-[auto_minmax(0,1fr)]">
	<div
		class="slap mx-auto grid size-[min(50vh,28rem)] rotate-[-6deg] place-items-center"
		style="--d:1;clip-path:{burst(18, 0.84)};background:var(--pop);color:var(--pop-ink)"
	>
		<span class="px-[16%] text-center text-[clamp(2rem,5.5vh,3.75rem)] font-black leading-[0.95] tracking-[-0.03em]">
			{t(`recap.types.${kind}.name`)}
		</span>
	</div>
	<div class={COL}>
		{@render kicker(t('recap.type_kicker'), 2)}
		<p class="rise mt-6 text-xs font-extrabold uppercase tracking-[0.18em] opacity-70" style="--d:3">
			{t('recap.type_means')}
		</p>
		<p class="rise mt-2 max-w-xl text-[clamp(1.25rem,4cqi,2rem)] font-extrabold leading-snug" style="--d:4">
			{t(`recap.types.${kind}.meaning`)}
		</p>
		<p
			class="rise mt-5 inline-flex max-w-xl rounded-2xl px-4 py-2.5 text-base font-bold leading-snug"
			style="--d:5;background:var(--ink);color:var(--bg)"
		>
			{kindLine}
		</p>
		<p class="rise mt-10 text-xs font-extrabold uppercase tracking-[0.18em] opacity-70" style="--d:6">
			{t('recap.type_all')}
		</p>
		<ul class="mt-3 flex flex-wrap gap-2">
			{#each KINDS as k, i (k)}
				<li
					class="pop rounded-full border-2 px-4 py-1.5 text-sm font-extrabold"
					style="--d:{7 + i};border-color:var(--ink);{k === kind
						? 'background:var(--ink);color:var(--bg)'
						: 'opacity:0.7'}"
				>
					{t(`recap.types.${k}.name`)}
				</li>
			{/each}
		</ul>
	</div>
</div>
