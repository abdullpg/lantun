// Self-check: every scene paints without throwing and keeps its ring list bounded.
//     node --experimental-strip-types ui/src/lib/rain/scenes.check.ts
import { SCENE_IDS, drawScene, fit, newSceneState } from './scenes.ts';

const gradient = { addColorStop() {} };
let paints = 0;
const ctx = new Proxy({} as Record<string, unknown>, {
	get: (o, k: string) =>
		k in o
			? o[k]
			: k.startsWith('create')
				? () => gradient
				: () => void (k === 'fill' || k === 'fillRect' || k === 'stroke' ? paints++ : 0),
	set: (o, k: string, v) => ((o[k] = v), true)
}) as unknown as CanvasRenderingContext2D;

for (const scene of SCENE_IDS) {
	const state = newSceneState();
	paints = 0;
	for (let i = 0; i < 300; i++)
		drawScene(scene, { ctx, w: 320, h: 180, t: i / 10, palette: [[1, 2, 3]], bass: i % 4 ? 0 : 0.9, level: 0.5, size: 1, intensity: 1, state });
	if (!paints) throw new Error(`${scene}: painted nothing`);
	if (state.rows.length > 110 || state.cuts.length > 240 * 28) throw new Error(`${scene}: history not bounded`);
}
// A song 20 dB quieter moves the same, and its highs (naturally far weaker) are not flat.
const song = (gain: number) => fit(Array.from({ length: 31 }, (_, i) => gain - i * 1.5), newSceneState());
const [loud, soft] = [song(-6), song(-18)];
if (Math.max(...loud) < 0.9 || Math.max(...soft) < 0.6) throw new Error('fit: a song does not fill the range');
if (loud[30] < 0.5) throw new Error('fit: the highs are lost');
if (fit(Array(31).fill(-90), newSceneState()).some((v) => v > 0)) throw new Error('fit: silence moves');
console.log('ok');
