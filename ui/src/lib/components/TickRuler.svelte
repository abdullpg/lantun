<script lang="ts">
	// A ruler that slides under a fixed needle: drag it, turn the wheel over it, or use the arrow
	// keys. Double click returns to the normal value. The ticks are one CSS gradient moved with
	// `background-position`, so a drag repaints this strip and nothing else.
	let {
		label,
		value,
		min,
		max,
		step,
		normal,
		format,
		disabled = false,
		oninput,
		oncommit
	}: {
		label: string;
		value: number;
		min: number;
		max: number;
		step: number;
		normal: number;
		format: (v: number) => string;
		disabled?: boolean;
		/** While it moves. */
		oninput: (v: number) => void;
		/** When it is let go. */
		oncommit: (v: number) => void;
	} = $props();

	/** Pixels between two ticks, and between two steps of the value. */
	const GAP = 10;
	const snap = (v: number) =>
		+(min + Math.round((Math.min(max, Math.max(min, v)) - min) / step) * step).toFixed(4);
	// Where a tick sits from the middle of the strip.
	const at = (v: number) => ((v - value) / step) * GAP;

	let drag: { id: number; x: number; from: number } | null = null;

	function down(e: PointerEvent) {
		if (disabled || e.button !== 0) return;
		(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
		drag = { id: e.pointerId, x: e.clientX, from: value };
	}
	function move(e: PointerEvent) {
		if (e.pointerId !== drag?.id) return;
		if (!e.buttons) return up(e);
		const next = snap(drag.from - ((e.clientX - drag.x) / GAP) * step);
		if (next !== value) oninput(next);
	}
	function up(e: PointerEvent) {
		if (e.pointerId !== drag?.id) return;
		const moved = value !== drag.from;
		drag = null;
		if (moved) oncommit(value);
	}
	function set(v: number) {
		const next = snap(v);
		if (!disabled && next !== value) oncommit(next);
	}
	function key(e: KeyboardEvent) {
		const to =
			e.key === 'ArrowLeft' || e.key === 'ArrowDown'
				? value - step
				: e.key === 'ArrowRight' || e.key === 'ArrowUp'
					? value + step
					: e.key === 'Home'
						? min
						: e.key === 'End'
							? max
							: null;
		if (to === null) return;
		e.preventDefault();
		set(to);
	}
	// Not the `onwheel` attribute: Svelte makes it passive, and the panel would scroll as well.
	function wheel(node: HTMLElement) {
		const on = (e: WheelEvent) => {
			if (disabled) return;
			e.preventDefault();
			set(value + (e.deltaY < 0 || e.deltaX > 0 ? step : -step));
		};
		node.addEventListener('wheel', on, { passive: false });
		return () => node.removeEventListener('wheel', on);
	}
</script>

<div
	role="slider"
	tabindex={disabled ? -1 : 0}
	aria-label={label}
	aria-valuemin={min}
	aria-valuemax={max}
	aria-valuenow={value}
	aria-valuetext={format(value)}
	aria-disabled={disabled}
	class="ruler relative h-9 touch-none select-none overflow-hidden rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring {disabled
		? 'opacity-40'
		: 'cursor-grab active:cursor-grabbing'}"
	onpointerdown={down}
	onpointermove={move}
	onpointerup={up}
	onpointercancel={up}
	onlostpointercapture={up}
	ondblclick={() => set(normal)}
	onkeydown={key}
	{@attach wheel}
>
	<!-- The ticks, only as wide as the range: its ends run out under the needle. -->
	<div
		class="ticks absolute bottom-1 h-4"
		style="left:calc(50% + {at(min) - 1}px);width:{((max - min) / step) * GAP + 2}px"
	></div>
	<!-- The normal value, in the accent colour, wherever it has slid to. -->
	<div class="absolute bottom-1 h-5 w-0.5 -translate-x-1/2 rounded-full bg-primary" style="left:calc(50% + {at(normal)}px)"></div>
	<!-- The needle. -->
	<div class="absolute left-1/2 top-0 -translate-x-1/2 border-x-[6px] border-t-[7px] border-x-transparent border-t-foreground/70"></div>
	<div class="absolute bottom-1 left-1/2 h-5 w-0.5 -translate-x-1/2 rounded-full bg-foreground"></div>
</div>

<style>
	.ruler {
		mask-image: linear-gradient(90deg, transparent, #000 22%, #000 78%, transparent);
	}
	.ticks {
		background-image: repeating-linear-gradient(
			90deg,
			color-mix(in oklab, var(--foreground) 34%, transparent) 0 2px,
			transparent 2px 10px
		);
	}
</style>
