<script lang="ts">
	// Plugins in a window of their own: the same screen Settings shows, reached from the search
	// palette and the app menu.
	import * as Dialog from '$lib/components/ui/dialog';
	import { t } from '$lib/i18n.svelte';
	import { ui } from '$lib/player/player.svelte';
	import PluginsSettings from './PluginsSettings.svelte';
</script>

<!-- Made when asked for, so it lands above whatever window it was asked from. -->
{#if ui.pluginsOpen}
	<Dialog.Root open onOpenChange={(open) => (ui.pluginsOpen = open)}>
		<Dialog.Content class="flex h-[min(44rem,86vh)] flex-col gap-0 overflow-hidden rounded-3xl p-0 sm:max-w-3xl">
			<div class="shrink-0 px-6 pt-5 pb-1">
				<Dialog.Title class="text-xl font-semibold">{t('settings.tabs.plugins')}</Dialog.Title>
				<Dialog.Description class="text-sm text-muted-foreground">{t('settings.plugins.intro')}</Dialog.Description>
			</div>
			<PluginsSettings />
		</Dialog.Content>
	</Dialog.Root>
{/if}
