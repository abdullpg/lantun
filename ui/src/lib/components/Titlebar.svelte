<script lang="ts">
	// Custom titlebar. The window runs undecorated by default (tauri.conf `decorations: false`);
	// with a system frame (`win.chrome`, issue #65) this bar stays as a toolbar and only drops its
	// own window buttons, since everything else on it is app navigation, not window management.
	// Everything on the bar is a drag region except the buttons; double-click maximizes (Tauri's
	// drag region itself). The bar stays bare: back and forward on the left, one "more" menu and the
	// window buttons on the right. Listen Together shows its own button only while a room is on.
	import { onMount } from 'svelte';
	import { afterNavigate } from '$app/navigation';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		ArrowLeft01Icon,
		ArrowRight01Icon,
		Refresh03Icon,
		MinusSignIcon,
		SquareIcon,
		CopyIcon,
		Cancel01Icon,
		MinimizeScreenIcon,
		CameraVideoIcon,
		HotspotOfflineIcon,
		UserGroup02Icon,
		Link04Icon,
		Settings02Icon,
		MoreHorizontalIcon
	} from '@hugeicons/core-free-icons';
	import LimusicLoader from './LimusicLoader.svelte';
	import LastFmIcon from './LastFmIcon.svelte';
	import DiscordIcon from './DiscordIcon.svelte';
	import { appIcon } from '$lib/appicon.svelte';
	import * as api from '$lib/api';
	import { leaveWindow } from '$lib/winfx';
	import { net, openMiniPlayer, playback, prefs, refreshView, toast, ui } from '$lib/player.svelte';
	import { win } from '$lib/win.svelte';
	import { zoom } from '$lib/zoom.svelte';
	import { lt } from '$lib/lt.svelte';
	import { anchorMenu, fitMenu, NO_ANCHOR } from '$lib/menu';
	import { t } from '$lib/i18n.svelte';
	import { connectLastfm, disconnectLastfm, lastfm, watchLastfm } from '$lib/lastfm.svelte';
	import { watchListenBrainz } from '$lib/listenbrainz.svelte';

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
		else if (nav.delta !== undefined) depth = Math.max(0, depth + nav.delta);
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

	function openMenu(e: MouseEvent) {
		anchor = anchorMenu(e, { align: 'right' });
		menuOpen = !menuOpen;
	}

	/** Every menu row closes the menu first, then does its thing. */
	function run(action: () => unknown) {
		menuOpen = false;
		action();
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
<svelte:window onkeydown={(e) => e.key === 'Escape' && (menuOpen = false)} />

<header
	data-tauri-drag-region
	class="pointer-events-auto relative {ui.theaterOpen ? 'z-0' : 'z-50'} flex h-9 shrink-0 select-none items-center justify-between border-b border-border/60 bg-background"
>
	<!-- macOS overlay style floats the traffic lights over the top-left of the webview, so the row
	     starts clear of them. `trafficLightPosition` in tauri.macos.conf.json centres them in this
	     36px bar and insets them 14px (#189); they end near 68px, so 70px plus the logo's margin
	     leaves about as much space after them as before them. That 70px is an on-screen
	     measurement: the lights are native and do not zoom with the webview, so it is divided by
	     the zoom level to stay 70px on screen at every level (#778). Its `y` is not a top margin:
	     tao sizes the titlebar to the 16px button plus `y` and the buttons keep their offset from
	     its bottom, so their centre lands at y + 2 (y: 10 moved them up 2px on a real Mac). -->
	<div class="flex h-full items-center" style="padding-left:{overlayInset}px">
		<!-- pointer-events-none: the logo is decoration; clicks on it should drag the window. -->
		<img src={appIcon.src} alt="" class="pointer-events-none ml-3 mr-1 h-4 w-4" />
		<!-- Bigger and heavier than the icons on the right: these are navigation, and at their
		     weight the arrow read as decoration and got missed. -->
		<button
			class="flex h-full w-9 items-center justify-center text-foreground/80 transition-colors hover:bg-accent/10 hover:text-foreground disabled:pointer-events-none disabled:opacity-25"
			onclick={() => history.back()}
			disabled={depth === 0}
			title={t('common.back')}
			aria-label={t('common.back')}
		>
			<HugeiconsIcon icon={ArrowLeft01Icon} strokeWidth={2.5} class="h-5 w-5" />
		</button>
		<button
			class="flex h-full w-9 items-center justify-center text-foreground/80 transition-colors hover:bg-accent/10 hover:text-foreground disabled:pointer-events-none disabled:opacity-25"
			onclick={() => history.forward()}
			disabled={depth === deepest}
			title={t('common.forward')}
			aria-label={t('common.forward')}
		>
			<HugeiconsIcon icon={ArrowRight01Icon} strokeWidth={2.5} class="h-5 w-5" />
		</button>
		<!-- No network: the pages are their saved copies (snapshot.rs). A note, not an error; it goes
		     away by itself, and the page refetches, once YouTube answers again. -->
		{#if !net.online}
			<span
				class="ml-1 inline-flex h-5 items-center rounded-full bg-muted px-2 text-[0.6875rem] font-semibold text-muted-foreground"
				title={t('errors.offline_copy_hint')}
			>
				{t('errors.offline_copy')}
			</span>
		{/if}
	</div>

	<div class="flex h-full items-center">
		<!-- The drag region lives on <header> only, so these children are ordinary buttons. -->
		{#if lt.role !== 'none'}
			<button
				class="flex h-full w-9 items-center justify-center text-primary transition-colors hover:bg-accent/10"
				onclick={() => (ui.ltOpen = true)}
				title={t('nav.listen_together')}
				aria-label={t('nav.listen_together')}
			>
				<HugeiconsIcon icon={UserGroup02Icon} class="h-4 w-4" />
			</button>
		{/if}
		<button
			class="flex h-full w-9 items-center justify-center text-muted-foreground transition-colors hover:bg-accent/10 hover:text-foreground disabled:pointer-events-none disabled:opacity-25"
			onclick={() => (ui.theaterOpen = true)}
			disabled={!playback.now}
			title={t('player.theater_mode')}
			aria-label={t('player.theater_mode')}
		>
			<HugeiconsIcon icon={CameraVideoIcon} class="h-4 w-4" />
		</button>
		<button
			class="flex h-full w-9 items-center justify-center text-muted-foreground transition-colors hover:bg-accent/10 hover:text-foreground disabled:pointer-events-none disabled:opacity-25"
			onclick={() => leaveWindow(openMiniPlayer)}
			title={t('a11y.toggle_mini')}
			aria-label={t('a11y.toggle_mini')}
		>
			<HugeiconsIcon icon={MinimizeScreenIcon} class="h-4 w-4" />
		</button>
		<button
			class="flex h-full w-9 items-center justify-center text-muted-foreground transition-colors hover:bg-accent/10 hover:text-foreground aria-expanded:text-foreground"
			onclick={openMenu}
			title={t('a11y.app_menu')}
			aria-label={t('a11y.app_menu')}
			aria-haspopup="menu"
			aria-expanded={menuOpen}
		>
			{#if connecting}
				<LimusicLoader class="size-4" />
			{:else}
				<HugeiconsIcon icon={MoreHorizontalIcon} class="h-4 w-4" />
			{/if}
		</button>

		{#if win.chrome === 'off'}
			<div class="mx-1.5 h-4 w-px bg-border"></div>

			<!-- Minimize and maximize follow the desktop's button layout (#481). -->
			{#if win.minimize}
				<button
					class="flex h-full w-11 items-center justify-center text-muted-foreground transition-colors hover:bg-accent/10 hover:text-foreground"
					data-window-control
					onclick={() => leaveWindow(() => w.minimize())}
					aria-label={t('common.minimize')}
				>
					<HugeiconsIcon icon={MinusSignIcon} class="h-4 w-4" />
				</button>
			{/if}
			{#if win.maximize}
				<button
					class="flex h-full w-11 items-center justify-center text-muted-foreground transition-colors hover:bg-accent/10 hover:text-foreground"
					data-window-control
					onclick={() => w.toggleMaximize()}
					aria-label={win.maximized ? t('common.restore') : t('common.maximize')}
				>
					<!-- Maximized: the restore glyph, two overlapping squares with the front one low-left.
					     That is CopyIcon turned half a turn. altIcon/showAlt, since `icon` is frozen at
					     mount (#428). -->
					<HugeiconsIcon
						icon={SquareIcon}
						altIcon={CopyIcon}
						showAlt={win.maximized}
						class="h-3.5 w-3.5 {win.maximized ? 'rotate-180' : ''}"
					/>
				</button>
			{/if}
			<button
				class="flex h-full w-11 items-center justify-center text-muted-foreground transition-colors hover:text-destructive"
				data-window-control
				onclick={() => leaveWindow(() => w.close())}
				aria-label={t('common.close')}
			>
				<HugeiconsIcon icon={Cancel01Icon} class="h-4 w-4" />
			</button>
		{:else}
			<!-- The system frame owns closing; leave a little air before its own buttons. -->
			<div class="w-2"></div>
		{/if}
	</div>
</header>

{#if menuOpen}
	<button
		class="fixed inset-0 z-40 cursor-default"
		onclick={() => (menuOpen = false)}
		aria-label={t('common.close')}
	></button>
	<div
		role="menu"
		class="fixed z-50 w-64 animate-in rounded-xl border bg-popover p-1 text-popover-foreground shadow-xl duration-150 fade-in-0 zoom-in-95"
		style={anchor.style}
		{@attach fitMenu(anchor)}
	>
		<button role="menuitem" class={ROW} onclick={() => run(() => (ui.linkOpen = true))}>
			<HugeiconsIcon icon={Link04Icon} class="size-4 shrink-0" />
			<span class="min-w-0 flex-1 truncate">{t('dialogs.link.title')}</span>
		</button>
		<button role="menuitem" class={ROW} onclick={() => run(() => (ui.ltOpen = true))}>
			<HugeiconsIcon icon={UserGroup02Icon} class="size-4 shrink-0" />
			<span class="min-w-0 flex-1 truncate">{t('nav.listen_together')}</span>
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
				<HugeiconsIcon icon={Settings02Icon} class="size-4 shrink-0" />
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
