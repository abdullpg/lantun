// The main window's end of the island: what the island asks for that has to run here (the island's
// window is destroyed whenever the app comes forward), and the news it should hear.
import { getCurrentWindow } from '@tauri-apps/api/window';
import { openImport } from '../library/import.svelte';
import { cancelSleepTimer, sleepTimer, startSleepTimer, type SleepOption } from '../player/sleepTimer.svelte';
import { availableMessage, updateState } from './updater.svelte';

export function serveIsland(): () => void {
	const win = getCurrentWindow();
	const tell = () => win.emitTo('mini', 'sleep-state', { option: sleepTimer.option }).catch(() => {});
	// The version a newly opened island has already been told about.
	let told = '';
	const offs = [
		win.listen('island-ready', () => {
			const update = updateState.available;
			if (!update || told === update.version) return;
			told = update.version;
			win.emitTo('mini', 'island-notice', availableMessage(update)).catch(() => {});
		}),
		win.listen<SleepOption | 'off' | 'ask'>('island-sleep', (e) => {
			if (e.payload === 'off') cancelSleepTimer();
			else if (e.payload !== 'ask') startSleepTimer(e.payload);
			tell();
		}),
		win.listen('island-import', () => openImport())
	];
	const stop = $effect.root(() => {
		$effect(() => {
			sleepTimer.option;
			tell();
		});
		$effect(() => {
			const update = updateState.available;
			if (update) win.emitTo('mini', 'island-notice', availableMessage(update)).catch(() => {});
		});
	});
	return () => {
		stop();
		offs.forEach((o) => o.then((off) => off()));
	};
}
