<script lang="ts">
	// What the mini player's island opens downwards: search, the library, what is next and where the
	// lyrics come from. Playlists go straight to `api.playPlaylist`, never `playItem`: that one saves
	// this window's stale copy of pins and recent searches over the main window's.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowUp01Icon, Tick02Icon } from '@hugeicons/core-free-icons';
	import * as api from '$lib/api';
	import type { BrowseItem, SongItem } from '$lib/api';
	import { playback } from '$lib/player/player.svelte';
	import { durationSecs, nowLyrics, setNowLyrics } from '$lib/lyrics/nowlyrics.svelte';
	import { annotate } from '$lib/plugins/plugins.svelte';
	import { slideMark } from '$lib/motion/slidemark';
	import { thumb } from '$lib/library/thumb';
	import { t } from '$lib/i18n.svelte';

	const TABS = [
		['search', 'common.search'],
		['library', 'nav.library'],
		['queue', 'player.queue'],
		['lyrics', 'player.lyrics']
	] as const;
	type Tab = (typeof TABS)[number][0];

	let { tab = $bindable(), onclose }: { tab: Tab; onclose: () => void } = $props();

	let query = $state('');
	let songs = $state<SongItem[]>([]);
	let searched = $state(''); // the query `songs` answers
	let failed = $state('');
	let library = $state<BrowseItem[] | null>(null);
	let providers = $state<api.LyricsProvider[] | null>(null);
	let busy = $state('');
	$effect(() => {
		tab;
		failed = '';
	});

	let timer: ReturnType<typeof setTimeout>;
	function ask() {
		clearTimeout(timer);
		failed = '';
		const q = query.trim();
		if (!q) {
			songs = [];
			searched = '';
			return;
		}
		timer = setTimeout(async () => {
			const found = await api
				.search(q)
				.catch(() => api.searchOffline(q))
				.catch((e) => {
					failed = String(e);
					return [];
				});
			// An answer to an older query is dropped.
			if (q !== query.trim()) return;
			songs = found.slice(0, 20);
			searched = q;
		}, 300);
	}

	$effect(() => {
		if (tab !== 'library' || library) return;
		Promise.all([
			api.getLibrary().catch(() => api.getLocalPlaylists()),
			api.getLibraryAlbums().catch(() => [])
		])
			.then(([lists, albums]) => (library = [...lists, ...albums].filter((i) => i.kind === 'playlist' || i.kind === 'album')))
			.catch((e) => {
				library = [];
				failed = String(e);
			});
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

	function playSongRow(song: SongItem) {
		api.play(song).catch(() => {});
		onclose();
	}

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
		'flex h-10 w-full shrink-0 cursor-pointer items-center gap-2.5 rounded-xl px-2 text-start transition-colors hover:bg-foreground/8 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-wait';
	const note = 'px-2 py-1.5 text-xs text-muted-foreground';
	const focusNow = (node: HTMLInputElement) => node.focus();
</script>

{#snippet lines(title: string, sub: string, on: boolean)}
	<span class="min-w-0 flex-1">
		<span class="block truncate text-xs leading-4 font-medium {on ? 'text-primary' : ''}">{title}</span>
		<span class="block truncate text-[0.6875rem] leading-4 text-muted-foreground">{sub}</span>
	</span>
{/snippet}

{#snippet art(url: string | null | undefined)}
	<span class="size-7 shrink-0 overflow-hidden rounded-md bg-muted">
		{#if url}<img src={thumb(url, 64)} alt="" class="size-full object-cover" />{/if}
	</span>
{/snippet}

{#snippet source(id: string | null, name: string, sub: string, on: boolean)}
	<button class={row} onclick={() => pick(id)} disabled={!!busy} aria-pressed={on}>
		{@render lines(name, busy === (id ?? 'auto') ? t('common.loading') : sub, on)}
		{#if on}<HugeiconsIcon icon={Tick02Icon} class="size-4 shrink-0 text-primary" />{/if}
	</button>
{/snippet}

<!-- The wheel over the island is the volume; over the panel it scrolls. -->
<div class="flex min-h-0 flex-1 flex-col gap-1.5 px-1.5 pb-1.5" onwheel={(e) => e.stopPropagation()}>
	<div class="flex shrink-0 items-center gap-1">
		<div use:slideMark role="tablist" class="flex min-w-0 items-center gap-0.5" style="--mark-bg:color-mix(in oklab, var(--foreground) 14%, transparent)">
			{#each TABS as [id, label] (id)}
				<button
					role="tab"
					aria-selected={tab === id}
					class="h-7 min-w-0 cursor-pointer truncate rounded-full px-3 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring {tab === id
						? 'text-foreground'
						: 'text-muted-foreground hover:text-foreground'}"
					onclick={() => (tab = id)}
				>
					{t(label)}
				</button>
			{/each}
		</div>
		<button
			class="ms-auto flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
			onclick={onclose}
			aria-label={t('common.close')}
			title={t('common.close')}
		>
			<HugeiconsIcon icon={ArrowUp01Icon} class="size-4" />
		</button>
	</div>

	{#if tab === 'search'}
		<input
			use:focusNow
			type="text"
			class="h-8 shrink-0 select-text rounded-full bg-foreground/8 px-3.5 text-xs outline-none placeholder:text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring"
			placeholder={t('common.search_placeholder')}
			aria-label={t('common.search')}
			bind:value={query}
			oninput={ask}
			onkeydown={(e) => e.key === 'Enter' && songs[0] && searched === query.trim() && playSongRow(songs[0])}
		/>
	{/if}

	{#if failed}
		<p class="shrink-0 truncate px-2 text-xs text-destructive" role="alert">{failed}</p>
	{/if}

	<div class="flex min-h-0 flex-1 flex-col overflow-y-auto">
		{#if tab === 'search'}
			{#if query.trim() && searched !== query.trim()}
				<p class={note}>{t('common.searching')}</p>
			{:else if searched && !songs.length}
				<p class={note}>{t('common.no_results', { query: searched })}</p>
			{/if}
			{#each songs as song, i (song.video_id + i)}
				<button class={row} onclick={() => playSongRow(song)} title="{song.title} · {song.artists}">
					{@render art(song.thumbnail)}
					{@render lines(song.title, song.artists, false)}
				</button>
			{/each}
		{:else if tab === 'library'}
			{#if !library}
				<p class={note}>{t('common.loading')}</p>
			{:else}
				{#each library as item (item.id)}
					<button class={row} onclick={() => playList(item)} disabled={!!busy} aria-busy={busy === item.id}>
						{@render art(item.thumbnail)}
						{@render lines(item.title, busy === item.id ? t('common.loading') : (item.subtitle ?? ''), playback.queue.sourceId === item.id)}
					</button>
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
		{:else if !providers}
			<p class={note}>{t('common.loading')}</p>
		{:else}
			{@render source(null, t('lyrics.automatic'), shown && !shown.pinned ? shown.source : '', !shown?.pinned)}
			{#each providers as p (p.id)}
				{@render source(p.id, p.name, '', !!shown?.pinned && shown.provider === p.id)}
			{/each}
		{/if}
	</div>
</div>
