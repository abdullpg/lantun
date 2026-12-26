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
	import { np, openMiniPlayer, ui, hideNpSide } from '$lib/player/player.svelte';
	import { link } from '$lib/integrations/link.svelte';
	import { leaveWindow } from '$lib/motion/winfx';
	import { MOD } from '$lib/system/shortcuts';
	import { t } from '$lib/i18n.svelte';
	import KaraokeButton from './KaraokeButton.svelte';
	import Transport from './Transport.svelte';
	import SeekBar from './SeekBar.svelte';
	import Volume from './Volume.svelte';
	import Indicators from './Indicators.svelte';
	import EffectsButton from './EffectsButton.svelte';

	/** The side column is showing the queue. */
	const queueOpen = $derived(!np.sideHidden && np.tab === 'queue');
	function toggleQueue() {
		if (queueOpen) return hideNpSide(true);
		np.tab = 'queue';
		hideNpSide(false);
	}
</script>

<div data-player-bar data-deck data-np-keep data-reveal="5" data-reveal-from="translateY(48px)" class="relative z-10 flex shrink-0 flex-col items-center gap-3 border-t border-foreground/10 px-6 pt-3 pb-4 [@media(max-height:699px)]:gap-1 [@media(max-height:699px)]:pb-2">
	<div class="flex w-full [&>*]:max-w-none"><SeekBar /></div>
	<div class="grid w-full grid-cols-[1fr_auto_1fr] items-center gap-2">
		<div class="flex items-center gap-1">
			<EffectsButton />
			<KaraokeButton />
			<Button variant={queueOpen ? 'secondary' : 'ghost'} size="icon" onclick={toggleQueue} aria-label={t('player.queue')} title={t('player.queue')} aria-pressed={queueOpen}>
				<HugeiconsIcon icon={Queue01Icon} class="ico-queue size-[1.125rem]" />
			</Button>
			<Indicators />
		</div>
		<Transport />
		<div class="flex items-center justify-end gap-1 xl:gap-2.5">
			{#if !link.remote}<Volume class="hidden md:flex" />{/if}
			<!-- Sound on one side of the rule, window modes on the other. -->
			<span class="mx-1 hidden h-5 w-px shrink-0 bg-foreground/15 lg:block" aria-hidden="true"></span>
			<Button variant="ghost" size="icon" onclick={() => (ui.theaterOpen = true)} aria-label={t('player.theater_mode')} title="{t('player.theater_mode')} (T)">
				<HugeiconsIcon icon={Presentation01Icon} class="size-[1.125rem]" />
			</Button>
			<Button variant="ghost" size="icon" onclick={() => leaveWindow(openMiniPlayer, 'corner')} aria-label={t('a11y.toggle_mini')} title={t('a11y.toggle_mini')}>
				<HugeiconsIcon icon={PictureInPicture01Icon} class="ico-pip size-[1.125rem]" />
			</Button>
			<Button variant="ghost" size="icon" onclick={() => (np.open = false)} aria-label={t('player.minimize_player')} title="{t('player.minimize_player')} ({MOD}E)">
				<HugeiconsIcon icon={ArrowShrink02Icon} class="ico-shrink size-[1.125rem]" />
			</Button>
		</div>
	</div>
</div>
