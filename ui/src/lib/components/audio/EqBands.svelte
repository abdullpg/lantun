<script lang="ts">
	// Every band as a fader with the level of its slice of the sound behind it, the picked one's gain
	// typed right under it. Below them what else that band has: type, frequency, Q, Mute, Solo,
	// Bypass. One accent colour: the shape of the curve is what should stand out.
	import type { Snippet } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Add01Icon, ArrowLeft01Icon, ArrowRight01Icon, Delete02Icon } from '@hugeicons/core-free-icons';
	import * as Select from '$lib/components/ui/select';
	import Knob from './Knob.svelte';
	import { prepare } from './meterdraw';
	import { EQ_LIMITS, fmtDb, fmtFreq, type EqBand, type EqState, type EqType } from '$lib/audio/eq-curve';
	import type { Param } from '$lib/audio/rack';
	import { t } from '$lib/i18n.svelte';
	import { subscribeSpectrum, viz } from '$lib/audio/spectrum.svelte';
	import { bandLevel, follower } from '$lib/audio/viz';
	import { view } from '$lib/system/video.svelte';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { np } from '$lib/player/player.svelte';

	let {
		eq,
		selected = $bindable(),
		onEdit,
		onAdd,
		onRemove,
		tone
	}: {
		eq: EqState;
		selected: number;
		onEdit: (i: number, patch: Partial<EqBand>) => void;
		onAdd: () => void;
		onRemove: (i: number) => void;
		/** The equalizer's own dials, at the end of the band's. */
		tone: Snippet;
	} = $props();

	const L = EQ_LIMITS;
	const parametric = $derived(eq.mode === 'parametric');
	const picked = $derived(Math.max(0, Math.min(selected, eq.bands.length - 1)));
	const band = $derived(eq.bands[picked] as EqBand | undefined);

	// One canvas behind all the faders; where each fader sits is measured when the layout changes.
	let canvas: HTMLCanvasElement | undefined = $state();
	let strip: HTMLElement | undefined = $state();
	let faders: HTMLElement[] = $state([]);
	let slots: { x: number; y: number; h: number }[] = [];
	let heights: number[] = [];
	function measure() {
		if (!strip) return;
		const from = strip.getBoundingClientRect();
		slots = faders.slice(0, eq.bands.length).map((el) => {
			const r = el.getBoundingClientRect();
			return { x: r.left - from.left + r.width / 2 - 12, y: r.top - from.top, h: r.height };
		});
		paint();
	}
	function paint() {
		const g = prepare(canvas);
		if (!g) return;
		g.ctx.fillStyle = getComputedStyle(canvas!).color;
		g.ctx.globalAlpha = 0.14;
		slots.forEach(({ x, y, h }, i) => {
			const level = (heights[i] ?? 0) * h;
			g.ctx.fillRect(x, y + h - level, 24, level);
		});
	}
	$effect(() => {
		void [eq.bands.length, strip, canvas];
		if (!strip) return;
		const resize = new ResizeObserver(measure);
		resize.observe(strip);
		return () => resize.disconnect();
	});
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
			heights = follow(ranges.map(([lo, hi]) => bandLevel(db, lo, hi)));
			paint();
		});
		return () => {
			release();
			heights = [];
			paint();
		};
	});

	const TYPES: EqType[] = ['peak', 'lowshelf', 'highshelf', 'lowpass', 'highpass', 'bandpass', 'notch'];
	const FREQ: Param = { key: 'f', label: 'frequency', unit: 'Hz', min: L.fMin, max: L.fMax, step: 0.1, def: 1000, log: true };
	const Q: Param = { key: 'q', label: 'q', unit: '', min: L.qMin, max: L.qMax, step: 0.01, def: 1, log: true };
	const GAIN: Param = { key: 'g', label: 'gain', unit: 'dB', min: L.gMin, max: L.gMax, step: 0.1, def: 0 };
	const SCALE = [24, 12, 0, -12, -24];
	const hasGain = (b: EqBand) => b.type === 'peak' || b.type === 'lowshelf' || b.type === 'highshelf';
	// `|| 0` turns -0 into 0, so a band never reads "-0.0".
	const db1 = (g: number) => (Math.round(g * 10) / 10 || 0).toFixed(1);
	const short = (f: number) => (f >= 1000 ? `${+(f / 1000).toFixed(1)}k` : `${Math.round(f)}`);
	// What a frequency sounds like, for the tooltip.
	const REGIONS = [[60, 'sub'], [250, 'bass'], [500, 'low_mid'], [2000, 'mid'], [4000, 'high_mid'], [6000, 'presence'], [Infinity, 'air']] as const;
	const about = (f: number) => `${fmtFreq(f)} · ${t(`audio.regions.${REGIONS.find(([below]) => f < below)![1]}`)}`;
	// Height of a gain on the fader, % from the top.
	const top = (g: number) => (1 - (g - L.gMin) / (L.gMax - L.gMin)) * 100;

	// One Solo at a time, as the player honours one.
	function solo(i: number) {
		const on = !eq.bands[i].solo;
		if (on) eq.bands.forEach((b, j) => j !== i && b.solo && onEdit(j, { solo: false }));
		onEdit(i, { solo: on });
	}
	const step = (by: number) => (selected = (picked + by + eq.bands.length) % eq.bands.length);

	const chip = (on: boolean) =>
		`h-8 cursor-pointer rounded-lg border px-3 text-xs font-medium transition-colors focus-visible:ring-2 focus-visible:ring-ring ${on ? 'border-primary bg-primary text-primary-foreground' : 'text-muted-foreground hover:bg-foreground/10 hover:text-foreground'}`;
	const icon =
		'flex size-8 cursor-pointer items-center justify-center rounded-lg border text-muted-foreground hover:bg-foreground/10 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring';
</script>

<svelte:document onvisibilitychange={() => (pageVisible = document.visibilityState === 'visible')} />

<div class="scroll-layers flex min-h-[15rem] flex-1 overflow-x-auto rounded-xl border bg-card" data-keeps-focus>
	<div class="relative flex w-max min-w-full shrink-0" bind:this={strip}>
		<canvas bind:this={canvas} class="pointer-events-none absolute inset-0 h-full w-full text-primary" aria-hidden="true"></canvas>
		<!-- The dB scale, built like a column so its marks line up with the faders. -->
		<div class="sticky left-0 z-10 flex w-8 shrink-0 flex-col border-r bg-card py-2 text-[10px] tabular-nums text-muted-foreground" aria-hidden="true">
			<div class="h-9"></div>
			<div class="relative my-2 min-h-0 flex-1">
				{#each SCALE as db (db)}
					<span class="absolute right-1 -translate-y-1/2" style="top:{top(db)}%">{db > 0 ? `+${db}` : db}</span>
				{/each}
			</div>
			<div class="h-4 text-right leading-4">dB</div>
			<div class="h-4"></div>
		</div>

		{#each eq.bands as b, i (i)}
			<div
				class="flex min-w-[2.75rem] max-w-20 flex-1 flex-col items-center rounded-lg py-2 {picked === i ? 'bg-primary/10' : 'hover:bg-foreground/5'}"
				title={about(b.f)}
				role="group"
				aria-label={t('audio.band_n', { n: i + 1 })}
				data-band={i}
				onfocusin={() => (selected = i)}
				onpointerdown={() => (selected = i)}
			>
				<div class="flex h-9 flex-col items-center text-[10px] leading-4 tabular-nums">
					<span class="font-semibold {picked === i ? 'text-primary' : 'text-muted-foreground'}">{i + 1}</span>
					<span class="whitespace-nowrap font-medium">{short(b.f)}</span>
				</div>
				<div bind:this={faders[i]} class="relative my-2 min-h-0 w-full flex-1 {b.on ? '' : 'opacity-40'}">
					<span class="pointer-events-none absolute left-1/2 top-1/2 h-px w-8 -translate-x-1/2 bg-foreground/25" aria-hidden="true"></span>
					{#if hasGain(b)}
						<Knob fader p={GAIN} label="{fmtFreq(b.f)}, {t('audio.params.gain')}" value={b.g} onChange={(g) => onEdit(i, { g })} />
					{/if}
				</div>
				{#if picked === i && hasGain(b)}
					<input
						type="number"
						class="h-4 w-full min-w-0 [appearance:textfield] rounded bg-foreground/10 text-center text-xs leading-4 font-semibold tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-ring [&::-webkit-inner-spin-button]:appearance-none"
						min={L.gMin}
						max={L.gMax}
						step="0.1"
						value={db1(b.g)}
						aria-label="{fmtFreq(b.f)}, {t('audio.params.gain')} (dB)"
						onchange={(e) => {
							const el = e.currentTarget;
							if (Number.isFinite(el.valueAsNumber)) onEdit(i, { g: el.valueAsNumber });
							else el.value = String(+b.g.toFixed(1));
						}}
					/>
				{:else}
					<span class="h-4 text-xs font-medium leading-4 tabular-nums {b.g && hasGain(b) ? 'text-foreground' : 'text-muted-foreground'}">
						{hasGain(b) ? `${+db1(b.g) > 0 ? '+' : ''}${db1(b.g)}` : '–'}
					</span>
				{/if}
				<span class="h-4 text-[10px] font-bold leading-4 text-primary">
					{b.solo ? 'S' : ''}{b.mute ? 'M' : ''}{b.on ? '' : 'B'}
				</span>
			</div>
		{:else}
			<p class="self-center px-4 text-sm text-muted-foreground">{t('audio.no_bands')}</p>
		{/each}

		{#if parametric && eq.bands.length < L.maxBands}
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
</div>

<div class="mt-3 flex shrink-0 flex-wrap items-stretch gap-3" data-keeps-focus>
	{#if band}
		<fieldset class="flex min-w-0 flex-1 flex-wrap items-center justify-between gap-x-4 gap-y-2 rounded-xl border bg-card px-3 py-2">
			<legend class="sr-only">{t('audio.band_n', { n: picked + 1 })}</legend>
			<div class="flex flex-col gap-2">
				<div class="flex items-center gap-1">
					<button type="button" class={icon} aria-label={t('audio.prev_band')} title={t('audio.prev_band')} onclick={() => step(-1)}>
						<HugeiconsIcon icon={ArrowLeft01Icon} class="ico-back h-4 w-4" />
					</button>
					<span class="w-24 text-center leading-tight" title={about(band.f)}>
						<span class="block text-sm font-semibold text-primary">{t('audio.band_n', { n: picked + 1 })}</span>
						<span class="block text-xs tabular-nums text-muted-foreground">{fmtFreq(band.f)}</span>
					</span>
					<button type="button" class={icon} aria-label={t('audio.next_band')} title={t('audio.next_band')} onclick={() => step(1)}>
						<HugeiconsIcon icon={ArrowRight01Icon} class="ico-fwd h-4 w-4" />
					</button>
				</div>
				<div class="flex items-center gap-1">
					<button type="button" class={chip(!!band.mute)} aria-pressed={!!band.mute} title={t('audio.mute_hint')} onclick={() => onEdit(picked, { mute: !band.mute })}>
						{t('audio.params.mute')}
					</button>
					<button type="button" class={chip(!!band.solo)} aria-pressed={!!band.solo} title={t('audio.solo_hint')} onclick={() => solo(picked)}>
						{t('audio.params.solo')}
					</button>
					<button type="button" class={chip(!band.on)} aria-pressed={!band.on} title={t('audio.bypass_hint')} onclick={() => onEdit(picked, { on: !band.on })}>
						{t('audio.bypass')}
					</button>
				</div>
			</div>
			{#if parametric}
				<div class="flex flex-col gap-1">
					<span class="text-xs font-medium text-muted-foreground">{t('audio.type')}</span>
					<Select.Root type="single" value={band.type} onValueChange={(v) => onEdit(picked, { type: v as EqType })}>
						<Select.Trigger size="sm" class="w-32" aria-label="{t('audio.type')} {picked + 1}">
							<span class="truncate">{t(`audio.types.${band.type}`)}</span>
						</Select.Trigger>
						<Select.Content>
							{#each TYPES as type (type)}
								<Select.Item value={type} label={t(`audio.types.${type}`)} />
							{/each}
						</Select.Content>
					</Select.Root>
				</div>
			{/if}
			<div class="flex items-start gap-1">
				{#if parametric}
					<Knob p={FREQ} label={t('audio.params.frequency')} value={band.f} onChange={(f) => onEdit(picked, { f })} />
				{/if}
				{#if parametric && hasGain(band)}
					<Knob p={GAIN} label={t('audio.params.gain')} value={band.g} onChange={(g) => onEdit(picked, { g })} />
				{/if}
				{#if parametric}
					<Knob p={Q} label={t('audio.params.q')} value={band.q} onChange={(q) => onEdit(picked, { q })} />
				{/if}
			</div>
			{#if parametric}
				<button
					type="button"
					class="{icon} hover:text-destructive"
					aria-label={t('audio.remove_band', { n: picked + 1 })}
					title={t('audio.remove_band', { n: picked + 1 })}
					onclick={() => onRemove(picked)}
				>
					<HugeiconsIcon icon={Delete02Icon} class="h-4 w-4" />
				</button>
			{/if}
		</fieldset>
	{/if}
	<div class="flex items-center gap-1 rounded-xl border bg-card px-2 py-2">
		{@render tone()}
	</div>
</div>
