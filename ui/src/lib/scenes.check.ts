// Self-check: every scene paints without throwing and keeps its ring list bounded.
//     node --experimental-strip-types ui/src/lib/scenes.check.ts
import { SCENE_IDS, drawScene, newSceneState } from './scenes.ts';

const gradient = { addColorStop() {} };
let paints = 0;
const ctx = new Proxy({} as Record<string, unknown>, {
	get: (o, k: string) =>
		k in o
			? o[k]
			: k.startsWith('create')
				? () => gradient
				: () => void (k === 'fill' || k === 'fillRect' ? paints++ : 0),
	set: (o, k: string, v) => ((o[k] = v), true)
}) as unknown as CanvasRenderingContext2D;

for (const scene of SCENE_IDS) {
	const state = newSceneState();
	paints = 0;
	for (let i = 0; i < 300; i++)
		drawScene(scene, { ctx, w: 320, h: 180, t: i / 10, palette: [[1, 2, 3]], bass: i % 4 ? 0 : 0.9, level: 0.5, size: 1, intensity: 1, state });
	if (!paints) throw new Error(`${scene}: painted nothing`);
	if (state.rings.length > 8) throw new Error(`${scene}: rings not bounded`);
}
console.log('ok');
