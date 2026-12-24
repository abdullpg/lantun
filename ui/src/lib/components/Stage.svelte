<script lang="ts">
	// The player on the left: a full panel, or a narrow rail on pages that want the room.
	import { untrack } from 'svelte';
	import { fly } from 'svelte/transition';
	import { backOut, cubicOut } from 'svelte/easing';
	import { spin, tuck } from '$lib/spin';
	import { view } from '$lib/video.svelte';
	import { page } from '$app/state';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		ArrowLeft01Icon,
		ArrowRight01Icon,
		ArrowExpand01Icon,
		FavouriteIcon,
		VolumeHighIcon,
		VolumeMute02Icon,
		PlayIcon,
		PictureInPicture01Icon
	} from '@hugeicons/core-free-icons';
	import * as Tabs from '$lib/components/ui/tabs';
	import { Button } from '$lib/components/ui/button';
	import { np, openMiniPlayer, playback, toggleMute, toggleNowPlayingRating, wheelVolume } from '$lib/player.svelte';
	import { fmtClock } from '$lib/clock';
	import { MOD } from '$lib/shortcuts';
	import ArtistLine from './ArtistLine.svelte';
	import { leaveWindow } from '$lib/winfx';
	import { link } from '$lib/link.svelte';
	import { appearance, motionMs } from '$lib/theme.svelte';
	import { isLocalId } from '$lib/api';
	import { playItem } from '$lib/browse';
	import { thumb } from '$lib/thumb';
	import { t } from '$lib/i18n.svelte';
	import { STAGE_MIN_WIDTH, stageGroup, stageSize } from '$lib/stage';
	import { stage, rememberStage, fallbackItem, flip } from '$lib/stage.svelte';
	import { measureStage, animateStage, type StageBox } from '$lib/stage-motion';
	import LogoMark from './LogoMark.svelte';
	import LyricsView from './LyricsView.svelte';
	import QueueList from './QueueList.svelte';
	import CommentsView from './CommentsView.svelte';
	import KaraokeButton from './KaraokeButton.svelte';
	import Transport from './player/Transport.svelte';
	import SeekBar from './player/SeekBar.svelte';
	import Volume from './player/Volume.svelte';
	import TrackInfo from './player/TrackInfo.svelte';
	import TrackActions from './player/TrackActions.svelte';
	import Indicators from './player/Indicators.svelte';
	import EffectsButton from './player/EffectsButton.svelte';
	import * as api from '$lib/api';
	import { flyCover, watchCoverPress } from '$lib/coverfly';

	/** Under the player view: kept but not rendered, so closing has nothing to rebuild. */
	let { covered = false }: { covered?: boolean } = $props();

	// Where the cover is, kept current: theater opening takes this stage down in the same flush that
	// starts it, so there is no moment to measure then. Its picture grows from this rect (`flip`).
	$effect(() => {
		// Re-read when the stage changes shape, tab or song: those move or remove the cover.
		void [stage.tab, size, playback.now?.videoId];
		const note = () => {
			const r = document.querySelector('[data-stage-cover]')?.getBoundingClientRect();
			flip.rect = r && r.width > 0 ? r : null; // no cover on screen: theater just fades its picture in
		};
		const ro = new ResizeObserver(note);
		ro.observe(document.documentElement);
		const cover = document.querySelector('[data-stage-cover]');
		if (cover) ro.observe(cover);
		note();
		return () => ro.disconnect();
	});

	let width = $state(window.innerWidth);
	const path = $derived(page.url.pathname);
	const size = $derived(stageSize(path, width, stage.prefs));
	const narrow = $derived(width < STAGE_MIN_WIDTH);
	const local = $derived(!!playback.now && isLocalId(playback.now.videoId));
	const tab = $derived(local && stage.tab === 'comments' ? 'lyrics' : stage.tab);

	function expand() {
		np.tab = tab;
		np.open = true;
	}
	// Measured before the DOM changes, played after: covers the buttons, page changes and resizes.
	let before: StageBox | null = null;
	$effect.pre(() => {
		size;
		before = untrack(measureStage);
	});
	$effect(() => {
		size;
		untrack(() => animateStage(before, motionMs(420)));
	});

	// Building the full panel (lyrics, queue) costs hundreds of milliseconds, so once built it
	// stays: changing size only shows one shape and skips the other.
	let builtFull = $state(false);
	$effect.pre(() => {
		if (size === 'full') builtFull = true;
	});
	const off = 'pointer-events-none invisible absolute [content-visibility:hidden]';

	/** The rail's open button: the full stage where it fits, else straight to the player view. */
	const openRail = () => (narrow ? expand() : rememberStage(path, 'full'));

	let starting = $state(false);
	async function playSomething() {
		const item = fallbackItem();
		if (starting || !item) return;
		starting = true;
		try {
			await playItem(item);
		} finally {
			starting = false;
		}
	}

	$effect(() => watchCoverPress());

	// The new cover flies in from wherever it was pressed.
	let lastId: string | undefined;
	$effect(() => {
		const id = playback.now?.videoId;
		// A frame later: on the first play the sleeve is only just being drawn.
		if (id && id !== lastId) requestAnimationFrame(flyCover);
		lastId = id;
	});

	// A cover that fails to load leaves the logo tile, not a broken-image glyph.
	let artFailed = $state(false);
	$effect(() => {
		playback.now?.thumbnail;
		artFailed = false;
	});
</script>

<svelte:window bind:innerWidth={width} />

{#snippet cover(px: number)}
	{#if playback.now?.thumbnail && !artFailed}
		<img src={thumb(playback.now.thumbnail, px)} alt="" class="size-full object-cover" onerror={() => (artFailed = true)} />
	{:else}
		<span class="flex size-full items-center justify-center bg-muted text-muted-foreground/25">
			<LogoMark class="size-1/2" />
		</span>
	{/if}
{/snippet}

{#snippet rail(on: boolean)}
	<section data-stage={on ? 'rail' : undefined} inert={!on} style:content-visibility={covered ? 'hidden' : null} aria-label={t('player.now_playing')} class="glass flex w-22 shrink-0 flex-col items-center gap-3 rounded-[1.25rem] py-3 {on ? 'relative z-30' : off}">
		<button data-rail-info data-stage-cover={on || undefined} class="size-14 shrink-0 cursor-pointer overflow-hidden rounded-xl" onclick={openRail} aria-label={t('player.open_player')}>
			{@render cover(160)}
		</button>
		{#if playback.now}
			<!-- The whole song, for the rail that only has room for a sideways title. Shown from the
			     cover or the title (layout.css); the padding bridges the way over to it. -->
			<div data-rail-card class="absolute top-3 left-full z-10 pl-3">
				<div class="bg-popover text-popover-foreground flex w-64 items-center gap-2 p-3">
					<div class="min-w-0 flex-1">
						<p class="line-clamp-3 text-sm font-semibold">{playback.now.title}</p>
						<ArtistLine runs={playback.now.artistRuns} text={playback.now.artists ?? ''} class="block max-w-full text-xs text-muted-foreground" />
						{#if !playback.now.live && playback.duration > 0}
							<p class="mt-1 text-xs tabular-nums text-muted-foreground">{fmtClock(playback.duration / playback.speed)}</p>
						{/if}
					</div>
					{#if !local}
						<Button variant="ghost" size="icon-sm" onclick={() => toggleNowPlayingRating()} aria-label={t('common.like')} title={t('common.like')} aria-pressed={playback.rating === 'like'}>
							<HugeiconsIcon icon={FavouriteIcon} class="ico-like size-4 {playback.rating === 'like' ? 'fill-current text-primary' : 'text-muted-foreground'}" />
						</Button>
					{/if}
				</div>
			</div>
		{/if}
		<div class="flex min-h-0 flex-1 justify-center gap-2 self-stretch py-1">
			<p data-rail-info class="min-h-0 w-5 rotate-180 truncate text-sm font-medium text-muted-foreground [writing-mode:vertical-rl]">
				{playback.now?.title ?? t('player.not_playing')}
			</p>
			{#if playback.now}<SeekBar bare />{/if}
		</div>
		{#if playback.now}
			{#if !link.remote}
				<Button variant="ghost" size="icon-sm" onclick={toggleMute} onwheel={wheelVolume} aria-label={playback.volume === 0 ? t('player.unmute') : t('player.mute')}>
					<HugeiconsIcon icon={VolumeHighIcon} altIcon={VolumeMute02Icon} showAlt={playback.volume === 0} class="ico-volume size-4" />
				</Button>
			{/if}
			<Transport rail />
		{:else}
			<Button size="icon" class="rounded-full" onclick={playSomething} disabled={starting} aria-label={t('player.play')}>
				<HugeiconsIcon icon={PlayIcon} class="size-5" />
			</Button>
		{/if}
		<!-- Apart from the transport, so a hurried Next doesn't open the panel. -->
		<span class="my-1 h-px w-10 shrink-0 bg-foreground/15" aria-hidden="true"></span>
		<Button variant="ghost" size="icon-sm" onclick={openRail} aria-label={t('player.show_stage')} title={t('player.show_stage')}>
			<HugeiconsIcon icon={ArrowRight01Icon} class="ico-fwd size-4" />
		</Button>
	</section>
{/snippet}

{#snippet full(on: boolean)}
	<section data-stage={on ? 'full' : undefined} data-stage-shape="full" inert={!on} style:content-visibility={covered ? 'hidden' : null} aria-label={t('player.now_playing')} class="glass group/stage flex {on ? 'relative' : off} w-[clamp(360px,38%,540px)] shrink-0 flex-col items-center gap-4 overflow-hidden rounded-[1.5rem] px-6 py-5 [@media(max-height:699px)]:gap-2 [@media(max-height:699px)]:py-3">
		{#if playback.now}
			<div class="stage-seg-mark shrink-0 rounded-[10px]">
				<Tabs.Root value={tab} onValueChange={(v) => (stage.tab = v as typeof stage.tab)} class="contents">
				<Tabs.List class="stage-seg">
					<Tabs.Trigger value="lyrics">{t('player.lyrics')}</Tabs.Trigger>
					<Tabs.Trigger value="queue">{t('player.queue')}</Tabs.Trigger>
					{#if !local}<Tabs.Trigger value="comments">{t('player.comments')}</Tabs.Trigger>{/if}
				</Tabs.List>
			</Tabs.Root>
			</div>
		{/if}
		{#if stageGroup(path) !== 'seek'}
			<!-- Out of the way until the pointer or the keyboard is on the stage. -->
			<Button variant="ghost" size="icon-sm" class="absolute top-5 left-3 opacity-0 group-hover/stage:opacity-100 focus-visible:opacity-100" onclick={() => rememberStage(path, 'rail')} aria-label={t('player.hide_stage')} title={t('player.hide_stage')}>
				<HugeiconsIcon icon={ArrowLeft01Icon} class="ico-back size-4" />
			</Button>
		{/if}

		{#if !playback.now}
			<div class="flex flex-1 flex-col items-center justify-center gap-4 text-center">
				<LogoMark class="size-16 text-muted-foreground/30" />
				<p class="text-sm text-muted-foreground">{t('player.not_playing')}</p>
				{#if fallbackItem()}
					<Button class="gap-2 rounded-full" onclick={playSomething} disabled={starting}>
						<HugeiconsIcon icon={PlayIcon} class="size-4" />
						<span class="max-w-60 truncate">{fallbackItem()?.title}</span>
					</Button>
				{/if}
			</div>
		{:else}
			{#if tab === 'lyrics'}
				<!-- Cover and record together are centred; the record shows a fifth of itself past the edge. -->
				<div class="stage-sleeve relative shrink-0 {appearance.vinyl ? 'with-vinyl' : ''}" data-ctx>
					{#if appearance.vinyl}
						<!-- Turns only while music plays and the window is on screen. -->
						<div aria-hidden="true" use:spin={!playback.paused && view.visible} use:tuck={playback.now?.videoId} data-spinning={!playback.paused || undefined} class="stage-vinyl absolute top-2 right-0 rounded-full">
							<span class="absolute inset-[34%] overflow-hidden rounded-full">{@render cover(120)}</span>
						</div>
					{/if}
					<button data-stage-cover={on || undefined} class="stage-cover absolute top-0 left-0 block cursor-pointer overflow-hidden rounded-2xl" data-paused={playback.paused || undefined} onclick={expand} aria-label={t('player.open_player')}>
						<!-- The old sleeve leaves to the left, the new one comes in from the right. -->
						{#key playback.now.videoId}
							<span class="absolute inset-0" in:fly={{ x: api.cameBack() ? -56 : 56, delay: motionMs(150), duration: motionMs(450), easing: backOut }} out:fly={{ x: api.cameBack() ? 24 : -24, duration: motionMs(450) }}>
								{@render cover(544)}
							</span>
						{/key}
					</button>
				</div>
			{/if}

			<div class="flex shrink-0 items-center gap-1 self-stretch" data-ctx>
				<div class="min-w-0 flex-1">
					{#key playback.now.videoId}
						<div in:fly={{ y: 14, duration: motionMs(500), easing: cubicOut }}>
							<TrackInfo titleClass="focus-in font-heading text-[1.625rem] leading-tight font-semibold" artistClass="text-[0.9375rem]" />
						</div>
					{/key}
				</div>
				<TrackActions full />
			</div>

			{#if tab === 'lyrics'}
				<!-- Short windows keep the cover and the controls; the lyrics are one click away. -->
				<div class="tab-in stage-lyrics flex min-h-0 flex-1 flex-col self-stretch [@media(max-height:699px)]:invisible">
					<LyricsView />
				</div>
			{:else}
				<div class="tab-in relative flex min-h-0 flex-1 flex-col self-stretch">
					{#if tab === 'queue'}<QueueList />{:else}<CommentsView />{/if}
				</div>
			{/if}

			<div data-stage-foot={on || undefined} data-deck class="flex shrink-0 flex-col items-center gap-4 self-stretch [@media(max-height:699px)]:gap-2">
				<SeekBar />
				<Transport />
				<!-- -mx-2: the glyphs, not the buttons' padding, line up with the seek row's ends. -->
				<div class="-mx-2 flex items-center justify-between self-stretch">
					<div class="flex items-center gap-1">
						<EffectsButton />
						<KaraokeButton />
						<Indicators />
					</div>
					<div class="flex items-center gap-1">
						{#if !link.remote}<Volume />{/if}
						<Button variant="ghost" size="icon" onclick={() => leaveWindow(openMiniPlayer)} aria-label={t('a11y.toggle_mini')} title={t('a11y.toggle_mini')}>
							<HugeiconsIcon icon={PictureInPicture01Icon} class="ico-pip size-[1.125rem]" />
						</Button>
						<Button variant="ghost" size="icon" onclick={expand} aria-label={t('player.open_player')} title="{t('player.open_player')} ({MOD}E)">
							<HugeiconsIcon icon={ArrowExpand01Icon} class="ico-grow size-[1.125rem]" />
						</Button>
					</div>
				</div>
			</div>
		{/if}
	</section>
{/snippet}

{@render rail(size === 'rail')}
{#if builtFull}{@render full(size === 'full')}{/if}

