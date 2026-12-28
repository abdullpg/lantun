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
	import { appearance } from '$lib/theme/theme.svelte';

	const room = artRoom();
	/** How much of the screen lies under the taskbar: the words stay out of it. */
	let covered = $state({ top: 0, bottom: 0 });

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
</div>
