// Searching the AutoEq list, all in the window: nothing typed is sent anywhere.
const plain = (s: string) =>
	s
		.normalize('NFD')
		.toLowerCase()
		.replace(/[^\p{L}\p{N}]/gu, '');

/** Entries whose name holds every word of `query` ("wh1000xm4" finds "WH-1000XM4"); names that start with it first. */
export function searchHeadphones<T extends { name: string }>(entries: T[], query: string): T[] {
	const words = query.split(/\s+/).map(plain).filter(Boolean);
	if (!words.length) return [];
	// ponytail: folds every name on every keystroke, fine for ~9k; cache the folded names if it drags.
	const hits = entries.map((e) => [e, plain(e.name)] as const).filter(([, n]) => words.every((w) => n.includes(w)));
	const head = words.join('');
	return [...hits.filter(([, n]) => n.startsWith(head)), ...hits.filter(([, n]) => !n.startsWith(head))].map(([e]) => e);
}
