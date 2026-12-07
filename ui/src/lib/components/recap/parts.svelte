<script module lang="ts">
	// The pieces several slides share: `{@render kicker(...)}`, `sticker`, `halftone`.
	import { BURST } from './palette';

	export { halftone, kicker, sticker };
</script>

{#snippet kicker(text: string, d = 0)}
	<p
		class="rise inline-flex rounded-full border-2 border-current px-3.5 py-1 text-xs font-extrabold uppercase tracking-[0.18em]"
		style="--d:{d}"
	>
		{text}
	</p>
{/snippet}

{#snippet sticker(text: string, cls: string, d = 5)}
	<div
		class="slap absolute z-10 grid place-items-center {cls}"
		style="clip-path:{BURST};background:var(--pop);color:var(--pop-ink);--d:{d}"
	>
		<span class="px-[18%] text-center font-black leading-[1.05]">{text}</span>
	</div>
{/snippet}

{#snippet halftone(cls: string)}
	<div class="halftone pointer-events-none absolute {cls}" aria-hidden="true"></div>
{/snippet}

<style>
	.halftone {
		background-image: radial-gradient(var(--ink) 1.4px, transparent 1.6px);
		background-size: 16px 16px;
		opacity: 0.16;
		mask-image: radial-gradient(closest-side, #000, transparent);
	}
</style>
