<script lang="ts">
	// The "rain" background: the cover behind a fogged window, moving slowly, with drops that bend it
	// (WebGL2), and rain in front that breaks on the covers, buttons and lyrics of this view (a 2D
	// canvas above them). Outside are clouds, far rain, lightning and, in low sun, a rainbow. The
	// pointer wipes the fog, pushes the rain about and catches it; the word being sung clears fog too.
	// Unadvertised: draw on the glass with the button held, double-click the empty sky for a strike.
	import { untrack } from 'svelte';
	import { playback } from '$lib/player.svelte';
	import { view } from '$lib/video.svelte';
	import { appearance, motionMs } from '$lib/theme.svelte';
	import { newRain, setSolids, step, kick, disturb, drain, jolt, LIMITS, halfWidth, topAt, bottomAt, boxBlur, PUDDLE, RUNS, type Solid } from '$lib/rain';
	import { solidsIn } from '$lib/rainsolids';
	import { heightAt } from '$lib/waterline';
	import { daylight, drawLife, LIFE, paintStreet, STREET_H, STREET_W, toPicture, whoAt, type Roof, type Street } from '$lib/rainscene';
	import { fit, newSceneState } from '$lib/scenes';
	import { subscribeSpectrum } from '$lib/spectrum.svelte';
	import { thumb } from '$lib/thumb';
	import { bolt, flashAt, govern, hourTint, newGovernor, newStorm, rainbow, rainGain, strikes } from '$lib/rainmood';
	import { rainSound, type RainSound } from '$lib/rainsound';

	// `pages`: behind the whole app, where there is more to read and the floor is the player bar.
	let { live, pages = false }: { live: boolean; pages?: boolean } = $props();

	let glass: HTMLCanvasElement | undefined = $state();
	let front: HTMLCanvasElement | undefined = $state();
	let broken = $state(false);

	const rain = newRain();
	const loudness = newSceneState();
	let db: number[] | null = null;
	$effect(() => {
		if (motionMs(1)) return subscribeSpectrum((bands) => (db = bands));
	});

	const canvasOf = (w: number, h = w) => Object.assign(document.createElement('canvas'), { width: w, height: h });

	// What is outside the window (the street, the cover, or a photo of the user's), sharp and
	// blurred, made when it changes.
	const sharp = canvasOf(2);
	const soft = canvasOf(2);
	let coverVersion = $state(0);
	/** Without the clock the street is kept at dusk, when its lamps are on. */
	const hourNow = () => {
		if (!appearance.rainClock) return 17.8;
		const d = new Date();
		return d.getHours() + d.getMinutes() / 60;
	};
	let sceneHour = $state(Math.floor(hourNow() * 4) / 4);
	let photoVersion = $state(0);
	/** A street is up, not a picture: it gets rings, gutters and passers-by. */
	let outside = false;
	const spoutData = new Float32Array(18);
	/** Off while the street is flooded, or for a while after a strike close by. */
	let power = $state(true);
	let roofs: Roof[] = [];
	$effect(() => {
		const tick = () => (sceneHour = Math.floor(hourNow() * 4) / 4);
		tick();
		const every = setInterval(tick, 60_000);
		const picked = () => photoVersion++;
		window.addEventListener('rain-photo', picked);
		return () => {
			clearInterval(every);
			window.removeEventListener('rain-photo', picked);
		};
	});

	/** Blurs `sharp` down into `soft` and tells the shader to pick both up. */
	function fogOver(w: number, h: number, radius: number) {
		soft.width = w;
		soft.height = h;
		const small = soft.getContext('2d', { willReadFrequently: true })!;
		small.drawImage(sharp, 0, 0, w, h);
		const pixels = small.getImageData(0, 0, w, h);
		boxBlur(pixels.data, w, radius, h);
		small.putImageData(pixels, 0, 0);
		untrack(() => coverVersion++);
	}
	/** `img` over all of `sharp`, cropped to its shape. */
	function fill(img: HTMLImageElement | undefined, w: number, h: number) {
		sharp.width = w;
		sharp.height = h;
		const to = sharp.getContext('2d')!;
		to.fillStyle = '#1b2430';
		to.fillRect(0, 0, w, h);
		if (!img) return;
		const k = Math.max(w / img.naturalWidth, h / img.naturalHeight);
		to.drawImage(img, (w - img.naturalWidth * k) / 2, (h - img.naturalHeight * k) / 2, img.naturalWidth * k, img.naturalHeight * k);
	}
	$effect(() => {
		const view = appearance.rainView;
		void photoVersion;
		const source = view === 'cover' ? thumb(playback.now?.thumbnail, 1200) : view === 'photo' ? localStorage.getItem('rain_photo') : null;
		outside = view !== 'cover' && !source;
		spoutData.fill(0);
		if (outside) {
			sharp.width = STREET_W;
			sharp.height = STREET_H;
			const painted = paintStreet(sharp, sceneHour, power);
			painted.spouts.forEach((spout, i) => spoutData.set(spout, i * 3));
			roofs = painted.roofs;
			fogOver(400, 225, 3);
			return;
		}
		let alive = true;
		const put = (img?: HTMLImageElement) => {
			if (view === 'cover') {
				fill(img, 1024, 1024);
				fogOver(192, 192, 5);
			} else {
				fill(img, STREET_W, STREET_H);
				fogOver(400, 225, 4);
			}
		};
		const img = new Image();
		img.crossOrigin = 'anonymous';
		img.src = source ?? '';
		img.decode().then(
			() => alive && put(img),
			() => alive && put()
		);
		return () => {
			alive = false;
		};
	});

	/** A drop as the shader reads it: red and green are which way its surface leans, alpha its shape. */
	function dropSprite(): HTMLCanvasElement {
		const one = canvasOf(64);
		const ctx = one.getContext('2d')!;
		const px = ctx.createImageData(64, 64);
		for (let y = 0; y < 64; y++)
			for (let x = 0; x < 64; x++) {
				const nx = (x - 31.5) / 31.5;
				const ny = (y - 31.5) / 31.5;
				const d = Math.hypot(nx, ny);
				const i = (y * 64 + x) * 4;
				px.data[i] = 128 + nx * 127;
				px.data[i + 1] = 128 + ny * 127;
				px.data[i + 3] = 255 * Math.min(1, Math.max(0, (1 - d) * 6));
			}
		ctx.putImageData(px, 0, 0);
		return one;
	}

	/** Water standing on something, lit from above: its shadow, a dark rim, the light it gathers at
	 *  the bottom and one glint. Drawn once, stamped at every size. */
	function beadSprite(): HTMLCanvasElement {
		const one = canvasOf(96);
		const c = one.getContext('2d')!;
		const disc = (x: number, y: number, r: number, stops: [number, string][]) => {
			const g = c.createRadialGradient(x, y, 0, x, y, r);
			for (const [at, colour] of stops) g.addColorStop(at, colour);
			c.fillStyle = g;
			c.beginPath();
			c.arc(x, y, r, 0, Math.PI * 2);
			c.fill();
		};
		disc(52, 56, 38, [[0, 'rgba(0,0,0,0.34)'], [0.7, 'rgba(0,0,0,0.22)'], [1, 'rgba(0,0,0,0)']]);
		disc(48, 48, 34, [[0, 'rgba(190,215,245,0.12)'], [0.62, 'rgba(150,180,215,0.2)'], [0.9, 'rgba(15,30,55,0.55)'], [1, 'rgba(15,30,55,0.1)']]);
		disc(48, 60, 21, [[0, 'rgba(255,255,255,0.6)'], [1, 'rgba(255,255,255,0)']]);
		disc(37, 35, 8, [[0, 'rgba(255,255,255,0.98)'], [0.6, 'rgba(255,255,255,0.8)'], [1, 'rgba(255,255,255,0)']]);
		return one;
	}

	const VERT = `#version 300 es
	in vec2 p; out vec2 uv;
	void main() { uv = vec2(p.x, -p.y) * 0.5 + 0.5; gl_Position = vec4(p, 0.0, 1.0); }`;
	const FRAG = `#version 300 es
	precision highp float;
	in vec2 uv; out vec4 colour;
	uniform sampler2D uSharp, uSoft, uFog, uWater;
	uniform vec2 uSize;
	uniform float uTime, uDim;
	uniform vec3 uBg, uLightColour, uTint;
	uniform float uFlash;
	uniform vec3 uLight; // x, y in CSS pixels, strength
	uniform sampler2D uBolt;
	uniform vec2 uPointer; // where the pointer is, -1..1 from the middle
	uniform float uDrift, uStorm, uSlant, uBoltGlow, uBoltX;
	uniform vec4 uBow; // the point opposite the sun, the primary bow's radius (CSS pixels), strength
	uniform float uAspect, uStreet, uRain, uLevel;
	uniform sampler2D uLife; // who is out in the street, a band of the picture
	uniform float uFlood; // how deep the street is under, 0..1
	uniform vec3 uSpout[6]; // where each gutter empties: across, from, to
	float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
	float noise(vec2 p) {
		vec2 i = floor(p), f = fract(p);
		f = f * f * (3.0 - 2.0 * f);
		return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
	}
	float fbm(vec2 p) {
		float v = 0.0, a = 0.5;
		for (int i = 0; i < 5; i++) { v += a * noise(p); p = p * 2.03 + vec2(1.7, 9.2); a *= 0.5; }
		return v;
	}
	/** One sheet of rain far off: columns of streaks, each falling at its own offset. */
	float farRain(vec2 px, float wide, float tall, float speed, float density) {
		px.x -= px.y * uSlant;
		float col = floor(px.x / wide);
		float y = px.y / tall - uTime * speed - hash(vec2(col, 3.1)) * 17.0;
		float on = step(1.0 - density, hash(vec2(col, floor(y))));
		float along = fract(y);
		float across = abs(fract(px.x / wide) - 0.5) * wide;
		return on * smoothstep(1.1, 0.0, across) * smoothstep(0.0, 0.45, along) * smoothstep(0.62, 0.5, along);
	}
	/** Red through violet, 0..1. */
	vec3 spectral(float t) {
		return clamp(vec3(1.5 - abs(4.0 * t - 1.0), 1.5 - abs(4.0 * t - 2.0), 1.5 - abs(4.0 * t - 3.0)), 0.0, 1.0);
	}
	/** Sunlight turned back by the drops: the primary bow 40-42 degrees from the point opposite the sun
	 *  with red outside, the secondary at about 51 reversed and fainter, the sky between them darker. */
	vec3 rainbowAt(vec3 seen, vec2 px) {
		float deg = distance(px, uBow.xy) / uBow.z * 42.0;
		float first = smoothstep(39.4, 40.2, deg) * smoothstep(42.8, 42.0, deg);
		float second = smoothstep(49.6, 50.6, deg) * smoothstep(54.0, 52.8, deg);
		float inside = smoothstep(40.5, 36.0, deg) * smoothstep(26.0, 36.0, deg);
		float band = smoothstep(42.4, 43.5, deg) * smoothstep(50.4, 49.2, deg);
		seen += (spectral((42.4 - deg) / 2.6) * first * 0.3 + spectral((deg - 50.2) / 3.2) * second * 0.13 + inside * 0.05) * uBow.w;
		return seen * (1.0 - band * 0.1 * uBow.w);
	}
	vec2 coverAt(vec2 at) {
		// The square cover over the window, drifting and breathing.
		vec2 shape = vec2(uAspect, 1.0);
		// A street is looked out on from a still window; the cover breathes.
		float calm = 1.0 - uStreet * 0.75;
		float side = max(uSize.x / shape.x, uSize.y) * (1.04 + (0.08 + 0.06 * sin(uTime * 0.07)) * calm);
		vec2 drift = vec2(sin(uTime * 0.043), cos(uTime * 0.031)) * 0.025 * calm;
		return (at * uSize - uSize * 0.5) / (shape * side) + 0.5 + drift + uPointer * 0.012;
	}
	/** What moves out in the street: rings on the road, water pouring off the gutters, and now and
	 *  then a motorbike. \`sc\` is the place in the picture. */
	vec3 street(vec2 sc, vec3 seen) {
		vec2 size = vec2(1600.0, 900.0);
		float line = 0.76 - 0.15 * uFlood;
		if (uFlood > 0.02 && sc.y > line) {
			// Brown water over the road, the houses upside down in it.
			float deep = sc.y - line;
			vec2 mirror = vec2(sc.x + sin(deep * 420.0 - uTime * 3.0) * 0.004, line - deep * 1.4);
			seen = mix(texture(uSharp, mirror).rgb, vec3(0.17, 0.13, 0.085), 0.55);
			seen += vec3(0.4, 0.44, 0.5) * smoothstep(0.004, 0.0, deep);
		}
		float band = (sc.y - ${LIFE.top.toFixed(3)}) / ${LIFE.height.toFixed(3)};
		if (band > 0.0 && band < 1.0) {
			vec4 who = texture(uLife, vec2(sc.x, band));
			seen = mix(seen, who.rgb, who.a);
		}
		float light = 0.0;
		if (sc.y > min(0.745, line) && uRain > 0.5) {
			vec2 g = sc * size / vec2(46.0, 15.0);
			vec2 id = floor(g);
			vec2 off = vec2(hash(id + 7.1), hash(id + 3.3)) - 0.5;
			float t = fract(uTime * 0.9 + hash(id));
			float r = length(fract(g) - 0.5 - off * 0.4);
			light += smoothstep(0.07, 0.0, abs(r - t * 0.42)) * (1.0 - t) * step(0.45, hash(id + 1.7)) * 0.3;
		}
		for (int i = 0; i < 6; i++) {
			vec3 s = uSpout[i];
			if (uRain < 0.5 || s.z <= 0.0 || (uFlood > 0.02 && sc.y > line)) continue;
			float fall = (sc.y - s.y) / (s.z - s.y);
			float across = (sc.x - s.x) * size.x;
			if (fall > 0.0 && fall < 1.0) {
				float wide = 1.4 + fall * 2.4;
				// Falling water speeds up: distance goes with time squared.
				float lumps = noise(vec2(float(i) * 9.0, sqrt(fall) * 34.0 - uTime * 17.0));
				light += smoothstep(wide, 0.0, abs(across + sin(fall * 30.0 - uTime * 14.0) * fall)) * (0.25 + 0.6 * lumps);
			}
			vec2 d = vec2(across / 2.6, (sc.y - s.z) * size.y);
			light += smoothstep(9.0, 0.0, length(d)) * noise(d * 0.7 + uTime * 11.0) * 0.6;
		}
		seen += vec3(0.75, 0.84, 0.95) * light;
		// Someone riding home, every so often.
		float ride = mod(uTime, 23.0) / 7.0;
		if (ride < 1.0 && uFlood < 0.1) {
			vec2 d = (sc - vec2(mix(-0.12, 1.12, ride), 0.795)) * size;
			float body = smoothstep(1.0, 0.7, length((d - vec2(-24.0, -14.0)) / vec2(26.0, 20.0)));
			seen = mix(seen, vec3(0.02, 0.025, 0.035), body * 0.92);
			float lamp = exp(-dot(d, d) / 90.0) + 0.4 * exp(-dot(d / vec2(3.5, 1.0), d / vec2(3.5, 1.0)) / 500.0) * step(0.0, d.x);
			float wet = step(6.0, d.y) * smoothstep(9.0, 0.0, abs(d.x + sin(d.y * 0.5 + uTime * 9.0) * 3.0)) * exp(-d.y / 55.0);
			seen += vec3(1.0, 0.9, 0.66) * (lamp + wet * 0.55);
			seen += vec3(0.9, 0.1, 0.05) * exp(-dot(d + vec2(52.0, 8.0), d + vec2(52.0, 8.0)) / 26.0);
		}
		return seen;
	}
	void main() {
		// A street stays readable through the fog; a clear day has none.
		float fog = texture(uFog, uv).a * mix(1.0, 0.55, uStreet) * uRain;
		vec4 water = texture(uWater, uv);
		// Under the water line the view wavers and takes its colour.
		float under = step(1.0 - uLevel, uv.y) * step(0.03, uLevel);
		vec2 sc = coverAt(uv + under * vec2(sin(uv.y * uSize.y * 0.055 + uTime * 2.1) * 0.0035, 0.0));
		float lift = mix(0.15, 0.06, uStreet);
		vec3 seen = mix(texture(uSharp, sc).rgb, texture(uSoft, sc).rgb * (1.0 - lift * 1.45) + lift, fog);
		if (uStreet > 0.5) seen = mix(street(sc, seen), seen, fog * 0.45);
		// The sky: clouds drifting with the wind, thicker the harder it rains, lit from within by a strike.
		vec2 px = uv * uSize;
		float cloudy = 0.0;
		vec3 cloud = vec3(0.0);
		if (uv.y < 0.62) {
			vec2 q = vec2((px.x + uDrift + uPointer.x * 18.0) / 430.0, (px.y + uPointer.y * 10.0) / 200.0);
			float n = fbm(q + 0.7 * fbm(q * 1.7 - vec2(uTime * 0.015, 0.0)));
			cloudy = smoothstep(0.5 - 0.14 * uStorm, 0.82, n + (0.3 - uv.y) * 0.45) * (1.0 - smoothstep(0.3, 0.62, uv.y));
			cloud = mix(vec3(0.72, 0.75, 0.82), vec3(0.2, 0.23, 0.31), uStorm) * (0.55 + 0.9 * n);
			cloud += uFlash * 3.0 * n * exp(-abs(uv.x - uBoltX) * 3.0);
			cloudy *= (0.5 + 0.3 * uStorm) * uRain;
			// Over a street they stay in its sky.
			cloudy *= 1.0 - uStreet * smoothstep(0.28, 0.46, sc.y);
			seen = mix(seen, cloud, cloudy * (1.0 - fog * 0.25));
		}
		if (uBow.w > 0.0) seen = rainbowAt(seen, px);
		// The bolt, behind the glass, its edge lost in the fog.
		vec4 strike = texture(uBolt, uv);
		seen += vec3(0.82, 0.88, 1.0) * strike.r * strike.a * uBoltGlow * (1.0 - fog * 0.45);
		// Two sheets of far rain: the nearer one moves more with the pointer, which is what gives depth.
		float far = farRain(px + uPointer * 10.0, 9.0, 150.0, 4.2, 0.2) * 0.6 + farRain(px + uPointer * 26.0, 17.0, 260.0, 3.2, 0.16);
		seen += vec3(0.72, 0.8, 0.92) * far * (0.07 + 0.12 * uStorm) * (1.0 - fog * 0.4) * uRain;
		float wet = smoothstep(0.25, 0.6, water.a);
		if (wet > 0.0) {
			vec2 lean = water.rg * 2.0 - 1.0;
			// A drop is a little lens: what is behind it shows upside down and sharp.
			vec3 lens = mix(texture(uSharp, coverAt(uv - lean * 0.09)).rgb, cloud, cloudy);
			float rim = dot(lean, lean);
			lens *= 1.12 - rim * 0.55;
			lens += pow(max(0.0, 1.0 - distance(lean, vec2(-0.35, -0.45)) * 1.9), 3.0) * 0.8;
			seen = mix(seen, lens, wet);
		}
		// The sung word lights the fog and the water around it.
		float near = exp(-distance(uv * uSize, uLight.xy) / 110.0) * uLight.z;
		seen += uLightColour * near * (0.18 + 0.5 * fog + wet);
		seen = mix(seen, seen * vec3(0.66, 0.86, 1.02) + vec3(0.02, 0.06, 0.1), under * (1.0 - uFlood * 0.8));
		// The hour outside the window, and lightning brightening the sky from the top.
		seen = seen * uTint + uFlash * vec3(0.75, 0.82, 1.0) * (1.2 - uv.y) * (0.5 + 0.5 * fog);
		colour = vec4(mix(seen, uBg, uDim), 1.0);
	}`;

	/** The fog's resolution against the window's: fine enough to write in. */
	const FOG = 0.5;

	function setUp(el: HTMLCanvasElement) {
		const gl = el.getContext('webgl2', { alpha: false, antialias: false });
		if (!gl) return null;
		const program = gl.createProgram()!;
		for (const [type, source] of [
			[gl.VERTEX_SHADER, VERT],
			[gl.FRAGMENT_SHADER, FRAG]
		] as const) {
			const shader = gl.createShader(type)!;
			gl.shaderSource(shader, source);
			gl.compileShader(shader);
			if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) console.warn('rain:', gl.getShaderInfoLog(shader));
			gl.attachShader(program, shader);
		}
		gl.linkProgram(program);
		if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
			console.warn('rain:', gl.getProgramInfoLog(program));
			return null;
		}
		gl.useProgram(program);
		gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
		const p = gl.getAttribLocation(program, 'p');
		gl.enableVertexAttribArray(p);
		gl.vertexAttribPointer(p, 2, gl.FLOAT, false, 0, 0);
		const textures = ['uSharp', 'uSoft', 'uFog', 'uWater', 'uBolt', 'uLife'].map((name, unit) => {
			const texture = gl.createTexture()!;
			gl.activeTexture(gl.TEXTURE0 + unit);
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
			gl.uniform1i(gl.getUniformLocation(program, name), unit);
			return texture;
		});
		const upload = (unit: number, source: HTMLCanvasElement) => {
			gl.activeTexture(gl.TEXTURE0 + unit);
			gl.bindTexture(gl.TEXTURE_2D, textures[unit]);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
		};
		const at = (name: string) => gl.getUniformLocation(program, name);
		const uniforms = {
			size: at('uSize'),
			time: at('uTime'),
			dim: at('uDim'),
			bg: at('uBg'),
			light: at('uLight'),
			lightColour: at('uLightColour'),
			tint: at('uTint'),
			flash: at('uFlash'),
			pointer: at('uPointer'),
			drift: at('uDrift'),
			storm: at('uStorm'),
			slant: at('uSlant'),
			boltGlow: at('uBoltGlow'),
			boltX: at('uBoltX'),
			bow: at('uBow'),
			aspect: at('uAspect'),
			street: at('uStreet'),
			rain: at('uRain'),
			level: at('uLevel'),
			flood: at('uFlood'),
			spout: at('uSpout')
		};
		return { gl, upload, uniforms };
	}

	/** Any CSS colour as 0..1 RGB, by painting it. */
	function rgb(colour: string): [number, number, number] {
		const one = canvasOf(1).getContext('2d', { willReadFrequently: true })!;
		one.fillStyle = colour;
		one.fillRect(0, 0, 1, 1);
		const [r, g, b] = one.getImageData(0, 0, 1, 1).data;
		return [r / 255, g / 255, b / 255];
	}

	$effect(() => {
		const el = glass;
		const top = front;
		if (!el || !top) return;
		const context = setUp(el);
		const ink = top.getContext('2d');
		// The wrapper is this view's backdrop layer; its parent holds everything the view shows.
		const wrapper = el.parentElement!.parentElement!;
		const room = wrapper.parentElement ?? wrapper;
		if (!context || !ink) {
			broken = true;
			return;
		}
		const { gl, upload, uniforms } = context;
		// Above the view's own content, so water can sit on it. Clicks pass through.
		room.appendChild(top);

		const fog = canvasOf(2);
		const water = canvasOf(2);
		const specks = canvasOf(2); // the drops too small to matter to the simulation
		const sprite = dropSprite();
		const bead = beadSprite();
		const sky = canvasOf(2); // the bolt, at half size: it is soft anyway
		const skyInk = sky.getContext('2d')!;
		const life = canvasOf(STREET_W * LIFE.scale, Math.round(STREET_H * LIFE.height * LIFE.scale));
		const lifeInk = life.getContext('2d')!;
		const fogInk = fog.getContext('2d')!;
		const waterInk = water.getContext('2d')!;
		const speckInk = specks.getContext('2d')!;
		let W = 0;
		let H = 0;
		let frame = el!.getBoundingClientRect();
		let uploaded = -1;
		let bg = rgb(getComputedStyle(document.documentElement).getPropertyValue('--background') || '#000');
		let light = { x: 0, y: 0, k: 0 };
		let lightColour: [number, number, number] = [1, 1, 1];
		let word: { x: number; y: number; w: number; h: number } | null = null;
		let last = 0;
		let looked = 0;
		let fogged = 0;
		let clock = 0;
		let pour = 0.3;
		let slant = 0;
		const storm = newStorm();
		let struckAt = -1e9;
		let boltX = 0.5;
		let skyUsed = false;
		let drift = 0;
		/** The pointer in the view, and where it sits from the middle, eased. */
		let mouse: { x: number; y: number; t: number } | null = null;
		/** How far a finger has drawn on the glass since the button went down; null when it is up. */
		let drawn: number | null = null;
		const lean = [0, 0];
		const governor = newGovernor();
		let scale = 1;
		// Made on first use, and only when the user turns the rain's volume up.
		let sound: RainSound | undefined;
		let audio: AudioContext | undefined;

		/** The new song's name, traced into the fog like a finger on a window, left to right. */
		let title = '';
		let writing = 1;
		let written = '';
		function write(dt: number) {
			const now = playback.now?.title ?? '';
			if (now !== written) {
				written = now;
				title = now.length > 34 ? now.slice(0, 33) + '…' : now;
				writing = 0;
			}
			if (writing >= 1 || !title) return;
			writing = Math.min(1, writing + dt / 2.6);
			const k = FOG;
			const size = Math.min(84, (W * 1.5) / Math.max(8, title.length)) * k;
			fogInk.save();
			fogInk.globalCompositeOperation = 'destination-out';
			fogInk.beginPath();
			fogInk.rect(0, 0, fog.width * (0.06 + writing * 0.9), fog.height);
			fogInk.clip();
			fogInk.font = `italic 600 ${size}px "Segoe Script", "Segoe Print", cursive`;
			fogInk.textAlign = 'center';
			fogInk.lineCap = fogInk.lineJoin = 'round';
			fogInk.lineWidth = size * 0.05;
			fogInk.strokeStyle = fogInk.fillStyle = 'rgba(0,0,0,0.9)';
			fogInk.strokeText(title, fog.width / 2, fog.height * 0.17);
			fogInk.fillText(title, fog.width / 2, fog.height * 0.17);
			fogInk.restore();
		}
		let raf = 0;
		let solids: Solid[] = [];
		let struck: Element | null = null;

		function resize() {
			frame = el!.getBoundingClientRect();
			const w = Math.max(64, Math.round(el!.clientWidth));
			const h = Math.max(64, Math.round(el!.clientHeight));
			const chosen = appearance.rainHeight || Math.round(h * Math.min(2, window.devicePixelRatio || 1));
			const rh = Math.round(Math.min(2160, chosen) * (appearance.rainAuto ? scale : 1));
			const rw = Math.min(4096, Math.round((rh * w) / h));
			if (el!.width !== rw || el!.height !== rh) {
				el!.width = rw;
				el!.height = rh;
				gl.viewport(0, 0, rw, rh);
			}
			if (w === W && h === H) return;
			W = w;
			H = h;
			fog.width = Math.ceil(w * FOG);
			fog.height = Math.ceil(h * FOG);
			fogInk.fillRect(0, 0, fog.width, fog.height);
			water.width = specks.width = w;
			water.height = specks.height = h;
			// The water in front is drawn at the screen's own resolution.
			const dpr = Math.min(2, window.devicePixelRatio || 1);
			top!.width = Math.round(w * dpr);
			top!.height = Math.round(h * dpr);
			ink!.setTransform(dpr, 0, 0, dpr, 0, 0);
		}

		const dry = () => !appearance.rainFall;
		let wasDry = false;
		let flood = 0;
		let darkUntil = 0;
		let strikesAsked = 0;
		let say: Street['say'];
		let rushAt = -1e9;
		/** How high the water may stand, in pixels. */
		const level = () => (appearance.rainFill === 'full' ? H * 0.93 : appearance.rainFill === 'half' ? H * 0.5 : LIMITS.depth);

		/** Clears the fog, and any specks, around a point. */
		function wipe(x: number, y: number, r: number, strength: number) {
			for (const [ctx, k] of [
				[fogInk, FOG],
				[speckInk, 1]
			] as const) {
				const brush = ctx.createRadialGradient(x * k, y * k, 0, x * k, y * k, r * k);
				brush.addColorStop(0, `rgba(0,0,0,${strength})`);
				brush.addColorStop(1, 'rgba(0,0,0,0)');
				ctx.globalCompositeOperation = 'destination-out';
				ctx.fillStyle = brush;
				ctx.fillRect((x - r) * k, (y - r) * k, r * 2 * k, r * 2 * k);
				ctx.globalCompositeOperation = 'source-over';
			}
		}
		/** The pointer is a thing in the rain too: it wipes the glass, pushes drops about, and water
		 *  lands on it and is shaken off. With the button held it draws, like a finger. */
		function pointer(e: PointerEvent) {
			if (dry()) return;
			const to = { x: e.clientX - frame.left, y: e.clientY - frame.top, t: e.timeStamp };
			const was = mouse ?? to;
			const far = Math.hypot(to.x - was.x, to.y - was.y);
			const finger = drawn !== null && !!(e.buttons & 1);
			const steps = Math.min(40, Math.ceil(far / (finger ? 6 : 12)) || 1);
			for (let i = 1; i <= steps; i++) {
				const x = was.x + ((to.x - was.x) * i) / steps;
				const y = was.y + ((to.y - was.y) * i) / steps;
				if (!finger) {
					wipe(x, y, 46, 0.55);
					continue;
				}
				wipe(x, y, 24, 1);
				wipe(x, y, 16, 1);
				// What the finger pushes aside beads up along both edges of the stroke.
				if (Math.random() < 0.5 && far) {
					const side = Math.random() < 0.5 ? -1 : 1;
					const r = 1.4 + Math.random() * 2.6;
					const [nx, ny] = [(-(to.y - was.y) / far) * side, ((to.x - was.x) / far) * side];
					speckInk.drawImage(sprite, x + nx * 21 - r, y + ny * 21 - r, r * 2, r * 2);
				}
			}
			if (finger) drawn! += far;
			const s = Math.max(0.008, (to.t - was.t) / 1000);
			disturb(rain, { x: to.x, y: to.y, vx: (to.x - was.x) / s, vy: (to.y - was.y) / s }, H);
			mouse = to;
		}
		/** Bare window: not something to press, read, type in or drag the window by. */
		const bare = (e: Event) =>
			e.target instanceof Element &&
			!e.target.closest('button, a, input, textarea, select, label, header, img, [role], [data-line], [contenteditable]') &&
			![...e.target.childNodes].some((n) => n.nodeType === Node.TEXT_NODE && n.textContent!.trim());
		function press(e: PointerEvent) {
			void audio?.resume();
			drawn = e.button === 0 && bare(e) && !dry() ? 0 : null;
		}
		/** The water a finger pushed gathers where it stopped, and runs. */
		function lift() {
			if (drawn !== null && drawn > 90 && mouse && rain.glass.length) rain.glass.push({ x: mouse.x, y: mouse.y + 8, r: RUNS * 1.6, vy: 0 });
			drawn = null;
		}
		/** Twice on bare window: in the water it pulls the plug, above it, calls lightning. */
		function summon(e: MouseEvent) {
			if (!bare(e)) return;
			const [x, y] = [e.clientX - frame.left, e.clientY - frame.top];
			if (outside && flood < 0.3) {
				const t = performance.now() / 1000;
				const [px, py] = toPicture(x, y, W, H, clock);
				const who = whoAt(px, py, t);
				if (who) {
					const lines = { cat: 'meong.', walker: 'permisi…', frog: 'kwok!', cart: 'mi rebus, pakai telur?' };
					say = { who, text: lines[who], x: px, y: py, until: t + 2.6 };
					return;
				}
			}
			if (dry()) return;
			if (rain.depth > LIMITS.depth && e.clientY - frame.top > H - rain.depth) drain(rain);
			else if (appearance.rainLightning) {
				strike(performance.now(), x / W);
				// Call it down too often and it takes the power with it.
				if (++strikesAsked % 3 === 0) darkUntil = performance.now() + 9000;
			}
		}
		const pull = () => drain(rain);
		// Scrolling shakes the water.
		const seenAt = new WeakMap<Element, number>();
		function scrolled(e: Event) {
			const el = e.target;
			if (!(el instanceof Element) || dry()) return;
			const at = el.scrollTop;
			const before = seenAt.get(el);
			seenAt.set(el, at);
			if (before !== undefined && before !== at) jolt(rain, at - before);
		}
		// A finger on the glass is drawing, not selecting the words it passes over.
		const noSelect = (e: Event) => drawn !== null && e.preventDefault();
		document.addEventListener('selectstart', noSelect);
		window.addEventListener('rain-drain', pull);
		window.addEventListener('scroll', scrolled, { capture: true, passive: true });
		const gone = () => ((mouse = null), (drawn = null));
		window.addEventListener('pointermove', pointer, { passive: true });
		window.addEventListener('pointerdown', press);
		window.addEventListener('pointerup', lift);
		window.addEventListener('dblclick', summon);
		document.documentElement.addEventListener('pointerleave', gone);
		/** The page's solids, and a small round one where the pointer is. */
		const around = (): Solid[] =>
			mouse ? [...solids, { key: 'pointer', x: mouse.x - 30, y: mouse.y - 4, w: 60, h: 36, round: 16 }] : solids;

		function strike(now: number, at: number) {
			struckAt = now;
			boltX = Math.min(0.95, Math.max(0.05, at));
			drawBolt();
			// The further off, the later and softer the thunder.
			const near = Math.random();
			if (near > 0.85) darkUntil = now + 7000;
			sound?.thunder(0.5 + (1 - near) * 2, near);
		}

		/** The solids, and the word being sung with the colour its effect gives off. */
		function look() {
			frame = el!.getBoundingClientRect();
			solids = solidsIn(room, frame);
			const sung = room.querySelector<HTMLElement>('[data-singing]') ?? room.querySelector<HTMLElement>('[data-line].on');
			const box = sung?.getBoundingClientRect();
			word = box && box.width ? { x: box.left - frame.left, y: box.top - frame.top, w: box.width, h: box.height } : null;
			if (sung) {
				const fx = document.documentElement.dataset.lyricFx;
				const glowing = fx === 'glow' || fx === 'neon';
				// Each new word strikes the water; the lively lyric effects strike harder.
				if (word && !dry() && sung !== struck && sung.hasAttribute('data-singing')) {
					struck = sung;
					kick(rain, word, fx === 'pop' || fx === 'glitch' ? 1.5 : fx === 'wave' || glowing ? 1.25 : 1);
				}
				lightColour = rgb(getComputedStyle(glowing ? document.documentElement : sung).getPropertyValue(glowing ? '--primary' : 'color'));
			}
		}

		/** The intensity slider decides how hard it rains, from a few drops to a storm; the music moves
		 *  it within that. */
		const downpour = (loud: number) => (appearance.sceneIntensity / 100) ** 1.3 * (1.1 + loud * 0.7);

		function paint(now: number) {
			const dt = last ? Math.min(0.05, (now - last) / 1000) : 0.033;
			// A gap of seconds is a hidden window, not a slow machine.
			if (last && now - last < 1000) scale = govern(governor, now - last, 1000 / appearance.rainFps);
			last = now;
			resize();
			// Lyrics move word by word; a page of lists has far more to measure and moves less.
			if (now - looked > (word ? 30 : 80)) {
				looked = now;
				look();
			}
			const speed = 0.4 + (appearance.sceneSpeed / 100) * 1.3;
			clock += dt * speed * (live ? 1 : 0.4);
			// Drizzle in the quiet parts, a downpour in the loud ones, turning over a couple of seconds.
			const notes = live && db ? fit(db, loudness) : null;
			const loud = notes ? Math.min(1, Math.max(0, (notes.reduce((a, b) => a + b, 0) / notes.length - 0.25) * 2.2)) : 0.15;
			pour += (loud - pour) * Math.min(1, dt / 2);
			const amount = downpour(pour);
			const size = 0.6 + (appearance.sceneSize / 100) * 0.8;
			if (dry()) {
				if (!wasDry) {
					wasDry = true;
					Object.assign(rain, newRain());
					ink!.clearRect(0, 0, W, H);
					for (const ctx of [waterInk, speckInk, skyInk]) ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
					upload(4, sky);
					struckAt = -1e9;
				}
				sound?.level(0);
			} else {
				if (wasDry) {
					wasDry = false;
					rushAt = now / 1000;
					fogInk.fillRect(0, 0, fog.width, fog.height);
				}
				setSolids(rain, around(), dt);
				// Gusts, stronger in a downpour.
				const wind = (Math.sin(clock * 0.37) + Math.sin(clock * 0.11)) * (30 + pour * 90);
				step(rain, dt * speed, { w: W, h: H, pour: amount, size, wind, fill: level() });
				slant = wind;
				drift += dt * speed * (8 + wind * 0.25);
				// Water landing on the progress line ripples it (M3SeekWave.svelte).
				for (const h of rain.hits)
					if (h.key instanceof HTMLElement && h.key.closest('.m3-seek'))
						h.key.dispatchEvent(new CustomEvent('water-drop', { bubbles: true, detail: { clientX: h.x + frame.left, r: h.r } }));

				if (appearance.rainLightning && live && strikes(storm, loud, dt, Math.min(1, amount))) strike(now, 0.12 + Math.random() * 0.76);
				if (appearance.rainVolume > 0 && !sound) {
					audio = new AudioContext();
					sound = rainSound(audio);
					void audio.resume();
				}
				sound?.level(rainGain(appearance.rainVolume, amount, !!room.querySelector('[data-singing]'), live));
				write(dt);

				// Fog: the singing word clears it, and it creeps back.
				if (word) wipe(word.x + word.w / 2, word.y + word.h / 2, Math.max(60, word.w * 0.7), 0.14);
				if (now - fogged > 260) {
					fogged = now;
					fogInk.fillStyle = 'rgba(0,0,0,0.035)';
					fogInk.fillRect(0, 0, fog.width, fog.height);
					// Condensation.
					for (let i = 0; i < 2 + appearance.sceneIntensity / 7; i++) {
						const r = 1 + Math.random() * 2.2;
						speckInk.drawImage(sprite, Math.random() * W - r, Math.random() * H - r, r * 2, r * 2);
					}
				}
				for (const d of rain.glass) {
					if (!d.vy) continue;
					wipe(d.x, d.y, d.r * 1.4, 0.9);
					// A running drop leaves beads behind it.
					if (Math.random() < 0.09) speckInk.drawImage(sprite, d.x - 1.8, d.y - d.r * 1.9, 3.6, 3.6);
				}

				waterInk.clearRect(0, 0, W, H);
				waterInk.drawImage(specks, 0, 0);
				for (const d of rain.glass) {
					// A running drop draws out into a tear.
					const tall = d.r * (1 + Math.min(0.6, d.vy / 500)) * (d.r >= RUNS * size ? 1.1 : 1);
					waterInk.drawImage(sprite, d.x - d.r, d.y - tall, d.r * 2, tall * 2);
				}
				paintFront();
			}

			const target = word ? (live ? 0.6 + pour * 0.4 : 0.3) : 0;
			if (word) {
				const k = Math.min(1, dt * 8);
				light.x += (word.x + word.w / 2 - light.x) * k;
				light.y += (word.y + word.h / 2 - light.y) * k;
			}
			light.k += (target - light.k) * Math.min(1, dt * 4);

			if (uploaded !== coverVersion) {
				uploaded = coverVersion;
				upload(0, sharp);
				upload(1, soft);
				bg = rgb(getComputedStyle(document.documentElement).getPropertyValue('--background') || '#000');
			}
			upload(2, fog);
			upload(3, water);
			// People keep real time, whatever pace the weather is set to.
			// The window filling is the street going under.
			flood = dry() ? 0 : Math.min(1, Math.max(0, (rain.depth - H * 0.06) / (H * 0.42)));
			const lit = now > darkUntil && flood < (power ? 0.3 : 0.15);
			if (lit !== power) power = lit;
			if (outside) drawLife(lifeInk, now / 1000, { day: daylight(sceneHour), raining: !dry(), flood, roofs, say, rushAt });
			upload(5, life);
			const age = (now - struckAt) / 1000;
			if (skyUsed) {
				// Once the channel is dark, hand the shader an empty sky.
				if (age > 1.4) {
					skyInk.clearRect(0, 0, sky.width, sky.height);
					skyUsed = false;
				}
				upload(4, sky);
			}
			const k = Math.min(1, dt * 3);
			lean[0] += ((mouse ? (mouse.x / W) * 2 - 1 : 0) - lean[0]) * k;
			lean[1] += ((mouse ? (mouse.y / H) * 2 - 1 : 0) - lean[1]) * k;
			gl.uniform2f(uniforms.pointer, lean[0], lean[1]);
			gl.uniform1f(uniforms.drift, drift);
			gl.uniform1f(uniforms.storm, Math.min(1, amount));
			gl.uniform1f(uniforms.slant, slant / 700);
			gl.uniform1f(uniforms.boltGlow, Math.min(1, flashAt(age) * 4.5));
			gl.uniform1f(uniforms.boltX, boltX);
			gl.uniform2f(uniforms.size, W, H);
			gl.uniform1f(uniforms.time, clock);
			// Text has to stay readable over whatever the cover is.
			// A street is dim already and is what the window is for.
			// A daytime sky is far brighter than a night one, and text has to stay readable on both.
			const day = daylight(sceneHour);
			const behind = pages ? 0.56 + day * 0.29 : 0.28 + day * 0.42;
			gl.uniform1f(uniforms.dim, outside ? behind - flood * 0.1 : pages ? 0.68 : 0.46);
			gl.uniform1f(uniforms.aspect, sharp.width / sharp.height);
			gl.uniform1f(uniforms.street, outside ? 1 : 0);
			gl.uniform1f(uniforms.rain, dry() ? 0 : 1);
			gl.uniform1f(uniforms.level, rain.depth > LIMITS.depth ? rain.depth / H : 0);
			gl.uniform3fv(uniforms.spout, spoutData);
			gl.uniform1f(uniforms.flood, outside ? flood : 0);
			gl.uniform3f(uniforms.bg, ...bg);
			gl.uniform3f(uniforms.light, light.x, light.y, light.k);
			gl.uniform3f(uniforms.lightColour, ...lightColour);
			const clockNow = new Date();
			const hour = clockNow.getHours() + clockNow.getMinutes() / 60;
			gl.uniform3f(uniforms.tint, ...(appearance.rainClock ? hourTint(hour) : ([1, 1, 1] as [number, number, number])));
			// Low sun behind the viewer and the rain easing: a bow, where the sun's height puts it.
			const bow = appearance.rainClock && !dry() ? rainbow(hour, pour) : null;
			const radius = H * 0.72;
			if (bow) gl.uniform4f(uniforms.bow, W * bow.x, H * 0.82 + radius * (bow.sun / 42), radius, bow.strength);
			else gl.uniform4f(uniforms.bow, 0, 0, 1, 0);
			gl.uniform1f(uniforms.flash, flashAt(age));
			gl.drawArrays(gl.TRIANGLES, 0, 3);
		}

		/** The channel and its forks, with the glow around them. */
		function drawBolt() {
			sky.width = Math.ceil(W / 2);
			sky.height = Math.ceil(H / 2);
			skyInk.lineCap = skyInk.lineJoin = 'round';
			skyInk.strokeStyle = '#fff';
			skyInk.shadowColor = 'rgba(190,210,255,1)';
			for (const stroke of bolt(boltX * sky.width, sky.height * (0.45 + Math.random() * 0.2))) {
				skyInk.lineWidth = stroke.width;
				skyInk.shadowBlur = stroke.width * 5;
				skyInk.beginPath();
				for (const [x, y] of stroke.points) skyInk.lineTo(x, y);
				skyInk.stroke();
				skyInk.stroke();
			}
			skyUsed = true;
		}

		/** A bead whose dome is `rx` wide and `ry` tall each way from its middle. */
		function stamp(x: number, y: number, rx: number, ry = rx) {
			ink!.drawImage(bead, x - rx * 1.4, y - ry * 1.4, rx * 2.8, ry * 2.8);
		}

		function paintFront() {
			const c = ink!;
			c.clearRect(0, 0, W, H);
			c.lineCap = 'round';
			// Rain in the air: the faster, the longer the smear, pointing the way it moves.
			for (const d of rain.falling) {
				const vx = d.vx ?? slant;
				const speed = Math.hypot(vx, d.vy);
				const long = Math.min(36, speed * 0.028);
				const ux = speed ? (vx / speed) * long : 0;
				const uy = speed ? (d.vy / speed) * long : 0;
				c.strokeStyle = 'rgba(215,230,250,0.16)';
				c.lineWidth = d.r * 0.55;
				c.beginPath();
				c.moveTo(d.x - ux, d.y - uy);
				c.lineTo(d.x, d.y);
				c.stroke();
				c.strokeStyle = 'rgba(230,240,255,0.42)';
				c.lineWidth = d.r * 0.8;
				c.beginPath();
				c.moveTo(d.x - ux * 0.35, d.y - uy * 0.35);
				c.lineTo(d.x, d.y);
				c.stroke();
				// Slow water (shed from an edge) is a drop, not a streak.
				if (speed < 460 && d.r > 2) stamp(d.x, d.y, d.r, d.r * 1.15);
			}
			// The puddle along the floor.
			if (rain.depth > 0.6) {
				const surface = (x: number) => H - Math.max(0, rain.depth + heightAt(rain.pool, x));
				// With the street under, that is the water to look at: the window's own stays faint.
				c.globalAlpha = outside ? 1 - flood * 0.7 : 1;
				const body = c.createLinearGradient(0, H - rain.depth - 3, 0, H);
				body.addColorStop(0, 'rgba(185,212,245,0.17)');
				body.addColorStop(1, 'rgba(120,155,200,0.06)');
				c.fillStyle = body;
				c.beginPath();
				c.moveTo(0, H);
				for (let x = 0; x <= W + 4; x += 4) c.lineTo(x, surface(x));
				c.lineTo(W, H);
				c.fill();
				c.strokeStyle = 'rgba(232,243,255,0.24)';
				c.lineWidth = 1;
				c.beginPath();
				for (let x = 0; x <= W + 4; x += 4) c.lineTo(x, surface(x));
				c.stroke();
				c.globalAlpha = 1;
			}
			c.lineWidth = 1;
			for (const r of rain.ripples) {
				c.strokeStyle = `rgba(225,238,255,${0.45 * (1 - r.age / 0.6)})`;
				c.beginPath();
				c.ellipse(r.x, r.y, 3 + r.age * 46, 1 + r.age * 12, 0, 0, Math.PI * 2);
				c.stroke();
			}
			for (const b of rain.beads) {
				const s = rain.solids.get(b.key);
				if (!s) continue;
				const x = s.x + b.at;
				const y = b.under ? bottomAt(s, x) : topAt(s, x);
				if (!Number.isFinite(y)) continue;
				// Pressed against the surface, overlapping it, so it reads as touching.
				// A speck barely shows; a full drop catches the light.
				c.globalAlpha = Math.min(1, 0.25 + b.r / 4.5);
				if (b.under) stamp(x, y + b.r * 0.55, b.r, b.r * 1.2);
				else {
					const tall = Math.min(b.r, PUDDLE) * 0.82;
					stamp(x, y - tall * 0.4, halfWidth(b.r), tall);
				}
			}
			c.globalAlpha = 0.8;
			// Droplets clinging to the face of large letters: fixed places, so they don't swarm.
			for (const s of rain.solids.values()) {
				if (!s.ink || s.h < 26) continue;
				for (let i = 0; i < s.w / 48; i++) {
					const n = Math.abs(Math.sin((i + 1) * 91.7 + s.w * 3.1) * 43758.5) % 1;
					const x = Math.min(s.w - 1, Math.floor(i * 48 + n * 40));
					const from = s.ink.top[x];
					if (from < 0) continue;
					stamp(s.x + x, s.y + from + ((n * 7.3) % 1) * (s.ink.bottom[x] - from), 1.5 + ((n * 13.7) % 1) * 1.6);
				}
			}
			c.globalAlpha = 1;
			c.fillStyle = 'rgba(225,238,255,0.4)';
			c.beginPath();
			for (const p of rain.splashes) {
				c.moveTo(p.x + 1, p.y);
				c.arc(p.x, p.y, 1, 0, Math.PI * 2);
			}
			c.fill();
		}

		/** It has been raining a while already: a wet pane and water on the covers, not a dry start. */
		function warm() {
			resize();
			look();
			upload(4, sky);
			wasDry = dry();
			if (wasDry) return;
			setSolids(rain, solids);
			for (let i = 0; i < 1400; i++) {
				const r = 1 + Math.random() ** 2 * 2.6;
				speckInk.drawImage(sprite, Math.random() * W - r, Math.random() * H - r, r * 2, r * 2);
			}
			for (let i = 0; i < 200; i++) step(rain, 0.05, { w: W, h: H, pour: downpour(0.3), size: 0.6 + (appearance.sceneSize / 100) * 0.8 });
		}

		function loop(now: number) {
			raf = requestAnimationFrame(loop);
			if (document.hidden || !view.visible) sound?.level(0);
			else if (now - last >= 1000 / appearance.rainFps - 4) paint(now);
		}
		const lost = (e: Event) => {
			e.preventDefault();
			broken = true;
		};
		el.addEventListener('webglcontextlost', lost);
		let still: ReturnType<typeof setTimeout> | undefined;
		// Untracked: a moved slider changes the weather, it doesn't start the scene over.
		untrack(warm);
		if (motionMs(1) && appearance.motion === 'full') raf = requestAnimationFrame(loop);
		// One picture, once the cover has had a moment to load.
		else {
			// No loop to notice a change of view: start over when one is made.
			void [appearance.rainView, appearance.rainFall, coverVersion];
			still = setTimeout(() => paint(performance.now()), 600);
		}
		return () => {
			cancelAnimationFrame(raf);
			clearTimeout(still);
			window.removeEventListener('pointermove', pointer);
			window.removeEventListener('pointerdown', press);
			window.removeEventListener('pointerup', lift);
			window.removeEventListener('dblclick', summon);
			document.removeEventListener('selectstart', noSelect);
			window.removeEventListener('rain-drain', pull);
			window.removeEventListener('scroll', scrolled, { capture: true });
			document.documentElement.removeEventListener('pointerleave', gone);
			sound?.close();
			el.removeEventListener('webglcontextlost', lost);
			top.remove();
		};
	});
</script>

<div class="absolute inset-0">
	{#if broken}
		<!-- No WebGL2 here: the cover alone. -->
		<img src={thumb(playback.now?.thumbnail, 1200)} alt="" class="absolute inset-0 h-full w-full object-cover opacity-45" />
	{:else}
		<canvas bind:this={glass} class="absolute inset-0 h-full w-full"></canvas>
		<canvas bind:this={front} class="pointer-events-none absolute inset-0 z-30 h-full w-full" aria-hidden="true"></canvas>
	{/if}
</div>
