<script lang="ts">
	// A persistent reminder next to the track title while Offline Mode is on (Settings > Playback):
	// without it, a track that refuses to play (AppState::resolve's Offline Mode guard) looks like a
	// bug rather than the setting working as intended.
	import { t } from '$lib/i18n.svelte';
</script>

<span
	class="inline-flex h-4 shrink-0 items-center gap-1 rounded-full bg-muted px-2 text-[0.6875rem] font-semibold uppercase leading-none tracking-wider text-muted-foreground"
	title={t('settings.data.offline_mode_hint')}
>
	{t('settings.data.offline_mode')}
</span>
