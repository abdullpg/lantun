<script lang="ts">
	// AutoEq profiles (autoeq.rs). The list is asked for only once this is opened.
	import { untrack } from 'svelte';
	import * as Dialog from '$lib/components/ui/dialog';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import * as api from '$lib/api';
	import { searchHeadphones } from '$lib/audio/autoeq';
	import { friendlyNetError, isUnreachable } from '$lib/system/neterr';
	import { logUi } from '$lib/system/errlog';
	import { t } from '$lib/i18n.svelte';

	let {
		open = $bindable(),
		onApply,
		onSave
	}: { open: boolean; onApply: (path: string, name: string) => Promise<void>; onSave: (name: string) => void } = $props();

	const SHOWN = 50;
	let list = $state.raw<{ entries: api.AutoEqEntry[]; fetchedAt: number } | null>(null);
	let loading = $state(false);
	let busy = $state(false);
	let applied = $state('');
	let error = $state('');
	let query = $state('');
	const hits = $derived(searchHeadphones(list?.entries ?? [], query));

	let loadSeq = 0;
	let applySeq = 0;

	function failed(e: unknown) {
		const raw = String(e);
		logUi('warn', `autoeq: ${raw}`);
		error = isUnreachable(raw)
			? friendlyNetError(raw, t('errors.unreachable'))
			: t('audio.autoeq.failed');
	}

	async function load(refresh: boolean) {
		const seq = ++loadSeq;
		loading = true;
		error = '';
		try {
			// A refresh that fails leaves the list there was.
			const next = await api.autoeqIndex(refresh);
			if (seq === loadSeq) list = next;
		} catch (e) {
			if (seq === loadSeq) failed(e);
		} finally {
			if (seq === loadSeq) loading = false;
		}
	}
	// Once per opening: a failed load is tried again the next time, not in a loop.
	function opened() {
		applied = '';
		error = '';
		if (!list && !loading) void load(false);
	}
	$effect(() => {
		if (open) untrack(opened);
	});

	async function apply(entry: api.AutoEqEntry) {
		const seq = ++applySeq;
		busy = true;
		error = '';
		try {
			await onApply(entry.path, entry.name);
			if (seq === applySeq) applied = entry.name;
		} catch (e) {
			if (seq === applySeq) failed(e);
		} finally {
			if (seq === applySeq) busy = false;
		}
	}
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="sm:max-w-lg">
		<Dialog.Title class="font-heading text-base font-semibold">{t('audio.autoeq.button')}</Dialog.Title>
		<Dialog.Description class="text-xs text-muted-foreground">{t('audio.autoeq.note')}</Dialog.Description>
		<Input bind:value={query} placeholder={t('audio.autoeq.search')} aria-label={t('audio.autoeq.search')} />

		<div class="h-72 overflow-y-auto">
			{#if loading && !list}
				<Skeleton class="h-full w-full rounded-xl" />
			{:else if query.trim() && list}
				{#each hits.slice(0, SHOWN) as entry (entry.path)}
					<div class="flex items-center gap-2 rounded-lg px-2 py-1.5 hover:bg-foreground/5">
						<div class="min-w-0 flex-1">
							<p class="truncate text-sm">{entry.name}</p>
							<p class="truncate text-xs text-muted-foreground">{entry.source}</p>
						</div>
						<Button
							variant="outline"
							size="sm"
							disabled={busy}
							onclick={() => apply(entry)}
							aria-label={`${t('audio.autoeq.apply')}: ${entry.name}, ${entry.source}`}
						>
							{t('audio.autoeq.apply')}
						</Button>
					</div>
				{:else}
					<p class="p-2 text-sm text-muted-foreground">{t('audio.autoeq.empty')}</p>
				{/each}
				{#if hits.length > SHOWN}
					<p class="p-2 text-xs text-muted-foreground">{t('audio.autoeq.more', { n: hits.length })}</p>
				{/if}
			{/if}
		</div>

		{#if error}
			<p class="text-sm break-words text-destructive" role="alert">{error}</p>
		{/if}
		{#if applied}
			<div class="flex items-center gap-2">
				<p class="min-w-0 flex-1 truncate text-sm" role="status">{t('audio.autoeq.applied', { name: applied })}</p>
				<Button size="sm" onclick={() => onSave(applied)}>{t('audio.autoeq.save')}</Button>
			</div>
		{/if}
		<div class="flex items-center gap-2 border-t pt-2">
			<p class="min-w-0 flex-1 truncate text-xs text-muted-foreground">
				{#if list}
					{t('audio.autoeq.updated', { n: list.entries.length, date: new Date(list.fetchedAt * 1000).toLocaleDateString() })}
				{/if}
			</p>
			<Button variant="ghost" size="sm" disabled={loading} onclick={() => load(true)}>{t('audio.autoeq.refresh')}</Button>
		</div>
	</Dialog.Content>
</Dialog.Root>