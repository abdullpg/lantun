<script lang="ts">
	// The guessing game: which of the top three was first. The pick lives above (r.guess).
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowRight01Icon, Tick02Icon } from '@hugeicons/core-free-icons';
	import RecapConfetti from '../RecapConfetti.svelte';
	import { t } from '$lib/i18n.svelte';
	import { thumb } from '$lib/thumb';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { CONFETTI } from './palette';
	import { BTN } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	const topSong = $derived(stats.topSongs[0]);
	const pickedRight = $derived(
		r.guess.picked !== null && r.guess.choices[r.guess.picked]?.video_id === topSong?.song.video_id
	);
</script>

<div class="relative m-auto flex w-full max-w-5xl flex-col items-center px-24 py-20 text-center">
	{@render kicker(t('recap.guess_kicker'))}
	<h2 class="rise mt-5 max-w-3xl text-[clamp(2rem,4.2vw,4rem)] font-black leading-[1] tracking-[-0.03em]" style="--d:1">
		{t('recap.guess_title')}
	</h2>
	<div class="mt-12 grid w-full grid-cols-3 gap-[min(3vw,2.5rem)]">
		{#each r.guess.choices as song, i (song.video_id)}
			{@const right = song.video_id === topSong?.song.video_id}
			<button
				type="button"
				class="pop group relative cursor-pointer text-left disabled:cursor-default {r.guess.picked !== null &&
				!right
					? 'opacity-45'
					: ''} {r.guess.picked === i && !right ? 'shake' : ''}"
				style="--d:{2 + i};rotate:{[-3, 1.5, 3][i]}deg"
				disabled={r.guess.picked !== null}
				onclick={() => (r.guess.picked = i)}
			>
				<div
					class="aspect-square w-full overflow-hidden rounded-2xl shadow-[0_18px_40px_-12px_rgb(0_0_0/0.6)] ring-4 {r.guess.picked !==
						null && right
						? 'ring-(--pop)'
						: 'ring-transparent'}"
				>
					<img src={thumb(song.thumbnail, 400)} alt="" draggable="false" class="h-full w-full object-cover" />
				</div>
				<div class="mt-3 truncate text-lg font-extrabold">{song.title}</div>
				<div class="truncate text-sm font-medium opacity-70">{song.artists}</div>
				{#if r.guess.picked !== null && right}
					<div
						class="slap absolute -right-4 -top-4 grid size-14 place-items-center rounded-full shadow-lg"
						style="background:var(--pop);color:var(--pop-ink)"
					>
						<HugeiconsIcon icon={Tick02Icon} class="size-7" />
					</div>
				{/if}
			</button>
		{/each}
	</div>
	<div class="mt-10 flex min-h-12 flex-wrap items-center justify-center gap-5">
		{#if r.guess.picked !== null}
			<p class="pop text-2xl font-black">{pickedRight ? t('recap.guess_right') : t('recap.guess_wrong')}</p>
			<button
				type="button"
				class="pop {BTN}"
				style="--d:2;background:var(--pop);color:var(--pop-ink)"
				onclick={r.next}
			>
				{t('recap.guess_reveal')}<HugeiconsIcon icon={ArrowRight01Icon} class="size-5" />
			</button>
		{/if}
	</div>
</div>
{#if pickedRight}<RecapConfetti colors={CONFETTI} />{/if}
