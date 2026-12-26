// The sidebar's adjustable width, in CSS px (lg and up; below that it is the icon rail).
export const SIDEBAR_MIN = 208;
export const SIDEBAR_MAX = 400;
export const SIDEBAR_DEFAULT = 240;
export const SIDEBAR_STEP = 16;

/** A stored or dragged value brought into range; anything unreadable is the default. */
export const clampSidebar = (w: number) =>
	w > 0 ? Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, Math.round(w))) : SIDEBAR_DEFAULT;
