<script lang="ts">
	// The analyzer across the top (viz.ts draws it). It draws when the feed sends something, at most
	// about 30 times a second, and runs no frame loop of its own: nothing happens while the music is
	// silent or paused, or while nobody can see it (`active`).
	import { onMount, untrack } from 'svelte';
	import { slideMark } from '$lib/motion/slidemark';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Settings01Icon, ViewOffSlashIcon } from '@hugeicons/core-free-icons';
	import * as Popover from '$lib/components/ui/popover';
	import * as Select from '$lib/components/ui/select';
	import { Slider } from '$lib/components/ui/slider';
	import ColorPicker from '$lib/components/shell/ColorPicker.svelte';
	import { Switch } from '$lib/components/ui/switch';
	import { detail, setSpectrumDetail, subscribeSpectrum, viz as s, VIZ_KEY as KEY } from '$lib/audio/spectrum.svelte';
	import { isSpectrum, level01, noPeaks, stepPeaks } from '$lib/audio/audio-eq';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { VIZ_COLORS, VIZ_FLOORS, VIZ_HEIGHT, VIZ_HIGHS, VIZ_LOWS, VIZ_STYLES, axisTicks, bandFreqs, drawViz, follower, posOf, type VizSettings } from '$lib/audio/viz';
	import { t } from '$lib/i18n.svelte';
	import { curve, type EqState } from '$lib/audio/eq-curve';

	// `eq` is the equalizer being worked on: its response is drawn over the sound, its bands as dots.
	let { active, eq = null, selected = -1, onHide }: { active: boolean; eq?: EqState | null; selected?: number; onHide: () => void } = $props();

	const response = $derived(eq ? curve({ ...eq, on: true }, 48000, 200) : null);
	// The full height is this many dB either side of 0.
	const SPAN = 24;

	function set(patch: Partial<VizSettings>) {
		Object.assign(s, patch);
		try {
			localStorage.setItem(KEY, JSON.stringify(s));
		} catch {
			// A locked store only loses the choice for the next launch.
		}
	}

	const hz = (f: number) => (f >= 1000 ? `${+(f / 1000).toFixed(f % 1000 ? 1 : 0)}k` : `${Math.round(f)}`);
	const ticks = $derived(axisTicks(s.lo, s.hi));

	let canvas: HTMLCanvasElement;
	let onScreen = $state(true);
	// dBFS per band as last received; empty before the first frame.
	let raw: number[] = [];
	let values: number[] = [];
	let peaks = noPeaks();
	const follow = follower(() => s, () => motionMs(1) === 0);
	let ink = '';
	// Where the pointer is, 0..1 across.
	let hover = $state<number | null>(null);
	let tip = $state('');

	function readout() {
		if (hover === null) return;
		const f = s.lo * (s.hi / s.lo) ** hover;
		const freqs = bandFreqs(raw.length || 31);
		let at = 0;
		for (let i = 1; i < freqs.length; i++) if (Math.abs(Math.log(freqs[i] / f)) < Math.abs(Math.log(freqs[at] / f))) at = i;
		const db = raw[at] ?? -90;
		tip = `${f >= 1000 ? `${(f / 1000).toFixed(2)} kHz` : `${Math.round(f)} Hz`} · ${db <= -90 ? '−∞' : db.toFixed(1)} dB`;
	}

	function paint() {
		const ctx = canvas?.getContext('2d');
		if (!ctx) return;
		const px = window.devicePixelRatio || 1;
		const w = Math.round(canvas.clientWidth * px);
		const h = Math.round(canvas.clientHeight * px);
		if (canvas.width !== w || canvas.height !== h) {
			canvas.width = w;
			canvas.height = h;
		}
		ctx.clearRect(0, 0, w, h);
		ink ||= getComputedStyle(canvas).color;
		const bands = values.length ? values : bandFreqs(31).map(() => 0);
		const held = s.peaks && peaks.db.length ? peaks.db.map((db) => level01(db, s.floor)) : null;
		drawViz(ctx, w, h, bands, held, s, ink, px);
		if (eq && response) overlay(ctx, w, h, px, eq);
	}

	function overlay(ctx: CanvasRenderingContext2D, w: number, h: number, px: number, eq: EqState) {
		const x = (f: number) => posOf(f, s.lo, s.hi) * w;
		const y = (db: number) => h / 2 - (Math.min(SPAN, Math.max(-SPAN, db)) / SPAN) * (h / 2 - 8 * px);
		const line = getComputedStyle(canvas).borderTopColor;
		ctx.save();
		ctx.globalAlpha = 0.35;
		ctx.strokeStyle = line;
		ctx.lineWidth = px;
		ctx.setLineDash([4 * px, 4 * px]);
		ctx.beginPath();
		ctx.moveTo(0, h / 2);
		ctx.lineTo(w, h / 2);
		ctx.stroke();
		ctx.setLineDash(eq.on ? [] : [6 * px, 5 * px]);
		ctx.globalAlpha = eq.on ? 1 : 0.45;
		ctx.lineWidth = 2 * px;
		ctx.lineJoin = 'round';
		ctx.beginPath();
		response!.freqs.forEach((f, i) => (i ? ctx.lineTo(x(f), y(response!.db[i])) : ctx.moveTo(x(f), y(response!.db[i]))));
		ctx.stroke();
		ctx.setLineDash([]);
		for (const [i, b] of eq.bands.entries()) {
			const gain = b.type === 'peak' || b.type === 'lowshelf' || b.type === 'highshelf' ? b.g : 0;
			ctx.globalAlpha = !b.on ? 0.25 : i === selected ? 1 : 0.55;
			ctx.fillStyle = line;
			ctx.beginPath();
			ctx.arc(x(b.f), y(gain), (i === selected ? 6 : 3.5) * px, 0, Math.PI * 2);
			ctx.fill();
			if (i === selected) ctx.stroke();
		}
		ctx.restore();
	}

	function receive(db: number[]) {
		if (!isSpectrum(db)) return;
		const now = performance.now();
		raw = db;
		// Silence sends one frame and then nothing, so it is drawn as it is rather than eased into.
		const silent = db.every((v) => v <= -90);
		values = follow(db, now);
		peaks = silent ? noPeaks() : stepPeaks(peaks.db.length === db.length ? peaks : noPeaks(), db, now);
		paint();
		readout();
	}

	$effect(() => {
		if (!active || !onScreen) return;
		const release = untrack(() => subscribeSpectrum(receive));
		return () => {
			release();
			raw = values = [];
			peaks = noPeaks();
			untrack(paint);
		};
	});

	// A changed look is painted at once, also while the music is paused.
	$effect(() => {
		void [response, selected, eq?.on];
		untrack(paint);
	});

	$effect(() => {
		void [s.style, s.height, s.peaks, s.color, s.custom, s.lo, s.hi, s.floor, s.grid, s.fill];
		ink = '';
		untrack(() => {
			if (raw.length) values = raw.map((v) => level01(v, s.floor));
			paint();
		});
	});

	onMount(() => {
		const ro = new ResizeObserver(paint);
		ro.observe(canvas);
		const io = new IntersectionObserver(([e]) => (onScreen = e.isIntersecting));
		io.observe(canvas);
		// A theme or accent change rewrites <html>'s attributes: read the colour again.
		const mo = new MutationObserver(() => {
			ink = '';
			paint();
		});
		mo.observe(document.documentElement, { attributes: true });
		return () => {
			ro.disconnect();
			io.disconnect();
			mo.disconnect();
		};
	});

	const chip = (on: boolean) =>
		`cursor-pointer rounded-md border px-2 py-1 text-xs font-medium ${on ? 'border-primary bg-primary/10 text-foreground' : 'text-muted-foreground hover:text-foreground'}`;
</script>

<div class="@container relative shrink-0 border-b bg-card">
	<div
		class="relative"
		role="presentation"
		onpointermove={(e) => {
			const box = e.currentTarget.getBoundingClientRect();
			hover = Math.min(1, Math.max(0, (e.clientX - box.left) / box.width));
			readout();
		}}
		onpointerleave={() => (hover = null)}
	>
		<canvas
			bind:this={canvas}
			class="block w-full {s.color === 'accent' ? 'text-primary' : 'text-foreground'}"
			style="border-color:var(--foreground);height:{s.height}px;{s.color === 'custom' ? `color:${s.custom}` : ''}"
			aria-hidden="true"
		></canvas>
		{#if hover !== null}
			<span class="pointer-events-none absolute inset-y-0 w-px bg-foreground/30" style="left:{hover * 100}%"></span>
			<span
				class="pointer-events-none absolute top-1 whitespace-nowrap rounded-md border bg-popover px-1.5 py-0.5 text-[11px] tabular-nums text-popover-foreground {hover > 0.6
					? '-translate-x-[calc(100%+6px)]'
					: 'translate-x-1.5'}"
				style="left:{hover * 100}%">{tip}</span
			>
		{/if}
	</div>
	<div class="relative mx-1 h-5 border-t text-[10px] leading-5 tabular-nums text-muted-foreground" aria-hidden="true">
		{#each ticks as f, i (f)}
			<!-- Every other label gives way in a narrow window. -->
			<span
				class="absolute {i % 2 ? 'hidden @2xl:inline' : ''} {i === 0 ? '' : posOf(f, s.lo, s.hi) > 0.97 ? '-translate-x-full' : '-translate-x-1/2'}"
				style="left:{posOf(f, s.lo, s.hi) * 100}%">{hz(f)}</span
			>
		{/each}
	</div>
	<button
		type="button"
		class="absolute right-11 top-2 flex size-7 cursor-pointer items-center justify-center rounded-md border bg-card text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
		aria-label={t('audio.hide_spectrum')}
		title={t('audio.hide_spectrum')}
		onclick={onHide}
	>
		<HugeiconsIcon icon={ViewOffSlashIcon} class="h-4 w-4" />
	</button>
	<Popover.Root>
		<Popover.Trigger
			class="absolute right-2 top-2 flex size-7 cursor-pointer items-center justify-center rounded-md border bg-card text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
			aria-label={t('audio.viz.settings')}
			title={t('audio.viz.settings')}
		>
			<HugeiconsIcon icon={Settings01Icon} class="ico-gear h-4 w-4" />
		</Popover.Trigger>
		<Popover.Content align="end" class="max-h-[var(--bits-popover-content-available-height)] w-72 gap-3 overflow-y-auto" data-keeps-focus>
			<div class="flex flex-col gap-1">
				<span class="text-xs font-medium text-muted-foreground">{t('audio.viz.style')}</span>
				<div use:slideMark data-chips class="flex flex-wrap gap-1 [--mark-bg:color-mix(in_oklab,var(--primary)_16%,transparent)] [--mark-shadow:inset_0_0_0_1px_var(--primary)]" role="group" aria-label={t('audio.viz.style')}>
					{#each VIZ_STYLES as style (style)}
						<button type="button" class={chip(s.style === style)} aria-pressed={s.style === style} onclick={() => set({ style })}>
							{t(`audio.viz.styles.${style}`)}
						</button>
					{/each}
				</div>
			</div>
			<div class="flex flex-col gap-2">
				<span class="flex justify-between text-xs font-medium text-muted-foreground">
					{t('audio.viz.height')}<span class="tabular-nums">{s.height} px</span>
				</span>
				<Slider
					type="single"
					value={s.height}
					min={VIZ_HEIGHT.min}
					max={VIZ_HEIGHT.max}
					step={8}
					thumbLabel={t('audio.viz.height')}
					onValueChange={(height: number) => set({ height })}
				/>
			</div>
			<div class="flex flex-col gap-2">
				<span class="flex justify-between text-xs font-medium text-muted-foreground">
					{t('audio.viz.smooth')}<span class="tabular-nums">{Math.round(s.smooth * 100)}%</span>
				</span>
				<Slider
					type="single"
					value={s.smooth}
					min={0}
					max={1}
					step={0.05}
					thumbLabel={t('audio.viz.smooth')}
					onValueChange={(smooth: number) => set({ smooth })}
				/>
			</div>
			<div class="flex flex-col gap-1">
				<span class="text-xs font-medium text-muted-foreground">{t('audio.viz.detail')}</span>
				<div use:slideMark data-chips class="flex flex-wrap gap-1 [--mark-bg:color-mix(in_oklab,var(--primary)_16%,transparent)] [--mark-shadow:inset_0_0_0_1px_var(--primary)]" role="group" aria-label={t('audio.viz.detail')}>
					{#each [false, true] as fine (fine)}
						<button type="button" class={chip(detail.fine === fine)} aria-pressed={detail.fine === fine} onclick={() => setSpectrumDetail(fine)}>
							{t(fine ? 'audio.viz.fine' : 'audio.viz.coarse')}
						</button>
					{/each}
				</div>
				<p class="text-xs text-muted-foreground">{t('audio.viz.detail_hint')}</p>
			</div>
			<div class="flex items-center justify-between gap-2 text-xs font-medium">
				<span class="text-muted-foreground">{t('audio.viz.floor')}</span>
				<div use:slideMark data-chips class="flex gap-1 [--mark-bg:color-mix(in_oklab,var(--primary)_16%,transparent)] [--mark-shadow:inset_0_0_0_1px_var(--primary)]" role="group" aria-label={t('audio.viz.floor')}>
					{#each VIZ_FLOORS as floor (floor)}
						<button type="button" class={chip(s.floor === floor)} aria-pressed={s.floor === floor} onclick={() => set({ floor })}>{floor} dB</button>
					{/each}
				</div>
			</div>
			<div class="flex flex-col gap-2">
				<span class="flex justify-between text-xs font-medium text-muted-foreground">
					{t('audio.viz.fill')}<span class="tabular-nums">{Math.round(s.fill * 100)}%</span>
				</span>
				<Slider type="single" value={s.fill} min={0} max={1} step={0.02} thumbLabel={t('audio.viz.fill')} onValueChange={(fill: number) => set({ fill })} />
			</div>
			<label class="flex cursor-pointer items-center justify-between text-xs font-medium">
				{t('audio.viz.grid')}
				<Switch size="sm" checked={s.grid} onCheckedChange={(grid) => set({ grid })} />
			</label>
			<label class="flex cursor-pointer items-center justify-between text-xs font-medium">
				{t('audio.viz.peaks')}
				<Switch size="sm" checked={s.peaks} onCheckedChange={(peaks) => set({ peaks })} />
			</label>
			<div class="flex flex-col gap-1">
				<span class="text-xs font-medium text-muted-foreground">{t('audio.viz.color')}</span>
				<div class="flex flex-wrap items-center gap-1" role="group" aria-label={t('audio.viz.color')}>
					{#each VIZ_COLORS as color (color)}
						<button type="button" class={chip(s.color === color)} aria-pressed={s.color === color} onclick={() => set({ color })}>
							{t(`audio.viz.colors.${color}`)}
						</button>
					{/each}
					{#if s.color === 'custom'}
						<Popover.Root>
							<Popover.Trigger
								class="h-7 w-9 cursor-pointer rounded-md ring-1 ring-foreground/20"
								style="background:{s.custom}"
								aria-label={t('audio.viz.colors.custom')}
							/>
							<Popover.Content side="bottom" align="end" class="w-auto p-3">
								<ColorPicker value={s.custom} oninput={(custom) => set({ custom })} onchange={(custom) => set({ custom })} />
							</Popover.Content>
						</Popover.Root>
					{/if}
				</div>
			</div>
			<div class="flex items-center justify-between gap-2 text-xs font-medium">
				<span class="text-muted-foreground">{t('audio.viz.range')}</span>
				<div class="flex items-center gap-1">
					{#each [['lo', VIZ_LOWS, 'audio.viz.low'], ['hi', VIZ_HIGHS, 'audio.viz.high']] as const as [key, list, label] (key)}
						<Select.Root type="single" value={String(s[key])} onValueChange={(v) => set({ [key]: Number(v) })}>
							<Select.Trigger size="sm" class="w-20" aria-label={t(label)}>{hz(s[key])}</Select.Trigger>
							<Select.Content>
								{#each list as f (f)}
									<Select.Item value={String(f)} label={hz(f)} />
								{/each}
							</Select.Content>
						</Select.Root>
					{/each}
				</div>
			</div>
		</Popover.Content>
	</Popover.Root>
</div>
