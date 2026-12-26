<script lang="ts">
	// Like, save to playlist and the track's ⋮ menu. Shared by the bar and the stage.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { FavouriteIcon, Add01Icon } from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import * as api from '$lib/api';
	import { playback, openAddToPlaylist, toggleNowPlayingRating } from '$lib/player/player.svelte';
	import { MOD } from '$lib/system/shortcuts';
	import { t } from '$lib/i18n.svelte';
	import TrackMenu from '../library/TrackMenu.svelte';

	/** Extra classes for like and add: the bar hides them below lg, where the ⋮ menu carries them. */
	let { class: cls = '', full = false }: { class?: string; full?: boolean } = $props();

	// Pop the heart once when the user favourites (not when un-favouriting). Reset on animation end
	// so the next like can replay it.
	let justLiked = $state(false);

	function toggleLike() {
		if (playback.rating !== 'like') justLiked = true;
		toggleNowPlayingRating();
	}
	// The ⋮ menu needs the full SongItem — NowPlaying carries no album_id. Take it from the queue
	// row, matched on videoId so a mid-advance mismatch can't point the menu at the wrong song.
	const currentSong = $derived.by(() => {
		const cur = playback.queue.items[playback.queue.currentIndex];
		return cur?.video_id === playback.now?.videoId ? cur : null;
	});

	const hint = (label: string, keys: string) => `${label} (${keys})`;
</script>

{#if playback.now}
	<div class="flex items-center">
		<!-- A local file has no YouTube identity (see api.isLocalId): nothing to like. It can
		     still go in a playlist on this machine, so + stays. Below lg both drop and the ⋮
		     menu carries them instead: on a narrow window three buttons here leave the title
		     almost no room. lg, not md: the window's minWidth is 900 (tauri.conf.json), so md
		     never fires. -->
		{#if !api.isLocalId(playback.now.videoId)}
			<Button
				variant="ghost"
				size="icon-sm"
				class={cls}
				onclick={toggleLike}
				aria-label={t('common.like')}
				title={hint(t('common.like'), `${MOD}L`)}
			>
				<span
					class="inline-flex"
					class:animate-heart-pop={justLiked}
					onanimationend={() => (justLiked = false)}
				>
					<HugeiconsIcon
						icon={FavouriteIcon}
						class="ico-like h-4 w-4 {playback.rating === 'like' ? 'fill-current text-primary' : 'text-muted-foreground'}"
					/>
				</span>
			</Button>
		{/if}
		<!-- Save to playlist is in the ⋮ menu; its own button only while there is no menu. -->
		{#if !currentSong}
		<Button
			variant="ghost"
			size="icon-sm"
			class={cls}
			onclick={() => {
				// The queue's row when it is there: it carries the album and the artist links
				// that a playlist on this machine keeps, and the now-playing event does not.
				const now = playback.now!;
				openAddToPlaylist(
					currentSong ?? {
						video_id: now.videoId,
						title: now.title,
						artists: now.artists,
						artist_id: now.artistId,
						thumbnail: now.thumbnail,
						duration: now.duration
					}
				);
			}}
			aria-label={t('player.save_to_playlist')}
			title={t('player.save_to_playlist')}
		>
			<HugeiconsIcon icon={Add01Icon} class="h-4 w-4 text-muted-foreground" />
		</Button>
		{/if}
		{#if currentSong}
			<TrackMenu
				song={currentSong}
				linksOnly={!full}
			extras={full}
				playlistId={playback.queue.sourceId}
				queueIndex={playback.queue.currentIndex}
				onAdd={() => openAddToPlaylist(currentSong!)}
				triggerClass="inline-flex size-8 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition hover:bg-muted hover:text-foreground"
			/>
		{/if}
	</div>
{/if}
