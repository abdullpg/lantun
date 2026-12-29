<script lang="ts" module>
	import type { DownloadRow, ImportSnapshot } from '$lib/api';
	import type { SleepOption } from '$lib/player/sleepTimer.svelte';

	// What was last seen: coming back to the tab shows it at once while it asks again.
	let kept: { job: ImportSnapshot | null; downloads: DownloadRow[]; sleep: { option: SleepOption | null } } = {
		job: null,
		downloads: [],
		sleep: { option: null }
	};
</script>

<script lang="ts">
	// The island's "Tasks" tab: the playlists lined up in the queue, a running import, downloads,
	// the sleep timer and what can be done with the song playing. Everything here is the app's own
	// state (the queue and the jobs live in Rust), so the island and the window never disagree.
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { PlayIcon, Cancel01Icon, Tick02Icon, Download04Icon, Link01Icon, Radio02Icon } from '@hugeicons/core-free-icons';
	import { onMount } from 'svelte';
	import * as api from '$lib/api';
	import type { SongItem } from '$lib/api';
	import { playback, startRadio, toast } from '$lib/player/player.svelte';
	import { queueTasks, type QueueTask } from '$lib/player/queue';
	import { SLEEP_OPTIONS } from '$lib/player/sleepTimer.svelte';
	import { enqueueItem } from '$lib/library/browse';
	import { copyText } from '$lib/system/clipboard';
	import { t } from '$lib/i18n.svelte';

	const tasks = $derived(queueTasks(playback.queue));

	let job = $state(kept.job);
	let downloads = $state(kept.downloads);
	let sleep = $state(kept.sleep);
	let copied = $state(false);

	const active = $derived(downloads.filter((d) => d.state === 'downloading' || d.state === 'queued'));
	const current = $derived(downloads.find((d) => d.state === 'downloading'));
	const percent = (a: number, b: number) => (b > 0 ? Math.min(100, Math.round((a / b) * 100)) : 0);

	/** The sleep timer runs in the main window: this one may be gone before it fires. */
	const askSleep = (option: SleepOption | 'off' | 'ask') => getCurrentWindow().emitTo('main', 'island-sleep', option).catch(() => {});

	onMount(() => {
		const refresh = () => api.listDownloads().then((r) => (downloads = r)).catch(() => {});
		refresh();
		api.importStatus().then((s) => (job = s)).catch(() => {});
		const offs = [
			api.onImportProgress((s) => (job = s)),
			api.onDownloadsChanged(refresh),
			api.onDownloadProgress((p) => {
				const row = downloads.find((d) => d.videoId === p.videoId);
				if (row) Object.assign(row, { bytesDone: p.bytesDone, bytesTotal: p.bytesTotal ?? row.bytesTotal });
			}),
			getCurrentWindow().listen<{ option: SleepOption | null }>('sleep-state', (e) => (sleep = e.payload))
		];
		offs[3].then(() => askSleep('ask'));
		return () => {
			kept = { job, downloads, sleep };
			offs.forEach((o) => o.then((stop) => stop()));
		};
	});

	// One change to the queue at a time: a second click would work from stale indices.
	let busy = $state(false);
	async function once(change: () => Promise<unknown>) {
		if (busy) return;
		busy = true;
		try {
			await change();
		} catch (e) {
			toast.error(String(e));
		} finally {
			busy = false;
		}
	}

	/** Highest first, so the indices still to go stay true. */
	const remove = (task: QueueTask) =>
		once(async () => {
			for (let i = task.last; i >= task.first; i--) await api.removeFromQueue(i);
		});

	/** Back to the window, where the import is reviewed. */
	async function review() {
		await getCurrentWindow().emitTo('main', 'island-import', null).catch(() => {});
		api.closeMini().catch(() => {});
	}

	const playing = $derived<SongItem | null>(
		playback.now
			? { video_id: playback.now.videoId, title: playback.now.title, artists: playback.now.artists, thumbnail: playback.now.thumbnail ?? undefined, duration: playback.now.duration ?? undefined }
			: null
	);
	const shareable = $derived(!!playing && !api.isLocalId(playing.video_id));
	async function copyLink() {
		if (!playing) return;
		await copyText(`https://music.youtube.com/watch?v=${playing.video_id}`);
		copied = true;
		setTimeout(() => (copied = false), 1500);
	}

	const small =
		'flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground hover:bg-foreground/10 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-wait disabled:opacity-50';
	const chip =
		'h-7 shrink-0 cursor-pointer rounded-full bg-foreground/8 px-2.5 text-[0.6875rem] font-medium hover:bg-foreground/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring aria-pressed:bg-primary aria-pressed:text-primary-foreground disabled:cursor-wait disabled:opacity-50';
	const head = 'px-2 pt-2 pb-0.5 text-[0.6875rem] font-semibold text-muted-foreground';
	const bar = 'h-1 overflow-hidden rounded-full bg-foreground/10';
</script>

{#if job && job.phase !== 'cancelled'}
	<p class={head}>{t('island_tasks.import')}</p>
	<div class="mx-2 flex shrink-0 flex-col gap-1">
		<p class="truncate text-xs font-medium">{job.lists.map((l) => l.name).join(', ')}</p>
		{#if job.phase === 'matching'}
			<div class={bar}><div class="h-full bg-primary" style="width:{percent(job.done, job.total)}%"></div></div>
			<p class="text-[0.6875rem] text-muted-foreground">{t('island_tasks.matching', { done: job.done, total: job.total })}</p>
		{:else if job.phase === 'creating'}
			<div class={bar}><div class="h-full bg-primary" style="width:{percent(job.step[0], job.step[1])}%"></div></div>
			<p class="text-[0.6875rem] text-muted-foreground">{t('island_tasks.creating')}</p>
		{:else if job.phase === 'review'}
			<button class="{chip} self-start" onclick={review}>{t('island_tasks.review', { matched: job.matched, check: job.check, missing: job.missing })}</button>
		{:else if job.phase === 'failed'}
			<p class="text-[0.6875rem] text-destructive">{t('island_tasks.failed')}</p>
		{:else}
			{#each job.results as r (r.id)}
				<div class="flex items-center gap-2">
					<span class="min-w-0 flex-1 truncate text-xs">{r.name}</span>
					<button class={chip} disabled={busy} onclick={() => once(() => enqueueItem({ kind: 'playlist', id: r.id, title: r.name }, false))}>{t('island_tasks.line_up')}</button>
				</div>
			{/each}
		{/if}
	</div>
{/if}

<p class={head}>{t('island_tasks.line')}</p>
{#each tasks as task, n (task.first)}
	<div class="flex shrink-0 items-center gap-2 rounded-xl px-2 py-1 {task.status === 'playing' ? 'bg-primary/15' : ''}">
		<span class="flex size-6 shrink-0 items-center justify-center rounded-full bg-foreground/10 text-[0.6875rem] font-semibold tabular-nums {task.status === 'done' ? 'text-muted-foreground' : ''}">
			{#if task.status === 'done'}<HugeiconsIcon icon={Tick02Icon} class="size-3.5" />{:else}{n + 1}{/if}
		</span>
		<span class="min-w-0 flex-1">
			<span class="block truncate text-xs leading-4 font-medium {task.status === 'done' ? 'text-muted-foreground' : ''}">{task.name || t('player.queue')}</span>
			<span class="block truncate text-[0.6875rem] leading-4 text-muted-foreground">
				{task.status === 'playing'
					? t('island_tasks.playing', { at: playback.queue.currentIndex - task.first + 1, total: task.last - task.first + 1 })
					: t(task.status === 'done' ? 'island_tasks.done' : 'island_tasks.waiting', { total: task.last - task.first + 1 })}
			</span>
		</span>
		{#if task.status !== 'playing'}
			<button class={small} onclick={() => api.playIndex(task.first)} aria-label={t('player.play')}>
				<HugeiconsIcon icon={PlayIcon} class="size-3.5" />
			</button>
		{/if}
		{#if task.status === 'waiting'}
			<button class={small} disabled={busy} onclick={() => remove(task)} aria-label={t('island_tasks.remove')}>
				<HugeiconsIcon icon={Cancel01Icon} class="size-3.5" />
			</button>
		{/if}
	</div>
{:else}
	<p class="px-2 py-1.5 text-xs text-muted-foreground">{t('island_tasks.empty')}</p>
{/each}

{#if active.length}
	<p class={head}>{t('island_tasks.downloads', { count: active.length })}</p>
	<div class="mx-2 flex shrink-0 flex-col gap-1">
		<p class="truncate text-xs">{current?.title ?? active[0].title}</p>
		<div class={bar}><div class="h-full bg-primary" style="width:{percent(current?.bytesDone ?? 0, current?.bytesTotal ?? 0)}%"></div></div>
	</div>
{/if}

<p class={head}>{t('player.sleep_timer')}</p>
<div class="mx-2 flex shrink-0 flex-wrap gap-1">
	{#each SLEEP_OPTIONS as option (option)}
		<button class={chip} aria-pressed={sleep.option === option} onclick={() => askSleep(sleep.option === option ? 'off' : option)}>
			{option === 'end_of_track' ? t('island_tasks.end_of_song') : t('island_tasks.minutes', { minutes: option })}
		</button>
	{/each}
</div>

{#if playing && shareable}
	<p class={head}>{t('island_tasks.this_song')}</p>
	<div class="mx-2 flex shrink-0 flex-wrap gap-1 pb-1">
		<button class="{chip} flex items-center gap-1" onclick={() => startRadio('song', playing.video_id)}>
			<HugeiconsIcon icon={Radio02Icon} class="size-3.5" />{t('island_tasks.radio')}
		</button>
		<button class="{chip} flex items-center gap-1" onclick={() => api.downloadTrack(playing).catch((e) => toast.error(String(e)))}>
			<HugeiconsIcon icon={Download04Icon} class="size-3.5" />{t('island_tasks.download')}
		</button>
		<button class="{chip} flex items-center gap-1" onclick={copyLink}>
			<HugeiconsIcon icon={copied ? Tick02Icon : Link01Icon} class="size-3.5" />{t(copied ? 'island_tasks.copied' : 'island_tasks.copy_link')}
		</button>
	</div>
{/if}
