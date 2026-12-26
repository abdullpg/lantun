<script lang="ts">
	// The release decade most of the top songs' plays come from.
	import { t } from '$lib/i18n.svelte';
	import { decadeOf } from '$lib/library/recap';
	import Cover from './Cover.svelte';
	import Echo from './Echo.svelte';
	import { kicker } from './parts.svelte';
	import { percent } from './format';
	import { CENTER, COL, POSTER } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	// Only shown with a decade (slides.ts).
	const d = $derived(decadeOf(stats.topSongs)!);
	const songs = $derived(
		stats.topSongs.filter((x) => Math.floor(Number(x.song.year) / 10) * 10 === d.decade).slice(0, 3)
	);
	const fact = $derived(t('recap.decade_fact', { decade: d.decade, percent: percent(d.share) }));
</script>

<Echo text={String(d.decade)} cls="-left-[4vw] bottom-[-3vh] text-[min(62vh,44vw)]" tilt={-9} />
<div class={CENTER}>
	<div class="w-full {COL}">
		{@render kicker(t('recap.decade_title'), 1)}
		<h2 class="rise mx-auto mt-4 max-w-4xl {POSTER} origin-center!" style="--d:2;font-size:clamp(2.25rem,min(7cqi,10vh),5rem)">{fact}</h2>
		<ul class="mt-10 flex justify-center gap-6">
			{#each songs as { song }, i (song.video_id)}
				<li class="min-w-0 text-left {['-rotate-7 translate-y-3', 'rotate-2', 'translate-y-4 rotate-8'][i]}">
					<div class="drop ink-sticker p-3" style="--d:{4 + i}">
						<Cover src={song.thumbnail} cls="size-[min(26vh,13rem,21vw)] !rounded-lg" />
						<div class="mt-2 w-[min(26vh,13rem,21vw)] truncate">{song.title}</div>
						<div class="note text-(--bg)!" style="rotate:-2deg">{song.year}</div>
					</div>
				</li>
			{/each}
		</ul>
	</div>
</div>
