<script module lang="ts">
	// The line that opens most slides: `{@render kicker(...)}`.
	import { LEAD } from './ui';

	export { kicker };
</script>

{#snippet kicker(text: string, d = 0)}
	<p class="rise {LEAD}" style="--d:{d}">{text}</p>
{/snippet}
