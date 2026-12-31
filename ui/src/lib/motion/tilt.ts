// The cover under the pointer leans toward it and catches the light, like a glass card (visionOS).
// One listener for every card, so only the card being pointed at is ever in motion.
import { spring } from 'svelte/motion';
import { motionMs } from '../theme/theme.svelte';

/** Degrees at the very edge. More than this reads as a trick. */
const MAX = 7;

function lean(art: HTMLElement, onEnd: () => void) {
	const turn = spring({ x: 0, y: 0, size: 1 }, { stiffness: 0.075, damping: 0.8 });
	const glint = spring({ x: 50, y: 50 }, { stiffness: 0.11, damping: 0.85 });
	const glare = document.createElement('span');
	glare.className = 'card-glare';
	glare.setAttribute('aria-hidden', 'true');
	art.append(glare);
	let resting = false;
	let ended = false;

	const stopTurn = turn.subscribe((v) => {
		art.style.transform = `perspective(900px) rotateX(${v.x}deg) rotateY(${v.y}deg) scale(${v.size})`;
	});
	const stopGlint = glint.subscribe((v) => {
		glare.style.setProperty('--gx', `${v.x}%`);
		glare.style.setProperty('--gy', `${v.y}%`);
	});
	const end = () => {
		if (ended) return;
		ended = true;
		stopTurn();
		stopGlint();
		glare.remove();
		art.style.transform = '';
		onEnd();
	};

	return {
		art,
		/** `x` and `y` run 0..1 across the card. The side pointed at presses in. */
		aim(x: number, y: number) {
			if (ended) return;
			resting = false;
			glare.classList.add('on');
			void turn.set({ x: (0.5 - y) * MAX * 2, y: (x - 0.5) * MAX * 2, size: 1.02 });
			void glint.set({ x: x * 100, y: y * 100 });
		},
		rest() {
			if (ended) return;
			resting = true;
			glare.classList.remove('on');
			void glint.set({ x: 50, y: 50 });
			void turn.set({ x: 0, y: 0, size: 1 }).then(() => resting && end());
		},
		end
	};
}

export function cardTilt(): () => void {
	// Weak: a card must not outlive its page. A plain Map kept every page a cover was ever pointed at.
	const cards = new WeakMap<HTMLElement, ReturnType<typeof lean>>();
	const live = new Set<ReturnType<typeof lean>>();
	let current: ReturnType<typeof lean> | null = null;
	const rest = () => {
		current?.rest();
		current = null;
	};
	const move = (e: PointerEvent) => {
		// Full motion and a real mouse only: calm and off leave the covers flat.
		if (e.pointerType !== 'mouse' || e.buttons || motionMs(100) !== 100) return rest();
		const art = (e.target as Element | null)
			?.closest?.('[data-card]')
			?.querySelector<HTMLElement>('[data-card-art]');
		if (!art?.parentElement) return rest();
		// The parent's box: the cover's own moves while it leans.
		const box = art.parentElement.getBoundingClientRect();
		if (box.width <= 0 || box.height <= 0) return rest();
		if (current?.art !== art) {
			rest();
			let card = cards.get(art);
			if (!card || !live.has(card) || !card.art.querySelector('.card-glare')) {
				const made = lean(art, () => live.delete(made));
				live.add(made);
				cards.set(art, (card = made));
			}
			current = card;
		}
		const clamp = (v: number) => Math.min(1, Math.max(0, v));
		current.aim(clamp((e.clientX - box.left) / box.width), clamp((e.clientY - box.top) / box.height));
	};
	document.addEventListener('pointermove', move, { passive: true });
	// A wheel moves the cards out from under a still pointer.
	document.addEventListener('scroll', rest, { capture: true, passive: true });
	document.documentElement.addEventListener('pointerleave', rest);
	window.addEventListener('blur', rest);
	return () => {
		current = null;
		for (const card of [...live]) card.end();
		live.clear();
		document.removeEventListener('pointermove', move);
		document.removeEventListener('scroll', rest, { capture: true });
		document.documentElement.removeEventListener('pointerleave', rest);
		window.removeEventListener('blur', rest);
	};
}