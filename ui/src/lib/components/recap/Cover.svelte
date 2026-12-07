<script lang="ts">
	// A sleeve (or a round portrait): the big copy, stepping down when it doesn't exist.
	import LogoMark from '../LogoMark.svelte';
	import { thumb, isMissingThumb } from '$lib/thumb';
	import { getRecap } from './context';

	let { src, cls = '', round = false }: { src: string | null | undefined; cls?: string; round?: boolean } = $props();
	const r = getRecap();
</script>

<div
	class="relative overflow-hidden bg-black/20 shadow-[0_24px_60px_-12px_rgb(0_0_0/0.5)] {round
		? 'rounded-full'
		: 'rounded-2xl'} {cls}"
>
	{#if src && !r.data.isFailed(src)}
		<!-- The small copy underneath shows while the big one loads (the slides' other images
		     ask for it, so it is usually in hand already). -->
		<img
			src={thumb(src, r.data.isSmall(src) ? 400 : 800)}
			alt=""
			class="h-full w-full bg-cover bg-center object-cover {round ? 'object-[center_22%]' : ''}"
			style="background-image:url('{thumb(src, 200)}')"
			draggable="false"
			onerror={() => r.data.coverFailed(src)}
			onload={(e) => isMissingThumb(e) && r.data.coverFailed(src)}
		/>
	{:else}
		<LogoMark class="absolute left-[28%] top-[28%] size-[44%] opacity-40" />
	{/if}
</div>
