<script lang="ts">
	// The first song of the year, and when.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Clock01Icon } from '@hugeicons/core-free-icons';
	import { t } from '$lib/i18n.svelte';
	import { kicker } from './parts.svelte';
	import { fmt } from './format';
	import Sleeve from './Sleeve.svelte';
	import { COL, H2, SPLIT, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	// Only shown with a first song (slides.ts).
	const f = $derived(stats.firstSong!);
	const at = $derived(new Date(f.at * 1000));
</script>

<div class={SPLIT}>
	<div class="pop flex justify-center [--s:min(44vh,27rem,32vw)]" style="--d:3"><Sleeve src={f.song.thumbnail} /></div>
	<div class={COL}>
		{@render kicker(t('recap.first_kicker'), 1)}
		<p class="rise mt-3 text-lg opacity-70" style="--d:2">
			{fmt({ weekday: 'long', month: 'long', day: 'numeric' }).format(at)}
		</p>
		<p class="slap plate mt-4 inline-flex items-center gap-2 rounded-full px-4 py-2 font-semibold tabular-nums" style="--d:6">
			<HugeiconsIcon icon={Clock01Icon} class="size-5 text-(--pop)" />{fmt({ hour: 'numeric', minute: '2-digit' }).format(at)}
		</p>
		<p class="rise mt-6 text-lg opacity-70" style="--d:4">{t('recap.first_lead')}</p>
		<h2 class="rise mt-2 line-clamp-3 {H2}" style="--d:5;{fit(f.song.title)}">{f.song.title}</h2>
		<p class="rise mt-2 truncate text-xl opacity-65" style="--d:6">{f.song.artists}</p>
	</div>
</div>
