<script lang="ts">
	// A sleeve (or a round portrait): the big copy, stepping down when it doesn't exist.
	import LogoMark from '../shell/LogoMark.svelte';
	import { thumb, isMissingThumb } from '$lib/library/thumb';
	import { getRecap } from './context';

	let { src, cls = '', round = false }: { src: string | null | undefined; cls?: string; round?: boolean } = $props();
	const r = getRecap();
</script>

<div
	class="relative overflow-hidden bg-white/5 shadow-[0_30px_60px_-10px_rgb(0_0_0/0.55)] {round
		? 'rounded-full'
		: 'rounded-[1.25rem]'} {cls}"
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
	<span class="gloss pointer-events-none absolute inset-0 rounded-[inherit]" aria-hidden="true"></span>
</div>

<style>
	/* The light on glass, painted once. */
	.gloss {
		background: linear-gradient(128deg, rgb(255 255 255 / 0.18), rgb(255 255 255 / 0.03) 34%, transparent 46%);
		box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.14);
	}
</style>
