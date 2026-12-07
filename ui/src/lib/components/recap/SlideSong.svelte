<script lang="ts">
	// The song of the year, its days as a contribution grid, and the runners-up.
	import { t } from '$lib/i18n.svelte';
	import { thumb } from '$lib/thumb';
	import { heatWeeks, longestRun, SONG_DAYS_MIN } from '$lib/recap';
	import { heat, listened } from '$lib/stats';
	import Cover from './Cover.svelte';
	import { kicker, sticker } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, long, plays, tag as localeTag } from './format';
	import { COL, H2, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	const tag = $derived(localeTag());
	const topSong = $derived(stats.topSongs[0]);
	// Its year day by day, when it came back on enough days to make one: from the first day the year
	// has a play (the history may start late) to today or 31 December.
	const songGrid = $derived.by(() => {
		const songDays = r.data.songDays;
		if (songDays.length < SONG_DAYS_MIN || !stats.days.length) return null;
		const to = new Date(Math.min(r.until * 1000 - 1, Date.now()));
		return {
			weeks: heatWeeks(songDays, new Date(`${stats.days[0][0]}T00:00`), to),
			max: Math.max(...songDays.map(([, n]) => n)),
			run: longestRun(songDays)
		};
	});
	/** The grid's five shades by `heat`: a well a little darker than the slide for a day without
	 *  it, then the ink turning into the pop colour (cream into lime on red). Ink thinned over the
	 *  slide read as faint pink. */
	const SHADES = [
		'color-mix(in srgb, #000 18%, var(--bg))',
		...[35, 60, 80, 100].map((p) => `color-mix(in srgb, var(--pop) ${p}%, var(--ink))`)
	];
</script>

<div class="relative m-auto grid w-full max-w-7xl items-center gap-14 px-24 py-20 md:grid-cols-[auto_minmax(0,1fr)]">
	<div class="relative mx-auto">
		<!-- Sun rays behind the song: painted, still. -->
		<div class="rays pointer-events-none absolute -inset-[45%] -z-10" aria-hidden="true"></div>
		<div class="spin-in" style="--d:3"><Cover src={topSong.song.thumbnail} cls="size-[min(46vh,30rem)]" /></div>
		{@render sticker('#1', '-left-[9%] -top-[9%] size-[min(15vh,7.5rem)] rotate-[-12deg] text-[clamp(1.75rem,4.5vh,2.75rem)]', 7)}
	</div>
	<div class={COL}>
		{@render kicker(t('recap.song_kicker'), 1)}
		<p class="rise mt-5 text-xl font-semibold opacity-85" style="--d:2">{t('recap.song_lead')}</p>
		<h2 class="rise mt-2 line-clamp-3 {H2}" style="--d:4;{fit(topSong.song.title)}">{topSong.song.title}</h2>
		<p class="rise mt-3 truncate text-xl font-semibold opacity-85" style="--d:5">{topSong.song.artists}</p>
		<p
			class="rise mt-5 inline-flex rounded-full px-4 py-1.5 text-sm font-extrabold"
			style="--d:6;background:var(--ink);color:var(--bg)"
		>
			{t('recap.song_fact', { plays: plays(topSong.plays), time: listened(topSong.secs, tag) })}
		</p>
		{#if songGrid}
			{@const cols = `repeat(${songGrid.weeks.length},minmax(0,1fr))`}
			<div class="rise mt-8" style="--d:7">
				<p class="text-xs font-extrabold uppercase tracking-[0.18em] opacity-75">{t('recap.song_grid')}</p>
				<!-- 22px a week at most, so a short history doesn't blow up into big squares. -->
				<div class="mt-3 max-w-full" style="width:{songGrid.weeks.length * 22}px" aria-hidden="true">
					<div class="grid gap-x-[3px] text-[11px] font-bold opacity-75" style="grid-template-columns:{cols}">
						{#each songGrid.weeks as w, i (i)}
							<span class="h-4 whitespace-nowrap">{w.month ? fmt({ month: 'short' }).format(w.month) : ''}</span>
						{/each}
					</div>
					<div
						class="mt-1 grid grid-flow-col gap-[3px]"
						style="grid-template-rows:repeat(7,auto);grid-auto-columns:minmax(0,1fr)"
					>
						{#each songGrid.weeks as w, i (i)}
							{#each w.days as n, d (d)}
								<span
									class="aspect-square rounded-[3px]"
									style={n === null ? undefined : `background:${SHADES[heat(n, songGrid.max)]}`}
								></span>
							{/each}
						{/each}
					</div>
				</div>
				<p class="mt-3 flex flex-wrap gap-x-3 text-sm font-bold">
					<span>{t('recap.song_days', { days: long('day', r.data.songDays.length) })}</span>
					{#if songGrid.run > 1}
						<span class="opacity-75">{t('recap.song_streak', { days: long('day', songGrid.run) })}</span>
					{/if}
				</p>
			</div>
		{/if}
		<p class="rise mt-8 text-xs font-extrabold uppercase tracking-[0.18em] opacity-75" style="--d:8">
			{t('recap.runners_up')}
		</p>
		<ol class="mt-3 flex flex-col gap-2.5">
			{#each stats.topSongs.slice(1, 5) as s, i (s.song.video_id)}
				<li class="slide-in flex items-center gap-4" style="--d:{9 + i}">
					<span
						class="grid size-8 shrink-0 place-items-center rounded-full text-sm font-black tabular-nums"
						style="background:var(--pop);color:var(--pop-ink)">{i + 2}</span
					>
					<img src={thumb(s.song.thumbnail, 120)} alt="" draggable="false" class="size-12 shrink-0 rounded-md object-cover" />
					<div class="min-w-0 flex-1">
						<div class="truncate font-bold">{s.song.title}</div>
						<div class="truncate text-sm font-medium opacity-75">{s.song.artists}</div>
					</div>
					<span class="shrink-0 text-sm font-bold tabular-nums opacity-80">{plays(s.plays)}</span>
				</li>
			{/each}
		</ol>
	</div>
</div>

<style>
	.rays {
		background-image: repeating-conic-gradient(var(--ink) 0 5deg, transparent 5deg 15deg);
		opacity: 0.14;
		mask-image: radial-gradient(closest-side, #000 20%, transparent);
	}
</style>
