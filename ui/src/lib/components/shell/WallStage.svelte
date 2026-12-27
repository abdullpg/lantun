<script lang="ts">
	// The wallpaper page: the kinetic stage alone, in a browser (Wallpaper Engine, Lively), fed by the
	// app over `services/wallpaper.rs`. It has no backend of its own and controls nothing.
	import { onMount } from 'svelte';
	import KineticStage from '../lyrics/KineticStage.svelte';
	import BackdropStyle from '../settings/BackdropStyle.svelte';
	import { artRoom } from '$lib/theme/artroom.svelte';
	import { prefs } from '../lyrics/LyricsView.svelte';
	import { playback } from '$lib/player/player.svelte';
	import { nowLyrics } from '$lib/lyrics/nowlyrics.svelte';
	import { appearance } from '$lib/theme/theme.svelte';

	const room = artRoom();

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
			Object.assign(appearance, state.look);
			Object.assign(prefs, state.words);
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
	{#if appearance.backdrop !== 'auto' && appearance.backdrop !== 'off'}
		<BackdropStyle kind={appearance.backdrop} aurora={room.aurora} live={!playback.paused} />
	{/if}
	<KineticStage lyrics={nowLyrics.lyrics} top="0px" bottom="0px" right="0px" full />
</div>
