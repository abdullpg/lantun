<script lang="ts">
	// A break with nothing to sing: three dots that fill one by one over its real length while the
	// group breathes, then collapse as the next line starts (layout.css, `.lyric-gap`). The fill is
	// eased between the position ticks by a transition, so it needs no frame clock of its own.
	import { breathSecs, dotFill, gapProgress, GAP_LEAVE_MS } from '$lib/lyricgap';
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
		{#each { length: 3 } as _, k (k)}
			{@const fill = active ? dotFill(progress, k) : 0}
			<span class="lyric-gap-dot" class:full={fill === 1}>
				<span style="opacity:{fill};scale:{0.35 + 0.65 * fill}"></span>
			</span>
		{/each}
	</span>
</span>
<span class="sr-only">{t('lyrics.instrumental')}</span>
