// One highlight that glides between the rows of whichever menu the pointer is in, instead of each
// row switching its own background. Delegated, so every menu gets it without knowing about it.
const MENU = '[role="menu"], .bg-popover.fixed:not([role="dialog"]), [data-slot="select-content"]';
const ROW = 'button, a, [role^="menuitem"], [role="option"]';

export function hoverPill() {
	const over = (e: PointerEvent) => {
		const target = e.target as Element;
		const menu = target.closest?.<HTMLElement>(MENU);
		if (!menu) return;
		let pill = menu.querySelector<HTMLElement>(':scope > .hover-pill');
		const row = target.closest<HTMLElement>(ROW);
		const box = menu.getBoundingClientRect();
		const at = row && menu.contains(row) ? row.getBoundingClientRect() : null;
		// Small buttons inside a row or a header keep their own hover.
		if (!at || at.width < box.width * 0.6 || (row as HTMLButtonElement).disabled) {
			pill?.style.setProperty('opacity', '0');
			return;
		}
		const fresh = !pill;
		if (!pill) {
			pill = document.createElement('span');
			pill.className = 'hover-pill';
			pill.setAttribute('aria-hidden', 'true');
			menu.prepend(pill);
			menu.dataset.pill = '';
		}
		// The first placement jumps there; only later moves glide. Layout offsets, so the menu's
		// own entrance scale doesn't skew them.
		if (fresh || pill.style.opacity === '0') pill.style.transition = 'none';
		const k = menu.offsetWidth / box.width || 1;
		pill.style.width = `${at.width * k}px`;
		pill.style.height = `${at.height * k}px`;
		pill.style.translate = `${(at.left - box.left) * k - menu.clientLeft}px ${(at.top - box.top) * k - menu.clientTop + menu.scrollTop}px`;
		pill.style.opacity = '1';
		void pill.offsetWidth;
		pill.style.transition = '';
	};
	document.addEventListener('pointerover', over, { passive: true });
	return () => document.removeEventListener('pointerover', over);
}
