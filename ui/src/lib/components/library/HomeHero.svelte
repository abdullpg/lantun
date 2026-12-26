<script lang="ts">
	// The top of home: the cover of what is playing beside the greeting, one Play button (plus the
	// title of what it would start, while nothing is loaded). One compact row, so the first section starts high on the page.
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { HistoryIcon } from '@hugeicons/core-free-icons';
	import { auth } from '$lib/player/player.svelte';
	import { twoTone } from '$lib/theme/twotone';
	import { t, type TranslationKey } from '$lib/i18n.svelte';

	// Fixed at mount — a greeting that flips mid-session is uncanny.
	const hour = new Date().getHours();
	const daypartKey: TranslationKey =
		hour < 5 || hour >= 23
			? 'home.late_night'
			: hour < 12
				? 'home.good_morning'
				: hour < 18
					? 'home.good_afternoon'
					: 'home.good_evening';
	const name = $derived(auth.account?.name?.split(' ')[0]);
	const lines = $derived(name ? [`${t(daypartKey)},`, name] : twoTone(t(daypartKey)));
</script>

<header class="flex items-center gap-3 px-6 pt-4 pb-1">
	<h1 class="enter min-w-0 flex-1 truncate font-heading text-[clamp(1.5rem,2.6vw,2.125rem)] leading-tight font-bold tracking-tight" style="--i:0">
		{lines.join(' ')}
	</h1>
	<button
		onclick={() => goto('/history')}
		title={t('nav.history')}
		aria-label={t('nav.history')}
		class="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full bg-foreground/8 text-muted-foreground transition-colors hover:bg-foreground/12 hover:text-foreground"
	>
		<HugeiconsIcon icon={HistoryIcon} class="size-5" />
	</button>
</header>
