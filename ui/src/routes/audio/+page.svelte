<script lang="ts">
	import { staggerOnce } from '$lib/scrollreveal';
	// The effects rack (rack.ts, player/src/rack.rs). This page owns the state; every change goes to
	// the player at once (throttled), and Rust saves it when the changes stop.
	import { onMount, tick } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Switch } from '$lib/components/ui/switch';
	import {
		ArrowReloadHorizontalIcon,
		CalculateIcon,
		Delete02Icon,
		FileExportIcon,
		FileImportIcon,
		SolidLine01Icon,
		SortByUp01Icon
	} from '@hugeicons/core-free-icons';
	import EqGraph from '$lib/components/audio/EqGraph.svelte';
	import HeadphoneDialog from '$lib/components/audio/HeadphoneDialog.svelte';
	import EqBands from '$lib/components/audio/EqBands.svelte';
	import Meters from '$lib/components/audio/Meters.svelte';
	import ModuleList from '$lib/components/audio/ModuleList.svelte';
	import ParamField from '$lib/components/audio/ParamField.svelte';
	import Visualizer from '$lib/components/audio/Visualizer.svelte';
	import ErrorState from '$lib/components/ErrorState.svelte';
	import * as AlertDialog from '$lib/components/ui/alert-dialog';
	import * as Dialog from '$lib/components/ui/dialog';
	import * as Popover from '$lib/components/ui/popover';
	import * as Select from '$lib/components/ui/select';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import * as api from '$lib/api';
	import type { EqPreset, Rack, RackModule } from '$lib/api';
	import { EQ_LIMITS, clampBand, type EqBand } from '$lib/eq-curve';
	import { throttleLatest } from '$lib/audio-eq';
	import {
		BALANCE,
		MIN_BANDS,
		PARAMS,
		applyPreset,
		calcFreqs,
		flatEq,
		flatten,
		isGraphic,
		matchesPreset,
		move,
		newModule,
		normalize,
		presetId,
		with31,
		setBandCount,
		setEqMode,
		sortBands,
		type EqModule,
		type EqParams,
		type Kind,
		type Param
	} from '$lib/rack';
	import { slideMark } from '$lib/slidemark';
	import { np, toast } from '$lib/player.svelte';
	import { view } from '$lib/video.svelte';
	import { t, type TranslationKey } from '$lib/i18n.svelte';

	let rack = $state<Rack | null>(null);
	let presets = $state.raw<EqPreset[]>([]);
	let picked = $state<Kind>('equalizer');
	let band = $state(-1);
	let eqView = $state<'sliders' | 'curve'>('sliders');
	let error = $state<string | null>(null);

	// The analyzer and the meters run only while the page can be seen.
	let documentVisible = $state(document.visibilityState === 'visible');
	const active = $derived(documentVisible && view.visible && !np.open);

	async function load() {
		error = null;
		try {
			const [state, list] = await Promise.all([api.getRack(), api.listEqPresets()]);
			presets = with31(list);
			rack = normalize(state);
		} catch (e) {
			error = String(e);
		}
	}
	onMount(() => void load());

	const failed = (e: unknown) => toast.error(String(e));
	const apply = () => api.setRack($state.snapshot(rack) as Rack);
	const send = throttleLatest(() => {
		if (rack) apply().catch(failed);
	}, 30);

	const module = $derived<RackModule | undefined>(rack?.modules.find((m) => m.kind === picked) ?? rack?.modules[0]);
	const eqModule = $derived(rack?.modules.find((m): m is EqModule => m.kind === 'equalizer'));

	// Changing the sound switches a bypassed module on: otherwise it would seem dead under the first
	// drag.
	function power(m: RackModule, on: boolean) {
		m.on = on;
		if (m.kind === 'equalizer') m.params.on = on;
	}
	function editEq(next: (eq: EqParams) => Partial<EqParams>) {
		const m = eqModule;
		if (!m) return;
		Object.assign(m.params, next($state.snapshot(m.params) as EqParams));
		power(m, true);
		send();
	}
	function editParam(key: string, v: number) {
		const m = module;
		if (!m) return;
		const params = m.params as unknown as Record<string, number>;
		if (params[key] === v) return;
		params[key] = v;
		power(m, true);
		send();
	}

	function editBand(i: number, patch: Partial<EqBand>) {
		const old = eqModule?.params.bands[i];
		if (!old) return;
		const next = clampBand({ ...old, ...patch });
		if ((Object.keys(next) as (keyof EqBand)[]).every((k) => next[k] === old[k])) return;
		editEq((eq) => ({ bands: eq.bands.with(i, next) }));
	}
	async function addBand(f = 1000, g = 0) {
		const bands = eqModule?.params.bands;
		if (!bands || bands.length >= EQ_LIMITS.maxBands) return;
		editEq((eq) => ({ bands: [...eq.bands, clampBand({ f, g })] }));
		band = bands.length;
		await tick();
		document.querySelector<HTMLElement>(`[data-node="${band}"]`)?.focus({ preventScroll: true });
	}
	function removeBand(i: number) {
		editEq((eq) => ({ bands: eq.bands.toSpliced(i, 1) }));
		band = Math.min(i, (eqModule?.params.bands.length ?? 0) - 1);
	}
	// A whole new set of bands: no band stays picked.
	function rebuild(next: (eq: EqParams) => Partial<EqParams>) {
		band = -1;
		editEq(next);
	}

	// ---- modules ----
	function toggle(kind: Kind) {
		const m = rack?.modules.find((x) => x.kind === kind);
		if (!m) return;
		power(m, !m.on);
		send();
	}
	function reorder(from: number, to: number) {
		if (!rack) return;
		rack.modules = move(rack.modules, from, to);
		send();
	}
	function removeModule(kind: Kind) {
		if (!rack) return;
		rack.modules = rack.modules.filter((m) => m.kind !== kind);
		send();
	}
	function addModule(kind: Kind) {
		if (!rack || rack.modules.some((m) => m.kind === kind)) return;
		rack.modules.push(newModule(kind));
		picked = kind;
		send();
	}
	function reset() {
		const m = module;
		if (!m) return;
		band = -1;
		m.params = newModule(m.kind).params;
		if (m.kind === 'equalizer') m.params.on = m.on;
		send();
	}

	// ---- presets ----
	// The preset showing is the one that matches (the one last picked or saved, if several do);
	// anything edited is "Custom".
	let lastPicked = $state('');
	const current = $derived.by(() => {
		const r = rack;
		if (!r) return undefined;
		const all = presets.filter((p) => matchesPreset(r, p));
		return all.find((p) => presetId(p) === lastPicked) ?? all[0];
	});
	const presetLabel = (p: EqPreset) => (p.builtin ? t(`audio.preset.${p.name.replace(/_31$/, '')}` as TranslationKey) : p.name);
	const groups = $derived(
		[
			{ label: t('audio.group_bands', { n: 10 }), items: presets.filter((p) => p.builtin && p.mode !== 'graphic31') },
			{ label: t('audio.group_bands', { n: 31 }), items: presets.filter((p) => p.builtin && p.mode === 'graphic31') },
			{ label: t('audio.group_user'), items: presets.filter((p) => !p.builtin) }
		].filter((g) => g.items.length)
	);

	async function reloadPresets() {
		presets = with31(await api.listEqPresets());
	}

	function pick(id: string) {
		const p = presets.find((x) => presetId(x) === id);
		if (!p || !rack) return;
		lastPicked = id;
		band = -1;
		rack = applyPreset(rack, p);
		send();
	}

	let saveOpen = $state(false);
	// The preset the confirmation is about: held while the dialog closes, so its title stays put.
	let deleteName = $state('');
	let deleteOpen = $state(false);
	let name = $state('');
	function openSave() {
		// Offer the user's own preset being worked on, so saving over it is one Enter.
		name = presets.find((p) => !p.builtin && presetId(p) === lastPicked)?.name ?? '';
		saveOpen = true;
	}
	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!rack || !name.trim()) return;
		try {
			// The player's rack is what gets saved: make sure it has the last change.
			await apply();
			const eq = eqModule ? ($state.snapshot(eqModule.params) as EqParams) : { ...flatEq(), on: false };
			await api.saveEqPreset(name.trim(), eq);
			lastPicked = `u:${name.trim()}`;
			await reloadPresets();
			saveOpen = false;
		} catch (err) {
			failed(err);
		}
	}
	async function remove() {
		deleteOpen = false;
		try {
			await api.deleteEqPreset(deleteName);
			await reloadPresets();
		} catch (e) {
			failed(e);
		}
	}

	async function importPresets() {
		try {
			const n = await api.importEqPresets(t('audio.presets_filter'));
			if (n === null) return;
			await reloadPresets();
			toast.success(t('audio.presets_imported', { n }));
		} catch (e) {
			failed(e);
		}
	}
	async function exportPresets() {
		try {
			if (await api.exportEqPresets(t('audio.presets_filter'))) toast.success(t('audio.presets_exported'));
		} catch (e) {
			failed(e);
		}
	}

	// ---- headphone profiles ----
	let headphoneOpen = $state(false);
	async function applyHeadphone(path: string) {
		// A drag still in the throttle goes first, so it cannot land on top of the profile.
		await apply();
		rack = normalize(await api.autoeqApply(path));
		band = -1;
		picked = 'equalizer';
	}
	function saveHeadphone(profile: string) {
		headphoneOpen = false;
		name = profile.slice(0, 64);
		saveOpen = true;
	}

	// ---- Equalizer APO files ----
	async function importApo() {
		try {
			await apply();
			const next = await api.importEqApo(t('audio.apo_filter'));
			if (!next) return;
			band = -1;
			rack = normalize(next);
			picked = 'equalizer';
		} catch (e) {
			failed(e);
		}
	}
	let exportOpen = $state(false);
	async function exportApo(graphic: boolean) {
		exportOpen = false;
		try {
			await apply();
			if (await api.exportEqApo(graphic, graphic ? 'GraphicEQ.txt' : 'ParametricEQ.txt', t('audio.apo_filter'))) toast.success(t('audio.exported'));
		} catch (e) {
			failed(e);
		}
	}

	// The row of actions stays one line in a narrow window.
	const SMALL = 'gap-1 px-1 text-xs @3xl:gap-1.5 @3xl:px-3 @3xl:text-sm';
	const GAIN: Param = { key: 'gain', label: 'gain', unit: 'dB', min: -48, max: 48, step: 0.1, def: 0 };
	const COUNT: Param = { key: 'bands', label: 'bands', unit: '', min: MIN_BANDS, max: EQ_LIMITS.maxBands, step: 1, def: 10 };
	const seg = (on: boolean) =>
		`cursor-pointer rounded-full px-3 py-1 text-xs font-medium transition-colors ${on ? 'text-foreground' : 'text-muted-foreground hover:text-foreground'}`;
</script>

<svelte:document onvisibilitychange={() => (documentVisible = document.visibilityState === 'visible')} />

{#snippet gain(key: 'preamp' | 'out')}
	<ParamField
		p={GAIN}
		label={t(key === 'preamp' ? 'audio.input_gain' : 'audio.output_gain')}
		value={eqModule?.params[key] ?? 0}
		disabled={!eqModule}
		onChange={(v) => editEq(() => ({ [key]: v }))}
	/>
{/snippet}

{#snippet action(label: TranslationKey, icon: typeof Delete02Icon, run: () => void)}
	<Button variant="ghost" size="sm" class={SMALL} onclick={run}>
		<HugeiconsIcon {icon} class="h-4 w-4" />
		{t(label)}
	</Button>
{/snippet}

{#if error}
	<div class="px-6 pt-10"><ErrorState message={error} onRetry={load} /></div>
{:else if !rack}
	<div class="p-4"><Skeleton class="h-96 w-full rounded-2xl" /></div>
{:else}
	<div class="flex min-h-full flex-col">
		<Visualizer {active} />

		<div class="flex min-h-0 flex-1">
			<aside class="flex w-60 shrink-0 flex-col gap-4 overflow-y-auto border-r p-3">
				<h1 class="px-1 font-heading text-lg font-bold tracking-tight">{t('audio.title')}</h1>
				<div class="flex flex-col gap-2" data-keeps-focus>
					<Select.Root type="single" value={current ? presetId(current) : ''} onValueChange={pick}>
						<Select.Trigger class="w-full" aria-label={t('audio.preset_label')}>
							<span class="truncate">{current ? presetLabel(current) : t('audio.custom')}</span>
						</Select.Trigger>
						<Select.Content>
							{#each groups as g (g.label)}
								<Select.Group>
									<Select.GroupHeading>{g.label}</Select.GroupHeading>
									{#each g.items as p (p.name)}
										<Select.Item value={presetId(p)} label={presetLabel(p)} />
									{/each}
								</Select.Group>
							{/each}
						</Select.Content>
					</Select.Root>
					<div class="flex gap-2">
						<Button variant="outline" size="sm" class="flex-1" onclick={openSave}>{t('audio.save_as')}</Button>
						<Button
							variant="ghost"
							size="icon-sm"
							class="text-muted-foreground"
							disabled={!current || current.builtin}
							onclick={() => {
								deleteName = current!.name;
								deleteOpen = true;
							}}
							aria-label={t('audio.delete_preset')}
							title={t('audio.delete_preset')}
						>
							<HugeiconsIcon icon={Delete02Icon} class="h-4 w-4" />
						</Button>
					</div>
					<div class="flex justify-between">
						{@render action('audio.import_presets', FileImportIcon, importPresets)}
						{@render action('audio.export_presets', FileExportIcon, exportPresets)}
					</div>
					<Button variant="outline" size="sm" onclick={() => (headphoneOpen = true)}>{t('audio.autoeq.button')}</Button>
				</div>
				<div class="flex items-center justify-between gap-3 border-t pt-3">
					<div class="min-w-0">
						<p class="text-sm font-medium">{t('audio.loud')}</p>
						<p class="text-xs text-muted-foreground">{t('audio.loud_hint')}</p>
					</div>
					<Switch
						checked={rack.loud ?? false}
						aria-label={t('audio.loud')}
						onCheckedChange={(on) => {
							if (!rack) return;
							rack.loud = on;
							apply();
						}}
					/>
				</div>
				<div class="border-t pt-3">
					<ModuleList
						modules={rack.modules}
						selected={module?.kind ?? null}
						onSelect={(kind) => (picked = kind)}
						onToggle={toggle}
						onMove={reorder}
						onRemove={removeModule}
						onAdd={addModule}
					/>
				</div>
			</aside>

			<section class="@container flex min-w-0 flex-1 flex-col">
				<div class="shrink-0 border-b px-4 py-3" data-keeps-focus>
					<Meters {active} {gain} />
				</div>

				{#if !module}
					<p class="m-auto p-6 text-sm text-muted-foreground">{t('audio.no_modules')}</p>
				{:else}
					<div class="flex shrink-0 flex-wrap items-end gap-x-3 gap-y-2 px-4 pt-3" data-keeps-focus>
						<h2 class="mr-auto flex h-8 items-center gap-2 font-heading text-base font-semibold">
							{t(`audio.modules.${module.kind}`)}
							{#if !module.on}
								<span class="rounded-full border px-2 text-[11px] font-medium text-muted-foreground">{t('audio.bypassed')}</span>
							{/if}
						</h2>
						{#if module.kind === 'equalizer'}
							{@const graphic = isGraphic(module.params.mode)}
							<div class="flex flex-col gap-1">
								<span class="text-xs font-medium text-muted-foreground">{t('audio.mode_label')}</span>
								<div use:slideMark class="flex h-8 items-center rounded-full bg-foreground/[0.07] p-1 [--mark-shadow:var(--shadow-sm)]" role="group" aria-label={t('audio.mode_label')}>
									{#each [false, true] as g (g)}
										<button type="button" class={seg(graphic === g)} aria-pressed={graphic === g} onclick={() => rebuild((eq) => setEqMode(eq, g))}>
											{t(g ? 'audio.graphic' : 'audio.parametric')}
										</button>
									{/each}
								</div>
							</div>
							<ParamField
								class="w-16"
								p={COUNT}
								label={t('audio.bands')}
								value={module.params.bands.length}
								onChange={(n) => rebuild((eq) => setBandCount(eq, n))}
							/>
							<ParamField
								class="w-20"
								p={BALANCE}
								label={t('audio.params.balance')}
								value={module.params.balance ?? 0}
								onChange={(balance) => editEq(() => ({ balance }))}
							/>
							<div class="flex flex-col gap-1">
								<span class="text-xs font-medium text-muted-foreground">{t('audio.view')}</span>
								<div use:slideMark class="flex h-8 items-center rounded-full bg-foreground/[0.07] p-1 [--mark-shadow:var(--shadow-sm)]" role="group" aria-label={t('audio.view')}>
									{#each ['sliders', 'curve'] as const as v (v)}
										<button type="button" class={seg(eqView === v)} aria-pressed={eqView === v} onclick={() => (eqView = v)}>
											{t(`audio.views.${v}`)}
										</button>
									{/each}
								</div>
							</div>
						{/if}
					</div>

					{#key `${module.kind}:${eqView}`}
				<div class="tab-in flex min-h-60 flex-1 flex-col px-4 py-3">
						{#if module.kind === 'equalizer'}
							{@const eq = { ...module.params, on: module.on }}
							{#if eqView === 'sliders'}
								<EqBands {eq} bind:selected={band} onEdit={editBand} onAdd={() => addBand()} onRemove={removeBand} />
							{:else}
								<EqGraph {eq} bind:selected={band} onEdit={editBand} onAdd={addBand} onRemove={removeBand} />
							{/if}
						{:else}
							{@const params = module.params as unknown as Record<string, number>}
							<div class="flex-1 rounded-xl border bg-card" data-keeps-focus>
								<div use:staggerOnce class="mx-auto flex max-w-3xl flex-col gap-5 p-6">
									{#each PARAMS[module.kind] as p (`${module.kind}.${p.key}`)}
										<ParamField slider {p} label={t(`audio.params.${p.label}` as TranslationKey)} value={params[p.key]} onChange={(v) => editParam(p.key, v)} />
									{/each}
								</div>
							</div>
						{/if}
					</div>
				{/key}

					<div class="flex shrink-0 flex-wrap items-center justify-end border-t px-2 py-2 @3xl:gap-1 @3xl:px-3" data-keeps-focus>
						{#if module.kind === 'equalizer'}
							{@render action('audio.flatten', SolidLine01Icon, () => editEq((eq) => ({ bands: flatten(eq.bands) })))}
							{@render action('audio.calc_freqs', CalculateIcon, () => rebuild((eq) => ({ bands: calcFreqs(eq.bands) })))}
							{@render action('audio.sort_bands', SortByUp01Icon, () => rebuild((eq) => ({ bands: sortBands(eq.bands) })))}
							{@render action('audio.import_apo', FileImportIcon, importApo)}
							<Popover.Root bind:open={exportOpen}>
								<Popover.Trigger>
									{#snippet child({ props })}
										<Button {...props} variant="ghost" size="sm" class={SMALL}>
											<HugeiconsIcon icon={FileExportIcon} class="h-4 w-4" />
											{t('audio.export_apo')}
										</Button>
									{/snippet}
								</Popover.Trigger>
								<Popover.Content class="w-52 gap-0.5 p-1.5" side="top" data-keeps-focus>
									{#each [false, true] as graphic (graphic)}
										<button
											type="button"
											class="cursor-pointer rounded-lg px-2 py-1.5 text-left text-sm hover:bg-foreground/10 focus-visible:ring-2 focus-visible:ring-ring"
											onclick={() => exportApo(graphic)}
										>
											{t(graphic ? 'audio.export_graphic' : 'audio.export_parametric')}
										</button>
									{/each}
								</Popover.Content>
							</Popover.Root>
						{/if}
						{@render action('audio.reset', ArrowReloadHorizontalIcon, reset)}
					</div>
				{/if}
			</section>
		</div>
	</div>
{/if}

<HeadphoneDialog bind:open={headphoneOpen} onApply={applyHeadphone} onSave={saveHeadphone} />

<Dialog.Root bind:open={saveOpen}>
	<Dialog.Content class="sm:max-w-sm">
		<Dialog.Title class="font-heading text-base font-semibold">{t('audio.save_as')}</Dialog.Title>
		<form class="flex flex-col gap-3" onsubmit={save}>
			<Input bind:value={name} maxlength={64} placeholder={t('audio.preset_name')} aria-label={t('audio.preset_name')} />
			<Button type="submit" class="self-end" disabled={!name.trim()}>{t('common.save')}</Button>
		</form>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root bind:open={deleteOpen}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>{t('audio.delete_title', { name: deleteName })}</AlertDialog.Title>
			<AlertDialog.Description>{t('audio.delete_desc')}</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action onclick={remove}>{t('common.delete')}</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
