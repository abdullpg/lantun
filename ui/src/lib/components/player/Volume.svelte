<script lang="ts">
	// Mute button, slider and the level while it is in use. Shared by the player bar and the stage.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { VolumeHighIcon, VolumeMute02Icon } from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import { playback, commitVolume, dragVolume, toggleMute, wheelVolume } from '$lib/player/player.svelte';
	import { MUTE_COMBO } from '$lib/system/shortcuts';
	import { currentLocale, t } from '$lib/i18n.svelte';

	/** Extra classes for the row: the bar hides it below md, the stage does not. */
	let { class: cls = 'flex' }: { class?: string } = $props();

	const onVolume = (e: Event) => dragVolume(Number((e.target as HTMLInputElement).value));
	const onVolumeCommit = (e: Event) => commitVolume(Number((e.target as HTMLInputElement).value));
	// "60 %": the number in the locale's digits, then a space the line can't break at (#609).
	const volumePct = $derived(
		`${new Intl.NumberFormat(currentLocale.tag).format(Math.round(playback.volume))}\u00a0%`
	);
	const hint = (label: string, keys: string) => `${label} (${keys})`;
</script>

<div class="group/vol relative items-center gap-1 {cls}">
	<Button
		variant="ghost"
		size="icon-sm"
		class="text-muted-foreground"
		onclick={toggleMute}
		aria-label={playback.volume === 0 ? t('player.unmute') : t('player.mute')}
		title={hint(playback.volume === 0 ? t('player.unmute') : t('player.mute'), MUTE_COMBO)}
	>
		<!-- icon swap via altIcon/showAlt — `icon` is frozen at mount (see play/pause above) -->
		<HugeiconsIcon
			icon={VolumeHighIcon}
			altIcon={VolumeMute02Icon}
			showAlt={playback.volume === 0}
			class="ico-volume h-4 w-4"
		/>
	</Button>
	<input
		type="range"
		class="range w-24"
		style="--pct:{playback.volume}%"
		min="0"
		max="100"
		value={playback.volume}
		oninput={onVolume}
		onchange={onVolumeCommit}
		onwheel={wheelVolume}
		aria-label={t('player.volume')}
		title={hint(t('player.volume'), '↑ / ↓')}
		aria-valuetext={volumePct}
	/>
	<!-- The level as a number while the slider is in use (#609), hidden the rest of the time so
	     the bar stays quiet. Out of the flow, left of the speaker where the bar is empty: a
	     reserved width left a gap before the buttons, and one that opens on hover would slide
	     the slider out from under the pointer. -->
	<span
		class="pointer-events-none invisible absolute end-full me-1 whitespace-nowrap text-xs text-muted-foreground tabular-nums group-hover/vol:visible group-focus-within/vol:visible"
		aria-hidden="true">{#key volumePct}<span class="roll inline-block">{volumePct}</span>{/key}</span
	>
</div>
