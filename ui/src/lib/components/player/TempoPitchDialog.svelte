<script lang="ts">
	import { slideMark } from '$lib/motion/slidemark';
	import { setWebPref } from '$lib/system/webprefs';
	// Tempo, pitch and reverb, from the player bar. Two parts, in the order people use them: pick a
	// ready-made sound, or adjust one yourself. Every change applies on release, nothing waits for
	// Done, and the reverb's engineering controls stay folded away until asked for.
	import { tick, untrack } from 'svelte';
	import { fly, slide } from 'svelte/transition';
	import { RadioGroup } from 'bits-ui';
	import { HugeiconsIcon, type IconSvgElement } from '@hugeicons/svelte';
	import {
		ArrowDown01Icon,
		ArrowTurnBackwardIcon,
		ArrowUp01Icon,
		Bookmark02Icon,
		BookmarkAdd02Icon,
		Cancel01Icon,
		GuitarIcon,
		Moon02Icon,
		MusicNote01Icon,
		PreferenceVerticalIcon,
		SparklesIcon,
		TheaterIcon
	} from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Switch } from '$lib/components/ui/switch';
	import { Slider } from '$lib/components/ui/slider';
	import TickRuler from '../stats/TickRuler.svelte';
	import type { Reverb } from '$lib/api';
	import { inRoom } from '$lib/integrations/lt.svelte';
	import { playback, setTempoPitch, ui } from '$lib/player/player.svelte';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { t } from '$lib/i18n.svelte';
	import {
		BUILTIN_PRESETS,
		EFFECT_PRESETS_KEY,
		ORIGINAL,
		PRESET_NAME_MAX,
		ROOMS,
		ROOM_DECAYS,
		presetSettings,
		readEffectPresets,
		sameEffects,
		sameSound,
		withRoom,
		type BuiltinId,
		type EffectPreset,
		type EffectSettings
	} from '$lib/audio/effect-presets';

	let { open = $bindable(false) }: { open: boolean } = $props();

	// A non-modal panel above the player bar, not a centred dialog: the bar stays usable while the
	// sound is tuned. Its bottom edge is measured from the bar itself, whose height changes with
	// the width, so the panel never covers it.
	let panelEl = $state<HTMLElement | null>(null);
	let barGap = $state(0);
	// From the stage's right edge when the controls live in the stage: the panel opens next to the
	// button that opened it, not at the far side of the window. Null: the bar, so the right edge.
	let anchorLeft = $state<number | null>(null);
	// The ✕ is always in the panel, so it can take focus back when the naming form (and the input
	// holding focus) is removed.
	let closeButtonEl = $state<HTMLElement | null>(null);
	// What opened the panel, so focus goes back there when it closes; and whether the panel still
	// owned focus at that moment (a click on the bar's own button has already moved it away).
	let opener: HTMLElement | null = null;
	let restoreFocus = false;

	$effect.pre(() => {
		if (open) {
			// Before the panel exists and steals focus: remember where focus came from.
			const active = document.activeElement;
			if (
				active instanceof HTMLElement &&
				active !== document.body &&
				active !== untrack(() => panelEl)
			)
				opener = active;
			return;
		}
		// Before the panel unmounts, while `contains` can still answer.
		const panel = untrack(() => panelEl);
		restoreFocus = !!panel && panel.contains(document.activeElement);
	});
	$effect(() => {
		if (open) {
			panelEl?.focus();
			return;
		}
		if (!restoreFocus) return;
		restoreFocus = false;
		if (opener?.isConnected) opener.focus();
		opener = null;
	});
	// A press outside closes it, except on the player bar: pause, seek and skip keep working while
	// effects are compared, and the bar's own button already toggles the panel.
	$effect(() => {
		if (!open) return;
		const onDown = (e: PointerEvent) => {
			const target = e.target instanceof Element ? e.target : null;
			if (!target || panelEl?.contains(target) || target.closest('[data-player-bar], [data-stage-foot], [data-effects-toggle]')) return;
			// Focus goes to what was pressed, not back to the opener.
			(document.activeElement as HTMLElement | null)?.blur();
			open = false;
		};
		document.addEventListener('pointerdown', onDown, true);
		return () => document.removeEventListener('pointerdown', onDown, true);
	});
	$effect(() => {
		if (!open) return;
		// The bar is mounted only while a track is loaded and can be replaced when one starts, so
		// re-read it (and move the observer) on every measurement rather than keeping the first node.
		void playback.now;
		let bar: HTMLElement | null = null;
		const observer = new ResizeObserver(() => measure());
		// The bar slides up 64px on first play (`in:fly` in +layout.svelte); a rect read mid-slide
		// keeps that offset and a ResizeObserver never fires for a transform, so measure the
		// untransformed layout position instead (LyricsView reads line positions the same way: a
		// running transform does not move `offsetTop`).
		function layoutTop(el: HTMLElement): number {
			let top = 0;
			for (let n: HTMLElement | null = el; n; n = n.offsetParent as HTMLElement | null) top += n.offsetTop;
			return top;
		}
		function measure() {
			const current = document.querySelector<HTMLElement>('[data-player-bar], [data-stage-foot]');
			if (current !== bar) {
				observer.disconnect();
				bar = current;
				if (bar) observer.observe(bar);
			}
			if (!bar) {
				// Nothing to measure yet: clear the bar's usual height until it mounts.
				barGap = 80;
				return;
			}
			const stage = bar.hasAttribute('data-stage-foot') ? bar.closest('[data-stage]') : null;
			if (stage) {
				const r = stage.getBoundingClientRect();
				anchorLeft = Math.round(r.right) + 12;
				barGap = Math.max(0, Math.round(window.innerHeight - r.bottom));
				return;
			}
			anchorLeft = null;
			const top = layoutTop(bar);
			barGap = Math.max(0, Math.round(window.innerHeight - top)) + 8;
		}
		measure();
		window.addEventListener('resize', measure);
		return () => {
			observer.disconnect();
			window.removeEventListener('resize', measure);
		};
	});

	const BUILTIN_ICONS: Record<BuiltinId, IconSvgElement> = {
		original: MusicNote01Icon,
		slowed: Moon02Icon,
		nightcore: SparklesIcon,
		practice: GuitarIcon,
		hall: TheaterIcon
	};
	const TEMPO = { min: 0.5, max: 2, step: 0.05 };
	const SPEEDS = [0.8, 0.9, 1, 1.15, 1.25, 1.35];
	// Tape style: speed and pitch move together. Pitch comes in whole semitones, so it is the
	// nearest one to what a record at that speed would give.
	const LINK_KEY = 'effects_link_pitch';
	let linked = $state(false);
	const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
	const withSpeed = (speed: number) =>
		linked ? { speed, semitones: clamp(Math.round(12 * Math.log2(speed)), -12, 12) } : { speed };
	const withPitch = (semitones: number) =>
		linked && !roomLocked
			? { semitones, speed: clamp(Math.round(2 ** (semitones / 12) * 20) / 20, TEMPO.min, TEMPO.max) }
			: { semitones };
	function setLinked(on: boolean) {
		linked = on;
		setWebPref(LINK_KEY, String(on));
		if (on) commit({ ...base, ...withSpeed(base.speed) });
	}
	const FINE = [
		{ key: 'dry', min: 0, max: 100, step: 1 },
		{ key: 'decay', min: 0.1, max: 10, step: 0.1 },
		{ key: 'preDelay', min: 0, max: 200, step: 1 },
		{ key: 'damping', min: 500, max: 20000, step: 100 },
		{ key: 'reflections', min: 0, max: 100, step: 1 }
	] as const;
	type FineKey = (typeof FINE)[number]['key'];
	const LABEL = 'mb-2 px-1 text-[11px] font-semibold text-muted-foreground';
	// Each room's tail drawn as bars over 3.6 s, so a hall reads as longer than a room at a glance.
	const TAILS = ROOM_DECAYS.map((decay) =>
		Array.from({ length: 9 }, (_, i) =>
			Math.max(2, Math.round(16 * Math.max(0, 1 - (i * 0.4) / (decay * 1.25)) ** 1.6))
		)
	);

	// --- what the dialog shows --------------------------------------------------------------------
	// The backend's confirmed values, overlaid by a change sent but not yet confirmed (`pending`)
	// and by a slider mid-drag.
	let presets = $state<EffectPreset[]>([]); // saved on this device, read on open
	let pending = $state<EffectSettings | null>(null);
	let draft = $state<{ speed?: number; semitones?: number }>({});
	let reverbDraft = $state<Partial<Reverb>>({});
	const base: EffectSettings = $derived(
		pending ?? { speed: playback.speed, semitones: playback.semitones, reverb: playback.reverb }
	);
	const view: EffectSettings = $derived({
		speed: draft.speed ?? base.speed,
		semitones: draft.semitones ?? base.semitones,
		reverb: { ...base.reverb, ...reverbDraft }
	});
	// Every confirmation replaces `playback.reverb`, and so does a refused change (the store resets
	// it), so either one ends the wait.
	$effect(() => {
		void playback.reverb;
		untrack(() => (pending = null));
	});

	const roomLocked = $derived(inRoom());
	/** A preset as it plays here: a listening room keeps its shared clock at normal tempo. */
	const here = (s: EffectSettings) => presetSettings(s, roomLocked);
	const activeBuiltin = $derived(BUILTIN_PRESETS.find((p) => sameSound(view, here(p)))?.id ?? null);
	const activeSaved = $derived(presets.find((p) => sameSound(view, here(p)))?.name ?? null);
	const nothingToSave = $derived(!!activeBuiltin || !!activeSaved);

	function commit(next: EffectSettings) {
		const settings = {
			speed: roomLocked ? 1 : next.speed,
			semitones: next.semitones,
			reverb: { ...next.reverb }
		};
		pending = settings;
		draft = {};
		reverbDraft = {};
		setTempoPitch(settings.speed, settings.semitones, settings.reverb);
	}
	const setReverb = (patch: Partial<Reverb>) => commit({ ...base, reverb: { ...base.reverb, ...patch } });

	// --- presets ----------------------------------------------------------------------------------
	let storageReady = $state(true);
	let presetError = $state('');
	let naming = $state(false);
	let presetName = $state('');
	const trimmed = $derived(presetName.trim());
	const existing = $derived(presets.find((p) => p.name.toLowerCase() === trimmed.toLowerCase()));

	$effect(() => {
		if (!open) {
			untrack(closeNaming);
			return;
		}
		try {
			presets = readEffectPresets(localStorage.getItem(EFFECT_PRESETS_KEY));
			linked = localStorage.getItem(LINK_KEY) === 'true';
			storageReady = true;
			presetError = '';
		} catch {
			storageReady = false;
		}
	});

	function persistPresets(next: EffectPreset[]) {
		if (!storageReady) return false;
		try {
			setWebPref(EFFECT_PRESETS_KEY, JSON.stringify(next));
			presets = next;
			presetError = '';
			return true;
		} catch {
			presetError = t('dialogs.tempo_pitch.preset_save_error');
			return false;
		}
	}

	function savePreset() {
		if (!trimmed || trimmed.length > PRESET_NAME_MAX) return;
		const preset: EffectPreset = {
			name: trimmed,
			// In a room the tempo shown is the room's, so a replaced preset keeps its own.
			speed: roomLocked ? (existing?.speed ?? 1) : view.speed,
			semitones: view.semitones,
			reverb: { ...view.reverb }
		};
		const next = existing
			? presets.map((p) => (p.name === existing.name ? preset : p))
			: [...presets, preset];
		if (persistPresets(next)) closeNaming();
	}
	async function closeNaming() {
		naming = false;
		presetName = '';
		// The input holding focus is gone after this update; put focus on a control that stays in the
		// panel, so Escape still reaches the panel's handler.
		await tick();
		if (open) closeButtonEl?.focus();
	}
	const deletePreset = async (name: string) => {
		const focusedBefore = document.activeElement as HTMLElement | null;
		if (!persistPresets(presets.filter((p) => p.name !== name))) return;
		await tick();
		// The delete button (or preset card) that had focus may have left the DOM with
		// its preset. Move focus back into the panel so Escape still reaches this panel's
		// handler instead of dumping the user to document.body. Limited to this deletion
		// path: deliberate focus movement to the player bar is unaffected.
		if (focusedBefore && !focusedBefore.isConnected) {
			closeButtonEl?.focus({ preventScroll: true });
		}
	};

	// --- wording ----------------------------------------------------------------------------------
	const signed = (n: number) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '0');
	const roomName = (preset: number) => t(`dialogs.tempo_pitch.reverb_types.${ROOMS[preset - 1]}`);
	/** What a saved preset does, in place of the description a built-in has. */
	function summary(p: EffectSettings) {
		const parts = [];
		if (p.speed !== 1) parts.push(`${p.speed.toFixed(2)}×`);
		if (p.semitones) parts.push(t('dialogs.tempo_pitch.pitch_short', { n: signed(p.semitones) }));
		if (p.reverb.enabled) parts.push(roomName(p.reverb.preset));
		return parts.join(', ') || t('dialogs.tempo_pitch.builtin.original');
	}
	const fmt = (secs: number) => {
		const s = Math.round(secs);
		const h = Math.floor(s / 3600);
		const m = Math.floor((s % 3600) / 60);
		const ss = String(s % 60).padStart(2, '0');
		return h ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
	};
	const tempoNote = $derived(
		roomLocked
			? t('dialogs.tempo_pitch.tempo_room_locked')
			: view.speed !== 1 && playback.duration > 0
				? t('dialogs.tempo_pitch.song_length', { time: fmt(playback.duration / view.speed) })
				: ''
	);
	function fineValue(key: FineKey, v: number) {
		if (key === 'decay') return `${v.toFixed(1)} s`;
		if (key === 'damping') return `${(v / 1000).toFixed(1)} kHz`;
		return key === 'preDelay' ? `${v} ms` : `${v}%`;
	}
	let fineOpen = $state(false);
</script>

{#snippet card(
	label: string,
	desc: string,
	icon: IconSvgElement,
	active: boolean,
	onclick: () => void,
	disabled = false,
	dashed = false,
	extraClass = ''
)}
	<!-- Sized like the room tiles below, so the two pickers read as one family. The description is
	     the tooltip: the name already says enough to choose by. -->
	<button
		type="button"
		class="flex h-full w-full cursor-pointer items-center gap-2 rounded-lg border px-2.5 py-2 text-left text-xs font-medium outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-default disabled:opacity-50 {dashed
			? 'border-dashed'
			: ''} {active
			? 'border-transparent text-foreground'
			: 'text-muted-foreground enabled:hover:border-foreground/25 enabled:hover:text-foreground'} {extraClass}"
		aria-pressed={dashed ? undefined : active}
		data-nodrag={dashed ? '' : undefined}
		title={desc}
		{disabled}
		{onclick}
	>
		<HugeiconsIcon {icon} class="h-4 w-4 shrink-0 {active ? 'text-primary' : ''}" />
		<span class="min-w-0 leading-tight">{label}</span>
	</button>
{/snippet}

<!-- Speed or pitch: the ruler, with a step either way around the value. -->
{#snippet stepper(
	label: string,
	value: number,
	min: number,
	max: number,
	step: number,
	normal: number,
	format: (v: number) => string,
	disabled: boolean,
	change: (v: number) => Partial<EffectSettings>
)}
	<div class="mb-1 text-sm font-semibold">{label}</div>
	<TickRuler
		{label}
		{value}
		{min}
		{max}
		{step}
		{normal}
		{format}
		{disabled}
		oninput={(v) => (draft = change(v))}
		oncommit={(v) => commit({ ...base, ...change(v) })}
	/>
	<div class="mt-2 flex items-center justify-between">
		<Button
			variant="secondary"
			size="icon-sm"
			aria-label="{label} −"
			disabled={disabled || value <= min}
			onclick={() => commit({ ...base, ...change(+Math.max(min, value - step).toFixed(2)) })}
		>
			−
		</Button>
		<button
			type="button"
			class="min-w-24 cursor-pointer rounded-lg bg-muted px-3 py-1 text-center text-sm font-bold tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-default {value !==
			normal
				? 'text-primary'
				: ''}"
			title={t('common.reset')}
			{disabled}
			onclick={() => commit({ ...base, ...change(normal) })}
		>
			{#key value}
				<span class="block animate-in fade-in-0 slide-in-from-bottom-1 duration-150">{format(value)}</span>
			{/key}
		</button>
		<Button
			variant="secondary"
			size="icon-sm"
			aria-label="{label} +"
			disabled={disabled || value >= max}
			onclick={() => commit({ ...base, ...change(+Math.min(max, value + step).toFixed(2)) })}
		>
			+
		</Button>
	</div>
{/snippet}

{#snippet valueRow(label: string, value: string)}
	<div class="mb-3 flex items-center gap-2">
		<span class="flex-1 text-sm font-medium">{label}</span>
		<span class="min-w-[4.5rem] rounded-md bg-muted px-2 py-0.5 text-center text-sm font-semibold">
			{value}
		</span>
	</div>
{/snippet}

<!-- No backdrop: the player bar must stay reachable while effects are compared live. The ✕, Done,
     the player-bar button, a press outside the panel and the bar, and Escape (with focus in the
     panel) close it. -->
{#if open}
	<div
		bind:this={panelEl}
		role="dialog"
		aria-labelledby="tempo-pitch-title"
		aria-describedby="tempo-pitch-desc"
		tabindex="-1"
		out:fly={{ y: 8, duration: motionMs(150) }}
		class="fixed inset-x-0 z-40 mx-auto flex w-[46rem] max-w-[calc(100vw-1.5rem)] flex-col overflow-hidden rounded-2xl bg-popover text-popover-foreground shadow-2xl ring-1 ring-foreground/10 outline-none animate-in fade-in-0 zoom-in-95 duration-200"
		style="top:calc({ui.theaterOpen ? '0px' : 'var(--capsule-h)'} + 0.75rem);max-height:calc(100dvh - {ui.theaterOpen ? '0px' : 'var(--capsule-h)'} - 1.5rem)"
		onkeydown={(e) => {
			if (e.key !== 'Escape') return;
			// The naming input stops its own Escape to back out of naming first.
			e.preventDefault();
			e.stopPropagation();
			open = false;
		}}
	>
		<div class="flex items-start gap-3 px-6 pb-4 pr-14 pt-5">
			<div class="min-w-0">
				<h2 id="tempo-pitch-title" class="font-heading text-xl font-bold tracking-tight">
					{t('dialogs.tempo_pitch.title')}
				</h2>
				<p id="tempo-pitch-desc" class="text-xs leading-relaxed text-muted-foreground">
					{t('dialogs.tempo_pitch.desc')}
				</p>
			</div>
		</div>
		<Button
			bind:ref={closeButtonEl}
			variant="ghost"
			size="icon-sm"
			class="absolute right-4 top-4 text-muted-foreground"
			aria-label={t('common.close')}
			onclick={() => (open = false)}
		>
			<HugeiconsIcon class="ico-turn" icon={Cancel01Icon} strokeWidth={2} />
		</Button>

		<div class="@container min-h-0 flex-1 overflow-y-auto px-6 pb-6">
			<div class="grid items-start gap-x-6 @[40rem]:grid-cols-2">
			<div class="min-w-0">
			<div data-settings-card class="rounded-2xl border bg-card p-4">
			<div use:slideMark data-chips class="mb-3 flex gap-1 rounded-xl bg-muted p-1 [--mark-bg:var(--primary)]">
				{#each SPEEDS as s (s)}
					<button
						type="button"
						class="flex-1 cursor-pointer rounded-lg py-1.5 text-xs font-bold tabular-nums outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-default disabled:opacity-50 {view.speed ===
						s
							? 'text-primary-foreground'
							: 'text-muted-foreground enabled:hover:text-foreground'}"
						aria-pressed={view.speed === s}
						disabled={roomLocked}
						onclick={() => commit({ ...base, ...withSpeed(s) })}
					>
						x{s === 1 ? '1.0' : s}
					</button>
				{/each}
			</div>
			<div class="mb-3">
				{@render stepper(
					t('dialogs.tempo_pitch.tempo'),
					view.speed,
					TEMPO.min,
					TEMPO.max,
					TEMPO.step,
					1,
					(v) => `x${v.toFixed(2)}`,
					roomLocked,
					withSpeed
				)}
				{#if tempoNote}
					<p transition:slide={{ duration: motionMs(180) }} class="mt-2 text-xs leading-relaxed text-muted-foreground">{tempoNote}</p>
				{/if}
			</div>
			<div class="mb-4">
				{@render stepper(
					t('dialogs.tempo_pitch.pitch'),
					view.semitones,
					-12,
					12,
					1,
					0,
					(v) => `${signed(v)} st`,
					false,
					withPitch
				)}
			</div>
			<div class="flex items-center justify-between gap-4">
				<div class="min-w-0">
					<div class="text-sm font-semibold">{t('dialogs.tempo_pitch.link')}</div>
					<p class="mt-0.5 text-xs text-muted-foreground">{t('dialogs.tempo_pitch.link_hint')}</p>
				</div>
				<Switch
					checked={linked}
					disabled={roomLocked}
					onCheckedChange={setLinked}
					aria-label={t('dialogs.tempo_pitch.link')}
				/>
			</div>

			</div>
			</div>
			<div class="min-w-0">
			<h3 class={LABEL}>{t('dialogs.tempo_pitch.presets')}</h3>
			<div class="mb-6">
				<div use:slideMark={{ pull: false }} class="grid grid-cols-3 gap-2 [--mark-bg:color-mix(in_oklab,var(--primary)_10%,transparent)] [--mark-shadow:inset_0_0_0_1px_var(--primary)]">
					{#each BUILTIN_PRESETS as preset (preset.id)}
						{@render card(
							t(`dialogs.tempo_pitch.builtin.${preset.id}`),
							t(`dialogs.tempo_pitch.builtin_hints.${preset.id}`),
							BUILTIN_ICONS[preset.id],
							activeBuiltin === preset.id,
							() => commit(here(preset))
						)}
					{/each}
					{#each presets as preset (preset.name)}
						<!-- The delete button shows on hover or focus, beside the card rather than in it:
						     a button can't hold another one. -->
						<div class="group relative">
							{@render card(
								preset.name,
								summary(preset),
								Bookmark02Icon,
								activeSaved === preset.name,
								() => commit(here(preset)),
								false,
								false,
								'pr-8'
							)}
							<button
								type="button"
								data-nodrag
								class="invisible absolute right-1.5 top-1/2 flex size-5 -translate-y-1/2 cursor-pointer items-center justify-center rounded-full text-muted-foreground outline-none transition-colors hover:bg-muted hover:text-foreground focus-visible:visible focus-visible:ring-2 focus-visible:ring-ring group-hover:visible group-focus-within:visible disabled:pointer-events-none"
								aria-label={t('dialogs.tempo_pitch.preset_delete', { name: preset.name })}
								disabled={!storageReady}
								onclick={() => deletePreset(preset.name)}
							>
								<HugeiconsIcon icon={Cancel01Icon} class="ico-turn h-3 w-3" />
							</button>
						</div>
					{/each}
					{@render card(
						t('dialogs.tempo_pitch.preset_save'),
						nothingToSave
							? t('dialogs.tempo_pitch.preset_save_none')
							: t('dialogs.tempo_pitch.preset_save_hint'),
						BookmarkAdd02Icon,
						naming,
						() => (naming = true),
						!storageReady || nothingToSave,
						true
					)}
				</div>
				{#if naming}
					<form
						class="mt-3 flex items-center gap-2"
						onsubmit={(e) => {
							e.preventDefault();
							savePreset();
						}}
					>
						<Input
							bind:value={presetName}
							class="h-9 min-w-0 flex-1"
							maxlength={PRESET_NAME_MAX}
							placeholder={t('dialogs.tempo_pitch.preset_name')}
							aria-label={t('dialogs.tempo_pitch.preset_name')}
							onkeydown={(e) => {
								// Escape here backs out of naming, not out of the whole dialog.
								if (e.key === 'Escape') {
									e.stopPropagation();
									closeNaming();
								}
							}}
							{@attach (node: HTMLElement) => node.focus()}
						/>
						<Button type="submit" size="sm" disabled={!trimmed}>
							{existing ? t('dialogs.tempo_pitch.preset_replace') : t('common.save')}
						</Button>
						<Button type="button" size="sm" variant="ghost" onclick={closeNaming}>
							{t('common.cancel')}
						</Button>
					</form>
					{#if existing}
						<p class="mt-1.5 px-1 text-xs text-muted-foreground">
							{t('dialogs.tempo_pitch.preset_duplicate')}
						</p>
					{/if}
				{/if}
				{#if !storageReady || presetError}
					<p class="mt-2 px-1 text-xs text-destructive" role="alert">
						{!storageReady ? t('dialogs.tempo_pitch.preset_load_error') : presetError}
					</p>
				{/if}
				{#if roomLocked}
					<p class="mt-2 px-1 text-xs leading-relaxed text-muted-foreground">
						{t('dialogs.tempo_pitch.preset_room_hint')}
					</p>
				{/if}
			</div>

			<div class="divide-y divide-border/60 overflow-hidden rounded-xl border bg-card">
				<div class="px-4 py-4">
					<div class="flex items-center justify-between gap-4">
						<div class="min-w-0">
							<div class="text-sm font-medium">{t('dialogs.tempo_pitch.reverb')}</div>
							<p class="mt-0.5 text-xs leading-relaxed text-muted-foreground">
								{t('dialogs.tempo_pitch.reverb_hint')}
							</p>
						</div>
						<Switch
							checked={view.reverb.enabled}
							onCheckedChange={(on) => setReverb({ enabled: on })}
							aria-label={t('dialogs.tempo_pitch.reverb')}
						/>
					</div>
					{#if view.reverb.enabled}
						<div transition:slide={{ duration: motionMs(240) }}>
						<div class="mt-4 text-xs font-medium text-muted-foreground">
							{t('dialogs.tempo_pitch.reverb_room')}
						</div>
						<div use:slideMark={{ item: '[data-state="checked"]', pull: false }} class="mt-2 [--mark-bg:color-mix(in_oklab,var(--primary)_10%,transparent)] [--mark-shadow:inset_0_0_0_1px_var(--primary)]">
						<RadioGroup.Root
							value={String(view.reverb.preset)}
							onValueChange={(v) => v && commit({ ...base, reverb: withRoom(base.reverb, Number(v)) })}
							aria-label={t('dialogs.tempo_pitch.reverb_room')}
							class="grid grid-cols-3 gap-2"
						>
							{#each ROOMS as room, i (room)}
								<RadioGroup.Item
									value={String(i + 1)}
									class="group flex cursor-pointer flex-col items-center gap-1 rounded-lg border px-1.5 py-2 text-center text-xs font-medium text-muted-foreground outline-none transition-colors hover:border-foreground/25 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring data-checked:border-transparent data-checked:text-foreground"
								>
									<span class="flex h-4 shrink-0 items-end gap-[2px]" aria-hidden="true">
										{#each TAILS[i] as height, j (j)}
											<span
												class="w-[2px] rounded-full bg-muted-foreground/35 transition-colors group-data-checked:bg-primary"
												style="height:{height}px"
											></span>
										{/each}
									</span>
									<span class="min-w-0 leading-tight">{roomName(i + 1)}</span>
								</RadioGroup.Item>
							{/each}
						</RadioGroup.Root>
					</div>

						<div class="mt-4">
							{@render valueRow(t('dialogs.tempo_pitch.reverb_amount'), `${view.reverb.wet}%`)}
							<Slider
								type="single"
								min={0}
								max={100}
								step={1}
								value={view.reverb.wet}
								onValueChange={(v) => (reverbDraft = { wet: v })}
								onValueCommit={(v) => setReverb({ wet: v })}
								aria-label={t('dialogs.tempo_pitch.reverb_amount')}
							/>
						</div>

						<button
							type="button"
							class="-mx-1 mt-4 flex cursor-pointer items-center gap-1 rounded px-1 text-xs font-medium text-muted-foreground outline-none transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
							aria-expanded={fineOpen}
							onclick={() => (fineOpen = !fineOpen)}
						>
							{t('dialogs.tempo_pitch.reverb_fine_tune')}
							<!-- icon swap via altIcon/showAlt: `icon` is frozen at mount -->
							<HugeiconsIcon
								icon={ArrowDown01Icon}
								altIcon={ArrowUp01Icon}
								showAlt={fineOpen}
								class="h-3.5 w-3.5"
							/>
						</button>
						{#if fineOpen}
							<div transition:slide={{ duration: motionMs(220) }} class="mt-3 grid gap-5 rounded-lg bg-muted/40 p-3">
								{#each FINE as control (control.key)}
									<div>
										<div class="mb-2.5 flex items-baseline justify-between gap-3">
											<span class="text-sm">
												{t(`dialogs.tempo_pitch.reverb_controls.${control.key}`)}
											</span>
											<span class="text-xs text-muted-foreground">
												{fineValue(control.key, view.reverb[control.key])}
											</span>
										</div>
										<Slider
											type="single"
											min={control.min}
											max={control.max}
											step={control.step}
											value={view.reverb[control.key]}
											onValueChange={(v) => (reverbDraft = { [control.key]: v })}
											onValueCommit={(v) =>
												setReverb({ [control.key]: control.key === 'decay' ? Math.round(v * 10) / 10 : v })}
											aria-label={t(`dialogs.tempo_pitch.reverb_controls.${control.key}`)}
										/>
										<p class="mt-1.5 text-xs leading-relaxed text-muted-foreground">
											{t(`dialogs.tempo_pitch.reverb_control_hints.${control.key}`)}
										</p>
									</div>
								{/each}
							</div>
						{/if}
					</div>
					{/if}
				</div>
			</div>
			</div>
			</div>
		</div>

		<div class="flex items-center justify-between gap-2 border-t px-6 py-4">
			<Button
				variant="ghost"
				size="sm"
				disabled={sameEffects(view, ORIGINAL)}
				onclick={() => commit(ORIGINAL)}
			>
				<HugeiconsIcon icon={ArrowTurnBackwardIcon} class="h-4 w-4" />
				{t('dialogs.tempo_pitch.reset_all')}
			</Button>
			<Button size="sm" onclick={() => (open = false)}>{t('common.done')}</Button>
		</div>
	</div>
{/if}
