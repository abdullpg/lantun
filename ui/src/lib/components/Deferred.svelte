<script lang="ts">
	// Mounts heavy content just after a tab click instead of inside it, so the indicator moves and the
	// frame paints first; then the content rises in (`.tab-in`). Key it on the tab to replay.
	import type { Snippet } from 'svelte';
	import { untrack } from 'svelte';
	import { motionMs } from '$lib/theme.svelte';

	let { children, class: className = '' }: { children: Snippet; class?: string } = $props();
	let ready = $state(false);
	$effect(() => {
		let frame = 0;
		const timer = setTimeout(
			() => (frame = requestAnimationFrame(() => (ready = true))),
			untrack(() => motionMs(120))
		);
		return () => {
			clearTimeout(timer);
			cancelAnimationFrame(frame);
		};
	});
</script>

{#if ready}<div class="tab-in {className}">{@render children()}</div>{/if}
