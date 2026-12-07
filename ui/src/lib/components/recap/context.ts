import { getContext, setContext } from 'svelte';
import type { RecapCtx } from './types';

const KEY = Symbol('recap');
export const setRecap = (r: RecapCtx) => setContext(KEY, r);
/** The Recap's shared state, from inside a slide (or anything it renders). */
export const getRecap = () => getContext<RecapCtx>(KEY);
