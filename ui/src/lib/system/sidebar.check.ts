// node src/lib/sidebar.check.ts
import { clampSidebar, SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN } from './sidebar.ts';

const eq = (got: number, want: number) => {
	if (got !== want) throw new Error(`FAIL: got ${got}, want ${want}`);
};
eq(clampSidebar(0), SIDEBAR_DEFAULT); // nothing stored: Number(null)
eq(clampSidebar(NaN), SIDEBAR_DEFAULT);
eq(clampSidebar(10), SIDEBAR_MIN);
eq(clampSidebar(9999), SIDEBAR_MAX);
eq(clampSidebar(300.4), 300);
console.log('sidebar.check: ok');
