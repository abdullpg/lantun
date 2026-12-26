<script lang="ts">
	// Title (links to the album), badges and artists of what is playing. Shared by the bar and the stage.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { InfinityIcon } from '@hugeicons/core-free-icons';
	import { fade } from 'svelte/transition';
	import { goto } from '$app/navigation';
	import * as api from '$lib/api';
	import { playback, prefs } from '$lib/player/player.svelte';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { SuggestedIcon } from '$lib/motion/shuffleIcons';
	import { t } from '$lib/i18n.svelte';
	import Marquee from '../shell/Marquee.svelte';
	import ArtistLine from '../library/ArtistLine.svelte';
	import OfflineBadge from '../library/OfflineBadge.svelte';

	/** The stage sets the title larger than the bar does. */
	let { titleClass = 'text-sm font-medium', artistClass = 'text-xs' }: { titleClass?: string; artistClass?: string } = $props();

	// The current track was appended by autoplay → show the subtle ∞ badge next to the title.
	// Matched against the now-playing videoId so a transient queue/now-playing mismatch (mid
	// gapless advance) can't flash the badge on the wrong song.
	const autoplayTrack = $derived.by(() => {
		const cur = playback.queue.items[playback.queue.currentIndex];
		return !!cur?.autoplay && cur.video_id === playback.now?.videoId;
	});
	// Same, for a track dynamic shuffle lined up.
	const suggestedTrack = $derived.by(() => {
		const cur = playback.queue.items[playback.queue.currentIndex];
		return !!cur?.suggested && cur.video_id === playback.now?.videoId;
	});

	// The ⋮ menu needs the full SongItem — NowPlaying carries no album_id. Take it from the queue
	// row, matched on videoId so a mid-advance mismatch can't point the menu at the wrong song.
	const currentSong = $derived.by(() => {
		const cur = playback.queue.items[playback.queue.currentIndex];
		return cur?.video_id === playback.now?.videoId ? cur : null;
	});

	// The title links to the song's album (there is no per-song page). Local files carry no
	// album_id, so their title stays plain text.
	const albumId = $derived(
		currentSong && !api.isLocalId(currentSong.video_id) ? currentSong.album_id : undefined
	);
</script>

<div class="min-w-0 flex-1">
	<div class="flex items-center gap-1.5">
		{#snippet title()}
			<Marquee
				text={playback.now?.title ?? t('player.not_playing')}
				class={titleClass}
			/>
		{/snippet}
		<!-- The button wraps the whole marquee rather than the text inside it: mid-scroll the
		     visible half of the line is the inert trailing copy, so a button around the text
		     itself is only clickable while the original copy is on screen. The underline goes
		     on the spans, not the button: text-decoration doesn't reach the trailing copy,
		     which is absolutely positioned. -->
		{#if albumId}
			<button
				class="min-w-0 cursor-pointer text-left hover:[&_span]:underline"
				onclick={() => goto(`/album/${encodeURIComponent(albumId)}`)}
			>
				{@render title()}
			</button>
		{:else}
			{@render title()}
		{/if}
		{#if autoplayTrack}
			<span
				class="shrink-0 text-muted-foreground"
				title={t('player.autoplay_notice')}
				in:fade={{ duration: motionMs(200) }}
			>
				<HugeiconsIcon icon={InfinityIcon} class="h-3.5 w-3.5" />
			</span>
		{:else if suggestedTrack}
			<span
				class="shrink-0 text-primary"
				title={t('player.suggested')}
				in:fade={{ duration: motionMs(200) }}
			>
				<HugeiconsIcon icon={SuggestedIcon} class="h-3 w-3" />
			</span>
		{/if}
		{#if prefs.offlineMode}
			<OfflineBadge />
		{/if}
	</div>
	<ArtistLine
		runs={playback.now?.artistRuns}
		text={playback.now?.artists ?? ''}
		marquee
		class="block max-w-full {artistClass} text-muted-foreground"
	/>
</div>
