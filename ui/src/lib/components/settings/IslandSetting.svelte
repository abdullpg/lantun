<script lang="ts">
	// The island showing by itself while the app is out of focus. Rust reads it (`mini.rs`).
	import { Switch } from '$lib/components/ui/switch';
	import { getSettings, setSetting } from '$lib/api';
	import { toast } from '$lib/player/player.svelte';
	import { t } from '$lib/i18n.svelte';

	let on = $state(true);
	getSettings()
		.then((s) => (on = s.island_auto !== 'false'))
		.catch(() => {});

	function set(value: boolean) {
		on = value;
		setSetting('island_auto', String(value)).catch((e) => toast.error(String(e)));
	}
</script>

<label class="flex cursor-pointer items-center justify-between gap-3 text-sm font-medium">
	{t('kinetic.island_auto')}
	<Switch checked={on} onCheckedChange={set} />
</label>
