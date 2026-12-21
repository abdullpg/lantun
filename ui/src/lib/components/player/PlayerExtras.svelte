<script lang="ts">
	// The player's secondary rows: in the bar's … menu, and at the foot of the stage's track menu.
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		PreferenceVerticalIcon,
		SlidersVerticalIcon,
		SubtitleIcon,
		Comment01Icon,
		Moon02Icon,
		Tick02Icon
	} from '@hugeicons/core-free-icons';
	import * as api from '$lib/api';
	import { playback, toast, ui } from '$lib/player.svelte';
	import { cancelSleepTimer, SLEEP_OPTIONS, sleepTimer, startSleepTimer } from '$lib/sleepTimer.svelte';
	import { link } from '$lib/link.svelte';
	import { t } from '$lib/i18n.svelte';

	let {
		close,
		onToggleComments,
		commentsOpen = false
	}: { close: () => void; onToggleComments?: () => void; commentsOpen?: boolean } = $props();

	const row =
		'flex w-full min-h-8 cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-sm hover:bg-foreground/10 focus-visible:bg-foreground/10 focus-visible:outline-none';
	const run = (fn: () => unknown) => () => {
		close();
		fn();
	};
</script>

{#if !link.remote}
	<button type="button" class={row} onclick={run(() => (ui.tempoPitchOpen = !ui.tempoPitchOpen))}>
		<HugeiconsIcon icon={PreferenceVerticalIcon} class="h-4 w-4" />
		{t('dialogs.tempo_pitch.title')}
	</button>
	<button type="button" class={row} onclick={run(() => goto('/audio'))}>
		<HugeiconsIcon icon={SlidersVerticalIcon} class="h-4 w-4" />
		{t('audio.title')}
	</button>
{/if}
<button
	type="button"
	class={row}
	onclick={run(() => api.toggleLyricsWindow().catch((e) => toast.error(String(e))))}
>
	<HugeiconsIcon icon={SubtitleIcon} class="h-4 w-4" />
	{t('floating_lyrics.toggle')}
</button>
{#if onToggleComments && playback.now && !api.isLocalId(playback.now.videoId)}
	<button type="button" class={row} aria-pressed={commentsOpen} onclick={run(onToggleComments!)}>
		<HugeiconsIcon icon={Comment01Icon} class="h-4 w-4" />
		{t('player.comments')}
	</button>
{/if}
{#if !link.remote}
	<p class="flex items-center gap-2 px-2.5 pb-1 pt-2 text-xs font-medium text-muted-foreground">
		<HugeiconsIcon icon={Moon02Icon} class="h-4 w-4" />
		{t('player.sleep_timer')}
	</p>
	{#each SLEEP_OPTIONS as o (o)}
		<button
			type="button"
			disabled={o === 'end_of_track' && !playback.duration}
			class="{row} pl-9 disabled:cursor-not-allowed disabled:opacity-50 {sleepTimer.option === o
				? 'font-semibold text-primary'
				: ''}"
			onclick={run(() => startSleepTimer(o))}
		>
			{o === 'end_of_track' ? t('player.sleep_end_of_track') : t('player.sleep_minutes', { n: o })}
			{#if sleepTimer.option === o}<HugeiconsIcon icon={Tick02Icon} class="ml-auto h-4 w-4" />{/if}
		</button>
	{/each}
	{#if sleepTimer.endsAt !== null}
		<button type="button" class="{row} pl-9 text-destructive" onclick={run(cancelSleepTimer)}>
			{t('player.sleep_cancel')}
		</button>
	{/if}
{/if}
