<script lang="ts">
	// Lantun's motif: the logo itself, played. It draws itself once, then while music runs a light
	// travels along the L, two echoes ring out of it and it sways a little. Paused, it rests.
	//
	// Cheap on purpose (WebKitGTK): the echoes and the sway are transform/opacity on their own
	// layers; only the small light is a dash offset, as in LimusicLoader. No blur or filter.
	import { appearance } from '$lib/theme.svelte';
	import { playback } from '$lib/player.svelte';
	import { MARK, MARK_WIDTH } from './LogoMark.svelte';

	let inView = $state(true);
	let shown = $state(true);
	const flowing = $derived(
		inView && shown && !!playback.now && !playback.paused && appearance.motion === 'full'
	);

	function watch(node: HTMLElement) {
		const io = new IntersectionObserver(([e]) => (inView = e.isIntersecting));
		io.observe(node);
		const vis = () => (shown = document.visibilityState === 'visible');
		document.addEventListener('visibilitychange', vis);
		return () => {
			io.disconnect();
			document.removeEventListener('visibilitychange', vis);
		};
	}
</script>

<div
	{@attach watch}
	class="stage pointer-events-none relative ml-auto mr-10 size-48 text-primary"
	class:flowing
	class:drawn={appearance.motion !== 'off'}
	aria-hidden="true"
>
	{#each [0, 1] as i (i)}
		<svg class="echo absolute inset-0" style="animation-delay:{i * -1.2}s" viewBox="0 0 200 200">
			<path d={MARK} stroke-width="6" />
		</svg>
	{/each}
	<svg class="mark absolute inset-0" viewBox="0 0 200 200">
		<path class="body" d={MARK} pathLength="1" stroke-width={MARK_WIDTH} />
		<path class="light" d={MARK} pathLength="1" stroke-width="7" />
	</svg>
</div>

<style>
	svg {
		width: 100%;
		height: 100%;
		fill: none;
		stroke: currentColor;
		stroke-linecap: round;
		stroke-linejoin: round;
		overflow: visible;
	}
	.drawn .body {
		stroke-dasharray: 1 1;
		animation: draw 1.1s cubic-bezier(0.65, 0, 0.35, 1) both;
	}
	@keyframes draw {
		from {
			stroke-dashoffset: 1;
		}
		to {
			stroke-dashoffset: 0;
		}
	}

	.echo {
		opacity: 0;
	}
	.light {
		stroke: var(--primary-foreground);
		stroke-dasharray: 0.12 1;
		opacity: 0;
	}
	.flowing .echo {
		animation: echo 2.4s ease-out infinite;
	}
	.flowing .light {
		opacity: 0.85;
		animation: travel 2.4s linear infinite;
	}
	.flowing .mark {
		animation: sway 4.8s ease-in-out infinite;
	}
	@keyframes echo {
		from {
			opacity: 0.4;
			transform: scale(1);
		}
		to {
			opacity: 0;
			transform: scale(1.45);
		}
	}
	@keyframes travel {
		from {
			stroke-dashoffset: 0.12;
		}
		to {
			stroke-dashoffset: -1;
		}
	}
	@keyframes sway {
		25% {
			transform: rotate(-3deg) translateY(-4px);
		}
		75% {
			transform: rotate(3deg) translateY(2px);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.stage * {
			animation: none !important;
		}
		.light,
		.echo {
			opacity: 0 !important;
		}
	}
</style>
