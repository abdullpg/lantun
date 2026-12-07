// The story, in order. A new slide is one component and one entry here (the contract is at the head
// of Recap.svelte).
import { byMonth, decadeOf, longestRun, persona } from '$lib/recap';
import { busiest } from '$lib/stats';
import { byArtist } from './derive';
import { PAL, SKY } from './palette';
import SlideAlbum from './SlideAlbum.svelte';
import SlideArtist from './SlideArtist.svelte';
import SlideClock from './SlideClock.svelte';
import SlideDecade from './SlideDecade.svelte';
import SlideDiscovery from './SlideDiscovery.svelte';
import SlideFirst from './SlideFirst.svelte';
import SlideGuess from './SlideGuess.svelte';
import SlideIntro from './SlideIntro.svelte';
import SlideMonths from './SlideMonths.svelte';
import SlideOutro from './SlideOutro.svelte';
import SlideRepeat from './SlideRepeat.svelte';
import SlideSong from './SlideSong.svelte';
import SlideStreak from './SlideStreak.svelte';
import SlideTime from './SlideTime.svelte';
import SlideType from './SlideType.svelte';
import SlideWeekdays from './SlideWeekdays.svelte';
import SlideYoy from './SlideYoy.svelte';
import type { SlideDef } from './types';

// The guessing game, the minutes and the listener type have no `sound`: they keep the last song, so
// the game never gives the answer away.
export const SLIDES: SlideDef[] = [
	{
		id: 'intro',
		component: SlideIntro,
		show: () => true,
		pal: PAL.intro,
		sound: (s) => s.firstSong?.song ?? s.topSongs[1]?.song
	},
	{
		id: 'first',
		component: SlideFirst,
		show: (s) => s.firstSong,
		pal: PAL.first,
		sound: (s) => s.firstSong?.song ?? s.topSongs[1]?.song
	},
	{ id: 'time', component: SlideTime, show: () => true, pal: PAL.time },
	{
		id: 'months',
		component: SlideMonths,
		show: (s) => byMonth(s.days).minutes.filter(Boolean).length >= 2,
		pal: PAL.months
	},
	{ id: 'streak', component: SlideStreak, show: (s) => longestRun(s.days) >= 3, pal: PAL.streak },
	{ id: 'guess', component: SlideGuess, show: (s) => s.topSongs.length >= 3, pal: PAL.guess },
	{
		id: 'song',
		component: SlideSong,
		show: (s) => s.topSongs.length,
		pal: PAL.song,
		sound: (s) => s.topSongs[0]?.song
	},
	{
		id: 'repeat',
		component: SlideRepeat,
		show: (_, data) => (data.repeat?.plays ?? 0) >= 5,
		pal: PAL.repeat,
		sound: (s, r) => s.topSongs.find((x) => x.song.video_id === r.data.repeat?.id)?.song
	},
	{
		id: 'artist',
		component: SlideArtist,
		show: (s) => s.topArtists.length,
		pal: PAL.artist,
		sound: (s) => {
			const a = s.topArtists[0];
			return a && s.topSongs.find((x) => byArtist(x.song, a))?.song;
		}
	},
	{
		id: 'album',
		component: SlideAlbum,
		show: (s) => s.topAlbums.length,
		pal: PAL.album,
		sound: (s) => s.topSongs.find((x) => x.song.album_id === s.topAlbums[0]?.id)?.song
	},
	{
		id: 'discovery',
		component: SlideDiscovery,
		show: (s) => s.newArtists.length,
		pal: PAL.discovery,
		sound: (s) => {
			const a = s.newArtists[0];
			return a && s.topSongs.find((x) => byArtist(x.song, { ...a, thumbnail: null }))?.song;
		}
	},
	{
		id: 'decade',
		component: SlideDecade,
		show: (s) => (decadeOf(s.topSongs)?.share ?? 0) >= 0.3,
		pal: PAL.decade,
		sound: (s) => {
			const d = decadeOf(s.topSongs)?.decade;
			return s.topSongs.find((x) => Math.floor(Number(x.song.year) / 10) * 10 === d)?.song;
		}
	},
	{ id: 'weekdays', component: SlideWeekdays, show: (s) => s.days.length >= 14, pal: PAL.weekdays },
	{
		id: 'clock',
		component: SlideClock,
		show: (s) => busiest(s.hours),
		pal: (s) => SKY[persona(s.hours)?.part ?? 'night'],
		sound: (_, r) => r.data.partSongs[0]?.song
	},
	{ id: 'type', component: SlideType, show: (s) => s.songs, pal: PAL.type },
	{ id: 'yoy', component: SlideYoy, show: (_, data) => data.yoy, pal: PAL.yoy },
	{
		id: 'outro',
		component: SlideOutro,
		show: () => true,
		pal: PAL.outro,
		sound: (s) => s.topSongs[0]?.song
	}
];
