<script module lang="ts">
	import * as windowApi from '$lib/api';
	import { latest } from '$lib/system/latest';

	const fullScreen = latest(windowApi.theaterFullscreen);
</script>

<script lang="ts">
	import { fromAction } from 'svelte/attachments';
	import PlayPauseIcon from './PlayPauseIcon.svelte';
	import { onMount, tick, untrack } from 'svelte';
	import { drawer, recede } from '$lib/motion/drawer';
	import { MediaQuery } from 'svelte/reactivity';
	import { beforeNavigate, goto } from '$app/navigation';
	import { fade, fly, scale } from 'svelte/transition';
	import { cubicOut } from 'svelte/easing';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		TextCreationIcon,
		Cancel01Icon,
		FavouriteIcon,
		FullScreenIcon,
		GoBackward15SecIcon,
		GoForward15SecIcon,
		Mic01Icon,
		MinimizeScreenIcon,
		PictureInPicture01Icon,
		ArrowShrink02Icon,
		NextIcon,
		PauseIcon,
		PlayIcon,
		PreviousIcon,
		Queue01Icon,
		RepeatIcon,
		RepeatOne01Icon,
		VolumeHighIcon,
		VolumeMute02Icon,
		SmileIcon,
		Video01Icon
	} from '@hugeicons/core-free-icons';
	import { slideMark } from '$lib/motion/slidemark';
	import LogoMark from '../shell/LogoMark.svelte';
	import * as api from '$lib/api';
	import { Button } from '$lib/components/ui/button';
	import { openMiniPlayer } from '$lib/player/player.svelte';
	import { leaveWindow } from '$lib/motion/winfx';
	import { spin, tuck } from '$lib/motion/spin';
	import {
		commitVolume,
		cycleRepeat,
		dragVolume,
		openAddToPlaylist,
		pageCover,
		playback,
		prefs,
		SKIP_SECS,
		skipBy,
		toggleMute,
		toggleNowPlayingRating,
		trackLoading,
		ui,
		viewUp,
		wheelVolume
	} from '$lib/player/player.svelte';
	import {
		canSwitch,
		cinema as cinemaOn,
		claimVideo,
		parkVideo,
		pickVersion,
		setHole,
		showVideo,
		video,
		videoSide,
		view as windowView
	} from '$lib/system/video.svelte';
	import { artRoom } from '$lib/theme/artroom.svelte';
	import { appearance, motionMs, setAppearance } from '$lib/theme/theme.svelte';
	import { isMissingThumb, thumb } from '$lib/library/thumb';
	import { t } from '$lib/i18n.svelte';
	import LiveBadge from '../shell/LiveBadge.svelte';
	import { keyOf, typing } from '$lib/system/shortcuts';
	import ArtistLine from '../library/ArtistLine.svelte';
	import LyricsView from '../lyrics/LyricsView.svelte';
	import KineticStage from '../lyrics/KineticStage.svelte';
	import { lyricsFor, nowLyrics, setNowLyrics } from '$lib/lyrics/nowlyrics.svelte';
	import { MODES, STYLES, wordTimed } from '$lib/lyrics/kinetic/core';
	import { Switch } from '$lib/components/ui/switch';
	import LantunLoader from '../shell/LantunLoader.svelte';
	import M3SeekWave from './M3SeekWave.svelte';
	import SeekLyric from './SeekLyric.svelte';
	import QueueList from './QueueList.svelte';
	import SpeedPicker from './SpeedPicker.svelte';
	import EffectsButton from './EffectsButton.svelte';
	import TrackMenu from '../library/TrackMenu.svelte';
	import Ambient from '../scene/Ambient.svelte';
	import TheaterClock from './TheaterClock.svelte';
	import ShuffleMark from './ShuffleMark.svelte';
	import CoverLight from './CoverLight.svelte';
	import TheaterBackdrop from './TheaterBackdrop.svelte';
	import ColorPicker from '../shell/ColorPicker.svelte';
	import WallpaperSetting from '../settings/WallpaperSetting.svelte';
	import { Slider } from '$lib/components/ui/slider';

	const close = () => (ui.theaterOpen = false);

	let { open }: { open: boolean } = $props();
	const shown = $derived(open);
	let view: HTMLElement;
	let settled = $state(false);
	let stagePanelOpen = $state(false);
	let motion: ReturnType<typeof drawer>;
	onMount(() => {
		motion = drawer(view, {
			enter: 'dim',
			extras: () => recede(document.querySelectorAll('[data-shell-row], [data-app-shell] > header')),
			done: (opened) => {
				if (opened) settled = pageCover.theater = true;
				else viewUp.theater = false;
			}
		});
		motion.begin(fullScreen(true));
		return () => {
			motion.destroy();
			clearTimeout(flashTimer);
			pageCover.theater = viewUp.theater = false;
			void fullScreen(false);
			video.cinema = false;
		};
	});
	$effect(() => {
		const next = shown;
		untrack(() => {
			if (!next) stagePanelOpen = false;
			viewUp.theater = true;
			settled = pageCover.theater = false;
			motion.set(next);
		});
	});

	beforeNavigate(close);

	let idle = $state(false);
	let overDock = $state(false);
	let idleTimer: ReturnType<typeof setTimeout>;
	function wake() {
		idle = false;
		clearTimeout(idleTimer);
		idleTimer = setTimeout(() => (idle = true), 3500);
	}
	let lastX = NaN;
	let lastY = NaN;
	function onPointerMove(e: PointerEvent) {
		if (e.screenX === lastX && e.screenY === lastY) return;
		lastX = e.screenX;
		lastY = e.screenY;
		wake();
	}
	onMount(() => {
		wake();
		return () => clearTimeout(idleTimer);
	});

	let bare = $state(false);
	let kept = false;
	let footerHost = $state<HTMLElement | null>(null);
	let beforeBare: Element | null = null;
	async function toggleBare() {
		if (!bare) {
			beforeBare = document.activeElement;
			kept = idle && !playback.paused && !overDock && !stagePanelOpen;
			overDock = false;
			stagePanelOpen = false;
		}
		bare = !bare;
		if (bare) return;
		wake();
		await tick();
		if (beforeBare instanceof HTMLElement && beforeBare.isConnected) beforeBare.focus();
	}
	const calm = $derived(bare || (idle && !playback.paused && !overDock && !stagePanelOpen));
	const grown = $derived(bare ? kept : calm);
	const dur = $derived(bare ? 'duration-(--dur-base)' : 'duration-(--dur-enter)');
	const cinema = $derived(cinemaOn());
	const CINEMA_INK =
		'[--foreground:oklch(0.985_0_0)] [--muted-foreground:oklch(0.985_0_0/0.8)] [--background:oklch(0.145_0_0)] [--muted:oklch(1_0_0/0.3)]';
	function toggleCinema() {
		video.cinema = !video.cinema;
		wake();
	}

	let dockH = $state(0);
	let roomFree = $state(false);
	$effect(() => {
		if (!grown) {
			roomFree = false;
			return;
		}
		const timer = setTimeout(() => (roomFree = true), 500);
		return () => clearTimeout(timer);
	});

	function onKey(e: KeyboardEvent) {
		if (!shown) return;
		const f1 = e.key === 'F1' && !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey;
		if (!f1) wake();
		if (e.defaultPrevented) return;
		if (f1) {
			e.preventDefault();
			if (!e.repeat) toggleBare();
			return;
		}
		if (e.key === 'Escape') {
			e.preventDefault();
			if (stagePanelOpen) stagePanelOpen = false;
			else if (bare) toggleBare();
			else close();
		}
		if (
			keyOf(e) === 'f' &&
			!e.ctrlKey &&
			!e.metaKey &&
			!e.altKey &&
			!e.repeat &&
			showVideo() &&
			!typing(e.target)
		) {
			e.preventDefault();
			toggleCinema();
		}
	}

	let attempt = $state(0);
	$effect(() => {
		playback.now?.thumbnail;
		attempt = 0;
	});
	const srcs = $derived([720, 400, 120].map((px) => thumb(playback.now?.thumbnail, px)));
	const src = $derived(srcs[attempt]);

	const room = artRoom();

	const fmt = (secs: number) => {
		if (!secs || secs < 0) return '0:00';
		const s = Math.floor(secs);
		const h = Math.floor(s / 3600);
		const m = Math.floor((s % 3600) / 60);
		const mm = h ? String(m).padStart(2, '0') : `${m}`;
		return `${h ? `${h}:` : ''}${mm}:${String(s % 60).padStart(2, '0')}`;
	};

	let seekDrag = $state<number | null>(null);
	const shownPosition = $derived((seekDrag ?? playback.position) / playback.speed);
	const shownDuration = $derived(playback.duration / playback.speed);
	const pct = $derived(shownDuration ? (shownPosition / shownDuration) * 100 : 0);

	const shuffleOn = $derived(playback.queue.shuffle ?? false);
	const dynamicOn = $derived(shuffleOn && !!playback.queue.dynamic);
	const shuffleLabel = $derived(t(dynamicOn ? 'player.dynamic_shuffle' : 'player.shuffle'));
	const repeat = $derived(playback.queue.repeat ?? 'off');
	const episode = $derived(!!playback.now?.isEpisode);
	const local = $derived(!!playback.now && api.isLocalId(playback.now.videoId));
	const currentSong = $derived.by(() => {
		const cur = playback.queue.items[playback.queue.currentIndex];
		return cur?.video_id === playback.now?.videoId ? cur : null;
	});
	const album = $derived(playback.now?.album ?? currentSong?.album);
	const albumId = $derived(!local ? currentSong?.album_id : undefined);
	const year = $derived(currentSong?.year);

	const wide = new MediaQuery('(min-width: 64rem)');
	const roomy = new MediaQuery('(min-width: 90rem)');
	const short = new MediaQuery('(max-height: 50rem)');
	const headerH = $derived(short.current ? '4rem' : '5rem');
	const dockGap = $derived(short.current ? 12 : 20);
	const dockClear = $derived(dockH + dockGap);
	const queueShown = $derived(wide.current && appearance.theaterQueue);
	const lyricsShown = $derived(
		wide.current && appearance.theaterLyrics && (!queueShown || roomy.current)
	);
	const kinetic = $derived(appearance.theaterKinetic && !showVideo());
	$effect(() => {
		const now = playback.now;
		if (!kinetic || !now || nowLyrics.id === now.videoId) return;
		lyricsFor(now).then(
			(l) => setNowLyrics(now.videoId, l),
			() => setNowLyrics(now.videoId, null)
		);
	});
	const words = $derived(nowLyrics.id === playback.now?.videoId ? nowLyrics.lyrics : null);
	let hadWords = $state(false);
	$effect(() => {
		if (!kinetic) {
			hadWords = false;
			return;
		}
		if (nowLyrics.id === playback.now?.videoId) {
			hadWords = !!(words?.synced && !words.instrumental && words.lines.length);
		}
	});
	const kineticOn = $derived(kinetic && hadWords);
	const headerButton =
		'flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground';

	let noLyrics = $state(false);
	$effect(() => {
		if (!lyricsShown) noLyrics = false;
	});
	const lyricsColumn = $derived(lyricsShown && !noLyrics);
	let lyricsCol: HTMLElement | undefined = $state();
	$effect(() => {
		if (lyricsColumn && lyricsCol && untrack(() => settled))
			lyricsCol.animate([{ opacity: 0, transform: 'translateY(24px)' }, {}], {
				duration: motionMs(320),
				fill: 'backwards',
				easing: 'cubic-bezier(0.33, 1, 0.68, 1)'
			});
	});
	const columns = $derived(lyricsColumn);
	const centered = $derived((lyricsColumn || kineticOn) && !showVideo());
	function toggleLyrics() {
		const on = !lyricsShown;
		setAppearance({ theaterLyrics: on });
	}
	function toggleQueue() {
		const on = !queueShown;
		if (on) stagePanelOpen = false;
		setAppearance({ theaterQueue: on });
	}
	function toggleStagePanel() {
		stagePanelOpen = !stagePanelOpen;
		if (stagePanelOpen && queueShown) setAppearance({ theaterQueue: false });
		wake();
	}

	let headerTextEl = $state<HTMLElement | null>(null);
	let headerTextWidth = $state(0);

	$effect(() => {
		if (!headerTextEl || !appearance.theaterClock) {
			headerTextWidth = 0;
			return;
		}
		const ro = new ResizeObserver((entries) => {
			for (const entry of entries) {
				headerTextWidth = entry.borderBoxSize[0]?.inlineSize ?? entry.contentRect.width;
			}
		});
		ro.observe(headerTextEl);
		return () => ro.disconnect();
	});

	let titleEl: HTMLElement | undefined = $state();
	let twoLines = $state(false);
	$effect(() => {
		const el = titleEl;
		if (!el) return;
		const ro = new ResizeObserver(() => {
			twoLines = twoLines
				? el.scrollHeight > parseFloat(getComputedStyle(el).lineHeight) * 1.5
				: el.scrollWidth > el.clientWidth + 1;
		});
		ro.observe(el);
		return () => ro.disconnect();
	});
	const titleRoom = $derived(`${columns ? 6.5 : 8}rem - ${twoLines ? (columns ? 2.6 : 3.5) : 0}rem`);
	const side = $derived(
		columns
			? showVideo()
				? `min(100cqw, (100cqh - ${titleRoom}) * 16 / 9)`
				: `min(100cqw, 100cqh - ${titleRoom}, 34rem)`
			: showVideo()
				? `min(100cqw, (100cqh - ${titleRoom}) * 16 / 9, 96rem)`
				: `min(100cqw, 100cqh - ${titleRoom}, 44rem)`
	);
	const titleScale = $derived(columns ? 0.065 : 0.07);
	const titleMax = $derived(columns ? '2.25rem' : '3rem');

	const reducedMotion = new MediaQuery('prefers-reduced-motion: reduce');
	const heavy = $derived(
		appearance.theaterEffects && appearance.motion === 'full' && !reducedMotion.current
	);

	let pageVisible = $state(true);
	$effect(() => {
		const onVisibility = () => (pageVisible = document.visibilityState === 'visible');
		document.addEventListener('visibilitychange', onVisibility);
		onVisibility();
		return () => document.removeEventListener('visibilitychange', onVisibility);
	});

	let flash: 'play' | 'pause' | null = $state(null);
	let flashTimer: ReturnType<typeof setTimeout> | undefined;
	function toggle() {
		flash = playback.paused ? 'play' : 'pause';
		clearTimeout(flashTimer);
		flashTimer = setTimeout(() => (flash = null), 220);
		api.togglePause();
	}

	function onArtWheel(e: WheelEvent) {
		wheelVolume(e);
		wake();
	}

	let justLiked = $state(false);
	function toggleLike() {
		if (playback.rating !== 'like') justLiked = true;
		toggleNowPlayingRating();
	}

	const next = $derived.by(() => {
		if (repeat === 'one') return null;
		const { items, currentIndex } = playback.queue;
		return items[currentIndex + 1] ?? (repeat === 'all' ? items[0] : null);
	});
	const upNext = $derived(
		!queueShown &&
			!stagePanelOpen &&
			playback.duration > 30 &&
			playback.duration - playback.position <= 10
			? next
			: null
	);

	let picBox = $state<HTMLElement | null>(null);

	function holeFor(el: HTMLElement) {
		if (!settled || !windowView.visible) return;
		const measure = () => {
			if (document.hidden) return setHole(null);
			const r = el.getBoundingClientRect();
			setHole({ x: r.left, y: r.top, w: r.width, h: r.height });
		};
		const ro = new ResizeObserver(measure);
		ro.observe(el);
		ro.observe(document.documentElement);
		const col = el.closest('[data-theater-pic]');
		if (col) ro.observe(col);
		document.addEventListener('visibilitychange', measure);
		return () => {
			ro.disconnect();
			document.removeEventListener('visibilitychange', measure);
			setHole(null);
		};
	}

	// The panel's on/off tiles.
	const KINETIC_TILES = [
		{ key: 'kineticLive', label: 'live', icon: Video01Icon },
		{ key: 'kineticReactions', label: 'reactions', icon: SmileIcon }
	] as const;
</script>

<svelte:window onkeydown={onKey} onpointermove={onPointerMove} />

{#snippet likeAndMenu()}
	{#if playback.now && !local}
		<button
			type="button"
			onclick={toggleLike}
			class="flex size-9 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
			aria-label={t('common.like')}
			aria-pressed={playback.rating === 'like'}
		>
			<span
				class={['inline-flex', { 'animate-heart-pop': justLiked }]}
				onanimationend={() => (justLiked = false)}
			>
				<HugeiconsIcon
					icon={FavouriteIcon}
					class="ico-like h-[1.125rem] w-[1.125rem] {playback.rating === 'like' ? 'fill-current text-primary' : ''}"
				/>
			</span>
		</button>
	{/if}
	{#if currentSong}
		<TrackMenu
			song={currentSong}
			linksOnly
			playlistId={playback.queue.sourceId}
			queueIndex={playback.queue.currentIndex}
			onAdd={() => openAddToPlaylist(currentSong!)}
			triggerClass="flex size-9 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
		/>
	{/if}
{/snippet}

<section
	bind:this={view}
	inert={!shown}
	data-theater
	data-kinetic={kineticOn || undefined}
	class="fixed inset-0 z-40 flex flex-col overflow-hidden text-foreground select-none inert:bg-background {video.hole
		? ''
		: cinema
			? 'bg-black'
			: 'bg-background'} {cinema ? CINEMA_INK : ''} {calm ? 'cursor-none [&_*]:cursor-none' : ''}"
>
	{#if showVideo()}
		{#if prefs.ambient && picBox && !cinema}<Ambient box={picBox} />{/if}
	{:else}
		<div class="contents" data-beneath>
			<!-- Berhenti menggambar di belakang layar ketika KineticStage aktif penuh menutupi panggung. -->
			<TheaterBackdrop
				wash={appearance.artworkBackground ? room.wash : null}
				washVars={room.washVars}
				mesh={room.mesh}
				glow={room.glow}
				live={shown && !kineticOn && windowView.visible && pageVisible && !playback.paused}
				{heavy}
				visible={shown && !kineticOn && windowView.visible && pageVisible}
				aurora={room.aurora}
			/>
			{#if appearance.artworkBackground && !kineticOn}
				<CoverLight ambient />
				<CoverLight corner />
			{/if}
			<div
				class="pointer-events-none absolute inset-0"
				style="background-image:radial-gradient(110% 90% at {columns
					? '28%'
					: '50%'} 42%, transparent 25%, var(--background) 100%)"
			></div>
			<div
				class="pointer-events-none absolute inset-x-0 bottom-0 h-48 bg-gradient-to-t from-background to-transparent"
			></div>
		</div>
	{/if}

	<header
		class="absolute inset-x-0 top-0 z-20 flex shrink-0 items-center justify-between gap-6 px-8 transition-opacity {dur} xl:px-14 {cinema
			? 'bg-gradient-to-b from-black/75 via-black/35 to-transparent'
			: ''} {calm ? 'pointer-events-none opacity-0' : ''}"
		style="height:{headerH}"
		data-reveal="4"
		inert={bare || calm}
	>
		<div
			bind:this={headerTextEl}
			class="min-w-0 {appearance.theaterClock ? 'w-fit max-w-[30vw]' : ''}"
		>
			{#if centered}
				<div bind:this={footerHost} class="glass frost flex w-fit max-w-full items-center rounded-full px-5 py-1.5 empty:hidden"></div>
			{:else}
				<p class="text-[10px] font-semibold uppercase tracking-[0.22em] text-muted-foreground">
					{playback.queue.sourceName ? t('player.playing_from') : t('player.now_playing')}
				</p>
				{#if playback.queue.sourceName}
					<p class="mt-1 truncate text-sm font-medium">{playback.queue.sourceName}</p>
				{/if}
			{/if}
		</div>
		<div class="glass frost -mr-1 ml-auto flex shrink-0 items-center gap-0.5 rounded-full p-1">
			{#if !showVideo()}
				<button
					type="button"
					onclick={toggleStagePanel}
					class="{headerButton} {stagePanelOpen || appearance.theaterKinetic ? 'text-primary' : ''}"
					title={t('kinetic.toggle')}
					aria-label={t('kinetic.toggle')}
					aria-expanded={stagePanelOpen}
				>
					<HugeiconsIcon icon={TextCreationIcon} class="h-5 w-5" />
				</button>
			{/if}
			<button
				type="button"
				onclick={close}
				class={headerButton}
				title="{t('player.exit_theater')} (Esc)"
				aria-label={t('player.exit_theater')}
			>
				<HugeiconsIcon icon={Cancel01Icon} class="ico-turn h-5 w-5" />
			</button>
		</div>
	</header>

	{#if appearance.theaterClock}
		<div
			data-reveal="4"
			class="pointer-events-none absolute inset-0 z-20 transition-opacity {dur} {bare ? 'opacity-0' : ''}"
		>
			<TheaterClock
				height={headerH}
				calm={grown && !kineticOn}
				hasHeaderText={centered || !queueShown}
				textWidth={headerTextWidth}
			/>
		</div>
	{/if}

	{#if kineticOn && !cinema}
		<KineticStage
			lyrics={words}
			top="0px"
			bottom={`${dockClear + 18}px`}
			right="0px"
			full={false}
		/>
	{/if}

	{#if !cinema}
		<div
			class="relative z-10 mx-auto flex min-h-0 w-full max-w-[110rem] flex-1 gap-10 px-8 xl:px-14"
			style="padding-top:{headerH}"
		>
			{#if !centered}
				<div
					class="flex min-w-0 flex-1 items-center justify-center [container-type:size] {kineticOn ? 'invisible' : ''}"
					style="padding-bottom:{dockClear}px"
					data-theater-pic
				>
					<div style="--side:{side};width:var(--side)">
						<!-- svelte-ignore a11y_no_static_element_interactions -- wheel is the volume gesture -->
						<div bind:this={picBox} data-reveal="0" class="relative origin-top-left" onwheel={onArtWheel}>
							{#if !showVideo()}
								<div
									class="pointer-events-none absolute -inset-[14%] -z-10 opacity-70"
									style="background-image:{room.glow}"
								></div>
							{/if}
							<button
								type="button"
								onclick={toggle}
								aria-label={t('a11y.play_pause')}
								class="relative block w-full cursor-pointer"
							>
								{#if flash}
									<div
										in:scale={{ start: 0.7, duration: motionMs(150), easing: cubicOut }}
										out:scale={{ start: 1.3, duration: motionMs(320), easing: cubicOut }}
										class="pointer-events-none absolute inset-0 z-10 flex items-center justify-center"
									>
										<div class="rounded-full bg-black/55 p-4 text-white">
											<HugeiconsIcon
												icon={PauseIcon}
												altIcon={PlayIcon}
												showAlt={flash === 'play'}
												class="h-8 w-8"
											/>
										</div>
									</div>
								{/if}
								{#if prefs.nativeVideo}
									{#if showVideo()}
										<div
											class="aspect-video w-full rounded-2xl inert:bg-black {video.hole ? '' : 'bg-black'}"
											{@attach holeFor}
										></div>
									{/if}
								{:else}
									<div
										class="contents"
										{@attach (box: HTMLElement) => {
											claimVideo(box);
											return () => parkVideo(box);
										}}
									></div>
								{/if}
								{#if !showVideo()}
									{#key playback.now?.videoId}
										<div
											in:scale={{ start: 0.94, duration: motionMs(420), easing: cubicOut }}
											class={['relative', { breathe: heavy, breathing: heavy && shown && !kineticOn && !playback.paused && windowView.visible && pageVisible }]}
										>
											{#if src && attempt < srcs.length}
												<img
													{src}
													alt=""
													onerror={() => attempt++}
													onload={(e) => isMissingThumb(e) && attempt++}
													style={srcs[2] ? `background-image:url(${srcs[2]})` : undefined}
													class="aspect-square w-full rounded-2xl bg-cover object-cover"
												/>
											{:else}
												<div
													class="flex aspect-square w-full items-center justify-center rounded-2xl bg-muted text-muted-foreground/20"
												>
													<LogoMark class="size-3/4" />
												</div>
											{/if}
											<div
												class="pointer-events-none absolute inset-0 rounded-2xl ring-1 ring-inset ring-foreground/10"
											></div>
										</div>
									{/key}
								{/if}
							</button>
						</div>

						<div data-reveal="1" class={columns ? 'mt-6' : 'mt-8 text-center'}>
							{#key playback.now?.videoId}
								<div
									in:fly={{ y: 10, duration: motionMs(420), easing: cubicOut }}
									class={{ stagger: heavy }}
								>
									<h1
										bind:this={titleEl}
										class="focus-in lyric-font font-heading leading-[1.15] font-bold tracking-tight {twoLines
											? 'line-clamp-2 [overflow-wrap:anywhere]'
											: 'truncate'}"
										style="font-size:clamp(1.5rem, var(--side) * {titleScale}, {titleMax})"
										title={playback.now?.title}
									>
										{playback.now?.title ?? t('player.not_playing')}
									</h1>
									<p
										class="flex min-w-0 items-baseline gap-2 {columns
											? 'mt-2 text-base'
											: 'mt-2 justify-center text-lg'}"
									>
										<ArtistLine
											runs={playback.now?.artistRuns}
											text={playback.now?.artists ?? ''}
											class="text-foreground/75"
										/>
										{#if album}
											<span class="shrink-0 text-foreground/50" aria-hidden="true">•</span>
											{#if albumId}
												<button
													type="button"
													onclick={() => goto(`/album/${encodeURIComponent(albumId)}`)}
													class="min-w-0 cursor-pointer truncate text-foreground/70 transition-colors hover:text-foreground hover:underline"
												>
													{album}
												</button>
											{:else}
												<span class="min-w-0 truncate text-foreground/70">{album}</span>
											{/if}
											{#if year}
												<span class="shrink-0 text-foreground/50" aria-hidden="true">•</span>
												<span class="shrink-0 text-foreground/70">{year}</span>
											{/if}
										{/if}
									</p>
								</div>
							{/key}
						</div>
					</div>
				</div>
			{/if}

			<!-- Under the kinetic stage the list is hidden but stays mounted: its footer (source,
			     translation, karaoke) is the only way to change the lyrics, and it sits in the header. -->
			{#if lyricsShown || kineticOn}
				<div
					bind:this={lyricsCol}
					data-reveal="2"
					data-theater-centered={centered || undefined}
					data-theater-lyrics
					class="min-h-0 min-w-0 flex-col overflow-hidden 2xl:[&_[data-line]]:text-[2.25em] {centered
						? 'flex-1 [&_.mx-auto]:max-w-4xl xl:[&_[data-line]]:text-[2.25em]'
						: 'flex-[1.2]'} [&_*]:[scrollbar-width:none] [&_*::-webkit-scrollbar]:hidden {noLyrics || kineticOn
						? 'hidden'
						: 'flex'}"
					style="padding-block:0 {roomFree ? headerH : `${dockClear + 16}px`}"
				>
					<LyricsView expanded active={shown && !kineticOn && lyricsShown} bind:missing={noLyrics} footerHost={centered ? footerHost : null} />
				</div>
			{/if}

			{#if upNext && !bare}
				<button
					type="button"
					transition:fly={{ y: 12, duration: motionMs(300), easing: cubicOut }}
					onclick={() => api.nextTrack()}
					style="bottom:{dockClear + 12}px"
					class="glass absolute right-8 z-20 flex max-w-[22rem] cursor-pointer items-center gap-2.5 rounded-full py-1.5 pr-4 pl-1.5 text-left text-xs text-muted-foreground transition-colors hover:text-foreground xl:right-14"
					aria-label="{t('player.up_next')}: {upNext.title}"
				>
					{#if upNext.thumbnail}
						<img data-fallback src={thumb(upNext.thumbnail, 120)} alt="" class="size-7 shrink-0 rounded-full bg-muted object-cover" />
					{/if}
					<span class="min-w-0 truncate">
						{t('player.up_next')} · <span class="font-semibold text-foreground">{upNext.title}</span> · {upNext.artists}
					</span>
				</button>
			{/if}
		</div>
	{:else}
		<!-- svelte-ignore a11y_no_static_element_interactions -- wheel is the volume gesture -->
		<div class="absolute inset-0 z-0 {video.hole ? '' : 'bg-black'}" onwheel={onArtWheel}>
			<button
				type="button"
				onclick={toggle}
				class="block h-full w-full cursor-pointer"
				aria-label={t('a11y.play_pause')}
			>
				{#if prefs.nativeVideo}
					<div class="h-full w-full inert:bg-black {video.hole ? '' : 'bg-black'}" {@attach holeFor}></div>
				{:else}
					<div
						class="contents"
						{@attach (box: HTMLElement) => {
							claimVideo(box);
							return () => parkVideo(box);
						}}
					></div>
				{/if}
			</button>
		</div>
	{/if}

	{#if queueShown && !cinema && !bare}
		<aside
			in:fly={{ x: 28, duration: motionMs(280), easing: cubicOut }}
			out:fly={{ x: 24, duration: motionMs(200), easing: cubicOut }}
			onpointerenter={() => (overDock = true)}
			onpointerleave={() => (overDock = false)}
			style="top:calc({headerH} + 0.25rem);bottom:{dockClear + 16}px"
			class="theater-panel glass absolute right-6 z-30 flex w-[min(24rem,calc(100vw-3rem))] flex-col overflow-hidden rounded-[1.5rem] p-3"
			aria-label={t('player.queue')}
		>
			<div class="mb-2 flex items-center justify-between px-2 pt-1">
				<span class="font-heading text-sm font-semibold">{t('player.queue')}</span>
				<button
					type="button"
					onclick={toggleQueue}
					class="flex size-7 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
					aria-label={t('a11y.close')}
				>
					<HugeiconsIcon icon={Cancel01Icon} class="size-4" />
				</button>
			</div>
			<div class="min-h-0 flex-1 overflow-hidden">
				<QueueList />
			</div>
		</aside>
	{/if}

	{#if stagePanelOpen && !showVideo() && !bare}
		<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
		<div
			class="fixed inset-0 z-20"
			transition:fade={{ duration: motionMs(160) }}
			onclick={() => (stagePanelOpen = false)}
		></div>
		<aside
			in:fly={{ x: 32, duration: motionMs(280), easing: cubicOut }}
			out:fly={{ x: 24, duration: motionMs(200), easing: cubicOut }}
			onpointerenter={() => (overDock = true)}
			onpointerleave={() => (overDock = false)}
			style="top:calc({headerH} + 0.25rem);bottom:{dockClear + 16}px"
			class="theater-panel glass absolute right-6 z-30 flex w-[min(25rem,calc(100vw-3rem))] flex-col overflow-hidden rounded-[1.5rem]"
			aria-label={t('kinetic.toggle')}
		>
			<div class="flex items-center justify-between border-b border-foreground/10 px-5 py-4">
				<h2 class="font-heading text-base font-semibold tracking-tight">{t('kinetic.toggle')}</h2>
				<div class="flex items-center gap-3">
					<Switch
						checked={appearance.theaterKinetic}
						onCheckedChange={(on) => setAppearance({ theaterKinetic: on })}
					/>
					<button
						type="button"
						onclick={() => (stagePanelOpen = false)}
						class="flex size-8 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
						aria-label={t('a11y.close')}
					>
						<HugeiconsIcon icon={Cancel01Icon} class="size-4" />
					</button>
				</div>
			</div>
			<div class="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-5 py-4 [scrollbar-width:thin]">
				<div role="group" aria-label={t('kinetic.style_label')}>
					<p class="mb-2 text-xs font-medium text-muted-foreground">{t('kinetic.style_label')}</p>
					<div class="grid grid-cols-3 gap-x-2 gap-y-2.5">
						{#each STYLES as v (v)}
							{const activeStyle = $derived(appearance.kineticStyle === v)}
							<button
								type="button"
								aria-pressed={activeStyle}
								disabled={!appearance.theaterKinetic}
								onclick={() => setAppearance({ kineticStyle: v })}
								class="group min-w-0 cursor-pointer disabled:cursor-default disabled:opacity-40 {v === 'auto' ? 'col-span-3' : ''}"
							>
								{#if v === 'auto'}
									<span
										class="flex items-center gap-3 rounded-xl border p-2 text-left {activeStyle
											? 'border-primary bg-primary/12'
											: 'border-foreground/10 bg-foreground/[0.04] group-enabled:group-hover:border-foreground/30'}"
									>
										<span class="grid w-28 shrink-0 grid-cols-2 gap-0.5 overflow-hidden rounded-lg">
											{#each ['sorot', 'bunga', 'strip', 'retro'] as s (s)}
												<img src="/pratinjau/{s}.webp" alt="" loading="lazy" decoding="async" class="aspect-video w-full object-cover" />
											{/each}
										</span>
										<span class="min-w-0">
											<span class="block text-xs font-semibold">{t('kinetic.auto')}</span>
											<span class="line-clamp-3 block text-[0.6875rem] leading-snug text-muted-foreground">{t('kinetic.style_hint')}</span>
										</span>
									</span>
								{:else}
									<img
										src="/pratinjau/{v}.webp"
										alt=""
										loading="lazy"
										decoding="async"
										class="aspect-video w-full rounded-lg bg-foreground/[0.06] object-cover {activeStyle
											? 'ring-2 ring-primary'
											: 'ring-1 ring-foreground/12 group-enabled:group-hover:ring-foreground/45'}"
									/>
									<span class="mt-1 block truncate text-[0.6875rem] {activeStyle ? 'font-semibold' : 'text-muted-foreground'}">{t(`kinetic.${v}`)}</span>
								{/if}
							</button>
						{/each}
					</div>
				</div>

				<div role="group" aria-label={t('kinetic.mode_label')}>
					<p class="mb-2 text-xs font-medium text-muted-foreground">{t('kinetic.mode_label')}</p>
					<div
						{@attach fromAction(slideMark)}
						class="grid grid-cols-3 gap-1.5 rounded-full border border-foreground/10 bg-foreground/[0.05] p-1 [--mark-bg:var(--primary)] {appearance.theaterKinetic ? '' : 'opacity-40'}"
					>
						{#each MODES as v (v)}
							{const activeMode = $derived(appearance.kineticMode === v)}
							<button
								type="button"
								aria-pressed={activeMode}
								disabled={!appearance.theaterKinetic}
								onclick={() => setAppearance({ kineticMode: v })}
								class="relative cursor-pointer truncate rounded-full px-2 py-1.5 text-xs font-medium disabled:cursor-default {activeMode
									? 'text-primary-foreground'
									: 'text-muted-foreground hover:text-foreground'}"
							>
								{t(`kinetic.${v}`)}
							</button>
						{/each}
					</div>
				</div>

				<div class="text-xs text-muted-foreground">
					<div class="mb-2 flex items-center justify-between">
						<span class="font-medium">{t('kinetic.wide_label')}</span>
						<span class="tabular-nums text-foreground">{appearance.kineticWide}%</span>
					</div>
					<Slider
						type="single"
						thumbLabel={t('kinetic.wide_label')}
						max={100}
						step={5}
						value={appearance.kineticWide}
						disabled={!appearance.theaterKinetic}
						onValueChange={(kineticWide: number) => setAppearance({ kineticWide })}
					/>
				</div>

				<div class="grid grid-cols-2 gap-2">
					{#each KINETIC_TILES as tile (tile.key)}
						{const on = $derived(appearance[tile.key])}
						<button
							type="button"
							aria-pressed={on}
							disabled={!appearance.theaterKinetic}
							title={t(`kinetic.${tile.label}_hint`)}
							onclick={() => setAppearance({ [tile.key]: !on })}
							class="flex cursor-pointer flex-col items-center gap-1.5 rounded-2xl border px-1.5 py-2.5 text-center text-[0.6875rem] leading-tight transition-colors disabled:cursor-default disabled:opacity-40 {on
								? 'border-primary/60 bg-primary/15 text-foreground'
								: 'border-foreground/10 bg-foreground/[0.04] text-muted-foreground enabled:hover:text-foreground'}"
						>
							<HugeiconsIcon icon={tile.icon} class="size-5 {on ? 'text-primary' : ''}" />
							{t(`kinetic.${tile.label}`)}
						</button>
					{/each}
				</div>

				<div role="group" aria-label={t('kinetic.color_label')}>
					<p class="mb-2 text-xs font-medium text-muted-foreground">{t('kinetic.color_label')}</p>
					<div
						{@attach fromAction(slideMark)}
						class="grid grid-cols-2 gap-1.5 rounded-full border border-foreground/10 bg-foreground/[0.05] p-1 [--mark-bg:var(--primary)] {appearance.theaterKinetic ? '' : 'opacity-40'}"
					>
						{#each [['color_cover', ''], ['color_own', appearance.kineticColor || '#e0487a']] as const as [key, hex] (key)}
							{const picked = $derived(!appearance.kineticColor === !hex)}
							<button
								type="button"
								aria-pressed={picked}
								disabled={!appearance.theaterKinetic}
								onclick={() => setAppearance({ kineticColor: hex })}
								class="relative cursor-pointer truncate rounded-full px-2 py-1.5 text-xs font-medium disabled:cursor-default {picked
									? 'text-primary-foreground'
									: 'text-muted-foreground hover:text-foreground'}"
							>
								{t(`kinetic.${key}`)}
							</button>
						{/each}
					</div>
					{#if appearance.kineticColor && appearance.theaterKinetic}
						<div class="mt-3">
							<ColorPicker value={appearance.kineticColor} onchange={(kineticColor) => setAppearance({ kineticColor })} />
						</div>
					{/if}
				</div>

				<div class="border-t border-foreground/10 pt-3">
					<WallpaperSetting />
				</div>

				{#if words && !wordTimed(words.lines)}
					<p class="text-xs leading-relaxed text-muted-foreground">{t('kinetic.lines_hint')}</p>
				{/if}
			</div>
		</aside>
	{/if}

	{#if !kineticOn || cinema}
		<div
			data-reveal="5"
			class="pointer-events-none absolute inset-x-0 bottom-0 z-10 transition-opacity {dur} {cinema
				? 'h-56 bg-gradient-to-t from-black/85 via-black/45 to-transparent'
				: 'h-40 bg-gradient-to-t from-black/50 via-black/20 to-transparent'} {calm ? 'opacity-0' : ''}"
		></div>
	{/if}

	<div
		role="group"
		data-reveal="5"
		data-theater-dock
		bind:clientHeight={dockH}
		onpointerenter={() => (overDock = true)}
		onpointerleave={() => (overDock = false)}
		inert={bare || calm}
		style="bottom:{dockGap}px"
		class="theater-dock glass absolute inset-x-0 z-20 mx-auto w-[min(calc(100%-2.5rem),70rem)] rounded-[1.75rem] px-5 transition-opacity {dur} sm:px-6 {short.current
			? 'py-2.5'
			: 'py-3.5'} {calm ? 'pointer-events-none opacity-0' : ''}"
	>
		{#if playback.now?.live}
			<div class="flex h-4 items-center justify-center">
				<LiveBadge onArt={cinema} />
			</div>
		{:else}
			<div class="mx-auto flex w-full max-w-4xl items-center gap-3.5 text-xs font-medium tabular-nums text-muted-foreground">
				<span class="min-w-[5ch] text-right">{fmt(shownPosition)}</span>
				<div
					class="m3-seek m3-seek-theater wavy relative flex min-w-0 flex-1 items-center {cinema ? 'on-art' : ''}"
					style="--pct:{pct}%"
				>
					<SeekLyric />
					<M3SeekWave
						pct={pct / 100}
						paused={playback.paused || !shown || calm || !windowView.visible || !pageVisible}
						duration={shownDuration}
						dragging={seekDrag !== null}
						strokeWidth={4}
						thumbWidth={5}
						thumbHeight={20}
						maxAmp={5.5}
					/>
					<input
						type="range"
						class="range theater-range min-w-0 flex-1 {cinema ? 'on-art' : ''}"
						style="--pct:{pct}%"
						min="0"
						max={shownDuration || 0}
						value={shownPosition}
						oninput={(e) => (seekDrag = Number(e.currentTarget.value) * playback.speed)}
						onchange={(e) => {
							const v = Number(e.currentTarget.value) * playback.speed;
							playback.position = v;
							playback.positionAt = performance.now();
							seekDrag = null;
							api.seek(v);
						}}
						aria-label={t('player.seek')}
					/>
				</div>
				<span class="min-w-[5ch] text-left">{fmt(shownDuration)}</span>
			</div>
		{/if}

		<div class="grid grid-cols-[1fr_auto_1fr] items-center gap-4 {short.current ? 'mt-2' : 'mt-2.5'}">
			<div class="flex min-w-0 items-center gap-2">
				{#if centered && playback.now}
					<!-- svelte-ignore a11y_no_static_element_interactions -- wheel is the volume gesture -->
					<div class="flex min-w-0 items-center gap-2.5" onwheel={onArtWheel}>
						<button
							type="button"
							onclick={toggle}
							aria-label={t('a11y.play_pause')}
							class="relative size-11 shrink-0 cursor-pointer"
							style="--s:2.75rem"
						>
							{#if appearance.vinyl}
								<div
									aria-hidden="true"
									{@attach fromAction(spin, () => shown && !calm && !playback.paused && windowView.visible && pageVisible)}
									{@attach fromAction(tuck, () => playback.now?.videoId)}
									data-spinning={!playback.paused || undefined}
									class="stage-vinyl pointer-events-none absolute top-1 -right-[22%] -z-[5] rounded-full"
								></div>
							{/if}
							{#if src && attempt < srcs.length}
								<img
									{src}
									alt=""
									onerror={() => attempt++}
									onload={(e) => isMissingThumb(e) && attempt++}
									style={srcs[2] ? `background-image:url(${srcs[2]})` : undefined}
									class="size-full rounded-xl bg-cover object-cover ring-1 ring-foreground/15"
								/>
							{:else}
								<span class="flex size-full items-center justify-center rounded-xl bg-muted text-muted-foreground/30">
									<LogoMark class="size-6" />
								</span>
							{/if}
						</button>
						<div class="min-w-0 max-w-[14rem] {appearance.vinyl ? 'pl-1.5' : ''}">
							<p class="truncate text-sm leading-tight font-semibold text-foreground" title={playback.now.title}>
								{playback.now.title}
							</p>
							<p class="truncate text-xs text-muted-foreground">
								<ArtistLine runs={playback.now.artistRuns} text={playback.now.artists ?? ''} />
							</p>
						</div>
					</div>
					<div class="flex shrink-0 items-center">{@render likeAndMenu()}</div>
					{#if canSwitch()}
						<div class="ml-1 flex shrink-0 rounded-full border border-foreground/10 bg-foreground/[0.06] p-1" role="group">
							{@render mode(false, t('player.song'))}
							{@render mode(true, t('player.video'))}
						</div>
					{/if}
				{:else}
					<!-- same order as Now Playing: effects, lyrics, queue -->
					<span class="contents" data-effects-toggle><EffectsButton /></span>
					<div
						class="hidden items-center gap-0.5 rounded-full border border-foreground/10 bg-foreground/[0.06] p-1 {cinema
							? ''
							: 'lg:flex'}"
					>
						{@render sideButton(
							Mic01Icon,
							t('player.lyrics'),
							lyricsShown,
							toggleLyrics,
							playback.karaoke && !lyricsColumn
						)}
						{@render sideButton(Queue01Icon, t('player.queue'), queueShown, toggleQueue)}
					</div>
					{@render likeAndMenu()}
					{#if canSwitch()}
						<div class="ml-1 flex rounded-full border border-foreground/10 bg-foreground/[0.06] p-1" role="group">
							{@render mode(false, t('player.song'))}
							{@render mode(true, t('player.video'))}
						</div>
					{/if}
				{/if}
			</div>

			<div class="flex items-center gap-1.5 xl:gap-2.5">
				{#if episode}
					<SpeedPicker
						class="flex h-9 min-w-9 items-center justify-center rounded-full px-1 text-sm transition-colors hover:bg-foreground/10 aria-expanded:bg-foreground/10"
					/>
				{:else}
					<button
						type="button"
						onclick={() => api.toggleShuffle()}
						class="flex size-9 cursor-pointer items-center justify-center rounded-full transition-colors hover:bg-foreground/10 {shuffleOn
							? 'text-primary'
							: 'text-muted-foreground hover:text-foreground'}"
						aria-label={shuffleLabel}
						title={shuffleLabel}
						aria-pressed={shuffleOn}
					>
						<ShuffleMark dynamic={dynamicOn} class="h-[17px] w-[17px]" />
					</button>
				{/if}
				<button
					type="button"
					onclick={() => api.prevTrack()}
					class="flex cursor-pointer items-center justify-center rounded-full text-foreground/90 transition-colors hover:bg-foreground/10 hover:text-foreground {short.current
						? 'size-9'
						: 'size-10'}"
					aria-label={t('player.previous')}
				>
					<HugeiconsIcon icon={PreviousIcon} class="ico-prev h-5 w-5" />
				</button>
				{#if episode}
					<button
						type="button"
						onclick={() => skipBy(-SKIP_SECS)}
						class="flex size-9 cursor-pointer items-center justify-center rounded-full text-foreground/90 transition-colors hover:bg-foreground/10 hover:text-foreground"
						aria-label={t('player.skip_back', { seconds: SKIP_SECS })}
						title={t('player.skip_back', { seconds: SKIP_SECS })}
					>
						<HugeiconsIcon icon={GoBackward15SecIcon} class="ico-back h-5 w-5" />
					</button>
				{/if}
				<button
					type="button"
					data-lacquer
					data-theater-play
					data-playing={playback.paused ? 'false' : 'true'}
					onclick={() => api.togglePause()}
					class="mx-1 flex cursor-pointer items-center justify-center rounded-full bg-primary text-primary-foreground transition-transform duration-150 hover:scale-[1.06] active:scale-95 {short.current
						? 'size-11'
						: 'size-13'}"
					aria-label={playback.paused ? t('player.play') : t('player.pause')}
				>
					{#if trackLoading()}
						<LantunLoader class="{short.current ? 'h-5 w-5' : 'h-6 w-6'} text-primary-foreground" />
					{:else}
						<PlayPauseIcon paused={playback.paused} class={short.current ? 'h-5 w-5' : 'h-6 w-6'} />
					{/if}
				</button>
				{#if episode}
					<button
						type="button"
						onclick={() => skipBy(SKIP_SECS)}
						class="flex size-9 cursor-pointer items-center justify-center rounded-full text-foreground/90 transition-colors hover:bg-foreground/10 hover:text-foreground"
						aria-label={t('player.skip_forward', { seconds: SKIP_SECS })}
						title={t('player.skip_forward', { seconds: SKIP_SECS })}
					>
						<HugeiconsIcon icon={GoForward15SecIcon} class="ico-fwd h-5 w-5" />
					</button>
				{/if}
				<button
					type="button"
					onclick={() => api.nextTrack()}
					class="flex cursor-pointer items-center justify-center rounded-full text-foreground/90 transition-colors hover:bg-foreground/10 hover:text-foreground {short.current
						? 'size-9'
						: 'size-10'}"
					aria-label={t('player.next')}
				>
					<HugeiconsIcon icon={NextIcon} class="ico-next h-5 w-5" />
				</button>
				<button
					type="button"
					onclick={cycleRepeat}
					class="flex size-9 cursor-pointer items-center justify-center rounded-full transition-colors hover:bg-foreground/10 {repeat !==
					'off'
						? 'text-primary'
						: 'text-muted-foreground hover:text-foreground'}"
					aria-label={t('player.repeat_state', {
						state:
							repeat === 'off'
								? t('player.repeat_off')
								: repeat === 'one'
									? t('player.repeat_one')
									: t('player.repeat_all')
					})}
					aria-pressed={repeat !== 'off'}
				>
					<HugeiconsIcon
						icon={RepeatIcon}
						altIcon={RepeatOne01Icon}
						showAlt={repeat === 'one'}
						class="ico-spin h-[17px] w-[17px]"
					/>
				</button>
			</div>

			<div class="flex min-w-0 items-center justify-end gap-1.5">
				{#if centered && !cinema}
					<div class="hidden items-center gap-0.5 rounded-full border border-foreground/10 bg-foreground/[0.06] p-1 lg:flex">
						<span class="contents" data-effects-toggle><EffectsButton /></span>
						{@render sideButton(
							Mic01Icon,
							t('player.lyrics'),
							lyricsShown,
							toggleLyrics,
							playback.karaoke && !lyricsColumn
						)}
						{@render sideButton(Queue01Icon, t('player.queue'), queueShown, toggleQueue)}
					</div>
				{/if}
				<div class="flex items-center gap-1 rounded-full border border-foreground/10 bg-foreground/[0.06] py-1 pr-1.5 pl-2">
					<!-- svelte-ignore a11y_no_static_element_interactions -- wheel is the volume gesture -->
					<div class="flex items-center gap-1" onwheel={wheelVolume}>
						<button
							type="button"
							class="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
							onclick={toggleMute}
							aria-label={playback.volume === 0 ? t('player.unmute') : t('player.mute')}
						>
							<HugeiconsIcon
								icon={VolumeHighIcon}
								altIcon={VolumeMute02Icon}
								showAlt={playback.volume === 0}
								class="ico-volume h-4 w-4"
							/>
						</button>
						<input
							type="range"
							class="range w-20 xl:w-24 {cinema ? 'on-art' : ''}"
							style="--pct:{playback.volume}%"
							min="0"
							max="100"
							value={playback.volume}
							oninput={(e) => dragVolume(Number(e.currentTarget.value))}
							onchange={(e) => commitVolume(Number(e.currentTarget.value))}
							aria-label={t('player.volume')}
						/>
					</div>
					<span class="mx-0.5 h-4 w-px shrink-0 bg-foreground/12" aria-hidden="true"></span>
					<Button variant="ghost" size="icon-sm" class="rounded-full" onclick={() => leaveWindow(openMiniPlayer, 'corner')} aria-label={t('a11y.toggle_mini')} title={t('a11y.toggle_mini')}>
						<HugeiconsIcon icon={PictureInPicture01Icon} class="ico-pip size-4" />
					</Button>
					<Button variant="ghost" size="icon-sm" class="rounded-full" onclick={close} aria-label={t('player.exit_theater')} title="{t('player.exit_theater')} (Esc)">
						<HugeiconsIcon icon={ArrowShrink02Icon} class="ico-shrink size-4" />
					</Button>
					{#if showVideo()}
						<button
							type="button"
							onclick={toggleCinema}
							class="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
							aria-label={cinema ? t('player.exit_fullscreen_video') : t('player.fullscreen_video')}
							title="{cinema ? t('player.exit_fullscreen_video') : t('player.fullscreen_video')} (F)"
						>
							<HugeiconsIcon
								icon={FullScreenIcon}
								altIcon={MinimizeScreenIcon}
								showAlt={cinema}
								class="ico-grow h-4 w-4"
							/>
						</button>
					{/if}
				</div>
			</div>
		</div>
	</div>

	<div
		class="pointer-events-none absolute inset-x-0 bottom-0 z-10 h-[3px] bg-foreground/10 transition-opacity {dur} {calm && !bare
			? ''
			: 'opacity-0'}"
	>
		<div class="h-full origin-left bg-primary" style="transform:scaleX({pct / 100})"></div>
	</div>
</section>

{#snippet mode(on: boolean, label: string)}
	<button
		type="button"
		onclick={() => pickVersion(on)}
		aria-pressed={videoSide() === on}
		class="cursor-pointer rounded-full px-3 py-1 text-xs font-medium transition-colors {videoSide() ===
		on
			? 'bg-background text-foreground shadow-sm'
			: 'text-muted-foreground hover:text-foreground'}"
	>
		{label}
	</button>
{/snippet}

{#snippet sideButton(
	icon: typeof Mic01Icon,
	label: string,
	on: boolean,
	toggle: () => void,
	karaokeDot = false
)}
	<button
		type="button"
		onclick={toggle}
		class="relative flex size-8 cursor-pointer items-center justify-center rounded-full transition-colors {on
			? 'bg-foreground/12 text-primary'
			: 'text-muted-foreground hover:bg-foreground/10 hover:text-foreground'}"
		aria-label={label}
		aria-pressed={on}
		title={karaokeDot ? t('karaoke.lyrics_hint') : label}
	>
		<HugeiconsIcon {icon} class="ico-{icon === Queue01Icon ? 'queue' : 'mic'} h-4 w-4" />
		{#if karaokeDot}
			<span class="absolute right-1 top-1 size-1.5 rounded-full bg-primary" aria-hidden="true"></span>
		{/if}
	</button>
{/snippet}

<style>
	.theater-dock,
	.theater-panel {
		background:
			linear-gradient(
				180deg,
				color-mix(in oklab, var(--foreground) 7%, transparent),
				color-mix(in oklab, var(--foreground) 2%, transparent) 42%,
				transparent
			),
			color-mix(in oklab, var(--background) 82%, transparent);
		box-shadow:
			inset 0 1px 0 color-mix(in oklab, var(--foreground) 16%, transparent),
			inset 0 0 0 1px color-mix(in oklab, var(--foreground) 9%, transparent),
			0 20px 52px rgb(0 0 0 / 0.48);
	}
	:global(html[data-glass='off']) .theater-dock,
	:global(html[data-glass='off']) .theater-panel {
		background: var(--popover);
		box-shadow: 0 12px 32px rgb(0 0 0 / 0.35);
	}
	/* Over the kinetic stage the controls are frosted panes: the words and pictures stay where they
	   are and show through. Only small surfaces wear the blur, and a faded-out one is not painted. */
	:global(html:not([data-glass='off'], .theme-amoled)) [data-kinetic] :is(.theater-dock, .theater-panel, .frost) {
		background:
			linear-gradient(180deg, color-mix(in oklab, var(--foreground) 9%, transparent), transparent 40%),
			color-mix(in oklab, var(--background) 62%, transparent);
		backdrop-filter: blur(22px) saturate(1.5);
	}
	.breathe {
		animation: breathe 4s steps(96) infinite alternate paused;
	}
	.breathing {
		animation-play-state: running;
	}
	.stagger > p {
		animation: late var(--dur-enter) var(--ease-out) 140ms backwards;
	}
	@keyframes breathe {
		to {
			transform: scale(1.022);
		}
	}
	@keyframes late {
		from {
			opacity: 0;
			translate: 0 0.75rem;
		}
	}
</style>
