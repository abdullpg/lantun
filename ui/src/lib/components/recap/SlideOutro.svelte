<script lang="ts">
	// The share card and what to do with the year.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Copy01Icon, Download04Icon, PlayIcon, PlayListAddIcon, RepeatIcon } from '@hugeicons/core-free-icons';
	import LogoMark from '../shell/LogoMark.svelte';
	import RecapConfetti from './RecapConfetti.svelte';
	import * as api from '$lib/api';
	import { t } from '$lib/i18n.svelte';
	import { openNewPlaylist } from '$lib/player/player.svelte';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { CONFETTI } from './palette';
	import { BTN, COL, POSTER, SPLIT, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	const topSongs = $derived(stats.topSongs.map((s) => s.song));
	const playlistName = $derived(t('recap.playlist_name', { year: r.year }));
</script>

<RecapConfetti colors={CONFETTI} />
<div class={SPLIT}>
	<!-- A width of its own: sized from a height, it took the card image's 1080 px as
	     its column's width and crushed the text beside it. -->
	<div class="relative aspect-[9/16] w-[min(34vh,21rem)] justify-self-center">
		<span class="absolute inset-0 -translate-x-[9%] -rotate-12 rounded-3xl bg-(--pop) opacity-90" aria-hidden="true"></span>
		<span class="plate absolute inset-0 translate-x-[9%] rotate-6 rounded-3xl" aria-hidden="true"></span>
		<div class="spin-in relative h-full w-full -rotate-3 overflow-hidden rounded-3xl shadow-[0_30px_70px_-15px_rgb(0_0_0/0.7)]" style="--d:1">
			{#if r.card.url}
				<img src={r.card.url} alt={t('recap.card_alt')} class="h-full w-full" draggable="false" />
			{:else}
				<div class="plate grid h-full w-full place-items-center bg-(--bg) {r.card.failed ? '' : 'animate-pulse'}">
					<LogoMark class="size-16 opacity-40" />
				</div>
			{/if}
		</div>
	</div>
	<div class={COL}>
		{@render kicker(t('recap.outro_kicker', { year: r.year }), 2)}
		<h2 class="slap mt-4 origin-left {POSTER}" style="--d:3;{fit(t('recap.outro_title'))}">{t('recap.outro_title')}</h2>
		<p class="rise mt-4 max-w-md text-lg opacity-70" style="--d:4">{t('recap.outro_body')}</p>
		<div class="rise mt-8 flex flex-wrap gap-3" style="--d:5">
			<button
				type="button"
				class={BTN}
				style="background:var(--ink);color:var(--bg)"
				disabled={!r.card.url || !!r.card.busy}
				onclick={() => r.card.share('save')}
			>
				<HugeiconsIcon icon={Download04Icon} class="ico-download size-5" />{t('recap.save_image')}
			</button>
			<button type="button" class="plate {BTN}" disabled={!r.card.url || !!r.card.busy} onclick={() => r.card.share('copy')}>
				<HugeiconsIcon icon={Copy01Icon} class="size-5" />{t('recap.copy_image')}
			</button>
		</div>
		<div class="rise mt-3 flex flex-wrap gap-3" style="--d:6">
			<button type="button" class="plate {BTN}" onclick={() => openNewPlaylist(topSongs, playlistName)}>
				<HugeiconsIcon icon={PlayListAddIcon} class="ico-queueadd size-5" />{t('recap.save_playlist')}
			</button>
			<button type="button" class="plate {BTN}" onclick={() => api.playPlaylist(topSongs, 0, undefined, playlistName)}>
				<HugeiconsIcon icon={PlayIcon} class="size-5" />{t('recap.play_top')}
			</button>
		</div>
		<button
			type="button"
			class="rise mt-6 inline-flex cursor-pointer items-center gap-1.5 font-semibold underline-offset-4 hover:underline"
			style="--d:7"
			onclick={r.restart}
		>
			<HugeiconsIcon icon={RepeatIcon} class="ico-spin size-4" />{t('recap.again')}
		</button>
	</div>
</div>
