<script lang="ts">
	// The analyzer across the top (viz.ts draws it). At most 30 frames a second, and no frame at all
	// once the picture has settled, or while nobody can see it (`active`).
	import { onMount } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Settings01Icon } from '@hugeicons/core-free-icons';
	import * as Popover from '$lib/components/ui/popover';
	import * as Select from '$lib/components/ui/select';
	import { Slider } from '$lib/components/ui/slider';
	import { Switch } from '$lib/components/ui/switch';
	import { subscribeSpectrum } from '$lib/spectrum.svelte';
	import { isSpectrum, level01, noPeaks, stepPeaks } from '$lib/audio-eq';
	import { FRAME } from '$lib/ballistics';
	import { motionMs } from '$lib/theme.svelte';
	import { ISO_31 } from '$lib/eq-curve';
	import { VIZ_COLORS, VIZ_HEIGHT, VIZ_HIGHS, VIZ_LOWS, VIZ_STYLES, drawViz, ease, posOf, readViz, type VizSettings } from '$lib/viz';
	import { t } from '$lib/i18n.svelte';

	let { active }: { active: boolean } = $props();

	const KEY = 'limusic:audio-viz';
	let s = $state(readViz(localStorage.getItem(KEY)));
	function set(patch: Partial<VizSettings>) {
		Object.assign(s, patch);
		try {
			localStorage.setItem(KEY, JSON.stringify(s));
		} catch {
			// A locked store only loses the choice for the next launch.
		}
	}

	const TICKS = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];
	const hz = (f: number) => (f >= 1000 ? `${f / 1000}k` : `${f}`);
	const ticks = $derived(TICKS.filter((f) => f >= s.lo && f <= s.hi));

	let canvas: HTMLCanvasElement;
	const silent = () => ISO_31.map(() => 0);
	let raw: number[] = ISO_31.map(() => -90);
	let values = silent();
	let peaks = noPeaks();
	let frame = 0;
	let last = 0;
	let ink = '';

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
		const held = s.peaks && peaks.db.length ? peaks.db.map(level01) : null;
		drawViz(ctx, w, h, values, held, s, ink, px);
	}

	function tick(now: number) {
		if (last && now - last < FRAME) {
			frame = requestAnimationFrame(tick);
			return;
		}
		const dt = last ? Math.min(100, now - last) : 33;
		last = now;
		const target = raw.map(level01);
		let moving = false;
		// Motion off: each reading as it is, nothing in between.
		if (motionMs(1) === 0) values = target;
		else ({ values, moving } = ease(values, target, dt, s.smooth));
		if (peaks.db.length) {
			peaks = stepPeaks(peaks, raw, performance.now());
			if (s.peaks && motionMs(1) !== 0) moving ||= peaks.db.some((db, i) => db > Math.max(-90, raw[i]) + 0.1);
		}
		paint();
		frame = moving ? requestAnimationFrame(tick) : 0;
		if (!moving) last = 0;
	}
	const kick = () => {
		if (!frame && active) frame = requestAnimationFrame(tick);
	};

	$effect(() => {
		if (!active) return;
		const release = subscribeSpectrum((levels) => {
			if (!isSpectrum(levels)) return;
			// The same reading again (pause, silence) draws nothing new.
			if (levels.every((v, i) => v === raw[i])) return;
			raw = levels;
			peaks = stepPeaks(peaks, levels, performance.now());
			kick();
		});
		kick();
		return () => {
			release();
			cancelAnimationFrame(frame);
			frame = last = 0;
			raw = raw.map(() => -90);
			values = silent();
			peaks = noPeaks();
		};
	});

	// A changed look is painted at once, also while the music is paused.
	$effect(() => {
		void [s.style, s.height, s.peaks, s.color, s.custom, s.lo, s.hi];
		ink = '';
		kick();
	});

	onMount(() => {
		const ro = new ResizeObserver(kick);
		ro.observe(canvas);
		// A theme or accent change rewrites <html>'s attributes: read the colour again.
		const mo = new MutationObserver(() => {
			ink = '';
			kick();
		});
		mo.observe(document.documentElement, { attributes: true });
		return () => {
			ro.disconnect();
			mo.disconnect();
			cancelAnimationFrame(frame);
		};
	});

	const chip = (on: boolean) =>
		`cursor-pointer rounded-md border px-2 py-1 text-xs font-medium ${on ? 'border-primary bg-primary/10 text-foreground' : 'text-muted-foreground hover:text-foreground'}`;
</script>

<div class="relative shrink-0 border-b bg-card">
	<canvas
		bind:this={canvas}
		class="block w-full {s.color === 'accent' ? 'text-primary' : 'text-foreground'}"
		style="height:{s.height}px;{s.color === 'custom' ? `color:${s.custom}` : ''}"
		aria-hidden="true"
	></canvas>
	<div class="relative mx-1 h-5 border-t text-[10px] leading-5 tabular-nums text-muted-foreground" aria-hidden="true">
		{#each ticks as f, i (f)}
			<span
				class="absolute {i === 0 ? '' : posOf(f, s.lo, s.hi) > 0.97 ? '-translate-x-full' : '-translate-x-1/2'}"
				style="left:{posOf(f, s.lo, s.hi) * 100}%">{hz(f)}</span
			>
		{/each}
	</div>
	<Popover.Root>
		<Popover.Trigger
			class="absolute right-2 top-2 flex size-7 cursor-pointer items-center justify-center rounded-md border bg-card text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
			aria-label={t('audio.viz.settings')}
			title={t('audio.viz.settings')}
		>
			<HugeiconsIcon icon={Settings01Icon} class="h-4 w-4" />
		</Popover.Trigger>
		<Popover.Content align="end" class="w-72 gap-3" data-keeps-focus>
			<div class="flex flex-col gap-1">
				<span class="text-xs font-medium text-muted-foreground">{t('audio.viz.style')}</span>
				<div class="flex flex-wrap gap-1" role="group" aria-label={t('audio.viz.style')}>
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
						<input
							type="color"
							class="h-7 w-9 cursor-pointer bg-transparent"
							value={s.custom}
							aria-label={t('audio.viz.colors.custom')}
							oninput={(e) => set({ custom: e.currentTarget.value })}
						/>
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
