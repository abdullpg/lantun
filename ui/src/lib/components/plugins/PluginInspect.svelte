<script lang="ts">
	// What is inside a plugin, to be read before and after agreeing to it: what stands out, every
	// address in it, what was written encoded (opened here), and its text, source and module.
	import type { PluginReport } from '$lib/api';
	import { t, type TranslationKey } from '$lib/i18n.svelte';

	let { report }: { report: PluginReport } = $props();

	const tone = { danger: 'bg-destructive/15 text-destructive', warn: 'bg-primary/15 text-primary', info: 'bg-muted text-muted-foreground' };
</script>

<div class="flex min-w-0 flex-col gap-2 text-xs">
	<ul class="flex flex-col gap-1">
		{#each report.findings as f, i (i)}
			<li class="flex min-w-0 items-start gap-2">
				<span class="shrink-0 rounded-full px-2 {tone[f.level]}">{t(`settings.plugins.level_${f.level}` as TranslationKey)}</span>
				<span class="min-w-0 break-words">
					{t(`settings.plugins.find_${f.kind}` as TranslationKey)}
					<span class="text-muted-foreground">{f.file}</span>
					{#if f.detail}<code class="block break-all text-muted-foreground">{f.detail}</code>{/if}
				</span>
			</li>
		{:else}
			<li class="text-muted-foreground">{t('settings.plugins.nothing_found')}</li>
		{/each}
	</ul>

	{#if report.addresses.length}
		<details>
			<summary class="cursor-pointer">{t('settings.plugins.addresses', { count: report.addresses.length })}</summary>
			<ul class="mt-1 max-h-32 overflow-y-auto">
				{#each report.addresses as a (a)}<li class="break-all">{a}</li>{/each}
			</ul>
		</details>
	{/if}
	{#if report.decoded.length}
		<details>
			<summary class="cursor-pointer">{t('settings.plugins.decoded', { count: report.decoded.length })}</summary>
			<ul class="mt-1 flex max-h-48 flex-col gap-1 overflow-y-auto">
				{#each report.decoded as d, i (i)}
					<li class="min-w-0">
						<span class="text-muted-foreground">{d.file} · {d.encoding} · <code class="break-all">{d.encoded}</code></span>
						<code class="block break-all whitespace-pre-wrap">{d.text}</code>
					</li>
				{/each}
			</ul>
		</details>
	{/if}
	{#each report.texts as file (file.file)}
		<details class="min-w-0">
			<summary class="cursor-pointer">{file.file}{file.truncated ? ` (${t('settings.plugins.cut')})` : ''}</summary>
			<pre class="mt-1 max-h-64 overflow-auto rounded-md bg-foreground/[0.06] p-2 text-[11px] select-text">{file.text}</pre>
		</details>
	{/each}
	{#if report.strings.length}
		<details class="min-w-0">
			<summary class="cursor-pointer">{t('settings.plugins.strings', { count: report.strings.length })}</summary>
			<pre class="mt-1 max-h-48 overflow-auto rounded-md bg-foreground/[0.06] p-2 text-[11px] select-text">{report.strings.join('\n')}</pre>
		</details>
	{/if}
</div>
