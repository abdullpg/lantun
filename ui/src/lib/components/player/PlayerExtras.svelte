<script lang="ts">
	// The player's secondary rows: in the bar's … menu, and at the foot of the stage's track menu.
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		PreferenceVerticalIcon,
		SlidersVerticalIcon,
		SubtitleIcon,
		Comment01Icon,
		Moon02Icon
	} from '@hugeicons/core-free-icons';
	import * as api from '$lib/api';
	import { playback, toast, ui } from '$lib/player/player.svelte';
	import { cancelSleepTimer, SLEEP_OPTIONS, sleepTimer, startSleepTimer } from '$lib/player/sleepTimer.svelte';
	import { link } from '$lib/integrations/link.svelte';
	import { t } from '$lib/i18n.svelte';

	let {
		close,
		onToggleComments,
		commentsOpen = false
	}: { close: () => void; onToggleComments?: () => void; commentsOpen?: boolean } = $props();

	const row =
		'flex w-full min-h-8 cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-sm hover:bg-foreground/10 focus-visible:bg-foreground/10 focus-visible:outline-none';
	const chip = 'cursor-pointer rounded-full px-2.5 py-1 text-xs disabled:cursor-not-allowed disabled:opacity-50';
	const run = (fn: () => unknown) => () => {
		close();
		fn();
	};
</script>

{#if !link.remote}
	<button type="button" class={row} onclick={run(() => (ui.tempoPitchOpen = !ui.tempoPitchOpen))}>
		<HugeiconsIcon icon={PreferenceVerticalIcon} class="ico-eq h-4 w-4" />
		{t('dialogs.tempo_pitch.title')}
	</button>
	<button type="button" class={row} onclick={run(() => goto('/audio'))}>
		<HugeiconsIcon icon={SlidersVerticalIcon} class="ico-eq h-4 w-4" />
		{t('audio.title')}
	</button>
{/if}
<button
	type="button"
	class={row}
	onclick={run(() => api.toggleLyricsWindow().catch((e) => toast.error(String(e))))}
>
	<HugeiconsIcon icon={SubtitleIcon} class="ico-lyrics h-4 w-4" />
	{t('floating_lyrics.toggle')}
</button>
{#if onToggleComments && playback.now && !api.isLocalId(playback.now.videoId)}
	<button type="button" class={row} aria-pressed={commentsOpen} onclick={run(onToggleComments!)}>
		<HugeiconsIcon icon={Comment01Icon} class="ico-lyrics h-4 w-4" />
		{t('player.comments')}
	</button>
{/if}
{#if !link.remote}
	<details class="group/sleep">
		<summary class="{row} list-none [&::-webkit-details-marker]:hidden">
			<HugeiconsIcon icon={Moon02Icon} class="ico-sleep h-4 w-4" />
			{t('player.sleep_timer')}
			<span class="ml-auto transition-transform group-open/sleep:rotate-90" aria-hidden="true">&#8250;</span>
		</summary>
		<div class="flex flex-wrap gap-1 px-2 pb-1.5 pt-1">
			{#each SLEEP_OPTIONS as o (o)}
				<button
					type="button"
					disabled={o === 'end_of_track' && !playback.duration}
					class="{chip} {sleepTimer.option === o ? 'bg-primary text-primary-foreground' : 'bg-foreground/[0.08] hover:bg-foreground/[0.14]'}"
					aria-pressed={sleepTimer.option === o}
					onclick={run(() => startSleepTimer(o))}
				>
					{o === 'end_of_track' ? t('player.sleep_end_of_track') : t('player.sleep_minutes', { n: o })}
				</button>
			{/each}
			{#if sleepTimer.endsAt !== null}
				<button type="button" class="{chip} text-destructive hover:bg-destructive/10" onclick={run(cancelSleepTimer)}>
					{t('player.sleep_cancel')}
				</button>
			{/if}
		</div>
	</details>
{/if}
