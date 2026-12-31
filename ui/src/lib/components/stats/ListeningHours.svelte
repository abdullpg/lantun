<script lang="ts">
	// "When you listen": a week of hours, one cell per weekday and hour, shaded by how much was heard
	// then. Rows run Monday to Sunday; the hover says the exact time and amount. Cells are squares as
	// wide as the column allows, so the grid always reaches the window's edge; a fixed height made
	// them flat bars on a big screen. The gaps and corners grow with them. Plain CSS grid, no chart
	// library: 168 cells need nothing it offers. No transition on the cells, they are a repeated
	// element under the pointer (docs/UI-PERFORMANCE.md).
	import { heat, listened, tagOf } from '$lib/library/stats';
	import { currentLocale, t } from '$lib/i18n.svelte';

	let { hours, part }: { hours: number[]; part: 'clock' | 'grid' } = $props();

	const tag = $derived(tagOf(currentLocale.id));
	const max = $derived(Math.max(0, ...hours));
	const shortDay = $derived(new Intl.DateTimeFormat(tag, { weekday: 'short' }));
	const longDay = $derived(new Intl.DateTimeFormat(tag, { weekday: 'long' }));
	const hourFmt = $derived(new Intl.DateTimeFormat(tag, { hour: 'numeric' }));
	// 4 January 2026 was a Sunday, so weekday `d` (0 = Sunday) is the 4th plus `d`.
	const day = (d: number, h = 0) => new Date(2026, 0, 4 + d, h);
	const ROWS = [1, 2, 3, 4, 5, 6, 0];
	// The same hours folded onto one dial: every weekday's 8 pm is one spoke.
	const byHour = $derived(Array.from({ length: 24 }, (_, h) => ROWS.reduce((sum, d) => sum + (hours[d * 24 + h] ?? 0), 0)));
	const loudest = $derived(Math.max(0, ...byHour));
	// The busiest two hours in a row, the dial's headline.
	const busiest = $derived(byHour.reduce((best, _, h) => (byHour[h] + byHour[(h + 1) % 24] > byHour[best] + byHour[(best + 1) % 24] ? h : best), 0));
	const clock = (h: number) => String(h % 24).padStart(2, '0');
	const SHADES = [
		'bg-foreground/[0.06]',
		'bg-primary/25',
		'bg-primary/50',
		'bg-primary/75',
		'bg-primary'
	];
</script>

<div class="flex flex-wrap items-center gap-6">
{#if part === 'clock' && loudest}
	<svg viewBox="0 0 240 224" class="mx-auto w-56 shrink-0" role="img" aria-label="{clock(busiest)}–{clock(busiest + 2)}">
		{#each byHour as secs, h (h)}
			<line
				x1="120" y1="50" x2="120" y2={44 - (secs / loudest) * 34}
				transform="rotate({h * 15} 120 112)"
				stroke-width="7" stroke-linecap="round"
				class={h === busiest || h === (busiest + 1) % 24 ? 'stroke-primary' : 'stroke-foreground/25'}
			><title>{hourFmt.format(day(0, h))} · {listened(secs, tag)}</title></line>
		{/each}
		<text x="120" y="112" text-anchor="middle" class="fill-foreground text-2xl font-semibold">{clock(busiest)}–{clock(busiest + 2)}</text>
		{#each [[120, 10, 0], [228, 116, 6], [120, 222, 12], [12, 116, 18]] as [x, y, h] (h)}
			<text {x} {y} text-anchor="middle" class="fill-muted-foreground text-xs">{clock(h)}</text>
		{/each}
	</svg>
{/if}
{#if part === 'grid'}
<div class="grid min-w-[28rem] flex-1 grid-cols-[auto_repeat(24,minmax(0,1fr))] items-center gap-1 xl:gap-1.5">
	{#each ROWS as d (d)}
		<span class="pr-2 text-xs text-muted-foreground">{shortDay.format(day(d))}</span>
		{#each { length: 24 } as _, h (h)}
			{const secs = $derived(hours[d * 24 + h] ?? 0)}
			<div
				class="aspect-square rounded-[3px] xl:rounded-[5px] {SHADES[heat(secs, max)]}"
				title="{longDay.format(day(d))}, {hourFmt.format(day(d, h))} · {listened(secs, tag)}"
			></div>
		{/each}
	{/each}
	<span></span>
	{#each [0, 6, 12, 18] as h (h)}
		<span class="col-span-6 pt-1 text-xs text-muted-foreground">{hourFmt.format(day(0, h))}</span>
	{/each}
</div>
{/if}
</div>
{#if part === 'grid'}
<div class="mt-3 flex items-center justify-end gap-1.5 text-xs text-muted-foreground">
	{t('stats.less')}
	{#each SHADES as shade (shade)}
		<span class="h-3 w-3 rounded-[3px] {shade}"></span>
	{/each}
	{t('stats.more')}
</div>
{/if}
