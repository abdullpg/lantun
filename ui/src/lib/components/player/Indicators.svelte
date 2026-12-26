<script lang="ts">
	// What is changing the sound or where it plays: each shows only while it is on. Shared by the bar
	// and the stage.
	import { link } from '$lib/integrations/link.svelte';
	import { sleepTimer } from '$lib/player/sleepTimer.svelte';
	import { t } from '$lib/i18n.svelte';
	import DevicePicker from './DevicePicker.svelte';
	import SleepTimerMenu from './SleepTimerMenu.svelte';
</script>

{#if link.status !== 'off'}<DevicePicker />{/if}
<!-- The sleep timer lives in the … menu and gets a button here only while it is running. -->
{#if !link.remote}
	{#if sleepTimer.endsAt !== null}<SleepTimerMenu />{/if}
{/if}
