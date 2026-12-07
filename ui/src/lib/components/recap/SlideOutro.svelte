<script lang="ts">
	// The share card and what to do with the year.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Copy01Icon, Download04Icon, PlayIcon, PlayListAddIcon, RepeatIcon } from '@hugeicons/core-free-icons';
	import LogoMark from '../LogoMark.svelte';
	import RecapConfetti from '../RecapConfetti.svelte';
	import * as api from '$lib/api';
	import { t } from '$lib/i18n.svelte';
	import { openNewPlaylist } from '$lib/player.svelte';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { CONFETTI } from './palette';
	import { BTN, COL, H2, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	const topSongs = $derived(stats.topSongs.map((s) => s.song));
	const playlistName = $derived(t('recap.playlist_name', { year: r.year }));
</script>

<RecapConfetti colors={CONFETTI} />
<div class="relative m-auto grid w-full max-w-7xl items-center gap-14 px-24 py-20 md:grid-cols-[auto_minmax(0,1fr)]">
	<!-- The year stamped on: it lands (slap), and the shake plays once as it does. Out of the flow,
     so the actions still fit a short window. -->
	<div
		class="shake pointer-events-none absolute right-6 top-12 w-fit"
		style="--d:3;animation-delay:calc(var(--d) * var(--step) * 2 + var(--dur-enter) * 0.9375)"
		aria-hidden="true"
	>
		<div
			class="slap odometer rotate-[-7deg] rounded-xl border-4 border-current px-4 text-[min(9vh,4.5rem)] font-bold leading-tight tracking-tight"
			style="--d:3;color:var(--pop)"
		>
			{r.year}
		</div>
	</div>
	<!-- A width of its own: sized from a height, it took the card image's 1080 px as
	     its column's width and crushed the text beside it. -->
	<div class="pop mx-auto aspect-[9/16] w-[min(37vh,22.5rem)] rotate-[-2deg] overflow-hidden rounded-2xl shadow-[0_30px_70px_-15px_rgb(0_0_0/0.7)]" style="--d:1">
		{#if r.card.url}
			<img src={r.card.url} alt={t('recap.card_alt')} class="h-full w-full" draggable="false" />
		{:else}
			<div
				class="grid h-full w-full place-items-center {r.card.failed ? '' : 'animate-pulse'}"
				style="background:var(--pop);color:var(--pop-ink)"
			>
				<LogoMark class="size-16 opacity-40" />
			</div>
		{/if}
	</div>
	<div class={COL}>
		{@render kicker(t('recap.outro_kicker', { year: r.year }), 2)}
		<h2 class="rise mt-5 {H2}" style="--d:3;{fit(t('recap.outro_title'))}">{t('recap.outro_title')}</h2>
		<p class="rise mt-4 max-w-md text-lg font-medium opacity-80" style="--d:4">{t('recap.outro_body')}</p>
		<div class="rise mt-8 flex flex-wrap gap-3" style="--d:5">
			<button
				type="button"
				class={BTN}
				style="background:var(--pop);color:var(--pop-ink)"
				disabled={!r.card.url || !!r.card.busy}
				onclick={() => r.card.share('save')}
			>
				<HugeiconsIcon icon={Download04Icon} class="size-5" />{t('recap.save_image')}
			</button>
			<button
				type="button"
				class="{BTN} border-2 border-current"
				disabled={!r.card.url || !!r.card.busy}
				onclick={() => r.card.share('copy')}
			>
				<HugeiconsIcon icon={Copy01Icon} class="size-5" />{t('recap.copy_image')}
			</button>
		</div>
		<div class="rise mt-3 flex flex-wrap gap-3" style="--d:6">
			<button
				type="button"
				class="{BTN} border-2 border-current"
				onclick={() => openNewPlaylist(topSongs, playlistName)}
			>
				<HugeiconsIcon icon={PlayListAddIcon} class="size-5" />{t('recap.save_playlist')}
			</button>
			<button
				type="button"
				class="{BTN} border-2 border-current"
				onclick={() => api.playPlaylist(topSongs, 0, undefined, playlistName)}
			>
				<HugeiconsIcon icon={PlayIcon} class="size-5" />{t('recap.play_top')}
			</button>
		</div>
		<button
			type="button"
			class="rise mt-6 inline-flex cursor-pointer items-center gap-1.5 font-bold underline-offset-4 hover:underline"
			style="--d:7"
			onclick={r.restart}
		>
			<HugeiconsIcon icon={RepeatIcon} class="size-4" />{t('recap.again')}
		</button>
	</div>
</div>
