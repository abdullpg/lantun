// One highlight that glides between the rows of whichever menu the pointer is in, instead of each
// row switching its own background. Delegated, so every menu gets it without knowing about it.
const MENU = '[role="menu"], .bg-popover.fixed:not([role="dialog"]), [data-slot="select-content"]';
const ROW = 'button, a, [role^="menuitem"], [role="option"]';

export function hoverPill() {
	let activeMenu: HTMLElement | null = null;
	const hideActive = () => {
		if (!activeMenu) return;
		activeMenu.querySelector<HTMLElement>(':scope > .hover-pill')?.style.setProperty('opacity', '0');
		activeMenu = null;
	};
	const over = (e: PointerEvent) => {
		const target = e.target;
		if (!(target instanceof Element)) return hideActive();
		const menu = target.closest<HTMLElement>(MENU);
		if (!menu) return hideActive();
		if (activeMenu && activeMenu !== menu) hideActive();
		activeMenu = menu;
		let pill = menu.querySelector<HTMLElement>(':scope > .hover-pill');
		const row = target.closest<HTMLElement>(ROW);
		const box = menu.getBoundingClientRect();
		const at = row && menu.contains(row) ? row.getBoundingClientRect() : null;
		// Small buttons inside a row or a header keep their own hover.
		if (!at || box.width <= 0 || at.width < box.width * 0.6 || (row as HTMLButtonElement).disabled) {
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
		const snap = fresh || pill.style.opacity === '0';
		if (snap) pill.style.transition = 'none';
		const k = menu.offsetWidth / box.width || 1;
		pill.style.width = `${at.width * k}px`;
		pill.style.height = `${at.height * k}px`;
		pill.style.translate = `${(at.left - box.left) * k - menu.clientLeft}px ${(at.top - box.top) * k - menu.clientTop + menu.scrollTop}px`;
		pill.style.opacity = '1';
		if (snap) {
			void pill.offsetWidth;
			pill.style.transition = '';
		}
	};
	document.addEventListener('pointerover', over, { passive: true });
	document.documentElement.addEventListener('pointerleave', hideActive);
	window.addEventListener('blur', hideActive);
	return () => {
		hideActive();
		document.removeEventListener('pointerover', over);
		document.documentElement.removeEventListener('pointerleave', hideActive);
		window.removeEventListener('blur', hideActive);
	};
}