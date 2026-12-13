<script lang="ts">
	// One number of the rack as a rotary control, or with `bar` as a vertical level. Drag up and down
	// (Shift for fine), wheel, arrow keys, double-click for the default, or type under it.
	import { clampTo, fromPos, toPos, type Param } from '$lib/rack';

	let { p, label, value, onChange, bar = false }: { p: Param; label: string; value: number; onChange: (v: number) => void; bar?: boolean } =
		$props();

	const scale = $derived(p.scale ?? 1);
	const shown = (v: number) => +(v * scale).toFixed(p.scale ? 0 : p.step < 0.1 ? 2 : p.step < 1 ? 1 : 0);
	const pos = $derived(toPos(p, value));

	// The dial sweeps 270 degrees, open at the bottom.
	const R = 18;
	const at = (turn: number) => {
		const a = (135 + turn * 270) * (Math.PI / 180);
		return `${(24 + R * Math.cos(a)).toFixed(2)} ${(24 + R * Math.sin(a)).toFixed(2)}`;
	};
	const arc = (to: number) => `M ${at(0)} A ${R} ${R} 0 ${to * 270 > 180 ? 1 : 0} 1 ${at(to)}`;

	const set = (next: number) => {
		const v = fromPos(p, Math.min(1000, Math.max(0, next)));
		if (v !== value) onChange(v);
	};
	// One step of the parameter, or 1% of the sweep where a step is too small to see.
	function nudge(direction: number, big = false) {
		if (p.log || (p.max - p.min) / p.step > 200) set(pos + direction * (big ? 100 : 10));
		else onChange(clampTo(p, +(value + direction * p.step * (big ? 10 : 1)).toFixed(3)));
	}

	let drag: { y: number; pos: number } | null = null;
	function down(e: PointerEvent) {
		if (e.button !== 0) return;
		e.preventDefault();
		const el = e.currentTarget as HTMLElement;
		el.focus({ preventScroll: true });
		el.setPointerCapture(e.pointerId);
		drag = { y: e.clientY, pos };
	}
	function move(e: PointerEvent) {
		if (drag) set(drag.pos + ((drag.y - e.clientY) / (e.shiftKey ? 800 : 160)) * 1000);
	}

	// Not passive: the page must not scroll while the wheel turns a dial.
	function wheel(node: HTMLElement) {
		const turn = (e: WheelEvent) => {
			if (document.activeElement !== node || !e.deltaY) return;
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
		if (Number.isFinite(el.valueAsNumber)) onChange(clampTo(p, el.valueAsNumber / scale));
		el.value = String(shown(value));
	}
</script>

<div class="flex w-[4.75rem] flex-col items-center gap-1">
	<span class="w-full truncate text-center text-xs font-medium text-muted-foreground" title={label}>{label}</span>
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
				<div class="absolute inset-0 origin-bottom bg-primary/70" style="transform:scaleY({pos / 1000})"></div>
			</div>
		{:else}
			<svg viewBox="0 0 48 48" class="size-12" aria-hidden="true">
				<path d={arc(1)} fill="none" class="stroke-foreground/15" stroke-width="4" stroke-linecap="round" />
				{#if pos > 0}
					<path d={arc(pos / 1000)} fill="none" class="stroke-primary" stroke-width="4" stroke-linecap="round" />
				{/if}
				<circle cx="24" cy="24" r="11" class="fill-foreground/10" />
				<line x1="24" y1="24" x2="24" y2="14" class="stroke-foreground" stroke-width="2.5" stroke-linecap="round" transform="rotate({-135 + (pos / 1000) * 270} 24 24)" />
			</svg>
		{/if}
	</div>
	<span class="flex w-full items-baseline justify-center gap-0.5 rounded-md focus-within:ring-2 focus-within:ring-ring/50">
		<input
			type="number"
			class="min-w-0 [appearance:textfield] bg-transparent text-right text-xs tabular-nums outline-none [&::-webkit-inner-spin-button]:appearance-none"
			style="width:{String(shown(value)).length + 0.5}ch"
			min={shown(p.min)}
			max={shown(p.max)}
			step={+(p.step * scale).toFixed(2)}
			value={shown(value)}
			aria-label={p.unit ? `${label} (${p.unit})` : label}
			onchange={typed}
		/>
		<span class="text-[11px] text-muted-foreground" aria-hidden="true">{p.unit}</span>
	</span>
</div>
