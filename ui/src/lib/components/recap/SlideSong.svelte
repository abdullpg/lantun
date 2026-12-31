<script lang="ts">
	// The song of the year, its days as a contribution grid, and the runners-up.
	import { t } from '$lib/i18n.svelte';
	import { thumb } from '$lib/library/thumb';
	import { heatWeeks, longestRun, SONG_DAYS_MIN } from '$lib/library/recap';
	import { heat, listened } from '$lib/library/stats';
	import Echo from './Echo.svelte';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, long, plays, tag as localeTag } from './format';
	import Sleeve from './Sleeve.svelte';
	import { COL, POSTER, SPLIT, fit } from './ui';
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
	/** The grid's five shades by `heat`: a faint well for a day without it, then the accent. */
	const SHADES = ['rgb(255 255 255 / 0.08)', ...[35, 55, 75, 100].map((p) => `color-mix(in srgb, var(--pop) ${p}%, transparent)`)];
</script>

<Echo text="#1" cls="-left-[3vw] -top-[2vh] text-[58vh]" tilt={-12} />
<div class={SPLIT}>
	<div class="spin-in flex -rotate-6 justify-center [--s:min(48vh,29rem,32vw)]" style="--d:9"><Sleeve src={topSong.song.thumbnail} /></div>
	<div class={COL}>
		{@render kicker(t('recap.song_kicker'), 1)}
		<h2 class="slap mt-3 line-clamp-2 origin-left {POSTER}" style="--d:10;{fit(topSong.song.title)}">{topSong.song.title}</h2>
		<p class="rise mt-2 truncate text-xl opacity-65" style="--d:11">{topSong.song.artists}</p>
		<p class="slap pop-sticker mt-3 inline-block -rotate-2 px-4 py-1.5 tabular-nums" style="--d:13">
			{t('recap.song_fact', { plays: plays(topSong.plays), time: listened(topSong.secs, tag) })}
		</p>
		{#if songGrid}
			{const cols = $derived(`repeat(${songGrid.weeks.length},minmax(0,1fr))`)}
			<div class="rise plate mt-4 w-fit max-w-full rounded-3xl px-5 py-3" style="--d:7">
				<p class="text-sm opacity-65">{t('recap.song_grid')}</p>
				<!-- 18px a week at most, so a short history doesn't blow up into big squares. -->
				<div class="mt-3 max-w-full" style="width:{songGrid.weeks.length * 18}px" aria-hidden="true">
					<div class="grid gap-x-[3px] text-[11px] opacity-65" style="grid-template-columns:{cols}">
						{#each songGrid.weeks as w, i (i)}
							<span class="h-4 whitespace-nowrap">{w.month ? fmt({ month: 'short' }).format(w.month) : ''}</span>
						{/each}
					</div>
					<div class="mt-1 grid grid-flow-col gap-[3px]" style="grid-template-rows:repeat(7,auto);grid-auto-columns:minmax(0,1fr)">
						{#each songGrid.weeks as w, i (i)}
							{#each w.days as n, d (d)}
								<span class="aspect-square rounded-[3px]" style={n === null ? undefined : `background:${SHADES[heat(n, songGrid.max)]}`}></span>
							{/each}
						{/each}
					</div>
				</div>
				<p class="mt-2 flex flex-wrap gap-x-3 text-sm">
					<span>{t('recap.song_days', { days: long('day', r.data.songDays.length) })}</span>
					{#if songGrid.run > 1}
						<span class="opacity-65">{t('recap.song_streak', { days: long('day', songGrid.run) })}</span>
					{/if}
				</p>
			</div>
		{/if}
		<p class="rise mt-4 text-sm opacity-65" style="--d:8">{t('recap.runners_up')}</p>
		<ol class="mt-1.5 flex flex-col gap-1">
			{#each stats.topSongs.slice(1, 5) as s, i (s.song.video_id)}
				<!-- Fifth first: the list counts down to the song above it. -->
				<li class="slide-in flex items-center gap-3 {i === 3 ? '[@media(max-height:680px)]:hidden' : ''}" style="--d:{2 + (3 - i) * 1.6}">
					<span class="w-5 shrink-0 text-sm tabular-nums opacity-55">{i + 2}</span>
					<img src={thumb(s.song.thumbnail, 120)} alt="" draggable="false" class="size-8 shrink-0 rounded-md object-cover" />
					<div class="min-w-0 flex-1">
						<div class="truncate text-sm font-semibold">{s.song.title}</div>
						<div class="truncate text-xs opacity-65">{s.song.artists}</div>
					</div>
					<span class="shrink-0 text-sm tabular-nums opacity-65">{plays(s.plays)}</span>
				</li>
			{/each}
		</ol>
	</div>
</div>
