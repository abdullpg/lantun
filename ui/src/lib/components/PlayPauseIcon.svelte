<script lang="ts">
	// Play and pause stacked, turning into each other. Both stay mounted: HugeiconsIcon freezes its
	// `icon` at mount, and a swap has nothing to animate from.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { PlayIcon, PauseIcon } from '@hugeicons/core-free-icons';

	let { paused, class: cls = 'size-6' }: { paused: boolean; class?: string } = $props();
	const layer =
		'absolute inset-0 size-full transition-[opacity,scale,rotate] duration-[var(--dur-base)] ease-[var(--ease-out)]';
	const off = 'scale-50 opacity-0';
</script>

<span class="relative inline-block shrink-0 {cls}">
	<HugeiconsIcon icon={PauseIcon} class="{layer} {paused ? `${off} rotate-90` : ''}" />
	<HugeiconsIcon icon={PlayIcon} class="{layer} {paused ? '' : `${off} -rotate-90`}" />
</span>
