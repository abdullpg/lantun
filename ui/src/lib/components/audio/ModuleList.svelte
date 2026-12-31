<script lang="ts">
	// The rack in audio order: pick, switch, move (buttons or drag by the handle), remove, add. A kind
	// may be in it more than once; the second and later carry their number.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		Add01Icon,
		ArrowDown01Icon,
		ArrowShrink02Icon,
		ArrowUp01Icon,
		AudioWave02Icon,
		DashboardSpeed01Icon,
		Delete02Icon,
		DragDropVerticalIcon,
		Activity01Icon,
		FilterIcon,
		FlashIcon,
		MagicWand01Icon,
		Mic01Icon,
		RepeatIcon,
		VolumeHighIcon,
		VolumeMute01Icon,
		HeadphonesIcon,
		Home01Icon,
		PowerIcon,
		SlidersHorizontalIcon,
		Speaker01Icon
	} from '@hugeicons/core-free-icons';
	import * as Popover from '$lib/components/ui/popover';
	import { Button } from '$lib/components/ui/button';
	import type { RackModule } from '$lib/api';
	import { KIND_GROUPS, MAX_MODULES, isHeadphone, numberOf, type Kind } from '$lib/audio/rack';
	import { t } from '$lib/i18n.svelte';

	const KIND_ICON: Record<Kind, typeof PowerIcon> = {
		equalizer: SlidersHorizontalIcon,
		bass: Speaker01Icon,
		treble: AudioWave02Icon,
		compressor: ArrowShrink02Icon,
		limiter: DashboardSpeed01Icon,
		stereo: AudioWave02Icon,
		highpass: FilterIcon,
		lowpass: FilterIcon,
		gate: VolumeMute01Icon,
		deesser: Mic01Icon,
		exciter: FlashIcon,
		bassenhancer: VolumeHighIcon,
		crystalizer: MagicWand01Icon,
		autogain: Activity01Icon,
		crossfeed: HeadphonesIcon,
		echo: RepeatIcon,
		room: Home01Icon,
		multiband: ArrowShrink02Icon,
		clipper: DashboardSpeed01Icon,
		multiclipper: DashboardSpeed01Icon
	};

	let {
		modules,
		selected,
		onSelect,
		onToggle,
		onMove,
		onRemove,
		onAdd,
		onAddHeadphone
	}: {
		modules: RackModule[];
		/** A module's id. */
		selected: string | null;
		onSelect: (id: string) => void;
		onToggle: (id: string) => void;
		onMove: (from: number, to: number) => void;
		onRemove: (id: string) => void;
		onAdd: (kind: Kind) => void;
		onAddHeadphone: () => void;
	} = $props();

	const full = $derived(modules.length >= MAX_MODULES);
	let adding = $state(false);
	let dragging = $state<string | null>(null);

	// Pointer events, not HTML drag and drop: the webview keeps that one for files.
	function drag(e: PointerEvent) {
		if (!dragging) return;
		const row = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-module-row]');
		if (!row) return;
		const from = modules.findIndex((m) => m.id === dragging);
		const to = Number(row.dataset.moduleRow);
		if (from !== to) onMove(from, to);
	}

	const icon =
		'flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted-foreground hover:bg-foreground/10 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-30';
</script>

<svelte:window onpointermove={drag} onpointerup={() => (dragging = null)} onpointercancel={() => (dragging = null)} />

<ol class="flex flex-col gap-0.5" aria-label={t('audio.chain')} data-keeps-focus>
	{#each modules as m, i (m.id)}
		{const name = $derived(isHeadphone(m) ? t('audio.modules.headphone') : `${t(`audio.modules.${m.kind}`)}${numberOf(m) > 1 ? ` ${numberOf(m)}` : ''}`)}
		<!-- Move and remove only where the pointer or focus is, so the names have room. -->
		{const extra = $derived(selected === m.id ? '' : 'hidden group-focus-within:flex group-hover:flex')}
		<li
			data-module-row={i}
			class="group flex items-center rounded-lg py-1 pr-1 {selected === m.id ? 'bg-primary/10' : 'hover:bg-foreground/5'} {dragging === m.id
				? 'ring-1 ring-primary'
				: ''}"
		>
			<!-- A pointer shortcut only: the arrow buttons are the keyboard's way. -->
			<span
				class="flex h-6 w-5 shrink-0 cursor-grab touch-none items-center justify-center text-muted-foreground/60 active:cursor-grabbing"
				data-drag={m.id}
				aria-hidden="true"
				onpointerdown={(e) => {
					if (e.button !== 0) return;
					e.preventDefault();
					dragging = m.id;
				}}
			>
				<HugeiconsIcon icon={DragDropVerticalIcon} class="h-3.5 w-3.5" />
			</span>
			<button
				type="button"
				class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 rounded-md px-1 text-left text-sm font-medium focus-visible:ring-2 focus-visible:ring-ring {m.on
					? ''
					: 'text-muted-foreground'}"
				aria-current={selected === m.id ? 'true' : undefined}
				onclick={() => onSelect(m.id)}
			>
				<HugeiconsIcon icon={isHeadphone(m) ? HeadphonesIcon : KIND_ICON[m.kind]} class="h-4 w-4 shrink-0" />
				<span class="min-w-0 leading-tight">{name}</span>
			</button>
			<button
				type="button"
				class="{icon} {m.on ? '!text-primary' : ''}"
				aria-pressed={m.on}
				aria-label={t('audio.effect_on', { name })}
				title={t('audio.effect_on', { name })}
				onclick={() => onToggle(m.id)}
			>
				<HugeiconsIcon icon={PowerIcon} class="h-4 w-4" />
			</button>
			<!-- nothing to reorder with one effect -->
			{#if modules.length > 1}
				<button
					type="button"
					class="{icon} {extra}"
					disabled={i === 0}
					aria-label={t('audio.move_up', { name })}
					title={t('audio.move_up', { name })}
					onclick={() => onMove(i, i - 1)}
				>
					<HugeiconsIcon icon={ArrowUp01Icon} class="h-4 w-4" />
				</button>
				<button
					type="button"
					class="{icon} {extra}"
					disabled={i === modules.length - 1}
					aria-label={t('audio.move_down', { name })}
					title={t('audio.move_down', { name })}
					onclick={() => onMove(i, i + 1)}
				>
					<HugeiconsIcon icon={ArrowDown01Icon} class="h-4 w-4" />
				</button>
			{/if}
			<button
				type="button"
				class="{icon} {extra} hover:!text-destructive"
				aria-label={t('audio.remove_effect', { name })}
				title={t('audio.remove_effect', { name })}
				onclick={() => onRemove(m.id)}
			>
				<HugeiconsIcon icon={Delete02Icon} class="h-4 w-4" />
			</button>
		</li>
	{/each}
</ol>

<Popover.Root bind:open={adding}>
	<Popover.Trigger disabled={full}>
		{#snippet child({ props })}
			<Button {...props} variant="outline" size="sm" class="mt-2 w-full" disabled={full}>
				<HugeiconsIcon icon={Add01Icon} class="h-4 w-4" />
				{t('audio.add_effect')}
			</Button>
		{/snippet}
	</Popover.Trigger>
	<Popover.Content class="max-h-[min(24rem,var(--bits-popover-content-available-height))] w-52 gap-0.5 overflow-y-auto p-1.5" data-keeps-focus>
		{#each KIND_GROUPS as group (group.key)}
			<p class="px-2 pb-0.5 pt-2 text-xs font-medium text-muted-foreground">{t(`audio.kind_groups.${group.key}`)}</p>
			{#each group.kinds as kind (kind)}
				<button
					type="button"
					class="flex shrink-0 cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-foreground/10 focus-visible:ring-2 focus-visible:ring-ring"
					onclick={() => {
						adding = false;
						onAdd(kind);
					}}
				>
					<HugeiconsIcon icon={KIND_ICON[kind]} class="h-4 w-4 shrink-0" />
					{t(`audio.modules.${kind}`)}
				</button>
			{/each}
			{#if group.key === 'tone'}
				<button
					type="button"
					class="flex shrink-0 cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-foreground/10 focus-visible:ring-2 focus-visible:ring-ring"
					onclick={() => {
						adding = false;
						onAddHeadphone();
					}}
				>
					<HugeiconsIcon icon={HeadphonesIcon} class="h-4 w-4 shrink-0" />
					{t('audio.modules.headphone')}
				</button>
			{/if}
		{/each}
	</Popover.Content>
</Popover.Root>
