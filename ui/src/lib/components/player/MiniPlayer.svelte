<script lang="ts">
	import PlayPauseIcon from './PlayPauseIcon.svelte';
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
		RepeatIcon,
		RepeatOne01Icon,
		FavouriteIcon,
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
	import LogoMark from '../shell/LogoMark.svelte';
	import LimusicLoader from '../shell/LimusicLoader.svelte';
	import { fade } from 'svelte/transition';
	import * as Popover from '$lib/components/ui/popover';
	import { slideMark } from '$lib/motion/slidemark';
	import { appearance, motionMs } from '$lib/theme/theme.svelte';
	import * as api from '$lib/api';
	import { playback, commitVolume, cycleRepeat, dragVolume, pendingPlay, trackLoading, SKIP_SECS, skipBy, toggleMute, toggleNowPlayingRating, wheelVolume, prefs } from '$lib/player/player.svelte';
	import { thumb } from '$lib/library/thumb';
	import LyricsView from '../lyrics/LyricsView.svelte';
	import M3SeekWave from './M3SeekWave.svelte';
	import Marquee from '../shell/Marquee.svelte';
	import { t } from '$lib/i18n.svelte';
	import LiveBadge from '../shell/LiveBadge.svelte';
	import ShuffleMark from './ShuffleMark.svelte';
	import { MOD, MUTE_COMBO } from '$lib/system/shortcuts';
	import { fmtClock } from '$lib/player/clock';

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

	// Every plain icon button: flex-centred so neighbours line up, with a visible keyboard focus ring.
	// Size and colour are added by each kind, so two utilities never fight over one.
	const iconBase =
		'relative flex shrink-0 cursor-pointer items-center justify-center rounded-full transition-colors hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
	const iconBtn = `${iconBase} size-8 text-muted-foreground hover:text-foreground`;
	// Previous and next are the second thing reached for: bigger and at full contrast.
	const skipBtn = `${iconBase} size-9 text-foreground`;
	// Shuffle and repeat say they are on with colour and a dot, so colour is not the only sign.
	const toggleBtn = `${iconBtn} aria-pressed:text-primary aria-pressed:after:absolute aria-pressed:after:bottom-0.5 aria-pressed:after:size-1 aria-pressed:after:rounded-full aria-pressed:after:bg-primary`;
	// Native tooltip text: what the control does, then its key (shortcuts.ts).
	const hint = (label: string, keys: string) => `${label} (${keys})`;
	// Where the pointer is along the seek bar, 0..1, for the time under it.
	let hoverAt = $state<number | null>(null);
	function onSeekHover(e: PointerEvent) {
		const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
		hoverAt = Math.min(1, Math.max(0, (e.clientX - box.left) / box.width));
	}
	// Back to the app. The command destroys this very window, so its reply lands nowhere: the
	// rejection is swallowed rather than left dangling.
	const openApp = () => api.closeMini().catch(() => {});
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

<!-- The cover is also the way back to the app; the mark over it on hover says so. -->
{#snippet coverButton(cls: string, round: string)}
	<button
		class="group/cover relative shrink-0 cursor-pointer {round} focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
		onclick={openApp}
		title={t('player.mini_back')}
		aria-label={t('player.mini_back')}
	>
		{@render cover(`${cls} ${round}`)}
		<span class="absolute inset-0 flex items-center justify-center bg-black/50 text-white opacity-0 group-hover/cover:shown group-focus-visible/cover:shown {round}">
			<HugeiconsIcon icon={MaximizeScreenIcon} class="ico-grow size-5" />
		</span>
	</button>
{/snippet}

<!-- prev / play / next. -->
{#snippet transport(playSize: string)}
	<button class={skipBtn} onclick={() => api.prevTrack()} aria-label={t('a11y.previous')} title={hint(t('a11y.previous'), `${MOD}D`)}>
		<HugeiconsIcon icon={PreviousIcon} strokeWidth={2} class="ico-prev h-5 w-5" />
	</button>
	<button
		data-lacquer
		class="{playBtn} {playSize}"
		onclick={() => api.togglePause()}
		disabled={!!pendingPlay.videoId}
		aria-label={playback.paused ? t('player.play') : t('player.pause')}
		title={hint(playback.paused ? t('player.play') : t('player.pause'), 'Space')}
	>
		{#if trackLoading()}
			<LimusicLoader class="h-4 w-4 text-primary-foreground" />
		{:else}
			<!-- HugeiconsIcon freezes `icon` at mount: swap through altIcon/showAlt. -->
			<PlayPauseIcon paused={playback.paused} class="h-5 w-5" />
		{/if}
	</button>
	<button class={skipBtn} onclick={() => api.nextTrack()} aria-label={t('a11y.next')} title={hint(t('a11y.next'), `${MOD}F`)}>
		<HugeiconsIcon icon={NextIcon} strokeWidth={2} class="ico-next h-5 w-5" />
	</button>
{/snippet}

{#snippet like()}
	{#if likeable}
		{@const label = playback.rating === 'like' ? t('player.remove_from_liked') : t('player.save_to_liked')}
		<button
			class="{iconBtn} aria-pressed:text-primary"
			onclick={toggleLike}
			aria-label={label}
			title={hint(label, `${MOD}L`)}
			aria-pressed={playback.rating === 'like'}
		>
			<span class="flex" class:animate-heart-pop={justLiked} onanimationend={() => (justLiked = false)}>
				<HugeiconsIcon icon={FavouriteIcon} class="ico-like h-4 w-4 {playback.rating === 'like' ? 'fill-current' : ''}" />
			</span>
		</button>
	{/if}
{/snippet}

<!-- Shuffle and repeat, or an episode's two skips: the left one and the right one. -->
{#snippet before()}
	{#if episode}
		<button
			class={iconBtn}
			onclick={() => skipBy(-SKIP_SECS)}
			aria-label={t('player.skip_back', { seconds: SKIP_SECS })}
			title={t('player.skip_back', { seconds: SKIP_SECS })}
		>
			<HugeiconsIcon icon={GoBackward15SecIcon} class="ico-back h-4 w-4" />
		</button>
	{:else}
		<button
			class={toggleBtn}
			onclick={() => api.toggleShuffle()}
			aria-label={shuffleLabel}
			title={hint(shuffleLabel, `${MOD}S`)}
			aria-pressed={shuffleOn}
		>
			<ShuffleMark dynamic={dynamicOn} class="h-4 w-4" />
		</button>
	{/if}
{/snippet}
{#snippet after()}
	{#if episode}
		<button
			class={iconBtn}
			onclick={() => skipBy(SKIP_SECS)}
			aria-label={t('player.skip_forward', { seconds: SKIP_SECS })}
			title={t('player.skip_forward', { seconds: SKIP_SECS })}
		>
			<HugeiconsIcon icon={GoForward15SecIcon} class="ico-fwd h-4 w-4" />
		</button>
	{:else}
		{@const label = t('player.repeat_state', {
			state: repeat === 'off' ? t('player.repeat_off') : repeat === 'one' ? t('player.repeat_one') : t('player.repeat_all')
		})}
		<button
			class={toggleBtn}
			onclick={cycleRepeat}
			aria-label={label}
			title={hint(label, `${MOD}R`)}
			aria-pressed={repeat !== 'off'}
		>
			<HugeiconsIcon icon={RepeatIcon} altIcon={RepeatOne01Icon} showAlt={repeat === 'one'} class="ico-spin h-4 w-4" />
		</button>
	{/if}
{/snippet}

<!-- Behind one "..." button: volume, dislike, resize, and on the compact card back to the app and
     the shuffle and repeat it has no room for. -->
{#snippet more()}
	<Popover.Root bind:open={menuOpen}>
		<Popover.Trigger
			class="{iconBtn} {menuOpen ? 'bg-muted' : ''}"
			aria-label={t('player.more_controls')}
			title={t('player.more_controls')}
		>
			<HugeiconsIcon icon={MoreHorizontalIcon} class="ico-more h-5 w-5" />
		</Popover.Trigger>
		<Popover.Content
			side={compact ? 'left' : 'bottom'}
			align={compact ? 'start' : 'end'}
			sideOffset={4}
			collisionPadding={8}
			class="w-52 gap-1 p-1.5"
		>
			<div class="flex items-center gap-1" role="group" aria-label={t('a11y.volume')}>
				<button
					class={iconBtn}
					onclick={toggleMute}
					aria-label={playback.volume === 0 ? t('player.unmute') : t('player.mute')}
					title={hint(playback.volume === 0 ? t('player.unmute') : t('player.mute'), MUTE_COMBO)}
				>
					<HugeiconsIcon icon={VolumeHighIcon} altIcon={VolumeMute02Icon} showAlt={playback.volume === 0} class="ico-volume h-4 w-4" />
				</button>
				<input
					type="range"
					class="range thumb-always min-w-0 flex-1"
					style="--pct:{playback.volume}%"
					min="0"
					max="100"
					value={playback.volume}
					oninput={(e) => dragVolume(Number(e.currentTarget.value))}
					onchange={(e) => commitVolume(Number(e.currentTarget.value))}
					onwheel={wheelVolume}
					aria-label={t('a11y.volume')}
					title={hint(t('a11y.volume'), '↑ / ↓')}
				/>
				<span class="w-8 shrink-0 text-right text-[11px] tabular-nums text-muted-foreground" aria-hidden="true">{Math.round(playback.volume)}%</span>
			</div>
			<div class="flex items-center justify-between border-t pt-1">
				{#if compact}
					{@render before()}
					{@render after()}
				{/if}
				{#if likeable}
					<!-- Dislike skips the track and drops it from the queue (see dropDisliked). -->
					<button
						class="{iconBtn} aria-pressed:text-primary"
						onclick={() => toggleNowPlayingRating('dislike')}
						aria-label={playback.rating === 'dislike' ? t('player.remove_dislike') : t('common.dislike')}
						title={playback.rating === 'dislike' ? t('player.remove_dislike') : t('common.dislike')}
						aria-pressed={playback.rating === 'dislike'}
					>
						<HugeiconsIcon icon={ThumbsDownIcon} class="ico-dislike h-4 w-4 {playback.rating === 'dislike' ? 'fill-current' : ''}" />
					</button>
				{/if}
				<button
					class={iconBtn}
					onclick={() => setCompact(!compact)}
					title={compact ? t('player.mini_expand') : t('player.mini_shrink')}
					aria-label={compact ? t('player.mini_expand') : t('player.mini_shrink')}
				>
					<HugeiconsIcon icon={compact ? ArrowExpand01Icon : MinimizeIcon} class="ico-{compact ? 'grow' : 'shrink'} h-4 w-4" />
				</button>
				{#if compact}
					<button class={iconBtn} onclick={openApp} title={t('player.mini_back')} aria-label={t('player.mini_back')}>
						<HugeiconsIcon icon={MaximizeScreenIcon} class="ico-grow h-4 w-4" />
					</button>
				{/if}
			</div>
		</Popover.Content>
	</Popover.Root>
{/snippet}

<!-- h-screen/w-screen: the window has no chrome, so this fills it exactly and rounds its corners
     (the compositor can't round an undecorated window for us, same trick as the main window).
     The card rises in once (opacity + translate only); the rest of its contents follow a step later. -->
<div
	data-tauri-drag-region="deep"
	class="card-in relative flex h-screen w-screen select-none flex-col overflow-hidden rounded-2xl border border-border bg-card text-foreground"
>
	{#if compact}
		<div class="flex min-h-0 flex-1 items-center gap-3 p-3">
			{@render coverButton('size-20', 'rounded-lg')}
			<div class="enter flex h-20 min-w-0 flex-1 flex-col justify-between" style="--i:1">
				{#key now?.videoId}<div class="enter min-w-0" title={[now?.title, now?.artists].filter(Boolean).join(' · ')}>
					<Marquee
						text={now?.title ?? t('player.not_playing')}
						class="focus-in font-heading text-sm font-semibold leading-5"
					/>
					<Marquee text={now?.artists ?? ''} class="text-xs leading-4 text-muted-foreground" />
				</div>{/key}
				<div class="-ms-2 flex items-center gap-0.5">
					{@render transport('size-9')}
					{@render like()}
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
		<div class="flex min-h-0 flex-1">
			<div class="flex min-w-0 flex-1 items-start gap-4 ps-5 pe-3 pt-3 pb-1">
				{@render coverButton('size-24', 'rounded-xl')}
				<div class="enter flex min-h-24 self-stretch min-w-0 flex-1 flex-col justify-between" style="--i:1">
					{#key now?.videoId}<div class="enter min-w-0" title={[now?.title, now?.artists].filter(Boolean).join(' · ')}>
						<Marquee
							text={now?.title ?? t('player.not_playing')}
							class="focus-in font-heading text-base font-semibold leading-5"
						/>
						<Marquee text={now?.artists ?? ''} class="text-sm leading-[1.125rem] text-muted-foreground" />
						{#if playback.queue.sourceName}
							<p class="truncate text-[0.6875rem] leading-4 text-muted-foreground">
								{t('player.mini_from', { name: playback.queue.sourceName })}
							</p>
						{/if}
					</div>{/key}
					<div class="-ms-2 flex items-center">
						{@render before()}
						{@render transport('size-10')}
						{@render after()}
						{@render like()}
					</div>
				</div>
			</div>

			<!-- Right: queue or lyrics, one at a time. A hairline, not a different surface. -->
			<div class="enter flex w-56 shrink-0 flex-col gap-1 border-s border-foreground/15 pt-3 ps-3 pe-3" style="--i:3">
				<div class="flex items-center justify-between gap-2">
					<div
						use:slideMark
						role="tablist"
						class="flex min-w-0 items-center gap-0.5 rounded-full bg-foreground/5 p-0.5"
						style="--mark-bg:color-mix(in oklab, var(--foreground) 14%, transparent)"
					>
						{#each ['queue', 'lyrics'] as const as id (id)}
							<button
								role="tab"
								aria-selected={tab === id}
								class="h-7 min-w-0 cursor-pointer truncate rounded-full px-3 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring {tab === id
									? 'text-foreground'
									: 'text-muted-foreground hover:text-foreground'}"
								onclick={() => (tab = id)}
							>
								{t(id === 'queue' ? 'player.queue' : 'player.lyrics')}
							</button>
						{/each}
					</div>
					<div class="flex shrink-0 items-center">
						<button class={iconBtn} onclick={openApp} title={t('player.mini_back')} aria-label={t('player.mini_back')}>
							<HugeiconsIcon icon={MaximizeScreenIcon} class="ico-grow h-4 w-4" />
						</button>
						{@render more()}
					</div>
				</div>

				<!-- The two views overlap while one fades out and the other in. -->
				<div class="relative min-h-0 flex-1" role="tabpanel">
					{#if tab === 'lyrics'}
						<div class="absolute inset-0 flex flex-col overflow-hidden" transition:fade={{ duration: motionMs(200) }}>
							<LyricsView compact />
						</div>
					{/if}
					{#if tab === 'queue'}
						<div class="absolute inset-0 flex flex-col gap-0.5 overflow-hidden" transition:fade={{ duration: motionMs(200) }}>
							{#each upcoming as { item, index } (item.video_id + index)}
								<button
									class="flex h-9 shrink-0 cursor-pointer items-center gap-2.5 rounded-lg px-1.5 text-start transition-colors hover:bg-muted focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
									onclick={() => api.playIndex(index)}
									title="{item.title} · {item.artists}"
								>
									{#if item.thumbnail && !queueThumbFailed.has(item.video_id + index)}
										<img data-fallback
											src={thumb(item.thumbnail, 64)}
											alt=""
											style="max-width:none"
											class="size-7 shrink-0 rounded-md object-cover"
											onerror={() =>
												(queueThumbFailed = new Set(queueThumbFailed).add(item.video_id + index))}
										/>
									{:else}
										<div
											class="flex size-7 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground/30"
										>
											<LogoMark class="size-3/4" />
										</div>
									{/if}
									<span class="min-w-0 flex-1">
										<span class="block truncate text-xs leading-4 font-medium">{item.title}</span>
										<span class="block truncate text-[0.6875rem] leading-4 text-muted-foreground">{item.artists}</span>
									</span>
								</button>
							{:else}
								<p class="px-2 py-2 text-xs text-muted-foreground">{t('player.empty_queue')}</p>
							{/each}
						</div>
					{/if}
				</div>
			</div>
		</div>

		<!-- The seek bar runs the whole card, with the time gone by and the length at its ends. -->
		<div class="enter flex h-8 shrink-0 items-center gap-2 px-5 pb-2 text-[0.6875rem] font-medium tabular-nums text-foreground/80" style="--i:2">
			{#if now?.live}
				<div class="flex flex-1 justify-center">
					<LiveBadge />
				</div>
			{:else}
				<span class="min-w-[4ch] text-right">{fmtClock(shownPosition)}</span>
				<div
					class="m3-seek wavy relative flex min-w-0 flex-1 items-center"
					style="--pct:{shownDuration ? (shownPosition / shownDuration) * 100 : 0}%"
					role="presentation"
					onpointermove={onSeekHover}
					onpointerleave={() => (hoverAt = null)}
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
					{#if hoverAt !== null && shownDuration}
						<span
							class="pointer-events-none absolute bottom-full mb-0.5 -translate-x-1/2 rounded-md border bg-popover px-1.5 text-popover-foreground"
							style="left:{hoverAt * 100}%">{fmtClock(hoverAt * shownDuration)}</span
						>
					{/if}
				</div>
				<span class="min-w-[4ch]">{fmtClock(shownDuration)}</span>
			{/if}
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
