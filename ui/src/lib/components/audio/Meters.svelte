<script lang="ts">
	import { onMount, type Snippet } from 'svelte';
	import * as api from '$lib/api';
	import type { MeterLevels } from '$lib/api';
	import { Glide, paintOf, prepare, type Paint } from './meterdraw';
	import { toast } from '$lib/player/player.svelte';
	import { t, type TranslationKey } from '$lib/i18n.svelte';
	import { anim, redrawGap } from '$lib/audio/spectrum.svelte';

	let { active, detail, gain }: { active: boolean; detail: boolean; gain: Snippet<['preamp' | 'out']> } = $props();

	const FLOOR = -60;
	const SIDES = [
		{ key: 'input', gain: 'preamp' },
		{ key: 'output', gain: 'out' }
	] as const;
	const quiet = (): MeterLevels => ({ peak: [-90, -90], rms: [-90, -90] });
	const still = () => ({ input: quiet(), output: quiet(), loudness: null as number[] | null });

	let mounted = true;
	let levels = still();
	let read = still();
	let clipped = $state({ input: [false, false], output: [false, false] });
	let hot = $state({ input: [false, false], output: [false, false] });
	const cool: Record<string, ReturnType<typeof setTimeout>> = {};
	function clip(key: 'input' | 'output', ch: number) {
		if (!mounted) return;
		clipped[key][ch] = hot[key][ch] = true;
		clearTimeout(cool[key + ch]);
		cool[key + ch] = setTimeout(() => {
			if (!mounted) return;
			hot[key][ch] = false;
			draw();
		}, 2000);
	}
	let said = $state.raw(still());

	const pct = (db: number) => Math.min(1, Math.max(0, 1 - db / FLOOR));
	// -90 is `quiet()`, no reading yet: the same dash the loudness rows show.
	const whole = (db: number) => (db <= -90 ? '–' : db <= FLOOR ? '−∞' : Math.round(db).toString().replace('-', '−'));
	const one = (v: number, floor = -70) => (v <= floor ? '−∞' : v.toFixed(1).replace('-', '−'));

	// `mark`: the level worth aiming at or staying under, ticked on the bar.
	const ROWS = [
		{ key: 'momentary', at: 0, lo: -60, hi: 0, unit: 'LUFS', mark: -14 },
		{ key: 'shortterm', at: 1, lo: -60, hi: 0, unit: 'LUFS', mark: -14 },
		{ key: 'integrated', at: 2, lo: -60, hi: 0, unit: 'LUFS', mark: -14 },
		{ key: 'range', at: 3, lo: 0, hi: 30, unit: 'LU', mark: null },
		{ key: 'tp_left', at: 4, lo: -60, hi: 3, unit: 'dBTP', mark: 0 },
		{ key: 'tp_right', at: 5, lo: -60, hi: 3, unit: 'dBTP', mark: 0 }
	] as const;

	let metersRoot: HTMLDivElement | undefined = $state();
	let boxes: Record<string, HTMLCanvasElement> = $state({});
	let rows: HTMLCanvasElement | undefined = $state();
	let paint: Paint | null = null;
	const boxText: Record<string, Glide> = {};
	const rowText = ROWS.map(() => new Glide());

	function bar(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
		ctx.beginPath();
		ctx.roundRect(x, y, w, h, r);
		ctx.fill();
	}

	function draw() {
		if (!mounted) return;
		const now = performance.now();
		const first = boxes['input0'];
		if (!first) return;
		paint ??= paintOf(first);
		const { muted, ink, accent, clip, font } = paint;
		for (const { key } of SIDES) {
			for (const ch of [0, 1]) {
				const g = prepare(boxes[`${key}${ch}`]);
				if (!g) continue;
				const { ctx, w, h } = g;
				ctx.save();
				ctx.beginPath();
				ctx.roundRect(0, 0, w, h, 6);
				ctx.clip();
				ctx.fillStyle = muted;
				ctx.fillRect(0, 0, w, h);
				const rms = pct(levels[key].rms[ch]) * h;
				ctx.fillStyle = accent;
				ctx.globalAlpha = 0.35;
				ctx.fillRect(0, h - rms, w, rms);
				ctx.globalAlpha = 1;
				const peak = levels[key].peak[ch];
				if (peak > FLOOR) ctx.fillRect(0, Math.min(h - 2, (1 - pct(peak)) * h), w, 2);
				if (clipped[key][ch]) {
					ctx.fillStyle = hot[key][ch] ? clip : ink;
					ctx.globalAlpha = hot[key][ch] ? 1 : 0.3;
					ctx.fillRect(0, 0, w, 4);
					ctx.globalAlpha = 1;
				}
				ctx.fillStyle = ink;
				ctx.font = `600 14px ${font}`;
				ctx.textAlign = 'center';
				ctx.textBaseline = 'middle';
				const number = (boxText[`${key}${ch}`] ??= new Glide()).to(read[key].peak[ch], FLOOR, now);
				ctx.fillText(whole(number), w / 2, h / 2);
				ctx.restore();
			}
		}
		const g = prepare(rows);
		if (!g) return;
		const { ctx, w, h } = g;
		const columns = w >= 440 ? 2 : 1;
		const perColumn = ROWS.length / columns;
		const gap = 40;
		const cell = (w - (columns - 1) * gap) / columns;
		ctx.font = `500 12px ${font}`;
		ctx.textBaseline = 'middle';
		if (columns === 2) {
			// keeps "LUFS" of one column from reading as one word with the next one's label
			ctx.fillStyle = ink;
			ctx.globalAlpha = 0.15;
			ctx.fillRect(cell + gap / 2, 4, 1, h - 8);
			ctx.globalAlpha = 1;
		}
		ROWS.forEach((row, i) => {
			const x = (i % columns) * (cell + gap);
			const y = (Math.floor(i / columns) + 0.5) * (h / perColumn);
			const value = levels.loudness?.[row.at];
			ctx.textAlign = 'left';
			ctx.fillStyle = ink;
			ctx.globalAlpha = 0.65;
			ctx.fillText(t(`audio.meters.${row.key}` as TranslationKey), x, y);
			ctx.globalAlpha = 1;
			const from = x + 82;
			const span = Math.max(0, cell - 82 - 88);
			ctx.fillStyle = muted;
			bar(ctx, from, y - 4, span, 8, 3);
			const filled = value === undefined ? 0 : Math.min(1, Math.max(0, (value - row.lo) / (row.hi - row.lo))) * span;
			ctx.fillStyle = accent;
			if (filled > 1) bar(ctx, from, y - 4, filled, 8, 3);
			ctx.fillStyle = ink;
			if (row.mark !== null && span > 0) {
				ctx.globalAlpha = 0.5;
				ctx.fillRect(from + ((row.mark - row.lo) / (row.hi - row.lo)) * span, y - 6, 1, 12);
				ctx.globalAlpha = 1;
			}
			ctx.textAlign = 'right';
			const quietest = row.at === 3 ? -1 : -70;
			const shown = read.loudness ? one(rowText[i].to(read.loudness[row.at], quietest, now), quietest) : '–';
			ctx.fillText(shown, x + cell - 36, y);
			ctx.textAlign = 'left';
			ctx.globalAlpha = 0.65;
			ctx.fillText(row.unit, x + cell - 32, y);
			ctx.globalAlpha = 1;
		});
	}

	let switching = Promise.resolve();
	const turn = (on: boolean) => {
		switching = switching.then(() => api.setMeters(on).catch((e) => void (on && mounted && toast.error(String(e)))));
	};

	$effect(() => {
		if (!active || !anim.rate) return;
		let alive = true;
		let drawn = 0;
		let written = 0;
		let spoken = 0;
		const unlisten = api.onMeters((m) => {
			if (!alive || !mounted) return;
			for (const { key } of SIDES) for (const ch of [0, 1]) if (m[key].peak[ch] >= -0.05) clip(key, ch);
			const now = performance.now();
			if (now - drawn < redrawGap()) return;
			drawn = now;
			levels = { ...m, loudness: m.loudness ?? null };
			if (now - written >= 250) {
				written = now;
				read = levels;
			}
			if (now - spoken >= 1000) {
				spoken = now;
				said = levels;
			}
			draw();
		});
		turn(true);
		return () => {
			alive = false;
			turn(false);
			unlisten.then((stop) => stop()).catch(() => {});
			levels = read = still();
			said = still();
			draw();
		};
	});

	$effect(() => {
		void [detail, rows];
		draw();
	});
	onMount(() => {
		mounted = true;
		const resizeRedraw = () => {
			paint = null;
			draw();
		};
		const themeRedraw = () => {
			const first = boxes['input0'];
			if (!first) return;
			const next = paintOf(first);
			if (
				paint &&
				paint.muted === next.muted &&
				paint.ink === next.ink &&
				paint.accent === next.accent &&
				paint.clip === next.clip &&
				paint.font === next.font
			)
				return;
			paint = next;
			draw();
		};
		const resize = new ResizeObserver(resizeRedraw);
		if (metersRoot) resize.observe(metersRoot);
		const theme = new MutationObserver(themeRedraw);
		theme.observe(document.documentElement, { attributes: true });
		return () => {
			mounted = false;
			resize.disconnect();
			theme.disconnect();
			for (const timer of Object.values(cool)) clearTimeout(timer);
		};
	});
</script>

<div bind:this={metersRoot} class="flex flex-wrap items-stretch gap-3" data-meters>
	{#each SIDES as side (side.key)}
		{const name = $derived(t(`audio.meters.${side.key}`))}
		<div class="flex items-center gap-2 rounded-xl border bg-card px-3 py-2" role="group" aria-label={name}>
			{@render gain(side.gain)}
			{#each ['L', 'R'] as letter, ch (letter)}
				<div class="flex flex-col items-center gap-0.5">
					<button
						type="button"
						class="h-16 w-11 cursor-pointer rounded-md focus-visible:ring-2 focus-visible:ring-ring {hot[side.key][ch]
							? 'ring-2 ring-destructive'
							: clipped[side.key][ch]
								? 'ring-1 ring-foreground/25'
								: ''}"
						aria-label="{t(clipped[side.key][ch] ? 'audio.meters.clipped' : 'audio.meters.no_clip', { name: `${name} ${letter}` })}: {whole(said[side.key].peak[ch])} dB"
						title={clipped[side.key][ch] ? t('audio.meters.reset_clip') : `${name} ${letter}`}
						onclick={() => {
							clearTimeout(cool[side.key + ch]);
							clipped[side.key][ch] = false;
							hot[side.key][ch] = false;
							draw();
						}}
					>
						<canvas bind:this={boxes[`${side.key}${ch}`]} class="meter block h-full w-full text-foreground" aria-hidden="true"></canvas>
					</button>
					<span class="text-[10px] {hot[side.key][ch] ? 'font-bold text-destructive' : 'text-muted-foreground'}" aria-hidden="true">{clipped[side.key][ch] ? 'CLIP' : letter}</span>
				</div>
			{/each}
		</div>
	{/each}

	{#if detail}
		<div
			class="relative min-h-24 min-w-[20rem] flex-1 rounded-xl border bg-card"
			role="img"
			aria-label={ROWS.map((r) => `${t(`audio.meters.${r.key}` as TranslationKey)} ${said.loudness ? one(said.loudness[r.at]) : '–'} ${r.unit}`).join(', ')}
		>
			<canvas bind:this={rows} class="absolute inset-x-3 inset-y-2 h-[calc(100%-1rem)] w-[calc(100%-1.5rem)] text-foreground"></canvas>
		</div>
	{/if}
</div>

<style>
	.meter {
		border-color: var(--muted);
		outline-color: var(--primary);
		caret-color: var(--destructive);
	}
</style>
