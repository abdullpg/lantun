<script lang="ts">
	// A plugin's own controls, drawn from the rows it answered with. Its text is only ever text.
	import { Button } from '$lib/components/ui/button';
	import { Slider } from '$lib/components/ui/slider';
	import { Switch } from '$lib/components/ui/switch';
	import Segmented from '$lib/components/shell/Segmented.svelte';
	import { playback } from '$lib/player/player.svelte';
	import { plugins, pluginTrack, sendPlugins } from '$lib/plugins/plugins.svelte';

	let { id }: { id: string } = $props();

	const track = () => (playback.now ? pluginTrack(playback.now) : null);
	const send = (control: string, value: string) => sendPlugins({ type: 'input', id: control, value, track: track() }, id);
	$effect(() => void sendPlugins({ type: 'panel', track: track() }, id));

	function safeSlider(w: { min: number; max: number; step: number; value: number }) {
		const min = Number.isFinite(w.min) ? w.min : 0;
		const max = Number.isFinite(w.max) && w.max > min ? w.max : min + 1;
		const step = Number.isFinite(w.step) && w.step > 0 ? w.step : 1;
		const value = Number.isFinite(w.value) ? Math.min(max, Math.max(min, w.value)) : min;
		return { min, max, step, value };
	}
</script>

<div class="flex flex-col gap-3 border-t border-border/60 px-4 py-3.5">
	{#each plugins.panels[id] ?? [] as w, i (i)}
		{#if w.type === 'heading'}
			<h4 class="text-sm font-medium">{w.text}</h4>
		{:else if w.type === 'text'}
			<p class="text-xs whitespace-pre-line text-muted-foreground">{w.text}</p>
		{:else if w.type === 'divider'}
			<hr class="border-border/60" />
		{:else if w.type === 'button'}
			<div><Button variant="outline" size="sm" onclick={() => send(w.id, '')}>{w.label}</Button></div>
		{:else if w.type === 'toggle'}
			<div class="flex items-center justify-between gap-4">
				<span class="text-sm">{w.label}</span>
				<Switch checked={w.on} onCheckedChange={(on) => send(w.id, String(on))} aria-label={w.label} />
			</div>
		{:else if w.type === 'slider'}
			{const s = $derived(safeSlider(w))}
			<div class="flex items-center gap-4">
				<span class="w-32 shrink-0 text-sm">{w.label}</span>
				<Slider type="single" value={s.value} min={s.min} max={s.max} step={s.step} onValueCommit={(v: number) => send(w.id, String(v))} thumbLabel={w.label} />
				<span class="w-10 text-right text-xs text-muted-foreground tabular-nums">{s.value}</span>
			</div>
		{:else if w.type === 'choice'}
			<div class="flex flex-wrap items-center justify-between gap-2">
				<span class="text-sm">{w.label}</span>
				<Segmented value={w.value} options={w.options} label={w.label} onpick={(v) => send(w.id, v)} />
			</div>
		{/if}
	{/each}
</div>
