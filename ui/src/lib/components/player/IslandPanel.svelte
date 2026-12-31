<script lang="ts">
	import { fromAction } from 'svelte/attachments';
	// What the mini player's island opens downwards: search, the library, what is next and where the
	// lyrics come from. Search is the Ctrl+K palette in small: the same suggestions, recent searches
	// and saved lines, then every result in the panel itself. Playlists go straight to
	// `api.playPlaylist`, never `playItem`: that one saves this window's stale copy of pins over the
	// main window's.
	import { onDestroy } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowUp01Icon, Tick02Icon, Search01Icon, HistoryIcon, Queue01Icon, ArrowRight01Icon } from '@hugeicons/core-free-icons';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import * as api from '$lib/api';
	import type { BrowseItem, SearchSuggestions, SongItem } from '$lib/api';
	import { playback, personal, reloadPersonal, noteSearch, clearSearches } from '$lib/player/player.svelte';
	import { asSong, enqueueItem, rowMeta } from '$lib/library/browse';
	import { quotes, type Quote } from '$lib/lyrics/quotes.svelte';
	import { durationSecs, nowLyrics, setNowLyrics } from '$lib/lyrics/nowlyrics.svelte';
	import { KIND_CLASS, KIND_LABEL, lyricsKind } from '$lib/lyrics/lyricsSources';
	import { annotate } from '$lib/plugins/plugins.svelte';
	import { slideMark } from '$lib/motion/slidemark';
	import { thumb } from '$lib/library/thumb';
	import ExplicitIcon from '../shell/ExplicitIcon.svelte';
	import IslandTasks from './IslandTasks.svelte';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import { t } from '$lib/i18n.svelte';

	const TABS = [
		['search', 'common.search'],
		['library', 'nav.library'],
		['queue', 'player.queue'],
		['lyrics', 'player.lyrics'],
		['tasks', 'island_tasks.tab']
	] as const;
	type Tab = (typeof TABS)[number][0];

	/** `onlink` says whether the text held a link it has taken care of. */
	let { tab = $bindable(), onclose, onlink }: { tab: Tab; onclose: () => void; onlink: (text: string) => boolean } = $props();

	// The side the new tab's contents come in from: the side its tab is on.
	const at = (id: Tab) => TABS.findIndex(([k]) => k === id);
	let from = $state(1);
	function show(id: Tab) {
		from = at(id) < at(tab) ? -1 : 1;
		tab = id;
	}

	let library = $state<BrowseItem[] | null>(null);
	let providers = $state<api.LyricsProvider[] | null>(null);
	let busy = $state('');
	let failed = $state('');
	$effect(() => {
		tab;
		failed = '';
	});

	// --- search ---------------------------------------------------------------------------------
	type Row =
		| { head: string; clear?: boolean }
		| { item: BrowseItem }
		| { text: string; history: boolean }
		| { all: string }
		| { line: Quote };
	type Found = { title: string; items: BrowseItem[] }[];

	let query = $state('');
	let suggest = $state<SearchSuggestions>({ items: [], queries: [] });
	/** Every result for a submitted search; `null` while the typeahead is showing. */
	let full = $state<Found | null>(null);
	let loading = $state(false);
	/** The row Enter takes. -1 with an empty field, so Enter plays nothing by accident. */
	let active = $state(-1);
	let asked = '';
	let timer: ReturnType<typeof setTimeout>;
	onDestroy(() => clearTimeout(timer));
	// The main window may have searched since this window loaded.
	reloadPersonal();

	const card = (s: SongItem): BrowseItem => ({ kind: 'song', id: s.video_id, title: s.title, subtitle: s.artists, thumbnail: s.thumbnail, duration: s.duration });
	// No network: the songs whose audio is on this machine.
	const offline = (q: string) => api.searchOffline(q).then((s) => s.slice(0, 20).map(card));

	function onType() {
		clearTimeout(timer);
		const q = query.trim();
		full = null;
		failed = '';
		active = q ? 0 : -1;
		if (q.length < 2) {
			suggest = { items: [], queries: [] };
			loading = false;
			asked = '';
			return;
		}
		suggest = { items: [], queries: [] };
		loading = true;
		asked = q;
		timer = setTimeout(async () => {
			try {
				const next = await api.searchSuggestions(q).catch(async () => ({ queries: [], items: await offline(q) }));
				if (asked === q) suggest = next;
			} catch (e) {
				if (asked === q) failed = String(e);
			} finally {
				if (asked === q) loading = false;
			}
		}, 300);
	}

	async function searchAll(q: string) {
		if (!q) return;
		clearTimeout(timer);
		query = asked = q;
		full = null;
		failed = '';
		loading = true;
		active = 0;
		reloadPersonal();
		noteSearch(q);
		try {
			const r = await api.searchAll(q, true).then(
				(r) => [
					{ title: t('common.top_result'), items: r.top.slice(0, 2) },
					{ title: t('common.songs'), items: r.songs },
					{ title: t('common.artists'), items: r.artists.slice(0, 4) },
					{ title: t('common.albums'), items: r.albums.slice(0, 5) },
					{ title: t('common.playlists'), items: r.playlists.slice(0, 5) }
				],
				async () => [{ title: t('common.songs'), items: await offline(q) }]
			);
			if (asked === q) full = r.filter((s) => s.items.length);
		} catch (e) {
			if (asked === q) failed = String(e);
		} finally {
			if (asked === q) loading = false;
		}
	}

	const rows = $derived.by((): Row[] => {
		const q = query.trim();
		if (full) return full.flatMap((s) => [{ head: s.title }, ...s.items.map((item) => ({ item }))]);
		if (q.length < 2) {
			const lines = quotes.all.slice(0, 2).map((line) => ({ line }));
			const recent = personal.searches.slice(0, 6).map((s) => ({ text: s.q, history: true }));
			return [
				...(recent.length ? [{ head: t('search.recent'), clear: true }, ...recent] : []),
				...(lines.length ? [{ head: t('quotes.title') }, ...lines] : [])
			];
		}
		return [...suggest.items.map((item) => ({ item })), ...suggest.queries, { all: q }];
	});
	const pickable = $derived(rows.filter((r) => !('head' in r)));

	function choose(row: Row) {
		if ('item' in row) {
			const item = row.item;
			if (item.kind === 'song') {
				api.play(asSong(item)).catch(() => {});
				onclose();
			} else if (item.kind === 'artist') openInApp(item);
			else playList(item);
		} else if ('text' in row) searchAll(row.text);
		else if ('all' in row) searchAll(row.all);
		else if ('line' in row) {
			api.play(row.line.song, row.line.secs).catch(() => {});
			onclose();
		}
	}

	/** Pages live in the app: hand it the link and bring it forward. */
	async function openInApp(item: BrowseItem) {
		const path = item.kind === 'artist' ? `channel/${item.id}` : item.kind === 'album' ? `browse/${item.id}` : `playlist?list=${item.id.replace(/^VL/, '')}`;
		await getCurrentWindow()
			.emitTo('main', 'open-link', [`https://music.youtube.com/${path}`])
			.catch(() => {});
		api.closeMini().catch(() => {});
	}

	let pane: HTMLDivElement | undefined = $state();
	function onKeys(e: KeyboardEvent) {
		const n = pickable.length;
		if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && n) {
			e.preventDefault();
			active = (Math.max(active, e.key === 'ArrowDown' ? -1 : 0) + (e.key === 'ArrowDown' ? 1 : n - 1)) % n;
			requestAnimationFrame(() => pane?.querySelector('[data-active]')?.scrollIntoView({ block: 'nearest' }));
		} else if (e.key === 'Enter') {
			if (onlink(query.trim())) return;
			const row = pickable[active];
			if (row) choose(row);
			else searchAll(query.trim());
		} else if (e.key === 'Escape' && query) {
			// The first Esc clears the field, the next one closes the panel.
			e.preventDefault();
			e.stopPropagation();
			query = '';
			onType();
		}
	}

	// --- library, lyrics, queue -------------------------------------------------------------------
	// Asked again on every visit, the old list standing meanwhile: a failed try gets another, and a
	// playlist made since shows up.
	$effect(() => {
		if (tab !== 'library') return;
		Promise.all([
			api.getLibrary().catch(() => api.getLocalPlaylists()),
			api.getLibraryAlbums().catch(() => [])
		])
			.then(([lists, albums]) => (library = [...lists, ...albums].filter((i) => i.kind === 'playlist' || i.kind === 'album')))
			.catch((e) => {
				library ??= [];
				failed = String(e);
			});
	});

	// Like the app's own source picker: every source is asked, and says what it has.
	let results = $state<Record<string, api.Lyrics | null | 'error'>>({});
	let askedFor = '';
	$effect(() => {
		const now = playback.now;
		if (tab !== 'lyrics' || !providers || !now || askedFor === now.videoId) return;
		const id = (askedFor = now.videoId);
		results = {};
		for (const p of providers)
			api.getLyrics({ videoId: id, title: now.title, artists: now.artists, album: now.album ?? undefined, duration: durationSecs(now.duration), source: p.id })
				.then((l) => askedFor === id && (results[p.id] = l))
				.catch(() => askedFor === id && (results[p.id] = 'error'));
	});

	$effect(() => {
		if (tab !== 'lyrics' || providers) return;
		api.lyricsProviders()
			.then((all) => (providers = all.filter((p) => p.on)))
			.catch((e) => {
				providers = [];
				failed = String(e);
			});
	});

	const next = $derived.by(() => {
		const { items, currentIndex } = playback.queue;
		return items.slice(currentIndex + 1, currentIndex + 31).map((item, k) => ({ item, index: currentIndex + 1 + k }));
	});

	async function playList(item: BrowseItem) {
		if (busy) return;
		busy = item.id;
		failed = '';
		try {
			const album = item.kind === 'album';
			const page = album ? await api.getAlbum(item.id) : await api.getPlaylist(item.id);
			if (!page.items.length) {
				failed = t(album ? 'library.empty_album' : 'library.empty_playlist');
				return;
			}
			const source = 'playlistId' in page && album ? (page.playlistId ?? undefined) : item.id === api.ON_REPEAT_ID ? undefined : item.id;
			await api.playPlaylist(page.items, null, source, item.title, false, page.continuation ?? undefined);
			onclose();
		} catch {
			failed = t('toasts.could_not_play');
		} finally {
			busy = '';
		}
	}

	// A second click while the first still fetches would line the list up twice.
	let queueing = $state(false);
	async function lineUp(item: BrowseItem) {
		if (queueing) return;
		queueing = true;
		try {
			await enqueueItem(item, false);
		} finally {
			queueing = false;
		}
	}

	const shown = $derived(nowLyrics.id === playback.now?.videoId ? nowLyrics.lyrics : null);
	/** Keep one source's lyrics for this song (`null`: the usual order again). */
	async function pick(source: string | null) {
		const now = playback.now;
		if (!now || busy) return;
		busy = source ?? 'auto';
		failed = '';
		try {
			const found = await api.chooseLyricsSource({
				videoId: now.videoId,
				title: now.title,
				artists: now.artists,
				album: now.album ?? undefined,
				duration: durationSecs(now.duration),
				source
			});
			if (found || !source) setNowLyrics(now.videoId, found && (await annotate(found, now)));
			else failed = t('lyrics.not_found');
		} catch (e) {
			failed = String(e);
		} finally {
			busy = '';
		}
	}

	const row =
		'flex h-10 w-full shrink-0 cursor-pointer items-center gap-2.5 rounded-xl px-2 text-start transition-[background-color,scale] hover:bg-foreground/8 active:scale-[0.97] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-wait';
	const small =
		'flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground hover:bg-foreground/10 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
	const note = 'px-2 py-1.5 text-xs text-muted-foreground';
	const focusNow = (node: HTMLInputElement) => node.focus();
</script>

{#snippet lines(title: string, sub: string, on: boolean, explicit = false)}
	<span class="min-w-0 flex-1">
		<span class="block truncate text-xs leading-4 font-medium {on ? 'text-primary' : ''}">{title}</span>
		<span class="flex items-center gap-1 text-[0.6875rem] leading-4 text-muted-foreground">
			{#if explicit}<ExplicitIcon class="size-3 shrink-0" />{/if}
			<span class="truncate">{sub}</span>
		</span>
	</span>
{/snippet}

{#snippet art(url: string | null | undefined, round = false)}
	<span class="size-7 shrink-0 overflow-hidden bg-muted {round ? 'rounded-full' : 'rounded-md'}">
		{#if url}<img src={thumb(url, 64)} alt="" class="size-full object-cover" />{/if}
	</span>
{/snippet}

{#snippet source(id: string | null, name: string, sub: string, on: boolean)}
	<button class={row} onclick={() => pick(id)} disabled={!!busy} aria-pressed={on}>
		{@render lines(name, busy === (id ?? 'auto') ? t('common.loading') : sub, on)}
		{#if id}
			{const r = $derived(results[id])}
			{#if r === undefined}
				<span class="h-4 w-12 shrink-0 animate-pulse rounded-full bg-muted"></span>
			{:else if r === 'error'}
				<span class="shrink-0 text-[0.625rem] text-muted-foreground">{t('lyrics.unreachable')}</span>
			{:else if r}
				<span class="shrink-0 rounded-full px-2 py-0.5 text-[0.625rem] font-semibold {KIND_CLASS[lyricsKind(r)]}">{t(KIND_LABEL[lyricsKind(r)])}</span>
			{:else}
				<span class="shrink-0 text-[0.625rem] text-muted-foreground/70">{t('lyrics.not_found')}</span>
			{/if}
		{/if}
		{#if on}<HugeiconsIcon icon={Tick02Icon} class="size-4 shrink-0 text-primary" />{/if}
	</button>
{/snippet}

{#snippet found(r: Row)}
	{#if 'head' in r}
		<p class="flex shrink-0 items-center justify-between px-2 pt-1.5 pb-0.5 text-[0.6875rem] font-semibold text-muted-foreground">
			{r.head}
			{#if r.clear}
				<button class="cursor-pointer font-medium hover:text-foreground" onclick={() => (reloadPersonal(), clearSearches())}>{t('search.clear_recent')}</button>
			{/if}
		</p>
	{:else}
		{const picked = $derived(pickable[active] === r)}
		<div class="flex shrink-0 items-center rounded-xl transition-colors {picked ? 'bg-primary/15' : ''}" data-active={picked ? '' : undefined}>
			<button class="{row} min-w-0 flex-1" onclick={() => choose(r)} disabled={!!busy}>
				{#if 'item' in r}
					{@render art(r.item.thumbnail, r.item.kind === 'artist')}
					{@render lines(r.item.title, busy === r.item.id ? t('common.loading') : rowMeta(r.item), false, r.item.explicit)}
				{:else if 'line' in r}
					{@render lines(r.line.text, r.line.song.title, false)}
				{:else}
					<HugeiconsIcon icon={Search01Icon} altIcon={HistoryIcon} showAlt={'history' in r && r.history} class="size-4 shrink-0 text-muted-foreground" />
					<span class="min-w-0 flex-1 truncate text-xs {'all' in r ? 'text-muted-foreground' : 'font-medium'}">
						{'all' in r ? t('common.all_results_for', { query: r.all }) : r.text}
					</span>
				{/if}
			</button>
			{#if 'item' in r && r.item.kind !== 'artist'}
				<button class={small} disabled={queueing} onclick={() => lineUp(r.item)} title={t('player.add_to_queue')} aria-label={t('player.add_to_queue')}>
					<HugeiconsIcon icon={Queue01Icon} class="size-3.5" />
				</button>
			{/if}
			{#if 'item' in r && r.item.kind !== 'song'}
				<button class={small} onclick={() => openInApp(r.item)} title={t('player.mini_back')} aria-label="{t('player.mini_back')}: {r.item.title}">
					<HugeiconsIcon icon={ArrowRight01Icon} class="size-3.5" />
				</button>
			{/if}
		</div>
	{/if}
{/snippet}

<!-- The wheel over the island is the volume; over the panel it scrolls. -->
<div class="flex min-h-0 flex-1 flex-col gap-1.5 px-1.5 pb-1.5" onwheel={(e) => e.stopPropagation()}>
	<div class="flex shrink-0 items-center gap-1">
		<!-- A macOS segmented control: one recessed track, the pick a raised piece that slides in it. -->
		<div {@attach fromAction(slideMark)} role="tablist" class="tabs flex min-w-0 flex-1 items-center rounded-[9px] bg-foreground/8 p-0.5" style="--mark-bg:color-mix(in oklab, var(--foreground) 18%, var(--card));--mark-shadow:0 1px 3px rgb(0 0 0 / 0.3)">
			{#each TABS as [id, label] (id)}
				<button
					role="tab"
					aria-selected={tab === id}
					class="h-6 min-w-0 flex-1 cursor-pointer truncate rounded-[7px] px-2 text-xs font-medium transition-[color,scale] active:scale-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring {tab === id
						? 'text-foreground'
						: 'text-muted-foreground hover:text-foreground'}"
					onclick={() => show(id)}
				>
					{t(label)}
				</button>
			{/each}
		</div>
		<button
			class="flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
			onclick={onclose}
			aria-label={t('common.close')}
			title={t('common.close')}
		>
			<HugeiconsIcon icon={ArrowUp01Icon} class="size-4" />
		</button>
	</div>

	{#key tab}
	<div class="flex min-h-0 flex-1 flex-col gap-1.5" style="--from:{from}">
	{#if tab === 'search'}
		<div class="relative shrink-0">
			<HugeiconsIcon icon={Search01Icon} class="pointer-events-none absolute top-1/2 left-3 size-3.5 -translate-y-1/2 text-muted-foreground" />
			<input
				{@attach fromAction(focusNow)}
				type="text"
				autocomplete="off"
				spellcheck="false"
				class="h-8 w-full select-text rounded-full bg-foreground/8 pr-3.5 pl-9 text-xs outline-none placeholder:text-muted-foreground focus-visible:ring-1 focus-visible:ring-ring/60"
				placeholder={t('common.search_placeholder')}
				aria-label={t('common.search')}
				bind:value={query}
				oninput={onType}
				onkeydown={onKeys}
				onpaste={(e) => onlink(e.clipboardData?.getData('text') ?? '') && e.preventDefault()}
			/>
		</div>
	{/if}

	{#if failed}
		<p class="shrink-0 truncate px-2 text-xs text-destructive" role="alert">{failed}</p>
	{/if}

	<div bind:this={pane} class="rows flex min-h-0 flex-1 flex-col overflow-x-hidden overflow-y-auto">
		{#if tab === 'search'}
			{#if loading}
				{#each { length: 4 }, i (i)}
					<div class="flex h-10 shrink-0 items-center gap-2.5 px-2" aria-hidden="true">
						<Skeleton class="size-7 shrink-0 rounded-md" />
						<div class="min-w-0 flex-1">
							<Skeleton class="h-2.5 w-40 rounded" />
							<Skeleton class="mt-1.5 h-2 w-24 rounded" />
						</div>
					</div>
				{/each}
				<span class="sr-only" role="status">{t('common.searching')}</span>
			{:else if query.trim().length >= 2 && (full ? !full.length : !suggest.items.length && !suggest.queries.length)}
				<p class={note}>{t('common.no_results', { query: query.trim() })}</p>
			{/if}
			{#each rows as r, i (i)}
				{@render found(r)}
			{/each}
		{:else if tab === 'library'}
			{#if !library}
				<p class={note}>{t('common.loading')}</p>
			{:else}
				{#each library as item (item.id)}
					<div class="flex shrink-0 items-center">
						<button class="{row} min-w-0 flex-1" onclick={() => playList(item)} disabled={!!busy} aria-busy={busy === item.id}>
							{@render art(item.thumbnail)}
							{@render lines(item.title, busy === item.id ? t('common.loading') : (item.subtitle ?? ''), playback.queue.sourceId === item.id)}
						</button>
						<!-- Behind what is playing: the next task in the line-up. -->
						<button class={small} disabled={queueing} onclick={() => lineUp(item)} title={t('island_tasks.line_up')} aria-label="{t('island_tasks.line_up')}: {item.title}">
							<HugeiconsIcon icon={Queue01Icon} class="size-3.5" />
						</button>
					</div>
				{:else}
					<p class={note}>{t('library.no_playlists_hint')}</p>
				{/each}
			{/if}
		{:else if tab === 'queue'}
			{#each next as { item, index } (item.video_id + index)}
				<button class={row} onclick={() => (api.playIndex(index), onclose())} title="{item.title} · {item.artists}">
					{@render art(item.thumbnail)}
					{@render lines(item.title, item.artists, false)}
				</button>
			{:else}
				<p class={note}>{t('player.empty_queue')}</p>
			{/each}
		{:else if tab === 'tasks'}
			<IslandTasks />
		{:else if !providers}
			<p class={note}>{t('common.loading')}</p>
		{:else}
			{@render source(null, t('lyrics.automatic'), shown && !shown.pinned ? shown.source : '', !shown?.pinned)}
			{#each providers as p (p.id)}
				{@render source(p.id, p.name, shown?.provider === p.id ? t('player.lyrics') : '', shown?.provider === p.id)}
			{/each}
		{/if}
	</div>
	</div>
	{/key}
</div>

<style>
	/* The picked piece overshoots a little and settles. */
	.tabs :global(.slide-mark) {
		transition-timing-function: var(--ease-spring);
	}
	/* The rows of a tab arrive one after another, from the side of the tab picked. */
	.rows > :global(*) {
		animation: row-in var(--dur-enter) var(--ease-spring) backwards;
		animation-delay: 150ms;
	}
	.rows > :global(:nth-child(1)) {
		animation-delay: 0ms;
	}
	.rows > :global(:nth-child(2)) {
		animation-delay: 30ms;
	}
	.rows > :global(:nth-child(3)) {
		animation-delay: 60ms;
	}
	.rows > :global(:nth-child(4)) {
		animation-delay: 90ms;
	}
	.rows > :global(:nth-child(5)) {
		animation-delay: 120ms;
	}
	@keyframes row-in {
		from {
			opacity: 0;
			translate: calc(var(--from, 1) * 36px) 0;
			scale: 0.94;
			filter: blur(4px);
		}
	}
</style>
