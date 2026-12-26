// node --experimental-strip-types src/lib/fadeskip.check.ts
import { fadeSkip, FADE_SKIP_MS, type FadeSkipIo } from './fadeskip.ts';

function ok(condition: boolean, message: string) {
	if (!condition) throw new Error(message);
}

let clock = 0;
let tick: (() => void) | undefined;
Date.now = () => clock;
globalThis.setInterval = ((fn: () => void) => ((tick = fn), 1)) as unknown as typeof setInterval;
globalThis.clearInterval = (() => (tick = undefined)) as typeof clearInterval;
const run = (ms: number) => {
	for (const end = clock + ms; clock < end && tick; ) {
		clock += 50;
		tick?.();
	}
};

function harness() {
	const state = {
		volume: 60,
		track: { videoId: 'a', streamClient: 'web' },
		skips: 0,
		done: 0,
		settle: () => {}
	};
	const io: FadeSkipIo = {
		volume: () => state.volume,
		setVolume: (v) => (state.volume = v),
		track: () => state.track,
		next: () => {
			state.skips++;
			return new Promise<void>((resolve) => (state.settle = resolve));
		},
		done: () => state.done++
	};
	const fade = fadeSkip(io);
	return { state, fade };
}
const flush = () => new Promise((r) => setTimeout(r, 0));

// The skip goes first; the volume comes back only when the new track has started.
let h = harness();
run(FADE_SKIP_MS);
ok(h.state.skips === 1 && h.state.volume === 0, 'Next is asked for at silence');
h.state.track = { videoId: 'b', streamClient: 'loading' };
run(3000);
ok(h.state.volume === 0, 'Still silent while the new link resolves');
h.state.track = { videoId: 'b', streamClient: 'web' };
run(50);
ok(h.state.volume === 60 && h.state.done === 1, 'Volume back as the new track starts');

// Same id again (a one-song repeat): the loading state tells the reload apart.
h = harness();
run(FADE_SKIP_MS);
h.state.track = { videoId: 'a', streamClient: 'loading' };
run(100);
h.state.track = { videoId: 'a', streamClient: 'web' };
run(50);
ok(h.state.volume === 60, 'Reload of the same song restores');

// The track changes during the ramp: no second skip.
h = harness();
run(600);
h.state.track = { videoId: 'b', streamClient: 'gapless' };
run(FADE_SKIP_MS);
ok(h.state.skips === 0 && h.state.volume === 60 && h.state.done === 1, 'No double skip');

h = harness();
run(600);
h.state.track = { videoId: 'b', streamClient: 'loading' };
run(FADE_SKIP_MS);
ok(h.state.skips === 0 && h.state.volume < 60, 'A click on Next mid-ramp waits for its load');
h.state.track = { videoId: 'b', streamClient: 'failed' };
run(50);
ok(h.state.volume === 60, 'A failed load restores too');

// A volume set from elsewhere wins: no skip, no restore.
h = harness();
run(600);
h.state.volume = 80;
run(FADE_SKIP_MS);
ok(h.state.skips === 0 && h.state.volume === 80 && h.state.done === 1, 'External change cancels');

// A late echo of our own level is not a change.
h = harness();
run(300);
const old = h.state.volume;
run(100);
h.state.volume = old;
run(FADE_SKIP_MS);
ok(h.state.skips === 1, 'Echo ignored');

// Stopped by the listener's own slider.
h = harness();
run(600);
h.fade.stop(false);
h.state.volume = 33;
run(FADE_SKIP_MS);
ok(h.state.skips === 0 && h.state.volume === 33, 'Slider cancels');

// End of the queue: the command settles and nothing new ever plays.
h = harness();
run(FADE_SKIP_MS);
h.state.settle();
await flush();
ok(h.state.volume === 60 && h.state.done === 1, 'Nothing to skip to restores');

// The command settles while a newer load is still going: stay silent until it lands.
h = harness();
run(FADE_SKIP_MS);
h.state.track = { videoId: 'b', streamClient: 'loading' };
run(50);
h.state.settle();
await flush();
ok(h.state.volume === 0, 'A pending load holds the volume');
run(31_000);
ok(h.state.volume === 60 && h.state.done === 1, 'But never for good');
console.log('ok — hold-to-skip fade');
