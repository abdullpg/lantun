<script lang="ts">
	// One header for every section on home (and every shelf elsewhere), so the page reads as one
	// document instead of a stack of unrelated widgets.
	//
	// Type does the work a rule used to (#319): large display type, no line and no icon.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowRight01Icon } from '@hugeicons/core-free-icons';
	import type { Snippet } from 'svelte';
	import { t } from '$lib/i18n.svelte';

	let {
		title,
		onMore,
		moreLabel,
		children
	}: {
		title: string;
		/** Renders the trailing "See all"; the title becomes a second way to click it. */
		onMore?: () => void;
		moreLabel?: string;
		/** Controls at the far end, before "See all". */
		children?: Snippet;
	} = $props();
	const more = $derived(moreLabel ?? t('common.see_all'));
</script>

<div class="mb-4 flex items-baseline gap-2.5">
	{#if onMore}
		<button class="min-w-0 cursor-pointer text-left" onclick={onMore} title="{more} {title}">
			<h2 class="truncate font-heading text-2xl font-bold tracking-tight hover:underline">{title}</h2>
		</button>
	{:else}
		<h2 class="min-w-0 truncate font-heading text-2xl font-bold tracking-tight">{title}</h2>
	{/if}
	<div class="min-w-6 flex-1"></div>
	{@render children?.()}
	{#if onMore}
		<button
			class="flex shrink-0 cursor-pointer items-center gap-0.5 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground"
			onclick={onMore}
		>
			{more}
			<HugeiconsIcon icon={ArrowRight01Icon} class="ico-fwd h-3.5 w-3.5" />
		</button>
	{/if}
</div>
