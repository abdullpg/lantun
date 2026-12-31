<script lang="ts">
	// The multiband compressor: its bands along the top, each as wide as its share of the spectrum,
	// and the dials of the one picked. Bands are added by cutting one in two.
	import { tick } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Add01Icon, Delete02Icon } from '@hugeicons/core-free-icons';
	import Knob from './Knob.svelte';
	import ModuleGraph from './ModuleGraph.svelte';
	import type { RackModule } from '$lib/api';
	import { COMP_BANDS, COMP_PARAMS, canSplitBand, joinBand, splitBand, type CompBand, type Param } from '$lib/audio/rack';
	import { bandColor, fmtFreq } from '$lib/audio/eq-curve';
	import { t, type TranslationKey } from '$lib/i18n.svelte';

	let {
		module,
		graphs,
		onChange
	}: { module: RackModule & { kind: 'multiband' }; graphs: boolean; onChange: (bands: CompBand[]) => void } = $props();

	const bands = $derived(module.params.bands);
	let picked = $state(0);
	let tabs = $state<(HTMLButtonElement | undefined)[]>([]);
	const at = $derived(Math.max(0, Math.min(picked, bands.length - 1)));
	const band = $derived(bands[at] as CompBand | undefined);
	const panelId = $derived(`mb-panel-${module.id}`);
	const tabId = (i: number) => `mb-tab-${module.id}-${i}`;
	const from = (i: number) => (i ? bands[i - 1].upto : 20);
	const range = (i: number) => `${fmtFreq(from(i))} – ${fmtFreq(bands[i].upto)}`;
	const silent = (b: CompBand) => (bands.some((x) => x.solo) ? !b.solo : !!b.mute);
	const share = (i: number) => Math.max(0.05, Math.log(Math.max(1.01, bands[i].upto / Math.max(1, from(i)))));

	const edit = (patch: Partial<CompBand>) => {
		if (!band) return;
		onChange(bands.with(at, { ...band, ...patch }));
	};
	const upto: Param = $derived.by(() => {
		const lo = Math.ceil(from(at) * 1.1);
		const hi = at + 2 < bands.length ? Math.floor(bands[at + 1].upto / 1.1) : 18000;
		const min = Math.min(lo, hi);
		const max = Math.max(lo, hi);
		return { key: 'upto', label: 'upto', unit: 'Hz', min, max, step: 1, def: Math.min(max, Math.max(min, band?.upto ?? max)), log: true };
	});

	async function onTabKey(e: KeyboardEvent, i: number) {
		if (!bands.length) return;
		let next: number | null = null;
		if (e.key === 'ArrowRight') next = (i + 1) % bands.length;
		else if (e.key === 'ArrowLeft') next = (i - 1 + bands.length) % bands.length;
		else if (e.key === 'Home') next = 0;
		else if (e.key === 'End') next = bands.length - 1;
		if (next === null) return;
		e.preventDefault();
		picked = next;
		await tick();
		tabs[next]?.focus();
	}

	const chip = (on: boolean) =>
		`h-8 cursor-pointer rounded-lg border px-3 text-xs font-medium transition-colors focus-visible:ring-2 focus-visible:ring-ring ${on ? 'border-primary bg-primary text-primary-foreground' : 'text-muted-foreground hover:bg-foreground/10 hover:text-foreground'}`;
</script>

<div class="flex gap-1" role="tablist" aria-label={t('audio.params.bands')}>
	{#each bands as b, i (i)}
		<button
			bind:this={tabs[i]}
			type="button"
			id={tabId(i)}
			role="tab"
			aria-selected={at === i}
			aria-controls={panelId}
			tabindex={at === i ? 0 : -1}
			class="flex min-w-[4.5rem] cursor-pointer flex-col items-start gap-0.5 rounded-xl border px-2 py-1.5 text-left focus-visible:ring-2 focus-visible:ring-ring {at === i
				? 'border-primary bg-primary/10'
				: 'bg-card hover:bg-foreground/5'} {silent(b) ? 'opacity-45' : ''}"
			style="flex:{share(i)} 1 0;--primary:{bandColor(i)}"
			onclick={() => (picked = i)}
			onkeydown={(e) => onTabKey(e, i)}
		>
			<span class="text-xs font-semibold" style="color:var(--primary)">
				{t('audio.band_n', { n: i + 1 })}
				{b.solo ? 'S' : ''}{b.mute ? 'M' : ''}{b.bypass ? 'B' : ''}
			</span>
			<span class="w-full truncate text-[10px] tabular-nums text-muted-foreground" title={range(i)}>{range(i)}</span>
		</button>
	{/each}
	<button
		type="button"
		class="flex w-10 shrink-0 cursor-pointer items-center justify-center rounded-xl border bg-card text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-default disabled:opacity-40"
		aria-label={t('audio.split_band')}
		title={t('audio.split_band')}
		disabled={!canSplitBand(bands, at)}
		onclick={() => onChange(splitBand(bands, at))}
	>
		<HugeiconsIcon icon={Add01Icon} class="h-4 w-4" />
	</button>
</div>

{#if band}
	<div
		id={panelId}
		role="tabpanel"
		aria-labelledby={tabId(at)}
		class="flex flex-col gap-3 rounded-xl border bg-card p-3"
		style="--primary:{bandColor(at)}"
	>
		<div class="flex flex-wrap items-center gap-1">
			<h3 class="mr-2 text-sm font-semibold" style="color:var(--primary)">{t('audio.band_n', { n: at + 1 })}</h3>
			<span class="mr-auto text-xs tabular-nums text-muted-foreground">{range(at)}</span>
			<button type="button" class={chip(!!band.mute)} aria-pressed={!!band.mute} onclick={() => edit({ mute: band.mute ? 0 : 1 })}>{t('audio.params.mute')}</button>
			<button type="button" class={chip(!!band.solo)} aria-pressed={!!band.solo} onclick={() => edit({ solo: band.solo ? 0 : 1 })}>{t('audio.params.solo')}</button>
			<button type="button" class={chip(!!band.bypass)} aria-pressed={!!band.bypass} onclick={() => edit({ bypass: band.bypass ? 0 : 1 })}>{t('audio.bypass')}</button>
			<button type="button" class={chip(!!band.upward)} aria-pressed={!!band.upward} title={t('audio.upward_hint')} onclick={() => edit({ upward: band.upward ? 0 : 1 })}>
				{t('audio.upward')}
			</button>
			<button
				type="button"
				class="flex size-8 cursor-pointer items-center justify-center rounded-lg border text-muted-foreground hover:text-destructive focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-default disabled:opacity-40"
				aria-label={t('audio.remove_band', { n: at + 1 })}
				title={t('audio.remove_band', { n: at + 1 })}
				disabled={bands.length <= COMP_BANDS.min}
				onclick={() => onChange(joinBand(bands, at))}
			>
				<HugeiconsIcon icon={Delete02Icon} class="h-4 w-4" />
			</button>
		</div>
		{#if graphs}
			<ModuleGraph {module} comp={band} />
		{/if}
		<div class="flex flex-wrap items-start justify-center gap-2">
			{#if at < bands.length - 1}
				<Knob p={upto} label={t('audio.params.upto')} value={band.upto} onChange={(v) => edit({ upto: v })} />
			{/if}
			{#each COMP_PARAMS as p (`${at}.${p.key}`)}
				<Knob {p} label={t(`audio.params.${p.label}` as TranslationKey)} value={band[p.key]} onChange={(v) => edit({ [p.key]: v })} />
			{/each}
		</div>
	</div>
{/if}