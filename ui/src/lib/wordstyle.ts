// The word style and motion picked in the lyrics theme settings ("enhanced lyrics"), shared by the
// lyrics views and the line under the now-playing cover so they never disagree.
import type { LyricWord } from './api';
import { sweep } from './lyricmotion';
import { appearance } from './theme.svelte';

function getWordProgress(word: LyricWord, currentMs: number): number {
	if (currentMs <= word.start_ms) return 0;
	if (currentMs >= word.end_ms) return 1;
	const dur = word.end_ms - word.start_ms;
	if (dur <= 0) return 1;
	return (currentMs - word.start_ms) / dur;
}

function getWordTransform(word: LyricWord, currentMs: number, still: boolean): string {
	if (still) return 'translate3d(0,0,0)';
	const anim = appearance.lyricsAnim;
	const strength = appearance.lyricsAnimStrength / 100;
	if (anim === 'none' || strength <= 0) return 'translate3d(0,0,0)';
	const elapsed = currentMs - word.start_ms;
	if (anim === 'slide') {
		if (elapsed <= 0) return `translate3d(${(4 * strength).toFixed(2)}px,0,0)`;
		if (elapsed >= 280) return 'translate3d(0,0,0)';
		const t = elapsed / 280;
		const ease = 1 - (1 - t) * (1 - t);
		const x = 4 * strength * (1 - ease);
		const y = -3 * strength * Math.sin(t * Math.PI);
		return `translate3d(${x.toFixed(2)}px,${y.toFixed(2)}px,0)`;
	}
	if (elapsed <= 0) return 'translate3d(0,0,0)';
	let y = 0;
	if (anim === 'bounce') {
		if (elapsed < 140) {
			const t = elapsed / 140;
			y = -6 * Math.sin(t * (Math.PI / 2));
		} else if (elapsed < 280) {
			const t = (elapsed - 140) / 140;
			y = -6 * (1 - t * t);
		} else if (elapsed < 430) {
			const t = (elapsed - 280) / 150;
			y = -2.6 * Math.sin(t * Math.PI);
		} else if (elapsed < 560) {
			const t = (elapsed - 430) / 130;
			y = -0.9 * Math.sin(t * Math.PI);
		}
	} else if (anim === 'float') {
		const dur = Math.max(220, word.end_ms - word.start_ms);
		if (elapsed < dur) {
			const t = Math.min(1, elapsed / 180);
			y = -4.5 * Math.sin(t * (Math.PI / 2));
		} else if (elapsed < dur + 260) {
			const t = (elapsed - dur) / 260;
			y = -4.5 + 3.3 * Math.sin(t * (Math.PI / 2));
		} else {
			y = -1.2;
		}
	} else if (anim === 'wave') {
		if (elapsed < 700) {
			y = -5.5 * Math.sin(elapsed / 75) * Math.exp(-elapsed / 380);
		}
	} else if (anim === 'pop') {
		if (elapsed < 320) {
			const t = elapsed / 320;
			y = -7 * Math.sin(t * Math.PI) * (1 - t * 0.35);
		}
	}
	return `translate3d(0,${(y * strength).toFixed(2)}px,0)`;
}

export function enhancedWordStyle(word: LyricWord, currentMs: number, still: boolean): string {
	const progress = getWordProgress(word, currentMs);
	const pct = Math.round(Math.min(1, Math.max(0, progress)) * 100);
	const isCurrent = progress > 0 && progress < 1;
	const isSung = progress >= 1;
	const style = appearance.lyricsStyle;
	const dim = 'color-mix(in oklab, var(--muted-foreground) 45%, transparent)';
	const lit =
		style === 'accent'
			? 'color-mix(in oklab, var(--primary) 78%, var(--foreground))'
			: 'var(--foreground)';
	let bg: string;
	if (style === 'liner') {
		bg = '';
	} else if (isSung) {
		bg = `linear-gradient(90deg, ${lit} 0%, ${lit} 100%)`;
	} else if (progress <= 0) {
		bg = `linear-gradient(90deg, ${dim} 0%, ${dim} 100%)`;
	} else if (style === 'word') {
		const mix = `color-mix(in oklab, ${lit} ${pct}%, ${dim})`;
		bg = `linear-gradient(90deg, ${mix} 0%, ${mix} 100%)`;
	} else if (style === 'crisp') {
		bg = `linear-gradient(90deg, ${lit} ${pct}%, ${dim} ${pct}%)`;
	} else if (style === 'accent') {
		bg = `linear-gradient(90deg, ${lit} ${Math.max(0, pct - 12)}%, var(--primary) ${pct}%, ${dim} ${Math.min(100, pct + 12)}%)`;
	} else {
		bg = `linear-gradient(90deg, ${lit} ${Math.max(0, pct - 10)}%, ${dim} ${Math.min(100, pct + 10)}%)`;
	}
	const transform = getWordTransform(word, currentMs, still);
	const glowPct = appearance.lyricsGlow;
	let filter = 'none';
	if (glowPct > 0 && progress > 0) {
		const g = glowPct / 50;
		const glowColor = style === 'accent' ? 'var(--primary)' : 'var(--foreground)';
		const radius = Math.max(2, Math.round((isCurrent ? 8 : 6) * Math.max(0.5, g)));
		const alpha = Math.min(85, Math.round((isCurrent ? 20 + progress * 25 : 34) * g));
		filter = `drop-shadow(0 0 ${radius}px color-mix(in oklab, ${glowColor} ${alpha}%, transparent))`;
	}
	const fill = style === 'liner' ? sweep(word, currentMs) : `background-image:${bg}`;
	return `${fill};transform:${transform};filter:${filter}`;
}
