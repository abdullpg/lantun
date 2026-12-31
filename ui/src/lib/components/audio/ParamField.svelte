<script lang="ts">
	// One number of the rack: a typed value with its unit, and a slider when `slider` is set.
	import { Slider } from '$lib/components/ui/slider';
	import { clampTo, fromPos, toPos, type Param } from '$lib/audio/rack';

	let {
		p,
		label,
		value,
		onChange,
		slider = false,
		inline = false,
		disabled = false,
		class: className = ''
	}: {
		p: Param;
		label: string;
		value: number;
		onChange: (v: number) => void;
		slider?: boolean;
		/** `Bands: 31` as one pill, for a toolbar row. */
		inline?: boolean;
		disabled?: boolean;
		class?: string;
	} = $props();

	const scale = $derived(p.scale ?? 1);
	const shown = (v: number) => +(v * scale).toFixed(p.scale ? 0 : p.step < 0.1 ? 2 : p.step < 1 ? 1 : 0);

	function typed(e: Event & { currentTarget: HTMLInputElement }) {
		const el = e.currentTarget;
		if (Number.isFinite(el.valueAsNumber)) onChange(clampTo(p, el.valueAsNumber / scale));
		// What was applied (clamped), or what was there before for an empty field.
		el.value = String(shown(value));
	}
</script>

<div class="{slider ? 'grid grid-cols-[7rem_minmax(0,1fr)_7.5rem] items-center gap-3' : inline ? 'flex h-8 items-center gap-1 rounded-full bg-foreground/[0.07] pl-3' : 'flex flex-col gap-1'} {className}">
	<span class="truncate text-xs font-medium text-muted-foreground">{label}{inline ? ':' : ''}</span>
	{#if slider}
		<Slider
			type="single"
			value={toPos(p, value)}
			min={0}
			max={1000}
			step={1}
			{disabled}
			class="min-w-0 [&_[data-slot=slider-track]]:!h-1"
			thumbLabel={label}
			ondblclick={() => onChange(p.def)}
			onValueChange={(v: number) => {
				if (v !== toPos(p, value)) onChange(fromPos(p, v));
			}}
		/>
	{/if}
	<span
		class="flex h-8 items-center gap-1 px-2 focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/50 {inline
			? 'w-12 rounded-full'
			: 'rounded-md border border-input bg-background'} {disabled ? 'opacity-50' : ''}"
	>
		<input
			type="number"
			class="w-full min-w-0 bg-transparent text-sm tabular-nums outline-none {inline ? '[appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none' : ''}"
			min={shown(p.min)}
			max={shown(p.max)}
			step={+(p.step * scale).toFixed(2)}
			value={shown(value)}
			{disabled}
			aria-label={p.unit ? `${label} (${p.unit})` : label}
			onchange={typed}
		/>
		<span class="shrink-0 text-xs text-muted-foreground" aria-hidden="true">{p.unit}</span>
	</span>
</div>
