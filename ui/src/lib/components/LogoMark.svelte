<script module lang="ts">
	// Lantun's mark: a record with a sound wave running through it. Stroked paths in a 200x200
	// viewport (`assets/favicon.svg` is the same wave on its icon tile).
	export const WAVE =
		'M24 100C40 100 46 100 54 90C62 78 66 62 78 62C96 62 98 138 116 138C130 138 134 84 148 84C158 84 162 100 176 100';
	// The record's rim, open where the wave crosses it.
	export const MARK = `M32.7 80.7A70 70 0 0 1 167.3 80.7M167.3 119.3A70 70 0 0 1 32.7 119.3${WAVE}`;
	export const MARK_WIDTH = 15;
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
