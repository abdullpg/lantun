<script module lang="ts">

	// Romanization (#202) and translations (#329) are one switch each: on stays on across every song
	// until it is turned off. Shared by every lyrics view and the lyric editor's hint (#676), and the
	// `storage` event carries a change over to the mini player window. Translations start on, the
	// way they always showed.
	const KEYS = { romanized: 'lyrics_romanized', translated: 'lyrics_translated' } as const;
	type Pref = keyof typeof KEYS;
	const DEFAULTS: Record<Pref, boolean> = { romanized: false, translated: true };
	const SIZE_KEY = 'lyrics_size';
	const SIZES = [0.85, 1, 1.15, 1.3, 1.5];

	function loadSize(): number {
		try {
			const v = Number(localStorage.getItem(SIZE_KEY));
			return SIZES.includes(v) ? v : 1;
		} catch {
			return 1;
		}
	}

	const size = $state({ value: loadSize() });

	function nudgeSize(delta: number) {
		const next = SIZES[SIZES.indexOf(size.value) + delta];
		if (next === undefined) return;
		size.value = next;
		try {
			setWebPref(SIZE_KEY, String(next));
		} catch {
			// Private storage: the size still applies for this session.
		}
	}

	function load(pref: Pref): boolean {
		try {
			const v = localStorage.getItem(KEYS[pref]);
			return v === null ? DEFAULTS[pref] : v === '1';
		} catch {
			return DEFAULTS[pref];
		}
	}

	export const prefs = $state({
		romanized: load('romanized'),
		translated: load('translated')
	});
	window.addEventListener('storage', (e) => {
		for (const pref of Object.keys(KEYS) as Pref[]) if (e.key === KEYS[pref]) prefs[pref] = load(pref);
		if (e.key === SIZE_KEY) size.value = loadSize();
	});

	/** Whether the window has had focus since the app started (it may start into the tray). */
	let windowSeen = false;

	export function toggle(pref: Pref) {
		prefs[pref] = !prefs[pref];
		try {
			setWebPref(KEYS[pref], prefs[pref] ? '1' : '0');
		} catch {
			// Private storage: the toggle still works for this session.
		}
	}
</script>

<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { on } from 'svelte/events';
	import { setWebPref } from '$lib/system/webprefs';
	import { MediaQuery } from 'svelte/reactivity';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import {
		CharacterPhoneticIcon,
		MinusSignIcon,
		PlusSignIcon,
		SubtitleIcon, Search01Icon,
		TextFontIcon,
		TranslateIcon
	} from '@hugeicons/core-free-icons';
	import * as api from '$lib/api';
	import { playback, prefs as playerPrefs, toast } from '$lib/player/player.svelte';
	import { currentLocale, t } from '$lib/i18n.svelte';
	import { appearance, motionMs, setAppearance, LYRIC_ALIGNS } from '$lib/theme/theme.svelte';
	import { slideMark } from '$lib/motion/slidemark';
	import { isGap } from '$lib/lyrics/lyricgap';
	import LyricGap from './LyricGap.svelte';
	import { isQuoted, toggleQuote } from '$lib/lyrics/quotes.svelte';
	import LimusicLoader from '../shell/LimusicLoader.svelte';
	import * as Popover from '$lib/components/ui/popover';
	import LyricsSourcePicker from './LyricsSourcePicker.svelte';
	import KaraokeButton from '../player/KaraokeButton.svelte';
	import LyricsFileButton from './LyricsFileButton.svelte';
	import { link } from '$lib/integrations/link.svelte';
	import { selfScroll } from '$lib/system/scrolling';
	import { enhancedWordStyle } from '$lib/lyrics/wordstyle';
	import { groups, turns, voices, releases } from '$lib/lyrics/lyricvoices';
	import { durationSecs, lyricsFor, nowLyrics, setNowLyrics } from '$lib/lyrics/nowlyrics.svelte';
	import { SCROLL_EASE, clockAt, estimateWords, glowing, letters, reanchor, restingTop, scrollMs, sweep as sweepStyle, type Anchor } from '$lib/lyrics/lyricmotion';
	import { frames } from '$lib/motion/frames';
	import { view } from '$lib/system/video.svelte';

	// `expanded` only sizes the type and centres the column. The owner of the extra room (the side
	// panel, or the now-playing view) decides how much there is. Toggling it must not remount this
	// component, or the lyrics refetch and the scroll position is lost.
	// `compact` is the mini-player: a ~220px column with no room for the source footer. It only shrinks the type and chrome; the sync/auto-scroll logic is identical.
	// `missing` says the playing song has nothing to read (none found, or instrumental). It changes
	// only when a fetch answers, never while the next one loads, so theater can lay out on it.
	// `preview` shows these lyrics in place of the song's own, with no footer: the lyric editor's
	// look at a draft, drawn by the same code that will draw it once it is published.
	let {
		expanded = false,
		compact = false,
		missing = $bindable(false),
		preview,
		footerHost = null
	}: {
		expanded?: boolean;
		compact?: boolean;
		missing?: boolean;
		preview?: api.Lyrics;
		/** Where to seat the source footer instead of under the lyrics: theater's top strip holds it
		 *  as an island. Moved, not copied, so its picker and switches keep their state. */
		footerHost?: HTMLElement | null;
	} = $props();

	let lyrics = $state<api.Lyrics | null>(null);
	let loading = $state(true);
	let scroller: HTMLElement | undefined = $state();

	// New words rise into place: a track change, or lyrics arriving a moment after it.
	// Once a song. The other lyric views (the stage behind the player, the line under the cover) hand
	// the same words back as a new object, and replaying on that looked like the view jumping.
	let risen: string | undefined;
	$effect(() => {
		const ms = motionMs(600);
		if (lyrics && ms && risen !== requested && (risen = requested) !== undefined)
			scroller?.animate([{ opacity: 0, translate: '0 28px' }, { opacity: 1, translate: '0 0' }], {
				duration: ms,
				easing: 'cubic-bezier(0.22, 1, 0.36, 1)'
			});
	});

	const canRomanize = $derived(!!lyrics?.lines.some((l) => l.romanized));
	const showRomanized = $derived(canRomanize && prefs.romanized);
	// With translation switched off in Settings ours are hidden at once; ones the lyrics came with stay.
	const canTranslate = $derived(
		(playerPrefs.lyricsTranslate || !lyrics?.translated_to) &&
			!!lyrics?.lines.some((l) => l.translation)
	);
	const showTranslation = $derived(canTranslate && prefs.translated);
	/** Where each line sits and which of its words are background vocals. Null for a lyric with
	 *  neither (most of them): its lines are drawn by the same markup as before, with nothing
	 *  added. Worked out once per lyric, never per frame. */
	const voice = $derived(lyrics?.synced ? voices(lyrics.lines) : null);
	/** Two singers: where there is room (the enlarged views), each also keeps off the other's
	 *  edge, so the turns read at a glance. A side panel is too narrow to give any width away. */
	const duet = $derived(!!voice?.some((v) => v.far));
	/** The singer's name above the first line of each turn (#768). Null for a lyric that names
	 *  nobody, which is every lyric but some of Limusic's. */
	const turn = $derived(lyrics?.synced ? turns(lyrics.lines, lyrics.singers) : null);
	const enhanced = $derived(appearance.enhancedLyrics);
	/** The whole line lights up as it is sung: the word markup stays, so the background vocals,
	 *  the duet sides and the wrapping are drawn as they always are, but no word is painted and
	 *  nothing lights letter by letter. */
	const wholeLine = $derived(appearance.lyricsWholeLine);
	const animateSynced = $derived(appearance.lyricsWordByWord);
	const reducedMotion = new MediaQuery('prefers-reduced-motion: reduce');
	/** No word motion: the OS asks for it, or Motion is off. */
	const still = $derived(reducedMotion.current || appearance.motion === 'off');
	// Nothing to resize on an instrumental or a song with no lyrics at all.
	const canResize = $derived(!!lyrics && !lyrics.instrumental);
	/** "115%". Locale formatting, so no i18n key and no `%` to place. */
	const sizeLabel = $derived(
		new Intl.NumberFormat(currentLocale.id, { style: 'percent' }).format(size.value)
	);
	const sizeChanged = $derived(size.value !== 1);
	/** This song's timing nudge, from the source picker. Positive holds the lyrics back. */
	const offsetMs = $derived(lyrics?.offset_ms ?? 0);
	let pickerOpen = $state(false);

	/** What the source picker asks the providers about. mpv's length stands in when the queue item
	 *  has none: by the time anyone opens the picker, the song is the one playing. */
	const track = $derived.by((): api.LyricsTrack | null => {
		const now = playback.now;
		if (!now) return null;
		return {
			videoId: now.videoId,
			title: now.title,
			artists: now.artists,
			album: now.album ?? undefined,
			duration: durationSecs(now.duration) ?? (playback.duration > 0 ? playback.duration : undefined)
		};
	});

	const showFooter = $derived(!!track && !loading && !compact && !preview);

	/** Moves the footer into `host` while seated, and puts it back in its original slot when `footerHost` clears. */
	const seat = (host: HTMLElement) => (node: HTMLElement) => {
		const home = node.parentNode;
		const before = node.nextSibling;
		host.appendChild(node);
		return () => {
			if (home?.isConnected && untrack(() => showFooter)) {
				if (before && before.parentNode === home) home.insertBefore(node, before);
				else home.appendChild(node);
			} else {
				node.remove();
			}
		};
	};

	function onPicked(l: api.Lyrics | null, videoId: string) {
		if (requested !== videoId) return; // the song moved on while it was being fetched
		lyrics = l;
		missing = !l || l.instrumental;
		hasScrolled = false;
		setNowLyrics(videoId, l);
	}

	// videoId of the fetch whose result is (or will be) shown — guards stale responses.
	let requested = '';

	// Shared with the line under the now-playing cover, which writes and reads the same answer.
	const ask = (now: NonNullable<typeof playback.now>) =>
		lyricsFor(now).then((l) => (setNowLyrics(now.videoId, l), l));

	// The cache brought this song's lyrics up to date behind the ones on screen (`refresh_stale`):
	// swap them in where they are, with no loading state and no jump.
	$effect(() => {
		if (preview) return;
		const sub = api.onLyricsUpdated((id) => {
			const now = playback.now;
			if (!now || now.videoId !== id || requested !== id) return;
			ask(now)
				.then((l) => {
					if (requested !== id) return;
					lyrics = l;
					missing = !l || l.instrumental;
				})
				.catch(() => {});
		});
		return () => void sub.then((u) => u());
	});

	// Translations arrive asynchronously after the initial lyric fetch. Keep this view's
	// local render model attached to the shared model so every mounted view updates in-place, just
	// like Liner's lyric store subscribers, without a refetch or scroll reset.
	$effect(() => {
		const id = nowLyrics.id;
		const updated = nowLyrics.lyrics;
		if (preview || !id || id !== requested || updated === lyrics) return;
		lyrics = updated;
		missing = !updated || updated.instrumental;
	});

	$effect(() => {
		if (preview) {
			requested = '';
			lyrics = preview;
			loading = false;
			return;
		}
		const now = playback.now;
		if (!now) {
			requested = '';
			lyrics = null;
			loading = false;
			return;
		}
		if (now.videoId === requested) return;
		const id = (requested = now.videoId);
		loading = true;
		lyrics = null;
		ask(now)
			.then((l) => {
				if (requested !== id) return;
				lyrics = l;
				missing = !l || l.instrumental;
				loading = false;
				hasScrolled = false; // first positioning on a new track is an instant jump
			})
			.catch(() => {
				if (requested !== id) return;
				missing = true;
				loading = false;
			});
	});

	/** Last synced line whose cue has passed by `ms` (lines arrive sorted by time). */
	function lineAt(ms: number): number {
		if (!lyrics?.synced) return -1;
		let i = -1;
		for (let j = 0; j < lyrics.lines.length; j++) {
			const t = lyrics.lines[j].time_ms;
			if (t === undefined) continue;
			if (t > ms) break;
			i = j;
		}
		return i;
	}
	const activeIndex = $derived.by(() => lineAt(posMs));
	/** When each line stops being lit (`lyricvoices.releases`). Once per lyric, not per frame. */
	const ends = $derived(releases(lyrics?.synced ? lyrics.lines : [], voice));
	/** Every line still being sung (a duet, a note held into the next line), as Liner does it. A
	 *  string, so the rows are only redrawn when the set changes and not on every frame. */
	const activeKey = $derived.by(() => {
		const on: number[] = [];
		for (let i = Math.max(0, activeIndex - 6); i <= activeIndex; i++) {
			if (i >= 0 && lyrics?.lines[i].time_ms !== undefined && posMs < ends[i]) on.push(i);
		}
		return on.join(',');
	});
	const activeLines = $derived(new Set(activeKey ? activeKey.split(',').map(Number) : []));
	// What the view centres on: the first and last line of everything being sung, as "first,last".
	// Two or three lit at once (a duet, a held note under the next line) move as one block. Read half
	// a second ahead, so a line lands as the singer reaches it rather than sliding in under the first
	// word; its highlight still waits for its cue.
	const focus = $derived.by(() => {
		const at = posMs + 500;
		const last = lineAt(at);
		if (last < 0) return '';
		let first = last;
		for (let i = last - 1; i >= Math.max(0, last - 6); i--) {
			if (lyrics?.lines[i].time_ms !== undefined && at < ends[i]) first = i;
		}
		return `${first},${last}`;
	});

	let hasScrolled = false;
	/** The reader is scrolling (wheel or touch). Auto-scroll waits until 5s after the
	 *  last of it; the word sweep keeps running. Only the line
	 *  transitions stop: lines passing under the pointer would each start a hover fade (measured:
	 *  2 to 4 times the style work while scrolling). Clearing it is the way back: the placement effect below glides to the sung
	 *  line, the same motion as auto-scroll. WebKitGTK's own smooth `scrollTo` crossed a long way back
	 *  in a few 100-600px steps, a jump. */
	let browsing = $state(false);
	let browsingTimer: ReturnType<typeof setTimeout> | undefined;
	function stopBrowsing() {
		browsing = false;
	}
	function onUserScroll() {
		browsing = true;
		clearTimeout(browsingTimer);
		browsingTimer = setTimeout(stopBrowsing, 2000);
		// A glide still running would keep moving the lines against the wheel.
		for (const a of gliding) a.cancel();
		gliding = [];
	}
	/** Every scroll the reader drives keeps them browsing: a touchpad's coast
	 *  sends no wheel after the first. Ours never run while they browse, so none counts. */
	function onScroll() {
		if (!browsing) return;
		clearTimeout(browsingTimer);
		browsingTimer = setTimeout(stopBrowsing, 2000);
	}
	// Passive, which an `onwheel` attribute is not in Svelte: a wheel listener that may cancel the
	// scroll makes the engine wait for the main thread before every wheel scroll over the lyrics,
	// so the reader's scroll stuttered whenever a frame was busy (docs/UI-PERFORMANCE.md).
	$effect(() => {
		if (scroller) return on(scroller, 'wheel', onUserScroll, { passive: true });
	});

	// A scroller with no size yet (a tab or window still hidden, a layout not run) is placed as soon
	// as it gets one. Only then: theater grows the column into the dock's room each time the dock
	// fades, and re-centring on that would nudge every line it was meant to leave alone.
	$effect(() => {
		const box = scroller;
		if (!box) return;
		let unsized = true;
		const watch = new ResizeObserver(() => {
			const was = unsized;
			unsized = box.clientHeight === 0;
			const on = untrack(() => focus);
			if (was && !unsized && on && !untrack(() => browsing)) {
				settleUntil = performance.now() + 1500;
				glide(box, on, false);
			}
		});
		watch.observe(box);
		return () => watch.disconnect();
	});

	// Lines built while the window is hidden (started into the tray) came up without their blur and
	// glide until the next song rebuilt them, as reported on WebKitGTK. So build them again when the
	// window is first seen, and each time it comes back.
	let shownRound = $state(0);
	onMount(() => {
		// Only until the window has been seen once: rebuilding on every return threw the scroll to
		// the top and back each time.
		if (windowSeen || document.hasFocus()) {
			windowSeen = true;
			return;
		}
		const rebuild = () => {
			if (windowSeen) return;
			windowSeen = true;
			shownRound++;
		};
		window.addEventListener('focus', rebuild, { once: true });
		return () => window.removeEventListener('focus', rebuild);
	});
	onMount(() => () => clearTimeout(browsingTimer));

	let wasLayout: string | undefined;
	/** Until when a placement still counts as opening the view (and so jumps rather than glides). */
	let settleUntil = 0;

	$effect(() => {
		const on = focus;
		// New lines (a song, a source, translations arriving) re-centre: their heights moved.
		void lyrics;
		// A new width, font or romanized/translated lines jump into place rather than glide across
		// it, and so does the first placement (`shownRound` included: the lines were rebuilt).
		const layout = `${expanded} ${showRomanized} ${showTranslation} ${size.value} ${shownRound}`;
		if (layout !== wasLayout) {
			wasLayout = layout;
			hasScrolled = false;
		}
		if (!on || !scroller || browsing) return;
		// The first placement is instant, so the view opens on the sung line instead of on the top
		// and then a scroll down to it. No size yet: the ResizeObserver above places it once there is.
		// The widget windows hydrate their position a moment after mount: the line it names then is
		// still part of opening, so it settles instantly too instead of gliding down from the top.
		const sized = scroller.clientHeight > 0;
		if (!hasScrolled && sized) settleUntil = performance.now() + 1500;
		if (hasScrolled && performance.now() >= settleUntil) glide(scroller, on, true);
		else if (sized) glide(scroller, on, false);
		hasScrolled = true;
	});

	/** The line glides that are still running, so a jump can stop them. */
	let gliding: Animation[] = [];

	/** Centres the lines `on` names ("first,last") (`restingTop`).
	 *  The scroller jumps there at once and every line on screen eases from where it was, each on its
	 *  own time (`scrollMs`), Better Lyrics' scroll. A glide that starts while one runs adds to it
	 *  (`composite: 'add'`), so lines that come fast keep moving instead of restarting from rest.
	 *  Positions are layout ones (`offsetTop`, the scroller is `relative` so it is their offsetParent),
	 *  which neither a running glide's `translate` nor a line's `scale` moves.
	 *  Scrolls the scroller itself, never `scrollIntoView`: that walks up and scrolls every
	 *  scrollable ancestor too, including theater mode's `overflow-hidden` grid (issue #168). */
	function glide(box: HTMLElement, on: string, smooth: boolean) {
		const rows = box.querySelectorAll<HTMLElement>('[data-line]');
		const [first, i] = on.split(',').map(Number);
		const line = rows[i];
		const head = rows[first];
		if (!line || !head) return;
		const h = box.clientHeight;
		const from = box.scrollTop;
		const to = restingTop(head.offsetTop, line.offsetTop + line.offsetHeight - head.offsetTop, h, box.scrollHeight);
		const delta = to - from;
		if (Math.abs(delta) < 1) return;
		selfScroll(box, to); // not the reader scrolling: the decorations keep drawing
		box.scrollTo({ top: to, behavior: 'instant' });
		gliding = gliding.filter((a) => a.playState === 'running');
		// Calm shortens the glide, off (and the OS's reduced motion) jumps.
		if (!smooth || !motionMs(1000)) {
			for (const a of gliding) a.cancel();
			gliding = [];
			return;
		}
		// From a viewport away at most, so a long way back after a seek or a manual scroll moves
		// what will be on screen, not every line in between.
		const shift = Math.max(-h, Math.min(h, delta));
		// A jump of several lines tightens the stagger, so the lines don't run into each other.
		const near = [rows[i - 1], rows[i + 1]]
			.filter(Boolean)
			.map((r) => Math.abs(r.offsetTop - line.offsetTop));
		const step = near.length ? Math.min(...near) : line.offsetHeight;
		const stagger = Math.min(1, step / Math.abs(delta));
		const base = scrollMs(0, false);
		// A row still gliding may be on screen only by its glide, so it takes the next one whatever
		// its layout position says, or it would jump by the scroll.
		const moving = new Set(gliding.map((a) => (a.effect as KeyframeEffect | null)?.target));
		rows.forEach((row, j) => {
			const top = row.offsetTop - to;
			const off =
				Math.max(top, top + shift) + row.offsetHeight < 0 || Math.min(top, top + shift) > h;
			if (off && !moving.has(row)) return;
			const rel = j - i;
			const ahead = delta > 0 ? rel < 0 : rel > 0;
			gliding.push(
				row.animate([{ translate: `0 ${shift}px` }, { translate: '0 0' }], {
					duration: motionMs(base + (scrollMs(rel, ahead) - base) * stagger),
					easing: SCROLL_EASE,
					composite: 'add'
				})
			);
		});
	}

	/** The translation worth showing: one that only repeats the line ("Yeah") is noise. */
	function translationOf(line: api.LyricLine): string | undefined {
		const t = line.translation?.trim();
		return t && t.toLowerCase() !== line.text.trim().toLowerCase() ? t : undefined;
	}

	const quoteSecs = (line: api.LyricLine) => Math.max(0, ((line.time_ms ?? 0) + offsetMs) / 1000);
	/** Right-click keeps the line (or lets it go). The queue row is what a later play needs. */
	function keepLine(e: MouseEvent, line: api.LyricLine) {
		const song = playback.queue.items[playback.queue.currentIndex];
		if (line.time_ms === undefined || !line.text.trim() || song?.video_id !== playback.now?.videoId) return;
		e.preventDefault();
		e.stopPropagation();
		const kept = toggleQuote(song!, quoteSecs(line), line.text.trim());
		toast.success(t(kept ? 'quotes.kept' : 'quotes.dropped'));
	}

	function seekTo(line: api.LyricLine) {
		if (line.time_ms === undefined) return;
		const secs = Math.max(0, (line.time_ms + offsetMs) / 1000);
		playback.position = secs; // optimistic — the mpv tick confirms
		playback.positionAt = performance.now();
		browsing = false; // the view goes along with the seek
		clearTimeout(browsingTimer);
		api.seek(secs);
	}

	// mpv's position arrives ~4x a second. Run a local clock forward from each one so the karaoke
	// sweep moves every frame instead of stepping four times a second.
	let interpolatedPosSecs = $state(playback.position);

	/** The rAF clock exists for the word sweep and nothing else. Unsynced lyrics have no cues, and
	 *  line-level-only lyrics move at most once a line, so both are served perfectly well by the
	 *  position tick they already get unless "also animate synced lyrics" estimates word timing for
	 *  them. Without this gate the loop ran at refresh rate for any mounted lyrics panel, on every
	 *  track, for the whole session, which meant the app never reached an idle frame. */
	const needsFrameClock = $derived(
		!!lyrics?.synced &&
			(lyrics.lines.some(
				(l) =>
					(l.words?.length ?? 0) > 0 ||
					(showRomanized && (l.romanized_words?.length ?? 0) > 0)
			) ||
				animateSynced)
	);

	let anchor: Anchor | undefined;
	$effect(() => {
		const pos = playback.position;
		if (playback.paused || !needsFrameClock || !view.visible) {
			anchor = undefined;
			interpolatedPosSecs = pos;
			return;
		}
		// The song moves `speed` seconds a second.
		const a = (anchor = reanchor(anchor, pos, performance.now(), playback.speed));
		return frames(() => (interpolatedPosSecs = clockAt(a, performance.now())));
	});

	const posMs = $derived(interpolatedPosSecs * 1000 - offsetMs);

	function getLineWords(line: api.LyricLine, index: number, text?: string): api.LyricWord[] {
		if (!text && line.words && line.words.length > 0) return line.words;
		if (text && line.romanized_words && line.romanized_words.length > 0) return line.romanized_words;
		if (!animateSynced || !lyrics) return [];
		return estimateWords(lyrics.lines, index, text ?? line.text);
	}
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -- handlers only detect scroll intent -->
<div
	bind:this={scroller}
	style="font-size:{size.value}rem"
	onscroll={onScroll}
	ontouchmove={onUserScroll}
	data-lyrics-scroll
	data-browsing={browsing || undefined}
	class="relative min-h-0 flex-1 overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden {browsing ? '[html:not(.chromium)_&_[data-line]]:!transition-none [&_[data-line]]:!blur-none' : ''} {compact
		? 'px-2'
		: expanded
			? 'px-10 py-6'
			: 'px-5 py-6'}"
>
	{#if loading}
		<div class="flex h-full items-center justify-center">
			<LimusicLoader class={compact ? 'size-8' : 'size-14'} />
		</div>
	{:else if lyrics?.instrumental}
		<!-- The whole song is the break: the dots fill over its length. -->
		<div class="flex flex-col items-center gap-3 py-8 text-4xl">
			<LyricGap from={0} to={playback.duration * 1000} pos={posMs} active paused={playback.paused} />
			<p class="text-lg text-muted-foreground" aria-hidden="true">{t('lyrics.instrumental')}</p>
		</div>
	{:else if lyrics && lyrics.synced}
		<!-- Bottom padding only, so the last lines can still center-scroll. A matching top padding
		     would put half a panel of void above line 1, which is all you see until the song has
		     played far enough to scroll past it (issue #201). Instead the opening lines sit at the
		     top and centering starts once there is room above, the way every other lyrics view
		     behaves. -->
		<div class="pb-[55vh] {expanded ? 'mx-auto max-w-3xl' : ''}">
			{#key shownRound}
				<!-- The wait for the first line. Not a `data-line`: the glide counts those. -->
				{@const first = lyrics.lines[0]}
				{#if (first?.time_ms ?? 0) >= 3000 && !isGap(first.text)}
					<div data-lyric-plain class="py-2 {expanded ? 'text-[1.875em]' : compact ? 'text-[0.875em]' : 'text-[1.25em]'}">
						<LyricGap
							from={0}
							to={first.time_ms ?? 0}
							pos={posMs}
							active={activeIndex < 0}
							done={activeIndex >= 0}
							paused={playback.paused}
						/>
					</div>
				{/if}
			{#each lyrics.lines as line, i (i)}
				{@const isActive = activeLines.has(i)}
				{@const isPast = i < activeIndex && !isActive}
				<!-- With whole-line lyrics nothing is painted word by word. -->
				{@const lit = isActive && !wholeLine}
				<!-- A held note's halo stays a line longer than the sweep, so the note it ends a
				     line on lets go of its glow after the next line has started. -->
				{@const halo = isActive || i === activeIndex - 1}
				{@const words = getLineWords(line, i)}
				{@const romWords =
					showRomanized && line.romanized ? getLineWords(line, i, line.romanized) : []}
				{@const v = voice?.[i]}
				<!-- Depth, three steps out from the sung line: each a little smaller and softer than the last. Scale is
				     free (transform, already transitioned); the blur is a few tenths of a pixel, static, and only
				     changes when the cue does. -->
				{@const dd = Math.abs(i - activeIndex)}
				{@const depth = dd <= 1 ? 'motion-safe:scale-[0.94]' : dd === 2 ? 'motion-safe:scale-[0.91]' : 'motion-safe:scale-[0.89]'}
				<!-- Dimming is `opacity` on the line, never a translucent text colour. A colour with
				     alpha is composited glyph by glyph, so wherever two glyphs overlap the coverage
				     adds up and the overlap comes out brighter than the rest of the line: very
				     visible in scripts whose marks sit on top of the letters, Devanagari in issue
				     #191. `opacity` paints the line opaque first and fades it once, as a group.
				     Light themes dim less: the dark themes' 70% put dark grey on white at about 2.8:1,
				     90% matches the 4:1 the dark themes get. Of the dimmed lines, in light themes the next
				     line is 85% (about 3.7:1), the rest of what is coming 70% (about 2.8:1) and what has
				     been sung 45% (about 1.9:1, on purpose: it is the line you are leaving).
				     The line being sung is full size and the rest a step smaller, from the side it
				     reads from, so the active line grows into place rather than past its neighbours.
				     With motion on `scale` is always set, so a line keeps its layer while its opacity
				     crosses 1 (the opacity rule in docs/UI-PERFORMANCE.md). -->
				<button
					data-line={i}
					data-far={v?.far || undefined}
					data-duet={(duet && expanded) || undefined}
					data-quoted={(line.time_ms !== undefined && isQuoted(playback.now?.videoId, quoteSecs(line))) || undefined}
					oncontextmenu={(e) => keepLine(e, line)}
					onclick={() => seekTo(line)}
					class="block w-full cursor-pointer font-heading font-extrabold leading-tight [overflow-wrap:anywhere] lyric-line hover:text-foreground hover:opacity-100 dark:hover:opacity-100
						{v?.far ? 'origin-right text-right' : 'origin-left text-left'}
						{duet && expanded ? (v?.far ? 'pl-[14%]' : 'pr-[14%]') : ''}
						{!isActive ? depth : ''}
						{!isActive && dd <= 12
							? `${dd === 1 ? 'blur-[0.025em]' : dd === 2 ? 'blur-[0.045em]' : 'blur-[0.065em]'} hover:blur-none`
							: ''}
						{expanded ? 'py-3 text-[1.875em]' : compact ? 'py-1 text-[0.875em]' : 'py-2 text-[1.25em]'}
						{isActive
						? 'on text-foreground motion-safe:scale-[1.03]'
						: isPast
							? `text-muted-foreground ${i === activeIndex - 1 ? 'opacity-55 dark:opacity-45' : 'opacity-45 dark:opacity-35'}`
							: i === activeIndex + 1
								? 'text-muted-foreground opacity-85 dark:opacity-65'
								: 'text-muted-foreground opacity-70 dark:opacity-55'}"
				>
					{#if turn?.[i]}
						<!-- Whose turn it is, part of the line: it sits on the line's side, dims and scales
						     with it, and `glide` centres the two together. -->
						<span class="mb-[0.15em] block text-[length:max(0.5em,10px)] font-semibold tracking-wide opacity-75">
							{turn[i]}
						</span>
					{/if}
					{#if isGap(line.text)}
						<LyricGap
							from={line.time_ms ?? 0}
							to={ends[i]}
							pos={posMs}
							active={isActive}
							done={isPast}
							paused={playback.paused}
						/>
					{:else if v?.runs && words === line.words}
						<!-- Background vocals are a quieter line of their own, under the lead they
						     answer: smaller, and dimmed as a group (see the note on `opacity` above).
						     They sweep on their own timings, which overlap the lead's. -->
						{#each v.runs as run, r (r)}
							{#if run.bg}
								<span class="block py-[0.1em] text-[0.72em] font-semibold opacity-65">
									{@render sweep(run.words, lit, halo, v.far)}
								</span>
							{:else}
								{@render sweep(run.words, lit, halo, v.far)}
							{/if}
						{/each}
					{:else if words.length > 0}
						{@render sweep(words, lit, halo, v?.far)}
					{:else}
						<span>{line.text}</span>
					{/if}

					{#if showRomanized && line.romanized && !isGap(line.text)}
						<!-- Relative size, so it follows the line from the mini player to theater mode.
						     A timed reading (Apple's, or ours on a word-synced line) sweeps with the line. -->
						<span class="mt-0.5 block text-[length:max(0.62em,11px)] font-semibold">
							{#if romWords.length > 0}
								{@render sweep(romWords, lit, halo, v?.far)}
							{:else}
								{line.romanized}
							{/if}
						</span>
					{/if}

					{#if showTranslation && translationOf(line)}
						<!-- Sized with its line, so the pair reads as one block at every size. -->
						<p
							data-tr
							dir="auto"
							class="mt-1.5 text-[length:max(0.56em,11px)] leading-snug font-semibold {isActive ? 'opacity-90' : 'opacity-60'}"
						>
							{translationOf(line)}
						</p>
					{/if}
				</button>
			{/each}
			{/key}
		</div>
	{:else if lyrics}
		<div
			data-lyric-plain
			class="space-y-2 leading-relaxed text-foreground opacity-90 {expanded
				? 'mx-auto max-w-3xl text-[1.25em]'
				: compact
					? 'text-[0.75em]'
					: 'text-[0.9375em]'}"
		>
			{#each lyrics.lines as line, i (i)}
				{#if line.text}
					<div>
						<p>{line.text}</p>
						{#if showRomanized && line.romanized && !isGap(line.text)}
							<p class="text-[0.85em] text-muted-foreground">{line.romanized}</p>
						{/if}
						{#if showTranslation && translationOf(line)}
							<p dir="auto" class="text-xs text-muted-foreground" style="font-size:{(compact ? 0.6875 : 0.75) * size.value}rem">
								{translationOf(line)}
							</p>
						{/if}
					</div>
				{:else}
					<div class="h-4"></div>
				{/if}
			{/each}
		</div>
	{:else}
		<div class="flex flex-col items-center gap-1.5 py-8 text-center">
			<span class="lyric-gap-icon mb-1 text-4xl text-muted-foreground/60"><span><HugeiconsIcon icon={SubtitleIcon} class="size-full" /></span></span>
			<p class="text-sm text-muted-foreground">{t('lyrics.none_found')}</p>
			{#if !compact && track}
				<p class="max-w-64 text-xs text-muted-foreground/80">{t('lyrics.none_found_hint')}</p>
				<button
					onclick={() => (pickerOpen = true)}
					class="mt-2 flex cursor-pointer items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-medium transition-colors hover:bg-foreground/5"
				>
					<HugeiconsIcon icon={Search01Icon} class="ico-search h-3.5 w-3.5" />
					{t('lyrics.find')}
				</button>
			{/if}
		</div>
	{/if}
</div>
{#if showFooter && track}
	<div
		data-lyrics-footer
		{@attach footerHost ? seat(footerHost) : undefined}
		class="flex items-center gap-1 text-xs text-muted-foreground {footerHost ? '' : 'mt-3 border-t border-border/60 px-4 pt-2 pb-1.5'}"
	>
		<!-- The source is the switch (#23): a popover with every provider's answer for this song. -->
		<div class="flex min-w-0 flex-1">
			<LyricsSourcePicker {lyrics} {track} bind:open={pickerOpen} onchange={onPicked} />
		</div>
		<!-- Each only on lyrics that have something for it, so neither sits there dead. The mini
		     player has no footer and follows whatever was chosen here. -->
		{#if canTranslate}
			{@render prefToggle(
				'translated',
				showTranslation,
				TranslateIcon,
				t('lyrics.translation'),
				t('lyrics.translation_hint')
			)}
		{/if}
		{#if canRomanize}
			{@render prefToggle(
				'romanized',
				showRomanized,
				CharacterPhoneticIcon,
				t('lyrics.romanize'),
				t('lyrics.romanize_hint')
			)}
		{/if}
		<!-- Karaoke's switch lives here, not in the player bar (KaraokeButton.svelte). It works on
		     this desktop's player, so it goes while the bar controls a linked device. -->
		{#if !link.remote}<KaraokeButton />{/if}
		<!-- One icon, because the footer is full (the side panel is 320px). The popover holds the
		     `− 115% +` stepper; the ends go dead rather than wrapping. -->
		{#if canResize}
			<Popover.Root>
				<Popover.Trigger
					class="flex shrink-0 cursor-pointer items-center gap-1.5 rounded-full px-2 py-0.5 transition-colors hover:bg-foreground/10 hover:text-foreground data-[state=open]:bg-foreground/10 data-[state=open]:text-foreground {sizeChanged
						? 'text-primary'
						: ''}"
					title={t('lyrics.text_size_hint')}
					aria-label={t('lyrics.text_size')}
				>
					<HugeiconsIcon icon={TextFontIcon} class="ico-lyrics h-3.5 w-3.5" />
				</Popover.Trigger>
				<Popover.Content side="top" align="end" sideOffset={8} class="w-auto gap-0 p-0">
					<div class="flex items-center gap-3 px-4 py-3">
						<HugeiconsIcon icon={TextFontIcon} class="ico-lyrics h-4 w-4 shrink-0 text-muted-foreground" />
						<div class="min-w-0 flex-1">
							<p class="text-sm font-medium">{t('lyrics.text_size')}</p>
							<p class="text-xs leading-snug text-muted-foreground">
								{t('lyrics.text_size_hint')}
							</p>
						</div>
						<div class="flex shrink-0 items-center rounded-full border bg-muted/40">
							<button
								class="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
								disabled={size.value === SIZES[0]}
								aria-label={t('lyrics.text_size_smaller')}
								title={t('lyrics.text_size_smaller')}
								onclick={() => nudgeSize(-1)}
							>
								<HugeiconsIcon icon={MinusSignIcon} class="ico-drop h-3.5 w-3.5" />
							</button>
							<span
								class="w-14 text-center text-xs font-medium tabular-nums {sizeChanged
									? 'text-primary'
									: ''}"
								aria-live="polite"
							>
								{sizeLabel}
							</span>
							<button
								class="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full text-muted-foreground transition-colors hover:bg-foreground/10 hover:text-foreground disabled:pointer-events-none disabled:opacity-40"
								disabled={size.value === SIZES[SIZES.length - 1]}
								aria-label={t('lyrics.text_size_larger')}
								title={t('lyrics.text_size_larger')}
								onclick={() => nudgeSize(1)}
							>
								<HugeiconsIcon icon={PlusSignIcon} class="h-3.5 w-3.5" />
							</button>
						</div>
					</div>
					<div class="border-t px-4 py-3">
						<p class="mb-2 text-sm font-medium">{t('settings.themes.lyric_align')}</p>
						<div use:slideMark class="seg flex w-fit gap-0.5 rounded-full bg-[rgb(118_118_128/0.2)] p-0.5 [--mark-bg:var(--background)] dark:[--mark-bg:color-mix(in_oklab,var(--foreground)_18%,transparent)]">
							{#each LYRIC_ALIGNS as id (id)}
								<button
									type="button"
									onclick={() => setAppearance({ lyricAlign: id })}
									aria-pressed={appearance.lyricAlign === id}
									class="relative cursor-pointer rounded-full px-3 py-1 text-xs font-medium whitespace-nowrap {appearance.lyricAlign === id
										? 'text-foreground'
										: 'text-muted-foreground hover:text-foreground'}"
								>
									{t(`settings.themes.lyric_align_${id}`)}
								</button>
							{/each}
						</div>
					</div>
				</Popover.Content>
			</Popover.Root>
		{/if}
		<!-- Only on the user's own Limusic lyric, so most songs never show it. -->
		<LyricsFileButton {lyrics} {track} />
	</div>
{/if}

{#snippet prefToggle(pref: Pref, on: boolean, icon: typeof TranslateIcon, label: string, hint: string)}
	<button
		onclick={() => toggle(pref)}
		class="flex shrink-0 cursor-pointer items-center gap-1.5 rounded-full px-2 py-0.5 transition-colors hover:bg-foreground/10 {on
			? 'text-primary'
			: 'hover:text-foreground'}"
		aria-pressed={on}
		title={hint}
	>
		<HugeiconsIcon {icon} class="h-3.5 w-3.5" />
		{label}
	</button>
{/snippet}


<!-- Word-by-word karaoke sweep (Better Lyrics style), for the line and for the timed
     romanization under it. A word is the same element whether its line is being sung or not, so a
     change of line restyles words instead of rebuilding them. Off the active line its colour and
     dimming come from the line; on it the sweep paints it, and a held note lights, crests and
     glows letter by letter (`lyricmotion.ts`). Enhanced lyrics draw their own style and motion
     per frame instead. With whole-line lyrics the markup is the same but nothing is painted: no
     sweep, no held-note glow, and the words take the line's own colour. -->
{#snippet sweep(words: api.LyricWord[], active: boolean, halo: boolean, far = false)}
	<span class="inline-flex flex-wrap items-baseline {far ? 'justify-end' : ''}">
		{#each groups(words) as group, gIdx (gIdx)}
			{@const end = group[group.length - 1]}
			<!-- No gap after the last word: on a far-side line it would hold the text off the edge. -->
			{@const gap =
				end !== words[words.length - 1] && end.text.endsWith(' ') ? 'mr-[0.26em]' : ''}
			<!-- One box per word, or per `|`-split word (`lyricvoices.groups`), so a line wraps between
			     words. Only a word wider than the line itself (a line of CJK with no spaces, one long
			     compound) breaks inside, where it would otherwise run off the column and be cut. -->
			<span class="inline-flex max-w-full flex-wrap items-baseline whitespace-nowrap {gap}">
				{#each group as word, wIdx (wIdx)}
					{@const held = enhanced || wholeLine ? null : letters(word)}
					{#if held}
						<span class="relative isolate inline-block whitespace-nowrap"
							>{#if halo && !wholeLine}{@render glow(held, word, posMs)}{/if}{#each held as l, k (k)}{@render glyph(
									l,
									active,
									'lyric-held'
								)}{/each}</span
						>
					{:else}
						{@render glyph(word, active, '')}
					{/if}
				{/each}
			</span>
		{/each}
	</span>
{/snippet}

<!-- A held note's halo (`.lyric-halo`): the same letters, clear, under a text shadow. -->
{#snippet glow(held: api.LyricWord[], note: api.LyricWord, ms: number)}<span
		class="lyric-halo"
		aria-hidden="true"
		>{#each held as l, k (k)}<span class={glowing(l, note, ms) ? 'lit' : ''}>{l.text}</span
			>{/each}</span
	>{/snippet}

<!-- The clip and the fill are classes, so per frame only the gradient's stops are re-serialised.
     Both colours are theme tokens: the sung half was hardcoded white once, invisible on every
     light theme. -->
{#snippet glyph(word: api.LyricWord, active: boolean, extra: string)}<span
		data-singing={(active && posMs >= word.start_ms && posMs < word.end_ms) || undefined}
		class="inline-block max-w-full whitespace-normal {extra} {active
			? `bg-clip-text text-transparent [-webkit-text-fill-color:transparent] ${extra === 'lyric-held' && posMs >= word.start_ms ? 'sung' : ''}`
			: ''}"
		style={!active
			? undefined
			: enhanced
				? enhancedWordStyle(word, posMs, still)
				: sweepStyle(word, posMs)}>{word.text.trimEnd()}</span
	>{/snippet}