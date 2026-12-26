// The notices on screen: a short stack, each with its own clock, stopped while it is hovered.
export const MAX_TOASTS = 3;

type Notice = { id: number; ms: number; msg: string; kind: string };

export function toastStack<T extends Notice>(read: () => T[], write: (list: T[]) => void) {
	const clocks = new Map<number, { left: number; since: number; held?: boolean; timer?: ReturnType<typeof setTimeout> }>();

	function start(id: number) {
		const c = clocks.get(id)!;
		c.since = Date.now();
		c.timer = setTimeout(() => drop(id), c.left);
	}
	function drop(id: number) {
		clearTimeout(clocks.get(id)?.timer);
		clocks.delete(id);
		write(read().filter((t) => t.id !== id));
	}
	function push(notice: T) {
		// Said again: the newer one replaces it instead of piling up.
		for (const t of read()) if (t.msg === notice.msg && t.kind === notice.kind) drop(t.id);
		for (const t of read().slice(0, -(MAX_TOASTS - 1))) drop(t.id);
		clocks.set(notice.id, { left: notice.ms, since: 0 });
		write([...read(), notice]);
		start(notice.id);
	}
	function hold(id: number, on: boolean) {
		const c = clocks.get(id);
		if (!c || !!c.held === on) return;
		c.held = on;
		if (!on) return start(id);
		clearTimeout(c.timer);
		c.left = Math.max(0, c.left - (Date.now() - c.since));
	}
	return { push, drop, hold };
}
