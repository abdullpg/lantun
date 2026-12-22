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
	import { BTN, CENTER, H2 } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	const topSong = $derived(stats.topSongs[0]);
	const pickedRight = $derived(
		r.guess.picked !== null && r.guess.choices[r.guess.picked]?.video_id === topSong?.song.video_id
	);
</script>

<div class={CENTER}>
	{@render kicker(t('recap.guess_kicker'))}
	<h2 class="rise mt-3 max-w-3xl {H2} text-[clamp(2rem,3.8vw,3.5rem)]" style="--d:1">{t('recap.guess_title')}</h2>
	<div class="mt-8 grid w-full max-w-3xl grid-cols-3 gap-[min(3vw,2rem)]">
		{#each r.guess.choices as song, i (song.video_id)}
			{@const right = song.video_id === topSong?.song.video_id}
			<button
				type="button"
				class="pop plate relative cursor-pointer rounded-3xl p-3 text-left transition-[opacity,scale] hover:scale-[1.02] disabled:cursor-default disabled:hover:scale-100 {r
					.guess.picked !== null && !right
					? 'opacity-45'
					: ''} {r.guess.picked === i && !right ? 'shake' : ''}"
				style="--d:{2 + i}"
				disabled={r.guess.picked !== null}
				onclick={() => (r.guess.picked = i)}
			>
				<div
					class="aspect-square w-full overflow-hidden rounded-2xl ring-3 {r.guess.picked !== null && right
						? 'ring-(--pop)'
						: 'ring-transparent'}"
				>
					<img src={thumb(song.thumbnail, 400)} alt="" draggable="false" class="h-full w-full object-cover" />
				</div>
				<div class="mt-3 truncate px-1 font-semibold">{song.title}</div>
				<div class="truncate px-1 text-sm opacity-65">{song.artists}</div>
				{#if r.guess.picked !== null && right}
					<div class="slap absolute -right-3 -top-3 grid size-12 place-items-center rounded-full bg-(--pop) text-(--pop-ink) shadow-lg">
						<HugeiconsIcon icon={Tick02Icon} class="size-6" />
					</div>
				{/if}
			</button>
		{/each}
	</div>
	<div class="mt-8 flex min-h-12 flex-wrap items-center justify-center gap-5">
		{#if r.guess.picked !== null}
			<p class="pop text-xl font-semibold">{pickedRight ? t('recap.guess_right') : t('recap.guess_wrong')}</p>
			<button type="button" class="pop {BTN}" style="--d:2;background:var(--ink);color:var(--bg)" onclick={r.next}>
				{t('recap.guess_reveal')}<HugeiconsIcon icon={ArrowRight01Icon} class="ico-fwd size-5" />
			</button>
		{/if}
	</div>
</div>
{#if pickedRight}<RecapConfetti colors={CONFETTI} />{/if}
