<script lang="ts">
	// Secondary player-bar controls folded into one "…" menu on narrow windows (< 1100px); the bar
	// shows them inline above that. Same handlers as the inline buttons.
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		MoreHorizontalIcon,
		PreferenceVerticalIcon,
		SlidersVerticalIcon,
		SubtitleIcon,
		Comment01Icon,
		Moon02Icon,
		Tick02Icon
	} from '@hugeicons/core-free-icons';
	import * as Popover from '$lib/components/ui/popover';
	import { buttonVariants } from '$lib/components/ui/button';
	import * as api from '$lib/api';
	import { playback, toast, ui } from '$lib/player.svelte';
	import { cancelSleepTimer, SLEEP_OPTIONS, sleepTimer, startSleepTimer } from '$lib/sleepTimer.svelte';
	import { link } from '$lib/link.svelte';
	import { t } from '$lib/i18n.svelte';

	let { onToggleComments, commentsOpen }: { onToggleComments: () => void; commentsOpen: boolean } =
		$props();

	let open = $state(false);
	const row =
		'flex w-full min-h-8 cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-sm hover:bg-foreground/10 focus-visible:bg-foreground/10 focus-visible:outline-none';
	const run = (fn: () => unknown) => () => {
		open = false;
		fn();
	};
</script>

<Popover.Root bind:open>
	<Popover.Trigger
		class={buttonVariants({ variant: open ? 'secondary' : 'ghost', size: 'icon-sm' }) +
			' min-[1100px]:hidden'}
		aria-label={t('player.more_controls')}
		title={t('player.more_controls')}
	>
		<HugeiconsIcon icon={MoreHorizontalIcon} class="h-5 w-5" />
	</Popover.Trigger>
	<Popover.Content side="top" align="end" sideOffset={8} class="w-56 gap-0 p-1.5">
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
		{#if playback.now && !api.isLocalId(playback.now.videoId)}
			<button type="button" class={row} aria-pressed={commentsOpen} onclick={run(onToggleComments)}>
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
	</Popover.Content>
</Popover.Root>
