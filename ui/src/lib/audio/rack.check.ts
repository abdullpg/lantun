// Self-check for `rack.ts`: `node --experimental-strip-types ui/src/lib/audio/rack.check.ts`
import type { EqPreset, Rack } from '../api';
import { compBands, joinBand, splitBand, KINDS, PARAMS, applyPreset, equalizerOf, nextId, numberOf, calcFreqs, flatEq, fromPos, logBands, matchesPreset, move, newModule, normalize, setBandCount, setEqMode, sortBands, toPos, presetId, with31 } from './rack.ts';
import { curve as response, legacyToState } from './eq-curve.ts';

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
ok(KINDS.every((k) => k === 'equalizer' || k === 'multiband' || PARAMS[k].length > 0) && new Set(KINDS).size === KINDS.length, 'every kind has controls');
const three = compBands();
const four = splitBand(three, 0);
ok(four.length === 4 && four[0].upto < 150 && four[1].upto === 150, 'a split cuts the band in two');
ok(joinBand(four, 3).at(-1)!.upto === 20000 && joinBand(joinBand(three, 0), 0).length === 2, 'the last band reaches the top, and two stay');
const first = newModule('equalizer');
const second = newModule('equalizer', nextId([first], 'equalizer'));
ok(second.id === 'equalizer-2' && numberOf(second) === 2 && numberOf(first) === 1 && nextId([first, second], 'equalizer') === 'equalizer-3', 'ids');
const two: Rack = normalize({ v: 2, modules: [first, second] });
const onSecond = applyPreset(two, preset, 'equalizer-2');
ok(onSecond.modules.map((m) => m.id).join() === 'equalizer,equalizer-2', 'preset keeps both');
ok(equalizerOf(onSecond.modules)!.params.bands[0].g === 0 && equalizerOf(onSecond.modules, 'equalizer-2')!.params.bands[0].g === 6, 'preset lands on the picked one');
ok(matchesPreset(onSecond, preset, 'equalizer-2') && !matchesPreset(onSecond, preset, 'equalizer'), 'match follows the picked one');
console.log('ok');

// The 31-band built-ins sound like the 10-band curve they come from.
for (const gains of [
	[0, 0, 0, 0, 0, 0, 2, 4, 5, 6],
	[6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
	[4, 4, 1, 0, -2, 1, 0, 1, 3, 4],
	[-4, -3, -1, 0, 1, 2, 2, 1, -1, -3]
]) {
	const source = { ...legacyToState(gains), on: true, balance: 0 };
	const builtin = { ...source, name: 'x', builtin: true, modules: [{ id: 'equalizer', on: true, kind: 'equalizer', params: source }] } as unknown as EqPreset;
	const [ten, wide] = with31([builtin]);
	ok(wide.name === 'x_31' && wide.mode === 'graphic31' && wide.bands.length === 31, '31-band version');
	ok(presetId(wide) !== presetId({ ...wide, builtin: false }), 'ids differ');
	const a = response(ten).db;
	const b = response({ ...wide, on: true }).db;
	const worst = Math.max(...a.map((v, i) => Math.abs(v - b[i])));
	console.log(`31-band max drift ${worst.toFixed(2)} dB`);
	ok(worst < 1, '31-band version drifts');
}
