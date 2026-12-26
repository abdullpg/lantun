<script lang="ts">
	// Mounts heavy content just after a tab click instead of inside it, so the indicator moves and the
	// frame paints first; then the content rises in (`.tab-in`). Key it on the tab to replay.
	import type { Snippet } from 'svelte';
	import { untrack } from 'svelte';
	import { motionMs } from '$lib/theme/theme.svelte';

	/** `delay`: how long to hold back, for content that would otherwise build in the middle of an
	 *  animation around it. */
	let { children, class: className = '', delay = 120, quiet = false }: { children: Snippet; class?: string; delay?: number; quiet?: boolean } = $props();
	/** No rise of its own: something around it is already bringing it in. Read once, at mount. */
	const still = untrack(() => quiet);
	let ready = $state(false);
	$effect(() => {
		let frame = 0;
		const timer = setTimeout(
			() => (frame = requestAnimationFrame(() => (ready = true))),
			untrack(() => motionMs(delay))
		);
		return () => {
			clearTimeout(timer);
			cancelAnimationFrame(frame);
		};
	});
</script>

{#if ready}<div class="{still ? '' : 'tab-in'} {className}">{@render children()}</div>{/if}
