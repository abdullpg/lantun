<script lang="ts" generics="V extends string">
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

<div role="group" aria-label={label} class="inline-flex max-w-full flex-wrap rounded-lg bg-muted p-0.5">
	{#each options as o (o.value)}
		<button
			type="button"
			onclick={() => onpick(o.value)}
			aria-pressed={value === o.value}
			class="cursor-pointer rounded-md px-3 py-1.5 text-xs font-medium transition-colors {value ===
			o.value
				? 'bg-background text-foreground shadow-sm'
				: 'text-muted-foreground hover:text-foreground'}"
		>
			{o.label}
		</button>
	{/each}
</div>
