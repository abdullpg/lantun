<script module lang="ts">
	// Lantun's mark: a soft L that has just landed, and a ball still in the air ("lantun" is also to
	// bounce). Filled shapes in a 200x200 viewport (`assets/favicon.svg` is the same on its tile).
	export const FOOT =
		'M50 44C50 30 92 24 95 42L104 108C106 122 116 123 132 119C160 113 180 126 178 146C176 170 146 172 108 171C66 170 48 162 48 132Z';
	/** The ball as a path, for the canvas. */
	export const MARK = `${FOOT}M123 70a23 23 0 1 0 46 0a23 23 0 1 0-46 0Z`;
</script>

<script lang="ts">
	// The logo in one colour (`currentColor`), for cover placeholders: inline so it takes a theme
	// token, which an <img> of the favicon can't.
	let { class: className = '' }: { class?: string } = $props();
</script>

<svg viewBox="0 0 200 200" fill="currentColor" aria-hidden="true" class={className}>
	<path d={MARK} />
</svg>
