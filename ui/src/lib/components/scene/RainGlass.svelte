<script lang="ts">
	// The "rain" background: a night video (or the cover, or a photo) behind a fogged window, with drops
	// that bend it (WebGL2), and rain in front that breaks on the covers, buttons and lyrics of this
	// view (a 2D canvas above them). The window can fill with water, which what it reaches floats in.
	// The pointer wipes the fog, pushes the rain about and catches it; the word being sung clears fog too.
	// Unadvertised: draw on the glass with the button held, double-click the empty sky for a strike.
	import { untrack } from 'svelte';
	import { playback } from '$lib/player/player.svelte';
	import { view } from '$lib/system/video.svelte';
	import { appearance, motionMs } from '$lib/theme/theme.svelte';
	import { newRain, setSolids, step, kick, disturb, drain, jolt, LIMITS, halfWidth, topAt, bottomAt, boxBlur, PUDDLE, RUNS, type Solid } from '$lib/rain/rain';
	import { solidsIn } from '$lib/rain/rainsolids';
	import { heightAt, poke } from '$lib/rain/waterline';
	import { newSwell, stepSwell, swellAt, stepBubbles, type Bubble } from '$lib/rain/flood';
	import { onDestroy } from 'svelte';
	import { makeWater, STEP } from '$lib/rain/rainwater';
	import { submerger, type Sunk } from '$lib/rain/submerge';
	import { isPlace, veil } from '$lib/rain/rainplaces';
	import { loadOwnVideo } from '$lib/rain/ownvideo';
	import { frameAfter } from '$lib/motion/pace';
	import { fit, newSceneState } from '$lib/rain/scenes';
	import { subscribeSpectrum } from '$lib/audio/spectrum.svelte';
	import { thumb } from '$lib/library/thumb';
	import { bolt, flashAt, govern, hourTint, newGovernor, newStorm, rainbow, rainGain, strikes } from '$lib/rain/rainmood';
	import { rainSound, type RainSound } from '$lib/rain/rainsound';

	// `pages`: behind the whole app, where there is more to read and the floor is the player bar.
	let { live, pages = false }: { live: boolean; pages?: boolean } = $props();

	let glass: HTMLCanvasElement | undefined = $state();
	let front: HTMLCanvasElement | undefined = $state();
	let wet: HTMLCanvasElement | undefined = $state();
	let broken = $state(false);
	/** The graphics context is gone for now (a driver reset, a laptop waking). */
	let lost = $state(false);
	/** Bumped when it comes back: the scene is built again on the same canvas. */
	let generation = $state(0);
	// Free the contexts with the view, not when the scene is merely rebuilt on the same canvases.
	const contexts = new Set<WebGL2RenderingContext>();
	onDestroy(() => {
		for (const gl of contexts) gl.getExtension('WEBGL_lose_context')?.loseContext();
	});
	/** Silences the rain while nothing is painting. */
	let hush = () => {};
	$effect(() => {
		if (!view.visible) hush();
	});

	const rain = newRain();
	const loudness = newSceneState();
	let db: number[] | null = null;
	$effect(() => {
		if (motionMs(1)) return subscribeSpectrum((bands) => (db = bands));
	});

	const canvasOf = (w: number, h = w) => Object.assign(document.createElement('canvas'), { width: w, height: h });

	// What is outside the window (a night video, the cover, or a photo of the user's), sharp and
	// blurred, made when it changes; a playing video replaces both as it goes.
	const sharp = canvasOf(2);
	const soft = canvasOf(2);
	let coverVersion = $state(0);
	const hourNow = () => {
		const d = new Date();
		return d.getHours() + d.getMinutes() / 60;
	};
	let photoVersion = $state(0);
	/** Filmed, not a picture: the window looks out steadily and leaves its colours alone. */
	let filmed = false;
	/** The video playing outside, once it has a frame to show. */
	let clip: HTMLVideoElement | null = null;
	/** When what is outside last changed: the new one fades up out of the page colour. */
	let swapped = 0;
	$effect(() => {
		const picked = () => photoVersion++;
		window.addEventListener('rain-photo', picked);
		return () => window.removeEventListener('rain-photo', picked);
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
	/** Fetched whole and played from memory: WebKitGTK can't stream from the app's own protocol. */
	async function film(source: Promise<Blob | null>, onReady: (video: HTMLVideoElement) => void) {
		const blob = await source;
		if (!blob) return null;
		const url = URL.createObjectURL(blob);
		const video = Object.assign(document.createElement('video'), { src: url, muted: true, loop: true, playsInline: true, preload: 'auto' });
		video.addEventListener('loadeddata', () => onReady(video), { once: true });
		return () => {
			video.pause();
			video.removeAttribute('src');
			video.load();
			URL.revokeObjectURL(url);
		};
	}
	$effect(() => {
		const view = appearance.rainView;
		void photoVersion;
		filmed = isPlace(view) || view === 'video';
		swapped = performance.now();
		let alive = true;
		const put = (img?: HTMLImageElement) => {
			if (view === 'cover') {
				fill(img, 1024, 1024);
				fogOver(192, 192, 5);
			} else {
				fill(img, 1600, 900);
				fogOver(400, 225, filmed ? 2 : 4);
			}
		};
		const picture = (src: string | null | undefined) => {
			const img = new Image();
			img.crossOrigin = 'anonymous';
			img.src = src ?? '';
			img.decode().then(
				() => alive && !clip && put(img),
				() => alive && !clip && put()
			);
		};
		let drop: (() => void) | null = null;
		if (filmed) {
			// The first frame stands in until the video plays, and for good if it can't.
			picture(isPlace(view) ? `/rain/${view}.jpg` : null);
			const source = isPlace(view) ? fetch(`/rain/${view}.webm`).then((r) => (r.ok ? r.blob() : null)) : loadOwnVideo();
			void film(source, (video) => {
				if (!alive) return;
				clip = video;
				sharp.width = video.videoWidth;
				sharp.height = video.videoHeight;
				sharp.getContext('2d')!.drawImage(video, 0, 0);
				fogOver(192, Math.round((192 * video.videoHeight) / video.videoWidth), 2);
			}).then(
				(stop) => (alive ? (drop = stop) : stop?.()),
				(e) => console.warn('rain video:', e)
			);
		} else picture(view === 'cover' ? thumb(playback.now?.thumbnail, 1200) : localStorage.getItem('rain_photo'));
		return () => {
			alive = false;
			clip = null;
			drop?.();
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
uniform sampler2D uSurf; // the water's surface, y in CSS pixels every ${STEP} across
	uniform vec2 uSize;
	uniform float uTime, uDim;
	uniform vec3 uBg, uLightColour, uTint;
	uniform float uFlash;
	uniform vec3 uLight; // x, y in CSS pixels, strength
	uniform sampler2D uBolt;
	uniform vec2 uPointer; // where the pointer is, -1..1 from the middle
	uniform float uDrift, uStorm, uSlant, uBoltGlow, uBoltX;
	uniform vec4 uBow; // the point opposite the sun, the primary bow's radius (CSS pixels), strength
	uniform float uAspect, uCalm, uRain, uDepth;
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
		// A video is looked out on from a still window; the cover breathes.
		float calm = 1.0 - uCalm * 0.75;
		float side = max(uSize.x / shape.x, uSize.y) * (1.04 + (0.08 + 0.06 * sin(uTime * 0.07)) * calm);
		vec2 drift = vec2(sin(uTime * 0.043), cos(uTime * 0.031)) * 0.025 * calm;
		return (at * uSize - uSize * 0.5) / (shape * side) + 0.5 + drift + uPointer * 0.012;
	}
	float surf(float x) {
	int last = textureSize(uSurf, 0).x - 1;
	float at = clamp(x / ${STEP}.0, 0.0, float(last));
	int i = int(at);
	return mix(texelFetch(uSurf, ivec2(i, 0), 0).r, texelFetch(uSurf, ivec2(min(i + 1, last), 0), 0).r, fract(at));
}
void main() {
		// A video stays readable through the fog; a clear day has none.
	float fog = texture(uFog, uv).a * mix(1.0, 0.45, uCalm) * uRain;
	vec4 water = texture(uWater, uv);
	vec2 px = uv * uSize;
	// Under the surface the view is bent by the waves above it and takes the water's colour.
	float top = surf(px.x);
	float deep = uDepth > 0.6 ? px.y - top : -1.0;
	float under = step(0.0, deep);
	float slope = (surf(px.x + 6.0) - surf(px.x - 6.0)) / 12.0;
	vec2 bent = under * min(1.0, deep / 24.0) * vec2(sin(px.y * 0.055 + uTime * 2.1) * 0.004 + slope * 0.03, sin(px.x * 0.031 - uTime * 1.6) * 0.004);
	vec2 sc = coverAt(uv + bent);
	float lift = mix(0.15, 0.04, uCalm);
	// No fog on the glass where water stands against it.
	fog *= 1.0 - under;
	vec3 seen = mix(texture(uSharp, sc).rgb, texture(uSoft, sc).rgb * (1.0 - lift * 1.45) + lift, fog);
	if (under > 0.5) {
		// From below, the surface is a mirror near the grazing angle: what is above hangs in it.
		vec2 up = vec2(uv.x + slope * 0.06, (2.0 * top - px.y) / uSize.y);
		seen = mix(seen, texture(uSharp, coverAt(up)).rgb, 0.45 * exp(-deep / 70.0));
		vec3 through = exp(-vec3(0.0048, 0.0019, 0.0012) * deep);
		seen = seen * through + vec3(0.015, 0.09, 0.14) * (1.0 - through);
	}
	// The sky: clouds drifting with the wind, thicker the harder it rains, lit from within by a strike.
		float cloudy = 0.0;
		vec3 cloud = vec3(0.0);
		if (uv.y < 0.62) {
			vec2 q = vec2((px.x + uDrift + uPointer.x * 18.0) / 430.0, (px.y + uPointer.y * 10.0) / 200.0);
			float n = fbm(q + 0.7 * fbm(q * 1.7 - vec2(uTime * 0.015, 0.0)));
			cloudy = smoothstep(0.5 - 0.14 * uStorm, 0.82, n + (0.3 - uv.y) * 0.45) * (1.0 - smoothstep(0.3, 0.62, uv.y));
			cloud = mix(vec3(0.72, 0.75, 0.82), vec3(0.2, 0.23, 0.31), uStorm) * (0.55 + 0.9 * n);
			cloud += uFlash * 3.0 * n * exp(-abs(uv.x - uBoltX) * 3.0);
			cloudy *= (0.5 + 0.3 * uStorm) * uRain;
			// A filmed sky has its own.
			cloudy *= (1.0 - uCalm) * (1.0 - under);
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
		const textures = ['uSharp', 'uSoft', 'uFog', 'uWater', 'uBolt', 'uSurf'].map((name, unit) => {
			const texture = gl.createTexture()!;
			gl.activeTexture(gl.TEXTURE0 + unit);
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
			gl.uniform1i(gl.getUniformLocation(program, name), unit);
			return texture;
		});
		// Floats can't be filtered; the shader reads them one by one.
		gl.activeTexture(gl.TEXTURE5);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
		const uploadSurface = (heights: Float32Array) => {
			gl.activeTexture(gl.TEXTURE5);
			gl.bindTexture(gl.TEXTURE_2D, textures[5]);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.R32F, heights.length, 1, 0, gl.RED, gl.FLOAT, heights);
		};
		const upload = (unit: number, source: TexImageSource) => {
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
			calm: at('uCalm'),
			rain: at('uRain'),
			depth: at('uDepth')
		};
		return { gl, upload, uploadSurface, uniforms };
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
		void generation;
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
		const { gl, upload, uploadSurface, uniforms } = context;
		contexts.add(gl);
		// Above the view's own content, so water can sit on it. Clicks pass through.
		const pond = wet ? makeWater(wet) : null;
		if (pond) room.appendChild(wet!);
		const water2 = pond ? wet!.getContext('webgl2') : null;
		if (water2) contexts.add(water2);
		room.appendChild(top);
		const floating = submerger(room);
		let stale = true;
		const touched = () => {
			stale = true;
			floating.touch();
		};
		// Not `style`: the floating itself writes that every frame.
		const changes = new MutationObserver(touched);
		changes.observe(room, {
			subtree: true,
			childList: true,
			characterData: true,
			attributes: true,
			attributeFilter: ['class', 'hidden', 'open', 'src', 'data-singing', 'data-state', 'aria-expanded']
		});
		const sizes = new ResizeObserver(touched);
		sizes.observe(room);
		// A button that eases `translate` ends a transition every time the water moves it: not a change.
		let pageScrolledAt = -1e9;
		let sought = 0;
		const moved = (e: Event) => {
			if (e instanceof TransitionEvent && (e.propertyName === 'translate' || e.propertyName === 'rotate')) return;
			if (e.type === 'scroll') pageScrolledAt = performance.now();
			touched();
		};
		const MOVES = ['scroll', 'transitionend', 'animationend'] as const;
		for (const name of MOVES) window.addEventListener(name, moved, { capture: true, passive: true });
		const swell = newSwell();
		let ticked = 0;
		let surface = new Float32Array(2);
		let bubbles: Bubble[] = [];
		let sunk: Sunk[] = [];
		const surfaceAt = (x: number) => {
			const at = Math.min(surface.length - 1, Math.max(0, x / STEP));
			const i = Math.floor(at);
			return surface[i] + (surface[Math.min(surface.length - 1, i + 1)] - surface[i]) * (at - i);
		};
		const tiny = canvasOf(96, 54);
		const tinyInk = tiny.getContext('2d')!;
		const tinier = canvasOf(48, 27);
		const tinierInk = tinier.getContext('2d')!;
		let shownAt = -1;
		let blurred = 0;
		/** The video's frame, sharp every time and fogged over a few times a second. */
		function frameOfVideo(now: number) {
			if (!clip || clip.readyState < 2 || clip.currentTime === shownAt) return;
			shownAt = clip.currentTime;
			upload(0, clip);
			if (now - blurred < 100) return;
			blurred = now;
			const tall = Math.round((tiny.width * clip.videoHeight) / clip.videoWidth);
			if (tiny.height !== tall) {
				tiny.height = tall;
				tinier.height = Math.ceil(tall / 2);
			}
			// Halved and drawn back up: blurred by the scaling itself, without leaving the GPU. Reading
			// the frame back to blur it in script took a quarter of the rain's whole script time.
			tinyInk.drawImage(clip, 0, 0, tiny.width, tiny.height);
			tinierInk.drawImage(tiny, 0, 0, tinier.width, tinier.height);
			tinyInk.drawImage(tinier, 0, 0, tiny.width, tiny.height);
			upload(1, tiny);
		}
		/** Where the water lies this frame, and what is in it. */
		function flow(dt: number, storm: number) {
			const n = Math.ceil(W / STEP) + 1;
			if (surface.length !== n) surface = new Float32Array(n);
			const depth = dry() ? 0 : rain.depth;
			stepSwell(swell, clock - ticked, depth);
			ticked = clock;
			for (let i = 0; i < n; i++) {
				const x = i * STEP;
				surface[i] = depth > 0.6 ? H - Math.max(0, depth + heightAt(rain.pool, x) + swellAt(x, swell, depth, storm)) : H + 20;
			}
			if (depth <= LIMITS.depth) {
				floating.release();
				sunk = [];
				bubbles = [];
				return;
			}
			sunk = floating.step(frame, surfaceAt, H - depth, dt, scale < 1);
			// Air comes off what has gone under, and up from the floor now and then.
			if (bubbles.length < 40 && Math.random() < dt * (2 + sunk.length * 0.35)) {
				const from = sunk.length && Math.random() < 0.75 ? sunk[Math.floor(Math.random() * sunk.length)] : { x: 0, y: H - 6, w: W };
				bubbles.push({ x: from.x + Math.random() * from.w, y: from.y, r: 1.5 + Math.random() ** 2 * 4, phase: Math.random() * 7 });
			}
			bubbles = stepBubbles(bubbles, dt, (x) => surfaceAt(x) + 3).filter((b) => {
				const gone = b.y - b.r - surfaceAt(b.x) < 6;
				if (gone && Math.random() < 0.3) poke(rain.pool, b.x, 6);
				return !gone;
			});
		}

		const fog = canvasOf(2);
		const water = canvasOf(2);
		const specks = canvasOf(2); // the drops too small to matter to the simulation
		const sprite = dropSprite();
		const bead = beadSprite();
		const sky = canvasOf(2); // the bolt, at half size: it is soft anyway
		const skyInk = sky.getContext('2d')!;
		const fogInk = fog.getContext('2d')!;
		const waterInk = water.getContext('2d')!;
		const speckInk = specks.getContext('2d')!;
		let W = 0;
		let H = 0;
		let frame = el!.getBoundingClientRect();
		let uploaded = -1;
		const colours = new Map<string, [number, number, number]>();
		const colourOf = (c: string) => {
			let out = colours.get(c);
			if (!out) colours.set(c, (out = rgb(c)));
			return out;
		};
		let bg = colourOf(getComputedStyle(el!).getPropertyValue('--background') || '#000');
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

		/** The new song's name, traced into the fog like a finger on a window, left to right. In the
		 *  handwriting the app ships, so it is the same hand on Windows and Linux. A canvas does not
		 *  fetch a font by itself. */
		const HAND = '"Caveat Variable", cursive';
		void document.fonts.load(`600 40px ${HAND}`);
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
			fogInk.font = `italic 600 ${size}px ${HAND}`;
			fogInk.textAlign = 'center';
			fogInk.lineCap = fogInk.lineJoin = 'round';
			fogInk.lineWidth = size * 0.05;
			fogInk.strokeStyle = fogInk.fillStyle = 'rgba(0,0,0,0.9)';
			fogInk.strokeText(title, fog.width / 2, fog.height * 0.17);
			fogInk.fillText(title, fog.width / 2, fog.height * 0.17);
			fogInk.restore();
		}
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
			if (dry()) return;
			if (rain.depth > LIMITS.depth && y > H - rain.depth) drain(rain);
			else if (appearance.rainLightning) strike(performance.now(), x / W);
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
			sound?.thunder(0.5 + (1 - near) * 2, near);
		}

		/** The solids, and the word being sung with the colour its effect gives off. */
		function look() {
			frame = el!.getBoundingClientRect();
			solids = solidsIn(room, frame);
			seek();
		}

		/** The word being sung alone: one box to read, where `look` reads every one on the page. */
		function seek() {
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
				lightColour = colourOf(getComputedStyle(glowing ? document.documentElement : sung).getPropertyValue(glowing ? '--primary' : 'color'));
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
			// The whole page is measured often only while it scrolls; a change otherwise waits a moment,
			// and a still page is only checked now and then. A slow machine measures half as often.
			// The sung word is followed on its own, so it is never late.
			const wait = now - pageScrolledAt < 200 ? 30 : stale ? (word ? 120 : 160) : word ? 240 : 600;
			if (now - looked > wait * (scale < 1 ? 2 : 1)) {
				looked = sought = now;
				stale = false;
				look();
			} else if (now - sought > 60) {
				sought = now;
				seek();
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
					fogInk.fillRect(0, 0, fog.width, fog.height);
				}
				setSolids(rain, around(), dt);
				// Gusts, stronger in a downpour.
				const wind = (Math.sin(clock * 0.37) + Math.sin(clock * 0.11)) * (30 + pour * 90);
				step(rain, dt * speed, { w: W, h: H, pour: amount, size, wind, fill: level(), surface: rain.depth > 0.6 ? surfaceAt : undefined });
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

			flow(dt, Math.min(1, amount));
			pond?.draw({ w: W, h: H, time: clock, depth: dry() ? 0 : rain.depth, surface, bubbles });
			uploadSurface(surface);
			if (uploaded !== coverVersion) {
				uploaded = coverVersion;
				upload(0, sharp);
				upload(1, soft);
				shownAt = -1;
				bg = colourOf(getComputedStyle(el!).getPropertyValue('--background') || '#000');
			}
			frameOfVideo(now);
			upload(2, fog);
			upload(3, water);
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
			// Text has to stay readable over whatever is outside.
			const rest = veil(filmed, pages, bg[0] * 0.2126 + bg[1] * 0.7152 + bg[2] * 0.0722 > 0.5);
			const span = motionMs(480);
			const shown = span ? Math.min(1, Math.max(0, (now - swapped) / span)) : 1;
			gl.uniform1f(uniforms.dim, rest + (1 - rest) * (1 - shown) ** 3);
			gl.uniform1f(uniforms.aspect, clip ? clip.videoWidth / clip.videoHeight : sharp.width / sharp.height);
			gl.uniform1f(uniforms.calm, filmed ? 1 : 0);
			gl.uniform1f(uniforms.rain, dry() ? 0 : 1);
			gl.uniform1f(uniforms.depth, dry() ? 0 : rain.depth);
			gl.uniform3f(uniforms.bg, ...bg);
			gl.uniform3f(uniforms.light, light.x, light.y, light.k);
			gl.uniform3f(uniforms.lightColour, ...lightColour);
			const hour = hourNow();
			const timed = appearance.rainClock && !filmed;
			gl.uniform3f(uniforms.tint, ...(timed ? hourTint(hour) : ([1, 1, 1] as [number, number, number])));
			// Low sun behind the viewer and the rain easing: a bow, where the sun's height puts it.
			const bow = timed && !dry() ? rainbow(hour, pour) : null;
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
			// The puddle along the floor, where the water can't have a canvas of its own.
			if (!pond && rain.depth > 0.6) {
				const body = c.createLinearGradient(0, H - rain.depth - 3, 0, H);
				body.addColorStop(0, 'rgba(185,212,245,0.17)');
				body.addColorStop(1, 'rgba(120,155,200,0.06)');
				c.fillStyle = body;
				c.beginPath();
				c.moveTo(0, H);
				for (let x = 0; x <= W + 4; x += 4) c.lineTo(x, surfaceAt(x));
				c.lineTo(W, H);
				c.fill();
				c.strokeStyle = 'rgba(232,243,255,0.24)';
				c.lineWidth = 1;
				c.beginPath();
				for (let x = 0; x <= W + 4; x += 4) c.lineTo(x, surfaceAt(x));
				c.stroke();
			}
			c.lineWidth = 1;
			for (const r of rain.ripples) {
				c.strokeStyle = `rgba(225,238,255,${0.45 * (1 - r.age / 0.6)})`;
				c.beginPath();
				c.ellipse(r.x, r.pool && rain.depth > 0.6 ? surfaceAt(r.x) : r.y, 3 + r.age * 46, 1 + r.age * 12, 0, 0, Math.PI * 2);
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
				// A hanging drop draws out as it nears the weight that will part it.
				if (b.under) {
					const heavy = 1.2 + Math.min(0.6, Math.max(0, b.r - 2.8) * 0.45);
					stamp(x, y + b.r * heavy * 0.46, b.r, b.r * heavy);
				}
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

		// Set while the rain is moving: the loop's next frame, still waiting.
		let raining: (() => void) | undefined;
		// Sleeps between pictures, and longer while nothing is on screen to draw.
		function loop(now: number) {
			if (document.hidden || !view.visible) {
				sound?.level(0);
				clip?.pause();
				raining = frameAfter(250, loop);
				return;
			}
			raining = frameAfter(1000 / appearance.rainFps, loop);
			if (clip?.paused) void clip.play().catch(() => {});
			paint(now);
		}
		// The frames stop while the window is hidden, so the sound has to be stopped from here.
		hush = () => {
			sound?.level(0);
			clip?.pause();
		};
		const veiled = () => document.hidden && hush();
		document.addEventListener('visibilitychange', veiled);
		const gone3d = (e: Event) => {
			e.preventDefault();
			lost = true;
		};
		const back = () => {
			lost = false;
			generation++;
		};
		el.addEventListener('webglcontextlost', gone3d);
		el.addEventListener('webglcontextrestored', back);
		// The water's own canvas has a context of its own to get back.
		const sheet = wet;
		const keep = (e: Event) => e.preventDefault();
		sheet?.addEventListener('webglcontextlost', keep);
		sheet?.addEventListener('webglcontextrestored', back);
		let still: ReturnType<typeof setTimeout> | undefined;
		// Untracked: a moved slider changes the weather, it doesn't start the scene over.
		untrack(warm);
		if (motionMs(1) && appearance.motion === 'full') raining = frameAfter(0, loop);
		// One picture, once the cover has had a moment to load.
		else {
			// No loop to notice a change of view: start over when one is made.
			void [appearance.rainView, appearance.rainFall, coverVersion];
			still = setTimeout(() => paint(performance.now()), 600);
		}
		// Nor a change of size, which would leave the still picture stretched.
		const again = new ResizeObserver(() => {
			if (raining) return;
			clearTimeout(still);
			still = setTimeout(() => paint(performance.now()), 600);
		});
		again.observe(el);
		return () => {
			raining?.();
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
			hush = () => {};
			changes.disconnect();
			sizes.disconnect();
			again.disconnect();
			for (const name of MOVES) window.removeEventListener(name, moved, { capture: true });
			document.removeEventListener('visibilitychange', veiled);
			el.removeEventListener('webglcontextlost', gone3d);
			el.removeEventListener('webglcontextrestored', back);
			sheet?.removeEventListener('webglcontextlost', keep);
			sheet?.removeEventListener('webglcontextrestored', back);
			floating.release();
			wet?.remove();
			top.remove();
		};
	});
</script>

<div class="absolute inset-0">
	{#if broken || lost}
		<!-- No WebGL2 here, or none for now: the cover alone. -->
		<img src={thumb(playback.now?.thumbnail, 1200)} alt="" class="absolute inset-0 h-full w-full object-cover opacity-45" />
	{/if}
	{#if !broken}
		<!-- The canvases stay through a lost context: it is restored on the same element. -->
		<canvas bind:this={glass} class="absolute inset-0 h-full w-full"></canvas>
		<canvas bind:this={wet} class="pointer-events-none absolute inset-0 z-30 h-full w-full" aria-hidden="true"></canvas>
		<canvas bind:this={front} class="pointer-events-none absolute inset-0 z-30 h-full w-full" aria-hidden="true"></canvas>
	{/if}
</div>
