<script module lang="ts">
	/** Bumped on every edit made here, so an Audio page underneath reloads instead of writing its
	 *  stale copy back over it. */
	export const rackEdited = $state({ n: 0 });
</script>

<script lang="ts">
	// The equalizer curve in a small window over its button: the song, the cover and the words stay
	// on screen while a band is dragged. Everything else about the sound stays on the Audio page.
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { PreferenceVerticalIcon } from '@hugeicons/core-free-icons';
	import * as Popover from '$lib/components/ui/popover';
	import { Button } from '$lib/components/ui/button';
	import { Switch } from '$lib/components/ui/switch';
	import EqGraph from '$lib/components/audio/EqGraph.svelte';
	import * as api from '$lib/api';
	import type { Rack } from '$lib/api';
	import { equalizerOf, normalize, type EqParams } from '$lib/audio/rack';
	import { EQ_LIMITS, clampBand, type EqBand } from '$lib/audio/eq-curve';
	import { throttleLatest } from '$lib/audio/audio-eq';
	import { np, toast } from '$lib/player/player.svelte';
	import { link } from '$lib/integrations/link.svelte';
	import { t } from '$lib/i18n.svelte';

	let open = $state(false);
	let rack = $state<Rack | null>(null);
	let band = $state(-1);
	const eq = $derived(rack ? equalizerOf(rack.modules) : undefined);
	const failed = (e: unknown) => toast.error(String(e));

	$effect(() => {
		if (!open) return;
		rack = null;
		band = -1;
		api.getRack().then((r) => (rack = normalize(r)), failed);
	});

	const send = throttleLatest(() => {
		if (rack) api.setRack($state.snapshot(rack) as Rack).catch(failed);
	}, 30);

	// Changing the sound switches a bypassed equalizer on, as the Audio page does.
	function edit(next: Partial<EqParams>, on = true) {
		if (!eq) return;
		Object.assign(eq.params, next);
		eq.on = eq.params.on = on;
		rackEdited.n++;
		send();
	}
	function editBand(i: number, patch: Partial<EqBand>) {
		const old = eq?.params.bands[i];
		if (old) edit({ bands: eq!.params.bands.with(i, clampBand({ ...old, ...patch })) });
	}
	function addBand(f = 1000, g = 0) {
		const bands = eq?.params.bands;
		if (!bands || bands.length >= EQ_LIMITS.maxBands) return;
		edit({ bands: [...bands, clampBand({ f, g })] });
		band = bands.length;
	}
	function removeBand(i: number) {
		if (!eq) return;
		edit({ bands: eq.params.bands.toSpliced(i, 1) });
		band = -1;
	}
</script>

{#if !link.remote}
	<Popover.Root bind:open>
		<Popover.Trigger>
			{#snippet child({ props })}
				<Button {...props} variant="ghost" size="icon" aria-label={t('audio.title')} title={t('audio.title')}>
					<HugeiconsIcon icon={PreferenceVerticalIcon} class="ico-eq size-[1.125rem] {eq?.on ? 'text-primary' : ''}" />
				</Button>
			{/snippet}
		</Popover.Trigger>
		<Popover.Content side="top" align="start" class="w-[30rem] max-w-[calc(100vw-1.5rem)] gap-0 p-0">
			<div class="menu-head flex items-center gap-3 px-4 py-3">
				<span class="mr-auto text-sm font-semibold">{t('audio.title')}</span>
				{#if eq}
					<Switch size="sm" checked={eq.on} onCheckedChange={(v) => edit({}, v)} aria-label={t('audio.modules.equalizer')} />
				{/if}
			</div>
			<div class="flex h-60 flex-col px-3 pb-1">
				{#if eq}
					<EqGraph eq={{ ...eq.params, on: eq.on }} bind:selected={band} onEdit={editBand} onAdd={addBand} onRemove={removeBand} />
				{/if}
			</div>
			<div class="flex justify-end px-3 pb-3 pt-1">
				<Button
					variant="ghost"
					size="sm"
					onclick={() => {
						open = false;
						np.open = false;
						void goto('/audio');
					}}
				>
					{t('audio.all_settings')}
				</Button>
			</div>
		</Popover.Content>
	</Popover.Root>
{/if}
