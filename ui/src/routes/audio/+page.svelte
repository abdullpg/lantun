<script lang="ts">
	import { fromAction } from 'svelte/attachments';
	import { staggerOnce } from '$lib/motion/scrollreveal';
	// The effects rack (rack.ts, player/src/rack.rs). A kind may be in it more than once, so modules
	// are told apart by id. This page owns the state; every change goes to
	// the player at once (throttled), and Rust saves it when the changes stop.
	import { onMount, tick } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Switch } from '$lib/components/ui/switch';
	import {
		ArrowReloadHorizontalIcon,
		CalculateIcon,
		Delete02Icon,
		Copy01Icon,
		PencilEdit02Icon,
		FileExportIcon,
		FileImportIcon,
		MoreVerticalIcon,
		HeadphonesIcon,
		SolidLine01Icon,
		ViewIcon,
		SortByUp01Icon,
		SlidersHorizontalIcon,
		Speaker01Icon,
		Home01Icon,
		Activity01Icon
	} from '@hugeicons/core-free-icons';
	import EqGraph from '$lib/components/audio/EqGraph.svelte';
	import { rackEdited } from '$lib/components/player/EqPopover.svelte';
	import { untrack } from 'svelte';
	import HeadphoneDialog from '$lib/components/audio/HeadphoneDialog.svelte';
	import EqBands from '$lib/components/audio/EqBands.svelte';
	import Meters from '$lib/components/audio/Meters.svelte';
	import ModuleGraph from '$lib/components/audio/ModuleGraph.svelte';
	import ModuleList from '$lib/components/audio/ModuleList.svelte';
	import Knob from '$lib/components/audio/Knob.svelte';
	import Multiband from '$lib/components/audio/Multiband.svelte';
	import ParamField from '$lib/components/audio/ParamField.svelte';
	import Visualizer from '$lib/components/audio/Visualizer.svelte';
	import ErrorState from '$lib/components/shell/ErrorState.svelte';
	import * as AlertDialog from '$lib/components/ui/alert-dialog';
	import * as Dialog from '$lib/components/ui/dialog';
	import * as Popover from '$lib/components/ui/popover';
	import * as Select from '$lib/components/ui/select';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import * as api from '$lib/api';
	import type { EqPreset, Rack, RackModule } from '$lib/api';
	import { EQ_LIMITS, clampBand, type EqBand } from '$lib/audio/eq-curve';
	import { throttleLatest } from '$lib/audio/audio-eq';
	import {
		BALANCE,
		MIN_BANDS,
		PARAMS,
		REBUILDS,
		ROOM_PRESETS,
		sections,
		BANDS,
		type BandName,
		applyPreset,
		calcFreqs,
		equalizerOf,
		isHeadphone,
		newHeadphone,
		flatten,
		isGraphic,
		matchesPreset,
		move,
		newModule,
		nextId,
		normalize,
		numberOf,
		presetId,
		with31,
		setBandCount,
		setEqMode,
		sortBands,
		type CompBand,
		type EqParams,
		type Kind,
		type Param
	} from '$lib/audio/rack';
	import { slideMark } from '$lib/motion/slidemark';
	import { np, toast } from '$lib/player/player.svelte';
	import { view } from '$lib/system/video.svelte';
	import { anim, RATES, setAnimRate } from '$lib/audio/spectrum.svelte';
	import { t, type TranslationKey } from '$lib/i18n.svelte';

	let rack = $state<Rack | null>(null);
	let presets = $state.raw<EqPreset[]>([]);
	// The id of the module on screen.
	let picked = $state('equalizer');
	let band = $state(-1);
	type EqView = 'simple' | 'sliders' | 'curve';
	const EQ_VIEW = 'limusic:eq-view';
	const EQ_VIEWS: EqView[] = ['simple', 'sliders', 'curve'];
	const storedView = () => {
		try {
			return EQ_VIEWS.find((v) => v === localStorage.getItem(EQ_VIEW));
		} catch {
			return undefined;
		}
	};
	let eqView = $state<EqView>(storedView() ?? 'simple');
	function showEq(v: EqView) {
		eqView = v;
		try {
			localStorage.setItem(EQ_VIEW, v);
		} catch {
			// A locked store only loses the choice for the next launch.
		}
	}
	let error = $state<string | null>(null);

	// What the page shows, the user's to choose.
	const VIEW = 'limusic:audio-view';
	const saved = (() => {
		try {
			return JSON.parse(localStorage.getItem(VIEW) ?? '{}') ?? {};
		} catch {
			return {};
		}
	})();
	let panels = $state({
		spectrum: saved.spectrum !== false,
		meters: saved.meters !== false,
		levels: saved.levels !== false,
		graphs: saved.graphs !== false
	});
	function show(key: keyof typeof panels, on: boolean) {
		panels[key] = on;
		try {
			localStorage.setItem(VIEW, JSON.stringify(panels));
		} catch {
			// A locked store only loses the choice for the next launch.
		}
	}

	// The analyzer and the meters run only while the page can be seen.
	let documentVisible = $state(typeof document === 'undefined' || document.visibilityState === 'visible');
	const active = $derived(documentVisible && view.visible && !np.open);

	let loadSeq = 0;
	async function load() {
		const seq = ++loadSeq;
		cancelPending();
		error = null;
		try {
			const [state, list] = await Promise.all([api.getRack(), api.listEqPresets()]);
			if (seq !== loadSeq) return;
			presets = with31(list);
			rack = normalize(state);
		} catch (e) {
			if (seq === loadSeq) error = String(e);
		}
	}
	onMount(() => {
		void load();
		return () => {
			loadSeq++;
			cancelPending();
		};
	});
	$effect(() => {
		if (rackEdited.n) untrack(() => void load());
	});

	const failed = (e: unknown) => toast.error(String(e));
	const apply = () => api.setRack($state.snapshot(rack) as Rack);
	const push = () => {
		if (rack) apply().catch(failed);
	};
	const send = throttleLatest(push, 30);
	// For the effects that rebuild the player's graph on every change: a drag must not stutter.
	const sendSlow = throttleLatest(push, 300);
	const cancelPending = () => {
		send.cancel();
		sendSlow.cancel();
	};

	const module = $derived<RackModule | undefined>(rack?.modules.find((m) => m.id === picked) ?? rack?.modules[0]);
	// The equalizer the bands, gains, presets and files are about: the one on screen, else the first.
	const eqModule = $derived(rack ? equalizerOf(rack.modules, module?.id) : undefined);
	const title = (m: RackModule) =>
		isHeadphone(m) ? t('audio.modules.headphone') : `${t(`audio.modules.${m.kind}`)}${numberOf(m) > 1 ? ` ${numberOf(m)}` : ''}`;

	// Simple is presets and tone dials; a headphone correction has neither.
	const eqShown = $derived(eqView === 'simple' && module && isHeadphone(module) ? 'sliders' : eqView);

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
		(REBUILDS.includes(m.kind) ? sendSlow : send)();
	}

	function editComp(bands: CompBand[]) {
		const m = module;
		if (m?.kind !== 'multiband') return;
		m.params.bands = bands;
		power(m, true);
		sendSlow();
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
	function select(id: string) {
		picked = id;
		band = -1;
	}
	function toggle(id: string) {
		const m = rack?.modules.find((x) => x.id === id);
		if (!m) return;
		power(m, !m.on);
		send();
	}
	function reorder(from: number, to: number) {
		if (!rack) return;
		rack.modules = move(rack.modules, from, to);
		send();
	}
	// Held: the player gets the chain with everything off. The page's own state is untouched, so
	// letting go sends it back exactly as it was.
	let comparing = $state(false);
	function compare(on: boolean) {
		if (!rack || comparing === on) return;
		comparing = on;
		cancelPending();
		if (!on) return void apply().catch(failed);
		const dry = $state.snapshot(rack) as Rack;
		dry.loud = false;
		for (const m of dry.modules) {
			m.on = false;
			if (m.kind === 'equalizer') m.params.on = false;
		}
		api.setRack(dry).catch(failed);
	}
	// A way back from the two things here that throw settings away.
	function undoable(message: TranslationKey) {
		if (!rack) return;
		const before = $state.snapshot(rack.modules) as RackModule[];
		toast.info(t(message), {
			label: t('audio.undo'),
			run: () => {
				if (!rack) return;
				rack.modules = before;
				send();
			}
		});
	}
	function removeModule(id: string) {
		if (!rack) return;
		undoable('audio.removed');
		rack.modules = rack.modules.filter((m) => m.id !== id);
		band = -1;
		send();
	}
	function addModule(kind: Kind) {
		if (!rack) return;
		const added = newModule(kind, nextId(rack.modules, kind));
		rack.modules.push(added);
		select(added.id);
		send();
	}
	// The empty page's one-click starts. Bass arrives turned up: at 0 dB it would sound like nothing.
	const STARTERS = [
		{ kind: 'equalizer', icon: SlidersHorizontalIcon, label: 'audio.modules.equalizer', hint: 'audio.simple_hint' },
		{ kind: 'bass', icon: Speaker01Icon, label: 'audio.preset.bass_boost', hint: 'audio.hints.bass', gain: 6 },
		{ kind: 'room', icon: Home01Icon, label: 'audio.modules.room', hint: 'audio.hints.room' },
		{ kind: 'autogain', icon: Activity01Icon, label: 'audio.modules.autogain', hint: 'audio.hints.autogain' }
	] as const;
	function start(kind: Kind, gain?: number) {
		if (!rack) return;
		const added = newModule(kind, nextId(rack.modules, kind));
		if (gain) (added.params as unknown as Record<string, number>).gain = gain;
		rack.modules.push(added);
		select(added.id);
		send();
	}
	function addHeadphone() {
		if (!rack) return;
		const added = newHeadphone(nextId(rack.modules, 'equalizer'));
		rack.modules.push(added);
		select(added.id);
		send();
	}
	// The tone dials of the equalizer are the bass and treble effects, added on the first turn.
	const toneOf = (kind: 'bass' | 'treble') => rack?.modules.find((m) => m.kind === kind);
	const toneValue = (kind: 'bass' | 'treble') => {
		const m = toneOf(kind);
		return m?.on ? (m.params as unknown as Record<string, number>).gain : 0;
	};
	function editTone(kind: 'bass' | 'treble', gain: number) {
		if (!rack) return;
		if (!toneOf(kind)) {
			if (!gain) return;
			rack.modules.push(newModule(kind, nextId(rack.modules, kind)));
		}
		const m = toneOf(kind)!;
		(m.params as unknown as Record<string, number>).gain = gain;
		power(m, true);
		send();
	}
	const roomPreset = $derived(
		module?.kind === 'room'
			? ROOM_PRESETS.find((p) => Object.entries(p.params).every(([k, v]) => (module.params as Record<string, number>)[k] === v))
			: undefined
	);
	function pickRoom(name: string) {
		const p = ROOM_PRESETS.find((x) => x.name === name);
		if (!p || module?.kind !== 'room') return;
		Object.assign(module.params, p.params);
		power(module, true);
		send();
	}
	function reset() {
		const m = module;
		if (!m) return;
		undoable('audio.was_reset');
		band = -1;
		m.params = isHeadphone(m) ? newHeadphone(m.id).params : newModule(m.kind).params;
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
		const all = presets.filter((p) => matchesPreset(r, p, eqModule?.id));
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
		cancelPending();
		lastPicked = id;
		band = -1;
		rack = applyPreset(rack, p, eqModule?.id);
		send();
	}

	let saveOpen = $state(false);
	// The preset the confirmation is about: held while the dialog closes, so its title stays put.
	let deleteName = $state('');
	let deleteOpen = $state(false);
	let name = $state('');
	// What the name dialog does; `source` is the preset being renamed or copied.
	let naming = $state<'save_as' | 'rename' | 'duplicate'>('save_as');
	let source = '';
	function openCopy(how: 'rename' | 'duplicate') {
		if (!current || current.builtin) return;
		source = current.name;
		name = how === 'rename' ? source : `${source.slice(0, 62)} 2`;
		naming = how;
		saveOpen = true;
	}
	function openSave() {
		naming = 'save_as';
		// Offer the user's own preset being worked on, so saving over it is one Enter.
		name = presets.find((p) => !p.builtin && presetId(p) === lastPicked)?.name ?? '';
		saveOpen = true;
	}
	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!rack || !name.trim()) return;
		try {
			if (naming === 'save_as') {
				// The player's rack is what gets saved: make sure it has the last change.
				cancelPending();
				await apply();
				await api.saveEqPreset(name.trim());
			} else {
				const copy = naming === 'rename' ? api.renameEqPreset : api.duplicateEqPreset;
				await copy(source, name.trim());
			}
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
	async function applyHeadphone(path: string, profile: string) {
		// Drop any trailing drag timer before sending so it cannot land on top of the profile.
		cancelPending();
		await apply();
		const id = eqModule?.id;
		rack = normalize(await api.autoeqApply(path, profile, id));
		band = -1;
	}
	function saveHeadphone(profile: string) {
		headphoneOpen = false;
		name = profile.slice(0, 64);
		naming = 'save_as';
		saveOpen = true;
	}

	// ---- Equalizer APO files ----
	async function importApo() {
		try {
			cancelPending();
			await apply();
			const id = eqModule?.id;
			const next = await api.importEqApo(t('audio.apo_filter'), id);
			if (!next) return;
			band = -1;
			rack = normalize(next);
			picked = id ?? 'equalizer';
		} catch (e) {
			failed(e);
		}
	}
	async function exportApo(graphic: boolean) {
		try {
			cancelPending();
			await apply();
			if (await api.exportEqApo(graphic, graphic ? 'GraphicEQ.txt' : 'ParametricEQ.txt', t('audio.apo_filter'), eqModule?.id)) toast.success(t('audio.exported'));
		} catch (e) {
			failed(e);
		}
	}

	let menuOpen = $state(false);
	const TONE: Param = { key: 'gain', label: 'gain', unit: 'dB', min: -12, max: 12, step: 0.1, def: 0 };
	const GAIN: Param = { key: 'gain', label: 'gain', unit: 'dB', min: -48, max: 48, step: 0.1, def: 0 };
	const COUNT: Param = { key: 'bands', label: 'bands', unit: '', min: MIN_BANDS, max: EQ_LIMITS.maxBands, step: 1, def: 10 };
	const seg = (on: boolean) =>
		`cursor-pointer rounded-full px-3 py-1 text-xs font-medium transition-colors ${on ? 'text-foreground' : 'text-muted-foreground hover:text-foreground'}`;
</script>

<svelte:document onvisibilitychange={() => (documentVisible = document.visibilityState === 'visible')} />
<svelte:window onpointerup={() => compare(false)} onpointercancel={() => compare(false)} onblur={() => compare(false)} />

{#snippet gain(key: 'preamp' | 'out')}
	<Knob
		p={GAIN}
		label={t(key === 'preamp' ? 'audio.input_gain' : 'audio.output_gain')}
		value={eqModule?.params[key] ?? 0}
		onChange={(v) => editEq(() => ({ [key]: v }))}
	/>
{/snippet}

{#snippet knobs(m: RackModule, list: Param[])}
	{const values = $derived(m.params as unknown as Record<string, number>)}
	{#each list.filter((p) => !p.toggle) as p (`${m.id}.${p.key}`)}
		<Knob {p} bar={p.bar} label={t(`audio.params.${p.label}` as TranslationKey)} value={values[p.key]} onChange={(v) => editParam(p.key, v)} />
	{/each}
{/snippet}

{#snippet box(m: RackModule, group: { name: string; params: Param[] })}
	<fieldset class="flex min-w-0 grow flex-col items-center rounded-xl border bg-card px-3 pb-3 {group.name ? 'pt-1' : 'pt-3'}">
		{#if group.name}
			<legend class="px-1 text-xs font-semibold">{t(`audio.sections.${group.name}` as TranslationKey)}</legend>
		{/if}
		<div class="flex flex-wrap items-start justify-center gap-2 pt-1">
			{@render knobs(m, group.params)}
		</div>
	</fieldset>
{/snippet}

<!-- One band of a multiband effect: its Solo and Mute, its curve, its dials. -->
{#snippet column(m: RackModule, name: BandName, list: Param[])}
	{const values = $derived(m.params as unknown as Record<string, number>)}
	{const silent = $derived(BANDS.some((b) => values[`${b}_solo`]) ? !values[`${name}_solo`] : !!values[`${name}_mute`])}
	<section class="flex min-w-0 flex-col gap-3 rounded-xl border bg-card p-3" aria-label={t(`audio.sections.${name}`)}>
		<div class="flex items-center gap-1">
			<h3 class="mr-auto text-sm font-semibold">{t(`audio.sections.${name}`)}</h3>
			{#each ['solo', 'mute', 'bypass'] as const as key (key)}
				{const on = $derived(!!values[`${name}_${key}`])}
				<button
					type="button"
					class="h-7 cursor-pointer rounded-md border px-2 text-xs font-medium transition-colors focus-visible:ring-2 focus-visible:ring-ring {on
						? 'border-primary bg-primary text-primary-foreground'
						: 'text-muted-foreground hover:bg-foreground/10 hover:text-foreground'}"
					aria-pressed={on}
					onclick={() => editParam(`${name}_${key}`, on ? 0 : 1)}
				>
					{t(key === 'bypass' ? 'audio.bypass' : `audio.params.${key}`)}
				</button>
			{/each}
		</div>
		<div class="flex flex-col gap-3 transition-opacity {silent ? 'opacity-40' : ''}">
			{#if panels.graphs}
				<ModuleGraph module={m} band={name} />
			{/if}
			<div class="flex flex-wrap items-start justify-center gap-2">
				{@render knobs(m, list)}
			</div>
		</div>
	</section>
{/snippet}

{#snippet item(label: TranslationKey, icon: typeof Delete02Icon, run: () => void, disabled = false)}
	<button
		type="button"
		{disabled}
		class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-foreground/10 focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40"
		onclick={() => {
			menuOpen = false;
			run();
		}}
	>
		<HugeiconsIcon {icon} class="h-4 w-4 shrink-0" />
		{t(label)}
	</button>
{/snippet}

{#if error}
	<div class="px-6 pt-10"><ErrorState message={error} onRetry={load} /></div>
{:else if !rack}
	<div class="p-4"><Skeleton class="h-96 w-full rounded-2xl" /></div>
{:else}
	<!-- The page itself never scrolls: the spectrum and the chain stay put, the effect scrolls under them. -->
	<div class="flex h-full flex-col overflow-hidden">
		{#if panels.spectrum}
			<Visualizer {active} eq={module?.kind === 'equalizer' ? { ...module.params, on: module.on } : null} selected={band} onHide={() => show('spectrum', false)} />
		{/if}

		<div class="flex min-h-0 flex-1">
			<aside class="flex w-64 shrink-0 flex-col gap-4 overflow-y-auto border-r p-3 max-[860px]:w-52">
				<div class="flex items-center justify-between gap-2" data-keeps-focus>
					<h1 class="px-1 font-heading text-lg font-bold tracking-tight">{t('audio.title')}</h1>
					<Popover.Root>
						<Popover.Trigger
							class="flex size-7 cursor-pointer items-center justify-center rounded-md border text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
							aria-label={t('audio.layout')}
							title={t('audio.layout')}
						>
							<HugeiconsIcon icon={ViewIcon} class="h-4 w-4" />
						</Popover.Trigger>
						<Popover.Content align="start" class="w-64 gap-2.5" data-keeps-focus>
							{#each ['spectrum', 'meters', 'levels', 'graphs'] as const as key (key)}
								<label class="flex cursor-pointer items-center justify-between gap-3 text-sm">
									{t(`audio.show.${key}`)}
									<Switch size="sm" checked={panels[key]} onCheckedChange={(on) => show(key, on)} />
								</label>
							{/each}
							<div class="flex items-center justify-between gap-2 border-t pt-2.5">
								<span class="text-sm">{t('audio.anim')}</span>
								<div class="flex rounded-lg border p-0.5" role="group" aria-label={t('audio.anim')}>
									{#each RATES as rate (rate)}
										<button
											type="button"
											class="cursor-pointer rounded-md px-2 py-0.5 text-xs font-medium tabular-nums {anim.rate === rate ? 'bg-primary text-primary-foreground' : 'text-muted-foreground hover:text-foreground'}"
											aria-pressed={anim.rate === rate}
											onclick={() => setAnimRate(rate)}
										>
											{rate || t('audio.anim_off')}
										</button>
									{/each}
								</div>
							</div>
							<p class="text-xs text-muted-foreground">{t('audio.anim_hint')}</p>
						</Popover.Content>
					</Popover.Root>
				</div>
				<div>
					<ModuleList
						modules={rack.modules}
						selected={module?.id ?? null}
						onSelect={select}
						onToggle={toggle}
						onMove={reorder}
						onRemove={removeModule}
						onAdd={addModule}
						onAddHeadphone={addHeadphone}
					/>
				</div>
				<button
					type="button"
					class="mt-auto cursor-pointer select-none rounded-full border px-3 py-2 text-sm font-medium transition-colors focus-visible:ring-2 focus-visible:ring-ring {comparing
						? 'border-primary bg-primary text-primary-foreground'
						: 'hover:bg-foreground/10'}"
					title={t('audio.compare_hint')}
					aria-pressed={comparing}
					onpointerdown={(e) => e.button === 0 && compare(true)}
					onkeydown={(e) => (e.key === ' ' || e.key === 'Enter') && (e.preventDefault(), compare(true))}
					onkeyup={() => compare(false)}
				>
					{t('audio.compare')}
				</button>
				<label class="flex cursor-pointer items-center justify-between gap-3 border-t pt-3 text-sm font-medium" title={t('audio.loud_hint')}>
					<span class="min-w-0">
						{t('audio.loud')}
						<span class="block text-xs font-normal text-muted-foreground">{t('audio.loud_hint')}</span>
					</span>
					<Switch
						checked={rack.loud ?? false}
						onCheckedChange={(on) => {
							if (!rack) return;
							cancelPending();
							rack.loud = on;
							apply().catch(failed);
						}}
					/>
				</label>
			</aside>

			<section class="scroll-layers @container flex min-w-0 flex-1 flex-col overflow-y-auto">

				{#if !module}
					<div class="m-auto flex w-full max-w-2xl flex-col items-center gap-4 p-6">
						<p class="text-sm text-muted-foreground">{t('audio.no_modules')}</p>
						<div class="grid w-full gap-3 @md:grid-cols-2">
							{#each STARTERS as s (s.kind)}
								<button
									type="button"
									class="flex cursor-pointer items-start gap-3 rounded-xl border bg-card p-4 text-left transition-colors hover:border-primary hover:bg-foreground/5 focus-visible:ring-2 focus-visible:ring-ring"
									onclick={() => start(s.kind, 'gain' in s ? s.gain : undefined)}
								>
									<HugeiconsIcon icon={s.icon} class="mt-0.5 size-5 shrink-0 text-primary" />
									<span class="min-w-0">
										<span class="block text-sm font-medium">{t(s.label)}</span>
										<span class="block text-xs text-muted-foreground">{t(s.hint)}</span>
									</span>
								</button>
							{/each}
						</div>
					</div>
				{:else}
					<div class="flex shrink-0 flex-wrap items-end gap-x-3 gap-y-2 px-4 pt-3" data-keeps-focus>
						<h2 class="mr-auto flex h-10 items-center gap-3 font-heading text-[1.75rem] leading-tight font-semibold tracking-tight">
							{title(module)}
							<Switch checked={module.on} onCheckedChange={() => toggle(module.id)} aria-label={t('audio.effect_on', { name: title(module) })} />
							{#if !module.on}
								<span class="text-xs font-medium text-muted-foreground">{t('audio.bypassed')}</span>
							{/if}
						</h2>
					{#if module.kind === 'equalizer'}
						{const graphic = $derived(isGraphic(module.params.mode))}
							{#if !isHeadphone(module) && eqShown !== 'simple'}
							<div class="flex flex-col gap-1">
								<div {@attach fromAction(slideMark)} class="seg flex h-8 items-center rounded-full bg-foreground/[0.07] p-1 [--mark-shadow:var(--shadow-sm)]" role="group" aria-label={t('audio.mode_label')}>
									{#each [false, true] as g (g)}
										<button type="button" class={seg(graphic === g)} title={t(g ? 'audio.graphic_hint' : 'audio.parametric_hint')} aria-pressed={graphic === g} onclick={() => rebuild((eq) => setEqMode(eq, g))}>
											{t(g ? 'audio.graphic' : 'audio.parametric')}
										</button>
									{/each}
								</div>
							</div>
							{/if}
							{#if eqShown !== 'simple'}
								<ParamField
									inline
									p={COUNT}
									label={t('audio.bands')}
									value={module.params.bands.length}
									onChange={(n) => rebuild((eq) => setBandCount(eq, n))}
								/>
							{/if}
							<div class="flex flex-col gap-1">
								<div {@attach fromAction(slideMark)} class="seg flex h-8 items-center rounded-full bg-foreground/[0.07] p-1 [--mark-shadow:var(--shadow-sm)]" role="group" aria-label={t('audio.view')}>
									{#each isHeadphone(module) ? EQ_VIEWS.slice(1) : EQ_VIEWS as v (v)}
										<button type="button" class={seg(eqShown === v)} aria-pressed={eqShown === v} onclick={() => showEq(v)}>
											{t(`audio.views.${v}`)}
										</button>
									{/each}
								</div>
							</div>
					{/if}

						{#if module.kind === 'equalizer'}
							{#if isHeadphone(module)}
								<Button variant="outline" size="sm" class="max-w-72" onclick={() => (headphoneOpen = true)}>
									<HugeiconsIcon icon={HeadphonesIcon} class="h-4 w-4 shrink-0" />
									<span class="truncate">{module.params.headphone || t('audio.autoeq.choose')}</span>
								</Button>
							{:else}
								<Select.Root type="single" value={current ? presetId(current) : ''} onValueChange={pick}>
									<Select.Trigger size="sm" class="w-56 rounded-full" aria-label={t('audio.preset_label')}>
										<span class="truncate"><span class="text-muted-foreground">{t('audio.preset_label')}:</span> {current ? presetLabel(current) : t('audio.custom')}</span>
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
								<Button variant="outline" size="sm" class="rounded-full" onclick={openSave}>{t('audio.save_as')}</Button>
							{/if}
							<Popover.Root bind:open={menuOpen}>
								<Popover.Trigger
									class="flex size-8 cursor-pointer items-center justify-center rounded-full border text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
									aria-label={t('audio.more')}
									title={t('audio.more')}
								>
									<HugeiconsIcon icon={MoreVerticalIcon} class="ico-more h-4 w-4" />
								</Popover.Trigger>
								<Popover.Content align="end" class="w-64 gap-0.5 p-1.5" data-keeps-focus>
									{@render item('audio.flatten', SolidLine01Icon, () => editEq((eq) => ({ bands: flatten(eq.bands) })))}
									{@render item('audio.calc_freqs', CalculateIcon, () => rebuild((eq) => ({ bands: calcFreqs(eq.bands) })))}
									{@render item('audio.sort_bands', SortByUp01Icon, () => rebuild((eq) => ({ bands: sortBands(eq.bands) })))}
									{@render item('audio.reset', ArrowReloadHorizontalIcon, reset)}
									<hr class="my-1" />
									{@render item('audio.import_apo', FileImportIcon, importApo)}
									{@render item('audio.export_parametric', FileExportIcon, () => exportApo(false))}
									{@render item('audio.export_graphic', FileExportIcon, () => exportApo(true))}
									{#if !isHeadphone(module)}
										<hr class="my-1" />
										{@render item('audio.import_presets', FileImportIcon, importPresets)}
										{@render item('audio.export_presets', FileExportIcon, exportPresets)}
										{@render item('audio.rename_preset', PencilEdit02Icon, () => openCopy('rename'), !current || current.builtin)}
										{@render item('audio.duplicate_preset', Copy01Icon, () => openCopy('duplicate'), !current || current.builtin)}
										{@render item(
											'audio.delete_preset',
											Delete02Icon,
											() => {
												if (!current || current.builtin) return;
												deleteName = current.name;
												deleteOpen = true;
											},
											!current || current.builtin
										)}
									{/if}
								</Popover.Content>
							</Popover.Root>
						{:else}
							<Button variant="ghost" size="sm" onclick={reset}>
								<HugeiconsIcon icon={ArrowReloadHorizontalIcon} class="h-4 w-4" />
								{t('audio.reset')}
							</Button>
						{/if}
					</div>

					{#key `${module.id}:${eqShown}:${module.kind === 'equalizer' && isGraphic(module.params.mode)}`}
				<div class="tab-in flex flex-[1_0_auto] flex-col px-4 py-3">
						{#if module.kind === 'equalizer'}
							{const eq = $derived({ ...module.params, on: module.on })}
							{#snippet tone()}
								<Knob p={BALANCE} label={t('audio.params.balance')} value={module.params.balance ?? 0} onChange={(balance) => editEq(() => ({ balance }))} />
								{#if !isHeadphone(module)}
									<Knob p={TONE} hint={t('audio.tone_hint')} label={t('audio.modules.bass')} value={toneValue('bass')} onChange={(v) => editTone('bass', v)} />
									<Knob p={TONE} hint={t('audio.tone_hint')} label={t('audio.modules.treble')} value={toneValue('treble')} onChange={(v) => editTone('treble', v)} />
								{/if}
							{/snippet}
							{#if eqShown === 'simple'}
								<div class="mx-auto flex w-full max-w-3xl flex-col gap-5" data-keeps-focus>
									<p class="text-sm text-muted-foreground">{t('audio.simple_hint')}</p>
									<div class="flex flex-wrap gap-2" role="group" aria-label={t('audio.preset_label')}>
										{#each presets.filter((p) => !p.builtin || p.mode !== 'graphic31') as p (presetId(p))}
											{const on = $derived(!!current && presetId(current) === presetId(p))}
											<button
												type="button"
												class="h-9 max-w-64 cursor-pointer truncate rounded-full border px-4 text-sm font-medium transition-colors focus-visible:ring-2 focus-visible:ring-ring {on
													? 'border-primary bg-primary text-primary-foreground'
													: 'bg-card hover:bg-foreground/10'}"
												aria-pressed={on}
												onclick={() => pick(presetId(p))}
											>
												{presetLabel(p)}
											</button>
										{/each}
									</div>
									<div class="flex flex-wrap justify-center gap-8 rounded-xl border bg-card p-5">{@render tone()}</div>
								</div>
							{:else if eqShown === 'sliders'}
								<EqBands {eq} bind:selected={band} onEdit={editBand} onAdd={() => addBand()} onRemove={removeBand} {tone} />
							{:else}
								<EqGraph {eq} bind:selected={band} onEdit={editBand} onAdd={addBand} onRemove={removeBand} />
								<div class="mt-3 flex shrink-0 justify-end gap-1" data-keeps-focus>{@render tone()}</div>
							{/if}
						{:else}
							{const groups = $derived(sections(PARAMS[module.kind]))}
							{const banded = $derived(module.kind === 'multiclipper')}
							<div class="flex-1 transition-opacity {module.on ? '' : 'opacity-60'}" data-keeps-focus>
								<div {@attach fromAction(staggerOnce)} class="mx-auto flex max-w-4xl flex-col gap-3">
									<div class="flex flex-wrap items-center justify-between gap-3">
										<p class="min-w-0 flex-1 text-sm text-muted-foreground">{t(`audio.hints.${module.kind}`)}</p>
										{#if module.kind === 'room'}
											<Select.Root type="single" value={roomPreset?.name ?? ''} onValueChange={pickRoom}>
												<Select.Trigger size="sm" class="w-52" aria-label={t('audio.preset_label')}>
													<span class="truncate">{roomPreset ? t(`audio.rooms.${roomPreset.name}` as TranslationKey) : t('audio.custom')}</span>
												</Select.Trigger>
												<Select.Content>
													{#each ROOM_PRESETS as p (p.name)}
														<Select.Item value={p.name} label={t(`audio.rooms.${p.name}` as TranslationKey)} />
													{/each}
												</Select.Content>
											</Select.Root>
										{/if}
									</div>
									{#if module.kind === 'multiband'}
										<Multiband {module} graphs={panels.graphs} onChange={editComp} />
									{:else if panels.graphs && !banded}
										<ModuleGraph {module} />
									{/if}
									{#if banded}
										{#each groups.filter((g) => g.name === 'crossover') as g (g.name)}
											{@render box(module, g)}
										{/each}
										<div class="grid gap-3 @2xl:grid-cols-3">
											{#each BANDS as name (name)}
												{@render column(module, name, groups.find((g) => g.name === name)?.params ?? [])}
											{/each}
										</div>
										{#if panels.graphs}
											<p class="text-xs text-muted-foreground">{t('audio.graph_transfer')}</p>
										{/if}
									{:else}
										<div class="flex flex-wrap items-stretch gap-3">
											{#each module.kind === 'multiband' ? [] : groups as g (g.name)}
												{@render box(module, g)}
											{/each}
										</div>
									{/if}
								</div>
							</div>
						{/if}
					</div>
				{/key}

				{/if}
				{#if panels.meters}
					<div class="mt-auto shrink-0 border-t px-4 py-3" data-keeps-focus>
						<Meters {active} {gain} detail={panels.levels} />
					</div>
				{/if}
			</section>
		</div>
	</div>
{/if}

<HeadphoneDialog bind:open={headphoneOpen} onApply={applyHeadphone} onSave={saveHeadphone} />

<Dialog.Root bind:open={saveOpen}>
	<Dialog.Content class="sm:max-w-sm">
		<Dialog.Title class="font-heading text-base font-semibold">{t(naming === 'save_as' ? 'audio.save_as' : `audio.${naming}_preset`)}</Dialog.Title>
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
