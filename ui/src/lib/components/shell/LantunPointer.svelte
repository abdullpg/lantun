<script lang="ts">
	// The Lantun pointer, alive: it leans into the way it moves and trails a little light, dips and
	// rings when pressed, lights up over what can be pressed, and breathes when left alone. A CSS
	// cursor can't move by itself, so this is drawn in the page and the real one hidden (layout.css,
	// `[data-pointer='live']`). Anywhere with a cursor of its own (text, grab, resize) keeps that one.
	import { appearance, motionMs } from '$lib/theme/theme.svelte';

	let arrow: HTMLElement | undefined = $state();
	let glow: HTMLElement | undefined = $state();
	let ring: HTMLElement | undefined = $state();

	/** A mouse or pen: a finger has no pointer to draw. */
	const fine = typeof matchMedia === 'function' && matchMedia('(pointer: fine)').matches;
	const live = $derived(appearance.customCursor && fine && !!motionMs(1));

	const PRESSABLE = 'a[href], button:not(:disabled), summary, label[for], [role="button"], [role="tab"], [role="menuitem"], [role="option"], [role="switch"], [role="slider"], .cursor-pointer, input[type="range"]';

	$effect(() => {
		const el = arrow;
		const light = glow;
		const circle = ring;
		if (!live || !el || !light || !circle) return;
		const root = document.documentElement;
		root.dataset.pointer = 'live';

		let x = -100;
		let y = -100;
		let lastX = x;
		let tail = { x, y };
		let lean = 0;
		let raf = 0;
		let idle: ReturnType<typeof setTimeout> | undefined;
		let under: Element | null = null;

		/** Only while something is still catching up; at rest nothing runs. */
		function frame() {
			raf = 0;
			const aim = Math.max(-16, Math.min(16, (x - lastX) * 0.9));
			lastX = x;
			lean += (aim - lean) * 0.22;
			tail.x += (x - tail.x) * 0.28;
			tail.y += (y - tail.y) * 0.28;
			const behind = Math.hypot(x - tail.x, y - tail.y);
			el!.style.setProperty('--lean', `${lean.toFixed(1)}deg`);
			light!.style.transform = `translate3d(${tail.x}px, ${tail.y}px, 0)`;
			light!.style.opacity = String(Math.min(0.85, behind / 40));
			if (Math.abs(lean) > 0.2 || behind > 0.5) raf = requestAnimationFrame(frame);
		}
		const wake = () => (raf ||= requestAnimationFrame(frame));

		function rest() {
			clearTimeout(idle);
			delete el!.dataset.idle;
			idle = setTimeout(() => (el!.dataset.idle = ''), 1600);
		}
		/** What it is over decides its look, and whether it is drawn at all. */
		function look(target: EventTarget | null) {
			if (!(target instanceof Element) || target === under) return;
			under = target;
			const own = getComputedStyle(target).cursor;
			el!.toggleAttribute('data-away', own !== 'none');
			light!.toggleAttribute('data-away', own !== 'none');
			el!.toggleAttribute('data-over', !!target.closest(PRESSABLE));
		}
		function move(e: PointerEvent) {
			if (e.pointerType === 'touch') return;
			// Back after leaving: it appears where it is, rather than flying in from where it left.
			if (el!.dataset.gone !== undefined) {
				delete el!.dataset.gone;
				tail = { x: e.clientX, y: e.clientY };
				lastX = e.clientX;
			}
			x = e.clientX;
			y = e.clientY;
			el!.style.translate = `${x}px ${y}px`;
			look(e.target);
			rest();
			wake();
		}
		function down(e: PointerEvent) {
			move(e);
			el!.dataset.down = '';
			circle!.animate(
				[
					{ transform: `translate3d(${x}px, ${y}px, 0) scale(0.2)`, opacity: 0.9 },
					{ transform: `translate3d(${x}px, ${y}px, 0) scale(1)`, opacity: 0 }
				],
				{ duration: 460, easing: 'cubic-bezier(0.16, 1, 0.3, 1)' }
			);
		}
		const up = () => delete el!.dataset.down;
		const leave = () => {
			el!.dataset.gone = '';
			light!.style.opacity = '0';
		};

		el.dataset.gone = '';
		const options = { capture: true, passive: true } as const;
		window.addEventListener('pointermove', move, options);
		window.addEventListener('pointerover', move, options);
		window.addEventListener('pointerdown', down, options);
		window.addEventListener('pointerup', up, options);
		window.addEventListener('pointercancel', up, options);
		window.addEventListener('blur', up);
		root.addEventListener('pointerleave', leave);
		return () => {
			delete root.dataset.pointer;
			cancelAnimationFrame(raf);
			clearTimeout(idle);
			window.removeEventListener('pointermove', move, options);
			window.removeEventListener('pointerover', move, options);
			window.removeEventListener('pointerdown', down, options);
			window.removeEventListener('pointerup', up, options);
			window.removeEventListener('pointercancel', up, options);
			window.removeEventListener('blur', up);
			root.removeEventListener('pointerleave', leave);
		};
	});
</script>

{#if live}
	<span bind:this={glow} class="lp-glow" aria-hidden="true"></span>
	<span bind:this={ring} class="lp-ring" aria-hidden="true"></span>
	<span bind:this={arrow} class="lp" aria-hidden="true">
		<span class="lp-body">
			<svg width="28" height="28" viewBox="0 0 28 28">
				<path class="lp-shape" d="M3 3 14.5 7.6 24.4 17.5a4.9 4.9 0 0 1-6.9 6.9L7.6 14.5Z" stroke="#101214" stroke-width="1.6" stroke-linejoin="round" />
				<path d="M11.5 14.5 14.5 11.5M14.5 17.5 17.5 14.5" stroke="#101214" stroke-width="1.4" stroke-linecap="round" />
				<circle class="lp-dot" cx="20.6" cy="20.6" r="2.3" />
			</svg>
		</span>
	</span>
{/if}

<style>
	.lp,
	.lp-glow,
	.lp-ring {
		position: fixed;
		left: 0;
		top: 0;
		z-index: 2147483647;
		pointer-events: none;
	}
	/* The hotspot is the arrow's tip, at (3, 3). */
	.lp {
		margin: -3px 0 0 -3px;
		translate: -100px -100px;
	}
	.lp-body {
		display: block;
		transform-origin: 3px 3px;
		rotate: var(--lean, 0deg);
		/* Springs back past its size after a press. */
		transition: scale 260ms cubic-bezier(0.34, 1.8, 0.6, 1);
	}
	.lp-shape {
		fill: white;
		transition: fill 160ms;
	}
	.lp-dot {
		fill: #34b89a;
		transform-origin: 20.6px 20.6px;
		transition: fill 160ms;
	}
	.lp:global([data-over]) .lp-body {
		scale: 1.14;
	}
	.lp:global([data-over]) .lp-shape {
		fill: #7fe0c6;
	}
	.lp:global([data-over]) .lp-dot {
		fill: white;
	}
	.lp:global([data-down]) .lp-body {
		scale: 0.8;
		transition-duration: 70ms;
	}
	.lp:global([data-idle]) .lp-dot {
		animation: lp-breathe 1.8s ease-in-out infinite;
	}
	.lp:global([data-gone]),
	.lp:global([data-away]) {
		visibility: hidden;
	}
	.lp-glow {
		width: 14px;
		height: 14px;
		margin: -1px 0 0 -1px;
		border-radius: 50%;
		opacity: 0;
		background: radial-gradient(circle, rgb(127 224 198 / 0.75), rgb(127 224 198 / 0) 70%);
	}
	.lp-glow:global([data-away]) {
		visibility: hidden;
	}
	.lp-ring {
		width: 40px;
		height: 40px;
		margin: -20px 0 0 -20px;
		border-radius: 50%;
		border: 2px solid rgb(127 224 198);
		opacity: 0;
	}
	@keyframes lp-breathe {
		50% {
			scale: 1.6;
			opacity: 0.55;
		}
	}
</style>
