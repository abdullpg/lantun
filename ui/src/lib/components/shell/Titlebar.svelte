<script lang="ts">
	import { fromAction } from 'svelte/attachments';
	import { slideMark } from '$lib/motion/slidemark';
	// The top capsule: the window's title bar and the app's navigation in one. The window runs
	// undecorated by default (tauri.conf `decorations: false`); with a system frame (`win.chrome`,
	// issue #65) it stays as the toolbar and only drops its own window buttons. Every empty part of
	// it is a drag region (Tauri does not pass the attribute down to children, so the groups carry
	// it too); double-click maximizes.
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import AccountMenu from './AccountMenu.svelte';
	import { imp } from '$lib/library/import.svelte';
	import { afterNavigate } from '$app/navigation';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { PuzzleIcon,
		ArrowLeft01Icon,
		ArrowRight01Icon,
		Refresh03Icon,
		MinusSignIcon,
		SquareIcon,
		CopyIcon,
		Cancel01Icon,
		PictureInPicture01Icon,
		Presentation01Icon,
		HotspotOfflineIcon,
		UserGroup02Icon,
		Link04Icon,
		Settings02Icon,
		Settings01Icon,
		MoreHorizontalIcon,
		Home01Icon,
		Search01Icon,
		LibraryIcon,
		Chart02Icon,
		AudioWave01Icon,
		SpotifyIcon
	} from '@hugeicons/core-free-icons';
	import LimusicLoader from './LimusicLoader.svelte';
	import LastFmIcon from '../social/LastFmIcon.svelte';
	import DiscordIcon from '../social/DiscordIcon.svelte';
	import { appIcon } from '$lib/theme/appicon.svelte';
	import * as api from '$lib/api';
	import { leaveWindow } from '$lib/motion/winfx';
	import { net, np, openMiniPlayer, playback, prefs, refreshView, toast, ui, viewUp } from '$lib/player/player.svelte';
	import { win } from '$lib/system/win.svelte';
	import { zoom } from '$lib/motion/zoom.svelte';
	import { lt } from '$lib/integrations/lt.svelte';
	import { anchorMenu, fitMenu, onEscape, NO_ANCHOR } from '$lib/system/menu';
	import { t } from '$lib/i18n.svelte';
	import { IS_MAC, MOD } from '$lib/system/shortcuts';
	import { connectLastfm, disconnectLastfm, lastfm, watchLastfm } from '$lib/integrations/lastfm.svelte';
	import { watchListenBrainz } from '$lib/integrations/listenbrainz.svelte';

	const nav = $derived([
		{ href: '/', label: t('nav.home'), icon: Home01Icon },
		{ href: '/library', label: t('nav.library'), icon: LibraryIcon },
		{ href: '/stats', label: t('nav.stats'), icon: Chart02Icon },
		{ href: '/audio', label: t('audio.nav'), icon: AudioWave01Icon }
	]);
	const isActive = (href: string) =>
		href === '/' ? page.url.pathname === '/' : page.url.pathname.startsWith(href);

	// Elsewhere the search field opens the palette; on the search page it goes to that page's own.
	async function openSearch() {
		ui.settingsOpen = ui.ltOpen = false;
		if (!isActive('/search')) return void (ui.paletteOpen = !ui.paletteOpen);
		ui.paletteOpen = false;
		// Run navigation hooks to dismiss the player before focusing the search field.
		await goto(page.url.href, { reset: false, replace: true });
		const input = document.querySelector<HTMLInputElement>('#search-form input');
		input?.focus();
		input?.select();
	}

	// A Spotify import working in the background (#375).
	const importing = $derived.by(() => {
		const s = imp.snapshot;
		if (!s) return null;
		if (s.update) return t('import.pill_updating');
		switch (s.phase) {
			case 'matching':
				return t('import.pill_matching', {
					percent: s.total ? Math.round((s.done / s.total) * 100) : 0
				});
			case 'review':
				return t('import.pill_review');
			case 'creating':
				return t('import.pill_creating');
			case 'done':
				return t('import.pill_done');
			default:
				return t('import.pill_failed');
		}
	});
	// An update has no dialog to go back to, so its pill goes to the playlist instead.
	function openImporting() {
		const id = imp.snapshot?.update;
		if (id) goto(`/playlist/${encodeURIComponent(id)}`);
		else imp.open = true;
	}

	const ICON =
		'flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-[10px] text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground disabled:pointer-events-none disabled:opacity-25 aria-expanded:text-foreground';

	const ROW =
		'flex w-full cursor-pointer items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left text-sm hover:bg-accent/10 disabled:pointer-events-none disabled:opacity-40';

	// `w` is this window; `win` (imported) is the shared frame state.
	const w = getCurrentWindow();

	// Back/forward. `depth` is how many history entries deep the session is, `deepest` how far it
	// has ever been, so both buttons grey out instead of doing nothing. popstate carries a signed
	// delta (the mouse's side buttons come through here); anything else is a push, which wipes the
	// entries ahead of us.
	let depth = $state(0);
	let deepest = $state(0);
	afterNavigate((nav) => {
		if (nav.type === 'enter') depth = deepest = 0;
		else if (nav.type === 'popstate' && nav.delta !== undefined) depth = Math.max(0, depth + nav.delta);
		else deepest = depth += 1;
	});

	// Last.fm connection state lives in `lastfm.svelte.ts`: the Scrobbling settings tab connects
	// and disconnects too.
	const connected = $derived(lastfm.connected);
	const username = $derived(lastfm.username);
	const connecting = $derived(lastfm.connecting);
	let menuOpen = $state(false);
	let anchor = $state(NO_ANCHOR);

	// Discord Rich Presence — a plain on/off toggle of the `discord_rpc` setting (the backend
	// connects/clears the presence the moment it flips). Optimistic; reverted on failure. The flag
	// lives in `prefs` because the Discord settings tab toggles the same thing: a local copy here
	// went stale the moment the other one was used.
	const discordOn = $derived(prefs.discordRpc);

	async function toggleDiscord() {
		const next = !discordOn;
		prefs.discordRpc = next;
		try {
			await api.setSetting('discord_rpc', next ? 'true' : 'false');
			toast.success(next ? t('integrations.discord_on') : t('integrations.discord_off'));
		} catch (e) {
			prefs.discordRpc = !next;
			toast.error(String(e));
		}
	}

	onMount(watchLastfm);
	onMount(watchListenBrainz);

	let menuButton = $state<HTMLButtonElement | null>(null);
	function openMenu(e: MouseEvent) {
		anchor = anchorMenu(e, { align: 'right' });
		menuOpen = !menuOpen;
	}

	/** Closes the menu and hands focus back to ⋯, so it doesn't fall to <body> with the menu. */
	function closeMenu() {
		menuOpen = false;
		menuButton?.focus();
	}

	/** Every menu row closes the menu first, then does its thing. */
	function run(action: () => unknown) {
		closeMenu();
		action();
	}

	const ITEMS = '[role^=menuitem]:not(:disabled)';
	// The first row takes focus on opening, a frame on so `fitMenu` has placed the menu.
	const focusFirst = (menu: HTMLElement) => {
		const frame = requestAnimationFrame(() => menu.querySelector<HTMLElement>(ITEMS)?.focus());
		return () => cancelAnimationFrame(frame);
	};

	/** `role="menu"` promises arrows: ↑ / ↓ wrap, Home / End jump, Tab leaves and closes. */
	function onMenuKey(e: KeyboardEvent) {
		if (e.key === 'Tab') return closeMenu(); // then Tab moves on from ⋯
		const rows = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>(ITEMS)];
		const at = rows.indexOf(document.activeElement as HTMLElement);
		const to = { ArrowDown: at + 1, ArrowUp: Math.max(at, 0) - 1, Home: 0, End: -1 }[e.key];
		if (to === undefined) return;
		e.preventDefault();
		rows.at(to % rows.length)?.focus();
	}

	function onScrobbler() {
		// A second click cancels the pending browser authorization. The `lastfm-state` event it
		// triggers clears the spinner (and, arriving while `connecting`, stays toast-silent).
		if (connecting) api.lastfmDisconnect().catch(() => {});
		else connectLastfm();
	}

	function disconnect() {
		menuOpen = false;
		disconnectLastfm();
	}

	// #327: this menu is where people look for scrobbling settings.
	function openScrobbleSettings() {
		menuOpen = false;
		ui.settingsFocus = 'scrobbling';
		ui.settingsOpen = true;
	}

	const scrobblerTitle = $derived(
		connecting
			? t('integrations.lastfm_connecting')
			: connected
				? t('integrations.lastfm_scrobbling_as', { user: username ?? '' })
				: t('integrations.lastfm_scrobble_to')
	);

	/** The macOS traffic lights are native, so they keep their size when the webview zooms and the
	 *  bar does not: the clearance has to stay the same on screen, not in CSS pixels. 70px clears
	 *  them at 100%, so divide by the zoom to keep that clearance at every level (#778). */
	const overlayInset = $derived(win.chrome === 'overlay' ? 70 / zoom.level : 0);
</script>

<!-- `relative` makes this a stacking context, so the account/window dropdowns inside it are capped
     at this z: it must outrank the panels below (LyricsPanel/QueuePanel, z-30). Theater mode is
     the exception: it sits at z-40 so dialogs (z-50) can open over it, so the bar has to duck
     under it instead of the other way round. Modal backdrops sit at z-[49], under this bar, so the
     window can still be dragged and closed with a dialog open (#427). pointer-events-auto because
     an open dialog sets `pointer-events: none` on <body>; `data-window-control` marks the buttons
     that don't dismiss it (`onWindowChrome`). -->
<header
	data-tauri-drag-region
	class="pointer-events-auto relative {viewUp.theater ? 'z-0' : 'z-50'} h-(--capsule-h) shrink-0 select-none px-2 pt-2 [@media(max-height:699px)]:px-2 [@media(max-height:699px)]:pt-2"
>
	<!-- macOS overlay style floats the traffic lights over the top-left of the webview, so the row
	     starts clear of them. That 70px is an on-screen measurement: the lights are native and do not
	     zoom with the webview, so it is divided by the zoom level (#778). -->
	<div
		data-tauri-drag-region
		data-titlebar-row
		data-behind-palette={ui.paletteOpen || undefined}
		data-quiet={(ui.pinnedTitle && !np.open) || undefined}
		class="glass flex h-full items-center gap-1 rounded-2xl pr-3"
		style="padding-left:calc(0.5rem + {overlayInset}px)"
	>
		<!-- pointer-events-none: the logo is decoration; clicks on it should drag the window. -->
		<img data-app-mark src={appIcon.src} alt="" class="pointer-events-none mx-1 hidden size-5 shrink-0 min-[720px]:block" />
		<button class={ICON} onclick={() => history.back()} disabled={depth === 0} title={t('common.back')} aria-label={t('common.back')}>
			<HugeiconsIcon icon={ArrowLeft01Icon} strokeWidth={2.2} class="ico-back size-4" />
		</button>
		<button class={ICON} onclick={() => history.forward()} disabled={depth === deepest} title={t('common.forward')} aria-label={t('common.forward')}>
			<HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2.2} class="ico-fwd size-4" />
		</button>

		<nav {@attach fromAction(slideMark)} data-tauri-drag-region class="ml-1 flex shrink-0 items-center gap-0.5 [--mark-bg:color-mix(in_oklab,var(--foreground)_12%,transparent)] [--mark-shadow:inset_0_1px_0_rgb(255_255_255/0.18)]">
			{#each nav as n (n.href)}
				<a
					href={n.href}
					draggable="false"
					onclick={(e) => {
						// Already here: navigating again replayed the page's entrance, which read as a
						// reload. Back to the top instead.
						if (page.url.pathname !== n.href) return;
						e.preventDefault();
						document.querySelector('[data-app-main]')?.scrollTo({ top: 0, behavior: 'smooth' });
					}}
					title={n.label}
					aria-label={n.label}
					aria-current={isActive(n.href) ? 'page' : undefined}
					class="flex h-9 min-w-9 items-center justify-center gap-2 rounded-xl px-2 text-sm font-medium transition-colors min-[960px]:px-3.5 {isActive(n.href)
						? 'text-foreground'
						: 'text-muted-foreground hover:text-foreground'}"
				>
					<HugeiconsIcon icon={n.icon} class="size-4 shrink-0 min-[960px]:hidden" />
					<span class="hidden min-[960px]:inline">{n.label}</span>
				</a>
			{/each}
		</nav>

		<div data-tauri-drag-region class="flex min-w-0 flex-1 justify-center px-1">
			<!-- The search page has its own field; Ctrl+K still lands in it (`openSearch`). -->
			{#if !isActive('/search')}
				<button
					data-dialog-toggle
					onclick={openSearch}
					title={t('nav.search')}
					aria-label={t('nav.search')}
					class="flex h-10 w-full max-w-md min-w-9 cursor-pointer items-center gap-2.5 overflow-hidden rounded-xl border border-foreground/10 bg-foreground/[0.06] px-3.5 text-sm text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground"
				>
					<HugeiconsIcon icon={Search01Icon} class="ico-search size-4 shrink-0" />
					<span class="hidden min-w-0 flex-1 truncate text-left min-[720px]:block">{t('common.search_placeholder')}</span>
					<kbd class="hidden shrink-0 rounded border border-foreground/10 px-1 text-xs min-[860px]:inline">{IS_MAC ? `${MOD}K` : 'Ctrl K'}</kbd>
				</button>
			{/if}
		</div>

		<!-- No network: the pages are their saved copies (snapshot.rs). A note, not an error; it goes
		     away by itself, and the page refetches, once YouTube answers again. -->
		{#if !net.online}
			<span class="inline-flex h-6 shrink-0 items-center rounded-full bg-muted px-2 text-xs font-semibold text-muted-foreground" title={t('errors.offline_copy_hint')}>
				{t('errors.offline_copy')}
			</span>
		{/if}
		{#if importing}
			<button onclick={openImporting} title={importing} aria-label={importing} class="flex h-8 shrink-0 cursor-pointer items-center gap-2 rounded-full bg-primary/10 px-2.5 text-xs font-medium text-primary">
				<HugeiconsIcon icon={SpotifyIcon} class="size-4 shrink-0" />
				<span class="hidden max-w-40 truncate min-[1280px]:inline">{importing}</span>
			</button>
		{/if}
		<button class="{ICON} {lt.role !== 'none' ? 'text-primary' : ''}" data-dialog-toggle onclick={() => ((ui.paletteOpen = ui.settingsOpen = false), (ui.ltOpen = !ui.ltOpen))} title={t('nav.listen_together')} aria-label={t('nav.listen_together')}>
			<HugeiconsIcon icon={UserGroup02Icon} class="size-4" />
		</button>
		<button bind:this={menuButton} class={ICON} onclick={openMenu} title={t('a11y.app_menu')} aria-label={t('a11y.app_menu')} aria-haspopup="menu" aria-expanded={menuOpen}>
			{#if connecting}
				<LimusicLoader class="size-4" />
			{:else}
				<HugeiconsIcon icon={MoreHorizontalIcon} class="ico-more size-4" />
			{/if}
		</button>
		<button class={ICON} data-dialog-toggle onclick={() => ((ui.paletteOpen = ui.ltOpen = false), (ui.settingsOpen = !ui.settingsOpen))} title={t('nav.settings')} aria-label={t('nav.settings')}>
			<HugeiconsIcon icon={Settings01Icon} class="ico-gear size-4" />
		</button>
		<AccountMenu />

		{#if win.chrome === 'off'}
			<div class="mx-1 h-4 w-px shrink-0 bg-border"></div>
			<!-- Minimize and maximize follow the desktop's button layout (#481). -->
			{#if win.minimize}
				<button class={ICON} data-window-control onclick={() => leaveWindow(() => w.minimize())} aria-label={t('common.minimize')}>
					<HugeiconsIcon icon={MinusSignIcon} class="ico-drop size-4" />
				</button>
			{/if}
			{#if win.maximize}
				<button class={ICON} data-window-control onclick={() => w.toggleMaximize()} aria-label={win.maximized ? t('common.restore') : t('common.maximize')}>
					<!-- Maximized: CopyIcon turned half a turn. altIcon/showAlt, since `icon` is frozen at
					     mount (#428). -->
					<HugeiconsIcon icon={SquareIcon} altIcon={CopyIcon} showAlt={win.maximized} class="ico-grow size-3.5 {win.maximized ? 'rotate-180' : ''}" />
				</button>
			{/if}
			<button class="{ICON} hover:bg-destructive/15 hover:text-destructive" data-window-control onclick={() => leaveWindow(() => w.close(), 'away')} aria-label={t('common.close')}>
				<HugeiconsIcon icon={Cancel01Icon} class="ico-turn size-4" />
			</button>
		{/if}
	</div>
</header>

{#if menuOpen}
	<button
		class="fixed inset-0 z-[51] cursor-default"
		onclick={() => (menuOpen = false)}
		oncontextmenu={(e) => {
			e.preventDefault();
			menuOpen = false;
		}}
		aria-label={t('common.close')}
	></button>
	<div
		role="menu"
		tabindex="-1"
		onkeydown={onMenuKey}
		{@attach focusFirst}
		{@attach onEscape(closeMenu)}
		class="fixed z-[52] w-64 animate-in rounded-xl border bg-popover p-1 text-popover-foreground shadow-xl duration-150 fade-in-0 zoom-in-95"
		style={anchor.style}
		{@attach fitMenu(anchor)}
	>
		<button role="menuitem" class={ROW} onclick={() => run(() => (ui.pluginsOpen = true))}>
			<HugeiconsIcon icon={PuzzleIcon} class="size-4 shrink-0" />
			<span class="min-w-0 flex-1 truncate">{t('settings.tabs.plugins')}</span>
		</button>
		<button role="menuitem" class={ROW} onclick={() => run(() => (ui.linkOpen = true))}>
			<HugeiconsIcon icon={Link04Icon} class="size-4 shrink-0" />
			<span class="min-w-0 flex-1 truncate">{t('dialogs.link.title')}</span>
		</button>
		<button role="menuitem" class={ROW} disabled={!playback.now} onclick={() => run(() => (ui.theaterOpen = true))}>
			<HugeiconsIcon icon={Presentation01Icon} class="size-4 shrink-0" />
			<span class="min-w-0 flex-1 truncate">{t('player.theater_mode')}</span>
		</button>
		<button role="menuitem" class={ROW} onclick={() => run(() => leaveWindow(openMiniPlayer, 'corner'))}>
			<HugeiconsIcon icon={PictureInPicture01Icon} class="ico-pip size-4 shrink-0" />
			<span class="min-w-0 flex-1 truncate">{t('a11y.toggle_mini')}</span>
		</button>
		<button role="menuitem" class={ROW} onclick={() => run(refreshView)}>
			<HugeiconsIcon icon={Refresh03Icon} class="size-4 shrink-0" />
			<span class="min-w-0 flex-1 truncate">{t('common.refresh')}</span>
		</button>
		<div class="mx-1 my-1 h-px bg-border"></div>
		<button role="menuitemcheckbox" aria-checked={discordOn} class={ROW} onclick={toggleDiscord}>
			<DiscordIcon class="size-4 shrink-0" />
			<span class="min-w-0 flex-1 truncate">{t('settings.general.discord_rpc')}</span>
			<span class="size-2 shrink-0 rounded-full {discordOn ? 'bg-emerald-500' : 'bg-muted-foreground/40'}"></span>
		</button>
		{#if connected}
			<div class="truncate px-2.5 pt-1.5 pb-1 text-xs text-muted-foreground">
				{t('integrations.lastfm_scrobbling_as', { user: username ?? '' })}
			</div>
			<button role="menuitem" class={ROW} onclick={openScrobbleSettings}>
				<HugeiconsIcon icon={Settings02Icon} class="ico-gear size-4 shrink-0" />
				<span class="min-w-0 flex-1 truncate">{t('integrations.lastfm_settings')}</span>
			</button>
			<button role="menuitem" class="{ROW} text-destructive" onclick={disconnect}>
				<HugeiconsIcon icon={HotspotOfflineIcon} class="size-4 shrink-0" />
				<span class="min-w-0 flex-1 truncate">{t('integrations.disconnect')}</span>
			</button>
		{:else}
			<button role="menuitem" class={ROW} onclick={() => run(onScrobbler)}>
				<LastFmIcon class="size-4 shrink-0" />
				<span class="min-w-0 flex-1 truncate">{scrobblerTitle}</span>
			</button>
		{/if}
	</div>
{/if}