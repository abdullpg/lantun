<script lang="ts" module>
	import type { PluginInfo, PluginReview } from '$lib/api';

	/** What is being agreed to: a zip about to be installed, or a plugin about to be switched on. */
	export type Consent =
		| ({ kind: 'install' } & PluginReview)
		| ({ kind: 'enable' } & PluginInfo & Partial<Pick<PluginReview, 'report'>>);
</script>

<script lang="ts">
	import * as AlertDialog from '$lib/components/ui/alert-dialog';
	import { Button } from '$lib/components/ui/button';
	import { Checkbox } from '$lib/components/ui/checkbox';
	import { t } from '$lib/i18n.svelte';
	import PluginInspect from './PluginInspect.svelte';
	import { isRisky, may, risky, uses } from './permissions';

	let { consent, onclose, onaccept }: { consent: Consent | null; onclose: () => void; onaccept: (enable: boolean) => void } = $props();

	// A plugin that reaches outside the app is agreed to three times over: what it asks, what is
	// inside it, and whose risk it is.
	let step = $state(1);
	let mine = $state(false);
	$effect(() => {
		void consent;
		step = 1;
		mine = false;
	});
	const danger = $derived(!!consent && risky(consent.permissions));
	const last = $derived(danger ? 3 : 1);
	const files = $derived(consent?.kind === 'install' ? consent.files : null);
</script>

<AlertDialog.Root open={!!consent} onOpenChange={(open) => !open && onclose()}>
	<AlertDialog.Content class="max-h-[85vh] overflow-y-auto data-[size=default]:max-w-lg data-[size=default]:sm:max-w-lg">
		{#if consent}
			<AlertDialog.Header>
				<AlertDialog.Title>
					{t(consent.kind === 'install' ? 'settings.plugins.review_title' : 'settings.plugins.enable_title', { name: consent.name })}
				</AlertDialog.Title>
				<AlertDialog.Description>{consent.description}</AlertDialog.Description>
			</AlertDialog.Header>
			<div class="flex min-w-0 flex-col gap-3 text-sm">
				<p class="text-xs text-muted-foreground">
					{consent.version}{consent.author ? ` · ${t('settings.plugins.by', { author: consent.author })}` : ''} ·
					{#if consent.official}<span class="font-medium text-primary">{t('settings.plugins.official')}</span> ·{/if}
					{t('settings.plugins.publisher', { code: consent.signer })}
				</p>
				{#if danger}<p class="text-xs font-medium">{t('settings.plugins.step', { step, last })}</p>{/if}

				{#if step === 1}
					{#if consent.kind === 'install' && consent.replaces}<p class="text-xs">{t('settings.plugins.replaces', { version: consent.replaces })}</p>{/if}
					{#if consent.kind === 'install' && consent.other_source}<p class="text-xs font-medium text-destructive">{t('settings.plugins.other_source')}</p>{/if}
					<div>
						<p class="font-medium">{t('settings.plugins.asks')}</p>
						<ul class="mt-1 list-disc pl-5">
							{#each consent.permissions as p (p)}
								<li class={isRisky(p) ? 'text-destructive' : ''}>
									{may(p)}
									{#if consent.kind === 'install' && consent.added.includes(p)}<span class="ml-1 rounded-full bg-destructive/15 px-1.5 text-xs text-destructive">{t('settings.plugins.new_permission')}</span>{/if}
								</li>
							{:else}
								<li>{t('settings.plugins.may_nothing')}</li>
							{/each}
						</ul>
					</div>
					<p class="text-xs text-muted-foreground">{uses(consent)}</p>
					{#if files}
						<details class="min-w-0 text-xs">
							<summary class="cursor-pointer text-muted-foreground">{t('settings.plugins.files', { count: files.length })}</summary>
							<ul class="mt-1 max-h-32 overflow-y-auto">
								{#each files as f (f.name)}
									<li class="flex justify-between gap-3"><span class="truncate">{f.name}</span><span class="tabular-nums">{Math.ceil(f.size / 1024)} KB</span></li>
								{/each}
							</ul>
							{#if consent.kind === 'install'}<p class="mt-1 break-all">{t('settings.plugins.sha')}: {consent.sha256}</p>{/if}
						</details>
					{/if}
					{#if !danger && consent.report}
						<details class="min-w-0 text-xs">
							<summary class="cursor-pointer text-muted-foreground">{t('settings.plugins.inspect')}</summary>
							<div class="mt-1"><PluginInspect report={consent.report} /></div>
						</details>
					{/if}
				{:else if step === 2 && consent.report}
					<p class="text-xs text-muted-foreground">{t('settings.plugins.inspect_hint')}</p>
					<PluginInspect report={consent.report} />
				{:else}
					<div class="rounded-xl border border-destructive/40 bg-destructive/10 p-3 text-xs">
						<p class="font-medium text-destructive">{t('settings.plugins.risk_title')}</p>
						<p class="mt-1">{t('settings.plugins.risk_body')}</p>
						{#if consent.hosts.length}<p class="mt-1 break-all">{t('settings.plugins.uses_web', { sites: consent.hosts.join(', ') })}</p>{/if}
					</div>
					<label class="flex cursor-pointer items-start gap-2 text-xs">
						<Checkbox bind:checked={mine} />
						<span>{t('settings.plugins.risk_mine')}</span>
					</label>
				{/if}
				<p class="text-xs text-muted-foreground">{t('settings.plugins.trust_note')}</p>
			</div>
			<AlertDialog.Footer>
				<AlertDialog.Cancel>{t('settings.plugins.cancel')}</AlertDialog.Cancel>
				{#if consent.kind === 'install'}
					<Button variant="outline" onclick={() => onaccept(false)}>{t('settings.plugins.install')}</Button>
				{/if}
				{#if step < last}
					<Button onclick={() => step++} disabled={step === 2 && !consent.report}>{t('settings.plugins.next')}</Button>
				{:else}
					<Button variant={danger ? 'destructive' : 'default'} disabled={danger && !mine} onclick={() => onaccept(true)}>
						{t(consent.kind === 'install' ? 'settings.plugins.install_enable' : 'settings.plugins.enable')}
					</Button>
				{/if}
			</AlertDialog.Footer>
		{/if}
	</AlertDialog.Content>
</AlertDialog.Root>