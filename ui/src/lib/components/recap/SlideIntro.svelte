<script lang="ts">
	// The year, its top covers as polaroids, and the way in.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowRight01Icon } from '@hugeicons/core-free-icons';
	import { t } from '$lib/i18n.svelte';
	import { thumb } from '$lib/thumb';
	import { halftone, kicker, sticker } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, num } from './format';
	import { BTN } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// The history may start inside the year: plays were only kept for good from 1.3.0 on.
	const partial = $derived(stats.firstAt != null && stats.firstAt > r.since);
	const covers = $derived(
		[...new Set(stats.topSongs.map((s) => s.song.thumbnail).filter(Boolean))].slice(0, 5)
	);
</script>

{@render halftone('-right-[5%] -top-[10%] size-[60vmin]')}
{@render halftone('-bottom-[20%] -left-[10%] size-[50vmin]')}
<div class="relative m-auto grid w-full max-w-6xl items-center gap-12 px-24 py-20 md:grid-cols-[minmax(0,1fr)_auto]">
	<!-- A size container, so the year is set to the width its column has: a size of
	     its own ran under the polaroids at most window widths. -->
	<div class="[container-type:inline-size]">
		{@render kicker(t('recap.intro_kicker'))}
		<h1
			class="mt-4 flex text-[min(15rem,36cqi)] font-black leading-[0.85] tracking-[-0.05em] tabular-nums"
			style="text-shadow:0.05em 0.05em 0 var(--pop)"
			aria-label={String(r.year)}
		>
			{#each String(r.year) as ch, i (i)}
				<span class="drop inline-block" style="--d:{1 + i}" aria-hidden="true">{ch}</span>
			{/each}
		</h1>
		<p class="rise mt-6 text-[clamp(1.5rem,2.6vw,2.25rem)] font-extrabold leading-tight" style="--d:5">
			{t('recap.intro_title')}
		</p>
		{#if partial}
			<p class="rise mt-3 max-w-md font-medium opacity-75" style="--d:6">
				{t('recap.intro_partial', {
					date: fmt({ dateStyle: 'long' }).format(new Date(stats.firstAt! * 1000))
				})}
			</p>
		{/if}
		<button
			type="button"
			class="rise mt-8 {BTN}"
			style="--d:7;background:var(--ink);color:var(--bg)"
			onclick={() => r.go(1)}
		>
			{t('recap.start')}<HugeiconsIcon icon={ArrowRight01Icon} class="size-5" />
		</button>
	</div>
	<!-- The year's top covers as polaroids taped to the page. -->
	<div class="relative mx-auto size-[min(52vh,28rem)]" aria-hidden="true">
		{#each covers as src, i (src)}
			{@const spot = [
				'left-[20%] top-[16%] z-50 w-[58%] rotate-[-4deg]',
				'left-[-2%] top-[0%] z-40 w-[42%] rotate-[-13deg]',
				'right-[-4%] top-[4%] z-30 w-[40%] rotate-[11deg]',
				'bottom-[-2%] left-[2%] z-20 w-[38%] rotate-[9deg]',
				'bottom-[-4%] right-[0%] z-10 w-[42%] rotate-[-8deg]'
			][i]}
			<div class="pop absolute bg-white p-[3.5%] pb-[14%] shadow-[0_18px_40px_-10px_rgb(0_0_0/0.45)] {spot}" style="--d:{2 + i}">
				<img src={thumb(src, 400)} alt="" draggable="false" class="aspect-square w-full object-cover" />
				<span class="absolute -top-[6%] left-[30%] h-[12%] w-[40%] rotate-[-5deg] bg-white/55"></span>
			</div>
		{/each}
		{@render sticker(
			t('recap.intro_sticker', { count: num(stats.songs) }),
			'-bottom-[6%] left-[36%] size-[min(16vh,8.5rem)] rotate-[-10deg] text-[clamp(0.85rem,1.9vh,1.15rem)]',
			8
		)}
	</div>
</div>
