<script lang="ts">
	// The arrow at either end of a long list: rest the pointer on it and the list moves.
	import { HugeiconsIcon } from "@hugeicons/svelte";
	import { ArrowDown01Icon, ArrowUp01Icon } from "@hugeicons/core-free-icons";

	let { viewport, to }: { viewport: HTMLElement | null; to: 1 | -1 } = $props();

	let timer: ReturnType<typeof setInterval> | undefined;
	const stop = () => (clearInterval(timer), (timer = undefined));
	const go = () => {
		timer ??= setInterval(() => viewport?.scrollBy({ top: 36 * to }), 50);
	};
	$effect(() => stop);
</script>

<!-- Pointer only: the keyboard walks the items themselves. -->
<div
	aria-hidden="true"
	data-slot={to > 0 ? "select-scroll-down-button" : "select-scroll-up-button"}
	class="bg-popover z-10 flex w-full shrink-0 cursor-default items-center justify-center py-1 [&_svg]:size-4"
	onpointerdown={go}
	onpointermove={go}
	onpointerleave={stop}
>
	<HugeiconsIcon icon={to > 0 ? ArrowDown01Icon : ArrowUp01Icon} strokeWidth={2} />
</div>
