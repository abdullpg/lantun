// An on/off switch that lives somewhere slow (the window, over IPC). Calls run one at a time, and a
// burst of them collapses to where it ended: on, off, on sends one "on".
export function latest(apply: (on: boolean) => Promise<unknown>) {
	let want = false;
	let have = false;
	let chain = Promise.resolve();
	return (on: boolean): Promise<void> => {
		want = on;
		return (chain = chain.then(async () => {
			if (want === have) return;
			// Recorded even if the call fails: a failed "on" may have got half way, so the "off" that
			// follows must still go out (off when already off does nothing).
			const next = (have = want);
			try {
				await apply(next);
			} catch (e) {
				console.error('switch failed', e);
			}
		}));
	};
}
