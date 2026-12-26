// What more than one place works out of the stats.
import type { ListeningStats, SongItem, TopArtist } from '$lib/api';
import { listenerType } from '$lib/library/recap';

/** How the year's listening reads: loyalist, replayer, explorer or curator. */
export const kindOf = (stats: ListeningStats) =>
	listenerType({
		secs: stats.secs,
		plays: stats.plays,
		songs: stats.songs,
		topArtistSecs: stats.topArtists[0]?.secs ?? 0,
		topSongPlays: stats.topSongs[0]?.plays ?? 0
	});

/** An artist's song: by channel where the song links one, else by the whole credit. A name
 *  inside another ("Phoenix" in "Phoenix Rising") is not a match. */
export const byArtist = (s: SongItem, a: TopArtist) => {
	const linked = s.artist_runs?.filter((r) => r.id) ?? [];
	if (a.id && linked.length) return linked.some((r) => r.id === a.id);
	const name = a.name.toLowerCase();
	return (
		s.artists.toLowerCase() === name ||
		!!s.artist_runs?.some((r) => r.text.trim().toLowerCase() === name)
	);
};
