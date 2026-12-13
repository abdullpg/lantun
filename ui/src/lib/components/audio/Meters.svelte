<script lang="ts">
	// Levels before and after the rack, each beside its gain. The feed runs only while `active`.
	import type { Snippet } from 'svelte';
	import * as api from '$lib/api';
	import type { MeterLevels } from '$lib/api';
	import { toast } from '$lib/player.svelte';
	import { t } from '$lib/i18n.svelte';
	import { anim, redrawGap } from '$lib/spectrum.svelte';

	let { active, gain }: { active: boolean; gain: Snippet<['preamp' | 'out']> } = $props();

	const FLOOR = -60;
	const TICKS = [-48, -36, -24, -12, 0];
	const SIDES = [
		{ key: 'input', gain: 'preamp' },
		{ key: 'output', gain: 'out' }
	] as const;
	const quiet = (): MeterLevels => ({ peak: [-90, -90], rms: [-90, -90] });

	let levels = $state.raw({ input: quiet(), output: quiet() });
	let clipped = $state({ input: [false, false], output: [false, false] });

	const pct = (db: number) => Math.min(100, Math.max(0, (1 - db / FLOOR) * 100));
	const text = (db: number) => (db <= FLOOR ? '−∞' : db.toFixed(1).replace('-', '−'));

	// One switch at a time, so a quick off-then-on reaches Rust in that order.
	let switching = Promise.resolve();
	const turn = (on: boolean) => {
		switching = switching.then(() => api.setMeters(on).catch((e) => void (on && toast.error(String(e)))));
	};

	$effect(() => {
		if (!active || !anim.rate) return;
		let drawn = 0;
		const unlisten = api.onMeters((m) => {
			// A clip is noted even on a frame that is not drawn.
			for (const { key } of SIDES) for (const ch of [0, 1]) if (m[key].peak[ch] >= -0.05) clipped[key][ch] = true;
			const now = performance.now();
			if (now - drawn < redrawGap()) return;
			drawn = now;
			levels = m;
		});
		turn(true);
		return () => {
			turn(false);
			unlisten.then((stop) => stop());
			levels = { input: quiet(), output: quiet() };
		};
	});
</script>

<div class="grid gap-x-6 gap-y-3 @xl:grid-cols-2">
	{#each SIDES as side (side.key)}
		{@const name = t(`audio.meters.${side.key}`)}
		<div class="flex items-center gap-2">
			<div class="shrink-0">{@render gain(side.gain)}</div>
			<div class="min-w-0 flex-1" role="group" aria-label={name}>
				{#each ['L', 'R'] as letter, ch (letter)}
					{@const peak = levels[side.key].peak[ch]}
					{@const rms = levels[side.key].rms[ch]}
					<div class="mb-1 flex items-center gap-1.5 text-[10px] tabular-nums text-muted-foreground">
						<span class="w-2" aria-hidden="true">{letter}</span>
						<div
							class="relative h-2.5 min-w-0 flex-1 overflow-hidden rounded-sm bg-muted"
							role="meter"
							aria-label="{name} {letter}"
							aria-valuemin={FLOOR}
							aria-valuemax={0}
							aria-valuenow={Math.round(Math.max(FLOOR, Math.min(0, peak)))}
							aria-valuetext="{text(peak)} dB, RMS {text(rms)} dB"
						>
							<span class="absolute inset-0 origin-left bg-primary/35" style="transform:scaleX({pct(peak) / 100})"></span>
							<span class="absolute inset-0 origin-left bg-primary" style="transform:scaleX({pct(rms) / 100})"></span>
							{#if peak > FLOOR}
								<!-- Moved by transform: `left` would lay the row out again on every frame. -->
								<span class="absolute inset-0" style="transform:translateX({pct(peak) - 100}%)"><span class="absolute inset-y-0 right-0 w-0.5 bg-foreground"></span></span>
							{/if}
						</div>
						<span class="w-9 text-right">{text(peak)}</span>
						<button
							type="button"
							class="size-2.5 shrink-0 cursor-pointer rounded-sm border focus-visible:ring-2 focus-visible:ring-ring {clipped[side.key][ch]
								? 'border-destructive bg-destructive'
								: 'bg-muted'}"
							aria-label={t(clipped[side.key][ch] ? 'audio.meters.clipped' : 'audio.meters.no_clip', { name: `${name} ${letter}` })}
							title={t('audio.meters.reset_clip')}
							onclick={() => (clipped[side.key][ch] = false)}
						></button>
					</div>
				{/each}
				<div class="relative ml-3.5 mr-[3.25rem] h-3 text-[9px] leading-3 tabular-nums text-muted-foreground" aria-hidden="true">
					{#each TICKS as db (db)}
						<span class="absolute {db === 0 ? '-translate-x-full' : '-translate-x-1/2'}" style="left:{pct(db)}%">{db}</span>
					{/each}
				</div>
			</div>
		</div>
	{/each}
</div>
