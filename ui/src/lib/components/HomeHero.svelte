<script lang="ts">
	// The top of home: the cover of what is playing beside the greeting, one Play button (plus the
	// title of what it would start, while nothing is loaded). One compact row, so the first section starts high on the page.
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { HistoryIcon, PauseIcon, PlayIcon } from '@hugeicons/core-free-icons';
	import LimusicLoader from './LimusicLoader.svelte';
	import { auth, library, np, personal, playback } from '$lib/player.svelte';
	import { recentItems, freshen } from '$lib/personal';
	import { togglePause } from '$lib/api';
	import { playItem } from '$lib/browse';
	import { thumb } from '$lib/thumb';
	import { twoTone } from '$lib/twotone';
	import { t, type TranslationKey } from '$lib/i18n.svelte';

	// Fixed at mount — a greeting that flips mid-session is uncanny.
	const hour = new Date().getHours();
	const daypartKey: TranslationKey =
		hour < 5
			? 'home.good_night'
			: hour < 12
				? 'home.good_morning'
				: hour < 18
					? 'home.good_afternoon'
					: 'home.good_evening';
	const name = $derived(auth.account?.name?.split(' ')[0]);
	const lines = $derived(name ? [`${t(daypartKey)},`, name] : twoTone(t(daypartKey)));

	// What Play starts with nothing loaded: a shortcut, else the last thing played, else the library.
	const fallback = $derived.by(() => {
		const item = personal.picks[0] ?? recentItems(personal, 1)[0] ?? library.items[0];
		return item && freshen(item, library.items);
	});
	const playing = $derived(!!playback.now && !playback.paused);
	let busy = $state(false);
	async function play() {
		if (playback.now) return togglePause();
		if (busy || !fallback) return;
		busy = true;
		try {
			await playItem(fallback);
		} finally {
			busy = false;
		}
	}

	// Google's CDN doesn't serve every rewritten size, so a 404'd backdrop must degrade to nothing
	// rendered, never a broken-image glyph. Re-arm whenever the track changes, mirroring MediaCard.
	let artFailed = $state(false);
	$effect(() => {
		playback.now?.thumbnail; // re-arm when the track changes
		artFailed = false;
	});
</script>

<header class="relative">
	<!-- The canvas runs on past the header, under the mood chips and the first section, and fades into
	     the page instead of ending at a line. -z-10 puts it under everything that follows, inside the
	     stacking context home's wrapper opens (`isolate`).
	     `art-wash` is on the canvas, not the image, so the wash and the gradients that fade it out
	     rasterize into one layer (WebKitGTK flickered a row otherwise, perf/navprobe.py). -->
	<div
		class="art-wash pointer-events-none absolute inset-x-0 top-0 -z-10 h-[20rem] overflow-hidden"
		aria-hidden="true"
	>
		<!-- Clipped 4rem short of the canvas, where the fade below is already opaque. -->
		<div class="absolute inset-x-0 top-0 bottom-16 overflow-hidden">
			{#if personal.home.backdrop && playback.now?.thumbnail && !artFailed}
				<!-- 96px: blur-2xl throws away anything finer, and a big source re-decoded on every track
				     change. The filter is static, never animated. -->
				<img
					src={thumb(playback.now.thumbnail, 96)}
					alt=""
					class="absolute inset-0 h-full w-full scale-110 object-cover opacity-55 blur-2xl"
					onerror={() => (artFailed = true)}
				/>
			{:else}
				<!-- Inline style so it rides --primary in every preset theme. -->
				<div
					class="absolute inset-0 opacity-[0.16]"
					style="background:radial-gradient(90% 75% at 10% 0%, var(--primary) 0%, transparent 70%)"
				></div>
			{/if}
		</div>
		<div
			class="absolute inset-0 bg-gradient-to-b from-background/25 via-background/70 to-background to-85%"
		></div>
		<div
			class="absolute inset-0 bg-gradient-to-r from-background/60 via-background/15 to-transparent"
		></div>
	</div>

	<div class="flex items-center gap-4 px-6 pt-5 pb-3">
		<!-- Next to the title it belongs to: on its own at the far end it read as a profile photo. -->
		{#if playback.now?.thumbnail && !artFailed}
			<button
				onclick={() => (np.open = true)}
				aria-label={t('player.open_player')}
				title={playback.now.title}
				class="enter size-20 shrink-0 cursor-pointer overflow-hidden rounded-2xl"
				style="--i:0"
			>
				<img
					src={thumb(playback.now.thumbnail, 400)}
					alt=""
					class="h-full w-full object-cover"
					onerror={() => (artFailed = true)}
				/>
			</button>
		{/if}
		<div class="min-w-0 flex-1">
			<h1
				class="enter truncate font-heading text-[clamp(1.5rem,2.4vw,2rem)] leading-tight font-bold tracking-tight"
				style="--i:0"
			>
				{lines[0]}
				{#if lines[1]}<span class="text-primary">{lines[1]}</span>{/if}
			</h1>
			<div class="enter mt-3 flex items-center gap-3" style="--i:1">
				{#if playback.now || fallback}
					<button
						onclick={play}
						disabled={busy}
						class="flex h-10 shrink-0 cursor-pointer items-center gap-2 rounded-full bg-primary px-6 text-sm font-semibold text-primary-foreground transition-[filter,scale] hover:brightness-110 active:scale-95"
					>
						{#if busy}
							<LimusicLoader class="size-5 text-primary-foreground" />
						{:else}
							<HugeiconsIcon icon={PlayIcon} altIcon={PauseIcon} showAlt={playing} class="h-4 w-4" />
						{/if}
						{playing ? t('player.pause') : t('player.play')}
					</button>
				{/if}
				<button
					onclick={() => goto('/history')}
					title={t('nav.history')}
					aria-label={t('nav.history')}
					class="flex h-10 w-10 shrink-0 cursor-pointer items-center justify-center rounded-full bg-foreground/8 text-muted-foreground transition-colors hover:bg-foreground/12 hover:text-foreground"
				>
					<HugeiconsIcon icon={HistoryIcon} class="h-5 w-5" />
				</button>
				<!-- Only before anything is loaded: after that the player bar already names the track. -->
				{#if !playback.now && fallback}
					<span class="ml-1 min-w-0 truncate text-sm text-muted-foreground" title={fallback.title}>
						{fallback.title}
					</span>
				{/if}
			</div>
		</div>
	</div>
</header>
