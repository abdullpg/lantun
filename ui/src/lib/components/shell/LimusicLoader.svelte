<script lang="ts">
	import { t } from '$lib/i18n.svelte';
	import { cn } from '$lib/utils';
	import { FOOT } from './LogoMark.svelte';

	// The loader is the logo at work: the ball bounces on the L. One colour, `currentColor` (the
	// accent unless the caller says otherwise).
	//
	// The ball moves by `cy`, not a transform, so it never makes a layer, and a scroller painted
	// after it keeps its scrollbar on WebKitGTK (docs/UI-PERFORMANCE.md, #343).
	let { class: className = '' }: { class?: string } = $props();
</script>

<svg
	viewBox="0 0 200 200"
	role="status"
	aria-label={t('common.loading')}
	fill="currentColor"
	class={cn('size-12 shrink-0 text-primary', className)}
>
	<path d={FOOT} />
	<circle class="ball" cx="146" cy="70" r="23" />
</svg>

<style>
	.ball {
		animation: ball 0.42s cubic-bezier(0.4, 0, 0.9, 0.5) infinite alternate;
	}
	@keyframes ball {
		from {
			cy: 36px;
		}
		to {
			cy: 95px;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.ball {
			animation: none;
		}
	}
</style>
