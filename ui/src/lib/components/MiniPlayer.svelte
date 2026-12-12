<script lang="ts">
	// The whole UI of the mini-player window (Rust `mini.rs`). It is the same SPA as the main
	// window — the root layout picks this instead of the app chrome when the window label is
	// `mini` — so it reads the same `playback` store and calls the same commands. Nothing here is
	// mini-specific state.
	//
	// The window is undecorated and transparent, so this component *is* the window: it paints the
	// rounded card, and `data-tauri-drag-region="deep"` makes every part of it a drag handle
	// except the controls (Tauri's drag script stops at buttons and inputs on its own).
	//
	// Two layouts, full (600x200) and compact (360x104, #301). Which one is the window's width:
	// Rust sizes the window and remembers the choice, so the mode has exactly one copy.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		PreviousIcon,
		NextIcon,
		PlayIcon,
		PauseIcon,
		RepeatIcon,
		RepeatOne01Icon,
		ThumbsUpIcon,
		ThumbsDownIcon,
		MaximizeScreenIcon,
		VolumeHighIcon,
		VolumeMute02Icon,
		MinimizeIcon,
		ArrowExpand01Icon,
		MoreHorizontalIcon,
		GoBackward15SecIcon,
		GoForward15SecIcon
	} from '@hugeicons/core-free-icons';
	import LogoMark from './LogoMark.svelte';
	import LimusicLoader from './LimusicLoader.svelte';
	import { fade } from 'svelte/transition';
	import * as Popover from '$lib/components/ui/popover';
	import { slideMark } from '$lib/slidemark';
	import { appearance, motionMs } from '$lib/theme.svelte';
	import * as api from '$lib/api';
	import { playback, commitVolume, cycleRepeat, dragVolume, pendingPlay, SKIP_SECS, skipBy, toggleMute, toggleNowPlayingRating, wheelVolume, prefs } from '$lib/player.svelte';
	import { thumb } from '$lib/thumb';
	import LyricsView from './LyricsView.svelte';
	import M3SeekWave from './M3SeekWave.svelte';
	import Marquee from './Marquee.svelte';
	import { t } from '$lib/i18n.svelte';
	import LiveBadge from './LiveBadge.svelte';
	import ShuffleMark from './ShuffleMark.svelte';

	// Which of the two the right column is showing. Local, and reset when the widget is destroyed:
	// nothing here is worth persisting. The queue is the default because it is the cheaper view —
	// lyrics only fetch (and run the karaoke clock) while this is 'lyrics'.
	let tab = $state<'queue' | 'lyrics'>('queue');

	// This window has its own JS state and `initApp(true)` stops short of the settings, so without
	// this the widget never asked for a translation.
	api.getSettings()
		.then((s) => {
			prefs.lyricsTranslate = s.lyrics_translate === 'true';
		})
		.catch(() => {});

	const now = $derived(playback.now);
	const shuffleOn = $derived(playback.queue.shuffle ?? false);
	const dynamicOn = $derived(shuffleOn && !!playback.queue.dynamic);
	const shuffleLabel = $derived(t(dynamicOn ? 'player.dynamic_shuffle' : 'player.shuffle'));
	const repeat = $derived(playback.queue.repeat ?? 'off');
	// A podcast episode (#500): the full layout's shuffle and repeat become the 15-second skips.
	// No speed here, there is no room for its menu; the main window has it.
	const episode = $derived(!!playback.now?.isEpisode);
	// A local file has no YouTube identity, so there is nothing to like (see api.isLocalId).
	const likeable = $derived(!!now && !api.isLocalId(now.videoId));

	// Zoom never applies to this window, so CSS pixels are the logical size Rust set: 600 or 360.
	let width = $state(window.innerWidth);
	const compact = $derived(width < 480);
	// A dead or expired cover URL falls back to nothing drawn (full layout) or the plain logo tile
	// (compact), never the browser's broken-image icon. Shared between the two layouts: only one
	// is ever mounted at a time. Re-arms on every track change, mirroring HomeHero's backdrop.
	let artFailed = $state(false);
	$effect(() => {
		now?.videoId;
		artFailed = false;
	});
	// Same story for the upcoming-queue thumbnails, one flag per track since several rows are on
	// screen at once.
	let queueThumbFailed = $state<Set<string>>(new Set());
	// A failed resize leaves the window, and so the layout, as it was: nothing to roll back.
	const setCompact = (on: boolean) => api.setMiniCompact(on).catch(() => {});
	// The compact widget's position line. Clamped: a position tick can land past a stale duration.
	const progress = $derived(
		playback.duration ? Math.min(1, playback.position / playback.duration) : 0
	);

	// Three rows: enough to see what is next without turning the widget into a list. Real queue
	// indices so a click can jump to them.
	const upcoming = $derived.by(() => {
		const { items, currentIndex } = playback.queue;
		return items
			.slice(currentIndex + 1, currentIndex + 4)
			.map((item, k) => ({ item, index: currentIndex + 1 + k }));
	});

	// Every plain icon button: a 32px round target (the glyph stays 16), flex-centred so neighbours
	// line up, with a visible keyboard focus ring.
	const iconBtn =
		'flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
	const playBtn =
		'flex shrink-0 cursor-pointer items-center justify-center rounded-full bg-primary text-primary-foreground transition-colors hover:bg-primary/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-card disabled:cursor-wait disabled:opacity-60';
	let menuOpen = $state(false);

	// Pop the thumb once when liking (not when clearing it), same as the player bar.
	let justLiked = $state(false);
	function toggleLike() {
		if (playback.rating !== 'like') justLiked = true;
		toggleNowPlayingRating();
	}

	// Seek: hold the dragged value locally so incoming position ticks can't yank the thumb out
	// from under the pointer; only invoke the seek on release.
	let seekDrag = $state<number | null>(null);
	// Match the main player's tempo-adjusted timeline; retain track seconds for mpv seeks.
	const shownPosition = $derived((seekDrag ?? playback.position) / playback.speed);
	const shownDuration = $derived(playback.duration / playback.speed);

	function onSeekInput(e: Event) {
		seekDrag = Number((e.target as HTMLInputElement).value) * playback.speed;
	}
	function onSeekCommit(e: Event) {
		const v = Number((e.target as HTMLInputElement).value) * playback.speed;
		playback.position = v;
		seekDrag = null;
		api.seek(v);
	}
</script>

<svelte:window bind:innerWidth={width} />

<!-- The cover: a real rounded square now, not a bleed behind the text, so nothing here needs a mask.
     Keyed so a track change cross-fades. -->
{#snippet cover(cls: string)}
	<div
		class="relative shrink-0 overflow-hidden bg-muted ring-1 ring-foreground/10 {cls} {appearance.livingCover
			? 'living-cover'
			: ''}"
		data-paused={playback.paused ? '' : undefined}
	>
		{#key now?.videoId}
			{#if now?.thumbnail && !artFailed}
				<img
					src={thumb(now.thumbnail, 240)}
					alt=""
					in:fade={{ duration: motionMs(300) }}
					class="pointer-events-none absolute inset-0 size-full object-cover"
					onerror={() => (artFailed = true)}
				/>
			{:else}
				<div class="absolute inset-0 flex items-center justify-center text-muted-foreground/30">
					<LogoMark class="size-3/4" />
				</div>
			{/if}
		{/key}
	</div>
{/snippet}

<!-- prev / play / next: the only controls the card always shows. -->
{#snippet transport(playSize: string)}
	<button class={iconBtn} onclick={() => api.prevTrack()} aria-label={t('a11y.previous')}>
		<HugeiconsIcon icon={PreviousIcon} class="h-4 w-4" />
	</button>
	<button
		class="{playBtn} {playSize}"
		onclick={() => api.togglePause()}
		disabled={!!pendingPlay.videoId}
		aria-label={playback.paused ? t('player.play') : t('player.pause')}
	>
		{#if pendingPlay.videoId}
			<LimusicLoader class="h-4 w-4 text-primary-foreground" />
		{:else}
			<!-- HugeiconsIcon freezes `icon` at mount: swap through altIcon/showAlt. -->
			<HugeiconsIcon icon={PauseIcon} altIcon={PlayIcon} showAlt={playback.paused} class="h-4 w-4" />
		{/if}
	</button>
	<button class={iconBtn} onclick={() => api.nextTrack()} aria-label={t('a11y.next')}>
		<HugeiconsIcon icon={NextIcon} class="h-4 w-4" />
	</button>
{/snippet}

<!-- Everything secondary lives behind one "..." button: volume, ratings, shuffle/repeat (or the
     episode skips), resize and the way back to the app. -->
{#snippet more()}
	<Popover.Root bind:open={menuOpen}>
		<Popover.Trigger
			class="{iconBtn} {menuOpen ? 'bg-muted text-foreground' : ''}"
			aria-label={t('player.more_controls')}
			title={t('player.more_controls')}
		>
			<HugeiconsIcon icon={MoreHorizontalIcon} class="h-5 w-5" />
		</Popover.Trigger>
		<Popover.Content
			side={compact ? 'left' : 'bottom'}
			align={compact ? 'start' : 'end'}
			sideOffset={4}
			collisionPadding={8}
			class="w-60 gap-2 p-2"
		>
			<div class="flex items-center gap-2" role="group" aria-label={t('a11y.volume')}>
				<button
					class={iconBtn}
					onclick={toggleMute}
					aria-label={playback.volume === 0 ? t('player.unmute') : t('player.mute')}
				>
					<HugeiconsIcon
						icon={VolumeHighIcon}
						altIcon={VolumeMute02Icon}
						showAlt={playback.volume === 0}
						class="h-4 w-4"
					/>
				</button>
				<input
					type="range"
					class="range min-w-0 flex-1"
					style="--pct:{playback.volume}%"
					min="0"
					max="100"
					value={playback.volume}
					oninput={(e) => dragVolume(Number(e.currentTarget.value))}
					onchange={(e) => commitVolume(Number(e.currentTarget.value))}
					onwheel={wheelVolume}
					aria-label={t('a11y.volume')}
				/>
			</div>
			<div class="flex items-center justify-between">
				{#if likeable}
					<button
						class="{iconBtn} {playback.rating === 'like' ? 'text-primary' : ''}"
						onclick={toggleLike}
						aria-label={playback.rating === 'like' ? t('player.remove_from_liked') : t('player.save_to_liked')}
						aria-pressed={playback.rating === 'like'}
					>
						<span
							class="flex"
							class:animate-heart-pop={justLiked}
							onanimationend={() => (justLiked = false)}
						>
							<HugeiconsIcon
								icon={ThumbsUpIcon}
								class="h-4 w-4 {playback.rating === 'like' ? 'fill-current' : ''}"
							/>
						</span>
					</button>
					<!-- Dislike skips the track and drops it from the queue (see dropDisliked). -->
					<button
						class="{iconBtn} {playback.rating === 'dislike' ? 'text-primary' : ''}"
						onclick={() => toggleNowPlayingRating('dislike')}
						aria-label={playback.rating === 'dislike' ? t('player.remove_dislike') : t('common.dislike')}
						aria-pressed={playback.rating === 'dislike'}
					>
						<HugeiconsIcon
							icon={ThumbsDownIcon}
							class="h-4 w-4 {playback.rating === 'dislike' ? 'fill-current' : ''}"
						/>
					</button>
				{/if}
				{#if episode}
					<button
						class={iconBtn}
						onclick={() => skipBy(-SKIP_SECS)}
						aria-label={t('player.skip_back', { seconds: SKIP_SECS })}
						title={t('player.skip_back', { seconds: SKIP_SECS })}
					>
						<HugeiconsIcon icon={GoBackward15SecIcon} class="h-4 w-4" />
					</button>
					<button
						class={iconBtn}
						onclick={() => skipBy(SKIP_SECS)}
						aria-label={t('player.skip_forward', { seconds: SKIP_SECS })}
						title={t('player.skip_forward', { seconds: SKIP_SECS })}
					>
						<HugeiconsIcon icon={GoForward15SecIcon} class="h-4 w-4" />
					</button>
				{:else}
					<button
						class="{iconBtn} {shuffleOn ? 'text-primary' : ''}"
						onclick={() => api.toggleShuffle()}
						aria-label={shuffleLabel}
						title={shuffleLabel}
						aria-pressed={shuffleOn}
					>
						<ShuffleMark dynamic={dynamicOn} class="h-4 w-4" />
					</button>
					<button
						class="{iconBtn} {repeat !== 'off' ? 'text-primary' : ''}"
						onclick={cycleRepeat}
						aria-label={t('player.repeat_state', {
							state: repeat === 'off' ? t('player.repeat_off') : repeat === 'one' ? t('player.repeat_one') : t('player.repeat_all')
						})}
						aria-pressed={repeat !== 'off'}
					>
						<HugeiconsIcon
							icon={RepeatIcon}
							altIcon={RepeatOne01Icon}
							showAlt={repeat === 'one'}
							class="h-4 w-4"
						/>
					</button>
				{/if}
				<button
					class={iconBtn}
					onclick={() => setCompact(!compact)}
					title={compact ? t('player.mini_expand') : t('player.mini_shrink')}
					aria-label={compact ? t('player.mini_expand') : t('player.mini_shrink')}
				>
					<HugeiconsIcon icon={compact ? ArrowExpand01Icon : MinimizeIcon} class="h-4 w-4" />
				</button>
				<!-- Back to the app. The command destroys this very window, so its reply lands nowhere:
				     the rejection is swallowed rather than left dangling. -->
				<button
					class={iconBtn}
					onclick={() => api.closeMini().catch(() => {})}
					title={t('common.back')}
					aria-label={t('common.back')}
				>
					<HugeiconsIcon icon={MaximizeScreenIcon} class="h-4 w-4" />
				</button>
			</div>
		</Popover.Content>
	</Popover.Root>
{/snippet}

<!-- h-screen/w-screen: the window has no chrome, so this fills it exactly and rounds its corners
     (the compositor can't round an undecorated window for us, same trick as the main window).
     The card rises in once (opacity + translate only); the rest of its contents follow a step later. -->
<div
	data-tauri-drag-region="deep"
	class="card-in relative flex h-screen w-screen select-none overflow-hidden rounded-2xl border border-border/60 bg-card text-foreground"
>
	{#if compact}
		<div class="flex min-w-0 flex-1 items-center gap-3 p-4">
			{@render cover('size-[72px] rounded-lg')}
			<div class="enter flex h-[72px] min-w-0 flex-1 flex-col justify-between" style="--i:1">
				{#key now?.videoId}<div class="enter min-w-0">
					<Marquee
						text={now?.title ?? t('player.not_playing')}
						class="font-heading text-sm font-semibold leading-5"
					/>
					<Marquee text={now?.artists ?? ''} class="text-xs leading-4 text-muted-foreground" />
				</div>{/key}
				<div class="flex items-center gap-1">
					{@render transport('size-9')}
					<span class="ms-auto">{@render more()}</span>
				</div>
			</div>
		</div>
		<!-- Position, as a line along the bottom edge. Display only; scaleX so a tick repaints the
		     line without laying anything out. -->
		{#if !now?.live}
			<div
				class="pointer-events-none absolute inset-x-0 bottom-0 h-0.5 origin-left bg-primary rtl:origin-right"
				style="transform:scaleX({progress})"
			></div>
		{/if}
	{:else}
		<div class="flex min-w-0 flex-1 flex-col justify-center gap-4 py-5 ps-5 pe-4">
			<div class="flex min-w-0 items-center gap-4">
				{@render cover('size-24 rounded-xl')}
				<div class="enter flex h-24 min-w-0 flex-1 flex-col justify-between" style="--i:1">
					{#key now?.videoId}<div class="enter min-w-0">
						<Marquee
							text={now?.title ?? t('player.not_playing')}
							class="font-heading text-base font-semibold leading-6"
						/>
						<Marquee text={now?.artists ?? ''} class="text-sm leading-5 text-muted-foreground" />
					</div>{/key}
					<div class="-ms-2 flex items-center gap-1">{@render transport('size-10')}</div>
				</div>
			</div>

			<div class="enter" style="--i:2">
				{#if now?.live}
					<div class="flex h-4 items-center justify-center">
						<LiveBadge />
					</div>
				{:else}
					<div
						class="m3-seek relative flex min-w-0 items-center"
						style="--pct:{shownDuration ? (shownPosition / shownDuration) * 100 : 0}%"
					>
						<M3SeekWave
							pct={shownDuration > 0 ? Math.min(1, Math.max(0, shownPosition / shownDuration)) : 0}
							paused={playback.paused}
							duration={shownDuration}
							dragging={seekDrag !== null}
						/>
						<input
							type="range"
							class="range min-w-0 flex-1"
							style="--pct:{shownDuration ? (shownPosition / shownDuration) * 100 : 0}%"
							min="0"
							max={shownDuration || 0}
							value={shownPosition}
							oninput={onSeekInput}
							onchange={onSeekCommit}
							aria-label={t('a11y.seek')}
						/>
					</div>
				{/if}
			</div>
		</div>

		<!-- Right: queue or lyrics, one at a time. A hairline, not a different surface. -->
		<div class="enter flex w-56 shrink-0 flex-col gap-2 border-s border-border/60 py-4 ps-3 pe-3" style="--i:3">
			<div class="flex items-center justify-between">
				<div
					use:slideMark
					role="tablist"
					class="flex items-center gap-1"
					style="--mark-bg:var(--muted)"
				>
					{#each ['queue', 'lyrics'] as const as id (id)}
						<button
							role="tab"
							aria-selected={tab === id}
							class="h-8 cursor-pointer rounded-full px-3 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring {tab === id
								? 'text-foreground'
								: 'text-muted-foreground hover:text-foreground'}"
							onclick={() => (tab = id)}
						>
							{t(id === 'queue' ? 'player.queue' : 'player.lyrics')}
						</button>
					{/each}
				</div>
				{@render more()}
			</div>

			<!-- The two views overlap while one fades out and the other in. -->
			<div class="relative min-h-0 flex-1" role="tabpanel">
				{#if tab === 'lyrics'}
					<div class="absolute inset-0 flex flex-col overflow-hidden" transition:fade={{ duration: motionMs(200) }}>
						<LyricsView compact />
					</div>
				{/if}
				{#if tab === 'queue'}
					<div class="absolute inset-0 flex flex-col gap-1 overflow-hidden" transition:fade={{ duration: motionMs(200) }}>
						{#each upcoming as { item, index } (item.video_id + index)}
							<button
								class="flex h-10 shrink-0 cursor-pointer items-center gap-3 rounded-lg px-2 text-start transition-colors hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
								onclick={() => api.playIndex(index)}
								title={item.title}
							>
								{#if item.thumbnail && !queueThumbFailed.has(item.video_id + index)}
									<img
										src={thumb(item.thumbnail, 64)}
										alt=""
										style="max-width:none"
										class="size-8 shrink-0 rounded-md object-cover"
										onerror={() =>
											(queueThumbFailed = new Set(queueThumbFailed).add(item.video_id + index))}
									/>
								{:else}
									<div
										class="flex size-8 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground/30"
									>
										<LogoMark class="size-3/4" />
									</div>
								{/if}
								<span class="truncate text-xs">{item.title}</span>
							</button>
						{:else}
							<p class="px-2 py-2 text-xs text-muted-foreground">{t('player.empty_queue')}</p>
						{/each}
					</div>
				{/if}
			</div>
		</div>
	{/if}
</div>

<style>
	/* Once, on open and on a size switch: opacity and translate only, on the token durations (so
	   Motion = Off and reduced motion zero it). */
	.card-in {
		animation: card-in var(--dur-slow) var(--ease-out) backwards;
	}
	@keyframes card-in {
		from {
			opacity: 0;
			translate: 0 12px;
		}
	}
</style>
