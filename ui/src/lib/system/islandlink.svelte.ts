// The main window's end of the island: what the island asks for that has to run here (the island's
// window is destroyed whenever the app comes forward), and the news it should hear.
import { getCurrentWindow } from '@tauri-apps/api/window';
import { openImport } from '../library/import.svelte';
import { cancelSleepTimer, sleepTimer, startSleepTimer, type SleepOption } from '../player/sleepTimer.svelte';
import { availableMessage, updateState } from './updater.svelte';

export function serveIsland(): () => void {
	const win = getCurrentWindow();
	const tell = () => win.emitTo('mini', 'sleep-state', { option: sleepTimer.option }).catch(() => {});
	const offs = [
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
