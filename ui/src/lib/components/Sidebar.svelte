<script lang="ts">
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import { slideMark } from '$lib/slidemark';
	import { tick } from 'svelte';
	import { flip } from 'svelte/animate';
	import { motionMs } from '$lib/theme.svelte';
	import { cubicOut } from 'svelte/easing';
	import { MediaQuery } from 'svelte/reactivity';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		Home01Icon,
		Search01Icon,
		LibraryIcon,
		Settings01Icon,
		Add01Icon,
		PinIcon,
		ListRestartIcon,
		ComputerIcon,
		SquareArrowLeft01Icon,
		SpotifyIcon,
		Chart02Icon,
		VolumeHighIcon,
		PlayIcon,
		PauseIcon,
		SlidersVerticalIcon
	} from '@hugeicons/core-free-icons';
	import LogoMark from './LogoMark.svelte';
	import LimusicLoader from './LimusicLoader.svelte';
	import { playItem } from '$lib/browse';
	import { Button } from '$lib/components/ui/button';
	import { ON_REPEAT_ID, isLocalPlaylist, togglePause, type BrowseItem } from '$lib/api';
	import { thumb } from '$lib/thumb';
	import PlaylistMenu from './PlaylistMenu.svelte';
	import {
		library,
		personal,
		playback,
		ui,
		openNewPlaylist,
		toggleSidebar,
		setSidebarWidth
	} from '$lib/player.svelte';
	import AccountMenu from './AccountMenu.svelte';
	import { mergeSaved, orderLibrary } from '$lib/personal';
	import { t } from '$lib/i18n.svelte';
	import { SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN, SIDEBAR_STEP } from '$lib/sidebar';
	import { imp } from '$lib/import.svelte';

	const nav = $derived([
		{ href: '/', label: t('nav.home'), icon: Home01Icon },
		{ href: '/search', label: t('nav.search'), icon: Search01Icon },
		{ href: '/library', label: t('nav.library'), icon: LibraryIcon },
		{ href: '/stats', label: t('nav.stats'), icon: Chart02Icon },
		{ href: '/audio', label: t('audio.nav'), icon: SlidersVerticalIcon }
	]);
	const isActive = (href: string) =>
		href === '/' ? page.url.pathname === '/' : page.url.pathname.startsWith(href);

	// Pinned first (in pin order), then everything else by last played. Derived here rather than in
	// the shared `library` store so the Library page keeps YouTube's own ordering. Playlists saved
	// on this machine sit in the same list: signed out they are the only ones there.
	const playlists = $derived(
		orderLibrary(mergeSaved(personal, library.items, 'playlist'), personal)
	);
	// The playlist the queue is playing from (#646), like Spotify's library: its title in the accent
	// colour, and a speaker while it plays. Not once autoplay has moved on to a radio past its end.
	const playingFrom = $derived.by(() => {
		const q = playback.queue;
		const current = q.items[q.currentIndex];
		return current && !current.autoplay ? q.sourceId : null;
	});
	// The cover plays the playlist, like Spotify's library, or pauses and resumes it once it is the
	// one playing. `starting`: the playlist being fetched before it can play.
	let starting = $state<string | null>(null);
	async function playRow(item: BrowseItem) {
		if (starting) return;
		if (playingFrom === item.id) return togglePause();
		starting = item.id;
		try {
			await playItem(item);
		} finally {
			starting = null;
		}
	}
	// A playlist that starts playing moves to the top (rows go by last played): slid there, not
	// cut. The same 200 ms as the queue's and Shortcuts' reorders.
	const reducedMotion = new MediaQuery('(prefers-reduced-motion: reduce)');
	const slide = $derived(reducedMotion.current ? 0 : 200);
	// How many of the leading rows are pinned — a rule under the last one explains the split.
	const pinnedCount = $derived(playlists.filter((p) => personal.pins.includes(p.id)).length);

	// YTM's library subtitle is "Owner • 20 tracks" and the rail is too narrow for both, so keep the
	// count and drop the rest. Subtitles without a number (albums: "Album • Artist") stay whole.
	const rowSubtitle = (s?: string) =>
		s
			?.split('•')
			.map((p) => p.trim())
			.filter((p) => /\d/.test(p))
			.at(-1) ?? s;

	const playlistHref = (item: BrowseItem) =>
		item.kind === 'album'
			? `/album/${encodeURIComponent(item.id)}`
			: item.kind === 'artist'
				? `/artist/${encodeURIComponent(item.id)}`
				: `/playlist/${encodeURIComponent(item.id)}`;

	// Manual collapse is a large-screen preference: below lg the rail is already collapsed by the
	// breakpoint, so the button is hidden there and `wide()` has nothing to drop. Every expanded
	// style is an `lg:` class, so collapsing is just not emitting them. The flag lives in `ui`
	// because the overlays that offset by the sidebar's width read it too.
	const collapsed = $derived(ui.sidebarCollapsed);

	// A Spotify import working in the background (#375): what it is doing, and how far along.
	const importing = $derived.by(() => {
		const s = imp.snapshot;
		if (!s) return null;
		const of = (done: number, total: number) => (total ? done / total : 0);
		if (s.update) return { label: t('import.pill_updating'), progress: null };
		switch (s.phase) {
			case 'matching':
				return {
					label: t('import.pill_matching', { percent: Math.round(of(s.done, s.total) * 100) }),
					progress: of(s.done, s.total)
				};
			case 'review':
				return { label: t('import.pill_review'), progress: null };
			case 'creating':
				return { label: t('import.pill_creating'), progress: of(s.step[0], s.step[1]) };
			case 'done':
				return { label: t('import.pill_done'), progress: null };
			default:
				return { label: t('import.pill_failed'), progress: null };
		}
	});
	// An update has no dialog to go back to, so its pill goes to the playlist instead.
	function openImporting() {
		const id = imp.snapshot?.update;
		if (id) goto(`/playlist/${encodeURIComponent(id)}`);
		else imp.open = true;
	}
	const wide = (cls: string) => (collapsed ? '' : cls);

	// Opening and closing: the width snaps (animating it would re-lay out the page every frame) and
	// only `translate` and `opacity` move. The page slides over from where it was, and the rail's
	// new contents fade in.
	let wasCollapsed = ui.sidebarCollapsed;
	$effect.pre(() => {
		if (ui.sidebarCollapsed === wasCollapsed) return;
		wasCollapsed = ui.sidebarCollapsed;
		const from = aside.offsetWidth;
		tick().then(() => {
			const moved = from - aside.offsetWidth;
			const duration = motionMs(280);
			if (!moved || !duration) return;
			const timing = { duration, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' };
			aside.nextElementSibling?.animate([{ translate: `${moved}px 0` }, { translate: '0 0' }], timing);
			for (const child of aside.children)
				child.animate([{ opacity: 0, translate: '-8px 0' }, {}], timing);
		});
	});

	// Narrower than this mid-drag snaps back to the icon rail; wider than it opens the labels.
	const SNAP = 150;
	const dragTo = (w: number) => {
		if (w < SNAP !== ui.sidebarCollapsed) toggleSidebar();
		if (w >= SNAP) setSidebarWidth(w, false);
	};

	// Dragging the right edge; arrows, Home and End on the focused edge; double click resets.
	let dragging = $state(false);
	let aside: HTMLElement;
	function onResizeStart(e: PointerEvent) {
		if (e.button !== 0) return;
		e.preventDefault();
		dragging = true;
		(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
	}
	function onResizeMove(e: PointerEvent) {
		if (dragging) dragTo(e.clientX - aside.getBoundingClientRect().left);
	}
	function onResizeEnd() {
		if (!dragging) return;
		dragging = false;
		setSidebarWidth(ui.sidebarWidth);
	}
	function onResizeKey(e: KeyboardEvent) {
		const to = {
			ArrowLeft: ui.sidebarWidth - SIDEBAR_STEP,
			ArrowRight: ui.sidebarWidth + SIDEBAR_STEP,
			Home: SIDEBAR_MIN,
			End: SIDEBAR_MAX,
			Enter: SIDEBAR_DEFAULT
		}[e.key];
		if (to === undefined) return;
		// The arrows seek and skip everywhere else.
		e.preventDefault();
		e.stopPropagation();
		const narrower = e.key === 'ArrowLeft' || e.key === 'Home';
		if (ui.sidebarCollapsed) {
			if (narrower) return;
			toggleSidebar();
		} else if (e.key === 'ArrowLeft' && ui.sidebarWidth <= SIDEBAR_MIN) return toggleSidebar();
		setSidebarWidth(to);
	}
</script>

<aside
	bind:this={aside}
	data-nav-rail
	class="relative flex h-full w-(--rail) shrink-0 flex-col rounded-2xl bg-sidebar p-2 text-sidebar-foreground"
>
	<div class="flex flex-col items-center gap-1 py-1 {wide('lg:flex-row lg:justify-between lg:pl-3')}">
		<a href="/" class="flex h-8 items-center gap-2" aria-label="Lantun">
			<!-- Turns into place once per track: the sidebar's one sign of life. -->
			{#key playback.now?.videoId}
				<span class="mark-in flex text-primary"><LogoMark class="size-6" /></span>
			{/key}
			<span class="hidden font-heading text-lg font-bold tracking-tight {wide('lg:block')}">Lantun</span>
		</a>
		{#if !collapsed}
			<Button
				variant="ghost"
				size="icon-sm"
				class="hidden text-muted-foreground lg:inline-flex"
				onclick={toggleSidebar}
				aria-label={t('a11y.collapse_sidebar')}
			>
				<HugeiconsIcon icon={SquareArrowLeft01Icon} class="h-4 w-4" />
			</Button>
		{/if}
	</div>

	<nav class="mt-1 flex flex-col gap-0.5" use:slideMark>
		{#each nav as n (n.href)}
			<a
				href={n.href}
				onclick={n.href === '/search' ? async (e) => {
					if (e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
					e.preventDefault();
					// Elsewhere: the palette. Already on the search page: its own field.
					if (!isActive('/search')) return void (ui.paletteOpen = true);
					// Run navigation hooks to dismiss the player before focusing the search field.
					await goto(page.url, { keepFocus: true, replaceState: true });
					const input = document.querySelector<HTMLInputElement>('#search-form input');
					input?.focus();
					input?.select();
				} : undefined}
				title={n.label}
				data-nav-item
				data-nav-active={isActive(n.href) ? '' : undefined}
				class="group relative flex h-10 items-center justify-center gap-3 rounded-xl px-3 text-sm font-medium transition-colors {wide(
					'lg:h-9 lg:justify-start'
				)} {isActive(n.href)
					? 'text-primary'
					: 'text-sidebar-foreground/70 hover:bg-sidebar-accent/50 hover:text-sidebar-foreground'}"
			>
				<HugeiconsIcon
					icon={n.icon}
					class="nav-icon h-[1.125rem] w-[1.125rem] shrink-0"
				/>
				<span class="hidden {wide('lg:inline')}">{n.label}</span>
			</a>
		{/each}
	</nav>

	{#if importing}
		<button
			onclick={openImporting}
			title={importing.label}
			class="mt-2 flex flex-col gap-1.5 rounded-lg bg-primary/10 px-3 py-2 text-left text-xs font-medium text-primary transition-colors hover:bg-primary/15"
		>
			<span class="flex items-center justify-center gap-3 {wide('lg:justify-start')}">
				<HugeiconsIcon icon={SpotifyIcon} class="h-5 w-5 shrink-0" />
				<span class="hidden truncate {wide('lg:inline')}">{importing.label}</span>
			</span>
			{#if importing.progress !== null}
				<span class="block h-1 w-full overflow-hidden rounded-full bg-primary/15">
					<span
						class="block h-full rounded-full bg-primary transition-[width] duration-300"
						style="width: {Math.round(importing.progress * 100)}%"
					></span>
				</span>
			{/if}
		</button>
	{/if}

	<!-- Playlists. Hidden on the icon rail (needs labels; matches YTM's collapsed rail). flex-1 lets
	     the list fill the space and scroll. Always there, signed out included: a playlist can be
	     made on this machine without an account (#251). -->
	<div data-nav-playlists class="mt-2 flex min-h-0 flex-1 flex-col border-t pt-2">
		<div class="mb-1 hidden items-center justify-between pl-3 {wide('lg:flex')}">
			<span class="text-xs font-medium text-muted-foreground">{t('common.playlists')}</span>
			<Button
				variant="ghost"
				size="icon-sm"
				class="text-muted-foreground"
				onclick={() => openNewPlaylist()}
				aria-label={t('nav.new_playlist')}
				title={t('nav.new_playlist')}
			>
				<HugeiconsIcon icon={Add01Icon} class="h-4 w-4" />
			</Button>
		</div>
		<!-- `relative z-0` gives the list its own stacking context, which keeps its scrollbar on
		     screen. Without it, the ⋯ button fading in on a hovered row blanks the thumb on WebKitGTK
		     for as long as the fade runs (#420, same bug as #343). -->
		<div class="min-h-0 flex-1 overflow-y-auto relative z-0 {collapsed ? '[scrollbar-width:none]' : 'max-lg:[scrollbar-width:none]'}">
			{#each playlists as pl, i (pl.id)}
				{@const current = playingFrom === pl.id}
				<!-- One element per row: `animate:flip` takes the only child of a keyed each. -->
				<div animate:flip={{ duration: slide, easing: cubicOut }}>
					<!-- The ⋯ and the cover's play button are siblings of the link, not children: a
					     <button> inside an <a> is invalid HTML. pr-9 keeps the title clear of the ⋯ that
					     overlays the row on hover. The link takes its hover from the row so the highlight
					     stays while the pointer is on either button. -->
					<div class="group/row relative" data-ctx>
						<a
							href={playlistHref(pl)}
							title={pl.title}
							data-nav-item
							class="flex items-center justify-center gap-2.5 rounded-lg py-1 transition-colors group-hover/row:bg-sidebar-accent/50 {wide(
									'lg:justify-start lg:pl-2 lg:pr-9'
								)}"
						>
							<div
								class="relative h-10 w-10 shrink-0 overflow-hidden bg-muted {pl.kind === 'artist'
									? 'rounded-full'
									: 'rounded-xl'} {wide('lg:h-9 lg:w-9')} {current && collapsed
									? 'ring-2 ring-primary'
									: ''}"
							>
								{#if pl.thumbnail && pl.id !== ON_REPEAT_ID}
									<!-- The placeholder sits behind the picture: offline, a failed image is hidden
									     (imgfallback.ts) and this shows instead of a broken-image glyph. -->
									<div class="absolute inset-0 flex items-center justify-center text-muted-foreground/20">
										<LogoMark class="size-3/4" />
									</div>
									<img
										src={thumb(pl.thumbnail, 96)}
										alt=""
										class="relative h-full w-full object-cover"
										loading="lazy"
									/>
								{:else}
									<!-- On Repeat has no artwork by nature: icon tile, same as its card. -->
									<div
										class="flex h-full w-full items-center justify-center {pl.id === ON_REPEAT_ID
											? 'bg-primary/10 text-primary'
											: 'text-muted-foreground/20'}"
									>
										{#if pl.id === ON_REPEAT_ID}
											<HugeiconsIcon icon={ListRestartIcon} class="h-5 w-5" />
										{:else}
											<LogoMark class="size-3/4" />
										{/if}
									</div>
								{/if}
							</div>
							{#if personal.pins.includes(pl.id)}
								<span
									class="absolute left-8 top-0 z-10 hidden h-4 w-4 items-center justify-center rounded-full bg-primary text-primary-foreground shadow {wide(
										'lg:flex'
									)}"
								>
									<HugeiconsIcon icon={PinIcon} class="h-2.5 w-2.5" />
								</span>
							{/if}
							<div class="hidden min-w-0 flex-1 {wide('lg:block')}">
								<div class="truncate text-[13px] font-medium {current ? 'text-primary' : ''}">
									{pl.title}
								</div>
								{#if current}
									<span class="sr-only">{t('player.now_playing')}</span>
								{/if}
								{#if pl.subtitle}
									<!-- The rail keeps only the count, so a playlist on this machine says
									     where it lives with an icon instead of the words. -->
									<div class="flex items-center gap-1 text-xs text-muted-foreground">
										{#if isLocalPlaylist(pl.id)}
											<HugeiconsIcon icon={ComputerIcon} class="h-3 w-3 shrink-0" />
										{/if}
										<span class="truncate">{rowSubtitle(pl.subtitle)}</span>
									</div>
								{/if}
							</div>
						</a>
						{#if pl.kind !== 'artist'}
							<!-- Over the cover, the same dark wash and white mark as a Shortcuts tile (a wash
							     over artwork, not a theme surface). Shown with visibility, no fade: rows in a
							     scrolling list carry no transition (docs/UI-PERFORMANCE.md). -->
							<button
								class="absolute inset-y-0 left-2 my-auto hidden h-9 w-9 cursor-pointer items-center justify-center rounded-xl {wide(
									'lg:flex'
								)} bg-black/50 text-white hover:bg-black/60 {starting ===
								pl.id
									? 'visible'
									: 'invisible group-hover/row:visible group-focus-within/row:visible'}"
								disabled={starting === pl.id}
								aria-label={current && !playback.paused
									? t('player.pause')
									: t('a11y.play_item', { title: pl.title })}
								onclick={() => playRow(pl)}
							>
								{#if starting === pl.id}
									<LimusicLoader class="size-6 text-white" />
								{:else}
									<!-- altIcon/showAlt, not a ternary: `icon` is read once at mount. -->
									<HugeiconsIcon
										icon={PlayIcon}
										altIcon={PauseIcon}
										showAlt={current && !playback.paused}
										class="h-5 w-5"
									/>
								{/if}
							</button>
						{/if}
						{#if current && !playback.paused}
							<!-- Where the ⋯ appears on hover, and gives way to it. Still, like the playing
							     row's mark in a track list: a looping animation keeps the compositor busy. -->
							<span
								class="pointer-events-none absolute inset-y-0 right-1 hidden w-7 items-center justify-center text-primary group-hover/row:invisible {wide(
									'lg:flex'
								)}"
							>
								<HugeiconsIcon icon={VolumeHighIcon} class="h-4 w-4" />
							</span>
						{/if}
						<!-- No ⋯ on a tile: right-click opens the same menu (it is portalled out). -->
						<div class="hidden {wide('lg:contents')}"><PlaylistMenu item={pl} /></div>
					</div>
					{#if pinnedCount && i === pinnedCount - 1}
						<div class="mx-3 my-1.5 h-px bg-border"></div>
					{/if}
				</div>
			{:else}
				{#if library.loading}
					<p class="hidden px-3 py-1.5 text-xs text-muted-foreground {wide('lg:block')}">{t('common.loading')}</p>
				{/if}
			{/each}
			<button
				onclick={() => openNewPlaylist()}
				aria-label={t('nav.new_playlist')}
				title={t('nav.new_playlist')}
				class="mx-auto mt-1 flex h-10 w-10 cursor-pointer items-center justify-center rounded-xl border border-dashed text-muted-foreground transition-colors hover:text-foreground {wide(
					'lg:hidden'
				)}"
			>
				<HugeiconsIcon icon={Add01Icon} class="h-4 w-4" />
			</button>
		</div>
	</div>

	<!-- Apart from the list and pinned to the bottom: it opens a dialog, it is not a place. -->
	<div class="mt-auto flex flex-col gap-1 border-t pt-2">
		<button
			data-nav-settings
			onclick={() => (ui.settingsOpen = true)}
			title={t('nav.settings')}
			class="group flex h-10 shrink-0 cursor-pointer items-center justify-center gap-3 rounded-lg px-3 text-sm font-medium text-sidebar-foreground/70 transition-colors hover:bg-sidebar-accent/50 hover:text-sidebar-foreground {wide(
				'lg:justify-start'
			)}"
		>
			<HugeiconsIcon
				icon={Settings01Icon}
				class="nav-icon h-[1.125rem] w-[1.125rem] shrink-0"
			/>
			<span class="hidden {wide('lg:inline')}">{t('nav.settings')}</span>
		</button>
		<AccountMenu {collapsed} />
	</div>

	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
	<div
		role="separator"
		tabindex="0"
		aria-orientation="vertical"
		aria-label={t('a11y.resize_sidebar')}
		aria-valuenow={collapsed ? 64 : ui.sidebarWidth}
		aria-valuemin={64}
		aria-valuemax={SIDEBAR_MAX}
		data-dragging={dragging ? '' : undefined}
		class="sidebar-resize hidden lg:block"
		onpointerdown={onResizeStart}
		onpointermove={onResizeMove}
		onpointerup={onResizeEnd}
		onpointercancel={onResizeEnd}
		ondblclick={() => setSidebarWidth(SIDEBAR_DEFAULT)}
		onkeydown={onResizeKey}
	></div>
</aside>
