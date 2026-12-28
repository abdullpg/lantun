// The browser's own tooltip is a square box the page cannot style. Every `title` is shown instead as
// a small glass bubble after the usual pause, by one listener for the whole app.
const WAIT = 600;

/** A tooltip that only repeats words already in full view says nothing. */
function alreadyShown(host: HTMLElement, text: string): boolean {
	const visible = host.innerText;
	if (!text.split(' — ').every((part) => visible.includes(part))) return false;
	// Cut off by an ellipsis or a line clamp: then the tooltip is how the rest is read.
	return ![host, ...host.querySelectorAll<HTMLElement>('*')].some(
		(el) =>
			getComputedStyle(el).overflow === 'hidden' &&
			(el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1)
	);
}

export function tooltips(): () => void {
	let host: HTMLElement | null = null;
	let text = '';
	let timer = 0;
	let tip: HTMLElement | null = null;

	/** Take the title off the element, so the browser has nothing to show. */
	const hold = (el: HTMLElement) => {
		text = el.getAttribute('title') ?? '';
		el.removeAttribute('title');
		// An icon-only control was named by its title.
		if (!el.hasAttribute('aria-label') && !el.innerText.trim()) el.setAttribute('aria-label', text);
	};
	const hide = () => {
		clearTimeout(timer);
		tip?.remove();
		tip = null;
		// Unless the page has written a new one in the meantime.
		if (host && text && !host.hasAttribute('title')) host.setAttribute('title', text);
		host = null;
		text = '';
	};
	const show = () => {
		// A title written during the wait (filled in once the pointer arrived) is the one to show.
		if (host?.getAttribute('title')) hold(host);
		// Not in the island: it is 400px wide, and a bubble at every pause covered what was being read.
		// The title is still held above, so the browser's own box doesn't come up instead.
		if (!host?.isConnected || !text || host.closest('.island') || alreadyShown(host, text)) return;
		tip = document.createElement('div');
		tip.className = 'tip';
		tip.setAttribute('aria-hidden', 'true');
		tip.textContent = text;
		document.body.append(tip);
		const at = host.getBoundingClientRect();
		const w = tip.offsetWidth;
		const h = tip.offsetHeight;
		const above = at.bottom + 8 + h > innerHeight;
		tip.style.left = `${Math.max(8, Math.min(at.x + at.width / 2 - w / 2, innerWidth - w - 8))}px`;
		tip.style.top = `${above ? at.y - h - 8 : at.bottom + 8}px`;
		tip.style.transformOrigin = above ? 'bottom center' : 'top center';
	};
	const over = (e: PointerEvent) => {
		const at = e.target as Element | null;
		if (host && at && host.contains(at)) {
			// The page re-wrote the title under the pointer (play turned into pause).
			if (host.getAttribute('title')) {
				hold(host);
				if (tip) tip.textContent = text;
			}
			const inner = at.closest<HTMLElement>('[title]');
			if (!inner || !host.contains(inner)) return;
		}
		hide();
		const el = at?.closest<HTMLElement>('[title]');
		if (!el?.getAttribute('title') || e.pointerType !== 'mouse') return;
		host = el;
		hold(el);
		timer = window.setTimeout(show, WAIT);
	};
	// A click or a key is an answer already: no bubble over what it opened.
	const dismiss = () => {
		clearTimeout(timer);
		tip?.remove();
		tip = null;
	};
	const events = ['pointerdown', 'keydown', 'wheel', 'scroll'] as const;
	document.addEventListener('pointerover', over, { passive: true });
	for (const type of events) document.addEventListener(type, dismiss, { capture: true, passive: true });
	document.documentElement.addEventListener('pointerleave', hide);
	window.addEventListener('blur', hide);
	return () => {
		hide();
		document.removeEventListener('pointerover', over);
		for (const type of events) document.removeEventListener(type, dismiss, { capture: true });
		document.documentElement.removeEventListener('pointerleave', hide);
		window.removeEventListener('blur', hide);
	};
}
