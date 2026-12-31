<script lang="ts">
	// The top of home: greeting hangat + tanggal terlokalisasi + atmosfer cahaya sampul halus tanpa blur.
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { HistoryIcon } from '@hugeicons/core-free-icons';
	import { auth, playback } from '$lib/player/player.svelte';
	import { appearance } from '$lib/theme/theme.svelte';
	import { twoTone } from '$lib/theme/twotone';
	import { currentLocale, t, type TranslationKey } from '$lib/i18n.svelte';
	import { tagOf } from '$lib/library/stats';

	const mounted = new Date();
	const hour = mounted.getHours();
	const daypartKey: TranslationKey =
		hour < 5 || hour >= 23
			? 'home.late_night'
			: hour < 12
				? 'home.good_morning'
				: hour < 18
					? 'home.good_afternoon'
					: 'home.good_evening';
	const name = $derived(auth.account?.name?.split(' ')[0]);
	// A translation may hold several wordings split by `|`; the day picks one.
	const greeting = $derived.by(() => {
		const all = t(daypartKey).split('|');
		return all[mounted.getDate() % all.length];
	});
	const lines = $derived(name ? [`${greeting},`, name] : twoTone(greeting));
	const dateLine = $derived(
		new Intl.DateTimeFormat(tagOf(currentLocale.id), {
			weekday: 'long',
			day: 'numeric',
			month: 'long'
		}).format(mounted)
	);
</script>

<header class="relative flex items-end gap-3 px-6 pt-5 pb-2">
	{#if appearance.artworkBackground && playback.now}
		<!-- Cahaya aksen lembut di belakang sapaan (gradient statis, tanpa blur filter). -->
		<div
			aria-hidden="true"
			class="pointer-events-none absolute -inset-x-6 -top-6 -bottom-10 -z-10 opacity-70"
			style="background:radial-gradient(62% 120% at 14% 0%, color-mix(in oklab, var(--cover-light, var(--primary)) 18%, transparent), transparent 72%)"
		></div>
	{/if}
	<div class="min-w-0 flex-1">
		<p class="enter mb-0.5 text-xs font-medium tracking-wide text-muted-foreground" style="--i:0">
			{dateLine}
		</p>
		<h1
			class="enter truncate font-heading text-[clamp(1.65rem,2.8vw,2.35rem)] leading-tight font-bold tracking-tight"
			style="--i:1"
		>
			<span>{lines[0]}</span>{#if lines[1]}<span class="text-foreground/75">{' '}{lines[1]}</span>{/if}
		</h1>
	</div>
	<button
		onclick={() => goto('/history')}
		title={t('nav.history')}
		aria-label={t('nav.history')}
		class="mb-0.5 flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full bg-foreground/8 text-muted-foreground transition-colors hover:bg-foreground/12 hover:text-foreground"
	>
		<HugeiconsIcon icon={HistoryIcon} class="size-5" />
	</button>
</header>