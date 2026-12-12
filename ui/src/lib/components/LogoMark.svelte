<script module lang="ts">
	// Lantun's mark: an L whose foot carries on as a wave. One stroked path in a 200x200 viewport,
	// drawn by hand (`assets/favicon.svg` is the same path on its tile).
	export const MARK =
		'M43 25V144.4Q43 166 64.6 166C86 166 98 158 108 145C118 134 126 129 135.4 129C150 129 160 135 168.4 147';
	export const MARK_WIDTH = 26;
</script>

<script lang="ts">
	// The logo in one colour (`currentColor`), for cover placeholders: inline so it takes a theme
	// token, which an <img> of the favicon can't.
	let { class: className = '' }: { class?: string } = $props();
</script>

<svg
	viewBox="0 0 200 200"
	fill="none"
	stroke="currentColor"
	stroke-width={MARK_WIDTH}
	stroke-linecap="round"
	stroke-linejoin="round"
	aria-hidden="true"
	class={className}
>
	<path d={MARK} />
</svg>
