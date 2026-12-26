// Karaoke state, models and switching it.

import * as api from '../../api';
import { t } from '../../i18n.svelte';
import { isUnavailableReason } from './controls.svelte';
import { playback } from './now.svelte';
import { toast } from './toasts.svelte';
import { ui } from './ui.svelte';

export const karaokeStatus = $state({
	state: 'off' as 'off' | 'needs-model' | 'preparing' | 'ready' | 'error' | 'too-long',
	progress: undefined as number | undefined,
	code: undefined as api.KaraokeErrorCode | undefined
});

export const karaokeQueue = $state<{ slots: api.KaraokeQueueSlot[] }>({ slots: [] });

export type KaraokeTrackState = {
	state: 'off' | 'needs-model' | 'preparing' | 'ready' | 'error' | 'too-long';
	progress?: number;
	code?: api.KaraokeErrorCode | undefined;
	/** Seconds until this track is ready, from how fast its progress has been moving. */
	etaSecs?: number;
};

export const karaokeByTrack = $state<Record<string, KaraokeTrackState>>({});

/** Tracks whose instrumental is already playing while the rest of it is still being made
 *  (`karaoke-streaming`): for the listener the vocals are gone, so they read as ready. */
export const karaokeStreaming = $state<Record<string, boolean>>({});

/** Where each preparing track's clock started: the first progress we saw, and when. Not state:
 *  only the estimate it produces is shown. */
export const karaokeEtaStart: Record<string, { at: number; progress: number; last: number }> = {};

/** The estimate needs a few percent of movement before it means anything; earlier than that it
 *  swings between "1 minute" and "20 minutes". */
export function karaokeEta(videoId: string, progress: number | undefined): number | undefined {
	if (progress === undefined) return undefined;
	const now = Date.now();
	const start = karaokeEtaStart[videoId];
	// A restarted job (switched quality, retried, or cancelled and wanted again, which sends no
	// event of its own) counts from zero again. Progress arrives once per chunk: about 2 s apart on
	// Light and 6 s on Best on a CPU, so a 30 s silence means the job stopped in between.
	if (!start || progress < start.progress || now - start.last > 30_000) {
		karaokeEtaStart[videoId] = { at: now, progress, last: now };
		return undefined;
	}
	start.last = now;
	const moved = progress - start.progress;
	if (moved < 0.03) return undefined;
	return (((now - start.at) / 1000) * (1 - progress)) / moved;
}

/** One track's karaoke state, for the panel's rows. Reactive when read inside `$derived`. */
export function karaokeTrack(videoId: string | undefined): KaraokeTrackState | undefined {
	return videoId ? karaokeByTrack[videoId] : undefined;
}

export function syncKaraokeStatus() {
	const id = playback.now?.videoId;
	const entry = id ? karaokeByTrack[id] : undefined;
	if (id && karaokeStreaming[id] && (!entry || entry.state === 'preparing')) {
		karaokeStatus.state = 'ready';
		karaokeStatus.progress = undefined;
		karaokeStatus.code = undefined;
	} else if (entry) {
		karaokeStatus.state = entry.state;
		karaokeStatus.progress = entry.progress;
		karaokeStatus.code = entry.code;
	} else {
		karaokeStatus.state = playback.karaoke ? 'preparing' : 'off';
		karaokeStatus.progress = undefined;
		karaokeStatus.code = undefined;
	}
}

export function hasKaraokeError(): boolean {
	return karaokeStatus.state === 'error' || Object.values(karaokeByTrack).some((e) => e.state === 'error');
}

export type KaraokeModelState = {
	installed: boolean;
	downloading: boolean;
	downloaded: number;
	total: number;
	error: api.KaraokeModelErrorCode | undefined;
};

export const karaokeModels = $state<Record<api.KaraokeModelId, KaraokeModelState>>({
	light: { installed: false, downloading: false, downloaded: 0, total: 0, error: undefined },
	balanced: { installed: false, downloading: false, downloaded: 0, total: 0, error: undefined },
	best: { installed: false, downloading: false, downloaded: 0, total: 0, error: undefined }
});

export const karaokeSelection = $state<{ model: api.KaraokeModelId }>({ model: 'light' });

/** Re-reads whether each tier is downloaded, and its download size. One failing leaves the others
 *  alone; the download itself reports its own errors. */
export async function refreshKaraokeModels(): Promise<void> {
	await Promise.all(
		(Object.keys(karaokeModels) as api.KaraokeModelId[]).map(async (id) => {
			try {
				const s = await api.karaokeModelStatus(id);
				if (!s) return;
				karaokeModels[id].installed = s.installed;
				karaokeModels[id].downloading = s.downloading;
				karaokeModels[id].total = s.sizeBytes;
			} catch {
				// Advisory.
			}
		})
	);
}

export const karaokeConsent = $state({ open: false, model: 'light' as api.KaraokeModelId, enableAfter: false });

/**
 * Why karaoke can't run here, from the backend's last attempt to start it (`reason` is an en.json
 * `karaoke.unavailable.*` key). Unknown until karaoke is first tried or Settings asks: nothing is
 * probed at launch.
 */
export const karaokeAvailability = $state({
	reason: undefined as api.KaraokeUnavailableReason | undefined,
	processor: undefined as 'gpu' | 'cpu' | undefined,
	device: 'auto' as api.KaraokeDevice,
	gpuSupported: false,
	autoSupported: false
});

export function applyKaraokeStatus(s: api.KaraokeEngineStatus) {
	karaokeAvailability.reason = s.availability === 'unavailable' ? s.reason : undefined;
	karaokeAvailability.processor = s.processor;
	karaokeAvailability.device = s.device;
	karaokeAvailability.gpuSupported = s.gpuSupported;
	karaokeAvailability.autoSupported = s.autoSupported;
}

export async function refreshKaraokeAvailability(): Promise<void> {
	try {
		const s = await api.karaokeEngineStatus();
		applyKaraokeStatus(s);
	} catch {
		// Status is advisory; the toggle itself still reports errors.
	}
}

export async function setKaraokeDevice(device: api.KaraokeDevice): Promise<boolean> {
	const prev = karaokeAvailability.device;
	karaokeAvailability.device = device;
	try {
		await api.karaokeDeviceSet(device);
		const s = await api.karaokeEngineStatus();
		applyKaraokeStatus(s);
		return true;
	} catch {
		karaokeAvailability.device = prev;
		toast.error(t('karaoke.settings.device_failed'));
		return false;
	}
}

function karaokeDownloadErrorCode(e: unknown): api.KaraokeModelErrorCode {
	const s = String(e);
	return s === 'network' || s === 'verify' || s === 'disk' ? s : 'failed';
}

export function confirmKaraokeModelDownload(model?: api.KaraokeModelId) {
	const target = model ?? karaokeConsent.model ?? karaokeSelection.model;
	if (karaokeModels[target]?.installed) {
		karaokeConsent.open = false;
		if (karaokeSelection.model !== target) {
			api.karaokeModelSet(target)
				.then(() => {
					karaokeSelection.model = target;
				})
				.catch((e) => toast.error(String(e)));
		}
		return;
	}
	karaokeModels[target].error = undefined;
	api.karaokeModelDownload(target).catch((e) => {
		const s = String(e);
		if (s !== 'cancelled') {
			const code = karaokeDownloadErrorCode(e);
			karaokeModels[target].error = code;
			toast.error(t(`karaoke.download_error.${code}`));
		}
		karaokeModels[target].downloading = false;
	});
}

export function cancelKaraokeModelDownload() {
	karaokeConsent.open = false;
	api.karaokeModelCancel().catch((e) => {
		toast.error(String(e));
	});
}

export async function deleteKaraokeModel(model: api.KaraokeModelId) {
	try {
		await api.karaokeModelDelete(model);
		toast.success(t('karaoke.settings.deleted'));
	} catch (e) {
		const errStr = String(e);
		if (errStr.includes('in_use')) {
			toast.error(t('karaoke.settings.delete_in_use'));
		} else {
			toast.error(t('karaoke.settings.delete_failed'));
		}
	} finally {
		void refreshKaraokeModels();
	}
}

export function dismissKaraokeConsent() {
	karaokeConsent.open = false;
	karaokeConsent.enableAfter = false;
}

/** Switch the quality tier. One that isn't downloaded yet opens setup for it; once it arrives,
 *  karaoke stays as it was (on stays on, now with the new tier). Settings and the player bar's
 *  panel both come through here. */
export async function chooseKaraokeModel(model: api.KaraokeModelId): Promise<void> {
	if (!karaokeModels[model]?.installed) {
		karaokeConsent.model = model;
		karaokeConsent.enableAfter = playback.karaoke;
		karaokeConsent.open = true;
		return;
	}
	const prev = karaokeSelection.model;
	karaokeSelection.model = model;
	try {
		await api.karaokeModelSet(model);
		applyKaraokeStatus(await api.karaokeEngineStatus());
	} catch {
		karaokeSelection.model = prev;
		toast.error(t('karaoke.error.failed'));
	}
}

export function openKaraokeSettings(): void {
	ui.settingsFocus = 'karaoke';
	ui.settingsOpen = true;
}

export function toggleKaraoke() {
	const previous = playback.karaoke;
	const next = !previous;
	if (next && !karaokeModels[karaokeSelection.model]?.installed) {
		karaokeConsent.model = karaokeSelection.model;
		karaokeConsent.enableAfter = true;
		karaokeConsent.open = true;
		return;
	}
	playback.karaoke = next;
	if (!next) {
		for (const k in karaokeByTrack) delete karaokeByTrack[k];
		for (const k in karaokeStreaming) delete karaokeStreaming[k];
		karaokeQueue.slots = [];
		syncKaraokeStatus();
	}
	api.setKaraoke(next)
		.then(() => {
			if (next) karaokeAvailability.reason = undefined;
		})
		.catch((e) => {
			playback.karaoke = previous;
			const key = String(e);
			if (isUnavailableReason(key)) {
				toast.error(t(`karaoke.unavailable.${key}`));
			} else {
				toast.error(t('karaoke.error.failed'));
			}
			// Picks up the reason, so the button can show it instead of just failing again.
			void refreshKaraokeAvailability();
		});
}

export async function retryKaraoke(_manual = true): Promise<void> {
	try {
		await api.karaokeRetryFailed();
	} catch {
		// Never throws
	}
}
