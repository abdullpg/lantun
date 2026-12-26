<script lang="ts">
	import { Slider as SliderPrimitive } from "bits-ui";
	import { cn, type WithoutChildrenOrChild } from "$lib/utils.js";

	let {
		ref = $bindable(null),
		value = $bindable(),
		orientation = "horizontal",
		thumbLabel,
		class: className,
		...restProps
	}: WithoutChildrenOrChild<SliderPrimitive.RootProps> & { thumbLabel?: string } = $props();

	// The wheel steps the value, as an arrow key on the thumb would, so bits-ui commits it the same
	// way. A page already scrolling keeps scrolling: only a wheel that starts here moves the slider.
	let scrolled = 0;
	$effect(() => {
		const node = ref as HTMLElement | null;
		if (!node) return;
		const note = (e: Event) => {
			if (e.target instanceof Node && e.target.contains(node)) scrolled = performance.now();
		};
		const turn = (e: WheelEvent) => {
			const thumb = node.querySelector<HTMLElement>('[data-slot="slider-thumb"]');
			if (!thumb || node.hasAttribute('data-disabled') || performance.now() - scrolled < 200) return;
			e.preventDefault();
			const up = e.deltaY < 0 || e.deltaX > 0;
			const key = orientation === 'vertical' ? (up ? 'ArrowUp' : 'ArrowDown') : up ? 'ArrowRight' : 'ArrowLeft';
			thumb.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
		};
		// Held still is a click, which glides; held and moved is a drag, which must not lag.
		let from: number | null = null;
		const down = (e: PointerEvent) => (from = orientation === 'vertical' ? e.clientY : e.clientX);
		const move = (e: PointerEvent) => {
			const at = orientation === 'vertical' ? e.clientY : e.clientX;
			if (from !== null && e.buttons && Math.abs(at - from) > 2) node.dataset.dragging = '';
		};
		const up = () => {
			from = null;
			delete node.dataset.dragging;
		};
		node.addEventListener('pointerdown', down);
		node.addEventListener('pointermove', move);
		node.addEventListener('lostpointercapture', up);
		window.addEventListener('pointerup', up);
		window.addEventListener('blur', up);
		node.addEventListener('wheel', turn, { passive: false });
		document.addEventListener('scroll', note, true);
		return () => {
			node.removeEventListener('wheel', turn);
			node.removeEventListener('pointerdown', down);
			node.removeEventListener('pointermove', move);
			node.removeEventListener('lostpointercapture', up);
			window.removeEventListener('pointerup', up);
			window.removeEventListener('blur', up);
			document.removeEventListener('scroll', note, true);
		};
	});
</script>

<!--
Discriminated Unions + Destructing (required for bindable) do not
get along, so we shut typescript up by casting `value` to `never`.
-->
<SliderPrimitive.Root
	bind:ref
	bind:value={value as never}
	data-slot="slider"
	{orientation}
	class={cn(
		"data-vertical:min-h-40 relative flex w-full touch-none items-center select-none data-disabled:opacity-50 data-vertical:h-full data-vertical:w-auto data-vertical:flex-col",
		className
	)}
	{...restProps}
>
	{#snippet children({ thumbItems })}
		<span
			data-slot="slider-track"
			data-orientation={orientation}
			class={cn(
				"bg-muted rounded-4xl data-horizontal:h-3 data-horizontal:w-full data-vertical:h-full data-vertical:w-3 bg-muted relative grow overflow-hidden data-horizontal:w-full data-vertical:h-full"
			)}
		>
			<SliderPrimitive.Range
				data-slot="slider-range"
				class={cn(
					"bg-primary absolute select-none data-horizontal:h-full data-vertical:w-full"
				)}
			/>
		</span>
		{#each thumbItems as thumb (thumb.index)}
			<SliderPrimitive.Thumb
				data-slot="slider-thumb"
				index={thumb.index}
				aria-label={thumbLabel ?? (restProps["aria-label"] as string | undefined)}
				class="ring-ring/40 size-5 rounded-4xl bg-white shadow-[0_2px_8px_rgb(0_0_0/0.35),0_0_0_0.5px_rgb(0_0_0/0.12)] cursor-grab transition-[scale] after:absolute after:-inset-0.5 after:rounded-full active:scale-110 active:cursor-grabbing focus-visible:ring-4 focus-visible:outline-hidden block shrink-0 select-none disabled:pointer-events-none disabled:opacity-50"
			/>
		{/each}
	{/snippet}
</SliderPrimitive.Root>
