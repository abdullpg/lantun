// What the slides need beyond the stats, asked for as soon as the stats are in so it is there by
// the time its slide comes up. Made once per opening, from Recap.svelte's script (it has effects).
import * as api from '$lib/api';
import type { ListeningStats, TopArtist, TopSong } from '$lib/api';
import { artistPage } from '$lib/browse';
import { persona } from '$lib/recap';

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

	// Artist photos only live on their pages: five at most, through the stats page's cache.
	let photos = $state<Record<string, string>>({});
	let failed = $state<Record<string, boolean>>({});
	$effect(() => {
		for (const { id } of stats()?.topArtists.slice(0, 5) ?? []) {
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
