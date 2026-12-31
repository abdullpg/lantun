<script lang="ts">
	// One number of the rack as a rotary control, with `bar` as a vertical level, or with `fader` as a
	// bare fader that fills the height it is given. Drag up and down (Shift for fine), wheel over it,
	// arrow keys, double-click for the default, or type under it.
	import { signedDb, typedNumber } from '$lib/audio/eq-curve';
	import { clampTo, fromPos, toPos, type Param } from '$lib/audio/rack';
	import { scrolling } from '$lib/system/scrolling';

	let {
		p,
		label,
		value,
		onChange,
		bar = false,
		fader = false,
		active = false,
		hint
	}: { p: Param; label: string; value: number; onChange: (v: number) => void; bar?: boolean; fader?: boolean; active?: boolean; hint?: string } = $props();

	const scale = $derived(p.scale ?? 1);
	const shown = (v: number) => +(v * scale).toFixed(p.scale ? 0 : p.step < 0.1 ? 2 : p.step < 1 ? 1 : 0);
	const db = $derived(p.unit === 'dB');
	const text = $derived(db ? signedDb(value) : String(shown(value)));
	const pos = $derived(toPos(p, value));
	// A control that goes both ways (balance, gain) fills from its zero, not from the left end.
	const bipolar = $derived(p.min < 0 && p.max > 0);
	const zero = $derived(bipolar ? toPos(p, 0) : 0);

	// The dial sweeps 270 degrees, open at the bottom.
	const R = 18;
	const at = (turn: number) => {
		const a = (135 + turn * 270) * (Math.PI / 180);
		return `${(24 + R * Math.cos(a)).toFixed(2)} ${(24 + R * Math.sin(a)).toFixed(2)}`;
	};
	const arc = (from: number, to: number) => `M ${at(from)} A ${R} ${R} 0 ${(to - from) * 270 > 180 ? 1 : 0} 1 ${at(to)}`;

	const set = (next: number) => {
		const v = fromPos(p, Math.min(1000, Math.max(0, next)));
		if (v !== value) onChange(v);
	};
	// One step of the parameter, or 1% of the sweep where a step is too small to see.
	function nudge(direction: number, big = false) {
		if (p.log || (p.max - p.min) / p.step > 200) set(pos + direction * (big ? 100 : 10));
		else onChange(clampTo(p, +(value + direction * p.step * (big ? 10 : 1)).toFixed(3)));
	}

	let drag: { y: number; pos: number; span: number } | null = null;
	function down(e: PointerEvent) {
		if (e.button !== 0) return;
		e.preventDefault();
		const el = e.currentTarget as HTMLElement;
		el.focus({ preventScroll: true });
		el.setPointerCapture(e.pointerId);
		// A fader's cap stays under the pointer; a dial takes 160 px for its whole sweep.
		drag = { y: e.clientY, pos, span: fader ? Math.max(1, el.clientHeight) : 160 };
	}
	function move(e: PointerEvent) {
		if (drag) set(drag.pos + ((drag.y - e.clientY) / (drag.span * (e.shiftKey ? 5 : 1))) * 1000);
	}

	// Not passive: the page must not scroll while the wheel turns a dial.
	function wheel(node: HTMLElement) {
		const turn = (e: WheelEvent) => {
			// A page already on the move keeps moving: only a wheel that starts here turns the dial.
			if (!e.deltaY || scrolling()) return;
			e.preventDefault();
			nudge(e.deltaY < 0 ? 1 : -1);
		};
		node.addEventListener('wheel', turn, { passive: false });
		return () => node.removeEventListener('wheel', turn);
	}

	function key(e: KeyboardEvent) {
		if (e.ctrlKey || e.metaKey || e.altKey) return;
		const step = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[e.key];
		if (step) nudge(step, e.shiftKey);
		else if (e.key === 'PageUp') nudge(1, true);
		else if (e.key === 'PageDown') nudge(-1, true);
		else if (e.key === 'Home') onChange(p.min);
		else if (e.key === 'End') onChange(p.max);
		else return;
		// Also tells the app's shortcuts (seek, volume) that the key is taken.
		e.preventDefault();
	}

	function typed(e: Event & { currentTarget: HTMLInputElement }) {
		const el = e.currentTarget;
		const typedValue = typedNumber(el.value);
		if (Number.isFinite(typedValue)) onChange(clampTo(p, typedValue / scale));
		el.value = text;
	}
</script>

{#if fader}
	<div
		role="slider"
		tabindex="0"
		aria-label={label}
		aria-valuemin={shown(p.min)}
		aria-valuemax={shown(p.max)}
		aria-valuenow={shown(value)}
		aria-valuetext="{shown(value)} {p.unit}"
		aria-orientation="vertical"
		class="group absolute inset-0 cursor-ns-resize touch-none rounded-md outline-none select-none focus-visible:ring-2 focus-visible:ring-ring"
		onpointerdown={down}
		onpointermove={move}
		onpointerup={() => (drag = null)}
		onpointercancel={() => (drag = null)}
		onlostpointercapture={() => (drag = null)}
		ondblclick={() => onChange(p.def)}
		onkeydown={key}
		{@attach wheel}
	>
		<span class="absolute inset-y-0 left-1/2 w-2 -translate-x-1/2 rounded-full bg-foreground/10"></span>
		<!-- From the default to the value: a boost and a cut both start in the middle. -->
		<span
			class="absolute left-1/2 w-2 -translate-x-1/2 rounded-full bg-primary"
			style="bottom:{Math.min(pos, toPos(p, p.def)) / 10}%;height:{Math.abs(pos - toPos(p, p.def)) / 10}%"
		></span>
		<span
			class="absolute left-1/2 h-3.5 w-7 -translate-x-1/2 translate-y-1/2 rounded-[4px] border border-primary shadow-sm {active ? 'bg-primary' : 'bg-card group-hover:bg-primary/20'}"
			style="bottom:{pos / 10}%"><span class="absolute inset-x-1 top-1/2 h-0.5 -translate-y-1/2 rounded-full {active ? 'bg-primary-foreground' : 'bg-primary'}"></span></span
		>
	</div>
{:else}
<div class="flex min-w-[4.75rem] flex-col items-center gap-1" title={hint}>
	<span class="w-full text-center text-xs font-medium whitespace-nowrap text-muted-foreground">{label}</span>
	<div
		role="slider"
		tabindex="0"
		aria-label={label}
		aria-valuemin={shown(p.min)}
		aria-valuemax={shown(p.max)}
		aria-valuenow={shown(value)}
		aria-valuetext="{shown(value)} {p.unit}"
		aria-orientation="vertical"
		class="cursor-ns-resize touch-none rounded-lg outline-none select-none focus-visible:ring-2 focus-visible:ring-ring"
		onpointerdown={down}
		onpointermove={move}
		onpointerup={() => (drag = null)}
		onpointercancel={() => (drag = null)}
		onlostpointercapture={() => (drag = null)}
		ondblclick={() => onChange(p.def)}
		onkeydown={key}
		{@attach wheel}
	>
		{#if bar}
			<div class="relative h-32 w-5 overflow-hidden rounded-md border bg-background">
				<div class="absolute inset-x-0 bg-primary/70" style="bottom:{Math.min(pos, zero) / 10}%;height:{Math.abs(pos - zero) / 10}%"></div>
				{#if bipolar}<div class="absolute inset-x-0 h-px bg-foreground/40" style="bottom:{zero / 10}%"></div>{/if}
			</div>
		{:else}
			<svg viewBox="0 0 48 48" class="size-14" aria-hidden="true">
				<path d={arc(0, 1)} fill="none" class="stroke-foreground/15" stroke-width="4" stroke-linecap="round" />
				{#if pos !== zero}
					<path d={arc(Math.min(pos, zero) / 1000, Math.max(pos, zero) / 1000)} fill="none" class="stroke-primary" stroke-width="4" stroke-linecap="round" />
				{/if}
				{#if bipolar}
					<circle cx={at(zero / 1000).split(' ')[0]} cy={at(zero / 1000).split(' ')[1]} r="1.5" class="fill-foreground/60" />
				{/if}
				<circle cx="24" cy="24" r="11" class="fill-foreground/10" />
				<line x1="24" y1="24" x2="24" y2="14" class="stroke-foreground" stroke-width="2.5" stroke-linecap="round" transform="rotate({-135 + (pos / 1000) * 270} 24 24)" />
			</svg>
		{/if}
	</div>
	<span class="flex w-full items-baseline justify-center rounded-md focus-within:ring-2 focus-within:ring-ring/50 {p.unit === '%' ? '' : 'gap-0.5'}">
		<input
			type={db ? 'text' : 'number'}
			inputmode="decimal"
			class="min-w-0 [appearance:textfield] bg-transparent text-right text-xs tabular-nums outline-none [&::-webkit-inner-spin-button]:appearance-none"
			style="width:{text.length + (p.unit === '%' ? 0 : 0.5)}ch"
			min={shown(p.min)}
			max={shown(p.max)}
			step={+(p.step * scale).toFixed(2)}
			value={text}
			aria-label={p.unit ? `${label} (${p.unit})` : label}
			onchange={typed}
		/>
		<span class="text-[11px] text-muted-foreground" aria-hidden="true">{p.unit}</span>
	</span>
</div>
{/if}