<script lang="ts">
	import { fromAction } from 'svelte/attachments';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { scrollReveal } from '$lib/motion/scrollreveal';
	import { onMount, untrack } from 'svelte';
	import { fade } from 'svelte/transition';
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		ArrowUpBigIcon,
		DashboardSquareEditIcon,
		MusicNote01Icon,
		ViewOffSlashIcon
	} from '@hugeicons/core-free-icons';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import LimusicLoader from '$lib/components/shell/LimusicLoader.svelte';
	import { Button } from '$lib/components/ui/button';
	import MediaCardSkeleton from '$lib/components/library/MediaCardSkeleton.svelte';
	import ErrorState from '$lib/components/shell/ErrorState.svelte';
	import HomeHero from '$lib/components/library/HomeHero.svelte';
	import Shortcuts from '$lib/components/library/Shortcuts.svelte';
	import RecentRail from '$lib/components/library/RecentRail.svelte';
	import Shelf from '$lib/components/library/Shelf.svelte';
	import ForgottenFavourites from '$lib/components/library/ForgottenFavourites.svelte';
	import FamiliarArtists from '$lib/components/library/FamiliarArtists.svelte';
	import LiveNow from '$lib/components/library/LiveNow.svelte';
	import HourShelf from '$lib/components/library/HourShelf.svelte';
	import HomeLayoutDialog from '$lib/components/library/HomeLayoutDialog.svelte';
	import RecapPopup from '$lib/components/dialogs/RecapPopup.svelte';
	import TrackRowSkeleton from '$lib/components/library/TrackRowSkeleton.svelte';
	import * as api from '$lib/api';
	import type { BrowseItem, HomeChip, HomePage, HomeSection } from '$lib/api';
	import {
		auth,
		library,
		adoptHomeKinds,
		personal,
		playback,
		seedOnRepeatPick,
		toast
	} from '$lib/player/player.svelte';
	import { t } from '$lib/i18n.svelte';
	import {
		HOME_KINDS,
		arrangeSections,
		freshen,
		hiddenSections,
		interleave,
		recentItems
	} from '$lib/library/personal';
	import { getCached, putCached } from '$lib/library/pagecache';
	import { slideMark } from '$lib/motion/slidemark';
	import { stickWatch } from '$lib/system/stickwatch';

	const FORGOTTEN_KEY = 'home:forgotten';

	let home = $state<HomePage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let chips = $state<HomeChip[]>([]);
	let feedEl = $state<HTMLElement>();
	let shownChip = 0;
	$effect(() => {
		home;
		const at = chips.findIndex((c) => c.params === selected) + 1;
		if (!feedEl || loading || at === shownChip) return;
		const from = at > shownChip ? 48 : -48;
		shownChip = at;
		const ms = motionMs(380);
		if (ms)
			feedEl.animate([{ opacity: 0, translate: `${from}px 0` }, { opacity: 1, translate: '0 0' }], {
				duration: ms,
				easing: 'cubic-bezier(0.2, 0, 0, 1)'
			});
	});
	let selected = $state<string | null>(null);
	let loadingMore = $state(false);
	let moreError = $state(false);
	const pinned = $derived(new Set(personal.picks.map((p) => p.id)));
	const recent = $derived(
		recentItems(personal, 100)
			.filter((r) => !pinned.has(r.id))
			.slice(0, 9)
			.map((r) => freshen(r, r.kind === 'artist' ? [...library.artists, ...library.subscriptions] : r.kind === 'album' ? library.albums : library.items))
	);

	const chipClass = (active: boolean) =>
		`flex h-9 shrink-0 cursor-pointer items-center rounded-full px-3.5 text-sm font-medium transition-colors ${
			active
				? 'font-semibold text-foreground'
				: 'bg-foreground/[0.08] text-foreground/90 hover:bg-foreground/[0.14] hover:text-foreground'
		}`;

	const showChips = $derived(chips.length > 0 && (personal.home.chips || !!selected));
	const chipRow = $derived(showChips || (loading && personal.home.chips));
	let stuck = $state(false);
	const watchStick = stickWatch((v) => (stuck = v));

	const isForgotten = (s: HomeSection) =>
		s.kind === 'forgotten' && s.items.some((i) => i.kind === 'song');
	let forgotten = $state<HomeSection | null>(null);
	let seeking = $state(false);
	const homeKinds = new Set<string>(HOME_KINDS);
	const feed = $derived(home?.sections.filter((s) => !isForgotten(s)) ?? []);

	const SHORTCUTS = '@shortcuts';
	const RECENT = '@recent';
	const FAMILIAR = '@familiar';
	const LIVE = '@live';
	const FORGOTTEN = '@forgotten';
	const HOUR = '@hour';
	type Block =
		| { id: string; key: string; title: string; shelf?: undefined }
		| { id: string; key: string; title: string; shelf: HomeSection };
	let editing = $state(false);
	const hidden = $derived(hiddenSections(personal));
	const local = $derived<Block[]>([
		{ id: SHORTCUTS, key: SHORTCUTS, title: t('home.shortcuts') },
		{ id: HOUR, key: HOUR, title: t('home.hour_songs') },
		{ id: RECENT, key: RECENT, title: t('home.jump_back_in') },
		{ id: FAMILIAR, key: FAMILIAR, title: t('home.familiar_artists') },
		{ id: FORGOTTEN, key: FORGOTTEN, title: t('home.forgotten_favourites') }
	]);
	const live = $derived<Block>({ id: LIVE, key: LIVE, title: t('home.live_now') });
	const blocks = $derived.by(() => {
		const shelves: Block[] = feed.map((s, i) => ({
			id: `${i}:${s.title}`,
			key: s.kind ?? s.title,
			title: s.kind === 'quick_picks' && !selected ? t('home.kinds.quick_picks') : s.title,
			shelf: s
		}));
		return selected ? shelves : arrangeSections([...local, ...shelves, live], personal);
	});
	const visible = $derived(selected ? blocks : blocks.filter((b) => !hidden.has(b.key)));
	const paired = $derived.by(() => {
		const a = visible.findIndex((b) => b.key === SHORTCUTS);
		const b = visible.findIndex((b) => b.key === RECENT);
		const near = b - a === 1 || (b - a === 2 && visible[a + 1].key === HOUR);
		const few = personal.picks.length <= 2 && recent.length > 0 && recent.length <= 4;
		return a >= 0 && near && few;
	});
	const known = $derived.by(() => {
		const rows = new Map<string, { key: string; title: string }>();
		for (const b of local) rows.set(b.key, b);
		for (const k of HOME_KINDS) rows.set(k, { key: k, title: t(`home.kinds.${k}`) });
		if (!selected) for (const b of blocks) if (!rows.has(b.key)) rows.set(b.key, b);
		rows.set(LIVE, live);
		return arrangeSections([...rows.values()], personal);
	});

	$effect(() => {
		const sections = !selected && home?.sections;
		if (sections && sections.length) untrack(() => adoptHomeKinds(sections));
	});

	function noteForgotten() {
		const found = home?.sections.find(isForgotten);
		if (found) {
			forgotten = found;
			putCached(FORGOTTEN_KEY, found);
		}
		return !!found;
	}

	const wantForgotten = () => !forgotten && !hidden.has(FORGOTTEN);

	function missingRanked() {
		const order = personal.home.order;
		if (!order.length) return false;
		const rank = new Map(order.map((k, i) => [k, i]));
		const here = new Set([SHORTCUTS, HOUR, RECENT, FAMILIAR, LIVE, FORGOTTEN, ...feed.map((s) => s.kind)]);
		let deepest = -1;
		for (const [k, r] of rank) if (here.has(k) && r > deepest) deepest = r;
		for (const [k, r] of rank)
			if (r < deepest && homeKinds.has(k) && !here.has(k) && !hidden.has(k)) return true;
		return false;
	}

	async function seekForgotten(params: string | null) {
		if (params) return;
		seeking = true;
		try {
			for (let i = 0; i < 6; i++) {
				if (moreError || loadingMore) return;
				if (!wantForgotten() && !missingRanked()) return;
				if (selected !== params || !home?.continuation) return;
				await loadMore();
			}
		} finally {
			seeking = false;
		}
	}

	function showMore(section: { title: string; moreBrowseId?: string; moreParams?: string }) {
		const q = new URLSearchParams({ id: section.moreBrowseId!, title: section.title });
		if (section.moreParams) q.set('params', section.moreParams);
		goto(`/list?${q.toString()}`);
	}

	const homeKey = () => (selected ? `home:${selected}` : 'home');

	async function load(params: string | null = selected) {
		selected = params;
		const key = homeKey();
		const hit = getCached<HomePage>(key);
		forgotten = params ? null : getCached<HomeSection>(FORGOTTEN_KEY);
		error = null;
		if (hit) {
			home = hit;
			loading = false;
			noteForgotten();
			cater(hit, params);
			return;
		}
		loading = true;
		error = null;
		try {
			const fresh = await api.getHome(params ?? undefined);
			if (selected !== params) return;
			home = fresh;
			putCached(key, fresh);
			noteForgotten();
			cater(fresh, params);
			seekForgotten(params);
		} catch (e) {
			if (selected === params) error = String(e);
		} finally {
			if (selected === params) loading = false;
		}
	}

	async function loadMore() {
		const token = home?.continuation;
		if (!token || loadingMore) return;
		loadingMore = true;
		moreError = false;
		const params = selected;
		try {
			const more = await api.getHomeMore(token);
			if (selected !== params || home?.continuation !== token) return;
			home = {
				...home!,
				sections: [...home!.sections, ...more.sections],
				continuation: more.sections.length ? more.continuation : undefined
			};
			putCached(homeKey(), home);
			noteForgotten();
		} catch (e) {
			moreError = true;
			toast.error(t('toasts.could_not_load_more'));
		} finally {
			loadingMore = false;
		}
	}

	let scroller = $state<HTMLElement | null>(null);
	let scrolled = $state(false);
	let recapPopup = $state(false);
	function watchScroll(node: HTMLElement) {
		const el = node.closest('main');
		if (!el) return;
		scroller = el;
		const io = new IntersectionObserver(([e]) => (scrolled = !e.isIntersecting), { root: el });
		io.observe(node);
		return () => io.disconnect();
	}

	function sentinel(node: HTMLElement) {
		const io = new IntersectionObserver(([e]) => e.isIntersecting && loadMore(), {
			rootMargin: '400px 0px'
		});
		io.observe(node);
		return () => io.disconnect();
	}

	async function cater(page: HomePage, params: string | null) {
		if (params) return;
		if (!page.sections.some((s) => s.kind === 'community')) return;
		const artists = (await api.topArtists(3).catch(() => [])).map((a) => a.name);
		if (!artists.length) return;
		const key = `community:${artists.join('|')}`;
		let items = getCached<BrowseItem[]>(key);
		if (!items) {
			const lists = await Promise.all(
				artists.map((a) => api.searchCards(a, 'playlists').catch(() => [] as BrowseItem[]))
			);
			items = interleave(lists, 20);
			if (!items.length) return;
			putCached(key, items);
		}
		if (selected !== params) return;
		const idx = home?.sections.findIndex((s) => s.kind === 'community') ?? -1;
		if (idx < 0) return;
		home = { ...home!, sections: home!.sections.map((s, i) => (i === idx ? { ...s, items } : s)) };
	}

	$effect(() => {
		if (home?.chips?.length) chips = home.chips;
	});

	onMount(() => load(null));

	$effect(() => {
		playback.now?.videoId;
		seedOnRepeatPick();
	});
</script>

<div class="relative isolate">
	<div class="pointer-events-none absolute inset-x-0 top-0 h-[400px]" {@attach watchScroll}></div>
	<HomeHero />
	<div class="h-px" {@attach watchStick}></div>
	<div class="sticky top-0 z-20 flex items-start gap-2 px-6 py-2.5 will-change-transform">
		<div
			class="float-bar pointer-events-none absolute inset-x-3 top-0 bottom-1 -z-10 transition-opacity duration-100 {stuck
				? 'opacity-100'
				: 'opacity-0'}"
		></div>
		<div class="min-w-0 flex-1">
			{#if showChips}
				<div {@attach fromAction(slideMark, () => ({ pull: false }))} class="[--mark-bg:color-mix(in_oklab,var(--foreground)_16%,transparent)] rail -my-2 flex gap-2 overflow-x-auto py-2">
					<button onclick={() => load(null)} aria-pressed={!selected} class={chipClass(!selected)}>{t('common.all')}</button>
					{#each chips as chip (chip.params)}
						<button
							onclick={() => load(selected === chip.params ? null : chip.params)}
							aria-pressed={selected === chip.params}
							class={chipClass(selected === chip.params)}
						>
							{chip.title}
						</button>
					{/each}
				</div>
			{:else if loading && personal.home.chips}
				<div class="flex gap-2 overflow-hidden" aria-hidden="true">
					{#each ['w-10', 'w-16', 'w-20', 'w-14', 'w-24', 'w-16'] as w, i (i)}
						<Skeleton class="h-8 shrink-0 rounded-full {w}" />
					{/each}
				</div>
			{/if}
		</div>
		<button
			onclick={() => (editing = true)}
			title={chipRow ? t('home.edit_home') : undefined}
			aria-label={chipRow ? t('home.edit_home') : undefined}
			class="flex h-9 shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-full bg-foreground/8 text-muted-foreground transition-colors hover:bg-foreground/12 hover:text-foreground {chipRow
				? 'w-9'
				: 'pl-3 pr-3.5 text-sm font-medium'}"
		>
			<HugeiconsIcon icon={DashboardSquareEditIcon} class="h-5 w-5" />
			{#if !chipRow}{t('home.edit_home')}{/if}
		</button>
	</div>
	<div class="px-6 pb-8 pt-4">
		{#snippet shelfSkeletons(n: number)}
			{#each Array(n) as _, s (s)}
				<section aria-hidden="true">
					<Skeleton class="mb-4 h-6 w-44 rounded" />
					<div class="flex gap-2 overflow-hidden pb-2">
						{#each Array(6) as _, i (i)}
							<div class="w-40 shrink-0"><MediaCardSkeleton /></div>
						{/each}
					</div>
				</section>
			{/each}
		{/snippet}
		<div bind:this={feedEl} {@attach fromAction(scrollReveal)} class="content-in flex flex-col gap-12">
			{#each visible as block (block.id)}
				{#if block.shelf && block.shelf.kind === 'quick_picks' && block.shelf.items.every((i) => i.kind === 'song')}
					<ForgottenFavourites
						section={{ ...block.shelf, title: block.title }}
						onMore={block.shelf.moreBrowseId ? () => showMore(block.shelf!) : undefined}
					/>
				{:else if block.shelf}
					<Shelf
						title={block.title}
						items={block.shelf.items}
						queueAll={false}
						size={personal.home.cards}
						community={block.shelf.kind === 'community'}
						onMore={block.shelf.moreBrowseId ? () => showMore(block.shelf!) : undefined}
					/>
				{:else if block.key === SHORTCUTS && paired}
					<div class="@container">
						<div class="grid gap-x-6 gap-y-12 @2xl:grid-cols-2">
							<Shortcuts />
							<RecentRail items={recent} single />
						</div>
					</div>
				{:else if block.key === SHORTCUTS}
					<Shortcuts />
				{:else if block.key === HOUR}
					<HourShelf />
				{:else if block.key === RECENT}
					{#if recent.length && !paired}<RecentRail items={recent} />{/if}
				{:else if block.key === FAMILIAR}
					<FamiliarArtists />
				{:else if block.key === LIVE}
					<LiveNow />
				{:else if forgotten}
					<ForgottenFavourites
						section={forgotten}
						onMore={forgotten.moreBrowseId ? () => showMore(forgotten!) : undefined}
					/>
				{:else if seeking}
					<div aria-hidden="true">
						<Skeleton class="mb-4 h-6 w-52 rounded" />
						<div class="columns-1 gap-x-6 md:columns-2 xl:columns-3">
							{#each Array(15) as _, i (i)}
								<div class="break-inside-avoid"><TrackRowSkeleton /></div>
							{/each}
						</div>
					</div>
				{/if}
			{/each}
			{#if !selected && !visible.length && home?.sections.length && !loading && !loadingMore && !seeking}
				<div class="flex flex-col items-center gap-3 py-20 text-center">
					<HugeiconsIcon icon={ViewOffSlashIcon} class="h-8 w-8 text-muted-foreground/40" />
					<p class="max-w-sm text-sm text-muted-foreground">{t('home.all_hidden')}</p>
					<Button variant="outline" size="sm" onclick={() => (editing = true)}>
						{t('home.edit_home')}
					</Button>
				</div>
			{/if}
			{#if loading}
				{@render shelfSkeletons(3)}
			{:else if error}
				<ErrorState message={error} onRetry={() => load(selected)} />
			{:else if !home?.sections.length}
				<div class="flex flex-col items-center gap-3 py-20 text-center">
					<HugeiconsIcon icon={MusicNote01Icon} class="h-8 w-8 text-muted-foreground/40" />
					<p class="max-w-sm text-sm text-muted-foreground">
						{auth.account?.signedIn
							? t('home.feed_empty')
							: t('home.signed_out_hint')}
					</p>
					{#if auth.account?.signedIn}
						<Button variant="outline" size="sm" onclick={() => load(selected)}>{t('common.try_again')}</Button>
					{:else}
						<Button size="sm" onclick={() => api.loginWebview()}>{t('common.sign_in_google')}</Button>
					{/if}
				</div>
			{:else if home.continuation}
				{#if moreError}
					<div class="p-3 text-center">
						<Button variant="outline" size="sm" onclick={loadMore} disabled={loadingMore}>
							{loadingMore ? t('common.loading') : t('common.try_again')}
						</Button>
					</div>
				{:else}
					<div class="flex flex-col gap-12" aria-busy={loadingMore}>
						{#key home.sections.length}<div {@attach sentinel}></div>{/key}
						{#if loadingMore}<div class="flex justify-center py-10"><LimusicLoader /></div>{/if}
					</div>
				{/if}
			{/if}
		</div>
	</div>
</div>

<RecapPopup bind:open={recapPopup} />

{#if scrolled && !recapPopup}
	<!-- Player kini di Stage kiri (bukan bar bawah), jadi posisi tombol selalu rapi di bottom-6. -->
	<button
		transition:fade={{ duration: motionMs(150) }}
		onclick={() => scroller?.scrollTo({ top: 0, behavior: 'smooth' })}
		aria-label={t('a11y.back_to_top')}
		title={t('a11y.back_to_top')}
		class="fixed right-6 bottom-6 z-10 flex h-11 w-11 cursor-pointer items-center justify-center rounded-full border bg-card text-foreground shadow-lg transition-transform active:scale-95"
	>
		<HugeiconsIcon icon={ArrowUpBigIcon} class="h-5 w-5" />
	</button>
{/if}

<HomeLayoutDialog bind:open={editing} sections={known} />