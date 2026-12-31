<script lang="ts">
	import { backOut, cubicOut } from 'svelte/easing';
	import { MediaQuery } from 'svelte/reactivity';
	import * as api from '$lib/api';
	import { playback, ui } from '$lib/player/player.svelte';
	import { showVideo, view } from '$lib/system/video.svelte';
	import { lyricsFor, nowLyrics, setNowLyrics } from '$lib/lyrics/nowlyrics.svelte';
	import { t } from '$lib/i18n.svelte';
	import { clockAt, estimateWords, glowing, letters, reanchor, lineFocus, sweep, type Anchor } from '$lib/lyrics/lyricmotion';
	import { groups, releases } from '$lib/lyrics/lyricvoices';
	import { appearance, motionMs } from '$lib/theme/theme.svelte';
	import { enhancedWordStyle } from '$lib/lyrics/wordstyle';
	import { prefs as lyricPrefs } from './LyricsView.svelte';
	import { prefs as playerPrefs } from '$lib/player/player.svelte';
	import { scrolling } from '$lib/system/scrolling';
	import { frames } from '$lib/motion/frames';
	import { isGap } from '$lib/lyrics/lyricgap';
	import LyricGap from './LyricGap.svelte';
	import OneLine from './OneLine.svelte';

	let { onopen, floating = false, island = false }: { onopen?: () => void; floating?: boolean; island?: boolean } =
		$props();

	let pageVisible = $state(typeof document === 'undefined' || document.visibilityState === 'visible');

	$effect(() => {
		const now = playback.now;
		if (!now || nowLyrics.id === now.videoId) return;
		lyricsFor(now).then(
			(l) => setNowLyrics(now.videoId, l),
			() => setNowLyrics(now.videoId, null)
		);
	});
	$effect(() => {
		const sub = api.onLyricsUpdated((id) => {
			const now = playback.now;
			if (now?.videoId === id) lyricsFor(now).then((l) => setNowLyrics(id, l), () => {});
		});
		return () => void sub.then((u) => u());
	});

	const lyrics = $derived(nowLyrics.id === playback.now?.videoId ? nowLyrics.lyrics : null);
	const lines = $derived(lyrics?.synced && !lyrics.instrumental ? lyrics.lines : null);
	const worded = $derived(
		!!lines && (appearance.lyricsWordByWord || lines.some((l) => l.words?.length))
	);

	let pos = $state(playback.position);
	let anchor: Anchor | undefined;
	$effect(() => {
		const base = playback.position;
		if (playback.paused || !worded || ui.theaterOpen || !view.visible || !pageVisible) {
			anchor = undefined;
			pos = base;
			return;
		}
		const a = (anchor = reanchor(anchor, base, performance.now(), playback.speed));
		return frames(() => {
			if (!scrolling()) pos = clockAt(a, performance.now());
		});
	});
	const ms = $derived(pos * 1000 - (lyrics?.offset_ms ?? 0));

	const at = $derived.by(() => {
		let i = -1;
		for (const [j, l] of (lines ?? []).entries()) {
			if (l.time_ms === undefined) continue;
			if (l.time_ms > ms) break;
			i = j;
		}
		return i;
	});
	const line = $derived(lines?.[at]);
	let wasOpen = false;
	const open = $derived.by(() => {
		if (nowLyrics.id === playback.now?.videoId) wasOpen = !!lines;
		return wasOpen;
	});
	const text = $derived(line && !isGap(line.text) ? line.text.trim() : '');
	const gapFrom = $derived(line?.time_ms ?? 0);
	const gapTo = $derived(
		lines?.[at + 1]?.time_ms ?? line?.end_time_ms ?? Math.max(gapFrom, playback.duration * 1000)
	);

	const translationOf = (l: api.LyricLine | undefined) => {
		const tr = l?.translation?.trim();
		return tr && tr.toLowerCase() !== l?.text.trim().toLowerCase() ? tr : undefined;
	};
	const translated = $derived(
		(floating || !showVideo()) &&
			lyricPrefs.translated &&
			(playerPrefs.lyricsTranslate || !lyrics?.translated_to) &&
			!!lines?.some((l) => translationOf(l))
	);
	const wholeLine = $derived(appearance.lyricsWholeLine);
	const romanOf = (l: api.LyricLine | undefined) =>
		appearance.coverLyricRomanized ? l?.romanized?.trim() : undefined;
	const lead = (all: api.LyricWord[]) => {
		const sung = all.filter((w) => !w.bg);
		return sung.length ? sung : all;
	};

	// Precompute word arrays sekali per lirik/pengaturan agar tidak mengalokasi array 60fps.
	const lineWords = $derived.by((): api.LyricWord[][] => {
		if (!lines) return [];
		const est = appearance.lyricsWordByWord;
		const useRom = appearance.coverLyricRomanized;
		return lines.map((l, i) => {
			if (!l || isGap(l.text)) return [];
			let sung = lead(l.words ?? []);
			if (!sung.length && est) sung = estimateWords(lines, i, l.text.trim());
			const roman = useRom ? l.romanized?.trim() : undefined;
			if (!roman) return sung;
			if (l.romanized_words?.length) return lead(l.romanized_words);
			if (!sung.length) return [];
			const parts = roman.split(/\s+/);
			const from = sung[0].start_ms;
			const totalLen = Math.max(1, parts.reduce((n, p) => n + p.length, 0));
			const per = (sung[sung.length - 1].end_ms - from) / totalLen;
			let cursor = from;
			return parts.map((p, k) => ({
				text: k < parts.length - 1 ? `${p} ` : p,
				start_ms: cursor,
				end_ms: (cursor += p.length * per)
			}));
		});
	});
	const wordsFor = (i: number): api.LyricWord[] => lineWords[i] ?? [];

	const ends = $derived(lines ? releases(lines) : []);
	const togetherKey = $derived.by(() => {
		const out = [at];
		const from = lines?.[at]?.time_ms;
		if (from !== undefined && text)
			for (let i = at - 1; i >= 0 && out.length < 3; i--) {
				const l = lines![i];
				if (l.time_ms === undefined || isGap(l.text) || ends[i] - from < 800 || ms >= ends[i]) break;
				out.unshift(i);
			}
		return out.join(',');
	});
	const together = $derived(togetherKey.split(',').map(Number));

	const next = $derived(lines?.[at + 1]);
	const neighbour = (l: api.LyricLine) =>
		(appearance.coverLyricRomanized && l.romanized?.trim()) || (isGap(l.text) ? '♪' : l.text.trim());

	function focusOf(i: number, words: api.LyricWord[]): number {
		if (words.length) return lineFocus(words, ms);
		const from = lines?.[i]?.time_ms;
		if (from === undefined) return 0;
		const to = lines?.[i + 1]?.time_ms ?? from + 4000;
		return lineFocus([{ text: lines![i].text, start_ms: from, end_ms: to }], ms);
	}

	const key = $derived(!lines ? '' : `${nowLyrics.id}:${togetherKey}`);

	const still = new MediaQuery('prefers-reduced-motion: reduce');
	const dur = $derived(still.current ? 0 : motionMs(620));

	function handoff(_: Element, { out, lag = 0 }: { out: boolean; lag?: number }) {
		return {
			delay: out || !dur ? 0 : motionMs(100 + lag),
			duration: out ? Math.min(dur, motionMs(300)) : dur,
			css: (t: number) => {
				if (out) {
					const gone = cubicOut(1 - t);
					return `translate:0 ${-38 * gone}%;scale:${1 - 0.05 * gone};opacity:${1 - gone}`;
				}
				const land = backOut(t);
				return `translate:0 ${44 * (1 - land)}%;scale:${0.95 + 0.05 * land};opacity:${cubicOut(Math.min(1, t * 1.7))}`;
			}
		};
	}
</script>

<svelte:document onvisibilitychange={() => (pageVisible = document.visibilityState === 'visible')} />

{#if island}
	<div data-island-lyric class="grid h-full w-full items-center lyric-font font-heading text-[0.8125rem] font-bold">
		{#key `${nowLyrics.id}:${at}`}
			<span in:handoff={{ out: false }} out:handoff={{ out: true }} class="[grid-area:1/1] min-w-0" dir="auto">
				{#if key}{@render sungLine([Math.max(at, 0)])}{/if}
			</span>
		{/key}
	</div>
{:else if floating}
	{#if lines}
		<div data-floating-lyric class="w-full lyric-font font-heading leading-[1.3] font-bold">
			<div class="grid h-[2.6em] items-center">
				{#key key}
					<span in:handoff={{ out: false }} out:handoff={{ out: true }} class="[grid-area:1/1] min-w-0" dir="auto">
						<span class="lyric-line on block">{@render sungLine(together)}</span>
					</span>
				{/key}
			</div>
			<div class="mt-[0.2em] grid h-[1.3em] text-[0.55em] font-semibold opacity-55">
				{#key `${nowLyrics.id}:${at}`}
					<p in:handoff={{ out: false, lag: 90 }} out:handoff={{ out: true }} class="[grid-area:1/1] min-w-0 truncate" dir="auto">
						{next ? neighbour(next) : ''}
					</p>
				{/key}
			</div>
		</div>
	{/if}
{:else}
	<div
		class="overflow-hidden pt-3 lyric-font font-heading leading-[1.35] font-semibold {showVideo() || still.current
			? ''
			: 'transition-[height] duration-300 ease-out'}"
		style="font-size:clamp(0.9375rem, var(--side) * 0.032, 1.125rem);height:{!open
			? '0.75rem'
			: `calc(${translated ? 3.9 : 2.7}em + 0.75rem)`}"
	>
		<button
			type="button"
			data-cover-lyric
			onclick={onopen}
			disabled={!lines}
			class="grid w-full cursor-pointer text-left disabled:cursor-default {translated
				? 'h-[3.9em]'
				: 'h-[2.7em]'}"
		>
			{#key key}
				<span
					in:handoff={{ out: false }}
					out:handoff={{ out: true }}
					class="[grid-area:1/1] min-w-0 self-center"
					dir="auto"
				>
					{@render sungLine(together)}
				</span>
			{/key}
		</button>
	</div>
{/if}

{#snippet sungLine(shown: number[])}
	{#if key && !text}
		<span class="lyric-gap-row flex h-[1.35em] items-center text-foreground {floating || island ? 'justify-center' : ''}">
			<LyricGap from={gapFrom} to={gapTo} pos={ms} active paused={playback.paused} />
		</span>
	{:else if key}
		{#each shown as i (i)}
			{const size = $derived(shown.length > 2 ? 'text-[0.78em] leading-[1.15]' : '')}
			<OneLine focus={focusOf(i, wordsFor(i))} centred={island || floating}>
				{@render voiceLine(i, `text-start ${size}`)}
			</OneLine>
		{/each}
		{const meaning = $derived(translated && !island ? shown.map((i) => translationOf(lines?.[i])).filter(Boolean).join(' / ') : '')}
		{#if meaning}
			<OneLine focus={focusOf(shown[shown.length - 1], wordsFor(shown[shown.length - 1]))} centred={floating}>
				<span dir="auto" class="text-start font-medium text-muted-foreground {floating ? 'text-[0.6em] opacity-75' : 'text-[0.8em]'}">{meaning}</span>
			</OneLine>
		{/if}
	{/if}
{/snippet}

{#snippet voiceLine(i: number, rows: string)}
	{const words = $derived(wordsFor(i))}
	<span class="{rows} {wholeLine ? 'text-foreground' : ''}">
		{#if words.length}
			{#each groups(words) as g, gi (gi)}<span class={g.length > 1 ? 'whitespace-nowrap' : undefined}
					>{#each g as w, k (k)}{const held = $derived(wholeLine || appearance.enhancedLyrics ? null : letters(w))}{#if held}<span
								class="relative isolate inline-block whitespace-nowrap"
								><span class="lyric-halo" aria-hidden="true"
									>{#each held as l, n (n)}<span class={glowing(l, w, ms) ? 'lit' : ''}>{l.text}</span
										>{/each}</span
								>{#each held as l, n (n)}{@render glyph(l, 'lyric-held')}{/each}</span
							>{:else}{@render glyph(w, '', !wholeLine)}{/if}{/each}</span
				>{g[g.length - 1].text.endsWith(' ') ? ' ' : ''}{/each}
		{:else}
			<span class="text-foreground">{romanOf(lines?.[i]) || lines?.[i]?.text.trim()}</span>
		{/if}
	</span>
{/snippet}

{#snippet glyph(w: api.LyricWord, extra: string, lit = true)}<span
		class="inline-block {lit
			? 'bg-clip-text text-transparent [-webkit-text-fill-color:transparent]'
			: ''} {extra} {lit && extra && ms >= w.start_ms ? 'sung' : ''}"
		style={!lit
			? undefined
			: appearance.enhancedLyrics
				? enhancedWordStyle(w, ms, still.current)
				: sweep(w, ms)}>{w.text.trimEnd()}</span
	>{/snippet}
