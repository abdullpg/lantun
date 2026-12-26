<script lang="ts">
	// A word or number set huge and faint behind a slide: depth for the eye, nothing to read. Clipped
	// to the slide, so it can bleed off an edge without making the slide scroll.
	let { text, cls = '', tilt = -8 }: { text: string; cls?: string; tilt?: number } = $props();
</script>

<div class="pointer-events-none absolute inset-0 select-none overflow-hidden" aria-hidden="true">
	<span class="echo absolute whitespace-nowrap {cls}" style="rotate:{tilt}deg">{text}</span>
</div>

<style>
	.echo {
		font-weight: 700;
		letter-spacing: -0.06em;
		line-height: 0.8;
		color: color-mix(in srgb, var(--ink) 7%, transparent);
	}
</style>
