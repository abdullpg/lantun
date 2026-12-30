<script module lang="ts">
	import { getSettings } from '$lib/api';
	import { artworkAccent } from '$lib/theme/artcolor';

	const hasTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

	// Hitung jumlah instans `corner` yang aktif agar menutup Theater/NowPlaying tidak
	// menghapus `--cover-light` milik +layout yang masih terpasang.
	let cornerOwners = 0;

	// Deduplikasi baca setting crossfade (maksimal sekali tiap 1.5 detik) agar 6-8 instans
	// CoverLight tidak menembak IPC serentak di setiap pergantian lagu.
	let cachedFadeMs = 1200;
	let fadeFetchedAt = 0;
	let fadeInFlight: Promise<number> | null = null;
	function readFadeMs(): Promise<number> {
		if (!hasTauri) return Promise.resolve(cachedFadeMs);
		const now = performance.now();
		if (fadeInFlight) return fadeInFlight;
		if (now - fadeFetchedAt < 1500) return Promise.resolve(cachedFadeMs);
		fadeInFlight = getSettings()
			.then((s) => {
				cachedFadeMs =
					s.crossfade === 'true'
						? Math.min(10, Math.max(1, Number(s.crossfade_secs) || 5)) * 700
						: 1200;
				fadeFetchedAt = performance.now();
				return cachedFadeMs;
			})
			.catch(() => cachedFadeMs)
			.finally(() => {
				fadeInFlight = null;
			});
		return fadeInFlight;
	}

	// Deduplikasi ekstraksi warna sampul per URL agar seluruh instans CoverLight berbagi 1 decode.
	let lastAccentUrl = '';
	let lastAccentPromise: Promise<string | null> | null = null;
	function readRawAccent(url: string): Promise<string | null> {
		if (url === lastAccentUrl && lastAccentPromise) return lastAccentPromise;
		lastAccentUrl = url;
		lastAccentPromise = artworkAccent(url).catch(() => null);
		return lastAccentPromise;
	}
</script>

<script lang="ts">
	// The window's colour, from the playing cover: six pixels of it, stretched over everything. No filter to
	// pay for on every repaint. One long stretch leaves facets where the six pixels meet, so they are
	// doubled a few times first, which rounds them off.
	import { mode } from 'mode-watcher';
	import { playback } from '$lib/player/player.svelte';
	import { thumb } from '$lib/library/thumb';
	import { fade } from 'svelte/transition';
	import { appearance, motionMs } from '$lib/theme/theme.svelte';
	import { toAccent } from '$lib/theme/artcolor';

	let {
		src = playback.now?.thumbnail,
		corner = false,
		ambient = false,
		flip = false
	}: { src?: string | null; corner?: boolean; ambient?: boolean; flip?: boolean } = $props();

	const living = $derived(appearance.livingBackground);
	const still = $derived(playback.paused || !playback.now);
	const isDark = $derived(mode.current === 'dark');

	let colourMs = $state(cachedFadeMs);
	$effect(() => {
		void src;
		let alive = true;
		readFadeMs().then((ms) => {
			if (alive) colourMs = ms;
		});
		return () => {
			alive = false;
		};
	});

	let hex = $state<string | null | undefined>(undefined);
	$effect(() => {
		if (!corner && !ambient) return;
		const dark = isDark;
		if (!src) {
			if (playback.now) hex = null;
			return;
		}
		const url = thumb(src, 120);
		if (!url) {
			hex = null;
			return;
		}
		let alive = true;
		const late = setTimeout(() => alive && hex === undefined && (hex = null), 2500);
		const root = document.documentElement;
		readRawAccent(url).then((raw) => {
			if (!alive) return;
			const c = raw && toAccent(raw, dark);
			hex = c;
			if (!corner) return;
			if (c) {
				root.style.setProperty('--cover-light', c);
				try {
					localStorage.setItem('splash_glow', c);
				} catch {
					// Private storage / sandboxed wallpaper iframe.
				}
			} else {
				root.style.removeProperty('--cover-light');
			}
		});
		return () => {
			alive = false;
			clearTimeout(late);
		};
	});

	$effect(() => {
		if (!corner) return;
		cornerOwners++;
		return () => {
			cornerOwners = Math.max(0, cornerOwners - 1);
			if (cornerOwners === 0) document.documentElement.style.removeProperty('--cover-light');
		};
	});

	const wash = (url: string) => (canvas: HTMLCanvasElement) => {
		let alive = true;
		const img = new Image();
		img.crossOrigin = 'anonymous';
		img.onload = () => {
			if (!alive || !img.naturalWidth) return;
			let from: CanvasImageSource = img;
			for (let n = 6; n < canvas.width; n *= 2) {
				const step = document.createElement('canvas');
				step.width = step.height = n;
				step.getContext('2d')?.drawImage(from, 0, 0, n, n);
				from = step;
			}
			canvas.getContext('2d')?.drawImage(from, 0, 0, canvas.width, canvas.height);
		};
		img.onerror = () => {
			if (!alive || !img.crossOrigin) return;
			img.crossOrigin = '';
			img.src = url;
		};
		img.src = url;
		return () => {
			alive = false;
		};
	};
</script>

{#if corner || ambient}
	{#if hex !== undefined}
		{#key hex}
			<div
				data-cover-light
				data-flow-paused={still || undefined}
				aria-hidden="true"
				transition:fade={{ duration: motionMs(colourMs) }}
				class="pointer-events-none absolute {corner ? 'inset-y-0 left-0 w-[60%]' : 'inset-0 overflow-hidden opacity-70 dark:opacity-100'}"
			>
				<div
					data-flow={living ? 'bloom' : undefined}
					class="absolute inset-0"
					style="background:{corner
						? `radial-gradient(ellipse 100% 120% at 0% 10%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 36%, transparent) 0%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 30%, transparent) 35%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 11%, transparent) 65%, transparent 100%)`
						: `radial-gradient(60% 50% at 86% -8%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 20%, transparent), transparent 72%), radial-gradient(75% 45% at 52% 114%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 15%, transparent), transparent 72%)`}"
				></div>
			</div>
		{/key}
	{/if}
{:else if src}
	<div data-cover-light data-flow-paused={still || undefined} aria-hidden="true" class="pointer-events-none absolute inset-0 overflow-hidden">
		{#key src}
			<canvas width="96" height="96" data-flow={living ? (flip ? 'flip' : 'wash') : undefined} class="absolute inset-0 size-full opacity-40 dark:opacity-70" transition:fade={{ duration: motionMs(800) }} {@attach wash(thumb(src, 96)!)}></canvas>
		{/key}
		<div class="absolute inset-0 bg-gradient-to-b from-background/45 via-background/55 to-background/70"></div>
	</div>
{/if}