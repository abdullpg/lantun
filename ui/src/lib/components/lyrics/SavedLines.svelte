<script lang="ts">
	// Every lyric line the listener kept (quotes.svelte.ts), in one place: play it from there, or
	// take it out again.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Delete02Icon, PlayIcon, QuoteUpIcon } from '@hugeicons/core-free-icons';
	import { flip } from 'svelte/animate';
	import { fade } from 'svelte/transition';
	import { play } from '$lib/api';
	import { fmtClock } from '$lib/player/clock';
	import { t } from '$lib/i18n.svelte';
	import { toast } from '$lib/player/player.svelte';
	import { quotes, dropQuote, type Quote } from '$lib/lyrics/quotes.svelte';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { thumb } from '$lib/library/thumb';
	import LogoMark from '../shell/LogoMark.svelte';

	const start = (q: Quote) => play(q.song, q.secs).catch((e) => toast.error(String(e)));
</script>

{#if !quotes.all.length}
	<div class="flex flex-col items-center gap-3 px-6 py-16 text-center">
		<span class="flex size-14 items-center justify-center rounded-full bg-foreground/[0.06] text-muted-foreground">
			<HugeiconsIcon icon={QuoteUpIcon} class="size-6" />
		</span>
		<p class="font-medium">{t('quotes.empty')}</p>
		<p class="max-w-sm text-sm text-muted-foreground">{t('quotes.empty_hint')}</p>
	</div>
{:else}
	<ul class="grid gap-3 [grid-template-columns:repeat(auto-fill,minmax(min(100%,22rem),1fr))]">
		{#each quotes.all as q (q.song.video_id + q.secs)}
			<li animate:flip={{ duration: motionMs(220) }} out:fade={{ duration: motionMs(150) }} class="group relative flex flex-col gap-3 rounded-2xl border border-foreground/[0.08] bg-foreground/[0.04] p-4">
				<p class="text-lg leading-snug font-semibold text-balance">{q.text}</p>
				<div class="mt-auto flex items-center gap-3">
					<span class="relative size-10 shrink-0 overflow-hidden rounded-md bg-muted text-muted-foreground/20">
						<LogoMark class="absolute inset-0 m-auto size-3/4" />
						{#if q.song.thumbnail}
							<img data-fallback src={thumb(q.song.thumbnail, 96)} alt="" class="relative size-full object-cover" loading="lazy" />
						{/if}
					</span>
					<div class="min-w-0 flex-1">
						<div class="truncate text-sm font-medium" title={q.song.title}>{q.song.title}</div>
						<div class="truncate text-xs text-muted-foreground">{q.song.artists} · {fmtClock(q.secs)} · {new Date(q.at).toLocaleDateString()}</div>
					</div>
					<button type="button" class="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-destructive/15 hover:text-destructive" onclick={() => dropQuote(q)} title={t('quotes.remove')} aria-label={t('quotes.remove')}>
						<HugeiconsIcon icon={Delete02Icon} class="size-4" />
					</button>
					<button type="button" class="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full bg-primary text-primary-foreground transition-[filter] hover:brightness-110" onclick={() => start(q)} title={t('quotes.play')} aria-label={t('quotes.play')}>
						<HugeiconsIcon icon={PlayIcon} class="size-4" />
					</button>
				</div>
			</li>
		{/each}
	</ul>
{/if}
