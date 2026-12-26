<script lang="ts">
	// The first song of the year, and when.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Clock01Icon } from '@hugeicons/core-free-icons';
	import { t } from '$lib/i18n.svelte';
	import Echo from './Echo.svelte';
	import { kicker } from './parts.svelte';
	import { fmt } from './format';
	import Sleeve from './Sleeve.svelte';
	import { COL, H2, POSTER, SPLIT } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	// Only shown with a first song (slides.ts).
	const f = $derived(stats.firstSong!);
	const at = $derived(new Date(f.at * 1000));
</script>

<Echo text="#1" cls="-left-[4vw] bottom-[-6vh] text-[70vh]" tilt={-10} />
<div class={SPLIT}>
	<div class="spin-in flex -rotate-6 justify-center [--s:min(46vh,28rem,32vw)]" style="--d:3"><Sleeve src={f.song.thumbnail} /></div>
	<div class={COL}>
		{@render kicker(t('recap.first_kicker'), 1)}
		<p class="rise mt-3 {POSTER}" style="--d:2;font-size:clamp(2.5rem,min(14cqi,13vh),6rem)">
			{fmt({ month: 'long', day: 'numeric' }).format(at)}
		</p>
		<p class="slap ink-sticker mt-4 inline-flex rotate-3 items-center gap-2 px-4 py-2 tabular-nums" style="--d:6">
			<HugeiconsIcon icon={Clock01Icon} class="size-5" />{fmt({ weekday: 'long' }).format(at)}, {fmt({ hour: 'numeric', minute: '2-digit' }).format(at)}
		</p>
		<p class="rise mt-8 text-lg opacity-70" style="--d:7">{t('recap.first_lead')}</p>
		<h2 class="rise mt-1 line-clamp-2 pb-1 {H2} text-[clamp(1.75rem,min(8cqi,7vh),3.25rem)]" style="--d:8">{f.song.title}</h2>
		<p class="rise mt-1 truncate text-xl opacity-65" style="--d:9">{f.song.artists}</p>
	</div>
</div>
