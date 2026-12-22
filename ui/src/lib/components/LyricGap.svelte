<script lang="ts">
	// A break with nothing to sing: three dots that fill one by one over its real length while the
	// group breathes, then collapse as the next line starts (layout.css, `.lyric-gap`). The fill is
	// eased between the position ticks by a transition, so it needs no frame clock of its own.
	import { breathSecs, dotFill, gapProgress, GAP_LEAVE_MS } from '$lib/lyricgap';
	import { t } from '$lib/i18n.svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { MusicNote01Icon, MusicNote03Icon, HeadphonesIcon, Vynil02Icon } from '@hugeicons/core-free-icons';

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

	// The mark changes every few seconds of the break. From the position, so a pause holds it.
	const ICONS = [MusicNote01Icon, HeadphonesIcon, MusicNote03Icon, Vynil02Icon];
	const icon = $derived(active ? Math.floor(Math.max(0, pos - from) / 3500) % ICONS.length : 0);
	// A short breath between lines needs no name; a real break does.
	const named = $derived(active && to - from >= 8000);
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
	<span class="lyric-gap-icon">
		{#key icon}
			<span><HugeiconsIcon icon={ICONS[icon]} strokeWidth={2} class="size-full" /></span>
		{/key}
	</span>
	<span class="lyric-gap-breath">
		{#each { length: 3 } as _, k (k)}
			{@const fill = active ? dotFill(progress, k) : 0}
			<span class="lyric-gap-dot" class:full={fill === 1}>
				<span style="opacity:{fill};scale:{0.35 + 0.65 * fill}"></span>
			</span>
		{/each}
	</span>
	{#if named}<span class="lyric-gap-name">{t('lyrics.instrumental')}</span>{/if}
</span>
<span class="sr-only">{t('lyrics.instrumental')}</span>
