<script lang="ts">
	// The song played the most times in one day.
	import { t } from '$lib/i18n.svelte';
	import Cover from './Cover.svelte';
	import { kicker, sticker } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, num } from './format';
	import { COL, H2, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// Only shown with such a day (slides.ts), for one of the top songs.
	const rep = $derived(r.data.repeat!);
	const song = $derived(stats.topSongs.find((s) => s.song.video_id === rep.id)!.song);
	const date = $derived(fmt({ month: 'long', day: 'numeric' }).format(new Date(`${rep.day}T00:00`)));
	const fact = $derived(t('recap.repeat_fact', { n: num(rep.plays) }));
</script>

<div class="relative m-auto grid w-full max-w-7xl items-center gap-16 px-24 py-20 md:grid-cols-[auto_minmax(0,1fr)]">
	<div class="pop relative mx-auto" style="--d:2">
		<Cover src={song.thumbnail} cls="size-[min(44vh,28rem,34vw)] rotate-[3deg]" />
		{@render sticker(`${num(rep.plays)}×`, '-right-[12%] -top-[10%] size-[min(16vh,9rem)] rotate-[10deg] text-3xl', 6)}
	</div>
	<div class={COL}>
		{@render kicker(t('recap.repeat_title'), 1)}
		<h2 class="rise mt-5 {H2}" style="--d:3;{fit(fact)}">{fact}</h2>
		<p class="rise mt-5 line-clamp-3 text-2xl font-extrabold leading-snug" style="--d:4">
			{t('recap.repeat_song', { song: song.title, date })}
		</p>
		<p class="rise mt-2 truncate text-xl font-semibold opacity-80" style="--d:5">{song.artists}</p>
	</div>
</div>
