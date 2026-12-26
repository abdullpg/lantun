<script lang="ts">
	// A "From the community" playlist card: cover, title, one line of facts, one small play button.
	// The tracks live behind the card (open it, or the ⋯ menu): three rows and two buttons in a boxed
	// card made it twice as tall as its neighbours and read as a widget, not part of the feed. Wider
	// than a MediaCard, so the shelf stretches these instead of packing more of them per row (see
	// Shelf's `community` prop).
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { PlayIcon } from '@hugeicons/core-free-icons';
	import LogoMark from '../shell/LogoMark.svelte';
	import LimusicLoader from '../shell/LimusicLoader.svelte';
	import * as api from '$lib/api';
	import type { BrowseItem, PlaylistPage } from '$lib/api';
	import { thumb } from '$lib/library/thumb';
	import { getCached, putCached } from '$lib/library/pagecache';
	import { playFrom, toast, touchPick } from '$lib/player/player.svelte';
	import ItemMenu from './ItemMenu.svelte';
	import { t } from '$lib/i18n.svelte';

	let { item }: { item: BrowseItem } = $props();

	// A community playlist's "cover" is usually just the creator's channel avatar — often the
	// generated first-letter tile. Those are served from yt3.*; a real playlist cover is an
	// i.ytimg video thumb or lh3 playlist art. When it's an avatar, build the cover from the
	// tracks' own artwork instead (2×2, like every other multi-track cover in the app).
	const avatar = $derived(/\/\/yt3\./.test(item.thumbnail ?? ''));

	let pl = $state<PlaylistPage | null>(null);
	let root = $state<HTMLElement | null>(null);
	let busy = $state(false); // in-flight guard for the fetch-then-act buttons

	// Same key the playlist page uses — a card that loaded makes opening it instant, and vice versa.
	const key = $derived(`playlist:${item.id}`);

	async function load(): Promise<PlaylistPage> {
		if (pl) return pl;
		const hit = getCached<PlaylistPage>(key);
		if (hit) return (pl = hit);
		const fresh = await api.getPlaylist(item.id);
		putCached(key, fresh);
		return (pl = fresh);
	}

	// Every card is one browse call, and a shelf holds 20 — only spend it once the card is on screen
	// long enough to settle. A fast swipe used to fire dozens of fetches while the shelf was still
	// moving, which is what made the community row feel sticky. Defer the request a little so the
	// scroll stays smooth while the user is still moving, and cancel it when the card leaves again.
	// `loading` also gates the placeholder pulse below: a card that has never been scrolled to is
	// not loading anything, and an infinite animation on it runs for the whole session.
	let loading = $state(false);
	let loadedOnce = $state(false);
	let pendingTimer: number | undefined = undefined;
	$effect(() => {
		if (!root || loadedOnce || loading) return;
		const io = new IntersectionObserver((entries) => {
			if (!entries.some((e) => e.isIntersecting)) {
				if (pendingTimer !== undefined) {
					window.clearTimeout(pendingTimer);
					pendingTimer = undefined;
				}
				return;
			}
			if (pendingTimer !== undefined) return;
			pendingTimer = window.setTimeout(() => {
				pendingTimer = undefined;
				if (loadedOnce || loading || !root) return;
				loading = true;
				load()
					.catch(() => {}) // best-effort: a card without its tracks still opens and plays
					.finally(() => {
						loading = false;
						loadedOnce = true;
					});
			}, 120);
		});
		io.observe(root);
		return () => {
			if (pendingTimer !== undefined) {
				window.clearTimeout(pendingTimer);
				pendingTimer = undefined;
			}
			io.disconnect();
		};
	});

	// Distinct covers only: playlists of art tracks repeat one album's artwork, and a mosaic of four
	// identical tiles looks broken. Under four, a single track cover still beats a letter avatar.
	const covers = $derived([
		...new Set((pl?.items ?? []).map((s) => s.thumbnail).filter((t): t is string => !!t))
	]);
	const mosaic = $derived(avatar && covers.length >= 4 ? covers.slice(0, 4) : []);
	const cover = $derived(avatar ? covers[0] ?? item.thumbnail : item.thumbnail);
	// The playlist header's own subtitle is "31K views • 46 tracks • 3 hours, 11 minutes"; the card's
	// subtitle already says "Creator • 31K views", so drop the duplicated views run.
	const stats = $derived(pl?.subtitle?.replace(/^[^•]*views\s*•\s*/i, '') ?? '');

	function open() {
		touchPick(item.id);
		goto(`/playlist/${encodeURIComponent(item.id)}`);
	}

	async function act(run: (p: PlaylistPage) => void) {
		if (busy) return;
		busy = true;
		try {
			run(await load());
		} catch {
			toast.error(t('toasts.could_not_load_playlist'));
		} finally {
			busy = false;
		}
	}
</script>

<div
	bind:this={root}
	data-card data-ctx
	class="group relative flex h-full min-w-0 flex-col gap-2 rounded-2xl p-2.5 transition-colors hover:bg-foreground/[0.06]"
>
	<ItemMenu
		{item}
		triggerClass="absolute right-3 top-3 z-10 flex h-8 w-8 items-center justify-center rounded-full card-glass text-white opacity-0 transition focus-visible:shown group-hover:shown cursor-pointer"
	/>
	<!-- A div, not a button: `ctxHost` treats a nested <button> as its own thing and would leave the
	     card's whole cover-and-title block without a right-click menu. -->
	<div
		class="block w-full min-w-0 cursor-pointer"
		role="button"
		tabindex="0"
		onclick={open}
		onkeydown={(e) => {
			if (e.target !== e.currentTarget) return;
			if (e.key === 'Enter' || e.key === ' ') {
				e.preventDefault();
				open();
			}
		}}
		title={item.title}
	>
		<!-- No shadow at rest, and none faded in on hover: transitioning shadow-sm to shadow-lg makes
		     WebKit compute a different gaussian blur every frame, for every card in the repainted
		     tile. The card's background already answers the hover. -->
		<div
			data-card-art
			class="relative mx-auto aspect-square w-full max-w-44 overflow-hidden rounded-xl bg-muted"
		>
			{#if mosaic.length === 4}
				<div class="grid h-full w-full grid-cols-2 grid-rows-2">
					{#each mosaic as m (m)}
						<img src={thumb(m, 200)} alt="" class="h-full w-full object-cover" loading="lazy" />
					{/each}
				</div>
			{:else if cover}
				<img
					src={thumb(cover, 400)}
					alt=""
					class="h-full w-full object-cover"
					loading="lazy"
				/>
			{:else}
				<div class="flex h-full w-full items-center justify-center text-muted-foreground/20">
					<LogoMark class="size-3/4" />
				</div>
			{/if}
		</div>
		<div class="mt-2 truncate text-center text-sm font-medium">{item.title}</div>
		<!-- One line: the playlist's own facts once they are in, the creator and views until then. -->
		{#if stats || item.subtitle}
			<div class="truncate text-center text-xs text-muted-foreground">{stats || item.subtitle}</div>
		{/if}
	</div>

	<div class="mt-auto flex items-center justify-center pt-1">
		<button
			aria-label={t('a11y.play')}
			disabled={busy}
			class="flex h-8 w-8 cursor-pointer items-center justify-center rounded-full border text-foreground transition-colors hover:bg-foreground/10 hover:text-primary"
			onclick={() => act((p) => playFrom(item, p.items, null, item.id, undefined, p.continuation))}
		>
			{#if busy}
				<LimusicLoader class="size-5" />
			{:else}
				<HugeiconsIcon icon={PlayIcon} class="h-3.5 w-3.5" />
			{/if}
		</button>
	</div>
</div>
