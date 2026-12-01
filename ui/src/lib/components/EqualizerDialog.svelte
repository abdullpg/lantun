<script lang="ts">
	// 10-band graphic equalizer (libmpv's `equalizer` lavfi filter, player/src/lib.rs). A preset
	// sets every band at once and applies immediately; dragging a band clears the preset pick (it's
	// now a custom curve) and applies debounced, the same live-while-dragging shape the volume
	// slider uses (player.svelte.ts's `dragVolume`) — one call per pause in the drag, not per pixel.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowTurnBackwardIcon, SlidersVerticalIcon } from '@hugeicons/core-free-icons';
	import { Slider } from '$lib/components/ui/slider';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import * as api from '$lib/api';
	import { t, type TranslationKey } from '$lib/i18n.svelte';

	const presetKey = (name: string) => `dialogs.equalizer.preset.${name}` as TranslationKey;

	let { open = $bindable(false) }: { open: boolean } = $props();

	const LABEL = 'mb-2 px-1 text-[11px] font-semibold uppercase tracking-[0.08em] text-muted-foreground';
	const FREQ_LABEL = ['31', '62', '125', '250', '500', '1K', '2K', '4K', '8K', '16K'];

	let bands = $state<number[]>(Array(10).fill(0));
	let presets = $state<[string, number[]][]>([]);
	// `null` once a band is dragged off whatever preset was active — a custom curve, not named.
	let activePreset = $state<string | null>(null);
	let loaded = false;

	async function load() {
		if (loaded) return;
		loaded = true;
		const [current, presetList] = await Promise.all([
			api.getEqualizer(),
			api.getEqualizerPresets()
		]);
		bands = current;
		presets = presetList;
		activePreset = matchingPreset();
	}
	$effect(() => {
		if (open) load();
	});

	function matchingPreset(): string | null {
		return presets.find(([, b]) => b.every((g, i) => g === bands[i]))?.[0] ?? null;
	}

	let commitTimer: ReturnType<typeof setTimeout> | undefined;
	// Same per-frame-then-settle shape as the volume slider: live locally on every tick, one IPC
	// call once the drag pauses, so dragging all ten bands in a row doesn't flood `set_equalizer`.
	function liveChange(i: number, v: number) {
		bands[i] = v;
		activePreset = null;
		clearTimeout(commitTimer);
		commitTimer = setTimeout(() => api.setEqualizer(bands), 150);
	}

	function applyPreset(name: string, preset: number[]) {
		clearTimeout(commitTimer);
		bands = [...preset];
		activePreset = name;
		api.setEqualizer(bands);
	}

	function reset() {
		applyPreset('flat', Array(10).fill(0));
	}
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="flex max-h-[85dvh] flex-col gap-0 overflow-hidden p-0 sm:max-w-xl">
		<div class="flex items-start gap-3 px-6 pb-4 pr-14 pt-6">
			<span
				class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary"
			>
				<HugeiconsIcon icon={SlidersVerticalIcon} class="h-5 w-5" />
			</span>
			<div class="min-w-0">
				<Dialog.Title class="font-heading text-base font-semibold">
					{t('dialogs.equalizer.title')}
				</Dialog.Title>
				<Dialog.Description class="text-xs leading-relaxed text-muted-foreground">
					{t('dialogs.equalizer.desc')}
				</Dialog.Description>
			</div>
		</div>

		<div class="min-h-0 flex-1 overflow-y-auto px-6 pb-6">
			<h3 class={LABEL}>{t('dialogs.equalizer.presets')}</h3>
			<div class="mb-6 flex flex-wrap gap-1.5">
				{#each presets as [name, preset] (name)}
					<button
						type="button"
						class="cursor-pointer rounded-full px-3 py-1 text-xs font-medium transition-colors {activePreset ===
						name
							? 'bg-primary text-primary-foreground'
							: 'bg-muted text-muted-foreground hover:bg-muted/70 hover:text-foreground'}"
						onclick={() => applyPreset(name, preset)}
					>
						{t(presetKey(name))}
					</button>
				{/each}
			</div>

			<div class="mb-2 flex items-center justify-between px-1">
				<h3 class="text-[11px] font-semibold uppercase tracking-[0.08em] text-muted-foreground">
					{t('dialogs.equalizer.bands')}
				</h3>
				<Button
					variant="ghost"
					size="icon-xs"
					class="text-muted-foreground"
					disabled={bands.every((g) => g === 0)}
					aria-label={t('common.reset')}
					title={t('common.reset')}
					onclick={reset}
				>
					<HugeiconsIcon icon={ArrowTurnBackwardIcon} size={15} strokeWidth={2} />
				</Button>
			</div>
			<div class="flex items-stretch justify-between gap-1 rounded-xl border bg-muted/30 p-4">
				{#each bands as gain, i (i)}
					<div class="flex flex-1 flex-col items-center gap-2">
						<span class="font-mono text-[11px] tabular-nums text-muted-foreground">
							{gain > 0 ? '+' : ''}{gain}
						</span>
						<Slider
							orientation="vertical"
							type="single"
							value={gain}
							min={-12}
							max={12}
							step={1}
							class="h-32"
							thumbLabel={`${FREQ_LABEL[i]} Hz`}
							onValueChange={(v: number) => liveChange(i, v)}
						/>
						<span class="text-[10px] font-medium text-muted-foreground">{FREQ_LABEL[i]}</span>
					</div>
				{/each}
			</div>
		</div>
	</Dialog.Content>
</Dialog.Root>
