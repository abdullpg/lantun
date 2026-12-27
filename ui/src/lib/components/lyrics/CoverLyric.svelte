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

	// The line being sung, under the now-playing cover (the Android app's CoverLyricLine) and in the
	// mini player's island. The slot is the same height whatever line it holds, so the title under it
	// never moves when a line ends. Each line stays on one row: a long one slides with the singer
	// (`OneLine`) instead of wrapping. Word-synced
	// lines light as they are sung; line-synced ones show whole. Its own Romanized setting
	// (`coverLyricRomanized`) swaps the line for its reading: two lines hold one script, not both.
	// The sizes are in `em` off the font size set here, which NowPlaying's title budget (`ART_SIDE`)
	// counts. Clicking it opens the lyrics.
	// `floating`: the floating lyrics window (FloatingLyrics). It sizes the text itself, and no video
	// shares that window, so the translation never steps aside for one.
	// `island`: the mini player's island. The newest line only, centred, with no translation.
	let { onopen, floating = false, island = false }: { onopen?: () => void; floating?: boolean; island?: boolean } =
		$props();

	// Asked only when nothing in this window has the song's lyrics yet. The lyrics tab asks too when
	// it is open, and `lyricsFor` makes the two one request.
	$effect(() => {
		const now = playback.now;
		if (!now || nowLyrics.id === now.videoId) return;
		// A failed fetch counts as none, so nothing waits on it for good (the floating window
		// would say "Looking for lyrics" forever).
		lyricsFor(now).then(
			(l) => setNowLyrics(now.videoId, l),
			() => setNowLyrics(now.videoId, null)
		);
	});
	// The cache brought the song's lyrics up to date behind the ones on screen (`refresh_stale`).
	$effect(() => {
		const sub = api.onLyricsUpdated((id) => {
			const now = playback.now;
			if (now?.videoId === id) lyricsFor(now).then((l) => setNowLyrics(id, l), () => {});
		});
		return () => void sub.then((u) => u());
	});

	const lyrics = $derived(nowLyrics.id === playback.now?.videoId ? nowLyrics.lyrics : null);
	const lines = $derived(lyrics?.synced && !lyrics.instrumental ? lyrics.lines : null);
	// The frame clock is for the sweep and nothing else (docs/UI-PERFORMANCE.md), and theater mode
	// covers this view.
	const worded = $derived(
		!!lines && (appearance.lyricsWordByWord || lines.some((l) => l.words?.length))
	);

	// mpv's position arrives ~4x a second; run a local clock on from each tick so the sweep moves
	// every frame, at the song's speed. Same clock as LyricsView's.
	let pos = $state(playback.position);
	let anchor: Anchor | undefined;
	$effect(() => {
		const base = playback.position;
		if (playback.paused || !worded || ui.theaterOpen || !view.visible) {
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

	// Last line whose cue has passed (lines arrive sorted), held until the next one starts.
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
	// A song without synced lyrics closes the slot, leaving the cover and the title their old gap.
	// Only an answer moves it: while the next song's lyrics load it stays as it was, or every change
	// between two songs with lyrics would close and reopen it.
	let wasOpen = false;
	const open = $derived.by(() => {
		if (nowLyrics.id === playback.now?.videoId) wasOpen = !!lines;
		return wasOpen;
	});
	const text = $derived(line && !isGap(line.text) ? line.text.trim() : '');
	// The break on screen: the intro, or a line with nothing to sing.
	const gapFrom = $derived(line?.time_ms ?? 0);
	const gapTo = $derived(
		lines?.[at + 1]?.time_ms ?? line?.end_time_ms ?? Math.max(gapFrom, playback.duration * 1000)
	);

	// The translation, under the same rules as the lyrics tab: its toggle, ours hidden once
	// translating is switched off, and none that only repeats the line.
	const translationOf = (l: api.LyricLine | undefined) => {
		const t = l?.translation?.trim();
		return t && t.toLowerCase() !== l?.text.trim().toLowerCase() ? t : undefined;
	};
	// For the whole song, not per line, so the title below doesn't hop between lines.
	const translated = $derived(
		(floating || !showVideo()) &&
			lyricPrefs.translated &&
			(playerPrefs.lyricsTranslate || !lyrics?.translated_to) &&
			!!lines?.some((l) => translationOf(l))
	);
	/** Whole-line lyrics: the line lights as it is sung, so no word here is painted. */
	const wholeLine = $derived(appearance.lyricsWholeLine);
	const romanOf = (l: api.LyricLine | undefined) =>
		appearance.coverLyricRomanized ? l?.romanized?.trim() : undefined;
	// Background vocals stay in the lyrics tab: here they'd read as part of the lead line. A line
	// that is nothing but them (an "Oh, oh" answering the lead) sweeps them, or it would show flat.
	const lead = (all: api.LyricWord[]) => {
		const sung = all.filter((w) => !w.bg);
		return sung.length ? sung : all;
	};
	function wordsFor(i: number): api.LyricWord[] {
		const l = lines?.[i];
		if (!l || isGap(l.text)) return [];
		let sung = lead(l.words ?? []);
		if (!sung.length && appearance.lyricsWordByWord) sung = estimateWords(lines!, i, l.text.trim());
		const roman = romanOf(l);
		if (!roman) return sung;
		if (l.romanized_words?.length) return lead(l.romanized_words);
		// Our own reading is timed to nothing (only Apple's is). Under a word-synced line it shares
		// the line's sung span out by length, so it still sweeps; under a line-synced one it shows whole.
		if (!sung.length) return [];
		const parts = roman.split(/\s+/);
		const from = sung[0].start_ms;
		const per = (sung[sung.length - 1].end_ms - from) / parts.reduce((n, p) => n + p.length, 0);
		let cursor = from;
		return parts.map((p, i) => ({
			text: i < parts.length - 1 ? `${p} ` : p,
			start_ms: cursor,
			end_ms: (cursor += p.length * per)
		}));
	}
	// The lines sharing the slot: the newest, and up to two before it that are sung alongside it (a
	// shared cue, a duet), not for the instant a held note takes to let go. A string, so nothing is
	// redrawn until the set changes. Own ends only: a tail of background vocals is not shown here.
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

	// The floating window shows the line that comes next, small, under the sung one.
	const next = $derived(lines?.[at + 1]);
	const neighbour = (l: api.LyricLine) =>
		(appearance.coverLyricRomanized && l.romanized?.trim()) || (isGap(l.text) ? '♪' : l.text.trim());

	/** How far through line `i` the singer is: by its words, or by its time when it has none. */
	function focusOf(i: number, words: api.LyricWord[]): number {
		if (words.length) return lineFocus(words, ms);
		const from = lines?.[i]?.time_ms;
		if (from === undefined) return 0;
		const to = lines?.[i + 1]?.time_ms ?? from + 4000;
		return lineFocus([{ text: lines![i].text, start_ms: from, end_ms: to }], ms);
	}

	// A change of key is a new line rising in. Before the first line and in an instrumental break the
	// slot holds the break's dots, so an intro doesn't read as a song without lyrics, or as lyrics
	// still loading.
	const key = $derived(!lines ? '' : `${nowLyrics.id}:${togetherKey}`);

	const still = new MediaQuery('prefers-reduced-motion: reduce');
	// Long enough for the landing to be seen, short enough that fast lines don't queue.
	const dur = $derived(still.current ? 0 : motionMs(620));

	/** The handoff between two lines (Better Lyrics' one-line stage). The old line leaves at once,
	 *  rising and shrinking a little; the new one follows 100 ms behind from below, passes its place
	 *  slightly and settles. The two share the cell, so the quick fade out is what keeps them from
	 *  reading as one smear. `lag` holds a supporting line back a little longer. */
	function handoff(_: Element, { out, lag = 0 }: { out: boolean; lag?: number }) {
		return {
			delay: out || !dur ? 0 : motionMs(100 + lag),
			duration: out ? Math.min(dur, motionMs(300)) : dur,
			// `t` runs 0 to 1 coming in and 1 to 0 going out.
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
		<!-- One type size for every line: a long one slides, it never wraps or shrinks. -->
		<div data-floating-lyric class="w-full lyric-font font-heading leading-[1.3] font-bold">
			<div class="grid h-[2.6em] items-center">
				{#key key}
					<span in:handoff={{ out: false }} out:handoff={{ out: true }} class="[grid-area:1/1] min-w-0" dir="auto">
						<!-- Marked like a line of the player, so the chosen lyric effect paints it too. -->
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
	<!-- Open, the padding plus the two lines; closed, the padding alone, which with the title's own
	     margin is the gap the two had before this line existed. It glides between them, except under a
	     video: mpv's picture on Linux cannot follow a box that moves every frame (see `holeFor`). -->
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
			<!-- The old line and the new share the one cell while they cross: the new one rises in from a
			     third of the slot below as the old one rises away, the way the lyrics tab scrolls. Spans,
			     not divs: a button holds phrasing content only. -->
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
		<!-- Sung together, each voice gets one row of its own; three share the two rows' room. -->
		{#each shown as i (i)}
			{@const size = shown.length > 2 ? 'text-[0.78em] leading-[1.15]' : ''}
			<OneLine focus={focusOf(i, wordsFor(i))} centred={island || floating}>
				{@render voiceLine(i, `text-start ${size}`)}
			</OneLine>
		{/each}
		{@const meaning = translated && !island ? shown.map((i) => translationOf(lines?.[i])).filter(Boolean).join(' / ') : ''}
		{#if meaning}
			<!-- The translation keeps pace with its line, by the same share of the way along. -->
			<OneLine focus={focusOf(shown[shown.length - 1], wordsFor(shown[shown.length - 1]))} centred={floating}>
				<span dir="auto" class="text-start font-medium text-muted-foreground {floating ? 'text-[0.6em] opacity-75' : 'text-[0.8em]'}">{meaning}</span>
			</OneLine>
		{/if}
	{/if}
{/snippet}

{#snippet voiceLine(i: number, rows: string)}
	{@const words = wordsFor(i)}
	<span class="{rows} {wholeLine ? 'text-foreground' : ''}">
		{#if words.length}
			<!-- Each word lights the way it does in the lyrics tab (`lyricmotion.ts`), a held note
			     letter by letter, cresting and glowing. With whole-line lyrics the words stay, for
			     the lead line's own colour, and nothing is painted. -->
			<!-- A word split on `|` is one nowrap box (`groups`), so the clamp wraps between words,
			     never between its halves. -->
			{#each groups(words) as g, gi (gi)}<span class={g.length > 1 ? 'whitespace-nowrap' : undefined}
					>{#each g as w, k (k)}{@const held = wholeLine || appearance.enhancedLyrics ? null : letters(w)}{#if held}<span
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
<!-- Theme tokens both, opaque: a translucent colour composites glyph by glyph. Unpainted (whole-line
     lyrics), the word is plain text and takes the line's own colour. -->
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
