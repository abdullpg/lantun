// What is outside the window when it isn't the cover: a street of houses in the rain, painted here
// so there is no picture to ship or license. Same streets every time (seeded); the sky and how many
// lamps are lit follow the hour.

/** Where a gutter empties: across the picture, and from how high to how low, all 0..1. */
export type Spout = [x: number, top: number, bottom: number];

export const STREET_W = 1600;
export const STREET_H = 900;
/** Where the road starts, as a share of the height: below it the shader draws rings on the puddles. */
export const ROAD = 0.74;

type Ctx = CanvasRenderingContext2D;
type Random = () => number;
type RGB = [number, number, number];

const seeded = (seed: number): Random => () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const mix = (a: RGB, b: RGB, k: number): RGB => [0, 1, 2].map((i) => a[i] + (b[i] - a[i]) * k) as RGB;
const css = (c: RGB, alpha = 1) => `rgba(${c.map(Math.round).join(',')},${alpha})`;

/** The top of a roof, where someone can sit out a flood: picture pixels. */
export type Roof = [x: number, y: number];

/** How much daylight an hour has under a rain sky, 0 night to 1 noon. */
export const daylight = (hour: number) => Math.min(1, Math.max(0, Math.sin((Math.PI * (hour - 5.5)) / 13) * 1.35));

interface Light {
	x: number;
	y: number;
	colour: RGB;
	/** How far its reflection runs down the wet road. */
	reach: number;
	wide: number;
}

function glow(c: Ctx, x: number, y: number, r: number, colour: RGB, strength: number) {
	const g = c.createRadialGradient(x, y, 0, x, y, r);
	g.addColorStop(0, css(colour, strength));
	g.addColorStop(0.25, css(colour, strength * 0.45));
	g.addColorStop(1, css(colour, 0));
	c.save();
	c.globalCompositeOperation = 'lighter';
	c.fillStyle = g;
	c.fillRect(x - r, y - r, r * 2, r * 2);
	c.restore();
}

function window_(c: Ctx, x: number, y: number, w: number, h: number, lit: boolean, warm: RGB, rnd: Random) {
	c.fillStyle = '#141414';
	c.fillRect(x - 3, y - 3, w + 6, h + 6);
	const g = c.createLinearGradient(x, y, x, y + h);
	g.addColorStop(0, lit ? css(mix(warm, [255, 240, 200], 0.4)) : 'rgb(48,62,78)');
	g.addColorStop(1, lit ? css(mix(warm, [150, 80, 30], 0.35)) : 'rgb(22,30,40)');
	c.fillStyle = g;
	c.fillRect(x, y, w, h);
	// A curtain drawn part way, on one side or the other.
	if (lit) {
		c.fillStyle = 'rgba(110,50,30,0.45)';
		const drawn = w * (0.2 + rnd() * 0.25);
		c.fillRect(rnd() < 0.5 ? x : x + w - drawn, y, drawn, h);
	}
	c.fillStyle = '#1a1a1a';
	c.fillRect(x + w / 2 - 1.5, y, 3, h);
	c.fillRect(x, y + h * 0.36, w, 2.5);
}

/** One house: wall, tiled gable, windows, door with its porch lamp. */
function house(c: Ctx, x: number, base: number, w: number, day: number, late: boolean, power: boolean, rnd: Random, lights: Light[], spouts: Spout[], perches: Roof[]) {
	const walls: RGB[] = [[196, 184, 160], [150, 172, 168], [188, 150, 126], [160, 160, 176], [206, 196, 182], [142, 152, 120]];
	const roofs: RGB[] = [[132, 58, 40], [86, 44, 34], [70, 76, 88], [150, 80, 46]];
	const shade = 0.22 + day * 0.6;
	const dim = (rgb: RGB) => mix([14, 18, 28], rgb, shade);
	const wall = dim(walls[Math.floor(rnd() * walls.length)]);
	const roof = dim(roofs[Math.floor(rnd() * roofs.length)]);
	const h = w * (0.4 + rnd() * 0.12);
	const rise = w * (0.22 + rnd() * 0.08);
	const top = base - h;

	const face = c.createLinearGradient(0, top, 0, base);
	face.addColorStop(0, css(mix(wall, [0, 0, 0], 0.3)));
	face.addColorStop(0.25, css(wall));
	face.addColorStop(1, css(mix(wall, [0, 0, 0], 0.22)));
	c.fillStyle = face;
	c.fillRect(x, top, w, h);

	const peak = x + w * (0.35 + rnd() * 0.3);
	perches.push([peak, top - rise]);
	c.fillStyle = css(roof);
	c.beginPath();
	c.moveTo(x - 14, top + 6);
	c.lineTo(peak, top - rise);
	c.lineTo(x + w + 14, top + 6);
	c.closePath();
	c.fill();
	// Rows of tiles, and the wet shine along the ridge.
	c.save();
	c.clip();
	c.strokeStyle = 'rgba(0,0,0,0.3)';
	c.lineWidth = 2;
	for (let y = top - rise; y < top + 8; y += 9) {
		c.beginPath();
		for (let i = x - 14; i <= x + w + 14; i += 11) c.arc(i + ((y / 9) % 2) * 5.5, y, 5.5, 0, Math.PI);
		c.stroke();
	}
	c.restore();
	c.strokeStyle = `rgba(200,220,245,${0.16 + day * 0.2})`;
	c.lineWidth = 2.5;
	c.beginPath();
	c.moveTo(x - 14, top + 6);
	c.lineTo(peak, top - rise);
	c.lineTo(x + w + 14, top + 6);
	c.stroke();
	// The eave's shadow and its gutter.
	c.fillStyle = 'rgba(0,0,0,0.45)';
	c.fillRect(x - 14, top + 6, w + 28, 7);

	const warm: RGB = rnd() < 0.75 ? [255, 184, 92] : [200, 222, 255];
	// Past ten most of the street has gone to bed.
	const chance = (0.85 - day * 0.55) * (late ? 0.3 : 1);
	const door = x + w * (rnd() < 0.5 ? 0.12 : 0.66);
	const doorW = w * 0.14;
	c.fillStyle = css(dim([96, 62, 40]));
	c.fillRect(door, base - h * 0.62, doorW, h * 0.62);
	const windows = door < x + w / 2 ? [0.4, 0.68] : [0.08, 0.36];
	for (const at of windows) {
		const wanted = rnd() < chance;
		const lit = wanted && power;
		const [wx, wy, ww, wh] = [x + w * at, top + h * 0.28, w * 0.22, h * 0.34];
		window_(c, wx, wy, ww, wh, lit, warm, rnd);
		if (lit) {
			glow(c, wx + ww / 2, wy + wh / 2, ww * 1.5, warm, 0.4 * (1 - day * 0.6));
			lights.push({ x: wx + ww / 2, y: base, colour: warm, reach: 120 + rnd() * 80, wide: ww * 0.8 });
		} else if (wanted) {
			// The power is out: a candle on the sill.
			c.fillStyle = 'rgb(255,190,90)';
			c.fillRect(wx + ww * 0.3, wy + wh - 9, 3, 8);
			glow(c, wx + ww * 0.3 + 1, wy + wh - 11, 20, [255, 160, 60], 0.55 * (1 - day));
		}
	}
	// The lamp over the porch.
	const [lx, ly] = [door + doorW / 2, base - h * 0.7];
	c.fillStyle = power ? 'rgb(255,236,190)' : 'rgb(70,74,82)';
	c.beginPath();
	c.arc(lx, ly, 4, 0, Math.PI * 2);
	c.fill();
	if (power) glow(c, lx, ly, 70, [255, 200, 120], 0.55 * (1 - day * 0.7));
	// The end of the gutter, on every other house or so: the shader pours from it.
	if (rnd() < 0.6 && spouts.length < 6) {
		const out = rnd() < 0.5 ? x - 12 : x + w + 12;
		c.fillStyle = '#1c2026';
		c.fillRect(out - 5, top + 5, 10, 9);
		spouts.push([out / STREET_W, (top + 14) / STREET_H, (base + 4) / STREET_H]);
	}
}

/** A crown of leaves built from many small ones, darker underneath. */
function tree(c: Ctx, x: number, base: number, size: number, day: number, rnd: Random) {
	c.fillStyle = css(mix([8, 10, 12], [74, 52, 36], day));
	c.fillRect(x - size * 0.05, base - size * 0.8, size * 0.1, size * 0.8);
	for (let i = 0; i < 520; i++) {
		const a = rnd() * Math.PI * 2;
		const r = Math.sqrt(rnd()) * size * 0.55;
		const lx = x + Math.cos(a) * r * 1.15;
		const ly = base - size + Math.sin(a) * r * 0.8;
		const lift = (base - size + size * 0.45 - ly) / size;
		c.fillStyle = css(mix([6, 16, 14], mix([24, 52, 36], [92, 132, 70], day), Math.max(0, lift + rnd() * 0.35)), 0.92);
		c.beginPath();
		c.ellipse(lx, ly, size * 0.055, size * 0.03, rnd() * Math.PI, 0, Math.PI * 2);
		c.fill();
	}
}

export function paintStreet(canvas: HTMLCanvasElement, hour: number, power = true): { spouts: Spout[]; roofs: Roof[] } {
	const c = canvas.getContext('2d')!;
	const W = STREET_W;
	const H = STREET_H;
	const road = H * ROAD;
	const day = daylight(hour);
	const rnd = seeded(20260);
	const lights: Light[] = [];
	const spouts: Spout[] = [];
	const roofs: Roof[] = [];
	const late = hour >= 22 || hour < 5;
	// Low sun tints the cloud base around six, morning and evening.
	const dusk = Math.max(0, 1 - Math.min(Math.abs(hour - 6.5), Math.abs(hour - 17.5)) / 1.5);

	const sky = c.createLinearGradient(0, 0, 0, road);
	sky.addColorStop(0, css(mix([9, 14, 28], [104, 122, 146], day)));
	sky.addColorStop(0.7, css(mix(mix([30, 40, 66], [172, 186, 200], day), [196, 124, 100], dusk * 0.6)));
	sky.addColorStop(1, css(mix(mix([52, 52, 72], [190, 198, 206], day), [220, 150, 100], dusk * 0.5)));
	c.fillStyle = sky;
	c.fillRect(0, 0, W, H);

	// The roofs further back, lost in the rain's haze.
	for (let layer = 0; layer < 2; layer++) {
		const tone = mix(mix([24, 32, 52], [132, 146, 164], day), [10, 14, 22], layer * 0.45);
		const base = road - 150 + layer * 60;
		for (let x = -40; x < W; ) {
			const w = 70 + rnd() * 90;
			const h = 50 + rnd() * 70;
			c.fillStyle = css(tone);
			c.beginPath();
			c.moveTo(x, road);
			c.lineTo(x, base - h);
			c.lineTo(x + w / 2, base - h - 26 - rnd() * 20);
			c.lineTo(x + w, base - h);
			c.lineTo(x + w, road);
			c.fill();
			for (let i = 0; i < 3; i++)
				if (rnd() < 0.3 - day * 0.22 && power) {
					const [wx, wy] = [x + 10 + rnd() * (w - 26), base - h + 12 + rnd() * 30];
					c.fillStyle = 'rgba(255,196,110,0.8)';
					c.fillRect(wx, wy, 7, 9);
					glow(c, wx + 3, wy + 4, 16, [255, 180, 90], 0.3);
				}
			x += w * 0.92;
		}
	}

	// Trees behind, houses along the street, a few trees in front of them.
	for (const x of [90, 430, 800, 1180, 1520]) tree(c, x + rnd() * 60, road - 40, 190 + rnd() * 70, day, rnd);
	for (let x = 20; x < W - 60; ) {
		const w = 230 + rnd() * 90;
		house(c, x, road - 8, w, day, late, power, rnd, lights, spouts, roofs);
		x += w + 22 + rnd() * 30;
	}
	for (const x of [300, 1040]) tree(c, x, road - 4, 130, day, rnd);

	// The fence.
	c.fillStyle = css(mix([10, 12, 18], [78, 82, 90], day));
	for (let x = 0; x < W; x += 15) c.fillRect(x, road - 46, 4, 46);
	c.fillRect(0, road - 40, W, 4);
	c.fillRect(0, road - 14, W, 4);
	for (let x = 0; x < W; x += 260) c.fillRect(x, road - 56, 16, 56);

	// Poles, street lamps and the cables that hang between them.
	const poles = [170, 690, 1210, 1640];
	c.strokeStyle = css(mix([6, 8, 12], [40, 42, 48], day), 0.95);
	for (const [rise, sag, thick] of [[190, 34, 2.4], [216, 52, 1.8], [244, 44, 1.4]]) {
		c.lineWidth = thick;
		let from = -360;
		for (const to of poles) {
			c.beginPath();
			c.moveTo(from, rise);
			c.quadraticCurveTo((from + to) / 2, rise + sag * 2, to, rise);
			c.stroke();
			from = to;
		}
	}
	for (const x of poles) {
		c.fillStyle = css(mix([8, 10, 14], [66, 64, 62], day));
		c.fillRect(x - 6, 170, 12, road - 170);
		c.fillRect(x - 30, 186, 60, 6);
		c.fillRect(x - 24, 214, 48, 5);
		// The lamp on its arm.
		c.fillRect(x, 286, 62, 5);
		const lit = day < 0.65 && power;
		c.fillStyle = lit ? 'rgb(255,226,170)' : 'rgb(150,156,166)';
		c.beginPath();
		c.ellipse(x + 64, 294, 14, 7, 0, 0, Math.PI * 2);
		c.fill();
		if (!lit) continue;
		const amber: RGB = [255, 178, 90];
		glow(c, x + 64, 298, 190, amber, 0.7 * (1 - day));
		// Its cone in the wet air.
		const cone = c.createLinearGradient(0, 300, 0, road);
		cone.addColorStop(0, css(amber, 0.2 * (1 - day)));
		cone.addColorStop(1, css(amber, 0));
		c.fillStyle = cone;
		c.beginPath();
		c.moveTo(x + 52, 300);
		c.lineTo(x - 60, road);
		c.lineTo(x + 188, road);
		c.lineTo(x + 76, 300);
		c.fill();
		lights.push({ x: x + 64, y: road, colour: amber, reach: 230, wide: 46 });
	}

	// The road: dark, holding the sky, with every light smeared down it in broken strokes.
	const asphalt = c.createLinearGradient(0, road, 0, H);
	asphalt.addColorStop(0, css(mix([22, 28, 44], [110, 120, 134], day)));
	asphalt.addColorStop(1, css(mix([6, 8, 14], [44, 50, 60], day)));
	c.fillStyle = asphalt;
	c.fillRect(0, road, W, H - road);
	c.save();
	c.globalCompositeOperation = 'lighter';
	for (const light of lights)
		for (let y = road + 3; y < road + light.reach && y < H; y += 4 + rnd() * 3) {
			const gone = (y - road) / light.reach;
			const wide = light.wide * (0.45 + rnd() * 0.75) * (1 - gone * 0.4);
			c.fillStyle = css(light.colour, 0.34 * (1 - gone) * (1 - day * 0.6));
			c.fillRect(light.x - wide / 2 + (rnd() - 0.5) * 9, y, wide, 2 + rnd() * 2);
		}
	c.restore();
	c.fillStyle = `rgba(210,226,248,${0.05 + day * 0.07})`;
	for (let i = 0; i < 260; i++) c.fillRect(rnd() * W, road + rnd() ** 1.5 * (H - road), 20 + rnd() * 90, 1.5);
	// The kerb.
	c.fillStyle = css(mix([60, 62, 72], [170, 172, 176], day));
	c.fillRect(0, road, W, 5);
	return { spouts, roofs };
}

// Who is about. Drawn every frame into a narrow band of the picture, at half size, in the picture's
// own pixels. About 40 of them make a metre, which fixes every speed and fall below.

/** The band they move in, as shares of the picture's height, and the size it is drawn at. */
export const LIFE = { top: 0.3, height: 0.56, scale: 0.5 };
/** The flood outside, 0 none to 1 deep: where its surface lies, in picture pixels. */
export const floodLine = (flood: number) => STREET_H * (0.76 - 0.15 * flood);
/** Where the noodle cart stands. */
const CART = 1330;

/** A place in the window as a place in the picture, for a window `w` by `h` (the shader's `coverAt`,
 *  without its slow drift). */
export function toPicture(x: number, y: number, w: number, h: number, t: number): [number, number] {
	const side = Math.max(w / (STREET_W / STREET_H), h) * (1.04 + (0.08 + 0.06 * Math.sin(t * 0.07)) * 0.25);
	return [((x - w / 2) / ((STREET_W / STREET_H) * side) + 0.5) * STREET_W, ((y - h / 2) / side + 0.5) * STREET_H];
}

/** Who is under a click, `t` in the same seconds `drawLife` gets. */
export function whoAt(x: number, y: number, t: number): 'cat' | 'walker' | 'frog' | 'cart' | null {
	const road = STREET_H * ROAD;
	const near = (px: number, py: number, rx: number, ry = rx) => Math.abs(x - px) < rx && Math.abs(y - py) < ry;
	const cat = catAt(t);
	if (near(cat.x, FENCE + cat.y - 18, 40)) return 'cat';
	const who = walkerAt(t);
	if (who && near(who.x, road - 30, 40, 70)) return 'walker';
	const frog = frogAt(t);
	if (frog && near(frog.x, road + 42 + frog.y, 26)) return 'frog';
	return near(CART, road - 30, 70, 55) ? 'cart' : null;
}

export interface Street {
	day: number;
	raining: boolean;
	/** 0 none to 1 deep. */
	flood: number;
	roofs: Roof[];
	/** Something just said, and where. */
	say?: { text: string; x: number; y: number; until: number; who?: string };
	/** When the rain came back and somebody ran for the washing. */
	rushAt?: number;
}
const METRE = 40;
const FENCE = STREET_H * ROAD - 46;

/** The cat on the fence: it waits, leaps, waits, leaps back. */
export const CAT = (() => {
	const g = 9.8 * METRE;
	const rise = 26;
	return { from: 846, to: 930, g, rise, flight: 2 * Math.sqrt((2 * rise) / g), wait: 11, half: 14 };
})();

/** Where the cat is `t` seconds in: `y` from the fence top (up is negative), `air` 0 sitting. */
export function catAt(t: number): { x: number; y: number; air: number; dir: number } {
	const back = t % (CAT.half * 2) >= CAT.half;
	const [from, to] = back ? [CAT.to, CAT.from] : [CAT.from, CAT.to];
	const dir = Math.sign(to - from);
	const since = (t % CAT.half) - CAT.wait;
	if (since <= 0) return { x: from, y: 0, air: 0, dir };
	if (since >= CAT.flight) return { x: to, y: 0, air: 0, dir };
	// A thrown body: steady across, gravity up and down.
	const up = ((CAT.g * CAT.flight) / 2) * since - (CAT.g * since * since) / 2;
	return { x: from + ((to - from) * since) / CAT.flight, y: -up, air: since / CAT.flight, dir };
}

/** Somebody walking home, at 1.4 metres a second; null while the pavement is empty. */
export function walkerAt(t: number): { x: number; dir: number; step: number } | null {
	const pace = 1.4 * METRE;
	const every = 47;
	const across = (STREET_W + 120) / pace;
	const since = t % every;
	if (since > across) return null;
	const dir = Math.floor(t / every) % 2 ? -1 : 1;
	const gone = since * pace;
	// A stride of 31 pixels: the legs follow the ground covered, so the feet don't skate.
	return { x: dir > 0 ? -60 + gone : STREET_W + 60 - gone, dir, step: (gone / 31) * Math.PI };
}

/** A frog crossing in three hops, then gone for a while. */
export function frogAt(t: number): { x: number; y: number; air: number } | null {
	const since = t % 19;
	const hop = 0.5;
	const rest = 0.7;
	const n = Math.floor(since / (hop + rest));
	if (n >= 3) return null;
	const k = Math.min(1, (since % (hop + rest)) / hop);
	const air = k < 1 ? 4 * k * (1 - k) : 0;
	return { x: 430 + (n + k) * 26, y: -14 * air, air };
}

/** A person sitting or standing on something, one arm up with a torch. */
function stranded(c: Ctx, x: number, y: number, t: number, torch: boolean, colour: string) {
	// Raincoats, big enough to pick out in the dark.
	c.save();
	c.translate(x, y);
	c.scale(1.45, 1.45);
	c.translate(-x, -y);
	c.strokeStyle = c.fillStyle = colour;
	c.lineWidth = 8;
	c.beginPath();
	c.moveTo(x - 14, y + 14);
	c.lineTo(x - 2, y + 2);
	c.lineTo(x, y);
	c.lineTo(x + 2, y - 22);
	c.stroke();
	c.beginPath();
	c.arc(x + 2, y - 32, 8, 0, Math.PI * 2);
	c.fill();
	// Waving for help.
	const wave = Math.sin(t * 5 + x) * 0.45;
	const [hx, hy] = [x + 2 + Math.sin(wave + 0.5) * 24, y - 18 - Math.cos(wave + 0.5) * 24];
	c.lineWidth = 4;
	c.beginPath();
	c.moveTo(x + 2, y - 18);
	c.lineTo(hx, hy);
	c.stroke();
	if (!torch) return c.restore();
	const aim = -1.2 + Math.sin(t * 0.9 + x) * 0.8;
	const beam = c.createLinearGradient(hx, hy, hx + Math.cos(aim) * 150, hy + Math.sin(aim) * 150);
	beam.addColorStop(0, 'rgba(255,240,190,0.7)');
	beam.addColorStop(1, 'rgba(255,240,190,0)');
	c.fillStyle = beam;
	c.beginPath();
	c.moveTo(hx, hy);
	c.lineTo(hx + Math.cos(aim - 0.17) * 150, hy + Math.sin(aim - 0.17) * 150);
	c.lineTo(hx + Math.cos(aim + 0.17) * 150, hy + Math.sin(aim + 0.17) * 150);
	c.fill();
	c.fillStyle = 'rgb(255,248,214)';
	c.beginPath();
	c.arc(hx, hy, 4, 0, Math.PI * 2);
	c.fill();
	c.restore();
}

/** What floats by when the street is a river: a rescue boat, a duck, one lost sandal. */
function afloat(c: Ctx, t: number, line: number) {
	const bob = (k: number) => line + Math.sin(t * 1.6 + k) * 3;
	// The boat paddles across.
	const boat = ((t * 34) % (STREET_W + 400)) - 200;
	const by = bob(0) + 8;
	c.fillStyle = 'rgb(214,100,36)';
	c.beginPath();
	c.ellipse(boat, by, 66, 16, 0, 0, Math.PI);
	c.ellipse(boat, by, 66, 9, 0, Math.PI, 0);
	c.fill();
	// Life vests, so the rescuers read against the water.
	for (const [at, colour] of [[-26, '#f0822f'], [22, '#e9c440']] as const) {
		c.fillStyle = c.strokeStyle = colour;
		c.lineWidth = 8;
		c.beginPath();
		c.moveTo(boat + at, by - 4);
		c.lineTo(boat + at + 2, by - 26);
		c.stroke();
		c.beginPath();
		c.arc(boat + at + 3, by - 35, 8, 0, Math.PI * 2);
		c.fill();
	}
	c.strokeStyle = '#b08d5a';
	c.lineWidth = 3;
	c.beginPath();
	c.moveTo(boat + 26, by - 20);
	c.lineTo(boat + 48 + Math.sin(t * 2.4) * 14, by + 14);
	c.stroke();
	// The rubber duck.
	const dx = STREET_W - ((t * 21) % (STREET_W + 100));
	c.fillStyle = 'rgb(246,204,48)';
	c.beginPath();
	c.ellipse(dx, bob(2) - 3, 13, 8, 0, 0, Math.PI * 2);
	c.arc(dx - 8, bob(2) - 13, 7, 0, Math.PI * 2);
	c.fill();
	c.fillStyle = 'rgb(236,120,40)';
	c.fillRect(dx - 19, bob(2) - 13, 6, 3);
	// Sandal jepit, going its own way.
	const sx = (t * 27 + 700) % (STREET_W + 100);
	c.save();
	c.translate(sx, bob(4));
	c.rotate(Math.sin(t * 0.8) * 0.5);
	c.fillStyle = 'rgb(62,150,196)';
	c.beginPath();
	c.ellipse(0, 0, 15, 6, 0, 0, Math.PI * 2);
	c.fill();
	c.strokeStyle = 'rgb(238,238,238)';
	c.lineWidth = 2;
	c.beginPath();
	c.moveTo(-6, -3);
	c.lineTo(2, -1);
	c.lineTo(-6, 4);
	c.stroke();
	c.restore();
}

export function drawLife(c: Ctx, t: number, { day, raining, flood, roofs, say, rushAt = -1e9 }: Street): void {
	const road = STREET_H * ROAD;
	c.setTransform(1, 0, 0, 1, 0, 0);
	c.clearRect(0, 0, c.canvas.width, c.canvas.height);
	c.setTransform(LIFE.scale, 0, 0, LIFE.scale, 0, -LIFE.top * STREET_H * LIFE.scale);
	const dark = css(mix([8, 9, 13], [40, 44, 54], day));
	c.lineCap = c.lineJoin = 'round';

	const under = flood > 0.3;
	const cat = catAt(t);
	// Spoken to, it hops.
	const startled = say?.who === 'cat' ? Math.min(1, Math.max(0, (t - (say.until - 2.6)) / 0.5)) : 1;
	c.save();
	if (under && roofs.length > 2) c.translate(roofs[2][0] - 26, roofs[2][1] + 16);
	else c.translate(cat.x, FENCE + cat.y - 80 * startled * (1 - startled));
	c.scale(cat.dir, 1);
	c.fillStyle = c.strokeStyle = '#07080a';
	c.beginPath();
	if (cat.air) {
		// Stretched out, nose up on the way up and down on the way down.
		c.rotate((cat.air - 0.5) * 0.9);
		c.ellipse(0, -12, 18, 7, 0, 0, Math.PI * 2);
		c.arc(19, -16, 7, 0, Math.PI * 2);
	} else {
		c.ellipse(0, -11, 11, 13, 0, 0, Math.PI * 2);
		c.arc(3, -28, 8, 0, Math.PI * 2);
	}
	c.fill();
	const [hx, hy] = cat.air ? [19, -16] : [3, -28];
	for (const side of [-1, 1]) {
		c.beginPath();
		c.moveTo(hx + side * 7, hy - 4);
		c.lineTo(hx + side * 6, hy - 14);
		c.lineTo(hx + side * 1, hy - 7);
		c.fill();
	}
	const flick = Math.sin(t * 1.7) * 7 * Math.max(0, Math.sin(t * 0.43));
	c.lineWidth = 4;
	c.beginPath();
	c.moveTo(cat.air ? -16 : -8, cat.air ? -12 : -3);
	c.quadraticCurveTo(-30, cat.air ? -10 : 0, cat.air ? -38 : -25, cat.air ? -20 : -17 + flick);
	c.stroke();
	if (cat.air) {
		c.lineWidth = 3.5;
		for (const [from, to] of [[-12, -22], [11, 23]]) {
			c.beginPath();
			c.moveTo(from, -9);
			c.lineTo(to, -1);
			c.stroke();
		}
	}
	// Eyes, blinking.
	if (t % 4.3 > 0.14) {
		c.fillStyle = 'rgb(255,206,90)';
		for (const at of [-2, 4]) c.fillRect(hx + at, hy - 2, 2.5, 2);
	}
	c.restore();

	if (under) {
		// Wet ridges catching what light there is, so there is something to stand on.
		c.strokeStyle = 'rgba(178,196,224,0.4)';
		c.lineWidth = 3;
		for (const [x, y] of roofs.slice(1, 5)) {
			c.beginPath();
			c.moveTo(x - 90, y + 56);
			c.lineTo(x, y);
			c.lineTo(x + 90, y + 56);
			c.stroke();
		}
		roofs.slice(1, 5).forEach(([x, y], i) => i !== 1 && stranded(c, x + 14, y + 16, t, day < 0.6, ['#e8b93a', '', '#d9534a', '#e8e4da'][i]));
		afloat(c, t, floodLine(flood));
	}
	// The noodle cart: rain is noodle weather.
	if (!under) {
		c.fillStyle = css(mix([44, 30, 26], [140, 92, 62], day));
		c.fillRect(CART - 48, road - 34, 96, 34);
		c.fillStyle = css(mix([86, 30, 30], [170, 60, 52], day));
		c.fillRect(CART - 58, road - 80, 116, 18);
		c.fillStyle = dark;
		for (const at of [-44, 44]) c.fillRect(CART + at - 2, road - 62, 4, 30);
		for (const at of [-30, 30]) {
			c.beginPath();
			c.arc(CART + at, road + 4, 10, 0, Math.PI * 2);
			c.fill();
		}
		c.fillStyle = 'rgb(255,226,160)';
		c.font = '700 15px sans-serif';
		c.textAlign = 'center';
		c.fillText('MI REBUS', CART, road - 66);
		// Steam rising off the pot.
		for (let i = 0; i < 5; i++) {
			const k = (t * 0.45 + i / 5) % 1;
			c.fillStyle = `rgba(226,232,240,${0.3 * (1 - k)})`;
			c.beginPath();
			c.arc(CART + 18 + Math.sin(k * 7 + i) * 7, road - 38 - k * 46, 4 + k * 8, 0, Math.PI * 2);
			c.fill();
		}
	}
	// The washing: out while it is dry, and someone sprints for it when the rain comes back.
	const since = t - rushAt;
	const taken = raining && since > 1.6;
	if (!under && (!raining || (since >= 0 && since < 1.6))) {
		c.strokeStyle = 'rgba(200,206,214,0.5)';
		c.lineWidth = 1.5;
		c.beginPath();
		c.moveTo(552, road - 74);
		c.quadraticCurveTo(622, road - 64, 692, road - 74);
		c.stroke();
		['#c9584a', '#e8e2d0', '#4a7ab0', '#d9a441'].forEach((colour, i) => {
			c.fillStyle = colour;
			c.fillRect(568 + i * 30 + Math.sin(t * 1.3 + i) * 2, road - 70, 18, 26 + (i % 2) * 6);
		});
	}
	const rushing = !under && raining && since >= 0 && since < 5;
	if (rushing) {
		// 3.5 metres a second there, the same back with an armful.
		const x = taken ? 620 - (since - 1.6) * 3.5 * METRE : 396 + since * 3.5 * METRE;
		c.strokeStyle = c.fillStyle = dark;
		c.lineWidth = 6;
		for (const leg of [0, Math.PI]) {
			const swing = Math.sin(since * 16 + leg) * 0.8;
			c.beginPath();
			c.moveTo(x, road - 26);
			c.lineTo(x + Math.sin(swing) * 30, road - 26 + Math.cos(swing) * 30);
			c.stroke();
		}
		c.beginPath();
		c.ellipse(x, road - 42, 8, 16, taken ? -0.25 : 0.25, 0, Math.PI * 2);
		c.arc(x + (taken ? -5 : 5), road - 64, 7, 0, Math.PI * 2);
		c.fill();
		if (taken) {
			c.fillStyle = '#c9584a';
			c.fillRect(x - 24, road - 52, 20, 16);
		}
		bubble(c, x, road - 96, 'Jemurannya!!');
	}

	const who = under || rushing ? null : walkerAt(t);
	if (who) {
		c.save();
		c.translate(who.x, road + 14 - Math.abs(Math.cos(who.step)) * 2);
		c.scale(who.dir, 1);
		c.strokeStyle = c.fillStyle = dark;
		// Legs, each a thigh and a shin, the trailing knee bent.
		c.lineWidth = 6;
		for (const leg of [0, Math.PI]) {
			const swing = Math.sin(who.step + leg) * 0.42;
			const bend = Math.max(0, Math.cos(who.step + leg)) * 0.6;
			const [kx, ky] = [Math.sin(swing) * 17, -32 + Math.cos(swing) * 17];
			c.beginPath();
			c.moveTo(0, -32);
			c.lineTo(kx, ky);
			c.lineTo(kx + Math.sin(swing - bend) * 17, ky + Math.cos(swing - bend) * 17);
			c.stroke();
		}
		c.beginPath();
		c.ellipse(1, -45, 8, 15, 0.06, 0, Math.PI * 2);
		c.arc(3, -65, 7, 0, Math.PI * 2);
		c.fill();
		if (raining) {
			c.lineWidth = 2;
			c.beginPath();
			c.moveTo(9, -46);
			c.lineTo(9, -80);
			c.stroke();
			c.fillStyle = css(mix([96, 30, 34], [178, 62, 56], day));
			c.beginPath();
			c.arc(7, -78, 30, Math.PI, 0);
			// The scalloped edge between the ribs.
			for (let i = 0; i < 4; i++) c.quadraticCurveTo(37 - i * 15 - 7.5, -84, 37 - (i + 1) * 15, -78);
			c.fill();
		}
		c.restore();
	}

	const frog = raining && day < 0.5 && !under ? frogAt(t) : null;
	if (frog) {
		c.fillStyle = 'rgb(58,96,52)';
		c.beginPath();
		c.ellipse(frog.x, road + 42 + frog.y, 8 + frog.air * 2, 5, -frog.air * 0.5, 0, Math.PI * 2);
		c.arc(frog.x + 6, road + 37 + frog.y, 3, 0, Math.PI * 2);
		c.fill();
		if (!frog.air) {
			c.strokeStyle = 'rgba(215,232,250,0.45)';
			c.lineWidth = 1.5;
			c.beginPath();
			c.ellipse(frog.x, road + 46, 14, 4, 0, 0, Math.PI * 2);
			c.stroke();
		}
	}
	if (say && t < say.until) bubble(c, say.x, say.y - 34, say.text);
}

function bubble(c: Ctx, x: number, y: number, text: string) {
	c.font = '600 24px sans-serif';
	c.textAlign = 'center';
	const w = c.measureText(text).width + 24;
	c.fillStyle = 'rgba(244,246,250,0.95)';
	c.beginPath();
	c.roundRect(x - w / 2, y - 26, w, 36, 16);
	c.moveTo(x - 6, y + 10);
	c.lineTo(x, y + 20);
	c.lineTo(x + 8, y + 10);
	c.fill();
	c.fillStyle = '#171a20';
	c.fillText(text, x, y);
}
