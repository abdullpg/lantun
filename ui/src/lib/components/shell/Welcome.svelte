<script module lang="ts">
	// What greets you at launch: a short tour for a new listener, what changed after an update.
	export const welcome = $state({ show: null as 'tour' | 'news' | null });
	const SEEN = 'lantun:seenVersion';
</script>

<script lang="ts">
	import { onMount } from 'svelte';
	import { fly } from 'svelte/transition';
	import { cubicOut } from 'svelte/easing';
	import { getVersion } from '@tauri-apps/api/app';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowRight01Icon, Clock01Icon, MusicNote01Icon, Search01Icon } from '@hugeicons/core-free-icons';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Button } from '$lib/components/ui/button';
	import LogoMark from './LogoMark.svelte';
	import Changelog from './Changelog.svelte';
	import * as api from '$lib/api';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { t } from '$lib/i18n.svelte';

	const STEPS = [
		{ id: 'hello', icon: null },
		{ id: 'lyrics', icon: MusicNote01Icon },
		{ id: 'swipe', icon: ArrowRight01Icon },
		{ id: 'search', icon: Search01Icon },
		{ id: 'home', icon: Clock01Icon }
	] as const;

	let version = $state('');
	let step = $state(0);
	let dir = $state(1);
	const current = $derived(STEPS[step]);

	const go = (to: number) => ((dir = to > step ? 1 : -1), (step = to));
	const next = () => (step < STEPS.length - 1 ? go(step + 1) : close());
	// Closing by any road counts as seen: nothing comes back until the next version.
	function close() {
		welcome.show = null;
		step = 0;
		if (version) localStorage.setItem(SEEN, version);
	}

	onMount(async () => {
		try {
			version = await getVersion();
			const seen = localStorage.getItem(SEEN);
			if (seen === version) return;
			// Nothing ever played and no version seen: a new listener. Anyone else has just updated.
			const fresh = !seen && !(await api.listeningStats(0)).plays;
			welcome.show = fresh ? 'tour' : 'news';
		} catch (e) {
			console.warn('welcome', e);
		}
	});
</script>

<Dialog.Root open={welcome.show !== null} onOpenChange={(open) => !open && close()}>
	<Dialog.Content class="gap-0 overflow-hidden rounded-3xl p-0 sm:max-w-md">
		{#if welcome.show === 'news'}
			<div class="px-6 pt-6">
				<Dialog.Title class="font-heading text-xl font-bold tracking-tight">{t('welcome.news_title')}</Dialog.Title>
				<Dialog.Description class="text-sm text-muted-foreground">{t('welcome.news_hint', { version })}</Dialog.Description>
			</div>
			<div class="max-h-[50dvh] overflow-y-auto px-6 py-2">
				<Changelog current={version} />
			</div>
			<div class="flex justify-end px-6 pb-5 pt-2">
				<Button onclick={close}>{t('welcome.done')}</Button>
			</div>
		{:else}
			<!-- One grid cell, so the step leaving and the one arriving cross instead of stacking. -->
			<div class="grid overflow-hidden">
				{#key step}
					<div
						class="flex min-h-64 flex-col items-center justify-center gap-4 px-8 pb-4 pt-10 text-center [grid-area:1/1]"
						in:fly={{ x: 48 * dir, duration: motionMs(360), easing: cubicOut }}
						out:fly={{ x: -48 * dir, duration: motionMs(220), easing: cubicOut }}
					>
						<span class="grid size-16 place-items-center rounded-[1.25rem] bg-primary/15 text-primary">
							{#if current.icon}<HugeiconsIcon icon={current.icon} class="size-8" />{:else}<LogoMark class="size-10" />{/if}
						</span>
						<Dialog.Title class="text-balance font-heading text-2xl font-bold tracking-tight">{t(`welcome.${current.id}_title`)}</Dialog.Title>
						<Dialog.Description class="text-pretty text-sm leading-relaxed text-muted-foreground">{t(`welcome.${current.id}_body`)}</Dialog.Description>
					</div>
				{/key}
			</div>
			<div class="flex justify-center gap-1.5 pb-4">
				{#each STEPS as s, i (s.id)}
					<button
						type="button"
						class="h-1.5 cursor-pointer rounded-full transition-[width,background-color] duration-300 {i === step ? 'w-5 bg-primary' : 'w-1.5 bg-foreground/20'}"
						aria-label={t('welcome.step', { n: i + 1 })}
						aria-current={i === step ? 'step' : undefined}
						onclick={() => go(i)}
					></button>
				{/each}
			</div>
			<div class="flex items-center gap-2 px-5 pb-5">
				<Button variant="ghost" size="sm" onclick={close}>{t('welcome.skip_all')}</Button>
				<span class="flex-1"></span>
				{#if step > 0}<Button variant="ghost" size="sm" onclick={() => go(step - 1)}>{t('welcome.back')}</Button>{/if}
				<Button size="sm" onclick={next}>{step < STEPS.length - 1 ? t('welcome.next') : t('welcome.done')}</Button>
			</div>
		{/if}
	</Dialog.Content>
</Dialog.Root>
