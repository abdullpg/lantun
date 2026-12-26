<script lang="ts">
	// The Downloads page (Settings ▸ Data & storage): every row download.rs's worker is holding,
	// finished, or gave up on, with a cancel/remove action per row. Refetches on `downloads-changed`
	// (queued, done, failed, removed) and `download-progress` (bytes, throttled in Rust).
	import { onMount } from 'svelte';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Cancel01Icon, Delete02Icon, MusicNote01Icon } from '@hugeicons/core-free-icons';
	import { Button } from '$lib/components/ui/button';
	import * as api from '$lib/api';
	import type { DownloadRow } from '$lib/api';
	import { thumb } from '$lib/library/thumb';
	import { t } from '$lib/i18n.svelte';
	import { toast } from '$lib/player/player.svelte';

	function remove(id: string) {
		api.removeDownload(id).then(() => toast.success(t('downloads.removed'))).catch((e) => toast.error(String(e)));
	}
	function cancel(id: string) {
		api.cancelDownload(id).then(() => toast(t('downloads.canceled'))).catch((e) => toast.error(String(e)));
	}

	// `pendingOnly`: just what isn't finished, for the Library tab, which lists the rest as songs.
	let { pendingOnly = false }: { pendingOnly?: boolean } = $props();

	let rows = $state<DownloadRow[]>([]);
	const visible = $derived(pendingOnly ? rows.filter((r) => r.state !== 'done') : rows);
	// A thumbnail that fails to load (a stale remote URL, or a local copy deleted outside the app)
	// must fall back to the plain music-note tile, never the browser's broken-image icon.
	let failedThumbs = $state<Set<string>>(new Set());

	async function refresh() {
		rows = await api.listDownloads().catch(() => []);
	}

	onMount(() => {
		refresh();
		const unlisten = [api.onDownloadsChanged(refresh), api.onDownloadProgress(onProgress)];
		return () => {
			unlisten.forEach((p) => p.then((u) => u()));
		};
	});

	// Patched in place rather than a full `refresh()`: this fires several times a second while a
	// track downloads, and a row's own identity (title, state) hasn't changed, only its progress.
	function onProgress(p: { videoId: string; bytesDone: number; bytesTotal: number | null }) {
		const row = rows.find((r) => r.videoId === p.videoId);
		if (row) {
			row.bytesDone = p.bytesDone;
			if (p.bytesTotal !== null) row.bytesTotal = p.bytesTotal;
		}
	}

	function bytes(n: number): string {
		if (n < 1024) return `${n} B`;
		if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
		return `${(n / (1024 * 1024)).toFixed(1)} MB`;
	}

	function pct(r: DownloadRow): number {
		if (!r.bytesTotal) return 0;
		return Math.min(100, Math.round((r.bytesDone / r.bytesTotal) * 100));
	}

	// A summary line above the list — most useful right after queuing a whole playlist, when the
	// list itself is a wall of "queued" rows and "how far along is this, overall" isn't obvious
	// from any one of them. Computed from `rows`, not asked of Rust: the backend has no notion of
	// "a batch", just a flat queue, and nothing here needs it to.
	const done = $derived(rows.filter((r) => r.state === 'done').length);
	const active = $derived(rows.filter((r) => r.state === 'downloading' || r.state === 'queued').length);
	const downloadedBytes = $derived(rows.reduce((sum, r) => sum + r.bytesDone, 0));
</script>

{#if pendingOnly && !visible.length}
	<!-- nothing in flight -->
{:else if rows.length === 0}
	<p class="px-1 py-3 text-xs text-muted-foreground">{t('downloads.empty')}</p>
{:else}
	<p class="px-1 pb-2 text-xs text-muted-foreground">
		{active > 0
			? t('downloads.summary_active', { done, total: rows.length, size: bytes(downloadedBytes) })
			: t('downloads.summary_done', { done, size: bytes(downloadedBytes) })}
	</p>
	<div class="space-y-1">
		{#each visible as row (row.videoId)}
			<div class="flex items-center gap-2.5 rounded-lg px-1 py-1.5">
				{#if row.thumbnail && !failedThumbs.has(row.videoId)}
					<img data-fallback
						src={thumb(row.thumbnail, 40)}
						alt=""
						class="h-9 w-9 shrink-0 rounded object-cover"
						onerror={() => (failedThumbs = new Set(failedThumbs).add(row.videoId))}
					/>
				{:else}
					<div class="flex h-9 w-9 shrink-0 items-center justify-center rounded bg-muted">
						<HugeiconsIcon icon={MusicNote01Icon} class="h-4 w-4 text-muted-foreground" />
					</div>
				{/if}
				<div class="min-w-0 flex-1">
					<p class="truncate text-sm font-medium">{row.title}</p>
					<p class="truncate text-xs text-muted-foreground">
						{row.artists}
						{#if row.state === 'downloading'}
							· {bytes(row.bytesDone)}{row.bytesTotal ? ` / ${bytes(row.bytesTotal)}` : ''}
						{:else if row.state === 'failed'}
							· <span class="text-destructive">{row.error ?? t('downloads.failed')}</span>
						{:else if row.state === 'queued'}
							· {t('downloads.queued')}
						{:else if row.bytesTotal}
							· {bytes(row.bytesTotal)}
						{/if}
					</p>
					{#if row.state === 'downloading'}
						<div class="mt-1 h-1 w-full overflow-hidden rounded-full bg-muted">
							<div
								class="h-full rounded-full bg-primary transition-[width]"
								style="width:{pct(row)}%"
							></div>
						</div>
					{/if}
				</div>
				{#if row.state === 'done' || row.state === 'failed'}
					<Button
						variant="ghost"
						size="icon-xs"
						onclick={() => remove(row.videoId)}
						title={t('player.remove_download')}
						aria-label={t('player.remove_download')}
					>
						<HugeiconsIcon icon={Delete02Icon} class="h-4 w-4" />
					</Button>
				{:else}
					<Button
						variant="ghost"
						size="icon-xs"
						onclick={() => cancel(row.videoId)}
						title={t('common.cancel')}
						aria-label={t('common.cancel')}
					>
						<HugeiconsIcon icon={Cancel01Icon} class="ico-turn h-4 w-4" />
					</Button>
				{/if}
			</div>
		{/each}
	</div>
{/if}
