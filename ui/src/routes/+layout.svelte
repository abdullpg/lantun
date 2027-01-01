<script lang="ts">
	import { fromAction } from 'svelte/attachments';
	import { hoverPill } from '$lib/motion/hoverpill';
	import './layout.css';
	import favicon from '$lib/assets/favicon.svg';
	import { ModeWatcher, mode } from 'mode-watcher';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		CheckmarkCircle02Icon,
		AlertCircleIcon,
		InformationCircleIcon,
		Cancel01Icon
	} from '@hugeicons/core-free-icons';
	import { browser } from '$app/env';
	import { afterNavigate, onNavigate } from '$app/navigation';
	import { routeTransition, routing } from '$lib/motion/routetransition';
	import { cardTilt } from '$lib/motion/tilt';
	import { tooltips } from '$lib/motion/tooltip';
	import { cancelRestore, restoreTo } from '$lib/system/scrollrestore';
	import { onMount, untrack } from 'svelte';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { listen } from '@tauri-apps/api/event';
	import { fly } from 'svelte/transition';
	import { cubicOut } from 'svelte/easing';
	import {
		appearance,
		applyArtworkAccent,
		prewarmArtworkAccent,
		refreshArtworkAccent,
		initTheme,
		motionMs,
		theme
	} from '$lib/theme/theme.svelte';
	import { loadAppIcon } from '$lib/theme/appicon.svelte';
	import { watchLimusic } from '$lib/integrations/limusic.svelte';
	import { thumb } from '$lib/library/thumb';
	import { t } from '$lib/i18n.svelte';
	import { blockForeignDrag, blockStrayDrag, dragScroll } from '$lib/library/dnd';
	import { notePress, skipSelectClick, suppressNative } from '$lib/system/menu';
	import Titlebar from '$lib/components/shell/Titlebar.svelte';
	import ResizeBorders from '$lib/components/shell/ResizeBorders.svelte';
	import AddToPlaylist from '$lib/components/dialogs/AddToPlaylist.svelte';
	import NewPlaylistDialog from '$lib/components/dialogs/NewPlaylistDialog.svelte';
	import SettingsDialog from '$lib/components/settings/SettingsDialog.svelte';
	import TempoPitchDialog from '$lib/components/player/TempoPitchDialog.svelte';
	import ShareDialog from '$lib/components/dialogs/ShareDialog.svelte';
	import ChannelPicker from '$lib/components/dialogs/ChannelPicker.svelte';
	import ListenTogether from '$lib/components/dialogs/ListenTogether.svelte';
	import LinkDialog from '$lib/components/dialogs/LinkDialog.svelte';
	import LinkSharePrompt from '$lib/components/dialogs/LinkSharePrompt.svelte';
	import ImportDialog from '$lib/components/dialogs/ImportDialog.svelte';
	import BackupDialog from '$lib/components/settings/BackupDialog.svelte';
	import KaraokeSetupDialog from '$lib/components/player/KaraokeSetupDialog.svelte';
	import { handleImportDrop, initImport } from '$lib/library/import.svelte';
	import { revealSections } from '$lib/motion/reveal';
	import MiniPlayer from '$lib/components/player/MiniPlayer.svelte';
	import WallStage from '$lib/components/shell/WallStage.svelte';
	import { serveWallpaper } from '$lib/system/wallpaper.svelte';
	import { miniReady } from '$lib/api';
	import FloatingLyrics from '$lib/components/lyrics/FloatingLyrics.svelte';
	import NowPlaying from '$lib/components/player/NowPlaying.svelte';
	import Stage from '$lib/components/player/Stage.svelte';
	import CoverLight from '$lib/components/player/CoverLight.svelte';
	import RainGlass from '$lib/components/scene/RainGlass.svelte';
	import Welcome from '$lib/components/shell/Welcome.svelte';
	import TheaterMode from '$lib/components/player/TheaterMode.svelte';
	import Recap from '$lib/components/recap/Recap.svelte';
	import { offerVerse } from '$lib/player/resumeverse.svelte';
	import VideoSurface from '$lib/components/player/VideoSurface.svelte';
	import CommandPalette from '$lib/components/shell/CommandPalette.svelte';
	import PluginCenter from '$lib/components/plugins/PluginCenter.svelte';
	import PluginPopup from '$lib/components/plugins/PluginPopup.svelte';
	import PluginStyles from '$lib/components/plugins/PluginStyles.svelte';
	import { loadPlugins, pluginTrack, sendPlugins } from '$lib/plugins/plugins.svelte';
	import KeyboardShortcuts from '$lib/components/shell/KeyboardShortcuts.svelte';
	import { Button } from '$lib/components/ui/button';
	import { auth, dismissToast, holdToasts, initApp, net, np, pageCover, playback, prefs, toast, ui, viewUp } from '$lib/player/player.svelte';
	import { flip } from 'svelte/animate';
	import { installImgFallback, retryBrokenImages } from '$lib/library/imgfallback';
	import { installPressFx } from '$lib/motion/pressfx';
	import { installPointerGlow } from '$lib/motion/pointerglow';
	import { swipeAway } from '$lib/motion/swipeaway';
	import { autoBackupStatus, diagnostics, isLocalId } from '$lib/api';
	import { syncBackupWebPrefs } from '$lib/system/automatic-backup';
	import { watchWebPrefs } from '$lib/system/webprefs';
	import { copyText } from '$lib/system/clipboard';
	import { video, showVideo } from '$lib/system/video.svelte';
	import { keepAwake } from '$lib/system/wakelock';
	import { initWin, windowCorners } from '$lib/system/win.svelte';
	import { initZoom } from '$lib/motion/zoom.svelte';
	import { initShortcuts } from '$lib/system/shortcuts';
	import { initErrorLog } from '$lib/system/errlog';
	import {
		updateState,
		availableMessage,
		installLabel,
		installUpdate,
		openDownloadPage,
		checkForUpdatesQuiet,
		QUIET_INTERVAL_MS
	} from '$lib/system/updater.svelte';
	import { serveIsland } from '$lib/system/islandlink.svelte';

	function windowLabel(): string {
		if (!browser) return '';
		try {
			return getCurrentWindow().label;
		} catch {
			return location.pathname.startsWith('/wall') ? 'wall' : 'main';
		}
	}

	// The mini player runs this same SPA in a second window (Rust `mini.rs`), so the window label is
	// what tells the two apart: `mini` gets the widget instead of the app chrome, and none of the
	// routes below it are ever rendered. Constant for the window's lifetime.
	const label = windowLabel();
	const isMini = label === 'mini';
	// The floating lyrics window (Rust `lyricswindow.rs`) branches the same way.
	const isLyrics = label === 'lyrics';
	// The wallpaper page: this SPA in a browser, served by `services/wallpaper.rs`.
	const isWall = label === 'wall';
	const isMain = !isMini && !isLyrics && !isWall;

	// SvelteKit's `snapshot` keys a saved scroll to the *history entry*: two visits to the same URL
	// each restore the position they left at, where a URL→scroll Map would collapse both onto the
	// last save. Kit 2.69 reads `.snapshot` off the bound component *instance* (the generated
	// root.svelte does `bind:this`), so it must be exported from this script, not the module. This
	// covers every route that scrolls `<main>` (`$lib/scrollrestore`); /playlist/[id] scrolls its
	// own container and exports a snapshot of its own.
	let scroller = $state<HTMLElement | null>(null);
	/** Scroll offsets inside the page while it is out of rendering (below). */
	let parked: [Element, number, number][] | null = null;
	export const snapshot = {
		capture: () =>
			scroller ? (parked?.find(([el]) => el === scroller)?.[1] ?? scroller.scrollTop) : null,
		restore: (y: unknown) => {
			if (!scroller || typeof y !== 'number') return;
			restoreTo(scroller, y);
		}
	};
	// The page under the player view or theater is out of rendering while one of them covers it.
	// Left in, it paid for every restyle nobody could see: a song change restyles the document, and
	// with Home under the player view it took twice the main-thread time it does without
	// (docs/UI-PERFORMANCE.md), which is what showed up as a hitch in a game on another monitor.
	// Scroll offsets inside are parked and put back, in case the engine drops them while skipped. Both views close on navigation; `snapshot.capture` reads the parked offset all the same.
	$effect(() => {
		const covered = pageCover.player || pageCover.theater || pageCover.recap;
		untrack(() => {
			const main = scroller;
			if (!main || covered === (parked !== null)) return;
			if (covered) {
				parked = [main, ...main.querySelectorAll('*')]
					.filter((el) => el.scrollTop || el.scrollLeft)
					.map((el) => [el, el.scrollTop, el.scrollLeft]);
				// Skipped, not removed: its layout is kept, so closing the view has nothing to rebuild.
				main.style.contentVisibility = 'hidden';
			} else {
				main.style.contentVisibility = '';
				for (const [el, top, left] of parked!) {
					el.scrollTop = top;
					el.scrollLeft = left;
				}
				parked = null;
			}
		});
	});
	onNavigate(routeTransition);
	afterNavigate((nav) => {
		// The new page eases in as one piece. On the scroller: most pages have several roots, and
		// animating the first alone moved the header and left the rest behind.
		if (nav.type !== 'enter' && !routing())
			scroller?.animate([{ opacity: 0 }, {}], {
				duration: motionMs(280),
				easing: 'cubic-bezier(0.22, 1, 0.36, 1)'
			});
		if (!scroller || !nav.to) return;
		// Navigation from inside a full-screen overlay leaves the previous page's scroll parked:
		// drop it so closing the overlay never drags the new route back to the old page's offset.
		if (parked) parked = [];
		// Kit invokes snapshot.restore after afterNavigate on its own, so back/forward needs
		// nothing here. Direct navigation (a link, the sidebar, a fresh history entry) starts at
		// the top instead.
		if (nav.type === 'popstate') return;
		// A direct navigation mid-restore must kill the settle loop — a link clicked while the
		// previous page's restore was still re-applying would otherwise keep writing y beneath it.
		cancelRestore();
		scroller.scrollTop = 0;
	});

	let { children } = $props();
	// A local file has no YouTube comments, and the stage and the view hide their comments tabs for
	// it: the view goes back to the tab that was open before comments.
	let tabBeforeComments = $state<'queue' | 'lyrics'>('queue');
	$effect(() => {
		if (np.tab !== 'comments') tabBeforeComments = np.tab;
	});
	$effect(() => {
		if (!playback.now || !isLocalId(playback.now.videoId)) return;
		if (np.tab === 'comments') np.tab = tabBeforeComments;
	});

	// "Adapt colors to artwork": re-run on every track change and on the toggle itself. The 120px
	// cover is the one the player bar has already loaded, so this costs no extra request. A Matugen
	// palette owns every colour while it's on, so the artwork stands down.
	const artworkTint = $derived(appearance.artworkAccent && !appearance.matugen && theme.id !== 'mono');
	$effect(() => {
		applyArtworkAccent(artworkTint ? thumb(playback.now?.thumbnail, 120) : null);
	});
	// The accent is banded against the active theme (a cover's colour that reads on a light page is
	// mud on a dark one, #137), so flipping light/dark has to re-derive it from the same cover.
	$effect(() => {
		refreshArtworkAccent(mode.current === 'dark');
	});
	// Same colour, one track early. Reading it off the queue instead of the track change means the
	// palette starts moving on the frame the artwork swaps, not after a fetch and a decode.
	$effect(() => {
		if (!artworkTint) return;
		const q = playback.queue;
		prewarmArtworkAccent(thumb(q.items[q.currentIndex + 1]?.thumbnail, 120));
	});

	// Plugins hear of each new song (main window only so mini/lyrics windows never emit twice).
	onMount(() => {
		if (isMain) void loadPlugins();
	});
	let heard = '';
	$effect(() => {
		if (!isMain) return;
		const now = playback.now;
		if (!now || now.videoId === heard) return;
		heard = now.videoId;
		untrack(() => sendPlugins({ type: 'track_changed', track: pluginTrack(now) }));
	});

	// The recovery notice's copy button (#807): the same report as Settings > About. The reload
	// kept the Rust process, so the log in it still holds the crash or the hang.
	let recoveryCopy = $state<'idle' | 'busy' | 'copied'>('idle');
	let recoveryCopyTimer: ReturnType<typeof setTimeout> | undefined;
	async function copyRecoveryDiagnostics() {
		recoveryCopy = 'busy';
		try {
			await copyText(await diagnostics());
			recoveryCopy = 'copied';
			clearTimeout(recoveryCopyTimer);
			recoveryCopyTimer = setTimeout(() => (recoveryCopy = 'idle'), 2500);
		} catch (e) {
			recoveryCopy = 'idle';
			toast.error(String(e));
		}
	}

	// Theater mode or a music video playing: the screen is being watched, so it does not sleep.
	$effect(() => {
		if (isMain && !playback.paused && (ui.theaterOpen || showVideo())) return keepAwake();
	});

	// Apply the saved accent color before the first paint (ssr=false → nothing renders until now).
	if (browser) initTheme();
	// The custom app icon (#173) is a file on disk, so the titlebar has to ask Rust for it.
	if (browser && isMain) void loadAppIcon();

	// Wire the Tauri event bridge once for the whole app; teardown on destroy. Check for an update
	// on every app open (silent unless one exists).
	// Back online: pictures that failed while offline get another go.
	$effect(() => {
		if (net.online) retryBrokenImages();
	});

	onMount(() => {
		// Not a window of ours: it has no backend to report to or listen to.
		if (isWall) return;
		// Before the mini-window bail-out: both windows run this SPA and both can throw.
		const teardownErrorLog = initErrorLog();
		installImgFallback(); // lives as long as the window: no teardown
		const teardownPressFx = installPressFx();
		if (isMini) {
			// The widget gets the transport keys too. No zoom: it is a fixed-size card.
			const teardownMiniApp = initApp(true);
			const teardownMiniKeys = initShortcuts(true);
			miniReady().catch(console.warn);
			return () => {
				teardownMiniApp();
				teardownMiniKeys();
				teardownPressFx();
				teardownErrorLog();
			};
		}
		// Playback state only: no keys (it is a display, it rarely has focus) and none of the rest.
		if (isLyrics) {
			const teardownLyricsApp = initApp(true);
			return () => {
				teardownLyricsApp();
				teardownPressFx();
				teardownErrorLog();
			};
		}
		// First: it reveals the window (see initWin).
		const teardownWin = initWin();
		const teardownGlow = installPointerGlow();
		checkForUpdatesQuiet();
		// Repeat while the app stays open: ✕ hides to tray by default, so this component can stay
		// mounted for days and a mount-only check would never see a release published in between.
		const updateTimer = setInterval(checkForUpdatesQuiet, QUIET_INTERVAL_MS);
		const teardownApp = initApp();
		const teardownWall = serveWallpaper();
		const teardownVerse = offerVerse();
		const teardownLimusic = watchLimusic();
		const teardownZoom = initZoom();
		const teardownShortcuts = initShortcuts();
		initImport();
		const teardownIsland = serveIsland();
		let syncing = false;
		let changed = false;
		let mounted = true;
		const syncPrefs = async () => {
			changed = true;
			if (syncing) return;
			syncing = true;
			while (mounted && changed) {
				changed = false;
				try {
					await syncBackupWebPrefs();
				} catch (error) {
					console.error('Could not cache web preferences for automatic backup', error);
				}
			}
			syncing = false;
		};
		const stopWatchingPrefs = watchWebPrefs(syncPrefs);
		window.addEventListener('storage', syncPrefs);
		let reportedBackupFailure = false;
		const showBackupFailure = (error: string) => {
			reportedBackupFailure = true;
			toast.error(t('settings.data.auto_backup_failed', { error }));
		};
		const backupListener = listen<string>('auto-backup-failed', ({ payload: error }) => {
			showBackupFailure(error);
		}).catch((error) => {
			console.error('Automatic backup listener failed', error);
		});
		void backupListener.then(async () => {
			// A persisted schedule can fail before the webview has mounted.
			const status = await autoBackupStatus();
			if (mounted && !reportedBackupFailure && status.schedule.enabled && status.error) {
				showBackupFailure(status.error);
			}
		}).catch((error) => console.error('Could not read automatic backup status', error));
		void syncPrefs();
		return () => {
			mounted = false;
			clearTimeout(recoveryCopyTimer);
			stopWatchingPrefs();
			window.removeEventListener('storage', syncPrefs);
			void backupListener.then((unlisten) => unlisten?.());
			clearInterval(updateTimer);
			teardownApp();
			teardownWall();
			teardownVerse();
			teardownLimusic();
			teardownWin();
			teardownZoom();
			teardownShortcuts();
			teardownIsland();
			teardownGlow();
			teardownPressFx();
			teardownErrorLog();
		};
	});

	$effect(() => (isMain || isMini ? hoverPill() : undefined));
	$effect(() => (isMain ? cardTilt() : undefined));
	$effect(() => (isMain || isMini ? tooltips() : undefined));

	/** The notice drops and widens like the Dynamic Island: a spring with a little overshoot. */
	const island = (_: Element, { ms }: { ms: number }) => ({
		duration: ms,
		css: (t: number) => {
			const spring = 1 + 2.45 * Math.pow(t - 1, 3) + 1.45 * Math.pow(t - 1, 2);
			const shown = Math.min(1, t * 2.5);
			return `opacity: ${shown}; transform: translateY(${(1 - spring) * -28}px) scale(${0.82 + 0.18 * spring}); filter: blur(${(1 - shown) * 6}px)`;
		}
	});

	// What is asked for, and what is in the DOM: a view stays until its way out has finished.
	const npWanted = $derived(np.open && !!playback.now);
	const theaterWanted = $derived(ui.theaterOpen && !!playback.now);
	const playerUp = $derived(npWanted || viewUp.player);
	const theaterUp = $derived(theaterWanted || viewUp.theater);
	/** The player view is up, without a video: rain stays off a picture someone is watching. */
	const playerOpen = $derived(playerUp && !!playback.now && !showVideo());
	/** The window's sheet of rain: under the player view, and behind the pages too if asked for,
	 *  then off only once a video view has covered them. Theater mode draws its own. */
	const windowRain = $derived(
		appearance.backdrop === 'rain' &&
			!video.hole &&
			!pageCover.theater &&
			(playerOpen || (appearance.rainEverywhere && !(pageCover.player && showVideo())))
	);
</script>

<!-- oncontextmenu: the app's own menus handle their right-click and stop the event, so anything
     that reaches the window is a place where WebKit would have offered back / reload / inspect.
     Text fields and selections keep the native menu (see `suppressNative`). A click that ends a
     drag-select reaches nothing (`skipSelectClick`, #262). -->
<!-- A Spotify export, CSV or link dropped anywhere opens the import (#375); anything else foreign is
     refused as before. -->
<svelte:window
	ondragstartcapture={blockStrayDrag}
	ondragover={blockForeignDrag}
	ondrop={(e) => handleImportDrop(e) || blockForeignDrag(e)}
	oncontextmenu={suppressNative}
	onpointerdowncapture={notePress}
	onclickcapture={skipSelectClick}
/>

<svelte:head><link rel="icon" href={favicon} /></svelte:head>
<ModeWatcher />

<!-- The mini player is the whole window when it is the window: no titlebar, no sidebar, no routes,
     and no toasts (a banner would cover most of a 560x180 widget). -->
{#if isWall}
	<WallStage />
{:else if isMini}
	<MiniPlayer />
{:else if isLyrics}
	<FloatingLyrics />
{:else}
	<!-- The window itself is transparent; this root paints the background and, when not maximized,
	     rounds the corners (the compositor can't round an undecorated window for us on Linux).
	     Theater mode counts as maximized here: it is fullscreen, and rounding it clips the corners
	     of a view that is meant to reach every edge (#139). With a system frame (win.chrome), or on
	     Windows 11, the compositor rounds for us, so ours would only fight it (#504).
	     Invisible while theater mode shows mpv's picture: theater is transparent over the hole, and
	     the titlebar, sidebar or player bar under it would paint over the video. -->
	<div
		data-app-shell
		data-video-hole={video.hole ? '' : undefined}
		class="relative flex h-screen flex-col overflow-hidden text-foreground {video.hole
			? ''
			: 'bg-background'} {windowCorners()} {ui.theaterOpen && video.hole ? 'invisible' : ''}"
	>
		{#if video.hole}
			<!-- Linux: mpv draws the music video underneath the page (nativevideo.rs), so the page
			     paints its background everywhere except the picture's box: a spread shadow, not a
			     blur, so it costs one static paint. At -z-10 it sits under everything else, and the
			     root's own background and <main> step aside while it is up (both paint the box). -->
			<div
				aria-hidden="true"
				class="pointer-events-none visible absolute -z-10 rounded-2xl"
				style="left:{video.hole.x}px;top:{video.hole.y}px;width:{video.hole.w}px;height:{video.hole
					.h}px;box-shadow:0 0 0 100vmax var(--background)"
			></div>
		{/if}
		<ResizeBorders />
		<!-- Before the capsule and the row, so both paint over it. -->
		{#if appearance.artworkBackground && !video.hole}<CoverLight ambient={!appearance.vividBackground} /><CoverLight corner />{#if appearance.vividBackground}<CoverLight flip />{/if}{/if}
		<!-- One sheet of rain for the whole window, the capsule included (`windowRain`). -->
		{#if windowRain}
			<div data-rain-sheet class="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
				<RainGlass live={!playback.paused} pages={!npWanted || showVideo()} />
			</div>
		{/if}
		<Titlebar />
		<!-- relative: the player view is an absolute overlay inside it. -->
		<div
			data-shell-row
			data-under-rain={pageCover.player && playerOpen && appearance.backdrop === 'rain' && !video.hole ? '' : undefined}
			class="relative flex min-h-0 flex-1 gap-3 overflow-hidden p-2"
		>
			<!-- Taken down, not hidden, under theater, and hidden under the player view: they show their
			     own cover and lyrics. Only once the view is fully over it. -->
			{#if !pageCover.theater}<Stage covered={pageCover.player} />{/if}
			<!-- dragScroll: dragging a card up to home's Shortcuts grid has to be possible from anywhere in
			     the feed, so aiming at the top edge scrolls this container while the drag is in flight. -->
			<main
				data-app-main
				{@attach revealSections}
				class="min-w-0 flex-1 overflow-y-auto overflow-x-hidden {video.hole ? 'invisible' : ''}"
				bind:this={scroller}
				{@attach dragScroll}
			>
				<!-- Remount the current page on sign-in/out so it refetches with the new account, and on
				     a refresh (titlebar button / F5), which drops the browse cache first. -->
				{#key `${auth.epoch}:${ui.epoch}`}
					{@render children()}
				{/key}
			</main>
			<!-- Always mounted, unlike the player view below it: it owns the one <video> element, which
			     has to keep playing while the view is closed. It renders nothing but a zero-sized
			     parking container until the view borrows the picture. Not on Linux, where mpv draws the
			     picture itself (prefs.nativeVideo). -->
			{#if !prefs.nativeVideo}<VideoSurface />{/if}
			{#if playerUp}<NowPlaying open={npWanted} />{/if}
		</div>
	</div>

	<!-- Theater mode covers everything, titlebar included, and puts the window in fullscreen for as
	     long as it is mounted. Nothing playing means nothing to show, and that guard is also what
	     closes it (and leaves fullscreen) when the queue runs out. -->
	{#if theaterUp}<TheaterMode open={theaterWanted} />{/if}
	{#if ui.recapOpen}<Recap />{/if}

	<CommandPalette />
	<PluginStyles />
	<PluginCenter />
	<PluginPopup />
	<Welcome />
	<KeyboardShortcuts />
	<AddToPlaylist />
	<NewPlaylistDialog />
	<ShareDialog />
	<SettingsDialog />
	<TempoPitchDialog bind:open={ui.tempoPitchOpen} />
	<ChannelPicker />
	<ListenTogether />
	<LinkDialog />
	<LinkSharePrompt />
	<ImportDialog />
	<BackupDialog />
	<KaraokeSetupDialog />

	<!-- The notification banners below run at z-[100]. Dialogs and menus sit at z-50 and portal to
	     <body>, so a z-50 banner loses the tie on DOM order and hides behind an open modal. A banner
	     with buttons also needs pointer-events-auto: an open dialog sets `pointer-events: none` on
	     <body>, so without it the banner shows above the modal but its buttons can't be clicked.
	     All are centred by a full-width flex row, never left-1/2 + -translate-x-1/2: an odd width
	     makes that a half-pixel offset and WebKitGTK resamples the layer, so the text goes soft
	     (the dialog fix in #75). Each has its own height so they can show together: update at
	     bottom-24, toast at bottom-40, recovery at bottom-56. -->
	<!-- The page was reloaded after its web process crashed or hung (#807). Never silent: it stays
	     until closed. Above theater mode (z-40) too, since that covers the whole window. -->
	{#if ui.webRecovery}
		<div
			data-float="recovery"
			transition:fly={{ y: 16, duration: motionMs(220), easing: cubicOut }}
			class="pointer-events-none fixed inset-x-0 bottom-56 z-[100] flex justify-center px-4"
		>
			<div
				role="alert"
				class="pointer-events-auto flex items-center gap-3 rounded-lg border bg-card px-4 py-2 text-sm shadow-lg"
			>
				<HugeiconsIcon icon={AlertCircleIcon} class="h-4 w-4 shrink-0 text-muted-foreground" />
				<span class="min-w-0">
					{ui.webRecovery.reason === 'unresponsive'
						? t('recovery.unresponsive')
						: t('recovery.crashed')}
				</span>
				<Button
					size="sm"
					variant="outline"
					class="shrink-0"
					disabled={recoveryCopy === 'busy'}
					onclick={copyRecoveryDiagnostics}
				>
					{recoveryCopy === 'copied'
						? t('settings.about.diagnostics_copied')
						: t('settings.about.diagnostics')}
				</Button>
				<Button
					variant="ghost"
					size="icon-sm"
					class="-mr-2 shrink-0 text-muted-foreground hover:text-foreground"
					aria-label={t('common.close')}
					onclick={() => (ui.webRecovery = null)}
				>
					<HugeiconsIcon class="ico-turn" icon={Cancel01Icon} strokeWidth={2} />
				</Button>
			</div>
		</div>
	{/if}

	{#if updateState.available}
		<div
			data-float="update"
			transition:fly={{ y: 16, duration: motionMs(220), easing: cubicOut }}
			class="pointer-events-none fixed inset-x-0 bottom-24 z-[100] flex justify-center px-4"
		>
			<div
				class="pointer-events-auto flex items-center gap-3 rounded-lg border bg-card px-4 py-2 text-sm shadow-lg"
			>
				<span class="min-w-0">
					<span class="block">{availableMessage(updateState.available)}</span>
					{#if updateState.available.notes}
						<span class="block max-w-80 truncate text-xs text-muted-foreground" title={updateState.available.notes}>
							{updateState.available.notes.split('\n').find((l) => l.trim() && !l.startsWith('#'))?.replace(/^[-*]\s*/, '') ?? ''}
						</span>
					{/if}
				</span>
				{#if updateState.canInstall}
					<Button size="sm" onclick={installUpdate} disabled={updateState.installing}>
						{installLabel()}
					</Button>
				{:else}
					<!-- Packaged build (.rpm, AUR): the updater can only rewrite an AppImage, so send them
					     to the releases page and let their package manager do it. -->
					<Button size="sm" onclick={openDownloadPage}>{t('settings.about.download_page')}</Button>
				{/if}
				{#if !updateState.installing}
					<!-- "Later": the download stays on disk and the banner comes back on the next check. -->
					<Button
						variant="ghost"
						size="sm"
						class="-mr-2 text-muted-foreground hover:text-foreground"
						onclick={() => (updateState.available = null)}
					>
						{t('settings.about.update_later')}
					</Button>
				{/if}
			</div>
		</div>
	{/if}

	<!-- Newest last, under the ones it follows. The hovered one stays while it is hovered. -->
	<div
		data-toasts
		role="status"
		class="pointer-events-none fixed inset-x-0 top-[calc(var(--capsule-h,3.5rem)+0.375rem)] z-[100] flex flex-col items-center gap-2 px-4"
	>
		{#each ui.toasts as t (t.id)}
		<div
			in:island={{ ms: motionMs(420) }}
			out:island={{ ms: motionMs(260) }}
			animate:flip={{ duration: motionMs(260) }}
		>
			<div
				role="group"
				{@attach fromAction(swipeAway, () => (() => dismissToast(t.id)))}
				onpointerenter={() => holdToasts(t.id, true)}
				onpointerleave={() => holdToasts(t.id, false)}
				class="toast-island pointer-events-auto flex items-center gap-3 px-4 py-2.5 text-sm font-medium"
				style="--toast-ms:{t.ms}ms"
			>
				<span class="toast-life {t.kind === 'error' ? 'bg-destructive' : 'bg-primary'}" aria-hidden="true"></span>
				<!-- Three branches instead of a ternary on `icon`: HugeiconsIcon freezes `icon` at mount, so a
				     new toast replacing a visible one would keep the old glyph. -->
				{#if t.kind === 'success'}
					<HugeiconsIcon icon={CheckmarkCircle02Icon} class="h-4 w-4 shrink-0 text-primary" />
				{:else if t.kind === 'error'}
					<HugeiconsIcon icon={AlertCircleIcon} class="h-4 w-4 shrink-0 text-destructive" />
				{:else}
					<HugeiconsIcon
						icon={InformationCircleIcon}
						class="h-4 w-4 shrink-0 text-muted-foreground"
					/>
				{/if}
				<button type="button" class="cursor-pointer text-left" onclick={() => dismissToast(t.id)}>{t.msg}</button>
				{#if t.action}
					{const action = $derived(t.action)}
					<Button
						size="sm"
						variant="outline"
						class="-my-1 ml-1 h-7"
						onclick={() => {
							dismissToast(t.id);
							action.run();
						}}
					>
						{action.label}
					</Button>
				{/if}
			</div>
		</div>
		{/each}
	</div>
{/if}
