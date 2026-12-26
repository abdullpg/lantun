// What the slides need beyond the stats, asked for as soon as the stats are in so it is there by
// the time its slide comes up. Made once per opening, from Recap.svelte's script (it has effects).
import * as api from '$lib/api';
import type { ListeningStats, TopArtist, TopSong } from '$lib/api';
import { artistPage } from '$lib/library/browse';
import { persona, repeatsInDay, yearWindow, yoy } from '$lib/library/recap';

export function createData(stats: () => ListeningStats | null, since: number, until: number) {
	// The songs of that part of the day, for the listening clock.
	let partSongs = $state.raw<TopSong[]>([]);
	const who = $derived.by(() => {
		const s = stats();
		return s ? persona(s.hours) : null;
	});
	$effect(() => {
		const part = who;
		if (!part) return;
		api.recapHourSongs(since, until, part.from, part.to).then(
			(s) => (partSongs = s),
			() => {}
		);
	});

	// The top song's year day by day.
	let songDays = $state.raw<[string, number][]>([]);
	const topId = $derived(stats()?.topSongs[0]?.song.video_id);
	$effect(() => {
		const id = topId;
		if (id) api.recapSongDays(id, since, until).then((d) => (songDays = d), () => {});
	});

	// The top ten's days (the song on repeat) and the year before (the comparison). Both decide
	// whether a slide exists, so the story waits for them (`ready`): local queries, and a slide never
	// slips in behind the viewer. One that fails just leaves its slide out.
	let extra = $state.raw<{
		repeat: ReturnType<typeof repeatsInDay>;
		yoy: ReturnType<typeof yoy>;
	} | null>(null);
	$effect(() => {
		const s = stats();
		if (!s) return;
		const [from, to] = yearWindow(new Date(since * 1000).getFullYear() - 1);
		Promise.all([
			Promise.all(
				s.topSongs.slice(0, 10).map(({ song: { video_id: id } }) =>
					api.recapSongDays(id, since, until).then(
						(days) => ({ id, days }),
						() => ({ id, days: [] })
					)
				)
			),
			api.listeningStats(from, to, 50).catch(() => null)
		]).then(([songs, prev]) => {
			extra = { repeat: repeatsInDay(songs), yoy: prev ? yoy(s, prev) : null };
		});
	});

	// Artist photos only live on their pages: six at most, through the stats page's cache.
	let photos = $state<Record<string, string>>({});
	let failed = $state<Record<string, boolean>>({});
	$effect(() => {
		const s = stats();
		for (const { id } of [...(s?.topArtists.slice(0, 5) ?? []), ...(s?.newArtists.slice(0, 1) ?? [])]) {
			if (!id?.startsWith('UC')) continue;
			artistPage(id).then((p) => {
				const src = p?.avatar ?? p?.thumbnail;
				if (src) photos = { ...photos, [id]: src };
			});
		}
	});

	// A big cover may not exist at 800px (a video's maxres file, a size the CDN refuses): the album
	// slide's sleeve stayed empty while its record, a small copy, showed. Step down to 400, then to
	// the logo.
	let small = $state<Record<string, boolean>>({});
	const markFailed = (src: string) => (failed = { ...failed, [src]: true });

	return {
		get partSongs() {
			return partSongs;
		},
		get songDays() {
			return songDays;
		},
		get ready() {
			return !!extra;
		},
		get repeat() {
			return extra?.repeat ?? null;
		},
		get yoy() {
			return extra?.yoy ?? null;
		},
		isFailed: (src: string) => !!failed[src],
		isSmall: (src: string) => !!small[src],
		markFailed,
		coverFailed: (src: string) => {
			if (small[src]) markFailed(src);
			else small = { ...small, [src]: true };
		},
		artistArt: (a: TopArtist) =>
			[a.id ? photos[a.id] : undefined, a.thumbnail].find((s) => s && !failed[s])
	};
}
export type RecapData = ReturnType<typeof createData>;
