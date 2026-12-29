<script lang="ts">
	// The wallpaper page: theater's background, clock and kinetic stage, without its controls, in a
	// browser (Wallpaper Engine, Lively), fed by the app over `services/wallpaper.rs`. It has no backend of its own and controls nothing.
	import { onMount } from 'svelte';
	import { setMode } from 'mode-watcher';
	import KineticStage from '../lyrics/KineticStage.svelte';
	import BackdropStyle from '../settings/BackdropStyle.svelte';
	import CoverLight from '../player/CoverLight.svelte';
	import TheaterBackdrop from '../player/TheaterBackdrop.svelte';
	import TheaterClock from '../player/TheaterClock.svelte';
	import { artRoom } from '$lib/theme/artroom.svelte';
	import { prefs } from '../lyrics/LyricsView.svelte';
	import { playback } from '$lib/player/player.svelte';
	import { nowLyrics } from '$lib/lyrics/nowlyrics.svelte';
	import { feedSpectrum } from '$lib/audio/spectrum.svelte';
	import { appearance } from '$lib/theme/theme.svelte';

	const room = artRoom();
	/** How much of the screen lies under the taskbar: the words stay out of it. */
	let covered = $state({ top: 0, bottom: 0 });
	/** The clock is 5rem tall in a top corner: a card in that corner starts under it. */
	const underClock = $derived(appearance.theaterClock && appearance.wallCard === (appearance.theaterClockSide === 'left' ? 'tl' : 'tr'));

	onMount(() => {
		const key = new URLSearchParams(location.search).get('k') ?? '';
		const feed = new EventSource(`/events?k=${encodeURIComponent(key)}`);
		// Only what has changed is set: a new object, even of the same words, starts the stage over.
		let held = { now: '', lyrics: '' };
		feed.addEventListener('state', (e) => {
			const state = JSON.parse(e.data);
			const now = JSON.stringify(state.now);
			const lyrics = JSON.stringify(state.lyrics);
			if (now !== held.now) playback.now = state.now;
			nowLyrics.id = state.now?.videoId ?? '';
			if (lyrics !== held.lyrics) nowLyrics.lyrics = state.lyrics;
			held = { now, lyrics };
			if (state.covered) covered = state.covered;
			Object.assign(appearance, state.look);
			Object.assign(prefs, state.words);
			if (state.root) {
				const html = document.documentElement;
				html.className = state.root.className;
				if (state.root.lang) html.lang = state.root.lang;
				Object.assign(html.dataset, state.root.data);
				setMode(html.classList.contains('dark') ? 'dark' : 'light');
			}
			for (const [name, value] of Object.entries<string>(state.theme ?? {}))
				document.documentElement.style.setProperty(name, value);
		});
		feed.addEventListener('clock', (e) => Object.assign(playback, JSON.parse(e.data)));
		feed.addEventListener('bands', (e) => feedSpectrum(JSON.parse(e.data)));
		// The app has closed: hold still until it is back (the browser retries on its own).
		feed.onerror = () => (playback.paused = true);
		return () => feed.close();
	});
</script>

<div class="fixed inset-0 overflow-hidden bg-background text-foreground select-none">
	<!-- The same layers theater lays under its words (`TheaterMode.svelte`). -->
	<div class="contents" data-beneath>
	{#if appearance.backdrop !== 'auto'}
		<BackdropStyle kind={appearance.backdrop} aurora={room.aurora} live={!playback.paused} />
	{:else}
		<TheaterBackdrop
			wash={appearance.artworkBackground ? room.wash : null}
			washVars={room.washVars}
			mesh={room.mesh}
			glow={room.glow}
			live={!playback.paused}
			heavy={false}
			visible
			aurora={room.aurora}
		/>
		{#if appearance.artworkBackground}
			<CoverLight ambient />
			<CoverLight corner />
		{/if}
	{/if}
	<div class="pointer-events-none absolute inset-0" style="background-image:radial-gradient(110% 90% at 50% 42%, transparent 25%, var(--background) 100%)"></div>
	<div class="pointer-events-none absolute inset-x-0 bottom-0 h-48 bg-gradient-to-t from-background to-transparent"></div>
	</div>
	{#if appearance.theaterClock}
		<TheaterClock height="5rem" />
	{/if}
	<KineticStage lyrics={nowLyrics.lyrics} top="{covered.top * 100}vh" bottom="{covered.bottom * 100}vh" right="0px" full />
	{#if appearance.wallDim}
		<div class="pointer-events-none absolute inset-0 bg-black" style="opacity:{appearance.wallDim / 100}"></div>
	{/if}
	{#if appearance.wallCard !== 'off' && playback.now}
		<div
			class="absolute z-10 flex max-w-[26rem] items-center gap-3 rounded-2xl border border-white/10 bg-black/45 p-3 pr-5 text-white shadow-lg {appearance.wallCard.endsWith('l') ? 'left-8' : 'right-8'}"
			style={appearance.wallCard.startsWith('t')
				? `top:max(calc(${covered.top * 100}vh + 2rem), ${underClock ? '6rem' : '0rem'})`
				: `bottom:calc(${covered.bottom * 100}vh + 2rem)`}
		>
			{#if playback.now.thumbnail}
				<img src={playback.now.thumbnail} alt="" class="size-16 shrink-0 rounded-xl object-cover" />
			{/if}
			<div class="min-w-0">
				<p class="truncate text-base font-semibold">{playback.now.title}</p>
				<p class="truncate text-sm text-white/75">{playback.now.artists}</p>
			</div>
		</div>
	{/if}
</div>
