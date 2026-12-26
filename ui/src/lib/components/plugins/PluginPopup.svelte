<script lang="ts">
	// One plugin's own controls, in a window. Opened by its "Set up" button or by one of its own
	// commands.
	import * as Dialog from '$lib/components/ui/dialog';
	import { t } from '$lib/i18n.svelte';
	import { ui } from '$lib/player/player.svelte';
	import { plugins } from '$lib/plugins/plugins.svelte';
	import PluginPanel from './PluginPanel.svelte';

	const plugin = $derived(plugins.list.find((p) => p.id === ui.pluginPanel && p.enabled));
</script>

<!-- Made when asked for, so it lands above whatever window it was asked from. -->
{#if plugin}
	<Dialog.Root open onOpenChange={(open) => !open && (ui.pluginPanel = '')}>
		<Dialog.Content class="flex max-h-[86vh] flex-col gap-0 overflow-hidden rounded-3xl p-0 sm:max-w-lg">
			<div class="shrink-0 px-4 pt-4 pb-3">
				<Dialog.Title class="text-lg font-semibold">{plugin.name}</Dialog.Title>
				<Dialog.Description class="text-xs text-muted-foreground">
					{plugin.version}{plugin.author ? ` · ${t('settings.plugins.by', { author: plugin.author })}` : ''}
				</Dialog.Description>
			</div>
			<div class="min-h-0 overflow-y-auto"><PluginPanel id={plugin.id} /></div>
		</Dialog.Content>
	</Dialog.Root>
{/if}
