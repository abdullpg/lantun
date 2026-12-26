<script lang="ts">
	// What a module does, as still lines: the frequency response of a filter, the level that comes out
	// against the level that goes in for a dynamics module (of one band for the multiband kinds), or how
	// a room's sound dies away. Redrawn only when a number moves.
	import type { RackModule } from '$lib/api';
	import { curve, type EqType } from '$lib/audio/eq-curve';
	import type { BandName, CompBand } from '$lib/audio/rack';
	import { t } from '$lib/i18n.svelte';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { Tween } from 'svelte/motion';
	import { cubicOut } from 'svelte/easing';
	import { untrack } from 'svelte';

	// `band` names a band of the multiband clipper, `comp` is one of the multiband compressor.
	let { module, band, comp }: { module: RackModule; band?: BandName; comp?: CompBand } = $props();

	const FILTERS: Partial<Record<RackModule['kind'], EqType>> = { bass: 'lowshelf', treble: 'highshelf', highpass: 'highpass', lowpass: 'lowpass' };
	// dBFS at the left and bottom edges of a transfer curve.
	const FLOOR = -80;

	const path = (y: number[]) => y.map((v, i) => `${i ? 'L' : 'M'}${((i / (y.length - 1)) * 100).toFixed(2)} ${v.toFixed(2)}`).join('');
	const transfer = (out: (db: number) => number) =>
		Array.from({ length: 161 }, (_, i) => (Math.min(0, Math.max(FLOOR, out(FLOOR * (1 - i / 160)))) / FLOOR) * 100);
	// A soft knee bends the line over `knee` dB around the threshold.
	const compress = (threshold: number, ratio: number, gain: number, knee = 0) => (v: number) => {
		const over = v - threshold;
		const bent =
			2 * over >= knee ? threshold + over / ratio : -2 * over >= knee ? v : v + ((1 / ratio - 1) * (over + knee / 2) ** 2) / (2 * knee);
		return bent + gain;
	};
	// tanh, with its ceiling at `threshold` dB.
	const clipped = (threshold: number, gain: number) => (v: number) => {
		const ceiling = 10 ** (threshold / 20);
		return 20 * Math.log10(ceiling * Math.tanh(10 ** (v / 20) / ceiling)) + gain;
	};

	// The room over time: the reflections as sticks, then the tail dying away, its highs sooner. The
	// shape glides to a new setting and then stands still.
	const shape = () => {
		const p = module.params as unknown as Record<string, number>;
		return module.kind === 'room' ? [p.size, p.predelay, p.decay, p.early, p.late] : [0, 0, 0, 0, 0];
	};
	const glide = new Tween(untrack(shape), { easing: cubicOut });
	$effect(() => {
		const to = shape();
		untrack(() => void glide.set(to, { duration: motionMs(260) }));
	});
	const room = $derived.by(() => {
		if (module.kind !== 'room') return null;
		const [size, predelay, decay, early, late] = glide.current;
		const cross = size / 343;
		const pre = predelay / 1000;
		const span = pre + cross * 4 + decay;
		const x = (s: number) => (s / span) * 100;
		// Square root of the amplitude: quiet tails stay visible without flattening the curve.
		const y = (amp: number) => 100 - Math.min(92, Math.sqrt(amp) * 150);
		const start = pre + cross;
		// -60 dB after `rt` seconds.
		const tail = (rt: number) =>
			Array.from({ length: 65 }, (_, i) => {
				const at = start + (i / 64) * (span - start);
				return `${i ? 'L' : 'M'}${x(at).toFixed(2)} ${y(late * 10 ** ((-3 * (at - start)) / rt)).toFixed(2)}`;
			}).join('');
		const body = tail(decay);
		return {
			early: Array.from({ length: 14 }, (_, i) => {
				const at = cross * (0.45 + 0.22 * i);
				return `M${x(pre + at).toFixed(2)} 100V${y(early / (1 + at / cross)).toFixed(2)}`;
			}).join(''),
			late: body,
			area: `${body}L100 100L${x(start).toFixed(2)} 100Z`,
			highs: tail(decay * 0.35),
			span
		};
	});

	const graph = $derived.by(() => {
		const p = module.params as unknown as Record<string, number>;
		const filter = FILTERS[module.kind];
		if (filter) {
			const band = { on: true, type: filter, f: p.freq, g: p.gain ?? 0, q: p.q };
			const { db } = curve({ on: true, preamp: 0, out: 0, mode: 'parametric', bands: [band] }, 48000, 160);
			// ±24 dB over the height.
			return { kind: 'response' as const, y: db.map((v) => 50 - (Math.max(-24, Math.min(24, v)) / 24) * 50) };
		}
		const out: ((db: number) => number) | null =
			comp
				? comp.bypass
					? (v) => v
					: compress(comp.threshold, comp.ratio, comp.gain, comp.knee)
				: band && module.kind === 'multiclipper'
					? p[`${band}_bypass`]
						? (v) => v
						: clipped(p[`${band}_threshold`], p[`${band}_gain`])
					: module.kind === 'compressor'
				? compress(p.threshold, p.ratio, p.makeup)
				: module.kind === 'clipper'
					? clipped(p.threshold, p.output)
				: module.kind === 'limiter'
					? (v) => Math.min(v, p.ceiling)
					: module.kind === 'gate'
						? (v) => (v < p.threshold ? v + Math.max(p.range, (v - p.threshold) * (p.ratio - 1)) : v)
						: null;
		if (!out) return null;
		return { kind: 'transfer' as const, y: transfer(out) };
	});
</script>

{#if room}
	<figure class="flex flex-col gap-1">
		<svg viewBox="0 0 100 100" preserveAspectRatio="none" class="h-40 w-full rounded-lg border bg-background text-primary" aria-hidden="true">
			<g class="text-foreground" stroke="currentColor" stroke-opacity="0.12" fill="none">
				{#each [25, 50, 75] as at (at)}
					<path d="M0 {at}H100M{at} 0V100" vector-effect="non-scaling-stroke" />
				{/each}
			</g>
			<path d={room.area} class="fill-primary/20" />
			<path d={room.early} stroke="currentColor" stroke-width="3" stroke-linecap="round" fill="none" vector-effect="non-scaling-stroke" />
			<path d={room.late} stroke="currentColor" stroke-width="2" fill="none" vector-effect="non-scaling-stroke" />
			<path d={room.highs} class="stroke-foreground/50" stroke-dasharray="4 4" fill="none" vector-effect="non-scaling-stroke" />
		</svg>
		<figcaption class="flex justify-between gap-3 text-xs text-muted-foreground">
			<span>{t('audio.graph_decay')}</span>
			<span class="tabular-nums">0 – {room.span.toFixed(1)} s</span>
		</figcaption>
	</figure>
{:else if graph}
	<figure class="flex flex-col gap-1">
		<svg viewBox="0 0 100 100" preserveAspectRatio="none" class="{band || comp ? 'h-28' : 'h-40'} w-full rounded-lg border bg-background text-primary" aria-hidden="true">
			<g class="text-foreground" stroke="currentColor" stroke-opacity="0.12" fill="none">
				{#each [25, 50, 75] as at (at)}
					<path d="M0 {at}H100M{at} 0V100" vector-effect="non-scaling-stroke" />
				{/each}
				<!-- Untouched: flat for a response, the diagonal for a transfer. -->
				<path d={graph.kind === 'response' ? 'M0 50H100' : 'M0 100L100 0'} stroke-opacity="0.35" stroke-dasharray="4 4" vector-effect="non-scaling-stroke" />
			</g>
			<path d={path(graph.y)} fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
		</svg>
		{#if !band && !comp}
			<figcaption class="text-xs text-muted-foreground">
				{t(graph.kind === 'response' ? 'audio.graph_response' : 'audio.graph_transfer')}
			</figcaption>
		{/if}
	</figure>
{/if}
