<script lang="ts">
	// Lantun's motif, the logo carried across the page: three nested L stems whose feet run on as
	// waves. It flows only while music plays, so the page rests when the player does.
	//
	// Cheap on purpose (WebKitGTK): each wave is one layer moved by exactly one period with
	// `translate`, clipped at its stem. No path animation, blur or mask.
	import { appearance } from '$lib/theme.svelte';
	import { playback } from '$lib/player.svelte';

	const P = 160; // one period, px
	const A = 12; // wave height either side of the baseline
	const LINES = [
		{ x: 8, top: 10, base: 172, w: 14, o: 1, s: 7 },
		{ x: 52, top: 46, base: 132, w: 10, o: 0.5, s: 10 },
		{ x: 96, top: 82, base: 92, w: 7, o: 0.25, s: 13 }
	];
	const wave = (y: number) =>
		`M0 ${y} Q${P / 4} ${y - A * 2} ${P / 2} ${y}` +
		Array.from({ length: 9 }, (_, i) => ` T${(P / 2) * (i + 2)} ${y}`).join('');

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
	data-flow={flowing ? '' : undefined}
	class="hero-wave pointer-events-none relative h-48 text-primary"
	aria-hidden="true"
>
	{#each LINES as l, i (i)}
		<div class="enter absolute inset-0" style="--i:{i + 1}; opacity:{l.o}">
			<div class="absolute inset-y-0 right-0 overflow-hidden" style="left:{l.x}px">
				<svg
					class="flow absolute top-0 left-0"
					style="--period:{P}px; animation-duration:{l.s}s"
					width={P * 5}
					height="192"
					fill="none"
					stroke="currentColor"
					stroke-width={l.w}
					stroke-linecap="round"
				>
					<path d={wave(l.base)} />
				</svg>
			</div>
			<span
				class="absolute rounded-full bg-current"
				style="left:{l.x - l.w / 2}px; top:{l.top}px; width:{l.w}px; height:{l.base +
					A -
					l.top +
					l.w / 2}px"
			></span>
		</div>
	{/each}
</div>
