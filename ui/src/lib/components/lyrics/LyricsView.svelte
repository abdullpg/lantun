<script module lang="ts">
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
	import { fromAction } from 'svelte/attachments';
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

	let {
		expanded = false,
		compact = false,
		active = true,
		missing = $bindable(false),
		preview,
		footerHost = null
	}: {
		expanded?: boolean;
		compact?: boolean;
		/** False saat komponen disembunyikan di belakang Theater/NowPlaying/rail agar rAF & glide berhenti total. */
		active?: boolean;
		missing?: boolean;
		preview?: api.Lyrics;
		footerHost?: HTMLElement | null;
	} = $props();

	let lyrics = $state<api.Lyrics | null>(null);
	let loading = $state(true);
	let scroller: HTMLElement | undefined = $state();
	let pageVisible = $state(typeof document === 'undefined' || document.visibilityState === 'visible');

	let risen: string | undefined;
	$effect(() => {
		const ms = motionMs(600);
		if (active && lyrics && ms && risen !== requested && (risen = requested) !== undefined)
			scroller?.animate([{ opacity: 0, translate: '0 28px' }, { opacity: 1, translate: '0 0' }], {
				duration: ms,
				easing: 'cubic-bezier(0.22, 1, 0.36, 1)'
			});
	});

	const canRomanize = $derived(!!lyrics?.lines.some((l) => l.romanized));
	const showRomanized = $derived(canRomanize && prefs.romanized);
	const canTranslate = $derived(
		(playerPrefs.lyricsTranslate || !lyrics?.translated_to) &&
			!!lyrics?.lines.some((l) => l.translation)
	);
	const showTranslation = $derived(canTranslate && prefs.translated);
	const voice = $derived(lyrics?.synced ? voices(lyrics.lines) : null);
	const duet = $derived(!!voice?.some((v) => v.far));
	const turn = $derived(lyrics?.synced ? turns(lyrics.lines, lyrics.singers) : null);
	const enhanced = $derived(appearance.enhancedLyrics);
	const wholeLine = $derived(appearance.lyricsWholeLine);
	const animateSynced = $derived(appearance.lyricsWordByWord);
	const reducedMotion = new MediaQuery('prefers-reduced-motion: reduce');
	const still = $derived(reducedMotion.current || appearance.motion === 'off');
	const canResize = $derived(!!lyrics && !lyrics.instrumental);
	const sizeLabel = $derived(
		new Intl.NumberFormat(currentLocale.tag, { style: 'percent' }).format(size.value)
	);
	const sizeChanged = $derived(size.value !== 1);
	const offsetMs = $derived(lyrics?.offset_ms ?? 0);
	let pickerOpen = $state(false);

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
		if (requested !== videoId) return;
		lyrics = l;
		missing = !l || l.instrumental;
		hasScrolled = false;
		setNowLyrics(videoId, l);
	}

	let requested = '';
	const ask = (now: NonNullable<typeof playback.now>) =>
		lyricsFor(now).then((l) => (setNowLyrics(now.videoId, l), l));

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
				hasScrolled = false;
			})
			.catch(() => {
				if (requested !== id) return;
				missing = true;
				loading = false;
			});
	});

	function lineAt(ms: number): number {
		if (!lyrics?.synced) return -1;
		let i = -1;
		for (let j = 0; j < lyrics.lines.length; j++) {
			const tm = lyrics.lines[j].time_ms;
			if (tm === undefined) continue;
			if (tm > ms) break;
			i = j;
		}
		return i;
	}
	const activeIndex = $derived.by(() => lineAt(posMs));
	const ends = $derived(releases(lyrics?.synced ? lyrics.lines : [], voice));
	const activeKey = $derived.by(() => {
		const on: number[] = [];
		for (let i = Math.max(0, activeIndex - 6); i <= activeIndex; i++) {
			if (i >= 0 && lyrics?.lines[i].time_ms !== undefined && posMs < ends[i]) on.push(i);
		}
		return on.join(',');
	});
	const activeLines = $derived(new Set(activeKey ? activeKey.split(',').map(Number) : []));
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
	let browsing = $state(false);
	let browsingTimer: ReturnType<typeof setTimeout> | undefined;
	function stopBrowsing() {
		browsing = false;
	}
	function onUserScroll() {
		browsing = true;
		clearTimeout(browsingTimer);
		browsingTimer = setTimeout(stopBrowsing, 2000);
		for (const a of gliding) a.cancel();
		gliding = [];
	}
	function onScroll() {
		if (!browsing) return;
		clearTimeout(browsingTimer);
		browsingTimer = setTimeout(stopBrowsing, 2000);
	}
	$effect(() => {
		if (scroller) return on(scroller, 'wheel', onUserScroll, { passive: true });
	});

	$effect(() => {
		const box = scroller;
		if (!box) return;
		let unsized = true;
		const watch = new ResizeObserver(() => {
			const was = unsized;
			unsized = box.clientHeight === 0;
			const on = untrack(() => focus);
			if (was && !unsized && on && untrack(() => active) && !untrack(() => browsing)) {
				settleUntil = performance.now() + 1500;
				glide(box, on, false);
			}
		});
		watch.observe(box);
		return () => watch.disconnect();
	});

	let shownRound = $state(0);
	onMount(() => {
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
	let settleUntil = 0;

	$effect(() => {
		const on = focus;
		void lyrics;
		if (!active) {
			hasScrolled = false;
			for (const a of gliding) a.cancel();
			gliding = [];
			return;
		}
		const layout = `${expanded} ${showRomanized} ${showTranslation} ${size.value} ${shownRound}`;
		if (layout !== wasLayout) {
			wasLayout = layout;
			hasScrolled = false;
		}
		if (!on || !scroller || browsing) return;
		const sized = scroller.clientHeight > 0;
		if (!hasScrolled && sized) settleUntil = performance.now() + 1500;
		if (hasScrolled && performance.now() >= settleUntil) glide(scroller, on, true);
		else if (sized) glide(scroller, on, false);
		hasScrolled = true;
	});

	let gliding: Animation[] = [];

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
		selfScroll(box, to);
		box.scrollTo({ top: to, behavior: 'instant' });
		gliding = gliding.filter((a) => a.playState === 'running');
		if (!smooth || !motionMs(1000)) {
			for (const a of gliding) a.cancel();
			gliding = [];
			return;
		}
		const shift = Math.max(-h, Math.min(h, delta));
		const near = [rows[i - 1], rows[i + 1]]
			.filter(Boolean)
			.map((r) => Math.abs(r.offsetTop - line.offsetTop));
		const stepPx = near.length ? Math.min(...near) : line.offsetHeight;
		const stagger = Math.min(1, stepPx / Math.abs(delta));
		const base = scrollMs(0, false);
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

	function translationOf(line: api.LyricLine): string | undefined {
		const tr = line.translation?.trim();
		return tr && tr.toLowerCase() !== line.text.trim().toLowerCase() ? tr : undefined;
	}

	const quoteSecs = (line: api.LyricLine) => Math.max(0, ((line.time_ms ?? 0) + offsetMs) / 1000);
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
		playback.position = secs;
		playback.positionAt = performance.now();
		browsing = false;
		clearTimeout(browsingTimer);
		api.seek(secs);
	}

	let interpolatedPosSecs = $state(playback.position);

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
		if (playback.paused || !needsFrameClock || !active || !view.visible || !pageVisible) {
			anchor = undefined;
			interpolatedPosSecs = pos;
			return;
		}
		const a = (anchor = reanchor(anchor, pos, performance.now(), playback.speed));
		return frames(() => (interpolatedPosSecs = clockAt(a, performance.now())));
	});

	const posMs = $derived(interpolatedPosSecs * 1000 - offsetMs);

	const computedWords = $derived.by(() => {
		if (!lyrics) return [];
		const { lines } = lyrics;
		return lines.map((line, i) => {
			if (line.words && line.words.length > 0) return line.words;
			if (!animateSynced) return [];
			return estimateWords(lines, i, line.text);
		});
	});
	const computedRomWords = $derived.by(() => {
		if (!lyrics || !showRomanized) return [];
		const { lines } = lyrics;
		return lines.map((line, i) => {
			if (!line.romanized) return [];
			if (line.romanized_words && line.romanized_words.length > 0) return line.romanized_words;
			if (!animateSynced) return [];
			return estimateWords(lines, i, line.romanized);
		});
	});
</script>

<svelte:document onvisibilitychange={() => (pageVisible = document.visibilityState === 'visible')} />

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
			<LimusicLoader sticker={!compact} class={compact ? 'size-8' : 'size-24'} />
		</div>
	{:else if lyrics?.instrumental}
		<div class="flex flex-col items-center gap-3 py-8 text-4xl">
			<LyricGap from={0} to={playback.duration * 1000} pos={posMs} active={active} paused={playback.paused} />
			<p class="text-lg text-muted-foreground" aria-hidden="true">{t('lyrics.instrumental')}</p>
		</div>
	{:else if lyrics && lyrics.synced}
		<div class="pb-[55vh] {expanded ? 'mx-auto max-w-3xl' : ''}">
			{#key shownRound}
				{const first = $derived(lyrics.lines[0])}
				{#if (first?.time_ms ?? 0) >= 3000 && !isGap(first.text)}
					<div data-lyric-plain class="py-2 {expanded ? 'text-[1.875em]' : compact ? 'text-[0.875em]' : 'text-[1.25em]'}">
						<LyricGap
							from={0}
							to={first.time_ms ?? 0}
							pos={posMs}
							active={active && activeIndex < 0}
							done={activeIndex >= 0}
							paused={playback.paused}
						/>
					</div>
				{/if}
			{#each lyrics.lines as line, i (i)}
				{const isActive = $derived(activeLines.has(i))}
				{const isPast = $derived(i < activeIndex && !isActive)}
				{const lit = $derived(isActive && !wholeLine)}
				{const halo = $derived(isActive || i === activeIndex - 1)}
				{const words = $derived(computedWords[i] ?? [])}
				{const romWords = $derived(computedRomWords[i] ?? [])}
				{const v = $derived(voice?.[i])}
				{const dd = $derived(Math.abs(i - activeIndex))}
				{const depth = $derived(dd <= 1 ? 'motion-safe:scale-[0.94]' : dd === 2 ? 'motion-safe:scale-[0.91]' : 'motion-safe:scale-[0.89]')}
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
						<span class="mb-[0.15em] block text-[length:max(0.5em,10px)] font-semibold tracking-wide opacity-75">
							{turn[i]}
						</span>
					{/if}
					{#if isGap(line.text)}
						<LyricGap
							from={line.time_ms ?? 0}
							to={ends[i]}
							pos={posMs}
							active={active && isActive}
							done={isPast}
							paused={playback.paused}
						/>
					{:else if v?.runs && words === line.words}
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
						<span class="mt-0.5 block text-[length:max(0.62em,11px)] font-semibold">
							{#if romWords.length > 0}
								{@render sweep(romWords, lit, halo, v?.far)}
							{:else}
								{line.romanized}
							{/if}
						</span>
					{/if}

					{#if showTranslation && translationOf(line)}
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
		<div class="flex min-w-0 flex-1">
			<LyricsSourcePicker {lyrics} {track} bind:open={pickerOpen} onchange={onPicked} />
		</div>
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
		{#if !link.remote}<KaraokeButton />{/if}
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
						<div {@attach fromAction(slideMark)} class="seg flex w-fit gap-0.5 rounded-full bg-[rgb(118_118_128/0.2)] p-0.5 [--mark-bg:var(--background)] dark:[--mark-bg:color-mix(in_oklab,var(--foreground)_18%,transparent)]">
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

{#snippet sweep(words: api.LyricWord[], active: boolean, halo: boolean, far = false)}
	<span class="inline-flex flex-wrap items-baseline {far ? 'justify-end' : ''}">
		{#each groups(words) as group, gIdx (gIdx)}
			{const end = $derived(group[group.length - 1])}
			{const gap =
				$derived(end !== words[words.length - 1] && end.text.endsWith(' ') ? 'mr-[0.26em]' : '')}
			<span class="inline-flex max-w-full flex-wrap items-baseline whitespace-nowrap {gap}">
				{#each group as word, wIdx (wIdx)}
					{const held = $derived(enhanced || wholeLine ? null : letters(word))}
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

{#snippet glow(held: api.LyricWord[], note: api.LyricWord, ms: number)}<span
		class="lyric-halo"
		aria-hidden="true"
		>{#each held as l, k (k)}<span class={glowing(l, note, ms) ? 'lit' : ''}>{l.text}</span
			>{/each}</span
	>{/snippet}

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
