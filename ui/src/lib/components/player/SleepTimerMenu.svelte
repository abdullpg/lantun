<script lang="ts">
	// Pause after N minutes, or at the end of the current track, fading the volume out over the
	// last ten seconds first (sleepTimer.svelte.ts owns the actual countdown). Same picker shape as
	// SpeedPicker, next to it in the player bar.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Moon02Icon, Tick02Icon } from '@hugeicons/core-free-icons';
	import * as Popover from '$lib/components/ui/popover';
	import { buttonVariants } from '$lib/components/ui/button';
	import {
		cancelSleepTimer,
		SLEEP_OPTIONS,
		sleepTimer,
		startSleepTimer,
		type SleepOption
	} from '$lib/player/sleepTimer.svelte';
	import { playback } from '$lib/player/player.svelte';
	import { t } from '$lib/i18n.svelte';

	let open = $state(false);
	const active = $derived(sleepTimer.endsAt !== null);

	// Only for the "N:SS left" label — the store's own interval owns the real deadline and keeps
	// running whether or not this menu is mounted.
	let now = $state(Date.now());
	$effect(() => {
		if (!active) return;
		const id = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(id);
	});
	const countdown = $derived.by(() => {
		if (!sleepTimer.endsAt) return '';
		const secs = Math.max(0, Math.ceil((sleepTimer.endsAt - now) / 1000));
		return `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;
	});

	function label(o: SleepOption): string {
		return o === 'end_of_track'
			? t('player.sleep_end_of_track')
			: t('player.sleep_minutes', { n: o });
	}
</script>

<Popover.Root bind:open>
	<Popover.Trigger
		class={buttonVariants({ variant: active ? 'secondary' : 'ghost', size: 'icon-sm' })}
		aria-label={t('player.sleep_timer')}
		aria-pressed={active}
		title={active ? countdown : t('player.sleep_timer')}
	>
		<HugeiconsIcon icon={Moon02Icon} class="ico-sleep h-5 w-5 {active ? 'text-primary' : ''}" />
	</Popover.Trigger>
	<Popover.Content side="top" sideOffset={8} class="w-44 gap-0 p-1.5">
		<p class="px-2.5 pb-1.5 pt-1 text-xs font-medium text-muted-foreground">
			{active ? countdown : t('player.sleep_timer')}
		</p>
		{#each SLEEP_OPTIONS as o (o)}
			<button
				type="button"
				disabled={o === 'end_of_track' && !playback.duration}
				class="flex w-full cursor-pointer items-center rounded-lg px-2.5 py-1.5 text-left text-sm hover:bg-foreground/10 disabled:cursor-not-allowed disabled:opacity-50 {sleepTimer.option ===
				o
					? 'font-semibold text-primary'
					: ''}"
				onclick={() => {
					startSleepTimer(o);
					open = false;
				}}
			>
				{label(o)}
				{#if sleepTimer.option === o}
					<HugeiconsIcon icon={Tick02Icon} class="ml-auto h-4 w-4" />
				{/if}
			</button>
		{/each}
		{#if active}
			<button
				type="button"
				class="mt-1 flex w-full cursor-pointer items-center rounded-lg px-2.5 py-1.5 text-left text-sm text-destructive hover:bg-destructive/10"
				onclick={() => {
					cancelSleepTimer();
					open = false;
				}}
			>
				{t('player.sleep_cancel')}
			</button>
		{/if}
	</Popover.Content>
</Popover.Root>
