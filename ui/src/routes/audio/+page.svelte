<script lang="ts">
	// The equalizer (eq-curve.ts, player/src/eq.rs). This page owns the state; every change goes to the
	// player at once (throttled), and Rust saves it when the changes stop.
	import { onMount, tick } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Delete02Icon } from '@hugeicons/core-free-icons';
	import EqGraph from '$lib/components/audio/EqGraph.svelte';
	import EqBands from '$lib/components/audio/EqBands.svelte';
	import ErrorState from '$lib/components/ErrorState.svelte';
	import * as AlertDialog from '$lib/components/ui/alert-dialog';
	import * as Dialog from '$lib/components/ui/dialog';
	import * as Select from '$lib/components/ui/select';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import { Slider } from '$lib/components/ui/slider';
	import { Switch } from '$lib/components/ui/switch';
	import * as api from '$lib/api';
	import type { EqPreset } from '$lib/api';
	import { EQ_LIMITS, clampBand, fmtDb, type EqBand, type EqMode, type EqState } from '$lib/eq-curve';
	import { remapMode, sameEq, throttleLatest } from '$lib/audio-eq';
	import { slideMark } from '$lib/slidemark';
	import { toast } from '$lib/player.svelte';
	import { t, type TranslationKey } from '$lib/i18n.svelte';

	const MODES: EqMode[] = ['graphic10', 'graphic15', 'graphic31', 'parametric'];
	const GAINS = [
		{ key: 'preamp', label: 'audio.preamp' },
		{ key: 'out', label: 'audio.output' }
	] as const;

	let eq = $state<EqState | null>(null);
	let presets = $state.raw<EqPreset[]>([]);
	let selected = $state(-1);
	let error = $state<string | null>(null);

	async function load() {
		error = null;
		try {
			const [state, list] = await Promise.all([api.getEqState(), api.listEqPresets()]);
			presets = list;
			eq = state;
		} catch (e) {
			error = String(e);
		}
	}
	onMount(() => void load());

	const failed = (e: unknown) => toast.error(String(e));
	const send = throttleLatest(() => {
		if (eq) api.setEqState($state.snapshot(eq)).catch(failed);
	}, 30);

	// Changing the sound switches a bypassed equalizer on: otherwise a fresh (flat, off) one would
	// seem dead under the first drag.
	function editState(patch: Partial<EqState>) {
		if (!eq) return;
		Object.assign(eq, { on: true }, patch);
		send();
	}
	function editBand(i: number, patch: Partial<EqBand>) {
		const old = eq?.bands[i];
		if (!eq || !old) return;
		const next = clampBand({ ...old, ...patch });
		if ((Object.keys(next) as (keyof EqBand)[]).every((k) => next[k] === old[k])) return;
		eq.bands[i] = next;
		editState({});
	}
	async function addBand(f = 1000, g = 0) {
		if (!eq || eq.bands.length >= EQ_LIMITS.maxBands) return;
		eq.bands.push(clampBand({ f, g }));
		editState({});
		selected = eq.bands.length - 1;
		await tick();
		document.querySelector<HTMLElement>(`[data-node="${selected}"]`)?.focus({ preventScroll: true });
	}
	function removeBand(i: number) {
		if (!eq) return;
		eq.bands.splice(i, 1);
		selected = Math.min(i, eq.bands.length - 1);
		editState({});
	}

	function setMode(mode: EqMode) {
		if (!eq || eq.mode === mode) return;
		eq = remapMode($state.snapshot(eq), mode);
		selected = -1;
		send();
	}
	function setOn(on: boolean) {
		if (!eq) return;
		eq.on = on;
		send();
	}

	// The preset showing is the one that matches; anything edited is "Custom".
	const current = $derived(eq ? presets.find((p) => sameEq(p, eq!)) : undefined);
	let lastPicked = '';
	const presetLabel = (p: EqPreset) => (p.builtin ? t(`audio.preset.${p.name}` as TranslationKey) : p.name);

	function pick(name: string) {
		const p = presets.find((x) => x.name === name);
		if (!p) return;
		const { preamp, out, mode, bands } = p;
		lastPicked = name;
		selected = -1;
		eq = { on: true, preamp, out, mode, bands: bands.map((b) => ({ ...b })) };
		send();
	}

	let saveOpen = $state(false);
	// The preset the confirmation is about: held while the dialog closes, so its title stays put.
	let deleteName = $state('');
	let deleteOpen = $state(false);
	let name = $state('');
	function openSave() {
		// Offer the user's own preset being worked on, so saving over it is one Enter.
		name = presets.find((p) => !p.builtin && p.name === lastPicked)?.name ?? '';
		saveOpen = true;
	}
	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!eq || !name.trim()) return;
		try {
			await api.saveEqPreset(name.trim(), $state.snapshot(eq));
			lastPicked = name.trim();
			presets = await api.listEqPresets();
			saveOpen = false;
		} catch (err) {
			failed(err);
		}
	}
	async function remove() {
		deleteOpen = false;
		try {
			await api.deleteEqPreset(deleteName);
			presets = await api.listEqPresets();
		} catch (e) {
			failed(e);
		}
	}
</script>

<div class="px-6 pb-10 pt-10">
	<div class="flex flex-wrap items-center justify-between gap-4">
		<h1 class="font-heading text-2xl font-bold tracking-tight">{t('audio.title')}</h1>
		{#if eq}
			<label class="flex cursor-pointer items-center gap-2 text-sm font-medium">
				{eq.on ? t('audio.on') : t('audio.bypassed')}
				<Switch checked={eq.on} onCheckedChange={setOn} aria-label={t('audio.enable')} />
			</label>
		{/if}
	</div>

	{#if error}
		<ErrorState message={error} onRetry={load} />
	{:else if !eq}
		<Skeleton class="mt-6 h-80 w-full rounded-2xl" />
	{:else}
		<div class="enter mt-5 flex flex-wrap items-center justify-between gap-3">
			<div class="flex flex-wrap items-center gap-2">
				<Select.Root type="single" value={current?.name ?? ''} onValueChange={pick}>
					<Select.Trigger class="w-48" aria-label={t('audio.preset_label')}>
						<span class="truncate">{current ? presetLabel(current) : t('audio.custom')}</span>
					</Select.Trigger>
					<Select.Content>
						{#each presets as p (p.name)}
							<Select.Item value={p.name} label={presetLabel(p)} />
						{/each}
					</Select.Content>
				</Select.Root>
				<Button variant="outline" onclick={openSave}>{t('audio.save_as')}</Button>
				<Button
					variant="ghost"
					size="icon"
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
			<div
				use:slideMark
				class="flex rounded-full bg-foreground/[0.07] p-1 [--mark-shadow:var(--shadow-sm)]"
				role="group"
				aria-label={t('audio.mode_label')}
			>
				{#each MODES as mode (mode)}
					<button
						type="button"
						class="cursor-pointer rounded-full px-3 py-1 text-xs font-medium transition-colors {eq.mode === mode
							? 'text-foreground'
							: 'text-muted-foreground hover:text-foreground'}"
						aria-pressed={eq.mode === mode}
						onclick={() => setMode(mode)}
					>
						{t(`audio.mode.${mode}`)}
					</button>
				{/each}
			</div>
		</div>

		<div class="enter mt-4" style="--i:1">
			<EqGraph {eq} bind:selected onEdit={editBand} onAdd={addBand} onRemove={removeBand} />
		</div>

		<div class="enter mt-4 grid gap-x-8 gap-y-3 rounded-2xl border bg-card p-4 md:grid-cols-2" style="--i:2">
			{#each GAINS as gain (gain.key)}
				<div class="flex items-center gap-3 text-sm">
					<span class="w-20 shrink-0 font-medium">{t(gain.label)}</span>
					<Slider
						type="single"
						value={eq[gain.key]}
						min={EQ_LIMITS.gMin}
						max={EQ_LIMITS.gMax}
						step={0.1}
						class="min-w-0 flex-1 [&_[data-slot=slider-range]]:hidden [&_[data-slot=slider-track]]:!h-1"
						thumbLabel={t(gain.label)}
						ondblclick={() => editState({ [gain.key]: 0 })}
						onValueChange={(v: number) => {
							const next = +v.toFixed(1);
							if (next !== eq?.[gain.key]) editState({ [gain.key]: next });
						}}
					/>
					<span class="w-16 shrink-0 text-right text-xs tabular-nums text-muted-foreground">{fmtDb(eq[gain.key])}</span>
				</div>
			{/each}
		</div>

		<div class="enter mt-4" style="--i:3">
			<EqBands {eq} bind:selected onEdit={editBand} onAdd={() => addBand()} onRemove={removeBand} />
		</div>
	{/if}
</div>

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
