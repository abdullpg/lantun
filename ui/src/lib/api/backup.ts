// Backup and restore.

import { invoke } from '@tauri-apps/api/core';

/** How much one section of a backup file holds. */
export interface BackupCounts {
	settings: number;
	web: number;
	playlists: number;
	playlist_tracks: number;
	plays: number;
	songs: number;
	connections: number;
	credentials: number;
	accounts: number;
}

/** What a backup file holds, or what one would hold right now. */
export interface BackupManifest {
	app_version: string;
	exported_at: number;
	version: number;
	/** The sections present, in the dialog's order: `settings`, `playlists`, `history`,
	 *  `connections`, `credentials`. */
	present: string[];
	counts: BackupCounts;
}

/** The webview preferences to write back after a restore, `null` unless Settings was in it. */
export interface BackupRestored {
	web: Record<string, string> | null;
	counts: BackupCounts;
}

/** Write the ticked sections to a file the person picks. `false` when they cancelled the dialog.
 *  `filter` names the file type in that dialog, so it is the caller's to word in its own language. */
export const backupExport = (kinds: string[], web: string, name: string, filter: string) =>
	invoke<boolean>('backup_export', { kinds, web, name, filter });
/** What the export picker offers: every section with the count it would carry right now. */
export const backupLive = (web: string) => invoke<BackupManifest>('backup_live', { web });
/** What a chosen file holds, without writing anything. */
export const backupManifest = (path: string) => invoke<BackupManifest>('backup_manifest', { path });
/** Put the ticked sections back. */
export const backupRestore = (path: string, kinds: string[]) =>
	invoke<BackupRestored>('backup_restore', { path, kinds });

export interface AutomaticBackupSchedule {
	enabled: boolean;
	folder: string;
	intervalHours: number;
}

export interface AutomaticBackupStatus {
	schedule: AutomaticBackupSchedule;
	lastSuccess: number | null;
	error: string | null;
	pausedForRestore: boolean;
	retainedBackups: number;
}

export const autoBackupStatus = () => invoke<AutomaticBackupStatus>('auto_backup_status');
export const setAutoBackup = (schedule: AutomaticBackupSchedule) =>
	invoke<void>('set_auto_backup', { schedule });
export const syncAutoBackupWebPrefs = (web: Record<string, string>, restored: boolean) =>
	invoke<void>('sync_auto_backup_web_prefs', { web, restored });
