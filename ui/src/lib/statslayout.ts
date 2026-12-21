// The Stats page's own arrangement: which sections it shows and in what order. Pure, so it can be
// checked (`statslayout.check.ts`); the page keeps the state and writes it to the `stats_layout`
// web preference. The numbers at the top (total, tiles) and the footer are not sections: they
// frame the page and stay put.

export const STATS_SECTIONS = ['activity', 'hours', 'artists', 'albums', 'when'] as const;
export type StatsSection = (typeof STATS_SECTIONS)[number];
export type StatsLayout = { order: StatsSection[]; hidden: StatsSection[] };

export const defaultLayout = (): StatsLayout => ({ order: [...STATS_SECTIONS], hidden: [] });

const known = (v: unknown): v is StatsSection => STATS_SECTIONS.includes(v as StatsSection);

/** Tolerant parse of the stored JSON: unknown keys and repeats dropped, a section that is missing
 *  (added by a newer build) slots in at the end, so a saved order never hides anything new. */
export function parseLayout(raw: string | null | undefined): StatsLayout {
	try {
		const o = JSON.parse(raw ?? '') as Partial<StatsLayout> | null;
		const uniq = (v: unknown) => [...new Set(Array.isArray(v) ? v.filter(known) : [])];
		const order = uniq(o?.order);
		for (const k of STATS_SECTIONS) if (!order.includes(k)) order.push(k);
		return { order, hidden: uniq(o?.hidden) };
	} catch {
		return defaultLayout();
	}
}

/** One step up (-1) or down (1); the ends stay where they are. */
export function move(l: StatsLayout, key: StatsSection, dir: -1 | 1): StatsLayout {
	const i = l.order.indexOf(key);
	const j = i + dir;
	if (i < 0 || j < 0 || j >= l.order.length) return l;
	const order = l.order.slice();
	[order[i], order[j]] = [order[j], order[i]];
	return { ...l, order };
}

export function toggle(l: StatsLayout, key: StatsSection): StatsLayout {
	const hidden = l.hidden.includes(key) ? l.hidden.filter((k) => k !== key) : [...l.hidden, key];
	return { ...l, hidden };
}

/** The sections to draw, in order. */
export const visible = (l: StatsLayout): StatsSection[] => l.order.filter((k) => !l.hidden.includes(k));

export const isDefault = (l: StatsLayout): boolean =>
	!l.hidden.length && l.order.every((k, i) => k === STATS_SECTIONS[i]);
