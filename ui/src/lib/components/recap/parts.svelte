<script module lang="ts">
	// The line that opens most slides: `{@render kicker(...)}`, a handwritten note in the margin
	// (`.note`, styled in Recap.svelte).
	export { kicker };
</script>

{#snippet kicker(text: string, d = 0)}
	<p class="rise note" style="--d:{d}">{text}</p>
{/snippet}
