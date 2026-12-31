<script lang="ts">
	// The same search on other services (Deezer and Apple's public catalogues, no account). Each row
	// says where it came from. Playing one plays the app's own match on YouTube Music; the arrow
	// opens the song's page on that service.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { AppleMusicIcon, AudioWave01Icon, ArrowUpRight01Icon, SoundcloudIcon, SpotifyIcon } from '@hugeicons/core-free-icons';
	import SectionHeading from '$lib/components/shell/SectionHeading.svelte';
	import * as api from '$lib/api';
	import type { CatalogHit, SongItem } from '$lib/api';
	import { closest } from '$lib/library/catalog';
	import { playSong, toast } from '$lib/player/player.svelte';
	import { fmtClock } from '$lib/player/clock';
	import { t } from '$lib/i18n.svelte';

	let { query }: { query: string } = $props();

	const SOURCE = {
		deezer: { name: 'Deezer', icon: AudioWave01Icon, tint: 'text-[#a238ff]' },
		apple: { name: 'Apple Music', icon: AppleMusicIcon, tint: 'text-[#fa2d55]' }
	} as const;

	let hits = $state.raw<CatalogHit[]>([]);
	let busy = $state('');
	let loading = $state(false);
	$effect(() => {
		const q = query;
		hits = [];
		loading = !!q;
		if (!q) return;
		api.searchCatalogs(q)
			.then((found) => q === query && (hits = found))
			.catch(() => {}) // the section just doesn't show
			.finally(() => q === query && (loading = false));
	});

	async function play(hit: CatalogHit) {
		if (busy) return;
		busy = hit.url;
		try {
			const found: SongItem[] = await api.search(`${hit.title} ${hit.artists}`, false);
			const song = closest(found, hit.title, hit.duration_secs ?? undefined);
			if (song) playSong(song);
			else toast.error(t('catalog.no_match'));
		} catch (e) {
			toast.error(String(e));
		} finally {
			busy = '';
		}
	}

	const open = (url: string) => api.openExternal(url).catch((e) => toast.error(String(e)));
	const q = $derived(encodeURIComponent(query));
	const small =
		'flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground hover:bg-foreground/10 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
	const chip =
		'flex h-8 cursor-pointer items-center gap-1.5 rounded-full bg-foreground/5 px-3 text-sm font-medium hover:bg-foreground/10 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring';
</script>

<section>
	<SectionHeading title={t('catalog.title')} />
	{#if loading}<p class="p-2 text-sm text-muted-foreground" role="status">{t('common.searching')}</p>{/if}
	{#each hits as hit (hit.source + hit.url)}
		{const from = $derived(SOURCE[hit.source])}
		<div class="flex items-center gap-2 rounded-lg pr-2 hover:bg-foreground/5">
			<button class="flex min-w-0 flex-1 cursor-pointer items-center gap-3 p-2 text-start focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-wait" onclick={() => play(hit)} disabled={!!busy}>
				<span class="relative size-10 shrink-0 rounded-md bg-muted">
					{#if hit.cover}<img src={hit.cover} alt="" loading="lazy" class="size-full rounded-md object-cover" />{/if}
					<span class="absolute -right-1 -bottom-1 flex size-4.5 items-center justify-center rounded-full bg-card {from.tint}" title={from.name}>
						<HugeiconsIcon icon={from.icon} class="size-3" />
					</span>
				</span>
				<span class="min-w-0 flex-1">
					<span class="block truncate text-sm font-medium">{hit.title}</span>
					<span class="block truncate text-xs text-muted-foreground">{busy === hit.url ? t('common.loading') : `${from.name} · ${hit.artists}`}</span>
				</span>
				{#if hit.duration_secs}<span class="shrink-0 text-xs tabular-nums text-muted-foreground">{fmtClock(hit.duration_secs)}</span>{/if}
			</button>
			<button class={small} onclick={() => open(hit.url)} title={t('catalog.open', { name: from.name })} aria-label={t('catalog.open', { name: from.name })}>
				<HugeiconsIcon icon={ArrowUpRight01Icon} class="size-4" />
			</button>
		</div>
	{/each}
	<!-- No public search without an account key for these two: their own search page. -->
	<div class="mt-2 flex flex-wrap gap-2">
		<button class={chip} onclick={() => open(`https://open.spotify.com/search/${q}`)}>
			<HugeiconsIcon icon={SpotifyIcon} class="size-4 text-[#1db954]" />{t('catalog.search_on', { name: 'Spotify' })}
			<HugeiconsIcon icon={ArrowUpRight01Icon} class="size-3.5 text-muted-foreground" />
		</button>
		<button class={chip} onclick={() => open(`https://soundcloud.com/search?q=${q}`)}>
			<HugeiconsIcon icon={SoundcloudIcon} class="size-4 text-[#ff5500]" />{t('catalog.search_on', { name: 'SoundCloud' })}
			<HugeiconsIcon icon={ArrowUpRight01Icon} class="size-3.5 text-muted-foreground" />
		</button>
	</div>
</section>
