<script lang="ts">
	// "Around this time": songs you tend to play at this hour, worked out on this device from the
	// listening history. Nothing shows until there are enough to make a list.
	import SectionHeading from '../shell/SectionHeading.svelte';
	import TrackRow from './TrackRow.svelte';
	import * as api from '$lib/api';
	import type { SongItem } from '$lib/api';
	import { openAddToPlaylist, openPlayer, playback, toast } from '$lib/player/player.svelte';
	import { t } from '$lib/i18n.svelte';

	let songs = $state<SongItem[]>([]);
	$effect(() => {
		api.songsForHour().then((s) => (songs = s), () => {});
	});
	const play = (start: number) => {
		openPlayer();
		return api.playPlaylist(songs, start, undefined, t('home.hour_songs')).catch((e) => toast.error(String(e)));
	};
</script>

{#if songs.length >= 3}
	<section>
		<SectionHeading title={t('home.hour_songs')} />
		<div class="columns-1 gap-x-6 md:columns-2 xl:columns-3">
			{#each songs as song, i (song.video_id)}
				<div class="break-inside-avoid">
					<TrackRow
						{song}
						compact
						active={playback.now?.videoId === song.video_id}
						onplay={() => play(i)}
						onAdd={() => openAddToPlaylist(song)}
					/>
				</div>
			{/each}
		</div>
	</section>
{/if}