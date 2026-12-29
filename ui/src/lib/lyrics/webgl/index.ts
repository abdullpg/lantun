// The 3D looks, drawn with WebGL, kept apart from the flat ones in `../kinetic`. They join them
// there: `../kinetic/styles/index.ts` takes these, their names sit in `STYLES` (`../kinetic/core.ts`)
// and `KineticStage.svelte` loads their style sheets.
import { lorong } from './lorong.ts';

export const SCENES_WEBGL = { lorong };
