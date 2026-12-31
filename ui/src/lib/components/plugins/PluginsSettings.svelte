<script lang="ts">
	// Plugins: what is installed and whether it runs, what the lists offer, and the lists. Nothing
	// is fetched until the listener asks, and nothing is installed or switched on without reading
	// what it may do (PluginDialog.svelte).
	import { onDestroy, onMount } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Copy01Icon, Delete02Icon, Download04Icon, ReloadIcon, Upload04Icon } from '@hugeicons/core-free-icons';
	import * as api from '$lib/api';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Switch } from '$lib/components/ui/switch';
	import PluginDialog, { type Consent } from './PluginDialog.svelte';
	import PluginInspect from './PluginInspect.svelte';
	import { isRisky, may, risky, short, uses } from './permissions';
	import Segmented from '$lib/components/shell/Segmented.svelte';
	import { copyText } from '$lib/system/clipboard';
	import { currentLocale, t } from '$lib/i18n.svelte';
	import { toast, ui } from '$lib/player/player.svelte';
	import { loadPlugins, plugins, setPlugin } from '$lib/plugins/plugins.svelte';

	type Tab = 'installed' | 'browse' | 'sources' | 'activity';
	let tab = $state<Tab>('installed');
	let catalogs = $state<api.PluginCatalog[] | null>(null);
	let sources = $state<api.PluginSource[]>([]);
	let loading = $state(false);
	let query = $state('');
	let address = $state('');
	let removing = $state('');
	let consent = $state<Consent | null>(null);
	let inside = $state<{ id: string; report: api.PluginReport } | null>(null);
	let log = $state<api.PluginLogEntry[]>([]);

	let alive = true;
	let browseSeq = 0;
	let sourcesSeq = 0;
	let logSeq = 0;
	let inspectSeq = 0;
	let askSeq = 0;
	onDestroy(() => {
		alive = false;
	});

	const fail = (e: unknown) => toast.error(String(e));
	onMount(() => {
		void loadPlugins();
	});
	// No plugin styles the window while consent is being asked for.
	$effect(() => {
		plugins.guard = !!consent;
		return () => (plugins.guard = false);
	});

	async function browse() {
		const seq = ++browseSeq;
		loading = true;
		try {
			const next = await api.pluginBrowse();
			if (!alive || seq !== browseSeq) return;
			catalogs = next;
			await loadPlugins();
		} catch (e) {
			if (alive && seq === browseSeq) fail(e);
		} finally {
			if (alive && seq === browseSeq) loading = false;
		}
	}
	async function loadSources() {
		const seq = ++sourcesSeq;
		try {
			const next = await api.pluginSources();
			if (alive && seq === sourcesSeq) sources = next;
		} catch (e) {
			if (alive && seq === sourcesSeq) fail(e);
		}
	}
	async function loadLog() {
		const seq = ++logSeq;
		try {
			const next = await api.pluginLog();
			if (alive && seq === logSeq) log = [...next].reverse();
		} catch (e) {
			if (alive && seq === logSeq) fail(e);
		}
	}

	function show(next: Tab) {
		tab = next;
		if (next === 'browse' && !catalogs && !loading) void browse();
		if (next === 'sources') void loadSources();
		if (next === 'activity') void loadLog();
	}

	/** The list a later version of an installed plugin can be had from. */
	const newer = (id: string) => {
		for (const c of catalogs ?? []) {
			const found = c.plugins.find((p) => p.id === id && p.update);
			if (found) return { source: c.url, version: found.version };
		}
	};

	const listed = $derived.by(() => {
		const q = query.trim().toLowerCase();
		return (catalogs ?? []).map((c) => ({
			...c,
			plugins: c.plugins.filter((p) => !q || `${p.name} ${p.description} ${p.author}`.toLowerCase().includes(q))
		}));
	});

	async function fromZip() {
		const seq = ++askSeq;
		try {
			const review = await api.pluginPick(t('settings.plugins.zip_filter'));
			if (alive && seq === askSeq && review) consent = { kind: 'install', ...review };
		} catch (e) {
			if (alive && seq === askSeq) fail(e);
		}
	}

	async function fromList(source: string, id: string) {
		const seq = ++askSeq;
		loading = true;
		try {
			const review = await api.pluginFetch(source, id);
			if (alive && seq === askSeq) consent = { kind: 'install', ...review };
		} catch (e) {
			if (alive && seq === askSeq) fail(e);
		} finally {
			if (alive && seq === askSeq) loading = false;
		}
	}

	async function accept(enable: boolean) {
		const asked = consent;
		consent = null;
		if (!asked) return;
		if (asked.kind === 'enable') return setPlugin(asked.id, true);
		try {
			await api.pluginInstall(asked.sha256);
			delete plugins.panels[asked.id];
			if (enable) await setPlugin(asked.id, true);
			else await loadPlugins();
			toast.success(t('settings.plugins.installed_toast', { name: asked.name }));
			if (!alive) return;
			tab = 'installed';
			if (catalogs) await browse();
		} catch (e) {
			fail(e);
		}
	}

	async function remove(id: string) {
		removing = '';
		try {
			await api.pluginRemove(id);
			delete plugins.panels[id];
			if (inside?.id === id) inside = null;
			await loadPlugins();
			if (alive && catalogs) await browse();
		} catch (e) {
			fail(e);
		}
	}

	async function addSource() {
		if (!address.trim()) return;
		try {
			await api.pluginSourceAdd(address.trim());
			if (!alive) return;
			address = '';
			catalogs = null;
			await loadSources();
		} catch (e) {
			fail(e);
		}
	}
	const removeSource = (url: string) =>
		api.pluginSourceRemove(url).then(() => {
			if (!alive) return;
			catalogs = null;
			return loadSources();
		}, fail);

	const when = (at: number) => new Date(at * 1000).toLocaleString(currentLocale.tag);

	/** Read before agreeing: the question carries what is inside. */
	async function ask(p: api.PluginInfo) {
		const seq = ++askSeq;
		try {
			const report = await api.pluginInspect(p.id);
			if (alive && seq === askSeq) consent = { kind: 'enable', ...p, report };
		} catch (e) {
			if (alive && seq === askSeq) fail(e);
		}
	}
	async function inspect(id: string) {
		if (inside?.id === id) {
			inspectSeq++;
			inside = null;
			return;
		}
		const seq = ++inspectSeq;
		try {
			const report = await api.pluginInspect(id);
			if (alive && seq === inspectSeq) inside = { id, report };
		} catch (e) {
			if (alive && seq === inspectSeq) fail(e);
		}
	}
	const clearLog = () => api.pluginLogClear().then(() => alive && (log = []), fail);
	/** Who made it and how much it asks, in one line; what reaches outside is named. */
	const byline = (p: { author: string; permissions: string[]; hosts: string[] }) =>
		[p.author, t('settings.plugins.permission_count', { count: p.permissions.length }), p.hosts.join(', ')].filter(Boolean).join(' · ');
	const outside = (permissions: string[]) => permissions.filter(isRisky).map(short).join(', ');
	const copyDir = () => copyText(plugins.dir).then(() => toast.success(t('settings.plugins.copied')), fail);
</script>

<div class="min-w-0 flex-1 overflow-y-auto px-6 py-4">
	<div class="mx-auto flex max-w-2xl flex-col gap-4">
		<Segmented
			value={tab}
			label={t('settings.tabs.plugins')}
			options={(['installed', 'browse', 'sources', 'activity'] as const).map((value) => ({ value, label: t(`settings.plugins.${value}`) }))}
			onpick={show}
		/>

		{#if tab === 'installed'}
			<div class="flex flex-wrap gap-2">
				<Button size="sm" onclick={fromZip}>
					<HugeiconsIcon icon={Upload04Icon} class="h-4 w-4" />
					{t('settings.plugins.install_zip')}
				</Button>
				<Button variant="outline" size="sm" onclick={browse} disabled={loading || !plugins.list.length}>
					<HugeiconsIcon icon={ReloadIcon} class="h-4 w-4" />
					{loading ? t('settings.plugins.loading') : t('settings.plugins.check_updates')}
				</Button>
			</div>
			{#if catalogs && plugins.list.length && !plugins.list.some((p) => newer(p.id))}
				<p class="text-xs text-muted-foreground">{t('settings.plugins.up_to_date')}</p>
			{/if}

			{#each plugins.list as p (p.id)}
				{const update = $derived(newer(p.id))}
				{const trouble = $derived(p.revoked ? 'revoked' : p.error ? 'error' : p.changed ? 'changed' : '')}
				<div data-settings-card class="overflow-hidden rounded-xl border bg-card">
					<div class="flex items-start justify-between gap-4 px-4 pt-3">
						<div class="min-w-0">
							<div class="flex flex-wrap items-center gap-x-2 text-sm font-medium">
								{p.name}
								<span class="text-xs font-normal text-muted-foreground">{p.version}</span>
								{#if p.official}<span class="rounded-full bg-primary/15 px-2 text-xs text-primary">{t('settings.plugins.official')}</span>{/if}
								{#if trouble}<span class="rounded-full bg-destructive/15 px-2 text-xs text-destructive">{t(`settings.plugins.state_${trouble}`)}</span>{/if}
							</div>
							<p class="line-clamp-2 text-xs text-muted-foreground">{p.description}</p>
							{#if p.signer}<p class="mt-1 text-xs text-muted-foreground">{byline(p)}</p>{/if}
							{#if risky(p.permissions)}<p class="text-xs text-destructive">{t('settings.plugins.reaches', { list: outside(p.permissions) })}</p>{/if}
							{#if p.error}<p class="mt-1 text-xs break-words text-destructive">{p.error}</p>{/if}
						</div>
						<Switch
							checked={p.enabled}
							disabled={!p.enabled && (p.revoked || !p.signer)}
							onCheckedChange={(on) => (on ? ask(p) : setPlugin(p.id, false))}
							aria-label={p.name}
						/>
					</div>
					<div class="flex flex-wrap items-center gap-2 px-3 py-2">
						{#if p.enabled && p.panel}
							<Button variant="outline" size="sm" onclick={() => (ui.pluginPanel = p.id)} aria-haspopup="dialog">{t('settings.plugins.configure')}</Button>
						{/if}
						{#if update}
							<Button size="sm" onclick={() => fromList(update.source, p.id)} disabled={loading}>{t('settings.plugins.update', { version: update.version })}</Button>
						{/if}
						<Button variant="ghost" size="sm" class="text-muted-foreground" onclick={() => inspect(p.id)} aria-expanded={inside?.id === p.id}>
							{t(inside?.id === p.id ? 'settings.plugins.hide' : 'settings.plugins.details')}
						</Button>
						{#if removing === p.id}
							<span class="ml-auto text-xs">{t('settings.plugins.remove_body')}</span>
							<Button variant="ghost" size="sm" onclick={() => (removing = '')}>{t('settings.plugins.cancel')}</Button>
							<Button variant="destructive" size="sm" onclick={() => remove(p.id)}>{t('settings.plugins.remove')}</Button>
						{:else}
							<Button variant="ghost" size="icon-sm" class="ml-auto text-muted-foreground" onclick={() => (removing = p.id)} aria-label={t('settings.plugins.remove_title', { name: p.name })} title={t('settings.plugins.remove')}>
								<HugeiconsIcon icon={Delete02Icon} class="h-4 w-4" />
							</Button>
						{/if}
					</div>
					{#if inside?.id === p.id}
						<div class="flex flex-col gap-2 border-t border-border/60 px-4 py-3 text-xs">
							{#if p.revoked}<p class="text-destructive">{t('settings.plugins.revoked_hint')}</p>{/if}
							{#if p.changed}<p class="text-destructive">{t('settings.plugins.changed_hint')}</p>{/if}
							<ul class="list-disc pl-4">
								{#each p.permissions as permission (permission)}<li class={isRisky(permission) ? 'text-destructive' : ''}>{may(permission)}</li>{/each}
							</ul>
							<p class="break-words text-muted-foreground">{uses(p)}</p>
							<p class="text-muted-foreground">{t('settings.plugins.publisher', { code: p.signer })}</p>
							<PluginInspect report={inside.report} />
						</div>
					{/if}
				</div>
			{:else}
				<div data-settings-card class="rounded-xl border bg-card px-4 py-8 text-center">
					<p class="text-sm font-medium">{t('settings.plugins.empty')}</p>
					<p class="mt-1 text-xs text-muted-foreground">{t('settings.plugins.empty_hint')}</p>
				</div>
			{/each}

			<div class="flex flex-wrap items-center gap-2">
				<Button variant="ghost" size="sm" class="text-muted-foreground" onclick={copyDir} disabled={!plugins.dir} title={plugins.dir}>
					<HugeiconsIcon icon={Copy01Icon} class="h-4 w-4" />
					{t('settings.plugins.copy_path')}
				</Button>
				<Button variant="ghost" size="sm" class="text-muted-foreground" onclick={loadPlugins}>
					<HugeiconsIcon icon={ReloadIcon} class="h-4 w-4" />
					{t('settings.plugins.reload')}
				</Button>
			</div>
			<p class="text-xs text-muted-foreground">{t('settings.plugins.safe_mode')}</p>
		{:else if tab === 'browse'}
			<div class="flex gap-2">
				<Input bind:value={query} placeholder={t('settings.plugins.search')} aria-label={t('settings.plugins.search')} />
				<Button variant="outline" size="sm" onclick={browse} disabled={loading}>
					<HugeiconsIcon icon={ReloadIcon} class="h-4 w-4" />
					{loading ? t('settings.plugins.loading') : t('settings.plugins.load')}
				</Button>
			</div>
			{#each listed as c (c.url)}
				<section class="flex flex-col gap-2">
					<h4 class="text-xs font-medium text-muted-foreground">
						{c.official ? t('settings.plugins.source_official') : c.name || c.url}
					</h4>
					{#if c.error}
						<p class="text-xs break-words text-destructive">{c.error}</p>
					{:else}
						<div data-settings-card class="divide-y divide-border/60 overflow-hidden rounded-xl border bg-card">
							{#each c.plugins as p (p.id)}
								<div class="flex items-start justify-between gap-4 px-4 py-3.5">
									<div class="min-w-0">
										<div class="flex flex-wrap items-center gap-x-2 text-sm font-medium">
											{p.name} <span class="text-xs font-normal text-muted-foreground">{p.version}</span>
											{#if p.official}<span class="rounded-full bg-primary/15 px-2 text-xs text-primary">{t('settings.plugins.official')}</span>{/if}
										</div>
										<p class="line-clamp-2 text-xs text-muted-foreground">{p.description}</p>
										<p class="mt-1 text-xs text-muted-foreground">{byline(p)}</p>
										{#if risky(p.permissions)}<p class="text-xs text-destructive">{t('settings.plugins.reaches', { list: outside(p.permissions) })}</p>{/if}
									</div>
									{#if p.installed && !p.update}
										<span class="shrink-0 text-xs text-muted-foreground">{t('settings.plugins.have')}</span>
									{:else}
										<Button size="sm" variant="outline" class="shrink-0" disabled={loading} onclick={() => fromList(c.url, p.id)}>
											<HugeiconsIcon icon={Download04Icon} class="h-4 w-4" />
											{p.update ? t('settings.plugins.update', { version: p.version }) : t('settings.plugins.get')}
										</Button>
									{/if}
								</div>
							{:else}
								<p class="px-4 py-6 text-center text-xs text-muted-foreground">{t('settings.plugins.nothing_listed')}</p>
							{/each}
						</div>
					{/if}
				</section>
			{/each}
		{:else if tab === 'sources'}
			<div data-settings-card class="divide-y divide-border/60 overflow-hidden rounded-xl border bg-card">
				{#each sources as s (s.url)}
					<div class="flex items-center justify-between gap-4 px-4 py-3">
						<div class="min-w-0">
							{#if s.official}<p class="text-sm font-medium">{t('settings.plugins.source_official')}</p>{/if}
							<p class="truncate text-xs text-muted-foreground" title={s.url}>{s.url}</p>
						</div>
						{#if !s.official}
							<Button variant="ghost" size="icon-sm" onclick={() => removeSource(s.url)} aria-label={t('settings.plugins.source_remove')} title={t('settings.plugins.source_remove')}>
								<HugeiconsIcon icon={Delete02Icon} class="h-4 w-4" />
							</Button>
						{/if}
					</div>
				{/each}
			</div>
			<form class="flex gap-2" onsubmit={(e) => (e.preventDefault(), addSource())}>
				<Input bind:value={address} placeholder={t('settings.plugins.source_placeholder')} aria-label={t('settings.plugins.source_add')} />
				<Button type="submit" size="sm">{t('settings.plugins.source_add')}</Button>
			</form>
			<p class="text-xs text-muted-foreground">{t('settings.plugins.sources_hint')}</p>
		{:else}
			<p class="text-xs text-muted-foreground">{t('settings.plugins.activity_hint')}</p>
			{#if log.length}
				<div><Button variant="outline" size="sm" onclick={clearLog}>{t('settings.plugins.clear')}</Button></div>
				<ul data-settings-card class="divide-y divide-border/60 overflow-hidden rounded-xl border bg-card">
					{#each log as e, i (i)}
						<li class="px-4 py-2 text-xs">
							<span class="font-medium">{e.plugin}</span>
							<span class="text-muted-foreground">{when(e.at)}</span>
							<span class="block break-all select-text">{e.what}</span>
						</li>
					{/each}
				</ul>
			{:else}
				<p class="text-center text-xs text-muted-foreground">{t('settings.plugins.no_activity')}</p>
			{/if}
		{/if}
	</div>
</div>

<PluginDialog {consent} onclose={() => (consent = null)} onaccept={accept} />
