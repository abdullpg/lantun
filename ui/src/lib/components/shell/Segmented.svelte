<script lang="ts" generics="V extends string">
	import { fromAction } from 'svelte/attachments'; import { slideMark } from '$lib/motion/slidemark';
	// One exclusive choice among a few, shown side by side.
	let {
		value,
		options,
		label,
		onpick
	}: {
		value: V;
		options: readonly { value: V; label: string }[];
		label: string;
		onpick: (value: V) => void;
	} = $props();
</script>

<div
	{@attach fromAction(slideMark)}
	role="group"
	aria-label={label}
	class="seg inline-flex max-w-full flex-wrap rounded-full bg-muted p-0.5 [--mark-bg:var(--background)] [--mark-shadow:0_1px_4px_rgb(0_0_0/0.25)] dark:[--mark-bg:color-mix(in_oklab,var(--foreground)_16%,transparent)]"
>
	{#each options as o (o.value)}
		<button
			type="button"
			onclick={() => onpick(o.value)}
			aria-pressed={value === o.value}
			class="cursor-pointer rounded-full px-3 py-1.5 text-xs font-medium transition-colors {value ===
			o.value
				? 'text-foreground'
				: 'text-muted-foreground hover:text-foreground'}"
		>
			{o.label}
		</button>
	{/each}
</div>
