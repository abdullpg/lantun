<script lang="ts">
	// Every band as a column: number, its settings, centre, Q, a vertical gain slider and the value.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Add01Icon, Delete02Icon, Settings01Icon } from '@hugeicons/core-free-icons';
	import * as Popover from '$lib/components/ui/popover';
	import * as Select from '$lib/components/ui/select';
	import { Button } from '$lib/components/ui/button';
	import { Slider } from '$lib/components/ui/slider';
	import { Switch } from '$lib/components/ui/switch';
	import ParamField from './ParamField.svelte';
	import { EQ_LIMITS, fmtDb, fmtFreq, type EqBand, type EqState, type EqType } from '$lib/eq-curve';
	import type { Param } from '$lib/rack';
	import { t } from '$lib/i18n.svelte';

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
	const TYPES: EqType[] = ['peak', 'lowshelf', 'highshelf', 'lowpass', 'highpass', 'bandpass', 'notch'];
	const FREQ: Param = { key: 'f', label: 'frequency', unit: 'Hz', min: L.fMin, max: L.fMax, step: 0.1, def: 1000 };
	const Q: Param = { key: 'q', label: 'q', unit: '', min: L.qMin, max: L.qMax, step: 0.01, def: 1 };
	const SCALE = [24, 12, 0, -12, -24];
	const hasGain = (b: EqBand) => b.type === 'peak' || b.type === 'lowshelf' || b.type === 'highshelf';
	const short = (f: number) => (f >= 1000 ? `${+(f / 1000).toFixed(1)}k` : `${Math.round(f)}`);
	// Height of a gain on the slider, % from the top.
	const top = (g: number) => (1 - (g - L.gMin) / (L.gMax - L.gMin)) * 100;
</script>

<div class="flex min-h-0 flex-1 overflow-x-auto rounded-xl border bg-card" data-keeps-focus>
	<!-- The dB scale, built like a column so its marks line up with the sliders. -->
	<div class="sticky left-0 z-10 flex w-8 shrink-0 flex-col border-r bg-card py-2 text-[10px] tabular-nums text-muted-foreground" aria-hidden="true">
		<div class="h-[5.25rem]"></div>
		<div class="relative my-2 min-h-0 flex-1">
			{#each SCALE as db (db)}
				<span class="absolute right-1 -translate-y-1/2" style="top:{top(db)}%">{db > 0 ? `+${db}` : db}</span>
			{/each}
		</div>
		<div class="h-4 text-right leading-4">dB</div>
	</div>

	{#each eq.bands as band, i (i)}
		<div
			class="flex min-w-[2.625rem] max-w-20 flex-1 flex-col items-center py-2 {selected === i ? 'bg-primary/10' : ''} {band.on ? '' : 'opacity-45'}"
			role="group"
			aria-label={t('audio.band_n', { n: i + 1 })}
			data-band={i}
			onfocusin={() => (selected = i)}
		>
			<div class="flex h-[5.25rem] flex-col items-center gap-0.5 text-[10px] leading-4 tabular-nums">
				<span class="font-semibold">{i + 1}</span>
				<Popover.Root onOpenChange={(open) => open && (selected = i)}>
					<Popover.Trigger
						class="flex size-6 cursor-pointer items-center justify-center rounded-md border text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
						aria-label={t('audio.band_settings', { n: i + 1 })}
						title={t('audio.band_settings', { n: i + 1 })}
					>
						<HugeiconsIcon icon={Settings01Icon} class="h-3.5 w-3.5" />
					</Popover.Trigger>
					<Popover.Content class="w-56 gap-3" data-keeps-focus>
						<label class="flex cursor-pointer items-center justify-between text-xs font-semibold">
							{t('audio.band_n', { n: i + 1 })}
							<Switch size="sm" checked={band.on} onCheckedChange={(on) => onEdit(i, { on })} aria-label="{t('audio.active')} {i + 1}" />
						</label>
						<div class="flex flex-col gap-1">
							<span class="text-xs font-medium text-muted-foreground">{t('audio.type')}</span>
							<Select.Root type="single" value={band.type} onValueChange={(v) => onEdit(i, { type: v as EqType })}>
								<Select.Trigger size="sm" class="w-full" aria-label={t('audio.type')}>{t(`audio.types.${band.type}`)}</Select.Trigger>
								<Select.Content>
									{#each TYPES as type (type)}
										<Select.Item value={type} label={t(`audio.types.${type}`)} />
									{/each}
								</Select.Content>
							</Select.Root>
						</div>
						<ParamField p={FREQ} label={t('audio.params.frequency')} value={band.f} onChange={(f) => onEdit(i, { f })} />
						<ParamField p={Q} label={t('audio.params.q')} value={band.q} onChange={(q) => onEdit(i, { q })} />
						<Button variant="ghost" size="sm" class="text-destructive" onclick={() => onRemove(i)}>
							<HugeiconsIcon icon={Delete02Icon} class="h-4 w-4" />
							{t('audio.remove_band', { n: i + 1 })}
						</Button>
					</Popover.Content>
				</Popover.Root>
				<span class="whitespace-nowrap font-medium" title={fmtFreq(band.f)}>{short(band.f)}</span>
				<span class="whitespace-nowrap text-muted-foreground">Q {+band.q.toFixed(band.q < 10 ? 2 : 1)}</span>
			</div>
			<div class="relative my-2 flex min-h-0 w-full flex-1 justify-center">
				<!-- 0 dB, and the fill from it to the gain: a boost and a cut both start here. -->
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
			<span class="h-4 text-[10px] leading-4 tabular-nums text-muted-foreground">
				{hasGain(band) ? `${band.g > 0 ? '+' : ''}${band.g.toFixed(1)}` : '–'}
			</span>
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
