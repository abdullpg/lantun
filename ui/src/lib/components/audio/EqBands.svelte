<script lang="ts">
	// Every band as a column with a vertical gain slider. A graphic band is its centre and gain; a
	// parametric one adds a switch, its shape, and dials for frequency and Q. Behind each slider, the level of the sound in that band, live.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Add01Icon, Delete02Icon } from '@hugeicons/core-free-icons';
	import * as Select from '$lib/components/ui/select';
	import { Slider } from '$lib/components/ui/slider';
	import { Switch } from '$lib/components/ui/switch';
	import Knob from './Knob.svelte';
	import { EQ_LIMITS, bandColor, fmtDb, fmtFreq, type EqBand, type EqState, type EqType } from '$lib/eq-curve';
	import type { Param } from '$lib/rack';
	import { t } from '$lib/i18n.svelte';
	import { subscribeSpectrum, viz } from '$lib/spectrum.svelte';
	import { bandLevel, follower } from '$lib/viz';
	import { view } from '$lib/video.svelte';
	import { scrolling } from '$lib/scrolling';
	import { motionMs } from '$lib/theme.svelte';
	import { np } from '$lib/player.svelte';

	let {
		eq,
		selected = $bindable(),
		onEdit,
		onAdd,
		onRemove
	}: {
		eq: EqState;
		selected: number;
		onEdit: (i: number, patch: Partial<EqBand>) => void;
		onAdd: () => void;
		onRemove: (i: number) => void;
	} = $props();

	const L = EQ_LIMITS;
	const graphic = $derived(eq.mode !== 'parametric');

	let meters: HTMLElement[] = $state([]);
	const follow = follower(() => viz, () => motionMs(1) === 0);
	/** Each column's slice of the spectrum: halfway to its neighbours, a third of an octave alone. */
	const ranges = $derived.by(() => {
		const sorted = eq.bands.map((b) => b.f).sort((a, b) => a - b);
		return eq.bands.map((b) => {
			const i = sorted.indexOf(b.f);
			const lo = i > 0 ? Math.sqrt(b.f * sorted[i - 1]) : b.f / 2 ** (1 / 6);
			const hi = i < sorted.length - 1 ? Math.sqrt(b.f * sorted[i + 1]) : b.f * 2 ** (1 / 6);
			return [lo, hi] as const;
		});
	});
	let pageVisible = $state(document.visibilityState === 'visible');
	$effect(() => {
		if (!pageVisible || !view.visible || np.open) return;
		const release = subscribeSpectrum((db) => {
			const heights = follow(ranges.map(([lo, hi]) => bandLevel(db, lo, hi)));
			if (scrolling() && db.some((v) => v > -90)) return;
			// Straight to a transform: no layout, and no re-render 30 times a second.
			heights.forEach((h, i) => meters[i] && (meters[i].style.transform = `scaleY(${h})`));
		});
		return () => {
			release();
			for (const m of meters) if (m) m.style.transform = 'scaleY(0)';
		};
	});
	const TYPES: EqType[] = ['peak', 'lowshelf', 'highshelf', 'lowpass', 'highpass', 'bandpass', 'notch'];
	const FREQ: Param = { key: 'f', label: 'frequency', unit: 'Hz', min: L.fMin, max: L.fMax, step: 0.1, def: 1000 };
	const Q: Param = { key: 'q', label: 'q', unit: '', min: L.qMin, max: L.qMax, step: 0.01, def: 1 };
	const SCALE = [24, 12, 0, -12, -24];
	const hasGain = (b: EqBand) => b.type === 'peak' || b.type === 'lowshelf' || b.type === 'highshelf';
	const short = (f: number) => (f >= 1000 ? `${+(f / 1000).toFixed(1)}k` : `${Math.round(f)}`);
	// Height of a gain on the slider, % from the top.
	const top = (g: number) => (1 - (g - L.gMin) / (L.gMax - L.gMin)) * 100;
</script>

<svelte:document onvisibilitychange={() => (pageVisible = document.visibilityState === 'visible')} />

<div class="flex flex-1 overflow-x-auto rounded-xl border bg-card {graphic ? 'min-h-[20rem]' : 'min-h-[28rem]'}" data-keeps-focus>
	<!-- The dB scale, built like a column so its marks line up with the sliders. -->
	<div class="sticky left-0 z-10 flex w-8 shrink-0 flex-col border-r bg-card py-2 text-[10px] tabular-nums text-muted-foreground" aria-hidden="true">
		<div class={graphic ? 'h-9' : 'h-16'}></div>
		<div class="relative my-2 min-h-0 flex-1">
			{#each SCALE as db (db)}
				<span class="absolute right-1 -translate-y-1/2" style="top:{top(db)}%">{db > 0 ? `+${db}` : db}</span>
			{/each}
		</div>
		<div class="h-4 text-right leading-4">dB</div>
		{#if !graphic}
			<div class="h-[13.5rem]"></div>
		{/if}
	</div>

	{#each eq.bands as band, i (i)}
		<div
			class="flex flex-col items-center py-2 {graphic ? 'min-w-[2.625rem] max-w-20 flex-1' : 'w-28 shrink-0 border-r'} {selected === i ? 'bg-primary/10' : ''} {band.on ? '' : 'opacity-45'}"
			style={graphic ? undefined : `--primary:${bandColor(i)}`}
			role="group"
			aria-label={t('audio.band_n', { n: i + 1 })}
			data-band={i}
			onfocusin={() => (selected = i)}
		>
			<div class="flex {graphic ? 'h-9' : 'h-16'} w-full flex-col items-center gap-1 px-1.5 text-[10px] leading-4 tabular-nums">
				{#if graphic}
					<span class="font-semibold">{i + 1}</span>
					<span class="whitespace-nowrap font-medium" title={fmtFreq(band.f)}>{short(band.f)}</span>
				{:else}
					<label class="flex cursor-pointer items-center gap-1.5 text-xs font-semibold">
						<span style="color:var(--primary)">{i + 1}</span>
						<Switch size="sm" checked={band.on} onCheckedChange={(on) => onEdit(i, { on })} aria-label="{t('audio.active')} {i + 1}" />
					</label>
					<Select.Root type="single" value={band.type} onValueChange={(v) => onEdit(i, { type: v as EqType })}>
						<Select.Trigger size="sm" class="w-full text-xs" aria-label="{t('audio.type')} {i + 1}">
							<span class="truncate">{t(`audio.types.${band.type}`)}</span>
						</Select.Trigger>
						<Select.Content>
							{#each TYPES as type (type)}
								<Select.Item value={type} label={t(`audio.types.${type}`)} />
							{/each}
						</Select.Content>
					</Select.Root>
				{/if}
			</div>
			<div class="relative my-2 flex min-h-0 w-full flex-1 justify-center">
				<!-- 0 dB, and the fill from it to the gain: a boost and a cut both start here. -->
				<span
					bind:this={meters[i]}
					class="pointer-events-none absolute inset-y-0 w-4 origin-bottom rounded-sm bg-primary/15"
					style="transform:scaleY(0)"
					aria-hidden="true"
				></span>
				<span class="absolute top-1/2 h-px w-5 bg-foreground/25" aria-hidden="true"></span>
				<Slider
					orientation="vertical"
					type="single"
					value={band.g}
					min={L.gMin}
					max={L.gMax}
					step={0.1}
					thumbPositioning="exact"
					disabled={!hasGain(band)}
					class="!h-full !min-h-0 [&_[data-slot=slider-range]]:hidden [&_[data-slot=slider-track]]:!w-1"
					thumbLabel="{fmtFreq(band.f)}: {fmtDb(band.g)}"
					ondblclick={() => onEdit(i, { g: 0 })}
					onValueChange={(v: number) => onEdit(i, { g: +v.toFixed(1) })}
				/>
				{#if hasGain(band)}
					<span
						class="pointer-events-none absolute w-1 bg-primary"
						style="top:{top(Math.max(0, band.g))}%;height:{(Math.abs(band.g) / (L.gMax - L.gMin)) * 100}%"
						aria-hidden="true"
					></span>
				{/if}
			</div>
			<span class="h-4 text-[11px] leading-4 tabular-nums text-muted-foreground">
				{hasGain(band) ? `${band.g > 0 ? '+' : ''}${band.g.toFixed(1)} dB` : '–'}
			</span>
			{#if !graphic}
				<div class="flex flex-col items-center gap-2 pt-2">
					<Knob p={FREQ} label={t('audio.params.frequency')} value={band.f} onChange={(f) => onEdit(i, { f })} />
					<Knob p={Q} label={t('audio.params.q')} value={band.q} onChange={(q) => onEdit(i, { q })} />
					<button
						type="button"
						class="flex size-6 cursor-pointer items-center justify-center rounded-md text-muted-foreground hover:bg-foreground/10 hover:text-destructive focus-visible:ring-2 focus-visible:ring-ring"
						aria-label={t('audio.remove_band', { n: i + 1 })}
						title={t('audio.remove_band', { n: i + 1 })}
						onclick={() => onRemove(i)}
					>
						<HugeiconsIcon icon={Delete02Icon} class="h-3.5 w-3.5" />
					</button>
				</div>
			{/if}
		</div>
	{:else}
		<p class="self-center px-4 text-sm text-muted-foreground">{t('audio.no_bands')}</p>
	{/each}

	{#if eq.mode === 'parametric' && eq.bands.length < L.maxBands}
		<button
			type="button"
			class="flex w-10 shrink-0 cursor-pointer items-center justify-center border-l text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
			aria-label={t('audio.add_band')}
			title={t('audio.add_band')}
			onclick={onAdd}
		>
			<HugeiconsIcon icon={Add01Icon} class="h-4 w-4" />
		</button>
	{/if}
</div>
