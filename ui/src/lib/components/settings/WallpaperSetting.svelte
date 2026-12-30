<script lang="ts">
	// Wallpaper mode's switch, address and two lines of how-to. Used in Settings and in theater.
	import { Switch } from '$lib/components/ui/switch';
	import { Slider } from '$lib/components/ui/slider';
	import { copyText } from '$lib/system/clipboard';
	import { wallAddress } from '$lib/system/wallpaper.svelte';
	import { wallExport, wallWatchers } from '$lib/api/system';
	import { appearance, setAppearance } from '$lib/theme/theme.svelte';
	import { toast } from '$lib/player/player.svelte';
	import { t } from '$lib/i18n.svelte';

	const url = $derived(wallAddress(appearance.wallKey));

	// A wallpaper app that has the address open is connected; asked only while this is on screen.
	let watching = $state(0);
	$effect(() => {
		if (!appearance.wallpaper) return;
		const ask = () => wallWatchers().then((n) => (watching = n), () => {});
		ask();
		const timer = setInterval(ask, 2000);
		return () => clearInterval(timer);
	});

	function set(wallpaper: boolean) {
		// 128 random bits, made once, so the address stays the same from then on.
		const wallKey =
			appearance.wallKey ||
			Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join('');
		setAppearance({ wallpaper, wallKey });
	}
</script>

<label class="flex cursor-pointer items-center justify-between gap-3 text-sm font-medium">
	{t('kinetic.wallpaper')}
	<Switch checked={appearance.wallpaper} onCheckedChange={set} />
</label>
<p class="mt-1 text-xs text-muted-foreground">{t('kinetic.wallpaper_hint')}</p>
{#if appearance.wallpaper && appearance.wallKey}
	<p class="mt-2 text-xs font-medium {watching ? 'text-primary' : 'text-muted-foreground'}" role="status">
		{watching ? t('kinetic.wallpaper_connected', { count: watching }) : t('kinetic.wallpaper_waiting')}
	</p>
	<label class="mt-2 flex cursor-pointer items-center justify-between gap-3 text-sm">
		{t('kinetic.wallpaper_rain')}
		<Switch checked={appearance.wallRainOn} onCheckedChange={(wallRainOn) => setAppearance({ wallRainOn })} />
	</label>
	<label class="mt-2 flex cursor-pointer items-center justify-between gap-3 text-sm">
		{t('kinetic.wallpaper_desktop')}
		<Switch checked={appearance.wallDesktop} onCheckedChange={(wallDesktop) => setAppearance({ wallDesktop })} />
	</label>
	<div class="mt-2 flex items-center justify-between gap-3 text-sm">
		<span>{t('kinetic.wallpaper_dim')}</span>
		<div class="w-32 shrink-0">
			<Slider
				type="single"
				aria-label={t('kinetic.wallpaper_dim')}
				min={0}
				max={90}
				step={5}
				value={appearance.wallDim}
				onValueChange={(wallDim: number) => setAppearance({ wallDim })}
			/>
		</div>
	</div>
	<label class="mt-2 flex items-center justify-between gap-3 text-sm">
		{t('kinetic.wallpaper_card')}
		<select
			value={appearance.wallCard}
			onchange={(e) => setAppearance({ wallCard: e.currentTarget.value as typeof appearance.wallCard })}
			class="cursor-pointer rounded-lg border border-border bg-muted/60 px-2.5 py-1 text-xs text-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring"
		>
			{#each ['off', 'tl', 'tr', 'bl', 'br'] as at (at)}
				<option value={at}>{t(`kinetic.wallpaper_card_${at}` as Parameters<typeof t>[0])}</option>
			{/each}
		</select>
	</label>
	<code class="mt-2 block rounded-lg bg-foreground/5 px-2 py-1.5 text-xs break-all select-all">{url}</code>
	<button
		type="button"
		onclick={() => copyText(url).catch((e) => toast.error(String(e)))}
		class="mt-1.5 cursor-pointer rounded-lg bg-foreground/10 px-2.5 py-1.5 text-xs transition-colors hover:bg-foreground/15"
	>
		{t('kinetic.wallpaper_copy')}
	</button>
	<p class="mt-2 text-xs text-muted-foreground">{t('kinetic.wallpaper_how')}</p>
	<button
		type="button"
		onclick={() =>
			wallExport(appearance.wallKey).then(
				(path) => toast(t('kinetic.wallpaper_installed', { path })),
				(e) => toast.error(String(e))
			)}
		class="mt-2 cursor-pointer rounded-lg bg-primary px-2.5 py-1.5 text-xs font-semibold text-primary-foreground transition-colors hover:bg-primary/85"
	>
		{t('kinetic.wallpaper_install')}
	</button>
{/if}