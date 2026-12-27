<script lang="ts">
	// One line that never wraps: when it is longer than its slot it slides so the point being sung
	// stays in the middle, and fades out at whichever side has more of it.
	import type { Snippet } from 'svelte';
	import { Spring, prefersReducedMotion } from 'svelte/motion';
	import { slideBy } from '$lib/lyrics/lyricmotion';

	let { focus, centred = false, children }: { focus: number; centred?: boolean; children: Snippet } = $props();

	let view = $state(0);
	let content = $state(0);

	// The sung point moves in steps (a tick, a word, a gap), so the line follows it on a spring with
	// a small overshoot instead of copying each step. It runs only while the line is moving.
	const glide = new Spring(0, { stiffness: 0.045, damping: 0.55, precision: 0.1 });
	let placed = false;
	$effect(() => {
		const to = slideBy(focus, content, view);
		if (!view || !content) return;
		// Where the line first appears is not a move to animate.
		glide.set(to, { instant: !placed || prefersReducedMotion.current });
		placed = true;
	});
	const x = $derived(glide.current);
	// Each fade grows with what is hidden on its side, so neither one pops in. Capped at a size past
	// the fade's own, so the mask stays the same string through the middle of a slide.
	const hidden = (px: number) => `min(2.2em, ${Math.round(Math.min(64, Math.max(0, px)))}px)`;
</script>

<span
	class="flex w-full min-w-0 overflow-x-clip {centred && content <= view ? 'justify-center' : ''}"
	bind:clientWidth={view}
	style:mask-image={content > view
		? `linear-gradient(90deg, transparent, #000 ${hidden(x)}, #000 calc(100% - ${hidden(content - view - x)}), transparent)`
		: undefined}
>
	<span
		class="block w-max shrink-0 whitespace-nowrap {content > view ? 'will-change-[translate]' : ''}"
		bind:clientWidth={content}
		style:translate="{-x}px 0"
	>
		{@render children()}
	</span>
</span>
