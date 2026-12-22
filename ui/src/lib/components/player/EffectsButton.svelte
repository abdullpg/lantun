<script lang="ts">
	// Tempo, pitch and reverb, one press away. Lit while any of them is on: a speed set last week
	// and forgotten is the case to catch, since the song then just sounds wrong.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { AudioWave01Icon } from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import { playback, ui } from '$lib/player.svelte';
	import { link } from '$lib/link.svelte';
	import { t } from '$lib/i18n.svelte';

	let { label = false }: { label?: boolean } = $props();
	const on = $derived(playback.speed !== 1 || playback.semitones !== 0 || playback.reverb.enabled);
</script>

{#if !link.remote}
	<Button
		variant="ghost"
		size={label ? 'sm' : 'icon'}
		onclick={() => (ui.tempoPitchOpen = !ui.tempoPitchOpen)}
		aria-label={t('dialogs.tempo_pitch.title')}
		title={t('dialogs.tempo_pitch.title')}
		aria-expanded={ui.tempoPitchOpen}
		class={on || ui.tempoPitchOpen ? 'text-primary' : ''}
	>
		<HugeiconsIcon icon={AudioWave01Icon} class="ico-eq size-[1.125rem]" />
		{#if label}<span class="max-lg:hidden">{t('player.effects')}</span>{/if}
	</Button>
{/if}
