// Auto-update via Tauri's updater plugin. Checks a signed latest.json on GitHub Releases; the
// startup check is silent unless an update exists, the Settings check always reports a result.
// Only Windows checks: `latest.json` carries only its installer, so elsewhere a check would just
// fail. Settings' button opens the releases page there.
import { check, Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { toast } from '../player/player.svelte';
import { t } from '../i18n.svelte';
import { friendlyNetError } from './neterr';
import { canSelfUpdate, getSettings, openExternal } from '../api';

const RELEASES_URL = 'https://github.com/abdullpg/lantun/releases';

/**
 * The feed is this fork's `latest.json` and the pubkey in `tauri.conf.json` is this fork's own
 * (`scripts/release-windows.sh` writes and signs both). Turned off, every check stops at `look()`
 * and Settings' button opens the releases page instead.
 */
export const UPDATES_ENABLED: boolean = typeof navigator !== 'undefined' && navigator.userAgent.includes('Windows');

/** How often the quiet check repeats while the app stays open. */
export const QUIET_INTERVAL_MS = 6 * 60 * 60 * 1000;

export const updateState = $state({
	// Set when a release published after this build was made is out. `notes` are its first lines.
	available: null as { version: string; notes: string } | null,
	/** Percent downloaded while installing, `null` while the size is unknown. */
	progress: null as number | null,
	canInstall: true, // false on packaged Linux builds; always resolved before `available` is set
	checking: false, // Settings "Check for updates" is in flight
	installing: false // downloading/installing the update
});

// The resolved handle to download; kept out of reactive state (it's not serializable/renderable).
let pending: Update | null = null;
let inflightLook: Promise<boolean> | null = null;

function releaseUpdate(u: Update | null) {
	if (!u) return;
	(u as Update & { close?: () => Promise<void> }).close?.().catch(() => {});
}

async function look(): Promise<boolean> {
	if (!UPDATES_ENABLED) return false;
	if (inflightLook) return inflightLook;
	const run = (async () => {
		// The version is day-month-time, so it does not only go up (1 January sorts below 27 December):
		// any different version counts (allowDowngrades in tauri.conf.json), then the publish date decides. That also keeps a local build
		// that is ahead of the last release from being offered the older one.
		const u: Update | null = await check();
		const published = Date.parse(String(u?.rawJson.pub_date ?? ''));
		if (u && Number.isFinite(published) && published > __BUILD_TIME__) {
			const old = pending;
			pending = u;
			if (old && old !== u) releaseUpdate(old);
			// Before `available`, so the banner never renders with the wrong button for a frame. On the
			// (unlikely) IPC failure, fall back to the download link: it works everywhere, while
			// "Update now" on a packaged build does not.
			updateState.canInstall = await canSelfUpdate().catch(() => false);
			updateState.available = { version: u.version, notes: (u.body ?? '').trim() };
			return true;
		}
		releaseUpdate(u);
		return false;
	})().finally(() => {
		if (inflightLook === run) inflightLook = null;
	});
	inflightLook = run;
	return run;
}

export function availableMessage(a: { version: string }): string {
	return t('settings.about.update_available', { version: a.version });
}

/** The install button's words: the percent once the download says how big it is. */
export function installLabel(): string {
	if (!updateState.installing) return t('settings.about.install_update');
	const p = updateState.progress;
	return p === null ? t('common.loading') : `${p}%`;
}

/** On app open, and every `QUIET_INTERVAL_MS` after: show the update banner if one exists, stay
 *  silent otherwise. Repeating matters because ✕ hides to tray by default, so the webview mounts
 *  once and can stay up for days: a mount-only check never sees a release published while the app
 *  is running. With `update_banner` off the check is skipped entirely (no banner, no request),
 *  leaving Settings > About > Check for updates as the only way to find one. */
export async function checkForUpdatesQuiet() {
	try {
		if (updateState.available || updateState.installing) return; // one is already on screen; don't re-fetch behind it
		if ((await getSettings()).update_banner === 'false') return;
		await look();
	} catch (e) {
		console.error('update check failed', e); // no endpoint / offline — don't nag on launch
	}
}

/** After the update channel changes: drop what the old channel offered and ask the new one. */
export async function recheckForUpdates() {
	if (updateState.installing) return;
	releaseUpdate(pending);
	pending = null;
	updateState.available = null;
	await checkForUpdatesQuiet();
}

/** From Settings: return the outcome so the modal can show it inline (a toast renders behind the
 *  dialog), or null when there is nothing to say. `error` picks the Alert variant. */
export async function checkForUpdatesInteractive(): Promise<{
	message: string;
	error: boolean;
} | null> {
	if (!UPDATES_ENABLED) {
		try {
			await openExternal(RELEASES_URL);
			return null;
		} catch (e) {
			return { message: t('toasts.browser_failed', { error: String(e) }), error: true };
		}
	}
	updateState.checking = true;
	try {
		if (await look()) return { message: availableMessage(updateState.available!), error: false };
		return { message: t('settings.about.up_to_date'), error: false };
	} catch (e) {
		// Rendered inline in the dialog rather than as a toast, so it misses the toast's own
		// network wording and has to ask for it here.
		const detail = friendlyNetError(String(e), t('errors.unreachable'));
		return { message: t('settings.about.update_check_failed', { error: detail }), error: true };
	} finally {
		updateState.checking = false;
	}
}

/** Send a packaged build to the releases page. Their package manager does the actual updating; all
 *  the app can do is say a new version exists and get out of the way. */
export function openDownloadPage() {
	openExternal(RELEASES_URL).catch((e) => toast.error(t('toasts.browser_failed', { error: String(e) })));
}

/** Download + install the pending update, then relaunch into the new version. */
export async function installUpdate() {
	if (!pending || updateState.installing) return;
	updateState.installing = true;
	try {
		// Re-read the manifest first. A banner can sit on screen for hours, and an installer replaced
		// in place since then no longer matches the signature it was offered with, so the plugin
		// refuses it (#436, 1.2.0's Windows swap). `look` swaps `pending` for the current one.
		if (!(await look()) || !pending) {
			releaseUpdate(pending);
			pending = null;
			updateState.available = null;
			updateState.installing = false;
			return;
		}
		// The manifest went unusable and `look` fell back to the releases API: the banner now offers
		// the download page instead, and there is nothing signed to install.
		if (!updateState.canInstall) {
			updateState.installing = false;
			return;
		}
		let total = 0;
		let got = 0;
		updateState.progress = null;
		await pending.downloadAndInstall((e) => {
			if (e.event === 'Started') total = e.data.contentLength ?? 0;
			else if (e.event === 'Progress') got += e.data.chunkLength;
			if (total) updateState.progress = Math.min(100, Math.round((got / total) * 100));
		});
		// Windows closes the app for the installer and reopens it itself; this is for the rest.
		await relaunch();
	} catch (e) {
		toast.error(t('toasts.update_failed', { error: String(e) }));
		updateState.installing = false;
	}
}