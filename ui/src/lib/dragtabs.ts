// Drag the picked tab's pill along the bar, as on iOS: press the active tab, slide, and each tab
// the pointer crosses is picked (the pill follows with its own stretch, slidemark.ts).
export function dragTabs(node: HTMLElement): () => void {
	const tabs = () => [...node.querySelectorAll<HTMLElement>('[data-slot="tabs-trigger"]')];
	let id: number | null = null;

	const down = (e: PointerEvent) => {
		const t = (e.target as Element).closest('[data-slot="tabs-trigger"]');
		if (e.button !== 0 || t?.getAttribute('data-state') !== 'active') return;
		id = e.pointerId;
		node.dataset.tabdrag = '';
		window.addEventListener('pointermove', move);
		window.addEventListener('pointerup', end);
		window.addEventListener('pointercancel', end);
	};
	const move = (e: PointerEvent) => {
		if (e.pointerId !== id) return;
		const over = tabs().find((t) => {
			const r = t.getBoundingClientRect();
			return e.clientX >= r.left && e.clientX < r.right;
		});
		if (over && over.getAttribute('data-state') !== 'active' && !over.hasAttribute('disabled'))
			over.click();
	};
	const end = () => {
		id = null;
		delete node.dataset.tabdrag;
		window.removeEventListener('pointermove', move);
		window.removeEventListener('pointerup', end);
		window.removeEventListener('pointercancel', end);
	};

	node.addEventListener('pointerdown', down);
	return () => {
		end();
		node.removeEventListener('pointerdown', down);
	};
}

// The top bar's version: the pill follows the pointer, and the page changes only on release, to
// whichever link it was let go over.
export function dragNav(node: HTMLElement, open: (href: string) => unknown) {
	const links = () => [...node.querySelectorAll<HTMLAnchorElement>('a[href]')];
	let start: number | null = null;
	let dx = 0;
	let over: HTMLAnchorElement | undefined;
	let dragged = false;

	const down = (e: PointerEvent) => {
		dragged = false;
		const a = (e.target as Element).closest('a');
		if (e.button !== 0 || a?.getAttribute('aria-current') !== 'page') return;
		start = e.clientX;
		window.addEventListener('pointermove', move);
		window.addEventListener('pointerup', end);
		window.addEventListener('pointercancel', cancel);
	};
	const move = (e: PointerEvent) => {
		if (start === null) return;
		dx = e.clientX - start;
		if (!dragged && Math.abs(dx) < 6) return;
		dragged = true;
		node.dataset.tabdrag = '';
		const mark = node.querySelector<HTMLElement>('.slide-mark');
		if (mark) mark.style.transform = `translateX(${dx}px)`;
		over = links().find((a) => {
			const r = a.getBoundingClientRect();
			return e.clientX >= r.left && e.clientX < r.right;
		});
		for (const a of links()) a.toggleAttribute('data-dragover', a === over);
	};
	const finish = (go: boolean) => {
		window.removeEventListener('pointermove', move);
		window.removeEventListener('pointerup', end);
		window.removeEventListener('pointercancel', cancel);
		start = null;
		delete node.dataset.tabdrag;
		for (const a of links()) a.removeAttribute('data-dragover');
		const mark = node.querySelector<HTMLElement>('.slide-mark');
		if (mark?.style.transform) {
			// The drag offset eases out while the pill's own slide carries it to the new tab, or
			// back to the old one.
			mark.animate([{ transform: mark.style.transform }, { transform: 'none' }], {
				duration: 280,
				easing: 'cubic-bezier(0.32, 0.72, 0, 1)'
			});
			mark.style.transform = '';
		}
		const href = over?.getAttribute('href');
		if (go && dragged && href && over?.getAttribute('aria-current') !== 'page') open(href);
		over = undefined;
	};
	const end = () => finish(true);
	const cancel = () => finish(false);
	// The click that ends a drag is not a click.
	const click = (e: MouseEvent) => {
		if (!dragged) return;
		dragged = false;
		e.preventDefault();
		e.stopPropagation();
	};

	node.addEventListener('pointerdown', down);
	node.addEventListener('click', click, true);
	return {
		destroy() {
			finish(false);
			node.removeEventListener('pointerdown', down);
			node.removeEventListener('click', click, true);
		}
	};
}
