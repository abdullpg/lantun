// Self-check for `rack.ts`: `node --experimental-strip-types ui/src/lib/rack.check.ts`
import type { EqPreset, Rack } from './api';
import { PARAMS, applyPreset, calcFreqs, flatEq, fromPos, logBands, matchesPreset, move, newModule, normalize, setBandCount, setEqMode, sortBands, toPos } from './rack.ts';

function ok(cond: boolean, what: string) {
	if (!cond) throw new Error(`broken: ${what}`);
}

for (const list of Object.values(PARAMS))
	for (const p of list) {
		ok(fromPos(p, 0) === p.min && fromPos(p, 1000) === p.max, `${p.key} slider ends`);
		ok(Math.abs(fromPos(p, toPos(p, p.def)) - p.def) <= Math.max(p.step, p.def * 0.01), `${p.key} slider round trip`);
	}

const b32 = logBands(32);
ok(b32.length === 32 && b32.every((b, i) => b.f >= 20 && b.f <= 20000 && (!i || b.f > b32[i - 1].f)), 'log centres rise');
ok(Math.round(b32[0].f) === 22 && b32[0].q > 4 && b32[0].q < 5, `32 bands start at ${b32[0].f}, Q ${b32[0].q}`);

const eq = flatEq();
const more = setBandCount(eq, 99);
ok(more.bands.length === 32 && more.mode === 'graphic31' && setBandCount(eq, 1).bands.length === 5, 'count clamps');
const para = setEqMode(eq, false);
ok(para.mode === 'parametric' && setBandCount(para, 12).bands.length === 12 && setBandCount(para, 12).bands[0].f === eq.bands[0].f, 'parametric keeps its bands');
ok(setEqMode({ ...para, bands: para.bands.slice(0, 2) }, true).bands.length === 10, 'graphic needs bands');
ok(calcFreqs([{ ...b32[0], f: 9000, g: 3 }, b32[1]])[0].g === 3, 'calc keeps gains');
ok(sortBands([b32[5], b32[1]])[0] === b32[1], 'sort');
ok(move([1, 2, 3], 0, 2).join() === '2,3,1' && move([1, 2], 0, 5).join() === '1,2', 'move');

const bass = newModule('bass');
const rack: Rack = normalize({ v: 2, modules: [bass, newModule('equalizer')] });
const curve = newModule('equalizer') as Extract<typeof bass, { kind: 'equalizer' }>;
curve.params.bands[0].g = 6;
const preset = { name: 'x', builtin: true, modules: [curve] } as unknown as EqPreset;
const loaded = applyPreset(rack, preset);
ok(loaded.modules.map((m) => m.kind).join() === 'bass,equalizer' && matchesPreset(loaded, preset) && !matchesPreset(rack, preset), 'built-in keeps the rest');
ok(applyPreset({ v: 2, modules: [bass] }, preset).modules[0].kind === 'equalizer', 'built-in adds an equalizer in front');
const mine = { name: 'y', builtin: false, modules: [bass] } as unknown as EqPreset;
ok(applyPreset(rack, mine).modules.length === 1 && matchesPreset(applyPreset(rack, mine), mine), 'user preset is the whole rack');
console.log('ok');
