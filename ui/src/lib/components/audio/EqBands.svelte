<script lang="ts">
	// Every band without the canvas: vertical sliders in a graphic mode, a table in parametric.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Add01Icon, Delete02Icon } from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Slider } from '$lib/components/ui/slider';
	import { Switch } from '$lib/components/ui/switch';
	import * as Select from '$lib/components/ui/select';
	import { EQ_LIMITS, fmtDb, fmtFreq, type EqBand, type EqState, type EqType } from '$lib/eq-curve';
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
	const FIELDS = [
		{ key: 'f', label: 'audio.frequency', min: L.fMin, max: L.fMax },
		{ key: 'g', label: 'audio.gain', min: L.gMin, max: L.gMax },
		{ key: 'q', label: 'audio.q', min: L.qMin, max: L.qMax }
	] as const;
	const GRID = 'grid min-w-[36rem] grid-cols-[2.5rem_minmax(8rem,1.3fr)_repeat(3,minmax(5rem,1fr))_2rem] items-center gap-2 px-3';

	const short = (f: number) => (f >= 1000 ? `${+(f / 1000).toFixed(1)}k` : `${+f.toFixed(1)}`);
	// Rounded for show only.
	const shown = (key: 'f' | 'g' | 'q', v: number) => +v.toFixed(key === 'q' ? 2 : 1);

	function typed(e: Event & { currentTarget: HTMLInputElement }, i: number, key: 'f' | 'g' | 'q') {
		const el = e.currentTarget;
		const v = el.valueAsNumber;
		if (Number.isFinite(v)) onEdit(i, { [key]: v });
		// What was applied (clamped), or what was there before for an empty field.
		el.value = String(shown(key, eq.bands[i][key]));
	}
</script>

{#if eq.mode !== 'parametric'}
	<div class="overflow-x-auto rounded-2xl border bg-card">
		<div class="flex min-w-max px-2 py-4 lg:min-w-full">
			{#each eq.bands as band, i (i)}
				<div class="flex min-w-7 flex-1 flex-col items-center gap-2" onfocusin={() => (selected = i)}>
					<span class="text-[10px] tabular-nums text-muted-foreground">
						{band.g > 0 ? '+' : ''}{+band.g.toFixed(1)}
					</span>
					<div class="relative flex h-40 justify-center">
						<!-- 0 dB: a boost and a cut start here, so a fill from the bottom would say nothing. -->
						<span class="absolute top-1/2 h-px w-6 bg-foreground/30" aria-hidden="true"></span>
						<Slider
							orientation="vertical"
							type="single"
							value={band.g}
							min={L.gMin}
							max={L.gMax}
							step={0.1}
							class="h-40 [&_[data-slot=slider-range]]:hidden [&_[data-slot=slider-track]]:!w-1"
							thumbLabel="{fmtFreq(band.f)}: {fmtDb(band.g)}"
							ondblclick={() => onEdit(i, { g: 0 })}
							onValueChange={(v: number) => onEdit(i, { g: +v.toFixed(1) })}
						/>
					</div>
					<span class="text-[10px] font-medium text-muted-foreground">{short(band.f)}</span>
				</div>
			{/each}
		</div>
	</div>
{:else}
	<div class="overflow-x-auto rounded-2xl border bg-card py-2">
		<div class="{GRID} pb-1 text-[11px] font-semibold text-muted-foreground">
			<span>{t('audio.active')}</span>
			<span>{t('audio.type')}</span>
			<span>{t('audio.frequency')}</span>
			<span>{t('audio.gain')}</span>
			<span>{t('audio.q')}</span>
		</div>
		{#each eq.bands as band, i (i)}
			<div
				class="{GRID} py-1 {selected === i ? 'bg-primary/10' : ''}"
				role="group"
				aria-label={t('audio.band_n', { n: i + 1 })}
				onfocusin={() => (selected = i)}
			>
				<Switch
					size="sm"
					checked={band.on}
					onCheckedChange={(on) => onEdit(i, { on })}
					aria-label="{t('audio.active')} {i + 1}"
				/>
				<Select.Root type="single" value={band.type} onValueChange={(v) => onEdit(i, { type: v as EqType })}>
					<Select.Trigger size="sm" class="w-full" aria-label={t('audio.type')}>
						{t(`audio.types.${band.type}`)}
					</Select.Trigger>
					<Select.Content>
						{#each TYPES as type (type)}
							<Select.Item value={type} label={t(`audio.types.${type}`)} />
						{/each}
					</Select.Content>
				</Select.Root>
				{#each FIELDS as field (field.key)}
					<Input
						type="number"
						class="h-8 tabular-nums"
						min={field.min}
						max={field.max}
						step="any"
						value={shown(field.key, band[field.key])}
						disabled={field.key === 'g' && !['peak', 'lowshelf', 'highshelf'].includes(band.type)}
						aria-label={t(field.label)}
						onchange={(e: Event & { currentTarget: HTMLInputElement }) => typed(e, i, field.key)}
					/>
				{/each}
				<Button
					variant="ghost"
					size="icon-sm"
					class="text-muted-foreground hover:text-destructive"
					onclick={() => onRemove(i)}
					aria-label={t('audio.remove_band', { n: i + 1 })}
					title={t('audio.remove_band', { n: i + 1 })}
				>
					<HugeiconsIcon icon={Delete02Icon} class="h-4 w-4" />
				</Button>
			</div>
		{:else}
			<p class="px-3 py-4 text-sm text-muted-foreground">{t('audio.no_bands')}</p>
		{/each}
		<div class="px-3 pt-2">
			<Button variant="outline" size="sm" disabled={eq.bands.length >= L.maxBands} onclick={onAdd}>
				<HugeiconsIcon icon={Add01Icon} class="h-4 w-4" />
				{t('audio.add_band')}
			</Button>
		</div>
	</div>
{/if}
