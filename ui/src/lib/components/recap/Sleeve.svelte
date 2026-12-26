<script lang="ts">
	// A sleeve with its record sliding out and turning. The size is `--s`, from the caller.
	import Cover from './Cover.svelte';
	import { thumb } from '$lib/library/thumb';

	let { src, cls = '' }: { src: string | null | undefined; cls?: string } = $props();
</script>

<div class="relative size-(--s) shrink-0 mr-[calc(var(--s)*0.24)] {cls}">
	<!-- Explicit sizes: a square made from an aspect ratio on an absolutely placed box came out
	     oval in WebKit, and an oval spins off its centre. -->
	<div class="record-out absolute left-[calc(var(--s)*0.3)] top-[calc(var(--s)*0.03)]" aria-hidden="true">
		<div class="record spin relative size-[calc(var(--s)*0.94)] rounded-full">
			{#if src}
				<img
					src={thumb(src, 200)}
					alt=""
					draggable="false"
					class="absolute left-[33%] top-[33%] size-[34%] rounded-full object-cover"
				/>
			{/if}
			<span class="absolute inset-[48.5%] rounded-full bg-(--bg)"></span>
		</div>
	</div>
	<Cover {src} cls="size-full" />
</div>

<style>
	/* `.spin` loops only while its slide is up (Recap.svelte stops it unless Motion is Full). */
	.record {
		background:
			conic-gradient(
				from 20deg,
				transparent 0 11%,
				rgb(255 255 255 / 0.13) 20%,
				transparent 30% 59%,
				rgb(255 255 255 / 0.09) 69%,
				transparent 80%
			),
			repeating-radial-gradient(circle, #0b0c0f 0 2px, #1b1d23 2.5px 4px);
		box-shadow: 0 12px 28px rgb(0 0 0 / 0.45);
	}
	.record-out {
		animation: recap-record-out calc(var(--dur-enter) * 2.083) cubic-bezier(0.2, 0.8, 0.2, 1)
			calc(var(--dur-enter) * 0.729) both; /* 1 s after 350 ms */
	}
	.spin {
		animation: recap-spin 6s linear infinite;
	}
	@keyframes recap-record-out {
		from {
			translate: -30% 0;
		}
	}
	@keyframes recap-spin {
		to {
			rotate: 360deg;
		}
	}
</style>
