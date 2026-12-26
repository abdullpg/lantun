<script lang="ts">
	// A playlist's or album's cover with its record peeking out, as on the stage (still here).
	import type { Snippet } from 'svelte';
	import { appearance } from '$lib/theme/theme.svelte';

	let { src, fallback }: { src?: string | null; fallback?: Snippet } = $props();
</script>

<div data-card class="stage-sleeve relative shrink-0 {appearance.vinyl ? 'with-vinyl' : ''}" style="--s:clamp(6rem, 15vw, 11.5rem)">
	{#if appearance.vinyl}
		<div aria-hidden="true" class="stage-vinyl absolute top-2 right-0 rounded-full">
			{#if src}<img {src} alt="" class="absolute inset-[34%] size-[32%] rounded-full object-cover" />{/if}
		</div>
	{/if}
	<div data-card-art class="stage-cover absolute top-0 left-0 overflow-hidden rounded-2xl bg-muted">
		{#if src}
			<img {src} alt="" class="size-full object-cover" />
		{:else}
			{@render fallback?.()}
		{/if}
	</div>
</div>
