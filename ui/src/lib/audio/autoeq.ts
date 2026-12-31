// Searching the AutoEq list, all in the window: nothing typed is sent anywhere.
const plain = (s: string) =>
	s
		.normalize('NFD')
		.toLowerCase()
		.replace(/[^\p{L}\p{N}]/gu, '');

const foldedCache = new WeakMap<readonly { name: string }[], { len: number; items: readonly (readonly [unknown, string])[] }>();

function foldedOf<T extends { name: string }>(entries: T[]): readonly (readonly [T, string])[] {
	if (!entries.length) return [];
	const hit = foldedCache.get(entries);
	if (hit && hit.len === entries.length) return hit.items as readonly (readonly [T, string])[];
	const items = entries.map((e) => [e, plain(e.name)] as const);
	foldedCache.set(entries, { len: entries.length, items });
	return items;
}

/** Entries whose name holds every word of `query` ("wh1000xm4" finds "WH-1000XM4"); names that start with it first. */
export function searchHeadphones<T extends { name: string }>(entries: T[], query: string): T[] {
	const words = query.split(/\s+/).map(plain).filter(Boolean);
	if (!words.length || !entries.length) return [];
	const hits = foldedOf(entries).filter(([, n]) => words.every((w) => n.includes(w)));
	const head = words.join('');
	return [...hits.filter(([, n]) => n.startsWith(head)), ...hits.filter(([, n]) => !n.startsWith(head))].map(([e]) => e);
}