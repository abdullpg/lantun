<script lang="ts">
	// Disk use as a ring: drawn once when it appears (a mask's dash offset), the hovered kind's arc
	// lifts and the rest step back. `progress` (0 to 1) counts the total up with the legend.
	let {
		segments,
		hovered = null,
		onhover,
		label
	}: {
		segments: { id: string; color: string; value: number }[];
		hovered?: string | null;
		onhover: (id: string | null) => void;
		label: string;
	} = $props();

	const arcs = $derived.by(() => {
		const total = segments.reduce((a, s) => a + s.value, 0);
		let at = 0;
		return segments
			.filter((s) => s.value > 0)
			.map((s) => {
				// A sliver still shows.
				const len = Math.max(0.8, (s.value / total) * 100);
				const arc = { ...s, start: at, len };
				at += (s.value / total) * 100;
				return arc;
			});
	});
	const id = $props.id();
</script>

<div class="relative size-40">
	<svg viewBox="0 0 120 120" class="size-full -rotate-90" aria-hidden="true">
		<mask id="draw-{id}" maskUnits="userSpaceOnUse" x="0" y="0" width="120" height="120">
			<circle class="donut-draw" cx="60" cy="60" r="48" pathLength="100" />
		</mask>
		<circle cx="60" cy="60" r="48" fill="none" stroke="var(--muted)" stroke-width="12" />
		<g mask="url(#draw-{id})">
			{#each arcs as a (a.id)}
				<!-- svelte-ignore a11y_no_static_element_interactions -- the legend rows say the same -->
				<circle
					class="donut-arc"
					class:lit={hovered === a.id}
					class:dim={hovered !== null && hovered !== a.id}
					cx="60"
					cy="60"
					r="48"
					pathLength="100"
					stroke={a.color}
					stroke-dasharray="{arcs.length > 1 ? Math.max(0.4, a.len - 0.6) : 100} 100"
					stroke-dashoffset={-a.start}
					onpointerenter={() => onhover(a.id)}
					onpointerleave={() => onhover(null)}
				/>
			{/each}
		</g>
	</svg>
	<div class="pointer-events-none absolute inset-0 flex items-center justify-center">
		<span class="font-heading text-lg font-bold tabular-nums">{label}</span>
	</div>
</div>
