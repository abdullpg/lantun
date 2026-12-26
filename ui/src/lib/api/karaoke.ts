// Karaoke and its models.

import { invoke } from '@tauri-apps/api/core';

/** Microsoft's permalink for the latest x64 VC++ runtime (karaoke's ONNX Runtime needs >= 14.44). */
export const VC_REDIST_URL = 'https://aka.ms/vc14/vc_redist.x64.exe';
export const REPO_URL = 'https://github.com/abdullpg/lantun';
export type KaraokeDevice = 'auto' | 'cpu' | 'gpu';
export type KaraokeModelId = 'light' | 'balanced' | 'best';

export interface ModelStatus {
	installed: boolean;
	downloading: boolean;
	sizeBytes: number;
	path?: string;
	model?: KaraokeModelId;
}
export type KaraokeUnavailableReason =
	| 'not_installed'
	| 'corrupt'
	| 'vc_runtime'
	| 'load_failed'
	| 'proxy'
	| 'stopped';
export type KaraokeErrorCode = 'incomplete_download' | 'failed';
export interface KaraokeEngineStatus {
	enabled: boolean;
	modelInstalled: boolean;
	cacheBytes: number;
	/** From the last attempt to turn karaoke on; nothing is probed just to answer. */
	availability: 'ready' | 'needs-model' | 'unavailable';
	reason?: KaraokeUnavailableReason;
	processor?: 'gpu' | 'cpu';
	device: KaraokeDevice;
	gpuSupported: boolean;
	/** Windows only: elsewhere Auto could only ever mean the processor. */
	autoSupported: boolean;
	model?: KaraokeModelId;
}
export interface KaraokeStatusEvent {
	videoId: string;
	state: 'off' | 'needs-model' | 'preparing' | 'ready' | 'error' | 'too-long';
	progress?: number;
	code?: KaraokeErrorCode;
	message?: string;
	model?: KaraokeModelId;
}
export interface KaraokeQueueSlot {
	videoId: string;
	state: 'ready' | 'preparing' | 'queued' | 'error';
	progress?: number;
}
export interface KaraokeQueueEvent {
	slots: KaraokeQueueSlot[];
}
export type KaraokeModelErrorCode = 'network' | 'verify' | 'disk' | 'failed';

export type KaraokeModelEvent =
	| { model: KaraokeModelId; state: 'downloading'; downloaded: number; total: number }
	| { model: KaraokeModelId; state: 'ready' }
	| { model: KaraokeModelId; state: 'cancelled' }
	| { model: KaraokeModelId; state: 'error'; code: KaraokeModelErrorCode }
	| { model: KaraokeModelId; state: 'deleted' };

export const karaokeModelStatus = (model?: KaraokeModelId) => invoke<ModelStatus>('karaoke_model_status', model ? { model } : {});
export const karaokeModelDownload = (model: KaraokeModelId) => invoke<void>('karaoke_model_download', { model });
export const karaokeModelCancel = () => invoke<void>('karaoke_model_cancel');
export const karaokeModelDelete = (model: KaraokeModelId) => invoke<void>('karaoke_model_delete', { model });
export const karaokeModelGet = () => invoke<KaraokeModelId>('karaoke_model_get');
export const karaokeModelSet = (model: KaraokeModelId) => invoke<KaraokeModelId>('karaoke_model_set', { model });
export const karaokeDeviceGet = () => invoke<KaraokeDevice>('karaoke_device_get');
export const karaokeDeviceSet = (device: KaraokeDevice) => invoke<KaraokeDevice>('karaoke_device_set', { device });
export const karaokeEngineStatus = () => invoke<KaraokeEngineStatus>('karaoke_engine_status');
export const karaokeClearCache = () => invoke<void>('karaoke_clear_cache');
export const karaokeCacheLimitMb = () => invoke<number>('karaoke_cache_limit_mb');
export const karaokeSetCacheLimitMb = (mb: number) => invoke<number>('karaoke_set_cache_limit_mb', { mb });
export const karaokeRetryFailed = (): Promise<void> => invoke<void>('karaoke_retry_failed');
