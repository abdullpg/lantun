// Page to page, iOS style (View Transitions; an engine without them swaps as before): depth, not a
// slide. The old page softens backward as the next comes in from the front, mirrored on the way
// back. The keyframes are in layout.css.
import { tick } from 'svelte';
import type { OnNavigate } from '$app/navigation';
import { motionMs } from '../theme/theme.svelte';

let run = 0;

/** True while a page transition is showing, so no other entrance plays inside it. */
export const routing = () => document.documentElement.dataset.route !== undefined;

/** For `onNavigate`: SvelteKit holds the swap until the promise resolves. */
export function routeTransition(nav: OnNavigate): Promise<void> | void {
	const ms = motionMs(420);
	const root = document.documentElement;
	const from = nav.from?.url.pathname ?? '';
	const to = nav.to?.url.pathname;
	// The theme reveal is a view transition too: starting another would cut it off.
	if (!ms || !document.startViewTransition || root.dataset.themeReveal !== undefined) return;
	if (!to || from === to) return;

	const back = nav.type === 'popstate' && (nav.delta ?? 0) < 0;
	const mine = ++run;
	root.dataset.route = back ? 'back' : 'depth';
	root.style.setProperty('--route-ms', `${ms}ms`);

	return new Promise((swap) => {
		const transition = document.startViewTransition(async () => {
			swap();
			await nav.complete.catch(() => {});
			await tick();
			// The new page's own fade would be a second entrance inside this one. Finished, not switched
			// off: a CSS animation switched back on starts again, which shows as a blink.
			const page = document.querySelector('[data-app-main]');
			for (const a of page?.getAnimations({ subtree: true }) ?? [])
				if (a instanceof CSSAnimation && ['content-in', 'tab-in'].includes(a.animationName)) a.finish();
		});
		transition.ready.catch(() => {});
		void transition.finished
			.catch(() => {})
			.finally(() => mine === run && delete root.dataset.route);
	});
}
