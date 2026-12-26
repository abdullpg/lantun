<script lang="ts">
	// A break with nothing to sing: one music note that fills from the bottom over the break's real
	// length, breathes, and leaves as the next line starts (layout.css, `.lyric-gap`). The fill is
	// eased between the position ticks by a transition, so it needs no frame clock of its own.
	import { breathSecs, gapProgress, GAP_LEAVE_MS } from '$lib/lyrics/lyricgap';
	import { t } from '$lib/i18n.svelte';

	let {
		from,
		to,
		pos,
		active,
		done = false,
		paused = false
	}: {
		from: number;
		to: number;
		pos: number;
		active: boolean;
		done?: boolean;
		paused?: boolean;
	} = $props();

	const progress = $derived(active ? gapProgress(from, to, pos) : 0);
	let visibility = $state<DocumentVisibilityState>('visible');

	// Solid shapes, not the icon set's outlines: a fill has to have something to fill. Which note
	// turns by the break's own start, so two breaks in a row differ and one never changes midway.
	const NOTES = [
		// Two beamed eighths.
		'M9 4.6 20.5 2.2V16a3.4 2.9 0 1 1-1.8-2.55V7.3L10.8 9V18a3.4 2.9 0 1 1-1.8-2.55Z',
		// One eighth with its flag.
		'M11 2.5h1.9c.5 3.1 6.1 3.9 6.1 9.1 0 1.5-.5 2.9-1.2 3.9l-1.2-.7c.5-.9.8-1.8.8-2.8 0-2.400-2.200-3.6-4.500-4.2V17.5a4.200 3.600 0 1 1-1.9-3Z'
	];
	const note = $derived(NOTES[Math.floor(Math.max(0, from) / 1000) % NOTES.length]);
</script>

<svelte:document bind:visibilityState={visibility} />

<span
	class="lyric-gap"
	class:on={active}
	class:done
	class:leaving={active && to - pos <= GAP_LEAVE_MS}
	class:paused={paused || visibility === 'hidden'}
	style="--breath:{breathSecs(to - from)}s"
	aria-hidden="true"
>
	<span class="lyric-gap-breath">
		<svg class="lyric-gap-base" viewBox="0 0 24 24" fill="currentColor"><path d={note} /></svg>
		<span class="lyric-gap-fill" style="--empty:{(1 - progress) * 100}%">
			<svg viewBox="0 0 24 24" fill="currentColor"><path d={note} /></svg>
		</span>
	</span>
</span>
<span class="sr-only">{t('lyrics.instrumental')}</span>
