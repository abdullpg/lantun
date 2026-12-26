// The share card. Kept above the last slide so it is drawn once per opening, not once per visit.
// Made from Recap.svelte's script (it cleans up when the Recap goes).
import { onDestroy } from 'svelte';
import * as api from '$lib/api';
import type { ListeningStats } from '$lib/api';
import { t } from '$lib/i18n.svelte';
import { toast } from '$lib/player/player.svelte';
import { drawCard } from '$lib/library/recapcard';
import { byMonth, longestRun, type Yoy } from '$lib/library/recap';
import { thumb } from '$lib/library/thumb';
import { fmt, num, yoyLine } from './format';
import { kindOf } from './derive';

export function createCard(year: number) {
	let card = $state<{ png: Uint8Array; url: string } | null>(null);
	let failed = $state(false);
	let drawing = false;
	let alive = true;
	let busy = $state<'save' | 'copy' | null>(null);
	onDestroy(() => (alive = false));
	$effect(() => () => {
		if (card) URL.revokeObjectURL(card.url);
	});

	return {
		get url() {
			return card?.url;
		},
		get failed() {
			return failed;
		},
		get busy() {
			return busy;
		},
		/** Draws the card unless it is drawn, being drawn or has failed. For use in an effect. */
		ensure(s: ListeningStats, compare: Yoy | null) {
			if (card || failed || drawing) return;
			drawing = true;
			const top = s.topSongs[0]?.song;
			// The facts keep the slides' own thresholds.
			const months = byMonth(s.days);
			const busiest = months.minutes.filter(Boolean).length >= 2 ? months.busiest : null;
			const streak = longestRun(s.days);
			drawCard({
				heading: t('recap.title', { year }),
				minutes: num(Math.round(s.secs / 60)),
				minutesLabel: t('recap.card_minutes'),
				songLabel: t('recap.card_song'),
				song: { title: top?.title ?? '', artist: top?.artists ?? '', cover: thumb(top?.thumbnail, 544) },
				artistsLabel: t('stats.top_artists'),
				artists: s.topArtists.slice(0, 5).map((a) => a.name),
				songsLabel: t('stats.top_songs'),
				songs: s.topSongs.slice(0, 5).map((x) => x.song.title),
				badge: t(`recap.types.${kindOf(s)}.name`),
				busiestMonth:
					busiest === null
						? undefined
						: t('recap.card_month', { month: fmt({ month: 'long' }).format(new Date(year, busiest, 1)) }),
				bestStreak: streak >= 3 ? t('recap.card_streak', { days: num(streak) }) : undefined,
				change: compare ? yoyLine(compare) : undefined,
				discovery: s.newArtists[0] ? t('recap.card_discovery', { artist: s.newArtists[0].name }) : undefined
			})
				.then((png) => {
					if (!alive) return;
					card = { png, url: URL.createObjectURL(new Blob([png as BlobPart], { type: 'image/png' })) };
				})
				.catch((e) => {
					console.error('recap card failed', e);
					failed = true;
				})
				.finally(() => (drawing = false));
		},
		async share(how: 'save' | 'copy') {
			if (!card || busy) return;
			busy = how;
			try {
				if (how === 'copy') {
					await api.copyRecapCard(card.png);
					toast.success(t('recap.copied'));
				} else if (await api.saveRecapCard(card.png, `lantun-recap-${year}.png`)) {
					toast.success(t('recap.saved'));
				}
			} catch (e) {
				toast.error(String(e));
			} finally {
				busy = null;
			}
		}
	};
}
export type RecapCard = ReturnType<typeof createCard>;
