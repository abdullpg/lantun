<script lang="ts">
	// The player view's controls, along the foot of its panel.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		Queue01Icon,
		Presentation01Icon,
		PictureInPicture01Icon,
		ArrowShrink02Icon
	} from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import { isLocalId } from '$lib/api';
	import { np, openMiniPlayer, playback, ui, hideNpSide } from '$lib/player/player.svelte';
	import { link } from '$lib/integrations/link.svelte';
	import { STAGE_MIN_WIDTH } from '$lib/motion/stage';
	import { leaveWindow } from '$lib/motion/winfx';
	import { MOD } from '$lib/system/shortcuts';
	import { showVideo } from '$lib/system/video.svelte';
	import { t } from '$lib/i18n.svelte';
	import KaraokeButton from './KaraokeButton.svelte';
	import Transport from './Transport.svelte';
	import SeekBar from './SeekBar.svelte';
	import Volume from './Volume.svelte';
	import Indicators from './Indicators.svelte';
	import EffectsButton from './EffectsButton.svelte';

	let width = $state(window.innerWidth);
	const wide = $derived(width >= STAGE_MIN_WIDTH && !showVideo());
	const local = $derived(!!playback.now && isLocalId(playback.now.videoId));

	/** The side column is showing the queue (mirrors `NowPlaying`'s 3-column `sideTab`). */
	const queueOpen = $derived(
		!np.sideHidden && (np.tab === 'queue' || (wide && (np.tab === 'lyrics' || local)))
	);
	function toggleQueue() {
		if (queueOpen) return hideNpSide(true);
		np.tab = 'queue';
		hideNpSide(false);
	}
</script>

<svelte:window bind:innerWidth={width} />

<div
	data-player-bar
	data-deck
	data-np-keep
	data-reveal="5"
	class="relative z-10 mx-auto mb-3 flex w-[min(calc(100%-2rem),68rem)] shrink-0 flex-col items-center gap-2.5 rounded-[1.5rem] border border-foreground/10 bg-background/70 px-5 pt-3 pb-3.5 shadow-[0_14px_36px_rgb(0_0_0/0.28)] [@media(max-height:699px)]:mb-2 [@media(max-height:699px)]:gap-1 [@media(max-height:699px)]:py-2"
>
	<div class="flex w-full max-w-3xl justify-center [&>*]:max-w-none"><SeekBar /></div>
	<div class="grid w-full grid-cols-[1fr_auto_1fr] items-center gap-2">
		<div class="flex items-center gap-1">
			<div class="flex items-center gap-0.5 rounded-full border border-foreground/10 bg-foreground/[0.05] p-1">
				<EffectsButton />
				<KaraokeButton />
				<Button
					variant={queueOpen ? 'secondary' : 'ghost'}
					size="icon-sm"
					class="rounded-full"
					onclick={toggleQueue}
					aria-label={t('player.queue')}
					title={t('player.queue')}
					aria-pressed={queueOpen}
				>
					<HugeiconsIcon icon={Queue01Icon} class="ico-queue size-4" />
				</Button>
			</div>
			<Indicators />
		</div>
		<Transport />
		<div class="flex items-center justify-end">
			<div class="flex items-center gap-1 rounded-full border border-foreground/10 bg-foreground/[0.05] py-1 pr-1.5 pl-2">
				{#if !link.remote}<Volume class="hidden md:flex" />{/if}
				<span class="mx-0.5 hidden h-4 w-px shrink-0 bg-foreground/15 md:block" aria-hidden="true"></span>
				<Button variant="ghost" size="icon-sm" class="rounded-full" onclick={() => (ui.theaterOpen = true)} aria-label={t('player.theater_mode')} title="{t('player.theater_mode')} (T)">
					<HugeiconsIcon icon={Presentation01Icon} class="size-4" />
				</Button>
				<Button variant="ghost" size="icon-sm" class="rounded-full" onclick={() => leaveWindow(openMiniPlayer, 'corner')} aria-label={t('a11y.toggle_mini')} title={t('a11y.toggle_mini')}>
					<HugeiconsIcon icon={PictureInPicture01Icon} class="ico-pip size-4" />
				</Button>
				<Button variant="ghost" size="icon-sm" class="rounded-full" onclick={() => (np.open = false)} aria-label={t('player.minimize_player')} title="{t('player.minimize_player')} ({MOD}E)">
					<HugeiconsIcon icon={ArrowShrink02Icon} class="ico-shrink size-4" />
				</Button>
			</div>
		</div>
	</div>
</div>