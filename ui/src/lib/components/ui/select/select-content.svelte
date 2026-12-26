<script lang="ts">
	import { Select as SelectPrimitive } from "bits-ui";
	import SelectPortal from "./select-portal.svelte";
	import SelectScrollButton from "./select-scroll-button.svelte";
	import { cn, type WithoutChild } from "$lib/utils.js";
	import type { ComponentProps } from "svelte";
	import type { WithoutChildrenOrChild } from "$lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		sideOffset = 4,
		portalProps,
		children,
		preventScroll = true,
		...restProps
	}: WithoutChild<SelectPrimitive.ContentProps> & {
		portalProps?: WithoutChildrenOrChild<ComponentProps<typeof SelectPortal>>;
	} = $props();

	// Our own arrows, not the library's: its down button pulls the list back to the picked item
	// every time it reappears, so scrolling up from the bottom jumped there.
	let viewport = $state<HTMLElement | null>(null);
	let above = $state(false);
	let below = $state(false);
	$effect(() => {
		const v = viewport;
		if (!v) return;
		const check = () => {
			above = v.scrollTop > 1;
			below = v.scrollTop + v.clientHeight < v.scrollHeight - 1;
		};
		const sizes = new ResizeObserver(check);
		for (const el of [v, ...v.children]) sizes.observe(el);
		v.addEventListener("scroll", check, { passive: true });
		return () => {
			sizes.disconnect();
			v.removeEventListener("scroll", check);
		};
	});
</script>

<SelectPortal {...portalProps}>
	<SelectPrimitive.Content
		bind:ref
		{sideOffset}
		{preventScroll}
		data-slot="select-content"
		class={cn(
			"bg-popover text-popover-foreground data-open:animate-in data-closed:animate-out data-closed:fade-out-0 data-open:fade-in-0 data-closed:zoom-out-95 data-open:zoom-in-95 data-[side=bottom]:slide-in-from-top-2 data-[side=left]:slide-in-from-right-2 data-[side=right]:slide-in-from-left-2 data-[side=top]:slide-in-from-bottom-2 ring-foreground/5 min-w-36 rounded-2xl shadow-2xl ring-1 duration-100 data-[side=inline-start]:slide-in-from-right-2 data-[side=inline-end]:slide-in-from-left-2 relative isolate z-50 flex max-h-[min(var(--bits-select-content-available-height),24rem)] flex-col overflow-hidden",
			className
		)}
		{...restProps}
	>
		{#if above}<SelectScrollButton {viewport} to={-1} />{/if}
		<SelectPrimitive.Viewport
			bind:ref={viewport}
			class={cn(
				"min-h-0 w-full min-w-(--bits-select-anchor-width) scroll-my-1"
			)}
		>
			{@render children?.()}
		</SelectPrimitive.Viewport>
		{#if below}<SelectScrollButton {viewport} to={1} />{/if}
	</SelectPrimitive.Content>
</SelectPortal>
