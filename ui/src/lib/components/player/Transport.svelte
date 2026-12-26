<script lang="ts">
	import PlayPauseIcon from './PlayPauseIcon.svelte';
	// Shuffle (or speed), previous, play, next, repeat. Shared by the player bar and the stage.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		PreviousIcon,
		NextIcon,
		RepeatIcon,
		RepeatOne01Icon,
		GoBackward15SecIcon,
		GoForward15SecIcon
	} from '@hugeicons/core-free-icons';
	import LimusicLoader from '../shell/LimusicLoader.svelte';
	import SpeedPicker from './SpeedPicker.svelte';
	import ShuffleMark from './ShuffleMark.svelte';
	import { Button } from '$lib/components/ui/button';
	import * as api from '$lib/api';
	import {
		playback,
		cycleRepeat,
		fadeOutAndSkip,
		fadingOutToSkip,
		pendingPlay,
		trackLoading,
		SKIP_SECS,
		skipBy
	} from '$lib/player/player.svelte';
	import { MOD } from '$lib/system/shortcuts';
	import { t } from '$lib/i18n.svelte';

	// Hold Next to fade out before it skips; a plain click still skips at once. `held` tells
	// pointerup whether the hold fired already, so a quick click doesn't also fade.
	const HOLD_MS = 500;
	let nextHoldTimer: ReturnType<typeof setTimeout> | undefined;
	let held = false;
	function onNextPointerDown() {
		held = false;
		nextHoldTimer = setTimeout(() => {
			held = true;
			fadeOutAndSkip();
		}, HOLD_MS);
	}
	function onNextPointerUp() {
		clearTimeout(nextHoldTimer);
		if (!held) api.nextTrack();
	}
	function onNextPointerLeave() {
		clearTimeout(nextHoldTimer);
	}

	const shuffleOn = $derived(playback.queue.shuffle ?? false);
	const dynamicOn = $derived(shuffleOn && !!playback.queue.dynamic);
	const shuffleLabel = $derived(t(dynamicOn ? 'player.dynamic_shuffle' : 'player.shuffle'));
	const repeat = $derived(playback.queue.repeat ?? 'off');
	// A podcast episode trades shuffle for speed and gets the 15-second skips either side of play.
	const episode = $derived(!!playback.now?.isEpisode);
	const hint = (label: string, keys: string) => `${label} (${keys})`;

	/** The collapsed stage: previous, play and next stacked. */
	let { rail = false }: { rail?: boolean } = $props();
</script>

<div data-transport class="flex items-center {rail ? 'flex-col gap-1.5' : 'gap-1'}">
	{#if rail}{:else if episode}
		<SpeedPicker
			class="inline-flex h-8 min-w-8 items-center justify-center rounded-4xl px-0.5 text-xs hover:bg-muted dark:hover:bg-muted/50 aria-expanded:bg-muted"
		/>
	{:else}
		<Button
			variant="ghost"
			size="icon-sm"
			onclick={() => api.toggleShuffle()}
			aria-label={shuffleLabel}
			title={hint(shuffleLabel, `${MOD}S`)}
			aria-pressed={shuffleOn}
		>
			<ShuffleMark
				dynamic={dynamicOn}
				class="h-4 w-4 {shuffleOn ? 'text-primary' : 'text-muted-foreground'}"
			/>
		</Button>
	{/if}
	<Button variant="ghost" size="icon-sm" onclick={() => api.prevTrack()} aria-label={t('player.previous')} title={hint(t('player.previous'), `${MOD}D`)}>
		<HugeiconsIcon icon={PreviousIcon} class="ico-prev h-5 w-5" />
	</Button>
	{#if episode && !rail}
		<Button
			variant="ghost"
			size="icon-sm"
			onclick={() => skipBy(-SKIP_SECS)}
			aria-label={t('player.skip_back', { seconds: SKIP_SECS })}
			title={t('player.skip_back', { seconds: SKIP_SECS })}
		>
			<HugeiconsIcon icon={GoBackward15SecIcon} class="ico-back h-5 w-5" />
		</Button>
	{/if}
	<span class="inline-flex">
		<Button
			variant="default"
			size="icon"
			data-play-button
			class="rounded-full"
			onclick={() => api.togglePause()}
			disabled={!!pendingPlay.videoId}
			aria-label={playback.paused ? t('player.play') : t('player.pause')}
			title={hint(playback.paused ? t('player.play') : t('player.pause'), 'Space')}
		>
			{#if trackLoading()}
				<!-- A play request is in flight somewhere (any row, any card) — pause/resume on
				     whatever track is still "now playing" would race the switch about to land. -->
				<LimusicLoader class="h-5 w-5 text-primary-foreground" />
			{:else}
				<PlayPauseIcon paused={playback.paused} />
			{/if}
		</Button>
	</span>
	{#if episode && !rail}
		<Button
			variant="ghost"
			size="icon-sm"
			onclick={() => skipBy(SKIP_SECS)}
			aria-label={t('player.skip_forward', { seconds: SKIP_SECS })}
			title={t('player.skip_forward', { seconds: SKIP_SECS })}
		>
			<HugeiconsIcon icon={GoForward15SecIcon} class="ico-fwd h-5 w-5" />
		</Button>
	{/if}
	<Button
		variant="ghost"
		size="icon-sm"
		onpointerdown={onNextPointerDown}
		onpointerup={onNextPointerUp}
		onpointerleave={onNextPointerLeave}
		onpointercancel={onNextPointerLeave}
		aria-label={t('player.next')}
		title={hint(t('player.next_hold_hint'), `${MOD}F`)}
	>
		<HugeiconsIcon
			icon={NextIcon}
			class="ico-next h-5 w-5 {fadingOutToSkip.active ? 'text-primary' : ''}"
		/>
	</Button>
	{#if !rail}
	<Button
			variant="ghost"
			size="icon-sm"
			onclick={cycleRepeat}
			aria-label={t('player.repeat_state', {
				state: repeat === 'off' ? t('player.repeat_off') : repeat === 'one' ? t('player.repeat_one') : t('player.repeat_all')
			})}
			title={hint(t('player.repeat_state', {
				state: repeat === 'off' ? t('player.repeat_off') : repeat === 'one' ? t('player.repeat_one') : t('player.repeat_all')
			}), `${MOD}R`)}
			aria-pressed={repeat !== 'off'}
		>
			<!-- icon swap via altIcon/showAlt — `icon` is frozen at mount (see play/pause above) -->
			<HugeiconsIcon
				icon={RepeatIcon}
				altIcon={RepeatOne01Icon}
				showAlt={repeat === 'one'}
				class="ico-spin h-4 w-4 {repeat !== 'off' ? 'text-primary' : 'text-muted-foreground'}"
			/>
		</Button>
	{/if}
</div>
