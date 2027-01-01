<script lang="ts">
	// The installer's duck, in the app: where there is nothing to show. It rests until touched;
	// pulled, it stretches on a short leash and springs back.
	let { class: klass = '' }: { class?: string } = $props();

	// short, so a pull never spills out of a scrolling panel
	const LEASH = 40;
	let from: { x: number; y: number } | null = null;
	let far = 0;
	let at = $state({ x: 0, y: 0 });
	let held = $state(false);
	let bumped = $state(false);

	function down(e: PointerEvent) {
		(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
		from = { x: e.clientX, y: e.clientY };
		far = 0;
		held = true;
		bumped = false;
	}
	function move(e: PointerEvent) {
		if (!from) return;
		// the pointer is in window pixels, the offset in the element's own (CSS zoom)
		const zoom = (e.currentTarget as HTMLElement).currentCSSZoom ?? 1;
		const dx = (e.clientX - from.x) / zoom;
		const dy = (e.clientY - from.y) / zoom;
		far = Math.max(far, Math.hypot(dx, dy));
		at = { x: LEASH * Math.tanh(dx / LEASH / 2), y: LEASH * Math.tanh(dy / LEASH / 2) };
	}
	function up() {
		if (!from) return;
		from = null;
		held = false;
		at = { x: 0, y: 0 };
		bumped = far < 5; // a tap: one squash
	}
</script>

<img
	src="/benda/bebek.webp"
	alt=""
	aria-hidden="true"
	draggable="false"
	class={['toy object-contain', klass, { held, bumped }]}
	style:translate="{at.x}px {at.y}px"
	style:rotate="{at.x / 3}deg"
	onpointerdown={down}
	onpointermove={move}
	onpointerup={up}
	onpointercancel={up}
	onanimationend={() => (bumped = false)}
/>

<style>
	.toy {
		cursor: grab;
		touch-action: none;
		user-select: none;
		filter: drop-shadow(0 8px 8px rgb(0 0 0 / 0.22));
		transition:
			translate 0.7s cubic-bezier(0.3, 1.55, 0.4, 1),
			rotate 0.7s cubic-bezier(0.3, 1.55, 0.4, 1);
	}
	.held {
		cursor: grabbing;
		transition: none;
	}
	.bumped {
		animation: toy-bump 0.6s cubic-bezier(0.2, 0.8, 0.2, 1);
	}
	@keyframes toy-bump {
		35% {
			scale: 1.07 0.9;
		}
		65% {
			scale: 0.96 1.05;
		}
	}
	@media (prefers-reduced-motion: reduce) {
		.toy {
			transition: none;
			animation: none;
		}
	}
</style>
