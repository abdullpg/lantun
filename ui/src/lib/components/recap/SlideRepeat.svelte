<script lang="ts">
	// The song played the most times in one day.
	import { t } from '$lib/i18n.svelte';
	import Echo from './Echo.svelte';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, num } from './format';
	import Sleeve from './Sleeve.svelte';
	import { COL, POSTER, SPLIT } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// Only shown with such a day (slides.ts), for one of the top songs.
	const rep = $derived(r.data.repeat!);
	const song = $derived(stats.topSongs.find((s) => s.song.video_id === rep.id)!.song);
	const date = $derived(fmt({ month: 'long', day: 'numeric' }).format(new Date(`${rep.day}T00:00`)));
	const fact = $derived(t('recap.repeat_fact', { n: num(rep.plays) }));
</script>

{#each ['-left-[4vw] top-[8%]', '-left-[16vw] top-[34%]', '-left-[4vw] top-[60%]', '-left-[16vw] top-[86%]'] as at (at)}
	<Echo text={Array(9).fill(`${num(rep.plays)}×`).join(' ')} cls="{at} text-[20vh]" tilt={-9} />
{/each}
<div class={SPLIT}>
	<div class="spin-in flex rotate-6 justify-center [--s:min(46vh,28rem,32vw)]" style="--d:2"><Sleeve src={song.thumbnail} /></div>
	<div class={COL}>
		{@render kicker(t('recap.repeat_title'), 1)}
		<p class="slap mt-2 origin-left -rotate-7 text-[min(34vh,17rem,44cqi)] font-bold leading-[0.9] tracking-[-0.07em] tabular-nums text-(--pop)" style="--d:6">
			{num(rep.plays)}×
		</p>
		<h2 class="rise mt-4 {POSTER}" style="--d:3;font-size:clamp(1.75rem,min(9cqi,7vh),3.5rem)">{fact}</h2>
		<p class="rise mt-4 line-clamp-3 text-xl" style="--d:4">{t('recap.repeat_song', { song: song.title, date })}</p>
		<p class="rise mt-2 truncate text-lg opacity-65" style="--d:5">{song.artists}</p>
	</div>
</div>
