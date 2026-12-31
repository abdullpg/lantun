<script lang="ts">
	// The artist of the year, their name sliding past behind, and the next four.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { UserIcon } from '@hugeicons/core-free-icons';
	import { t } from '$lib/i18n.svelte';
	import { thumb } from '$lib/library/thumb';
	import { listened } from '$lib/library/stats';
	import Cover from './Cover.svelte';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { percent, tag as localeTag } from './format';
	import { COL, SPLIT } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	const tag = $derived(localeTag());
	const top = $derived(stats.topArtists[0]);
</script>

<!-- Their name, faint, sliding past behind them. -->
<div class="pointer-events-none absolute inset-0 overflow-hidden opacity-[0.06]" aria-hidden="true">
	<div class="absolute -inset-x-[10%] inset-y-0 flex -rotate-8 flex-col justify-around">
	{#each [false, true] as back (back)}
		<div class="marquee flex w-max text-[clamp(4rem,17vh,12rem)] font-semibold leading-none {back ? 'back' : ''}">
			{#each [0, 1] as copy (copy)}
				<span class="whitespace-nowrap pr-[0.4em]">{top.name} · {top.name} · {top.name} · {top.name} ·</span>
			{/each}
		</div>
	{/each}
	</div>
</div>
<div class={SPLIT}>
	<div class="relative justify-self-center">
		<div class="pop h-[min(54vh,33rem)] w-[min(44vh,26rem,34vw)] -rotate-4 overflow-hidden rounded-[1.75rem] shadow-[0_30px_60px_rgb(0_0_0/0.55)]" style="--d:3">
			<Cover src={r.data.artistArt(top)} cls="size-full !rounded-[1.75rem]" />
		</div>
		<h2 class="slap ink-sticker absolute -bottom-5 left-1/2 w-max max-w-[120%] -translate-x-1/2 -rotate-6 px-6 py-3 text-center leading-[0.95] tracking-[-0.04em]" style="--d:7;font-size:clamp(2rem,min(4.6vw,7vh),4rem)">
			<span class="line-clamp-2 pb-1">{top.name}</span>
		</h2>
		<span class="slap pop-sticker absolute -right-5 -top-5 inline-block rotate-12 px-4 py-2 text-2xl" style="--d:9">#1</span>
	</div>
	<div class={COL}>
		{@render kicker(t('recap.artist_kicker'), 1)}
		<p class="rise mt-3 opacity-65" style="--d:2">{t('recap.artist_lead')}</p>
		<p class="rise mt-1 text-xl font-bold tracking-tight" style="--d:3">
			{t('recap.artist_fact', {
				time: listened(top.secs, tag),
				percent: percent(stats.secs ? top.secs / stats.secs : 0)
			})}
		</p>
		{#if stats.topArtists.length > 1}
			<ol class="rise plate mt-5 divide-y divide-white/8 rounded-3xl px-6 py-2" style="--d:4">
				{#each stats.topArtists.slice(1, 5) as a, i (a.id ?? a.name)}
					{const src = $derived(r.data.artistArt(a))}
					<li class="slide-in flex items-center gap-4 py-3.5" style="--d:{6 + i}">
						<span class="w-6 shrink-0 text-sm tabular-nums opacity-55">{i + 2}</span>
						{#if src}
							<img
								src={thumb(src, 160)}
								alt=""
								draggable="false"
								class="size-12 shrink-0 rounded-full object-cover object-[center_22%]"
								onerror={() => r.data.markFailed(src)}
							/>
						{:else}
							<div class="grid size-12 shrink-0 place-items-center rounded-full bg-white/10">
								<HugeiconsIcon icon={UserIcon} class="size-5" />
							</div>
						{/if}
						<div class="min-w-0 flex-1">
							<div class="truncate font-semibold">{a.name}</div>
							<span class="mt-2 block h-1 rounded-full bg-white/14" aria-hidden="true">
								<span class="grow-x block h-full rounded-full bg-(--pop)" style="width:{(a.secs / (top.secs || 1)) * 100}%;--d:{7 + i}"></span>
							</span>
						</div>
						<span class="shrink-0 text-sm tabular-nums opacity-65">{listened(a.secs, tag)}</span>
					</li>
				{/each}
			</ol>
		{/if}
	</div>
</div>

<style>
	/* A loop, only while this slide is up (Recap.svelte stops it unless Motion is Full). */
	.marquee {
		animation: recap-marquee 40s linear infinite;
	}
	.marquee.back {
		animation-direction: reverse;
	}
	@keyframes recap-marquee {
		to {
			translate: -50% 0;
		}
	}
</style>
