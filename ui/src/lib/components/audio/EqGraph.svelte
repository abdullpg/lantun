<script lang="ts">
	// The analyzer, the response curve and one draggable <button> per band. The canvas is redrawn only
	// when a parameter changes or levels arrive (one coalesced frame, no loop of its own), and not at
	// all while nobody can see it (see Visualizer.svelte). Fills the height it is given.
	import { onMount, tick } from 'svelte';
	import { subscribeSpectrum, viz } from '$lib/spectrum.svelte';
	import { view } from '$lib/video.svelte';
	import { scrolling } from '$lib/scrolling';
	import { np } from '$lib/player.svelte';
	import { t } from '$lib/i18n.svelte';
	import { bandColor, EQ_LIMITS, curve, dbToY, fmtDb, fmtFreq, freqToX, xToFreq, yToDb, type EqBand, type EqState } from '$lib/eq-curve';
	import { isSpectrum, level01, noPeaks, stepPeaks } from '$lib/audio-eq';
	import { bandFreqs, follower } from '$lib/viz';
	import { motionMs } from '$lib/theme.svelte';

	let {
		eq,
		selected = $bindable(),
		onEdit,
		onAdd,
		onRemove
	}: {
		eq: EqState;
		selected: number;
		onEdit: (i: number, patch: Partial<EqBand>) => void;
		onAdd: (f: number, g: number) => void;
		onRemove: (i: number) => void;
	} = $props();

	const RANGE = EQ_LIMITS.gMax;
	const DB_LINES = [24, 18, 12, 6, 0, -6, -12, -18, -24];
	const DB_LABELS = [24, 12, 0, -12, -24];
	const F_LINES = [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000];
	const label = (f: number) => (f >= 1000 ? `${f / 1000}k` : `${f}`);

	const parametric = $derived(eq.mode === 'parametric');
	const hasGain = (b: EqBand) => b.type === 'peak' || b.type === 'lowshelf' || b.type === 'highshelf';
	// Drawn as if switched on: a bypassed curve is shown dashed, so A/B keeps its shape in sight.
	const response = $derived(curve({ ...eq, on: true }, 48000, 256).db);

	let plot: HTMLDivElement;
	let canvas: HTMLCanvasElement;
	let nodes = $state<HTMLButtonElement[]>([]);
	let pageVisible = $state(false);
	let levels: number[] = [];
	let peaks = noPeaks();
	const follow = follower(() => viz, () => motionMs(1) === 0);
	let frame = 0;
	let ink: { fg: string; accent: string } | null = null;

	const draw = () => {
		frame = 0;
		const ctx = canvas?.getContext('2d');
		if (!ctx) return;
		const dpr = window.devicePixelRatio || 1;
		const w = Math.round(canvas.clientWidth * dpr);
		const h = Math.round(canvas.clientHeight * dpr);
		if (canvas.width !== w || canvas.height !== h) {
			canvas.width = w;
			canvas.height = h;
		}
		if (!ink) {
			const css = getComputedStyle(canvas);
			ink = { fg: css.borderTopColor, accent: css.color };
		}
		ctx.clearRect(0, 0, w, h);

		const line = Math.max(1, Math.round(dpr));
		ctx.fillStyle = ink.fg;
		for (const db of DB_LINES) {
			ctx.globalAlpha = db === 0 ? 0.28 : 0.08;
			ctx.fillRect(0, Math.min(h - line, Math.round(dbToY(db, h, RANGE))), w, line);
		}
		ctx.globalAlpha = 0.08;
		for (const f of F_LINES) ctx.fillRect(Math.min(w - line, Math.round(freqToX(f, w))), 0, line, h);

		if (levels.length) {
			const bar = Math.min(8 * dpr, Math.max(2 * dpr, (w / levels.length) * 0.3));
			for (const [i, f] of bandFreqs(levels.length).entries()) {
				const x = Math.round(freqToX(f, w) - bar / 2);
				const bh = levels[i] * h;
				ctx.globalAlpha = 0.16;
				ctx.fillRect(x, h - bh, bar, bh);
				const peak = level01(peaks.db[i], viz.floor);
				if (peak > 0) {
					ctx.globalAlpha = 0.45;
					ctx.fillRect(x, Math.round((1 - peak) * h), bar, 2 * line);
				}
			}
		}

		ctx.globalAlpha = eq.on ? 1 : 0.45;
		ctx.strokeStyle = eq.on ? ink.accent : ink.fg;
		ctx.lineWidth = 2 * dpr;
		ctx.lineJoin = 'round';
		ctx.setLineDash(eq.on ? [] : [6 * dpr, 5 * dpr]);
		ctx.beginPath();
		response.forEach((db, i) => {
			const x = (i / (response.length - 1)) * w;
			// Past the range the curve runs along the edge.
			const y = Math.min(h - dpr, Math.max(dpr, dbToY(db, h, RANGE)));
			if (i) ctx.lineTo(x, y);
			else ctx.moveTo(x, y);
		});
		ctx.stroke();
		ctx.setLineDash([]);
		ctx.globalAlpha = 1;
	};
	const redraw = () => {
		if (!frame && pageVisible) frame = requestAnimationFrame(draw);
	};

	const onLevels = (next: number[]) => {
		if (!isSpectrum(next)) return;
		levels = follow(next);
		// A change of detail changes what each index means.
		peaks = stepPeaks(peaks.db.length === next.length ? peaks : noPeaks(), next, performance.now());
		if (!scrolling()) redraw();
	};

	$effect(() => {
		const onVisibility = () => (pageVisible = view.visible && document.visibilityState === 'visible');
		document.addEventListener('visibilitychange', onVisibility);
		onVisibility();
		return () => document.removeEventListener('visibilitychange', onVisibility);
	});

	// Not behind the full player either: it covers the page.
	$effect(() => {
		if (!pageVisible || np.open) return;
		const release = subscribeSpectrum(onLevels);
		return () => {
			release();
			levels = [];
			peaks = noPeaks();
			redraw();
		};
	});

	$effect(() => {
		void response;
		void eq.on;
		void pageVisible;
		redraw();
	});

	onMount(() => {
		const ro = new ResizeObserver(redraw);
		ro.observe(canvas);
		// A theme or accent change rewrites <html>'s attributes: read the colours again.
		const mo = new MutationObserver(() => {
			ink = null;
			redraw();
		});
		mo.observe(document.documentElement, { attributes: true });
		return () => {
			ro.disconnect();
			mo.disconnect();
			cancelAnimationFrame(frame);
			frame = 0;
		};
	});

	const round = (v: number, step: number) => Math.round(v / step) * step;
	const hz = (f: number) => (f < 100 ? +f.toFixed(1) : Math.round(f));

	let dragging: number | null = null;
	function down(e: PointerEvent, i: number) {
		if (e.button !== 0) return;
		e.preventDefault();
		const el = e.currentTarget as HTMLButtonElement;
		el.focus({ preventScroll: true });
		el.setPointerCapture(e.pointerId);
		selected = dragging = i;
	}
	function move(e: PointerEvent, i: number) {
		if (dragging !== i) return;
		const r = plot.getBoundingClientRect();
		const patch: Partial<EqBand> = {};
		// A graphic equalizer keeps its centres: only the gain moves.
		if (parametric) patch.f = hz(xToFreq(e.clientX - r.left, r.width));
		if (hasGain(eq.bands[i])) patch.g = +round(yToDb(e.clientY - r.top, r.height, RANGE), 0.1).toFixed(1);
		onEdit(i, patch);
	}

	async function remove(i: number) {
		onRemove(i);
		await tick();
		nodes[Math.min(i, eq.bands.length - 1)]?.focus();
	}

	const scaleQ = (i: number, by: number) => onEdit(i, { q: +(eq.bands[i].q * by).toFixed(2) });

	function key(e: KeyboardEvent, i: number) {
		if (e.ctrlKey || e.metaKey || e.altKey) return;
		const b = eq.bands[i];
		const n = e.shiftKey ? 5 : 1;
		const up = e.key === 'ArrowUp' ? 1 : e.key === 'ArrowDown' ? -1 : 0;
		const right = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
		// `code`, not `key`: Shift turns [ into {.
		const q = e.code === 'BracketRight' ? 1 : e.code === 'BracketLeft' ? -1 : 0;
		if (up) {
			if (hasGain(b)) onEdit(i, { g: +(b.g + up * 0.5 * n).toFixed(1) });
		} else if (right) {
			if (parametric) onEdit(i, { f: hz(b.f * 2 ** ((right * n) / 12)) });
		} else if (q) {
			if (parametric) scaleQ(i, 1.1 ** (q * n));
		} else if (parametric && (e.key === 'Delete' || e.key === 'Backspace')) {
			remove(i);
		} else return;
		// Also tells the app's shortcuts (seek, volume) that the key is taken.
		e.preventDefault();
	}

	function wheel(e: WheelEvent, i: number) {
		if (!parametric || !e.deltaY) return;
		e.preventDefault();
		scaleQ(i, e.deltaY < 0 ? 1.1 : 1 / 1.1);
	}

	function addAt(e: MouseEvent) {
		if (!parametric || e.target !== e.currentTarget) return;
		const r = plot.getBoundingClientRect();
		onAdd(hz(xToFreq(e.clientX - r.left, r.width)), +yToDb(e.clientY - r.top, r.height, RANGE).toFixed(1));
	}

	const shown = $derived(eq.bands[selected]);
</script>

<div class="flex min-h-0 flex-1 flex-col rounded-xl border bg-card p-3">
	<div class="mb-2 flex min-h-4 flex-wrap justify-between gap-x-4 pl-9 pr-3 text-xs text-muted-foreground">
		<span>{parametric ? t('audio.hint_parametric') : t('audio.hint_graphic')}</span>
		{#if shown}
			<span class="tabular-nums text-foreground">
				{fmtFreq(shown.f)} · {hasGain(shown) ? fmtDb(shown.g) : t(`audio.types.${shown.type}`)} · Q {shown.q.toFixed(2)}
			</span>
		{/if}
	</div>

	<div class="flex min-h-0 flex-1">
		<div class="relative w-9 shrink-0 text-[10px] tabular-nums text-muted-foreground" aria-hidden="true">
			{#each DB_LABELS as db (db)}
				<span class="absolute right-2.5 -translate-y-1/2" style="top:{dbToY(db, 100, RANGE)}%">{db > 0 ? `+${db}` : db}</span>
			{/each}
		</div>
		<!-- Clicking the empty plot adds a band; the keyboard has the buttons of the slider view. -->
		<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
		<div
			bind:this={plot}
			class="relative mr-3 min-w-0 flex-1 {parametric ? 'cursor-crosshair' : ''}"
			role="group"
			aria-label={t('audio.graph')}
			data-keeps-focus
			onclick={addAt}
		>
			<canvas
				bind:this={canvas}
				class="pointer-events-none absolute inset-0 h-full w-full text-primary"
				style="border-color: var(--foreground)"
				aria-hidden="true"
			></canvas>
			{#each eq.bands as band, i (i)}
				<button
					bind:this={nodes[i]}
					type="button"
					data-node={i}
					class="group absolute flex -translate-x-1/2 -translate-y-1/2 cursor-grab touch-none items-center justify-center rounded-full outline-none active:cursor-grabbing {eq.mode ===
					'graphic31'
						? 'size-4'
						: 'size-6'} {selected === i ? 'z-10' : ''}"
					style="--primary:{bandColor(i)}; left:{freqToX(band.f, 100)}%; top:{dbToY(hasGain(band) ? band.g : 0, 100, RANGE)}%"
					aria-label="{t('audio.band_n', { n: i + 1 })}: {fmtFreq(band.f)}, {fmtDb(band.g)}, Q {band.q.toFixed(2)}"
					aria-pressed={selected === i}
					onpointerdown={(e) => down(e, i)}
					onpointermove={(e) => move(e, i)}
					onpointerup={() => (dragging = null)}
					onpointercancel={() => (dragging = null)}
					onlostpointercapture={() => (dragging = null)}
					onfocus={() => (selected = i)}
					onkeydown={(e) => key(e, i)}
					onwheel={(e) => wheel(e, i)}
				>
					<span
						class="block rounded-full border-2 border-primary group-focus-visible:ring-4 group-focus-visible:ring-ring/50 {eq.mode ===
						'graphic31'
							? 'size-2.5'
							: 'size-3.5'} {selected === i ? 'bg-primary' : 'bg-card'} {band.on ? '' : 'opacity-40'}"
					></span>
				</button>
			{/each}
		</div>
	</div>

	<div class="relative ml-9 mr-3 mt-1.5 h-4 text-[10px] tabular-nums text-muted-foreground" aria-hidden="true">
		{#each F_LINES as f, i (f)}
			<span
				class="absolute {i === 0 ? '' : i === F_LINES.length - 1 ? '-translate-x-full' : '-translate-x-1/2'}"
				style="left:{freqToX(f, 100)}%">{label(f)}</span
			>
		{/each}
	</div>
</div>
