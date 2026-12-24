<script lang="ts">
	// The "rain" background: the cover behind a fogged window, moving slowly, with drops that bend it
	// (WebGL2), and rain in front that breaks on the covers, buttons and lyrics of this view (a 2D
	// canvas above them). The pointer wipes the fog away, and so does the word being sung.
	import { playback } from '$lib/player.svelte';
	import { view } from '$lib/video.svelte';
	import { appearance, motionMs } from '$lib/theme.svelte';
	import { newRain, setSolids, step, kick, topAt, bottomAt, boxBlur, RUNS, type Solid } from '$lib/rain';
	import { fit, newSceneState } from '$lib/scenes';
	import { subscribeSpectrum } from '$lib/spectrum.svelte';
	import { thumb } from '$lib/thumb';
	import { flashAt, govern, hourTint, newGovernor, newStorm, rainGain, strikes } from '$lib/rainmood';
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

	// The cover, sharp and blurred, made once a track.
	const SHARP = 1024;
	const SOFT = 192;
	const sharp = canvasOf(SHARP);
	const soft = canvasOf(SOFT);
	let coverVersion = $state(0);
	$effect(() => {
		const url = thumb(playback.now?.thumbnail, 1200);
		let alive = true;
		function put(img?: HTMLImageElement) {
			const to = sharp.getContext('2d')!;
			to.fillStyle = '#1b2430';
			to.fillRect(0, 0, SHARP, SHARP);
			if (img) {
				const side = Math.min(img.naturalWidth, img.naturalHeight);
				to.drawImage(img, (img.naturalWidth - side) / 2, (img.naturalHeight - side) / 2, side, side, 0, 0, SHARP, SHARP);
			}
			const small = soft.getContext('2d', { willReadFrequently: true })!;
			small.drawImage(sharp, 0, 0, SOFT, SOFT);
			const pixels = small.getImageData(0, 0, SOFT, SOFT);
			boxBlur(pixels.data, SOFT, 5);
			small.putImageData(pixels, 0, 0);
			coverVersion++;
		}
		const img = new Image();
		img.crossOrigin = 'anonymous';
		img.src = url ?? '';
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
	vec2 coverAt(vec2 at) {
		// The square cover over the window, drifting and breathing.
		float side = max(uSize.x, uSize.y) * (1.12 + 0.06 * sin(uTime * 0.07));
		vec2 drift = vec2(sin(uTime * 0.043), cos(uTime * 0.031)) * 0.025;
		return (at * uSize - uSize * 0.5) / side + 0.5 + drift;
	}
	void main() {
		float fog = texture(uFog, uv).a;
		vec4 water = texture(uWater, uv);
		vec3 seen = mix(texture(uSharp, coverAt(uv)).rgb, texture(uSoft, coverAt(uv)).rgb * 0.82 + 0.09, fog);
		float wet = smoothstep(0.25, 0.6, water.a);
		if (wet > 0.0) {
			vec2 lean = water.rg * 2.0 - 1.0;
			// A drop is a little lens: what is behind it shows upside down and sharp.
			vec3 lens = texture(uSharp, coverAt(uv - lean * 0.09)).rgb;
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
		const textures = ['uSharp', 'uSoft', 'uFog', 'uWater'].map((name, unit) => {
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
			flash: at('uFlash')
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

	/** What rain can land on in this view. */
	const SOLID = '[data-line], img, button, h1, h2, input[type="range"], [role="slider"], .tabular-nums';
	/** The shape of a piece of text, read by painting it: water lies on the letters, not on their box. */
	const inks = new Map<string, Solid['ink']>();
	const scratch = canvasOf(2);
	function inkOf(el: HTMLElement, box: DOMRect, text: string, scale: number): Solid['ink'] {
		const w = Math.ceil(box.width);
		const h = Math.ceil(box.height);
		if (!text || w < 2 || h < 2 || w > 900 || h > 140) return undefined;
		const style = getComputedStyle(el);
		const font = `${style.fontStyle} ${style.fontWeight} ${(parseFloat(style.fontSize) * scale).toFixed(1)}px ${style.fontFamily}`;
		const key = `${font}|${w}x${h}|${text}`;
		let ink = inks.get(key);
		if (ink) return ink;
		if (inks.size > 600) inks.clear();
		scratch.width = w;
		scratch.height = h;
		const ctx = scratch.getContext('2d', { willReadFrequently: true })!;
		ctx.font = font;
		const m = ctx.measureText(text);
		ctx.fillText(text, 0, (h - m.fontBoundingBoxAscent - m.fontBoundingBoxDescent) / 2 + m.fontBoundingBoxAscent, w);
		const data = ctx.getImageData(0, 0, w, h).data;
		const top = new Int16Array(w).fill(-1);
		const bottom = new Int16Array(w).fill(-1);
		for (let x = 0; x < w; x++)
			for (let y = 0; y < h; y++)
				if (data[(y * w + x) * 4 + 3] > 110) {
					if (top[x] < 0) top[x] = y;
					bottom[x] = y;
				}
		inks.set(key, (ink = { top, bottom }));
		return ink;
	}

	function solidsIn(room: HTMLElement, frame: DOMRect): Solid[] {
		const out: Solid[] = [];
		const range = document.createRange();
		for (const el of room.querySelectorAll<HTMLElement>(SOLID)) {
			// Faded away with theater's idle controls, or never shown.
			if (el.checkVisibility && !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
			const clip = el.closest('.overflow-y-auto')?.getBoundingClientRect();
			const line = el.hasAttribute('data-line');
			const put = (key: unknown, box: DOMRect, round: number, ink?: Solid['ink']) => {
				if (box.width < 8 || box.height < 8 || box.width * box.height > frame.width * frame.height * 0.45) return;
				if (clip && (box.top < clip.top || box.bottom > clip.bottom)) return;
				if (box.bottom < frame.top || box.top > frame.bottom) return;
				// A line of text is inked in the middle of its box, not from its top edge.
				const [pad, h] = line && !ink ? [box.height * 0.2, box.height * 0.62] : [0, box.height];
				out.push({ key, x: box.left - frame.left, y: box.top - frame.top + pad, w: box.width, h, round, ink });
			};
			if (!line) {
				const style = getComputedStyle(el).borderTopLeftRadius;
				const box = el.getBoundingClientRect();
				// Bare text (a title, a time) is shaped like its letters; a box stays a box.
				const bare = el.matches('h1, h2, .tabular-nums') && !el.firstElementChild;
				put(el, box, style.endsWith('%') ? (parseFloat(style) / 100) * box.width : parseFloat(style) || 0, bare ? inkOf(el, box, el.textContent!.trim(), 1) : undefined);
				continue;
			}
			// Word by word, whatever the markup: rain falls through the spaces and lies on each word's
			// own letters. Lines away from the sung one are scaled down; the box says by how much.
			const scale = el.offsetWidth ? el.getBoundingClientRect().width / el.offsetWidth : 1;
			const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
			let n = 0;
			for (let node = walk.nextNode(); node; node = walk.nextNode()) {
				const holder = node.parentElement!;
				// A held note's halo repeats the same letters.
				if (holder.closest('[aria-hidden="true"]')) continue;
				for (const m of node.textContent!.matchAll(/\S+/g)) {
					range.setStart(node, m.index);
					range.setEnd(node, m.index + m[0].length);
					const box = range.getBoundingClientRect();
					put(`${el.dataset.line}:${n++}`, box, 6, inkOf(holder, box, m[0], scale));
				}
			}
		}
		return out;
	}

	/** Music bars made of water along the floor: they rise with their notes and toss what lands. */
	const BARS = 40;
	const bars = new Array<number>(BARS).fill(0);
	const barKeys = bars.map((_, i) => `bar${i}`);
	function barsIn(W: number, H: number, notes: number[] | null, dt: number): Solid[] {
		const wide = W / BARS;
		return bars.map((was, i) => {
			const loud = notes ? notes[Math.floor((i / BARS) * notes.length)] : 0;
			// Quick up, slow down, as water would.
			bars[i] = was + (loud - was) * Math.min(1, dt * (loud > was ? 14 : 4));
			const h = 4 + bars[i] ** 2 * H * 0.1;
			return { key: barKeys[i], x: i * wide + wide * 0.18, y: H - h, w: wide * 0.64, h, round: wide * 0.32 };
		});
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
		const governor = newGovernor();
		let scale = 1;
		// Made on first use, and only when the user turns the rain's volume up.
		let sound: RainSound | undefined;
		let audio: AudioContext | undefined;
		const wake = () => void audio?.resume();
		window.addEventListener('pointerdown', wake);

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
		let notes: number[] | null = null;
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
		let from: [number, number] | null = null;
		function pointer(e: PointerEvent) {
			const to: [number, number] = [e.clientX - frame.left, e.clientY - frame.top];
			const [x0, y0] = from ?? to;
			const steps = Math.min(30, Math.ceil(Math.hypot(to[0] - x0, to[1] - y0) / 12) || 1);
			for (let i = 1; i <= steps; i++)
				wipe(x0 + ((to[0] - x0) * i) / steps, y0 + ((to[1] - y0) * i) / steps, 46, 0.55);
			from = to;
		}
		window.addEventListener('pointermove', pointer, { passive: true });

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
				if (word && sung !== struck && sung.hasAttribute('data-singing')) {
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
			notes = live && db ? fit(db, loudness) : null;
			const loud = notes ? Math.min(1, Math.max(0, (notes.reduce((a, b) => a + b, 0) / notes.length - 0.25) * 2.2)) : 0.15;
			pour += (loud - pour) * Math.min(1, dt / 2);
			const amount = downpour(pour);
			const size = 0.6 + (appearance.sceneSize / 100) * 0.8;
			setSolids(rain, appearance.rainBars && !pages ? [...solids, ...barsIn(W, H, notes, dt)] : solids, dt);
			// Gusts, stronger in a downpour.
			const wind = (Math.sin(clock * 0.37) + Math.sin(clock * 0.11)) * (30 + pour * 90);
			step(rain, dt * speed, { w: W, h: H, pour: amount, size, wind });
			slant = wind;

			if (appearance.rainLightning && live && strikes(storm, loud, dt)) {
				struckAt = now;
				sound?.thunder();
			}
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
			for (const d of rain.glass) if (d.vy) wipe(d.x, d.y, d.r * 1.4, 0.9);

			waterInk.clearRect(0, 0, W, H);
			waterInk.drawImage(specks, 0, 0);
			for (const d of rain.glass) {
				// A running drop draws out into a tear.
				const tall = d.r * (1 + Math.min(0.6, d.vy / 500)) * (d.r >= RUNS * size ? 1.1 : 1);
				waterInk.drawImage(sprite, d.x - d.r, d.y - tall, d.r * 2, tall * 2);
			}
			paintFront();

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
			gl.uniform2f(uniforms.size, W, H);
			gl.uniform1f(uniforms.time, clock);
			// Text has to stay readable over whatever the cover is.
			gl.uniform1f(uniforms.dim, pages ? 0.68 : 0.46);
			gl.uniform3f(uniforms.bg, ...bg);
			gl.uniform3f(uniforms.light, light.x, light.y, light.k);
			gl.uniform3f(uniforms.lightColour, ...lightColour);
			const clockNow = new Date();
			gl.uniform3f(uniforms.tint, ...(appearance.rainClock ? hourTint(clockNow.getHours() + clockNow.getMinutes() / 60) : ([1, 1, 1] as [number, number, number])));
			gl.uniform1f(uniforms.flash, flashAt((now - struckAt) / 1000));
			gl.drawArrays(gl.TRIANGLES, 0, 3);
		}

		/** A bead standing on something: its shadow, its body, its glint. */
		function bead(x: number, y: number, r: number, under: boolean) {
			const c = ink!;
			// Pressed against the surface, overlapping it, so it reads as touching.
			const cy = under ? y + r * 0.45 : y - r * 0.25;
			c.fillStyle = 'rgba(0,0,0,0.28)';
			c.beginPath();
			c.ellipse(x + 0.8, cy + 1.2, r * 1.05, r * (under ? 1.15 : 0.8), 0, 0, Math.PI * 2);
			c.fill();
			c.fillStyle = 'rgba(205,225,245,0.34)';
			c.beginPath();
			c.ellipse(x, cy, r, r * (under ? 1.15 : 0.75), 0, 0, Math.PI * 2);
			c.fill();
			c.fillStyle = 'rgba(255,255,255,0.85)';
			c.beginPath();
			c.arc(x - r * 0.3, cy - r * 0.28, Math.max(0.6, r * 0.22), 0, Math.PI * 2);
			c.fill();
		}

		function paintFront() {
			const c = ink!;
			c.clearRect(0, 0, W, H);
			c.lineCap = 'round';
			c.strokeStyle = 'rgba(215,230,250,0.3)';
			for (const d of rain.falling) {
				c.lineWidth = d.r * 0.75;
				c.beginPath();
				c.moveTo(d.x, d.y);
				const long = Math.max(-34, Math.min(34, d.vy * 0.03));
				c.lineTo(d.x - (slant * long) / Math.max(400, Math.abs(d.vy)), d.y - long);
				c.stroke();
			}
			// The bars, as standing water with a lit edge.
			if (appearance.rainBars && !pages) {
				for (const key of barKeys) {
					const s = rain.solids.get(key);
					if (!s) continue;
					c.fillStyle = 'rgba(190,215,245,0.13)';
					c.beginPath();
					c.roundRect(s.x, s.y, s.w, s.h + s.w, s.w / 2);
					c.fill();
					c.fillStyle = 'rgba(255,255,255,0.5)';
					c.fillRect(s.x + s.w * 0.25, s.y + 1, s.w * 0.3, 1.2);
				}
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
				const y = b.under ? bottomAt(s, s.x + b.at) : topAt(s, s.x + b.at);
				if (Number.isFinite(y)) bead(s.x + b.at, y, b.r, b.under);
			}
			// Droplets clinging to the face of the letters: dark at the rim so they show on white.
			for (const s of rain.solids.values()) {
				if (!s.ink) continue;
				for (let i = 0; i < s.w / 24; i++) {
					// Fixed places for a given word, so they don't swarm.
					const n = Math.abs(Math.sin((i + 1) * 91.7 + s.w * 3.1) * 43758.5) % 1;
					const x = Math.min(s.w - 1, Math.floor(i * 24 + n * 20));
					const from = s.ink.top[x];
					if (from < 0) continue;
					const y = s.y + from + ((n * 7.3) % 1) * (s.ink.bottom[x] - from);
					const r = 1.4 + ((n * 13.7) % 1) * 1.6;
					c.fillStyle = 'rgba(25,40,65,0.72)';
					c.beginPath();
					c.arc(s.x + x, y, r, 0, Math.PI * 2);
					c.fill();
					c.fillStyle = 'rgba(210,230,255,0.55)';
					c.beginPath();
					c.arc(s.x + x, y + r * 0.3, r * 0.6, 0, Math.PI * 2);
					c.fill();
					c.fillStyle = '#fff';
					c.fillRect(s.x + x - r * 0.5, y - r * 0.5, 1, 1);
				}
			}
			c.fillStyle = 'rgba(225,238,255,0.75)';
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
		warm();
		if (motionMs(1) && appearance.motion === 'full') raf = requestAnimationFrame(loop);
		// One picture, once the cover has had a moment to load.
		else still = setTimeout(() => paint(performance.now()), 600);
		return () => {
			cancelAnimationFrame(raf);
			clearTimeout(still);
			window.removeEventListener('pointermove', pointer);
			window.removeEventListener('pointerdown', wake);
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
