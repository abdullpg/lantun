<script lang="ts">
	import { fromAction } from 'svelte/attachments';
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
	// Three layouts, full (600x200), compact (360x104, #301) and the island (400x100, resting as a
	// 220x34 pill, 400x320 with its search or playlists open). Which one is
	// the window's size: Rust sizes the window and remembers the choice, so the mode has one copy.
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
		Playlist01Icon,
		MoreHorizontalIcon,
		Link01Icon,
		RectangularIcon,
		GoBackward15SecIcon,
		GoForward15SecIcon,
		Search01Icon
	} from '@hugeicons/core-free-icons';
	import LogoMark from '../shell/LogoMark.svelte';
	import { cursorPosition, getCurrentWindow } from '@tauri-apps/api/window';
	import LimusicLoader from '../shell/LimusicLoader.svelte';
	import { fade } from 'svelte/transition';
	import * as Popover from '$lib/components/ui/popover';
	import { slideMark } from '$lib/motion/slidemark';
	import { appearance, motionMs } from '$lib/theme/theme.svelte';
	import * as api from '$lib/api';
	import { playback, commitVolume, cycleRepeat, dragVolume, pendingPlay, trackLoading, SKIP_SECS, skipBy, toggleMute, toggleNowPlayingRating, wheelVolume, prefs, ui } from '$lib/player/player.svelte';
	import { queueTasks } from '$lib/player/queue';
	import { subscribeSpectrum } from '$lib/audio/spectrum.svelte';
	import { lineLevels } from '$lib/audio/viz';
	import { onDestroy, onMount } from 'svelte';
	import { thumb } from '$lib/library/thumb';
	import LyricsView from '../lyrics/LyricsView.svelte';
	import CoverLyric from '../lyrics/CoverLyric.svelte';
	import M3SeekWave from './M3SeekWave.svelte';
	import Marquee from '../shell/Marquee.svelte';
	import { t } from '$lib/i18n.svelte';
	import LiveBadge from '../shell/LiveBadge.svelte';
	import ShuffleMark from './ShuffleMark.svelte';
	import { untrack } from 'svelte';
	import IslandPanel from './IslandPanel.svelte';
	import { parseYtLink } from '$lib/integrations/ytlink';
	import { parseInviteLink } from '$lib/integrations/invite';
	import { isSpotifyLink } from '$lib/library/import.svelte';
	import { MOD, MUTE_COMBO } from '$lib/system/shortcuts';
	import { fmtClock } from '$lib/player/clock';

	// Which of the two the right column is showing. Local, and reset when the widget is destroyed:
	// nothing here is worth persisting. The queue is the default because it is the cheaper view —
	// lyrics only fetch (and run the karaoke clock) while this is 'lyrics'.
	let tab = $state<'queue' | 'lyrics'>('queue');

	// This window has its own JS state and `initApp(true)` stops short of the settings, so without
	// this the widget never asked for a translation.
	// The island's own settings (Settings ▸ Island) come with it: read once, when its window opens.
	/** Half the closed island's width and its height, as drawn below: where the pointer counts. */
	const PILL = { normal: [110, 34], small: [81, 25], line: [60, 10] } as const;
	let islandSize = $state<keyof typeof PILL>('normal');
	let islandOpen = 'hover';
	/** Unknown until read, so a first song can't open one that was told not to. */
	let islandPeek = $state<boolean>();
	api.getSettings()
		.then((s) => {
			prefs.lyricsTranslate = s.lyrics_translate === 'true';
			if (s.island_size === 'small' || s.island_size === 'line') islandSize = s.island_size;
			islandOpen = s.island_open ?? 'hover';
			islandPeek = s.island_peek !== 'false';
		})
		.catch(() => (islandPeek = true));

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
	let height = $state(window.innerHeight);
	// By width: the open island is taller than the compact card.
	// The island is its 400px layout drawn smaller (`ISLAND` in mini.rs), so its window is 340 wide.
	const ISLAND_ZOOM = 0.85;
	const island = $derived(width > 320 && width < 350);
	// The island rests as a pill drawn inside its window, and opens under the pointer.
	let opened = $state(false);
	let sized = $state(false);
	let tall = $state(false);
	const pill = $derived(island && !opened && !tall);
	// Left alone for five seconds, or with something else full screen, the pill tucks into a
	// thin glowing line where it stands.
	let resting = $state(false);
	let fullscreen = $state(false);
	let touched = Date.now();
	const wake = () => {
		touched = Date.now();
		resting = false;
	};
	const tucked = $derived(pill && (resting || fullscreen));
	// The resting line plays along: bass to treble, flat on pause. Not over a full screen game.
	let beat = $state<number[]>([]);
	$effect(() => {
		if (!tucked || fullscreen || appearance.motion === 'off') return;
		const off = subscribeSpectrum((db) => (beat = lineLevels(db)));
		return () => {
			off();
			beat = [];
		};
	});
	/** The island that came by itself is sent back up before its window goes. */
	let leaving = $state(false);
	$effect(() => {
		const off = getCurrentWindow().listen('island-leave', () => (leaving = true));
		return () => void off.then((stop) => stop());
	});
	const compact = $derived(!island && width < 480);

	// The island's panel. `sized` is the taller window with the panel in it, `tall` the card drawn down
	// over it: the window grows first and shrinks last, so the card slides instead of popping.
	let panelTab = $state<'search' | 'library' | 'queue' | 'lyrics' | 'tasks'>('search');
	async function openPanel(tab: typeof panelTab) {
		clearTimeout(closeTimer);
		panelTab = tab;
		opened = true;
		// The keyboard comes too: a click elsewhere then takes it away, and that closes the panel.
		await api.setMiniIslandPanel(true, true).catch(() => {});
		sized = true;
		tall = true;
	}
	let closeTimer: ReturnType<typeof setTimeout>;
	// Esc folds the card too, and it stays folded until the pointer has left it.
	let dismissed = false;
	function onKeydown(e: KeyboardEvent) {
		if (!island) {
			if (e.key === 'Escape') closePanel();
		} else if (e.key === 'Escape') {
			if (tall) closePanel();
			else if (opened) {
				opened = peeking = false;
				dismissed = true;
			}
		} else if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'k') {
			e.preventDefault();
			openPanel('search');
		}
	}
	function closePanel() {
		// An open question is closed by its own two buttons only.
		if (!tall || askLink) return;
		tall = false;
		clearTimeout(closeTimer);
		closeTimer = setTimeout(() => {
			if (tall) return;
			sized = false;
			api.setMiniIslandPanel(false, false).catch(() => {});
		}, motionMs(320));
	}
	// A link dropped on the island, or pasted into its search: YouTube and Spotify go straight to
	// the app, anything else waits for a yes or a no.
	let askLink = $state<string | null>(null);
	let dragging = $state(false);
	function takeLink(text: string): boolean {
		const found = /(?:https?:\/\/|spotify:)[^\s"'<>]+/i.exec(text)?.[0];
		// Punctuation closing the sentence around the link is not part of it.
		const url = found?.replace(found.includes('(') ? /[.,;:!?]+$/ : /[.,;:!?)\]]+$/, '');
		if (!url) return false;
		const yt = parseYtLink(url);
		if (yt || isSpotifyLink(url) || parseInviteLink(url)) {
			closePanel();
			getCurrentWindow()
				.emitTo('main', 'open-link', [url])
				// A song just plays; a page or an import is something to look at.
				.then(() => (yt?.kind === 'song' ? undefined : api.closeMini()))
				.catch(() => {});
		} else {
			askLink = url;
			api.holdMiniIsland(true).catch(() => {});
			openPanel(panelTab);
		}
		return true;
	}
	function answerLink(open: boolean) {
		if (open && askLink) api.openExternal(askLink).catch(() => {});
		askLink = null;
		api.holdMiniIsland(false).catch(() => {});
		closePanel();
	}
	function onDrop(e: DragEvent) {
		e.preventDefault();
		dragging = false;
		takeLink(e.dataTransfer?.getData('text/uri-list') || e.dataTransfer?.getData('text/plain') || '');
	}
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
	// A new song brings the island down for a moment, then it folds back into the pill.
	let peeking = false;
	let peekedAt = '';
	let peekTimer: ReturnType<typeof setTimeout>;
	$effect(() => {
		const id = now?.videoId;
		if (!island || !id || id === peekedAt || islandPeek === undefined) return;
		peekedAt = id;
		// Never over a video or a game.
		if (!islandPeek || untrack(() => fullscreen)) return;
		untrack(wake);
		peeking = true;
		opened = true;
		clearTimeout(peekTimer);
		peekTimer = setTimeout(() => {
			peeking = false;
			// Where the pointer can't be asked for, nothing else would fold it.
			if (!tall && !document.documentElement.matches(':hover')) opened = false;
		}, 3500);
	});
	// The window never changes size: clicks go through it except over what is drawn. A window that
	// ignores the mouse hears no pointer events, hence asking where it is. Where the desktop will not
	// say (Wayland) it keeps the mouse and opens on hover.
	let tracked = false;
	/** Set by the polling below: the DOM's own word on where the pointer is, which is instant. */
	let pointerAt = (_e: PointerEvent) => {};
	$effect(() => {
		if (!island) return;
		const win = getCurrentWindow();
		// When the pointer came onto the shape and when it left it: 0 is "not".
		let cameAt = 0;
		let leftAt = 0;
		let ignoring = false;
		const ignore = (on: boolean) => {
			if (on === ignoring) return;
			ignoring = on;
			win.setIgnoreCursorEvents(on).catch(() => {});
		};
		/** Is this point, in the page's own pixels, on what is drawn? */
		const onShape = (x: number, y: number) => {
			// The pill is in the middle of the window's top edge (`mini.rs`).
			const [half, high] = PILL[islandSize];
			const wide = width / ISLAND_ZOOM;
			return (
				y >= 0 &&
				(opened
					? x >= 0 && x <= wide && y <= height / ISLAND_ZOOM
					: tucked
						? y <= 12 && Math.abs(x - wide / 2) <= 32
						: Math.abs(x - wide / 2) <= half && y <= high)
			);
		};
		// Off the shape but still over the window: the next click is for what is under it.
		pointerAt = (e) => {
			if (!tracked || e.buttons || tall || (opened && !peeking) || onShape(e.clientX / ISLAND_ZOOM, e.clientY / ISLAND_ZOOM)) return;
			ignore(true);
		};
		// Where the window stands changes rarely, so it is not asked on every look.
		let frame: [{ x: number; y: number }, number] | null = null;
		let checkedAt = 0;
		let timer: ReturnType<typeof setTimeout>;
		let done = false;
		const look = async () => {
			const t0 = Date.now();
			if (t0 - checkedAt >= 900) {
				checkedAt = t0;
				fullscreen = await api.islandFullscreen().catch(() => false);
				frame = await Promise.all([win.outerPosition(), win.scaleFactor()]).catch(() => null);
			}
			const p = await cursorPosition().catch(() => null);
			if (done) return;
			// Tucked away there is only a line to watch: look less often, unless the pointer is close.
			let every = tucked ? 300 : 120;
			if (p && frame) {
				tracked = true;
				const [at, k] = frame;
				const x = (p.x - at.x) / k / ISLAND_ZOOM;
				const y = (p.y - at.y) / k / ISLAND_ZOOM;
				// Close by, a click can follow at once: look often enough to be ready for it.
				if (x > -80 && x < width / ISLAND_ZOOM + 80 && y < height / ISLAND_ZOOM + 80) every = 40;
				act(onShape(x, y));
			}
			timer = setTimeout(look, every);
		};
		const act = (inside: boolean) => {
			const t = Date.now();
			if (!inside) dismissed = false;
			// The line itself only opens: waking on it would move the pill away from the pointer.
			if ((inside && !tucked) || opened || tall) wake();
			else if (Date.now() - touched > 5_000) resting = true;
			if (inside) {
				leftAt = 0;
				cameAt ||= t;
				// A pointer on its way to a tab under it passes; one that rests there opens it.
				if (!opened && !dismissed && islandOpen === 'hover' && t - cameAt >= 200) {
					opened = true;
					wake();
				}
			} else {
				cameAt = 0;
				// With the panel open it stays: a click elsewhere, Esc or its own button closes it.
				// Timed afresh each time, or a time left over folds the next opening at once.
				if (!opened || tall || peeking) leftAt = 0;
				else if (t - (leftAt ||= t) >= 450) {
					leftAt = 0;
					opened = false;
				}
			}
			// A peek nobody is pointing at must not take clicks from what is under it.
			ignore(!inside && !tall && (!opened || peeking));
		};
		look();
		return () => {
			done = true;
			clearTimeout(timer);
			pointerAt = () => {};
			ignore(false);
		};
	});

	// The wheel over the island is the volume. The number stands in for the title while it turns.
	let wheeled = $state(false);
	let wheeledTimer: ReturnType<typeof setTimeout>;
	function islandWheel(e: WheelEvent) {
		wheelVolume(e);
		wake();
		wheeled = true;
		clearTimeout(wheeledTimer);
		wheeledTimer = setTimeout(() => (wheeled = false), 1200);
	}
	// News the island brings up: a finished task, the next playlist, a message from the app. The line
	// opens back into the pill and the words stand where the title is for a few seconds.
	let notice = $state('');
	let noticeTimer: ReturnType<typeof setTimeout>;
	function announce(message: string) {
		if (!island || !message) return;
		notice = message;
		wake();
		clearTimeout(noticeTimer);
		noticeTimer = setTimeout(() => (notice = ''), 4000);
	}
	// This window draws no toasts, so its own are read out here.
	let toasted = 0;
	$effect(() => {
		const fresh = ui.toasts.filter((toast) => toast.id > toasted);
		if (!fresh.length) return;
		toasted = fresh[fresh.length - 1].id;
		untrack(() => announce(fresh.map((toast) => toast.msg).join(' · ')));
	});
	onDestroy(() => [closeTimer, peekTimer, noticeTimer, wheeledTimer].forEach(clearTimeout));
	// The next task of the line-up starting.
	const playingTask = $derived(queueTasks(playback.queue).find((task) => task.status === 'playing')?.name);
	let lastTask: string | undefined;
	$effect(() => {
		const name = playingTask;
		if (name === undefined) return;
		if (lastTask !== undefined && name && name !== lastTask) untrack(() => announce(t('island_tasks.now_playing_list', { name })));
		lastTask = name;
	});
	onMount(() => {
		let phase: string | undefined;
		let done: Set<string> | undefined;
		const finished = () => api.listDownloads().then((rows) => rows.filter((r) => r.state === 'done'));
		finished()
			.then((rows) => (done = new Set(rows.map((r) => r.videoId))))
			.catch(() => {});
		const offs = [
			getCurrentWindow().listen<string>('island-notice', (e) => announce(e.payload)),
			api.onImportProgress((s) => {
				if (s.phase === phase || s.update) return;
				phase = s.phase;
				if (s.phase === 'done') announce(t('island_tasks.import_done'));
				else if (s.phase === 'review') announce(t('island_tasks.import_review'));
				else if (s.phase === 'failed') announce(t('island_tasks.import_failed'));
			}),
			api.onDownloadsChanged(async () => {
				const rows = await finished().catch(() => null);
				if (!rows) return;
				const fresh = done && rows.find((r) => !done!.has(r.videoId));
				done = new Set(rows.map((r) => r.videoId));
				if (fresh) announce(t('island_tasks.download_done', { title: fresh.title }));
			})
		];
		// Now that it can hear: news from before this window opened.
		offs[0].then(async () => { if (island) await getCurrentWindow().emitTo('main', 'island-ready', null); }).catch(() => {});
		return () => offs.forEach((o) => o.then((stop) => stop()));
	});

	const heading = $derived(
		wheeled ? `${t('player.volume')} ${Math.round(playback.volume)}%` : notice || (now?.title ?? t('player.not_playing'))
	);

	// A failed resize leaves the window, and so the layout, as it was: nothing to roll back.
	const setCompact = (on: boolean) => api.setMiniCompact(on).catch(() => {});
	const setIsland = (on: boolean) => {
		if (askLink) return;
		menuOpen = false;
		sized = tall = false;
		api.setMiniIsland(on).catch(() => {});
	};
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
	const openApp = () => askLink || api.closeMini().catch(() => {});
	const answerBtn =
		'h-9 flex-1 cursor-pointer rounded-full text-xs font-semibold focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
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
		playback.positionAt = performance.now();
		seekDrag = null;
		api.seek(v);
	}
</script>

<!-- A click elsewhere takes the keyboard away, and the panel with it. -->
<svelte:window
	bind:innerWidth={width}
	bind:innerHeight={height}
	onblur={closePanel}
	onkeydown={onKeydown}
	onpointermove={(e) => pointerAt(e)}
/>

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

<!-- The open island's position: the player's own water line, small, with macOS's two times (run and
     left) at its ends. The pointer ripples it. -->
{#snippet islandSeek()}
	{const pct = $derived(shownDuration > 0 ? Math.min(1, Math.max(0, shownPosition / shownDuration)) : 0)}
	<span class="min-w-[4ch] text-right">{fmtClock(shownPosition)}</span>
	<div class="m3-seek wavy relative flex h-full min-w-0 flex-1 items-center" style="--pct:{pct * 100}%">
		<M3SeekWave
			{pct}
			paused={playback.paused}
			duration={shownDuration}
			dragging={seekDrag !== null}
			strokeWidth={2.5}
			thumbWidth={3}
			thumbHeight={11}
			maxAmp={3}
		/>
		<input
			type="range"
			class="range min-w-0 flex-1"
			style="--pct:{pct * 100}%"
			min="0"
			max={shownDuration || 0}
			step="any"
			value={shownPosition}
			oninput={onSeekInput}
			onchange={onSeekCommit}
			aria-label={t('a11y.seek')}
			aria-valuetext={fmtClock(shownPosition)}
		/>
	</div>
	<span class="min-w-[4ch]">-{fmtClock(shownDuration - shownPosition)}</span>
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
		{const label = $derived(playback.rating === 'like' ? t('player.remove_from_liked') : t('player.save_to_liked'))}
		<button
			class="{iconBtn} aria-pressed:text-primary"
			onclick={toggleLike}
			aria-label={label}
			title={hint(label, `${MOD}L`)}
			aria-pressed={playback.rating === 'like'}
		>
			<span class={['flex', { 'animate-heart-pop': justLiked }]} onanimationend={() => (justLiked = false)}>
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
		{const label = $derived(t('player.repeat_state', {
			state: repeat === 'off' ? t('player.repeat_off') : repeat === 'one' ? t('player.repeat_one') : t('player.repeat_all')
		}))}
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
				<button class={iconBtn} onclick={() => setIsland(true)} title={t('player.mini_island')} aria-label={t('player.mini_island')}>
					<HugeiconsIcon icon={RectangularIcon} class="h-4 w-4" />
				</button>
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
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
	data-tauri-drag-region={island ? undefined : 'deep'}
	onpointerenter={island ? () => !tracked && islandOpen === 'hover' && (opened = true) : undefined}
	onwheel={island ? islandWheel : undefined}
	ondragover={island ? (e) => (e.preventDefault(), (dragging = opened = true)) : undefined}
	ondragleave={island ? (e) => e.currentTarget.contains(e.relatedTarget as Node | null) || (dragging = false) : undefined}
	ondrop={island ? onDrop : undefined}
	data-pill={pill ? '' : undefined}
	data-leaving={leaving ? '' : undefined}
	data-size={island ? islandSize : undefined}
	data-tall={tall ? '' : undefined}
	data-tuck={tucked ? '' : undefined}
	style={island ? `zoom:${ISLAND_ZOOM};width:${width / ISLAND_ZOOM}px;height:${height / ISLAND_ZOOM}px` : undefined}
	class="group/island relative flex h-screen w-screen select-none flex-col overflow-hidden bg-card text-foreground {island
		? 'island'
		: 'card-in rounded-[26px] border border-border'}"
>
	{#if island}
		{#if tucked}
			<button class="island-tuck" onclick={() => ((opened = true), wake())} aria-label={t('player.mini_island')}>
				{#each beat as level, i (i)}<i style="--i:{i};scale:1 {level}"></i>{/each}
			</button>
		{/if}
		<!-- One cover and one title, which travel between the pill and the open island; the rest slides
		     in from outside the pill. Nothing is drawn twice and faded over itself. -->
		<button class="island-pill island-move absolute inset-x-[90px] top-0 h-[34px] cursor-pointer" inert={!pill} onclick={() => (opened = true)} aria-label={t('player.mini_island')}></button>
		{#if islandSize === 'line'}
			<!-- Closed as a line: nothing but how far the song is. -->
			<span class="island-line pointer-events-none absolute top-0 left-[145px] h-1.5 w-[110px]" style="--played:{now?.live ? 0 : progress * 100}%" aria-hidden="true"></span>
		{/if}
		<!-- Closed, the position is a ring round the cover, as on a Dynamic Island. -->
		<div class="island-cover island-move absolute top-2 left-2.5 flex" style="--played:{now?.live ? 0 : progress}turn" inert={pill}>
			{#key now?.videoId}
				<div class="island-pop flex">{@render coverButton('size-10', 'rounded-2xl')}</div>
			{/key}
		</div>
		<div
			class="island-title island-move absolute top-3 left-[60px] {likeable ? 'w-[182px]' : 'w-[214px]'}"
			inert={pill}
			title={[now?.title, now?.artists].filter(Boolean).join(' · ')}
		>
			{#key now?.videoId}
				<div class="island-change">
					<Marquee text={heading} class="font-heading text-[0.8125rem] leading-4 font-semibold" />
					<div class="island-artist island-move"><Marquee text={now?.artists ?? ''} class="text-[0.6875rem] leading-4 text-muted-foreground" /></div>
				</div>
			{/key}
		</div>
		<div class="island-transport island-move absolute top-2.5 right-3 flex h-9 items-center" inert={pill}>
			{@render like()}
			{@render transport('size-8')}
		</div>
		<!-- Three bars that move while it plays and rest while it is paused. -->
		<span class="island-bars island-move bars pointer-events-none absolute top-[11px] left-[282px] flex h-3 items-end gap-0.5" data-paused={playback.paused ? '' : undefined} aria-hidden="true">
			<i></i><i></i><i></i>
		</span>
		{#if !now?.live}
			<div class="island-seek island-move absolute inset-x-3.5 top-[52px] flex h-3.5 items-center gap-2 text-[0.625rem] font-medium tabular-nums text-muted-foreground" inert={pill}>
				{@render islandSeek()}
			</div>
		{/if}
		<!-- The sung line in its own darker tray, as wide as the island. -->
		<div class="island-tray island-move absolute inset-x-1.5 top-[68px] h-[1.625rem] overflow-hidden rounded-full px-4 group-hover/island:pl-14 group-hover/island:pr-8 {now ? "bg-foreground/8 shadow-[inset_0_1px_0_rgb(255_255_255/0.07)]" : ""}" inert={pill}>
			<CoverLyric island />
			<!-- What opens below, and the way back to the card: only under the pointer. -->
			<div class="absolute inset-y-0 left-0.5 flex items-center gap-0.5">
				<button
					class="{iconBase} size-6 bg-card opacity-0 group-hover/island:shown focus-visible:shown"
					onclick={() => openPanel('search')}
					title={hint(t('common.search'), `${MOD}+K`)}
					aria-label={t('common.search')}
				>
					<HugeiconsIcon icon={Search01Icon} class="h-3.5 w-3.5" />
				</button>
				<button
					class="{iconBase} size-6 bg-card opacity-0 group-hover/island:shown focus-visible:shown"
					onclick={() => openPanel('library')}
					title={t('nav.library')}
					aria-label={t('nav.library')}
				>
					<HugeiconsIcon icon={Playlist01Icon} class="h-3.5 w-3.5" />
				</button>
			</div>
			<!-- Placed by a box of its own: `iconBase` says `relative`, which wins over `absolute`. -->
			<div class="absolute inset-y-0 right-0.5 flex items-center">
				<button
					class="{iconBase} size-6 bg-card opacity-0 group-hover/island:shown focus-visible:shown"
					onclick={() => setIsland(false)}
					title={t('player.mini_expand')}
					aria-label={t('player.mini_expand')}
				>
					<HugeiconsIcon icon={ArrowExpand01Icon} class="h-3.5 w-3.5" />
				</button>
			</div>
		</div>
		{#if sized}
			<div class="island-drop island-move absolute inset-x-0 top-[100px] bottom-0 flex flex-col">
				{#if askLink}
					<div class="island-ask flex flex-col items-center gap-2 px-7 pt-8 text-center" role="alertdialog" aria-labelledby="island-ask-title">
						<span class="flex size-11 items-center justify-center rounded-full bg-primary/15 text-primary">
							<HugeiconsIcon icon={Link01Icon} class="size-5" />
						</span>
						<p id="island-ask-title" class="text-sm font-semibold">{t('player.link_other')}</p>
						<p class="line-clamp-3 w-full select-text rounded-xl bg-foreground/8 px-3 py-2 text-xs break-all text-muted-foreground">{askLink}</p>
						<p class="text-xs text-muted-foreground">{t('player.link_ask')}</p>
						<div class="flex w-full gap-2 pt-1">
							<!-- "No" takes the keyboard: Enter must not open a link nobody has read. -->
							<button {@attach (node) => node.focus()} class="{answerBtn} bg-foreground/10 hover:bg-foreground/15" onclick={() => answerLink(false)}>
								{t('player.link_no')}
							</button>
							<button class="{answerBtn} bg-primary text-primary-foreground hover:bg-primary/85" onclick={() => answerLink(true)}>
								{t('player.link_yes')}
							</button>
						</div>
					</div>
				{:else}
					<IslandPanel bind:tab={panelTab} onclose={closePanel} onlink={takeLink} />
				{/if}
			</div>
		{/if}
		{#if dragging}
			<div class="island-catch pointer-events-none absolute inset-x-1.5 top-1.5 flex h-[88px] items-center justify-center gap-2 rounded-[22px] border-2 border-dashed border-primary bg-card/95 text-xs font-semibold">
				<HugeiconsIcon icon={Link01Icon} class="size-4 text-primary" />
				{t('player.link_drop')}
			</div>
		{/if}
	{:else if compact}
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
						{@attach fromAction(slideMark)}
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
	/* The island: one window, one layout. Only the shape showing and the two faces' opacity move, so
	   no text is ever stretched or laid out again. It drops in from the top edge and leaves by it. */
	/* Stuck to the top of the screen: square above, round below. Closed it shows the top 100px of
	   whatever the window is; `data-tall` draws it down. */
	.island {
		clip-path: inset(0 0 calc(100% - 100px) 0 round 0 0 28px 28px);
		translate: 0 0;
		transform-origin: 50% 0;
		transition:
			clip-path 0.42s cubic-bezier(0.32, 0.72, 0, 1),
			scale 0.42s cubic-bezier(0.32, 0.72, 0, 1),
			translate 0.34s cubic-bezier(0.22, 1, 0.36, 1);
	}
	/* One light, from the cover's corner, in the song's own accent: the face is not a flat slab. */
	.island {
		background-image:
			radial-gradient(75% 130px at 4% 0%, color-mix(in oklab, var(--primary) 15%, transparent), transparent 100%),
			linear-gradient(color-mix(in oklab, var(--foreground) 6%, transparent), transparent 100px);
	}
	.island-cover {
		filter: drop-shadow(0 0 5px color-mix(in oklab, var(--primary) 32%, transparent));
	}
	.island :global(button:not(.island-pill)) {
		transition-property: color, background-color, opacity, scale, border-radius;
		transition-duration: var(--dur-base);
	}
	.island :global(button:active:not(.island-pill)) {
		scale: 0.9;
	}
	.island[data-tall] {
		clip-path: inset(0 0 0% 0 round 0 0 28px 28px);
	}
	.island[data-pill] {
		clip-path: inset(0 90px calc(100% - 34px) 90px round 0 0 17px 17px);
	}
	/* The smaller closed shapes: the same pill drawn three quarters the size, or only a line. */
	.island[data-pill][data-size='small'] {
		scale: 0.74;
	}
	.island[data-pill][data-size='line'] {
		clip-path: inset(0 calc(50% - 55px) calc(100% - 6px) calc(50% - 55px) round 0 0 4px 4px);
	}
	.island[data-pill][data-size='line'] :is(.island-cover, .island-title, .island-bars) {
		opacity: 0;
	}
	.island-line {
		background: linear-gradient(90deg, var(--primary) var(--played), color-mix(in oklab, var(--foreground) 35%, transparent) 0);
		opacity: 0;
		transition: opacity 0.1s ease;
	}
	.island[data-pill] .island-line {
		opacity: 1;
		transition: opacity 0.2s ease 0.25s;
	}
	.island[data-leaving] {
		translate: 0 -110%;
		transition-timing-function: cubic-bezier(0.5, 0, 0.9, 0.4);
		transition-duration: 0.24s;
	}
	@starting-style {
		.island {
			translate: 0 -110%;
		}
	}
	/* Open is where each piece is laid out; the pill and the shut panel are moves away from it. */
	.island-move {
		transform-origin: 0 0;
		transition:
			translate 0.42s cubic-bezier(0.32, 0.72, 0, 1),
			scale 0.42s cubic-bezier(0.32, 0.72, 0, 1),
			width 0.42s cubic-bezier(0.32, 0.72, 0, 1),
			opacity 0.2s ease,
			filter 0.3s ease;
	}
	.island:not([data-pill]) .island-pill {
		translate: 0 -34px;
	}
	.island:not([data-pill]) .island-bars {
		translate: 130px 0;
	}
	.island[data-pill] .island-cover {
		translate: 84px -3px;
		scale: 0.6;
	}
	.island-cover::after {
		content: '';
		position: absolute;
		inset: -5px;
		border-radius: 50%;
		background: conic-gradient(var(--primary) var(--played), color-mix(in oklab, var(--foreground) 18%, transparent) 0);
		mask: radial-gradient(farthest-side, transparent calc(100% - 3.5px), #000 calc(100% - 3px));
		pointer-events: none;
		opacity: 0;
		transition: opacity 0.1s ease;
	}
	.island[data-pill] .island-cover::after {
		opacity: 1;
		transition: opacity 0.2s ease 0.25s;
	}
	.island-cover :global(button),
	.island-cover :global(button > div) {
		transition: border-radius 0.42s ease;
	}
	.island[data-pill] .island-cover :global(button),
	.island[data-pill] .island-cover :global(button > div) {
		border-radius: 50%;
	}
	.island[data-pill] .island-title {
		width: 144px;
		translate: 68px -3px;
	}
	.island[data-pill] .island-artist {
		opacity: 0;
		translate: 0 -10px;
	}
	.island :is(.island-transport, .island-seek, .island-tray, .island-drop) {
		transition:
			opacity 0.22s ease 0.2s,
			filter 0.3s ease 0.2s;
	}
	/* Leaving, they are gone before the shape closes over them. */
	.island[data-pill] :is(.island-transport, .island-seek, .island-tray),
	.island:not([data-tall]) .island-drop {
		opacity: 0;
		/* Soft on the way in and out, sharp once they have arrived. */
		filter: blur(6px);
		transition:
			opacity 0.1s ease,
			filter 0.1s ease;
	}
	@starting-style {
		.island .island-drop {
			opacity: 0;
		}
	}
	/* Resting: the pill shrinks into the line, and once there nothing else is rendered at all. */
	.island[data-pill][data-tuck] {
		scale: none;
		background-color: transparent;
		background-image: none;
		transition:
			clip-path 0.38s cubic-bezier(0.32, 0.72, 0, 1),
			scale 0.38s cubic-bezier(0.32, 0.72, 0, 1),
			background-color 0.18s ease 0.2s;
		/* A shape, not `none`: opening, the island grows out of the line. */
		clip-path: inset(0 calc(50% - 34px) calc(100% - 16px) calc(50% - 34px) round 0 0 8px 8px);
	}
	.island[data-tuck] > :not(.island-tuck) {
		pointer-events: none;
		animation: island-gone 0.24s ease forwards;
	}
	@keyframes island-gone {
		to {
			opacity: 0;
			visibility: hidden;
			display: none;
		}
	}
	/* The pill's own pieces travel into the line instead of fading where they stand: the cover to its
	   left end, the bars to its right, the title pressed flat between them. Same curve and time as the
	   shape, so nothing is cut off on the way. */
	/* Name and timing in one declaration: the CSS minifier turns a nameless `animation` into `none`. */
	.island[data-pill][data-tuck] > .island-cover {
		animation: gather-cover 0.38s cubic-bezier(0.32, 0.72, 0, 1) forwards;
	}
	.island[data-pill][data-tuck] > .island-title {
		animation: gather-title 0.38s cubic-bezier(0.32, 0.72, 0, 1) forwards;
	}
	.island[data-pill][data-tuck] > .island-bars {
		animation: gather-bars 0.38s cubic-bezier(0.32, 0.72, 0, 1) forwards;
	}
	@keyframes gather-cover {
		60% {
			opacity: 1;
		}
		to {
			translate: 168px -6px;
			scale: 0.09;
			rotate: 90deg;
			opacity: 0;
			visibility: hidden;
			display: none;
		}
	}
	@keyframes gather-title {
		40% {
			opacity: 0.8;
		}
		to {
			translate: 126px -10px;
			scale: 0.22 0.12;
			filter: blur(3px);
			opacity: 0;
			visibility: hidden;
			display: none;
		}
	}
	@keyframes gather-bars {
		60% {
			opacity: 1;
		}
		to {
			translate: -70px -9px;
			scale: 1 0.3;
			opacity: 0;
			visibility: hidden;
			display: none;
		}
	}
	/* And grow back out of it on waking. Removing `data-tuck` swaps the animation, which restarts it. */
	.island:not([data-tuck]) > .island-cover {
		animation: island-wake-cover 0.4s cubic-bezier(0.34, 1.3, 0.64, 1) backwards;
	}
	.island:not([data-tuck]) > .island-title {
		animation: island-wake 0.4s cubic-bezier(0.32, 0.72, 0, 1) 0.04s backwards;
	}
	.island:not([data-tuck]) > .island-bars {
		animation: island-wake 0.4s cubic-bezier(0.32, 0.72, 0, 1) 0.08s backwards;
	}
	/* The cover already carries a drop shadow, which a blur can't be mixed into. */
	@keyframes island-wake-cover {
		from {
			opacity: 0;
			scale: 0.2;
			rotate: -90deg;
		}
	}
	@keyframes island-wake {
		from {
			opacity: 0;
			scale: 0.5;
			filter: blur(8px);
		}
	}
	:global(html[data-motion='off']) .island[data-pill][data-tuck] {
		transition: none;
	}
	:global(html[data-motion='off']) .island[data-tuck] > :not(.island-tuck) {
		animation: none;
		display: none;
	}
	/* Leaving from there, it fades: the line is too thin to slide. */
	.island[data-leaving][data-tuck] {
		opacity: 0;
		transition: opacity 0.2s ease;
	}
	.island-tuck {
		position: absolute;
		top: 2px;
		left: calc(50% - 22px);
		width: 44px;
		height: 4px;
		border-radius: 2px;
		cursor: pointer;
		animation: island-tuck 0.34s cubic-bezier(0.34, 1.4, 0.64, 1) 0.2s backwards;
		background: linear-gradient(90deg, #ff4d6d, #ffb03a, #e9f25a, #3ee6a0, #38b6ff, #a46bff);
	}
	/* Eleven slices of the same colours hanging from the line. Only their scale moves. */
	.island-tuck i {
		position: absolute;
		top: 0;
		left: calc(var(--i) * 4px);
		width: 3px;
		height: 14px;
		border-radius: 0 0 1.5px 1.5px;
		transform-origin: top;
		transition: scale 90ms linear;
		background: linear-gradient(90deg, #ff4d6d, #ffb03a, #e9f25a, #3ee6a0, #38b6ff, #a46bff) calc(var(--i) * -4px) 0 / 44px 100%;
		pointer-events: none;
	}
	/* The glow is the same colours blurred once: it never moves, so it costs one paint. */
	.island-tuck::after {
		content: '';
		position: absolute;
		inset: -1px;
		background: inherit;
		filter: blur(4px);
		opacity: 0.45;
		pointer-events: none;
	}
	@keyframes island-tuck {
		from {
			opacity: 0;
			scale: 0.25 1;
		}
	}
	:global(html[data-motion='off']) .island-tuck {
		animation: none;
	}
	.island-change {
		animation: island-rise 0.5s cubic-bezier(0.32, 0.72, 0, 1) backwards;
	}
	.island-pop {
		animation: island-pop 0.55s cubic-bezier(0.34, 1.4, 0.64, 1) backwards;
	}
	@keyframes island-rise {
		from {
			opacity: 0;
			translate: 0 10px;
			filter: blur(6px);
		}
	}
	@keyframes island-pop {
		from {
			opacity: 0;
			scale: 0.6;
			rotate: -12deg;
			filter: blur(6px);
		}
	}
	.island-ask {
		animation: island-rise 0.45s cubic-bezier(0.34, 1.4, 0.64, 1) backwards;
	}
	.island-catch {
		animation: island-catch 0.35s cubic-bezier(0.34, 1.4, 0.64, 1) backwards;
	}
	@keyframes island-catch {
		from {
			opacity: 0;
			scale: 0.9;
		}
	}
	:global(html[data-motion='off']) .island :is(.island-move, .island-change, .island-pop, .island-ask, .island-catch) {
		transition: none;
		animation: none;
	}
	.bars i {
		width: 2px;
		height: 100%;
		border-radius: 1px;
		background: var(--primary);
		transform-origin: bottom;
		animation: bar 0.9s ease-in-out infinite alternate;
	}
	.bars i:nth-child(2) {
		animation-delay: -0.6s;
	}
	.bars i:nth-child(3) {
		animation-delay: -0.3s;
	}
	.bars[data-paused] i {
		animation: none;
		transform: scaleY(0.3);
	}
	@keyframes bar {
		from {
			transform: scaleY(0.3);
		}
	}
	:global(html[data-motion='off']) .bars i {
		animation: none;
	}
	@keyframes card-in {
		from {
			opacity: 0;
			translate: 0 12px;
		}
	}
</style>
