<script lang="ts" module>
	import type { Range } from '$lib/library/stats';
	// Kept for the session: whoever checks the month comes back to the month.
	let lastRange: Range = 'month';
</script>

<script lang="ts">
	import { fromAction } from 'svelte/attachments';
	import { Tween } from 'svelte/motion';
	import { cubicOut } from 'svelte/easing';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { scrollReveal } from '$lib/motion/scrollreveal';
	// Listening stats (#396): how much, what and when, from the plays this device has counted. One
	// local query per visit, range switch or new song (`listening_stats` in Rust); the only network
	// is the top artists' photos, through the same cache as the artist pages.
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		ArrowDownRight01Icon,
		ArrowRight01Icon,
		ArrowUpRight01Icon,
		ArrowDown01Icon,
		ArrowUp01Icon,
		Chart02Icon,
		ViewIcon,
		Delete02Icon,
		UserIcon
	} from '@hugeicons/core-free-icons';
	import * as AlertDialog from '$lib/components/ui/alert-dialog';
	import { slideMark } from '$lib/motion/slidemark';
	import { stickWatch } from '$lib/system/stickwatch';
	import { Button } from '$lib/components/ui/button';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import SectionHeading from '$lib/components/shell/SectionHeading.svelte';
	import TrackRow from '$lib/components/library/TrackRow.svelte';
	import MediaCard from '$lib/components/library/MediaCard.svelte';
	import ErrorState from '$lib/components/shell/ErrorState.svelte';
	import ListeningChart from '$lib/components/stats/ListeningChart.svelte';
	import ListeningHours from '$lib/components/stats/ListeningHours.svelte';
	import ListeningDayparts from '$lib/components/stats/ListeningDayparts.svelte';
	import * as api from '$lib/api';
	import type { ListeningStats, TopArtist } from '$lib/api';
	import { artistPage, hrefFor } from '$lib/library/browse';
	import { thumb } from '$lib/library/thumb';
	import { openAddToPlaylist, openPlayer, playback, toast, ui } from '$lib/player/player.svelte';
	import { recapYear, yearWindow } from '$lib/library/recap';
	import {
		RANGES,
		bars as toBars,
		bigDuration,
		busiest,
		change,
		listened,
		rangeStart,
		tagOf,
		type Bar
	} from '$lib/library/stats';
	import { currentLocale, t } from '$lib/i18n.svelte';
	import { link } from '$lib/integrations/link.svelte';
	import * as Popover from '$lib/components/ui/popover';
	import { Switch } from '$lib/components/ui/switch';
	import { setWebPref } from '$lib/system/webprefs';
	import {
		defaultLayout,
		isDefault,
		move,
		parseLayout,
		toggle,
		visible,
		type StatsLayout,
		type StatsSection
	} from '$lib/library/statslayout';

	// Plays from a linked device that shares history count here too, so the line says where.
	const onDevice = $derived(
		link.devices.some((d) => d.share) ? 'stats.on_linked' : 'stats.on_device'
	);

	// The app-wide icon weight (layout.css) since that rule came in. This page set it first, when the
	// thin 1.5 default read faint next to the big numbers and the charts.
	const STROKE = 2;

	let range = $state<Range>(lastRange);

	// Which sections this page shows, and in what order: the reader's own (a web preference).
	let layout = $state<StatsLayout>(parseLayout(typeof localStorage === 'undefined' ? null : localStorage.getItem('stats_layout')));
	const shownSections = $derived(visible(layout));
	const SECTION_TITLE = { activity: 'stats.activity', artists: 'stats.top_artists', albums: 'stats.top_albums', when: 'stats.when' } as const;
	const sectionLabel = (k: StatsSection) =>
		k === 'hours' ? `${t('stats.your_hours')} · ${t('stats.top_songs')}` : t(SECTION_TITLE[k]);
	function arrange(next: StatsLayout) {
		layout = next;
		setWebPref('stats_layout', JSON.stringify(next));
	}
	let stuck = $state(false); // the range row is pinned, and wants a background
	const watchStick = stickWatch((v) => (stuck = v));
	let stats = $state.raw<ListeningStats | null>(null);
	// The range `stats` answers. The tabs move on the click, the numbers when the answer lands, and
	// everything drawn from `stats` reads this one so the two never mix.
	let shown = $state<Range>(lastRange);
	let error = $state<string | null>(null);

	let seq = 0;
	async function load(r: Range) {
		const mine = ++seq;
		try {
			const s = await api.listeningStats(rangeStart(r));
			if (mine !== seq) return; // a newer range or song asked since
			stats = s;
			shown = r;
			error = null;
		} catch (e) {
			if (mine === seq) error = String(e);
		}
	}

	// A song's time heard is settled when the next one starts, so each new song refreshes the page
	// as well as each range switch. The old numbers stay up meanwhile: a local query is quicker than
	// a skeleton would be.
	$effect(() => {
		playback.now?.videoId;
		const r = range;
		lastRange = r;
		untrack(() => load(r));
	});

	const tag = $derived(tagOf(currentLocale.id));
	const num = $derived(new Intl.NumberFormat(tag));
	const percent = $derived(new Intl.NumberFormat(tag, { style: 'percent' }));
	const signed = $derived(
		new Intl.NumberFormat(tag, { style: 'percent', signDisplay: 'exceptZero' })
	);
	const fmt = (opts: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(tag, opts);

	const chart = $derived(stats ? toBars(stats.days, shown) : []);
	const monthly = $derived(chart[0]?.key.length === 7);
	const average = $derived(chart.length ? (stats?.secs ?? 0) / chart.length : 0);
	const peak = $derived(
		chart.reduce<Bar | undefined>((top, b) => (b.secs > (top?.secs ?? 0) ? b : top), undefined)
	);
	const delta = $derived(stats ? change(stats.secs, stats.prevSecs) : null);
	const when = $derived(stats ? busiest(stats.hours) : null);
	// The big numbers count up to their values when a range arrives.
	const grow = new Tween(1, { easing: cubicOut });
	$effect(() => {
		void stats;
		untrack(() => {
			void grow.set(0, { duration: 0 });
			void grow.set(1, { duration: motionMs(800) });
		});
	});
	const up = (n: number) => Math.round(n * grow.current);
	const total = $derived(bigDuration(up(stats?.secs ?? 0), tag));
	// The rows carry our play count where an album page's carry YouTube's.
	const songs = $derived(
		stats?.topSongs.map((s) => ({ ...s.song, play_count: num.format(s.plays) })) ?? []
	);
	const nowId = $derived(playback.now?.videoId);

	// December and January: the year's Recap, once there's a play in it. Its covers are this range's
	// top songs, which is decoration enough without a second query.
	// Read again with every refresh (each new song), so a page left open across 1 December or
	// 1 February gains or loses the banner without a reload.
	const recap = $derived(stats ? recapYear() : null);
	const showRecap = $derived(
		recap !== null && stats?.firstAt != null && stats.firstAt < yearWindow(recap)[1]
	);

	const summary = $derived(
		shown === 'all'
			? t('stats.listened.all', {
					date: fmt({ dateStyle: 'long' }).format(new Date((stats?.firstAt ?? 0) * 1000))
				})
			: t(`stats.listened.${shown}`)
	);


	// Artist photos only live on their pages. Eight at most, asked once each per visit.
	let photos = $state<Record<string, string>>({});
	let failed = $state<Record<string, boolean>>({});
	const asked = new Set<string>();
	$effect(() => {
		for (const { id } of stats?.topArtists ?? []) {
			if (!id?.startsWith('UC') || asked.has(id)) continue;
			asked.add(id);
			artistPage(id).then((p) => {
				const src = p?.avatar ?? p?.thumbnail;
				if (src) photos = { ...photos, [id]: src };
			});
		}
	});

	function play(i: number) {
		openPlayer();
		api.playPlaylist(songs, i, undefined, t('stats.top_songs'));
	}

	const openArtist = (a: TopArtist) =>
		a.id && goto(hrefFor({ kind: 'artist', id: a.id, title: a.name }));

	let confirming = $state(false);
	let clearing = $state(false);
	async function clearHistory() {
		clearing = true;
		try {
			await api.clearListeningHistory();
			confirming = false;
			toast.success(t('stats.cleared'));
			await load(range);
		} catch (e) {
			toast.error(String(e));
		} finally {
			clearing = false;
		}
	}
</script>

<!-- A count, set large and left on the page: no box, no icon. -->
{#snippet tile(label: string, value: string, hint?: string)}
	<div class="min-w-0 border-l border-foreground/10 px-6">
		<div class="font-heading text-[2rem] leading-tight font-semibold tabular-nums">{value}</div>
		<div class="truncate text-sm text-muted-foreground">{label}</div>
		{#if hint}<div class="truncate text-xs text-muted-foreground">{hint}</div>{/if}
	</div>
{/snippet}

{#snippet fact(label: string, value: string, detail?: string)}
	<div class="flex flex-col gap-0.5">
		<span class="text-xs text-muted-foreground">{label}</span>
		<span class="text-sm font-semibold">
			{value}{#if detail}<span class="font-normal text-muted-foreground"> · {detail}</span>{/if}
		</span>
	</div>
{/snippet}

{#snippet avatar(a: TopArtist)}
	<!-- Their photo, else the cover of their most-heard song, else a silhouette. -->
	{const src = $derived([a.id ? photos[a.id] : undefined, a.thumbnail].find((s) => s && !failed[s]))}
	{#if src}
		<img
			src={thumb(src, 400)}
			alt=""
			class="h-full w-full object-cover object-[center_22%]"
			loading="lazy"
			draggable="false"
			onerror={() => (failed = { ...failed, [src]: true })}
		/>
	{:else}
		<div class="flex h-full w-full items-center justify-center text-muted-foreground/50">
			<HugeiconsIcon strokeWidth={STROKE} icon={UserIcon} class="h-1/3 w-1/3" />
		</div>
	{/if}
{/snippet}

<!-- isolate: the header's artwork sits at -z-10 and must stay inside this page (see HomeHero). -->
<div class="relative isolate">
	<header class="relative">
		<h1 class="page-title px-6 pt-6 pb-1">
			{t('stats.title')}
		</h1>
	</header>

	{#if stats?.firstAt}
		<!-- The same row as home's chips: pinned, so the range can be switched from anywhere. -->
		<div class="h-px" {@attach watchStick}></div>
		<div class="sticky top-0 z-20 px-6 py-2.5 will-change-transform lg:-mt-[3.25rem]">
			<div
				class="float-bar pointer-events-none absolute inset-x-3 top-0 bottom-1 -z-10 transition-opacity duration-100 {stuck
					? 'opacity-100'
					: 'opacity-0'}"
			></div>
			<div class="ml-auto flex w-fit max-w-full items-center gap-3">
			<div {@attach fromAction(slideMark)} class="seg rail flex w-fit max-w-full gap-0.5 overflow-x-auto rounded-full bg-[rgb(118_118_128/0.2)] p-0.5 [--mark-bg:var(--background)] dark:[--mark-bg:color-mix(in_oklab,var(--foreground)_18%,transparent)]">
				{#each RANGES as r (r)}
					<button
						type="button"
						onclick={() => (range = r)}
						aria-pressed={range === r}
						class="h-8 shrink-0 cursor-pointer rounded-full px-3.5 text-sm font-medium transition-colors {range === r
							? 'text-foreground'
							: 'text-foreground/70 hover:text-foreground'}"
					>
						{t(`stats.ranges.${r}`)}
					</button>
				{/each}
			</div>
			{#if showRecap}
				<Button class="h-9 shrink-0 cursor-pointer rounded-full bg-foreground px-4 font-semibold text-background hover:bg-foreground/90" onclick={() => (ui.recapOpen = true)}>
					{t('recap.open')} {recap}
				</Button>
			{/if}
			<Popover.Root>
				<Popover.Trigger
					class="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full bg-[rgb(118_118_128/0.2)] text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
					aria-label={t('stats.customize')}
					title={t('stats.customize')}
				>
					<HugeiconsIcon strokeWidth={STROKE} icon={ViewIcon} class="size-4" />
				</Popover.Trigger>
				<Popover.Content align="end" class="w-72 gap-1">
					{#each layout.order as key, i (key)}
						<div class="flex items-center gap-1.5">
							<span class="min-w-0 flex-1 truncate text-sm {layout.hidden.includes(key) ? 'text-muted-foreground' : ''}">{sectionLabel(key)}</span>
							<button type="button" class="flex size-7 cursor-pointer items-center justify-center rounded-md text-muted-foreground hover:text-foreground disabled:pointer-events-none disabled:opacity-30" disabled={i === 0} onclick={() => arrange(move(layout, key, -1))} aria-label={t('stats.move_up')}>
								<HugeiconsIcon strokeWidth={STROKE} icon={ArrowUp01Icon} class="size-4" />
							</button>
							<button type="button" class="flex size-7 cursor-pointer items-center justify-center rounded-md text-muted-foreground hover:text-foreground disabled:pointer-events-none disabled:opacity-30" disabled={i === layout.order.length - 1} onclick={() => arrange(move(layout, key, 1))} aria-label={t('stats.move_down')}>
								<HugeiconsIcon strokeWidth={STROKE} icon={ArrowDown01Icon} class="size-4" />
							</button>
							<Switch size="sm" checked={!layout.hidden.includes(key)} onCheckedChange={() => arrange(toggle(layout, key))} aria-label={sectionLabel(key)} />
						</div>
					{/each}
					{#if !isDefault(layout)}
						<Button variant="ghost" size="sm" class="mt-1 justify-start text-muted-foreground" onclick={() => arrange(defaultLayout())}>{t('stats.reset_layout')}</Button>
					{/if}
				</Popover.Content>
			</Popover.Root>
			</div>
		</div>
	{/if}

	<div>
		{#if stats?.firstAt}
			<div class="content-in flex flex-wrap items-end justify-between gap-6 px-6 pt-4">
			<div>
				<p class="font-heading text-6xl font-bold leading-none tracking-tight tabular-nums sm:text-7xl">
					{#each total as part, i (i)}
						<span>{part.n}</span><span
							class="ml-1 mr-4 text-3xl font-semibold text-muted-foreground last:mr-0 sm:text-4xl"
							>{part.unit}</span
						>
					{/each}
				</p>
				<p class="mt-3 flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-muted-foreground">
					<span>{summary}</span>
					{#if delta !== null && shown !== 'all'}
						<!-- Less listening isn't bad news, so a drop is quiet rather than red. -->
						<span
							class="inline-flex items-center gap-0.5 rounded-full px-2 py-0.5 text-xs font-semibold tabular-nums {delta >=
							0
								? 'bg-primary/10 text-foreground'
								: 'bg-foreground/[0.06] text-foreground/85'}"
						>
							<!-- altIcon/showAlt, not a ternary: `icon` is read once at mount. -->
							<HugeiconsIcon
								icon={ArrowUpRight01Icon}
								strokeWidth={STROKE}
								altIcon={ArrowDownRight01Icon}
								showAlt={delta < 0}
								class="h-3.5 w-3.5"
							/>
							{signed.format(delta / 100)}
						</span>
						<span>{t(`stats.compared.${shown}`)}</span>
					{/if}
				</p>
			</div>
			<div class="flex flex-wrap gap-y-4">
				{@render tile(t('stats.plays'), num.format(up(stats.plays)))}
				{@render tile(
					t('common.songs'),
					num.format(up(stats.songs)),
					shown !== 'all' && stats.newSongs
						? t('stats.new_songs', { count: num.format(stats.newSongs) })
						: undefined
				)}
				{@render tile(t('common.artists'), num.format(up(stats.artists)))}
				{@render tile(
					t('stats.streak'),
					num.format(up(stats.streak)),
					stats.bestStreak > stats.streak
						? t('stats.best_streak', { count: num.format(stats.bestStreak) })
						: undefined
				)}
			</div>
			</div>
		{:else if !stats && !error}
			<div class="px-6 pt-6" aria-hidden="true">
				<Skeleton class="h-16 w-72 rounded-lg" />
				<Skeleton class="mt-4 h-4 w-56 rounded" />
				<div class="mt-8 flex gap-14">
					{#each Array(4) as _, i (i)}<Skeleton class="h-14 w-20 rounded-lg" />{/each}
				</div>
				<Skeleton class="mt-12 h-56 w-full rounded-2xl" />
			</div>
		{/if}
	</div>

	{#if error && !stats}
		<div class="px-6 pt-6"><ErrorState message={error} onRetry={() => load(range)} /></div>
	{:else if stats && !stats.firstAt}
		<!-- Nothing counted yet: say what this page becomes, rather than a wall of zeros. -->
		<div class="content-in flex flex-col items-center gap-3 px-6 py-24 text-center">
			<div class="flex h-16 w-16 items-center justify-center rounded-2xl bg-primary/10 text-primary">
				<HugeiconsIcon strokeWidth={STROKE} icon={Chart02Icon} class="h-8 w-8" />
			</div>
			<h2 class="font-heading text-xl font-bold tracking-tight">{t('stats.empty_title')}</h2>
			<p class="max-w-sm text-sm text-muted-foreground">{t('stats.empty')}</p>
			<p class="max-w-sm text-xs text-muted-foreground">{t(onDevice)}</p>
		</div>
	{:else if stats}
		<div {@attach fromAction(scrollReveal)} class="content-in flex flex-col gap-3 px-6 pb-10 pt-3">
			{#each shownSections as key (key)}
				{#if key === 'activity'}
			<section class="px-1 pt-3">
				<SectionHeading title={t('stats.activity')} />
				<div class="mb-4 flex flex-wrap gap-x-10 gap-y-3">
					{@render fact(
						t(monthly ? 'stats.monthly_average' : 'stats.daily_average'),
						listened(average, tag)
					)}
					{#if peak}
						{@render fact(
							t(monthly ? 'stats.busiest_month' : 'stats.busiest_day'),
							fmt(
								monthly
									? { month: 'long', year: 'numeric' }
									: { weekday: 'short', month: 'short', day: 'numeric' }
							).format(peak.date),
							listened(peak.secs, tag)
						)}
					{/if}
				</div>
				<ListeningChart bars={chart} {monthly} peak={peak?.key} />
				{#if !stats.plays}
					<p class="mt-4 text-sm text-muted-foreground">{t('stats.nothing_in_range')}</p>
				{/if}
			</section>

				{:else if stats.plays}
					{#if key === 'hours'}
				<div class="grid gap-3 lg:grid-cols-[20rem_minmax(0,1fr)]">
					<section class="min-w-0 rounded-2xl bg-card p-5">
						<SectionHeading title={t('stats.your_hours')} />
						<ListeningHours hours={stats.hours} part="clock" />
					</section>
					<section class="min-w-0 rounded-2xl bg-card p-5">
						<SectionHeading title={t('stats.top_songs')} />
						{#each songs as song, i (song.video_id)}
							<TrackRow
								{song}
								index={i}
								showPlayCount
								active={song.video_id === nowId}
								onplay={() => play(i)}
								onAdd={() => openAddToPlaylist(song)}
							/>
						{/each}
					</section>
				</div>

					{:else if key === 'artists'}
				<div class="grid gap-3">
					{#if stats.topArtists.length}
						{const top = $derived(stats.topArtists[0])}
						<section class="min-w-0 rounded-2xl bg-card p-5">
							<SectionHeading title={t('stats.top_artists')} />
							<button
								data-card
								class="flex w-full items-center gap-5 rounded-2xl bg-foreground/[0.04] p-4 text-left transition-colors enabled:cursor-pointer enabled:hover:bg-foreground/[0.07]"
								disabled={!top.id}
								onclick={() => openArtist(top)}
							>
								<div data-card-art class="relative h-28 w-28 shrink-0 overflow-hidden rounded-full bg-muted shadow-sm">
									{@render avatar(top)}
								</div>
								<div class="min-w-0">
									<div class="text-xs font-semibold tabular-nums text-primary">01</div>
									<div class="truncate font-heading text-2xl font-bold tracking-tight">{top.name}</div>
									<div class="mt-1 text-sm text-muted-foreground">
										{listened(top.secs, tag)} · {t('library.play_count', {
											count: num.format(top.plays)
										})}
									</div>
									{#if stats.secs}
										<div class="mt-0.5 text-sm text-muted-foreground">
											{t('stats.share', { percent: percent.format(top.secs / stats.secs) })}
										</div>
									{/if}
								</div>
							</button>
							<!-- No transition on the rows: a hover fade on repeated rows is what costs frames
							     (docs/UI-PERFORMANCE.md). -->
							<ol class="mt-2">
								{#each stats.topArtists.slice(1) as a, i (a.name)}
									<li>
										<button
											class="flex w-full items-center gap-3 rounded-lg px-2 py-2 text-left enabled:cursor-pointer enabled:hover:bg-foreground/5"
											disabled={!a.id}
											onclick={() => openArtist(a)}
										>
											<span class="w-5 shrink-0 text-center text-xs tabular-nums text-muted-foreground">
												{String(i + 2).padStart(2, '0')}
											</span>
											<div class="h-10 w-10 shrink-0 overflow-hidden rounded-full bg-muted">
												{@render avatar(a)}
											</div>
											<div class="min-w-0 flex-1">
												<div class="truncate text-sm font-medium">{a.name}</div>
												<!-- Measured against #1, so the bars read as how close each one came. -->
												<div class="mt-1.5 h-1 overflow-hidden rounded-full bg-foreground/[0.06]">
													<div
														class="h-full rounded-full bg-primary/60"
														style="width:{top.secs ? (a.secs / top.secs) * 100 : 0}%"
													></div>
												</div>
											</div>
											<!-- A fixed width, so every bar's track ends at the same place whatever
											     the time beside it says. -->
											<span class="w-20 shrink-0 text-right text-xs tabular-nums text-muted-foreground">
												{listened(a.secs, tag)}
											</span>
										</button>
									</li>
								{/each}
							</ol>
						</section>
					{/if}
				</div>

					{:else if key === 'albums'}
				{#if stats.topAlbums.length}
					<section class="rounded-2xl bg-card p-5">
						<SectionHeading title={t('stats.top_albums')} />
						<div class="grid grid-cols-2 gap-3 sm:grid-cols-3 xl:grid-cols-6">
							{#each stats.topAlbums as al (al.id)}
								<MediaCard
									item={{
										kind: 'album',
										id: al.id,
										title: al.title,
										subtitle: [al.artist, listened(al.secs, tag)].filter(Boolean).join(' · '),
										thumbnail: al.thumbnail ?? undefined
									}}
								/>
							{/each}
						</div>
					</section>
				{/if}

					{:else if key === 'when'}
				<section class="rounded-2xl bg-card p-5">
					<SectionHeading title={t('stats.when')} />
					<div class="grid gap-8 lg:grid-cols-[16rem_minmax(0,1fr)]">
						<ListeningDayparts hours={stats.hours} />
						<div class="min-w-0">
							{#if when}
								<div class="mb-4 flex flex-wrap gap-x-10 gap-y-3">
									{@render fact(
										t('stats.busiest_weekday'),
										fmt({ weekday: 'long' }).format(new Date(2026, 0, 4 + when.day))
									)}
									{@render fact(
										t('stats.busiest_hour'),
										fmt({ hour: 'numeric' }).format(new Date(2026, 0, 4, when.hour))
									)}
								</div>
							{/if}
							<ListeningHours hours={stats.hours} part="grid" />
						</div>
					</div>
				</section>
					{/if}
				{/if}
			{/each}

			<footer class="flex flex-wrap items-center justify-between gap-3 pt-4">
				<p class="text-xs text-muted-foreground">{t(onDevice)}</p>
				<Button
					variant="ghost"
					size="sm"
					class="gap-1.5 text-muted-foreground hover:text-destructive"
					onclick={() => (confirming = true)}
				>
					<HugeiconsIcon strokeWidth={STROKE} icon={Delete02Icon} class="h-4 w-4" />
					{t('stats.clear')}
				</Button>
			</footer>
		</div>
	{/if}
</div>

<AlertDialog.Root bind:open={() => confirming, (v) => !clearing && (confirming = v)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Media class="bg-destructive/10 text-destructive">
				<HugeiconsIcon strokeWidth={STROKE} icon={Delete02Icon} />
			</AlertDialog.Media>
			<AlertDialog.Title>{t('stats.clear_title')}</AlertDialog.Title>
			<AlertDialog.Description>{t('stats.clear_desc')}</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel disabled={clearing}>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={clearHistory} disabled={clearing}>
				{clearing ? t('common.loading') : t('stats.clear_confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
