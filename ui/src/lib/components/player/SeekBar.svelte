<script lang="ts">
	// The seek row, or the LIVE badge in its place. Shared by the player bar and the stage.
	import * as api from '$lib/api';
	import { playback } from '$lib/player/player.svelte';
	import { fmtClock as fmt } from '$lib/player/clock';
	import { t } from '$lib/i18n.svelte';
	import M3SeekWave from './M3SeekWave.svelte';
	import LiveBadge from '../shell/LiveBadge.svelte';

	// Seek: while dragging, hold a local value so incoming mpv position ticks can't yank the thumb
	// back under the pointer; only invoke the (expensive) seek on release.
	let seekDrag = $state<number | null>(null);
	// Display playback seconds at the selected tempo; mpv seeks still take track seconds.
	const shownPosition = $derived((seekDrag ?? playback.position) / playback.speed);
	const shownDuration = $derived(playback.duration / playback.speed);
	const seekPct = $derived(
		shownDuration > 0 ? Math.min(1, Math.max(0, shownPosition / shownDuration)) : 0
	);

	function onSeekInput(e: Event) {
		seekDrag = Number((e.target as HTMLInputElement).value) * playback.speed;
	}
	function onSeekCommit(e: Event) {
		const v = Number((e.target as HTMLInputElement).value) * playback.speed;
		playback.position = v;
		playback.positionAt = performance.now();
		seekDrag = null;
		api.seek(v);
	}
	// Where the pointer is along the upright line, 0 at its foot. Null away from it.
	let hoverAt = $state<number | null>(null);
	function onHover(e: PointerEvent) {
		const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
		hoverAt = Math.min(1, Math.max(0, (r.bottom - e.clientY) / r.height));
	}
	const markAt = $derived(seekDrag !== null ? seekPct : hoverAt);
	const hint = (label: string, keys: string) => `${label} (${keys})`;

	/** Just the line, standing up: the collapsed stage has no room for the times or the wave. */
	let { bare = false }: { bare?: boolean } = $props();
</script>

{#snippet line(cls: string)}
	<input
		type="range"
		class="range {cls}"
		style="--pct:{seekPct * 100}%"
		min="0"
		max={shownDuration || 0}
		value={shownPosition}
		oninput={onSeekInput}
		onchange={onSeekCommit}
		aria-label={t('player.seek')}
		title={hint(t('player.seek'), '← / →')}
	/>
{/snippet}

{#snippet track(cls: string)}
	<div class="m3-seek wavy relative flex items-center {cls}" style="--pct:{seekPct * 100}%">
		<M3SeekWave
			pct={seekPct}
			paused={playback.paused}
			duration={shownDuration}
			dragging={seekDrag !== null}
		/>
		{@render line('w-full flex-1')}
		{#if seekDrag !== null && !bare}
			<span class="seek-bubble" style="left:{seekPct * 100}%" aria-hidden="true">{fmt(shownPosition)}</span>
		{/if}
	</div>
{/snippet}

{#if bare}
	{#if !playback.now?.live}
		<div
			class="seek-upright shrink-0 self-stretch"
			role="presentation"
			onpointermove={onHover}
			onpointerleave={() => (hoverAt = null)}
		>
			{@render track('')}
			{#if markAt !== null && shownDuration > 0}
				<span class="seek-mark" style="bottom:{markAt * 100}%" aria-hidden="true">{fmt(markAt * shownDuration)}</span>
			{/if}
		</div>
	{/if}
{:else if playback.now?.live}
	<!-- Same height as the seek row below, so the transport doesn't move when a broadcast
	     starts or ends. -->
	<div class="flex h-4 w-full max-w-2xl items-center justify-center">
		<LiveBadge />
	</div>
{:else}
	<div class="flex w-full max-w-2xl items-center gap-2 text-xs font-medium text-foreground/80">
		<!-- Fixed slots, or the seek bar twitches as the position ticks: DM Sans has no tabular
		     figures, so `tabular-nums` does nothing there (#463). -->
		<span class="min-w-[5ch] text-right tabular-nums">{fmt(shownPosition)}</span>
		{@render track('flex-1')}
		<span class="min-w-[5ch] text-right tabular-nums">{fmt(shownDuration)}</span>
	</div>
{/if}