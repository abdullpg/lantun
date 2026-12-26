<script lang="ts">
	// "You and this artist": from this machine's own listening history, so it says nothing until
	// there is something to say.
	import * as api from '$lib/api';
	import type { SongItem } from '$lib/api';
	import { thumb } from '$lib/library/thumb';
	import { playFrom } from '$lib/player/player.svelte';
	import { t } from '$lib/i18n.svelte';

	let { id }: { id: string } = $props();

	let heard = $state<Awaited<ReturnType<typeof api.artistListens>> | null>(null);
	$effect(() => {
		const want = id;
		heard = null;
		api.artistListens(want)
			.then((h) => want === id && (heard = h))
			.catch(() => {});
	});
	const songs = $derived<SongItem[]>(heard?.top.map(([s]) => s) ?? []);
</script>

{#if heard && heard.plays > 0}
	<section class="content-in rounded-2xl bg-foreground/[0.05] p-4">
		<div class="mb-3 flex flex-wrap items-baseline gap-x-6 gap-y-1">
			<h2 class="font-heading text-xl font-bold">{t('artist.you')}</h2>
			<p class="text-sm text-muted-foreground">
				<b class="text-lg text-foreground tabular-nums">{heard.plays}</b> {t('artist.you_plays')}
				<span class="mx-1.5">·</span>
				<b class="text-lg text-foreground tabular-nums">{Math.max(1, Math.round(heard.secs / 60))}</b> {t('artist.you_minutes')}
			</p>
		</div>
		<div class="flex flex-wrap gap-2">
			{#each heard.top as [song, plays], i (song.video_id)}
				<button
					type="button"
					class="flex min-w-0 flex-1 basis-56 cursor-pointer items-center gap-3 rounded-xl p-2 text-left transition-[background-color,scale] hover:bg-foreground/[0.08] active:scale-[0.98]"
					onclick={() => playFrom({ kind: 'artist', id, title: song.artists }, songs, i)}
				>
					<img data-fallback src={song.thumbnail ? thumb(song.thumbnail, 120) : ''} alt="" class="size-12 shrink-0 rounded-lg bg-muted object-cover" />
					<span class="min-w-0">
						<span class="block truncate text-sm font-medium">{song.title}</span>
						<span class="block text-xs text-muted-foreground tabular-nums">{plays}× {t('artist.you_played')}</span>
					</span>
				</button>
			{/each}
		</div>
	</section>
{/if}