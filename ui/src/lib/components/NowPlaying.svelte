<script lang="ts">
	import { view as view_ } from '$lib/video.svelte';
	import { spin, tuck } from '$lib/spin';
	import { unfold } from '$lib/np-motion';
	import { fade, fly, scale, slide } from 'svelte/transition';
	import { cubicOut } from 'svelte/easing';
	import { beforeNavigate, goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		FavouriteIcon,
		Maximize01Icon,
		Minimize01Icon,
		FullScreenIcon,
		PlayIcon,
		PauseIcon,
		Video01Icon,
		VideoOffIcon,
		VolumeHighIcon,
		VolumeMute02Icon,
		SidebarRight01Icon,
		Queue01Icon,
		TextIcon,
		Comment01Icon
	} from '@hugeicons/core-free-icons';
	import LogoMark from './LogoMark.svelte';
	import * as Tabs from '$lib/components/ui/tabs';
	import * as api from '$lib/api';
	import { slideMark } from '$lib/slidemark';
	import {
		np,
		hideNpSide,
		openAddToPlaylist,
		pageCover,
		playback,
		prefs,
		toggleNowPlayingRating,
		ui,
		wheelVolume, prefs as playerPrefs } from '$lib/player.svelte';
	import {
		canSwitch,
		claimVideo,
		parkVideo,
		pickVersion,
		setHole,
		showVideo,
		video,
		videoSide,
		view as windowView
	} from '$lib/video.svelte';
	import { artRoom } from '$lib/artroom.svelte';
	import { typing } from '$lib/shortcuts';
	import { appearance, motionMs } from '$lib/theme.svelte';
	import { t } from '$lib/i18n.svelte';
	import { isMissingThumb, thumb } from '$lib/thumb';
	import ArtistLine from './ArtistLine.svelte';
	import QueueList from './QueueList.svelte';
	import LyricsView from './LyricsView.svelte';
	import TrackMenu from './TrackMenu.svelte';
	import CommentsView from './CommentsView.svelte';
	import CoverLight from './CoverLight.svelte';
	import BackdropStyle from './BackdropStyle.svelte';
	import Ambient from './Ambient.svelte';
	import CoverLyric from './CoverLyric.svelte';
	import Deferred from './Deferred.svelte';
	import Dock from './player/Dock.svelte';
	import { STAGE_MIN_WIDTH } from '$lib/stage';

	// Going somewhere means the user wants that page, not this one: minimise. The stage brings
	// it back. beforeNavigate (not a pathname effect) so clicking the tab you're already on counts.
	beforeNavigate(() => (np.open = false));

	// Clicking the empty space around the artwork does NOT close the view: a stray click minimised it
	// by accident. The dock's shrink button, E and Esc do that.

	// Enlarged lyrics take the whole view, the picture and the tab strip included. A class swap
	// rather than unmounting the tabs: LyricsView must survive it or it refetches and loses its
	// scroll position.
	let big = $state(false);
	// The side column folds to a rail; enlarged lyrics need it open.
	const folded = $derived(np.sideHidden && !big);
	/** Room for three columns: cover, lyrics, queue. A video keeps two, so its picture stays large. */
	let width = $state(window.innerWidth);
	const wide = $derived(width >= STAGE_MIN_WIDTH && !showVideo());
	/** The picture's box, for the ambient light to glow around. */
	let picBox = $state<HTMLElement | null>(null);
	$effect(() => {
		if (np.tab !== 'lyrics' || wide) big = false; // nothing to enlarge there
	});
	// The lyric line under the cover (two columns only) opens the enlarged lyrics tab; Esc steps back.
	function openLyrics() {
		np.tab = 'lyrics';
		if (np.sideHidden) hideNpSide(false);
		big = true;
	}

	// Esc steps back one level: out of the enlarged lyrics, then out of the view. A dialog or menu
	// over this one already took the key (bits-ui preventDefaults it), and theater mode, which
	// covers this view, has its own Esc.
	function onKey(e: KeyboardEvent) {
		if (e.key !== 'Escape' || e.defaultPrevented || ui.theaterOpen || typing(e.target)) return;
		e.preventDefault();
		if (big) big = false;
		else np.open = false;
	}

	// Google's CDN doesn't serve every rewritten size for every image (see MediaCard), and at this
	// size a broken-image glyph *is* the page. So step down until one loads: crisp, then the size
	// proven everywhere else in the app, then the 120 the player bar is already showing for this
	// very track, and only then a music note.
	let attempt = $state(0);
	$effect(() => {
		playback.now?.thumbnail; // re-arm on every track change
		attempt = 0;
	});
	const srcs = $derived([720, 400, 120].map((px) => thumb(playback.now?.thumbnail, px)));
	const src = $derived(srcs[attempt]);
	const imgFailed = () => attempt++;

	/** The window's rain shows through instead of a room of our own. */
	const rainRoom = $derived(appearance.backdrop === 'rain' && !video.hole && !showVideo());

	// The cover lights the room, a wash baked from it, a mesh off its colour, and a
	// glow behind the picture. Shared with theater mode (`artroom.svelte.ts`).
	const room = artRoom(() => true);

	// New layout: the picture's side. A square spends whichever is smaller of the column's width and the
	// height the title block leaves; a video spends that height at 16:9 instead, which a square's
	// width would leave half empty. The caps stop a 720px cover being stretched across a 4K
	// window, and a video drifting into an empty half.
	// ponytail: 11rem is the block under the picture at its largest (the lyric line's two lines
	// and its gaps, two lines of title, the artist line) added up, not measured. Raise it if that
	// grows. `wantedVideoHeight` in player.svelte.ts mirrors the video budget.
	// A translated cover lyric is a line taller.
	const disc = $derived(appearance.vinyl ? 1.22 : 1);
	const ART_SIDE = $derived(
		appearance.coverLyric && playerPrefs.lyricsTranslate
			? `min(100cqw / ${disc}, 100cqh - 12.5rem, 44rem)`
			: `min(100cqw / ${disc}, 100cqh - 11rem, 44rem)`
	);
	const VIDEO_SIDE = $derived(
		`min(100cqw, (100cqh - 11rem) * 16 / 9, 80rem)`
	);

	// Clicking the artwork toggles playback, and flashes the action just taken over it so the click
	// visibly did something. Read `paused` before the toggle: the backend event that flips it is a
	// round trip away, and the icon has to be right on the frame the user clicked.
	let flash: 'play' | 'pause' | null = $state(null);
	let flashTimer: ReturnType<typeof setTimeout>;
	function toggle() {
		flash = playback.paused ? 'play' : 'pause';
		clearTimeout(flashTimer);
		flashTimer = setTimeout(() => (flash = null), 220);
		api.togglePause();
	}

	// Scrolling the artwork is the volume, same step as the slider. The level only draws while the
	// gesture is live (plus a second to read it) so the artwork is otherwise untouched.
	let volFlash = $state(false);
	let volTimer: ReturnType<typeof setTimeout>;
	function onWheel(e: WheelEvent) {
		wheelVolume(e);
		volFlash = true;
		clearTimeout(volTimer);
		volTimer = setTimeout(() => (volFlash = false), 1000);
	}

	// The queue row for what's playing: it carries the album link (the title's) and what the ⋮ menu
	// needs, which the now-playing event does not. Matched on videoId so a mid-advance mismatch can't
	// point either at the previous song.
	const currentSong = $derived.by(() => {
		const cur = playback.queue.items[playback.queue.currentIndex];
		return cur?.video_id === playback.now?.videoId ? cur : null;
	});
	const local = $derived(!!playback.now && api.isLocalId(playback.now.videoId));
	const sideTab = $derived(np.tab === 'comments' && !local ? 'comments' : 'queue');
	const albumId = $derived(!local ? currentSong?.album_id : undefined);
	const album = $derived(playback.now?.album ?? currentSong?.album);
	const year = $derived(currentSong?.year);

	// Pop the heart once on a like (not an unlike); the animation's end re-arms it.
	let justLiked = $state(false);
	function toggleLike() {
		if (playback.rating !== 'like') justLiked = true;
		toggleNowPlayingRating();
	}

	// Linux: the picture is drawn by mpv underneath the page, and the box below is a hole it shows
	// through (src-tauri/src/nativevideo.rs). Not while the view flies in or out: the box moves every
	// frame then, and the picture underneath cannot follow. The end of the fly is what settles it,
	// never a timer: the fly starts only once the view's first frame is out, so after a slow one a
	// 340 ms timer measured the box mid-flight, and a transform fires no observer to correct it
	// (the picture sat 186 px low). Reopened mid-flight out, the view is the same component flying
	// back in, and that fly's end settles it the same way.
	// Closing pauses this component, and a paused component runs no effects or class updates until
	// the fly is over, so the picture stayed up for all of it. The outro's start is an event, which
	// still fires: it takes the hole away itself, and `inert:` (Svelte sets it on the view for the
	// fly out) paints the view and the box over the picture meanwhile.
	let settled = $state(false);
	let view: HTMLElement;
	$effect(() => {
		// Mounted without a fly (the intro only plays when the view itself opens), so no introend
		// is coming. By the first frame Svelte has started the fly if there is one.
		const frame = requestAnimationFrame(() => {
			if (!view.getAnimations().length) settled = pageCover.player = true;
		});
		return () => {
			cancelAnimationFrame(frame);
			pageCover.player = false;
		};
	});

	/** Report the hole's box whenever it moves, and none while the window is hidden (the tray, the
	 *  mini player): mpv then stops decoding the picture, and picks it up in step on the way back. */
	function holeFor(el: HTMLElement) {
		// Theater mode paints over the whole window, so nobody would see the picture.
		if (!settled || ui.theaterOpen || !windowView.visible) return;
		const measure = () => {
			if (document.hidden) return setHole(null);
			const r = el.getBoundingClientRect();
			setHole({ x: r.left, y: r.top, w: r.width, h: r.height });
		};
		// The box, the window, and this view: every layout change that moves the box also resizes
		// one of them. The view is the one that only moves it: collapsing the sidebar widens the view
		// and slides the box over at the same size, which left the picture where the box had been.
		const ro = new ResizeObserver(measure);
		ro.observe(el);
		ro.observe(document.documentElement);
		const view = el.closest('[data-np-view]');
		if (view) ro.observe(view);
		// The picture and what sits under it: the lyric line opening or closing under a video
		// changes this group's height, and the group, centred, moves the box without resizing it.
		const group = el.closest('[data-np-keep]');
		if (group) ro.observe(group);
		document.addEventListener('visibilitychange', measure);
		return () => {
			ro.disconnect();
			document.removeEventListener('visibilitychange', measure);
			setHole(null);
		};
	}
</script>

<svelte:window onkeydown={onKey} bind:innerWidth={width} />

{#snippet mode(on: boolean, label: string)}
	<button
		type="button"
		onclick={() => pickVersion(on)}
		aria-pressed={videoSide() === on}
		class="cursor-pointer rounded-full px-4 py-1 text-sm font-medium transition-colors {videoSide() ===
		on
			? 'text-foreground'
			: 'text-muted-foreground hover:text-foreground'}"
	>
		{label}
	</button>
{/snippet}

<!-- Both layouts: the volume level while the wheel is live, middle left of the picture, on a plate:
     it sits over whatever the picture is, so it needs its own background to stay readable. Theme
     tokens, same primary-on-muted as the volume slider in the player bar. -->
{#snippet volPlate()}
	<div
		transition:fade={{ duration: motionMs(120) }}
		class="pointer-events-none absolute left-3 top-1/2 z-10 flex -translate-y-1/2 flex-col items-center gap-2 rounded-full border bg-popover/90 px-2 py-3 text-popover-foreground"
	>
		<HugeiconsIcon
			icon={VolumeHighIcon}
			altIcon={VolumeMute02Icon}
			showAlt={playback.volume === 0}
			class="ico-volume h-4 w-4"
		/>
		<div class="relative h-24 w-1 overflow-hidden rounded-full bg-muted">
			<div
				class="absolute inset-x-0 bottom-0 rounded-full bg-primary"
				style="height:{playback.volume}%"
			></div>
		</div>
		<!-- Three digits wide at every level, or the plate grows a few px at 100 (#336). -->
		<span class="w-[3ch] text-center text-[10px] tabular-nums">{playback.volume}</span>
	</div>
{/snippet}

<!-- Both layouts: the play/pause button over the picture, and the picture in it. -->
{#snippet picture()}
	<button type="button" onclick={toggle} aria-label={t('a11y.play_pause')} class="block w-full cursor-pointer" data-ctx-button>
		{#if flash}
			<!-- No backdrop-blur: re-blurring the plate on every frame of the scale is what made this
			     stutter on WebKitGTK. Transform and opacity only. -->
			<div
				in:scale={{ start: 0.7, duration: motionMs(150), easing: cubicOut }}
				out:scale={{ start: 1.3, duration: motionMs(320), easing: cubicOut }}
				class="pointer-events-none absolute inset-0 z-10 flex items-center justify-center"
			>
				<div class="rounded-full bg-black/55 p-3.5 text-white">
					<!-- icon is frozen at mount, so swap via showAlt, not a ternary. -->
					<HugeiconsIcon
						icon={PauseIcon}
						altIcon={PlayIcon}
						showAlt={flash === 'play'}
						class="h-7 w-7"
					/>
				</div>
			</div>
		{/if}
		<!-- The picture is not built here. VideoSurface owns it so it survives this view being
		     closed, and this is where it gets moved to while the view is open. `display: contents`
		     so the wrapper generates no box of its own and the video's `w-full` still resolves
		     against the button. -->
		{#if prefs.nativeVideo}
			<!-- Transparent once the picture is up (+layout paints everything around it), black until
			     then, and black again while the view flies out. -->
			{#if showVideo()}
				<div
					class="aspect-video w-full rounded-2xl inert:bg-black {video.hole ? '' : 'bg-black'}"
					{@attach holeFor}
				></div>
			{/if}
		{:else}
			<!-- Not while theater mode is up: it borrows the picture, and this takes it back when
			     theater closes (the attachment re-runs on the flag). -->
			<div
				class="contents"
				{@attach (box: HTMLElement) => {
					if (ui.theaterOpen) return;
					claimVideo(box);
					return () => parkVideo(box);
				}}
			></div>
		{/if}
		<!-- The artwork, when the video above isn't the picture. In the new layout a new track's cover
		     settles in from a little smaller: the one motion there, and it says the song changed. -->
		{#if !showVideo()}
			{#key playback.now?.videoId}
					<div in:scale={{ start: 0.96, duration: motionMs(360), easing: cubicOut }} class="relative" data-np-cover>
						{@render cover()}
						<!-- A hairline round the edge, so a cover that is mostly the background's colour
						     still has one. A ring, not a shadow: the glow behind it is the depth. -->
						<div
							class="pointer-events-none absolute inset-0 rounded-2xl ring-1 ring-inset ring-foreground/10"
						></div>
					</div>
				{/key}
		{/if}
	</button>
{/snippet}

{#snippet cover()}
	{#if src && attempt < srcs.length}
		<!-- The 120 underneath is the one the player bar already has for this track, so it paints on
		     the frame the track changes. Without it an <img> keeps showing the *previous* track's
		     picture for as long as this one's fetch takes (#77): 720 is a size nothing else in the
		     app asks for, so it is always a cold request. -->
		<img
			data-flip-cover
			{src}
			alt=""
			onerror={imgFailed}
			onload={(e) => isMissingThumb(e) && imgFailed()}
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
{/snippet}

<!-- Two columns (narrow window, or a video): queue, lyrics and comments as tabs beside the picture.
     A tint of the background rather than a card, so the room's colour still comes through. No
     backdrop-filter: it would re-run on every lyrics frame. `relative z-0` gives the scroller inside
     its own stacking context: without one, the cover's scale-in next door blanks its scrollbar on
     WebKitGTK while it runs (docs/UI-PERFORMANCE.md). -->
{#snippet tabs()}
	<div
		in:fly={{ x: 48, duration: motionMs(280), easing: cubicOut }}
		data-np-side
		class="relative z-0 flex min-h-0 flex-col {big
			? 'flex-1 bg-background/45'
			: 'w-full border-l border-foreground/10 bg-background/55 md:w-[22rem] xl:w-[26rem]'}"
		data-np-keep
	>
		<Tabs.Root
			value={np.tab}
			onValueChange={(v) => (np.tab = v as typeof np.tab)}
			class="min-h-0 flex-1 gap-0"
		>
			<div
				class="flex shrink-0 items-center gap-2 px-4 pt-3 {big ? 'justify-end' : ''}"
			>
				<Tabs.List
					variant="line"
					class={big ? 'hidden' : 'flex-1 justify-start gap-5'}
				>
					<Tabs.Trigger value="queue" class="flex-none px-0.5">
						{t('player.queue')}
					</Tabs.Trigger>
					<Tabs.Trigger value="lyrics" class="flex-none px-0.5">
						{t('player.lyrics')}
					</Tabs.Trigger>
					{#if !api.isLocalId(playback.now?.videoId)}
						<Tabs.Trigger value="comments" class="flex-none px-0.5">
							{t('player.comments')}
						</Tabs.Trigger>
					{/if}
				</Tabs.List>
				{#if !big}
					<button
						type="button"
						onclick={() => hideNpSide(true)}
						class="order-last flex size-8 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
						aria-label={t('player.hide_panel')}
						title={t('player.hide_panel')}
					>
						<HugeiconsIcon icon={SidebarRight01Icon} class="h-4 w-4" />
					</button>
				{/if}
				{#if np.tab === 'lyrics'}
					<button
						type="button"
						onclick={() => (big = !big)}
						class="flex size-8 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
						aria-label={big ? t('player.shrink_lyrics') : t('player.enlarge_lyrics')}
						title={big ? t('player.shrink_lyrics') : t('player.enlarge_lyrics')}
					>
						<!-- icon swap via altIcon/showAlt: `icon` is frozen at mount -->
						<HugeiconsIcon
							icon={Maximize01Icon}
							altIcon={Minimize01Icon}
							showAlt={big}
							class="ico-grow h-4 w-4"
						/>
					</button>
				{/if}
			</div>
			<!-- Only the open tab is mounted: bits-ui keeps inactive content in the DOM, which would
			     leave LyricsView fetching lyrics for every track you never asked to see. -->
			{#if np.tab === 'queue'}
				<Tabs.Content value="queue" class="flex min-h-0 flex-col">
					<Deferred delay={settled ? 120 : 520} class="flex min-h-0 flex-1 flex-col"><QueueList /></Deferred>
				</Tabs.Content>
			{:else if np.tab === 'comments'}
				<Tabs.Content value="comments" class="flex min-h-0 flex-col">
					<Deferred delay={settled ? 120 : 520} class="flex min-h-0 flex-1 flex-col"><CommentsView /></Deferred>
				</Tabs.Content>
			{:else}
				<Tabs.Content value="lyrics" class="flex min-h-0 flex-col">
					<Deferred delay={settled ? 120 : 520} class="flex min-h-0 flex-1 flex-col"><LyricsView expanded={big} /></Deferred>
				</Tabs.Content>
			{/if}
		</Tabs.Root>
	</div>
{/snippet}

<!-- Three columns: the lyrics have the middle, and stay mounted whatever the side column shows. -->
{#snippet lyricsColumn()}
	<div data-np-lyrics data-np-keep class="relative z-0 flex min-h-0 min-w-0 flex-1 flex-col">
		<Deferred delay={settled ? 120 : 520} class="flex min-h-0 flex-1 flex-col"><LyricsView expanded /></Deferred>
	</div>
{/snippet}

{#snippet side()}
	<div data-np-side in:fly={{ x: 48, duration: motionMs(280), easing: cubicOut }} data-np-keep class="relative z-0 flex min-h-0 w-80 shrink-0 flex-col pt-4 pr-2">
		<div class="flex shrink-0 items-center gap-2 px-3 pb-2">
			<Tabs.Root value={sideTab} onValueChange={(v) => (np.tab = v as typeof np.tab)} class="min-w-0 flex-1">
				<Tabs.List class="stage-seg">
					<Tabs.Trigger value="queue">{t('player.queue')}</Tabs.Trigger>
					{#if !local}<Tabs.Trigger value="comments">{t('player.comments')}</Tabs.Trigger>{/if}
				</Tabs.List>
			</Tabs.Root>
			<button
				type="button"
				onclick={() => hideNpSide(true)}
				class="flex size-8 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
				aria-label={t('player.hide_panel')}
				title={t('player.hide_panel')}
			>
				<HugeiconsIcon icon={SidebarRight01Icon} class="h-4 w-4" />
			</button>
		</div>
		<Deferred delay={settled ? 120 : 720} class="flex min-h-0 flex-1 flex-col">
			{#if sideTab === 'queue'}<QueueList />{:else}<CommentsView />{/if}
		</Deferred>
	</div>
{/snippet}

<!-- The folded column: the three tabs as icons, each opens it on that tab. -->
{#snippet foldedRail()}
	<div
		in:fade={{ duration: motionMs(200) }}
		data-np-side
		class="relative z-0 flex w-14 shrink-0 flex-col items-center gap-1 border-l border-foreground/10 bg-background/55 pt-3"
		data-np-keep
	>
		{#each [['queue', Queue01Icon, t('player.queue')], ['lyrics', TextIcon, t('player.lyrics')], ['comments', Comment01Icon, t('player.comments')]] as const as [id, icon, label] (id)}
			{#if (id !== 'comments' || !local) && !(wide && id === 'lyrics')}
				<button
					type="button"
					onclick={() => {
						np.tab = id;
						hideNpSide(false);
					}}
					class="flex size-10 cursor-pointer items-center justify-center rounded-xl transition-colors hover:bg-foreground/10 hover:text-foreground {np.tab ===
					id
						? 'text-primary'
						: 'text-muted-foreground'}"
					aria-label={label}
					title={label}
				>
					<HugeiconsIcon {icon} class="ico-{id === 'comments' ? 'lyrics' : id} h-5 w-5" />
				</button>
			{/if}
		{/each}
	</div>
{/snippet}

<!-- Covers the stage and the page, not the capsule. The dock at its foot is the transport.
     z-20 matches the highest a page uses for its own chrome and wins the tie on DOM order, since
     <main> is static. Its shrink button, E and Esc minimise it; clicking the backdrop does not. -->
<div
	in:unfold={{ ms: motionMs(460) }}
	out:unfold={{ ms: motionMs(380), closing: true }}
	onoutrostart={() => ((settled = pageCover.player = false), setHole(null))}
	onintroend={() => (settled = pageCover.player = true)}
	bind:this={view}
	data-np-view
	data-np-rain={rainRoom || undefined}
	class="absolute inset-2 z-20 flex flex-col overflow-hidden rounded-[1.5rem] {rainRoom
		? ''
		: 'ring-1 ring-foreground/10 inert:bg-background'} {video.hole || rainRoom ? '' : 'bg-background'}"
>
	<!-- The ambient light (Settings > Video): the video's colours spilling into the view around it. Not
	     under theater mode, which covers this view. -->
	{#if prefs.ambient && showVideo() && picBox && !ui.theaterOpen}
		<Ambient box={picBox} />
	{/if}

	<!-- The room, lit by the cover. Three layers, none of which repaint with the content over
	     them: the wash (the cover pre-blurred into a small bitmap once per track and stretched, no
	     live filter), a mesh of soft blobs off the cover's colour (painted fills), and a vignette
	     back to the background so the title and the queue read over whatever the cover was.
	     Not while a video plays. The video fills the view on its own, and on Linux everything
	     around mpv's picture is painted by +layout, so a layer here would cover the picture. -->
		<!-- Rain is drawn by +layout across the whole window, so the view stays clear over it. -->
		{#if appearance.backdrop !== 'auto' && appearance.backdrop !== 'rain' && !showVideo()}
			{#if !ui.theaterOpen}
				<BackdropStyle kind={appearance.backdrop} aurora={room.aurora} live={!playback.paused} />
				<div
					class="pointer-events-none absolute inset-0 bg-[radial-gradient(100%_95%_at_35%_42%,transparent_25%,var(--background)_100%)]"
				></div>
			{/if}
		{:else if appearance.artworkBackground && !showVideo() && !rainRoom}
			<!-- The window's own light, the same two layers +layout paints behind the pages. -->
			<CoverLight ambient={!appearance.vividBackground} />
			<CoverLight corner />
			{#if appearance.vividBackground}<CoverLight flip />{/if}
			{#key room.mesh}
				<div
					transition:fade={{ duration: motionMs(1100) }}
					class="pointer-events-none absolute -inset-[15%]"
					style="background-image:{room.mesh}"
				></div>
			{/key}
			<div
				class="pointer-events-none absolute inset-0 bg-[radial-gradient(100%_95%_at_35%_42%,transparent_25%,var(--background)_100%)]"
			></div>
		{/if}

		<div class="flex min-h-0 flex-1">
		<!-- The picture and what's playing. `relative z-0` is a stacking context of its own, so the
		     record and the glow behind the picture stay above the room instead of sinking under it. -->
		{#if !big}
			<section
				class="relative z-0 min-w-0 flex-col px-6 pt-3 pb-4 lg:px-8 {wide
					? 'flex w-[30%] shrink-0'
					: 'hidden flex-1 md:flex'}"
			>
				<!-- The Song/Video switch. The way out is the player bar's chevron, E or Esc. -->
				{#if canSwitch()}
					<div data-np-row class="flex h-9 shrink-0 items-center justify-center">
						<div use:slideMark class="seg flex rounded-full bg-foreground/[0.07] p-1 [--mark-shadow:var(--shadow-sm)]" role="group" data-np-keep>
							{@render mode(false, t('player.song'))}
							{@render mode(true, t('player.video'))}
						</div>
					</div>
				{/if}

				<!-- A size container, so the picture can be sized against the space actually left
				     for it (cqw/cqh) instead of guessing at the window's chrome. -->
				<div class="flex min-h-0 flex-1 items-center justify-center [container-type:size]">
					<div
						style="--side:{showVideo() ? VIDEO_SIDE : ART_SIDE};--s:var(--side);width:var(--side)"
						data-np-keep
						data-ctx
					>
						<!-- svelte-ignore a11y_no_static_element_interactions -- wheel is the volume gesture -->
						<div
								bind:this={picBox}
								class="relative {showVideo() ? '' : 'cover-rest'} {appearance.livingCover ? 'living-cover' : ''}"
								data-paused={playback.paused ? '' : undefined}
								onwheel={onWheel}
							>
							{#if !showVideo()}
								<!-- The light the cover sits in: bigger than it and behind it, so it reads
								     as a spill, where a shadow this size would be re-blurred on every
								     repaint. -->
								<div
									data-np-glow
									class="pointer-events-none absolute -inset-[14%] -z-10 opacity-60 dark:opacity-75"
									style="background-image:{room.glow}"
								></div>
							{/if}
							{#if appearance.vinyl && !showVideo()}
								<div aria-hidden="true" use:spin={!playback.paused && view_.visible} use:tuck={playback.now?.videoId} data-spinning={!playback.paused || undefined} class="stage-vinyl pointer-events-none absolute top-2 -right-[22%] -z-[5] rounded-full"></div>
							{/if}
							{#if volFlash}{@render volPlate()}{/if}
							{@render picture()}
						</div>

						<!-- Not while the lyrics column is showing the same line beside it. -->
						{#if appearance.coverLyric && !wide && !(!folded && np.tab === 'lyrics')}
							<!-- Folds away and back, so the cover and title glide to their new places. Not
							     under a video: mpv's picture on Linux cannot follow a moving box. -->
							<div
								data-np-row
								transition:slide={{ duration: showVideo() ? 0 : motionMs(320), easing: cubicOut }}
							>
								<CoverLyric onopen={openLyrics} />
							</div>
						{/if}

						<!-- What's playing. Title, then artists a step smaller and dimmer, close under
						     it. The title scales with the picture, so it reads as part of it rather
						     than a caption. Without the lyric line it keeps the gap that line's closed
						     slot plus this margin add up to. -->
						<div
							class="{appearance.coverLyric ? 'mt-3' : 'mt-6'} flex items-start gap-3"
						>
							{#key playback.now?.videoId}
							<div data-np-row class="enter min-w-0 flex-1">
								<h1
									class="focus-in font-heading leading-[1.15] font-bold tracking-tight [overflow-wrap:anywhere]"
									style="font-size:clamp(1.5rem, var(--side) * 0.09, 2rem)"
									title={playback.now?.title}
								>
									{#if albumId}
										<!-- There is no page per song, so the title goes to its album. Local
										     files have none to go to. The clamp is on the span: a button
										     inside a clamped h1 would count as one line however many it
										     wraps to. -->
										<button
											type="button"
											onclick={() => goto(`/album/${encodeURIComponent(albumId)}`)}
											class="group block max-w-full cursor-pointer text-left"
										>
											<span class="line-clamp-2 decoration-2 underline-offset-4 group-hover:underline">
												{playback.now?.title}
											</span>
										</button>
									{:else}
										<span class="line-clamp-2">{playback.now?.title ?? t('player.not_playing')}</span>
									{/if}
								</h1>
								<!-- Artists, then the album and its year (#664, `playerAlbum`), as theater shows them. -->
								<p class="mt-0.5 flex min-w-0 items-baseline text-base">
									<ArtistLine
										runs={playback.now?.artistRuns}
										text={playback.now?.artists ?? ''}
										class="text-muted-foreground"
									/>
								</p>
								<!-- The album and its year get a line of their own: sharing the artist's, a narrow column
								     cut the artist down to its first letter. -->
								{#if album && appearance.playerAlbum}
									<p class="mt-0.5 flex min-w-0 items-baseline gap-2 text-sm">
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
									</p>
								{/if}
							</div>
							{/key}
							<!-- Like, and the same ⋮ menu as the player bar's (save to playlist, radio,
							     go to, tempo). Right-clicking the picture or the title opens it too. -->
							<div data-np-row class="flex shrink-0 items-center gap-0.5">
								{#if playback.now && !local}
									<button
										type="button"
										onclick={toggleLike}
										class="flex size-10 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
										aria-label={t('common.like')}
										aria-pressed={playback.rating === 'like'}
									>
										<span
											class="inline-flex"
											class:animate-heart-pop={justLiked}
											onanimationend={() => (justLiked = false)}
										>
											<HugeiconsIcon
												icon={FavouriteIcon}
												class="ico-like h-5 w-5 {playback.rating === 'like'
													? 'fill-current text-primary'
													: ''}"
											/>
										</span>
									</button>
								{/if}
								{#if showVideo()}
									<!-- Opens theater straight into cinema. data-np-keep: without it the backdrop
									     click handler treats this as a click outside and closes Now Playing, and its
									     hole teardown blanks the picture under theater. -->
									<button
										type="button"
										onclick={() => {
											video.cinema = true;
											ui.theaterOpen = true;
										}}
										class="flex size-10 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
										aria-label={t('player.fullscreen_video')}
										title="{t('player.fullscreen_video')} (T)"
										data-np-keep
									>
										<HugeiconsIcon icon={FullScreenIcon} class="ico-grow h-5 w-5" />
									</button>
								{/if}
								{#if currentSong}
									<TrackMenu
										song={currentSong}
										extras
										playlistId={playback.queue.sourceId}
										queueIndex={playback.queue.currentIndex}
										onAdd={() => openAddToPlaylist(currentSong!)}
										triggerClass="flex size-10 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
									/>
								{/if}
							</div>
						</div>
					</div>
				</div>
			</section>
		{/if}
		{#if wide}
			{@render lyricsColumn()}
			{#if folded}{@render foldedRail()}{:else}{@render side()}{/if}
		{:else if folded}
			{@render foldedRail()}
		{:else}
			{@render tabs()}
		{/if}
		</div>
		<Dock />
</div>
