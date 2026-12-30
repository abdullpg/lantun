<script lang="ts">
	import { onMount } from 'svelte';
	import * as api from '$lib/api';
	import { t } from '$lib/i18n.svelte';
	import { toast } from '$lib/player/player.svelte';
	import { Button } from '$lib/components/ui/button';

	let { offline }: { offline: boolean } = $props();
	let status = $state<api.OfflineStatus>();
	let mounted = true;

	const refresh = async () => {
		try {
			const next = await api.offlineReady();
			if (mounted) status = next;
		} catch (e) {
			console.warn(e);
		}
	};

	onMount(() => {
		void refresh();
		return () => {
			mounted = false;
		};
	});

	// Poll only while a background prepare job is actually running.
	$effect(() => {
		if (!status?.running) return;
		const timer = setInterval(() => void refresh(), 2000);
		return () => clearInterval(timer);
	});

	const missing = $derived(status ? status.songs - status.lyrics - status.no_lyrics : 0);

	async function prepare() {
		try {
			await api.prepareOffline();
			await refresh();
		} catch (e) {
			toast.error(String(e));
		}
	}
</script>

<div class="flex flex-wrap items-center gap-3 px-4 py-3">
	<div class="min-w-40 flex-1">
		<p class="text-sm font-medium">{t('settings.data.offline_ready')}</p>
		<p class="text-xs text-muted-foreground tabular-nums">
			{#if status}
				{t('settings.data.offline_ready_counts', {
					songs: status.songs,
					lyrics: status.lyrics,
					covers: status.covers
				})}
				<br />
				{t('settings.data.offline_ready_rest', { missing, none: status.no_lyrics })}
			{:else}
				…
			{/if}
		</p>
	</div>
	<Button variant="outline" size="sm" disabled={offline || status?.running} onclick={prepare}>
		{status?.running ? t('settings.data.offline_preparing') : t('settings.data.offline_prepare')}
	</Button>
</div>