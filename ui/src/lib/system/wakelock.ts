// The screen stays on while something is being watched, as it does for a video in a browser.
// Where the webview has no wake lock, the system's own sleep timer applies.
export function keepAwake(): () => void {
	let lock: WakeLockSentinel | null = null;
	let done = false;
	// The lock is dropped whenever the page is hidden, so it is asked for again on the way back.
	const ask = () => {
		if (done || document.visibilityState !== 'visible') return;
		navigator.wakeLock?.request('screen').then(
			(l) => (done ? void l.release() : (lock = l)),
			() => {}
		);
	};
	document.addEventListener('visibilitychange', ask);
	ask();
	return () => {
		done = true;
		document.removeEventListener('visibilitychange', ask);
		void lock?.release();
	};
}
