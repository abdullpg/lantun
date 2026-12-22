<script lang="ts" module>
	import { tv, type VariantProps } from "tailwind-variants";

	export const tabsListVariants = tv({
		base: "rounded-4xl p-[3px] group-data-horizontal/tabs:h-9 group-data-vertical/tabs:rounded-2xl data-[variant=line]:rounded-none group/tabs-list text-muted-foreground inline-flex w-fit items-center justify-center group-data-[orientation=vertical]/tabs:h-fit group-data-[orientation=vertical]/tabs:flex-col",
		variants: {
			variant: {
				default: "cn-tabs-list-variant-default !rounded-[10px] !p-0.5 gap-0.5 bg-[rgb(118_118_128/0.2)] [--mark-bg:var(--background)] [--mark-shadow:0_2px_8px_rgb(0_0_0/0.25)] dark:[--mark-bg:color-mix(in_oklab,var(--foreground)_18%,transparent)] [&_[data-slot=tabs-trigger]]:!rounded-lg",
				line: "cn-tabs-list-variant-line gap-1 bg-transparent [--mark-bg:var(--primary)]",
			},
		},
		defaultVariants: {
			variant: "default",
		},
	});

	export type TabsListVariant = VariantProps<typeof tabsListVariants>["variant"];
</script>

<script lang="ts">
	import { Tabs as TabsPrimitive } from "bits-ui";
	import { cn } from "$lib/utils.js";
	import { slideMark } from "$lib/slidemark";
	import { dragTabs } from "$lib/dragtabs";

	let {
		ref = $bindable(null),
		variant = "default",
		class: className,
		...restProps
	}: TabsPrimitive.ListProps & {
		variant?: TabsListVariant;
	} = $props();

	// One marker slides between triggers: a pill (default) or the underline (line, horizontal).
	$effect(() => {
		if (!ref) return;
		const mark = slideMark(ref, variant === "line" ? { underline: 2 } : {});
		const drag = dragTabs(ref);
		return () => (mark.destroy(), drag());
	});
</script>

<TabsPrimitive.List
	bind:ref
	data-slot="tabs-list"
	data-variant={variant}
	class={cn(tabsListVariants({ variant }), className)}
	{...restProps}
/>
