<script module lang="ts">
	/** Attach to a page's header: `shown(false)` once it has scrolled out of view. */
	export const watchHeader = (shown: (visible: boolean) => void) => (node: Element) => {
		const io = new IntersectionObserver(([e]) => shown(e.isIntersecting));
		io.observe(node);
		return () => {
			io.disconnect();
			shown(true);
		};
	};
</script>

<script lang="ts">
	// The name stays once a page's header has scrolled away: artist, album and playlist alike. The
	// title bar steps back while it is up (Titlebar), so the two don't compete.
	import type { Snippet } from 'svelte';
	import { ui } from '$lib/player/player.svelte';

	let {
		title,
		image,
		round = false,
		children
	}: {
		title: string;
		image?: string | null;
		round?: boolean;
		/** The one action worth keeping in reach: play, or shuffle. */
		children?: Snippet;
	} = $props();

	// Assignment only: reading the flag here would make the effect depend on what it writes.
	$effect(() => {
		ui.pinnedTitle = true;
		return () => (ui.pinnedTitle = false);
	});

	// Tells the page's scroller to seat its own sticky rows below this one (layout.css).
	const room = (node: HTMLElement) => {
		const page = node.parentElement;
		page?.setAttribute('data-under-title', '');
		return () => page?.removeAttribute('data-under-title');
	};
</script>

<!-- No height of its own, so nothing below moves when it comes and goes. -->
<div {@attach room} class="sticky top-0 z-30 h-0">
	<div class="bar-in mx-6 flex items-center gap-3 rounded-2xl border bg-background/95 px-3 py-2 shadow-lg">
		{#if image}
			<img data-fallback src={image} alt="" class="size-9 object-cover {round ? 'rounded-full' : 'rounded-lg'}" />
		{/if}
		<p class="min-w-0 flex-1 truncate font-heading text-lg font-semibold">{title}</p>
		{@render children?.()}
	</div>
</div>
