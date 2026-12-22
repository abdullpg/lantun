// What an icon does once it has been pressed: each kind moves the way its action goes. Added on
// top of the icon's own transform, so a turned icon stays turned.

// Springs sampled into linear(): WAAPI takes the string itself, not a var().
const SMOOTH =
	'linear(0,0.063,0.194,0.342,0.48,0.599,0.697,0.774,0.833,0.878,0.911,0.936,0.954,0.967,0.977,0.984,0.988,0.992,0.994,0.996,1)';
const SNAPPY =
	'linear(0,0.053,0.172,0.315,0.459,0.588,0.698,0.786,0.855,0.906,0.943,0.968,0.985,0.995,1.002,1.005,1.006,1.006,1.006,1.005,1)';
const BOUNCY =
	'linear(0,0.076,0.245,0.441,0.625,0.778,0.892,0.969,1.015,1.038,1.046,1.044,1.036,1.027,1.019,1.011,1.006,1.002,1,0.998,1)';
const OUT = 'ease-out';
// Every move below, stretched: at their first lengths they were over before they could be seen.
const PACE = 1.7;

interface Move {
	frames: Keyframe[];
	duration: number;
	easing: string;
	// Kept apart from the movement: opacity can't be added onto, and it survives reduced motion.
	fade?: number[];
}

// The spring carries the settle (the last leg, given the longer half of the time). Spread over the
// whole sequence it would rush every step into the first third.
function move(frames: Keyframe[], duration: number, easing: string): Move {
	const last = frames.length - 1;
	return {
		duration: Math.round(duration * PACE),
		easing: 'linear',
		frames: frames.map((frame, i) => ({
			...frame,
			offset: i === last ? 1 : (i / Math.max(1, last - 1)) * (last > 1 ? 0.45 : 0),
			easing: i === last - 1 ? easing : OUT
		}))
	};
}

const scales = (...values: number[]): Keyframe[] => values.map((v) => ({ scale: `${v}` }));
const turns = (...degrees: number[]): Keyframe[] => degrees.map((d) => ({ rotate: `${d}deg` }));
const slideX = (...px: number[]): Keyframe[] => px.map((x) => ({ translate: `${x}px 0px` }));
const slideY = (...px: number[]): Keyframe[] => px.map((y) => ({ translate: `0px ${y}px` }));
const nudge = (x: number): Keyframe[] => [
	{ translate: '0px 0px', scale: '1' },
	{ translate: `${x}px 0px`, scale: '0.9' },
	{ translate: '0px 0px', scale: '1' }
];

const MOVES: Record<string, Move> = {
	next: move(nudge(4), 400, SNAPPY),
	prev: move(nudge(-4), 400, SNAPPY),
	// Shuffle.
	flip: move(slideX(0, 3, -2, 1, 0), 450, OUT),
	// Repeat.
	spin: move(turns(0, 360), 450, SMOOTH),
	like: move(scales(1, 0.75, 1.25, 1), 500, BOUNCY),
	dislike: move(
		[
			{ translate: '0px 0px', rotate: '0deg' },
			{ translate: '0px 3px', rotate: '-10deg' },
			{ translate: '0px 0px', rotate: '0deg' }
		],
		400,
		SNAPPY
	),
	volume: move(scales(1, 0.85, 1.1, 1), 280, OUT),
	search: move(turns(0, -12, 8, 0), 400, OUT),
	gear: move(turns(0, 60), 450, SMOOTH),
	more: move(slideY(0, -3, 0), 320, SNAPPY),
	// Close.
	turn: move(turns(0, 90), 400, SNAPPY),
	// Minimise.
	drop: move(slideY(0, 3, 0), 250, OUT),
	grow: move(scales(1, 1.25, 1), 350, SNAPPY),
	shrink: move(scales(1, 0.75, 1), 350, SNAPPY),
	back: move(slideX(0, -3, 0), 350, SNAPPY),
	fwd: move(slideX(0, 3, 0), 350, SNAPPY),
	download: move(slideY(0, 4, -2, 0), 500, SNAPPY),
	queueadd: move(
		[
			{ rotate: '0deg', scale: '1' },
			{ rotate: '90deg', scale: '1.2' },
			{ rotate: '90deg', scale: '1' }
		],
		450,
		BOUNCY
	),
	share: move(
		[{ translate: '0px 0px' }, { translate: '2px -3px' }, { translate: '0px 0px' }],
		350,
		SNAPPY
	),
	queue: { ...move(slideX(-3, 0), 300, SMOOTH), fade: [0.4, 1] },
	lyrics: move(scales(1, 0.88, 1.08, 1), 450, BOUNCY),
	mic: move(scales(1, 1.15, 1), 400, BOUNCY),
	eq: move(slideX(0, 3, -3, 3, -3, 0), 500, OUT),
	pip: move(scales(0.4, 1), 400, BOUNCY),
	sleep: move(turns(0, -20, 8, 0), 500, SNAPPY)
};

export function installPressFx(): () => void {
	// Only our own animations are cancelled on a replay; a spinner's CSS animation is left alone.
	const running = new WeakMap<Element, Animation[]>();
	const onClick = (e: Event) => {
		if (document.documentElement.dataset.motion === 'off') return;
		const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
		const button = (e.target as Element | null)?.closest?.(
			'button, [role="button"], [role^="menuitem"], [role="option"], summary, a'
		);
		if (!button) return;
		for (const icon of button.querySelectorAll<SVGElement>('svg[class*="ico-"]')) {
			const kind = /\bico-(\w+)/.exec(icon.getAttribute('class') ?? '')?.[1];
			const fx = kind ? MOVES[kind] : undefined;
			if (!fx) continue;
			for (const animation of running.get(icon) ?? []) animation.cancel();
			const started: Animation[] = [];
			if (!reduced)
				started.push(
					icon.animate(fx.frames, {
						duration: fx.duration,
						easing: fx.easing,
						composite: 'add'
					})
				);
			if (fx.fade)
				started.push(icon.animate({ opacity: fx.fade }, { duration: fx.duration, easing: OUT }));
			running.set(icon, started);
		}
	};
	// Capture: a button that stops the click from bubbling still animates.
	document.addEventListener('click', onClick, true);
	return () => document.removeEventListener('click', onClick, true);
}
