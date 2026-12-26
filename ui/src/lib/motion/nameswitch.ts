// A settings row draws its title and its switch apart, so a screen reader heard only "switch, off".
// Attach to the row's control: its switches take their name from the row's `[data-row-title]`.
let seq = 0;

export function nameSwitches(control: HTMLElement): void {
	const title = control.closest('[data-setting-row]')?.querySelector('[data-row-title]');
	if (!title) return;
	title.id ||= `setting-title-${++seq}`;
	for (const s of control.querySelectorAll('[role="switch"]:not([aria-label])'))
		s.setAttribute('aria-labelledby', title.id);
}
