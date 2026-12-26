<script lang="ts">
	// Which kind of listener the year made.
	import { t } from '$lib/i18n.svelte';
	import { kicker } from './parts.svelte';
	import { kindOf } from './derive';
	import { num, percent, plays } from './format';
	import { COL, H2, SPLIT } from './ui';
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

<div class={SPLIT}>
	<div class="slap grid size-[min(52vh,29rem,36vw)] -rotate-12 place-items-center justify-self-center rounded-full border-[6px] border-(--pop) p-3 text-(--pop)" style="--d:8">
		<div class="grid size-full place-items-center rounded-full border-2 border-dashed border-(--pop)">
			<span class="px-[9%] text-center text-[clamp(2.25rem,min(5.4vw,8vh),5rem)] {H2} font-bold! uppercase">{t(`recap.types.${kind}.name`)}</span>
		</div>
	</div>
	<div class={COL}>
		{@render kicker(t('recap.type_kicker'), 2)}
		<p class="rise mt-4 text-sm opacity-65" style="--d:3">{t('recap.type_means')}</p>
		<p class="rise mt-1 max-w-xl text-[clamp(1.25rem,4cqi,1.75rem)] font-medium leading-snug" style="--d:4">
			{t(`recap.types.${kind}.meaning`)}
		</p>
		<p class="rise plate mt-5 inline-flex max-w-xl rounded-2xl px-5 py-3 leading-snug" style="--d:5">{kindLine}</p>
		<p class="rise mt-8 text-sm opacity-65" style="--d:6">{t('recap.type_all')}</p>
		<ul class="mt-3 flex flex-wrap gap-2">
			{#each KINDS as k, i (k)}
				<li class="pop rounded-full px-4 py-1.5 text-sm font-semibold {k === kind ? 'bg-(--ink) text-(--bg)' : 'bg-white/10'}" style="--d:{7 + i}">
					{t(`recap.types.${k}.name`)}
				</li>
			{/each}
		</ul>
	</div>
</div>
