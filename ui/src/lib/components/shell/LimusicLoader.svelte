<script lang="ts">
	import { t } from '$lib/i18n.svelte';
	import { cn } from '$lib/utils';
	import { FOOT } from './LogoMark.svelte';

	// The loader is the logo at work. Two forms:
	// `sticker`, for a page or panel that is loading: the logo's loop as an animated WebP, baked
	// from <lantun-logo> (catatan/logo/splash.py), so it costs no script and no GL context.
	// Otherwise, inside buttons and rows: one colour (`currentColor`), the ball bouncing on the L.
	//
	// That ball moves by `cy`, not a transform, so it never makes a layer, and a scroller painted
	// after it keeps its scrollbar on WebKitGTK (docs/UI-PERFORMANCE.md, #343).
	let { class: className = '', sticker = false }: { class?: string; sticker?: boolean } = $props();
</script>

{#if sticker}
	<span role="status" aria-label={t('common.loading')} class={cn('inline-block size-20 shrink-0', className)}>
		<img class="live size-full" src="/brand/loader.webp" alt="" />
		<img class="still size-full" src="/brand/loader-still.webp" alt="" />
	</span>
{:else}
	<svg viewBox="0 0 200 200" role="status" aria-label={t('common.loading')} fill="currentColor" class={cn('size-12 shrink-0 text-primary', className)}>
		<path d={FOOT} />
		<circle class="ball" cx="146" cy="70" r="23" />
	</svg>
{/if}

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
	.still,
	:global(html[data-motion='off']) .live {
		display: none;
	}
	:global(html[data-motion='off']) .still {
		display: block;
	}

	@media (prefers-reduced-motion: reduce) {
		.ball {
			animation: none;
		}
		.live {
			display: none;
		}
		.still {
			display: block;
		}
	}
</style>
