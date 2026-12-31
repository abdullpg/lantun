// The hall behind `lorong.ts`: a gallery walked down on a wet night, drawn by one full-screen WebGL
// shader with derived PBR micro-normals, Fresnel wet asphalt reflections, and lightweight 1-pass
// volumetric gallery light cones. One shared canvas avoids leaking WebGL contexts.
import { webglOn } from '../../api/system.ts';

export type Hall = {
	canvas: HTMLCanvasElement;
	/** Hang the cover at `url`; `then` once it is on the walls (dipanggil langsung jika sudah terpasang). */
	hang(url: string, then: () => void): void;
	draw(travel: number, turn: number, dt?: number, bloom?: number): void;
	lost(): boolean;
};

/** World units from one picture to the next. */
export const BAY = 3;

const VERTEX = 'attribute vec2 at; void main() { gl_Position = vec4(at, 0.0, 1.0); }';
const FRAGMENT = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 size;
uniform float z;
uniform float turn;
uniform float bloom;
uniform sampler2D art;
uniform sampler2D wallTex;
uniform sampler2D floorTex;

float rand(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * 0.1031);
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.x + p3.y) * p3.z);
}

// Derived PBR wall shading: plaster micro-normal + wood bevel specular + analytic volumetric cone.
vec3 wall(float side, float along, float y, bool reflectPass) {
	float at = (along + (side > 0.0 ? ${(BAY / 2).toFixed(1)} : 0.0)) / ${BAY.toFixed(1)};
	float bay = floor(at);
	vec2 from = vec2((at - bay - 0.5) * ${BAY.toFixed(1)}, y - 0.2);
	vec2 wuv = vec2(along, y) * 0.5;
	float grain = texture2D(wallTex, wuv).r;
	float lamp = exp(-from.x * from.x * 0.9 - (y - 1.3) * (y - 1.3) * 0.55);
	float glow = 1.0 + bloom * 0.42;

	float wDiff = 1.0;
	float wSpec = 0.0;
	if (!reflectPass) {
		float gx = texture2D(wallTex, wuv + vec2(0.014, 0.0)).r;
		float gy = texture2D(wallTex, wuv + vec2(0.0, 0.014)).r;
		vec3 wn = normalize(vec3((grain - gx) * 2.4, (grain - gy) * 2.4, 1.0));
		vec3 wl = normalize(vec3(-from.x, 1.41 - y, 0.72));
		wDiff = 0.64 + 0.36 * max(dot(wn, wl), 0.0);
		vec3 wh = normalize(wl + vec3(0.0, 0.0, 1.0));
		wSpec = pow(max(dot(wn, wh), 0.0), 16.0) * 0.14 * lamp;
	}

	vec3 col = vec3(0.064, 0.06, 0.052) * (0.55 + grain * 0.9) * wDiff
		+ vec3(1.0, 0.84, 0.62) * (lamp * 0.2 + wSpec) * glow;
	float edge = max(abs(from.x), abs(from.y));
	float thrown = smoothstep(0.98, 1.06, edge) * (1.0 - smoothstep(1.06, 1.34, edge));
	col *= 1.0 - thrown * 0.36 * (0.3 + lamp);
	if (edge < 0.98) {
		if (edge < 0.86) {
			vec2 seed = vec2(bay, side);
			float near = mix(0.74, 1.0, step(0.42, rand(seed)));
			vec2 corner = vec2((1.0 - near) * 0.5);
			vec2 uv = vec2(-side * from.x, from.y) / 1.72 + 0.5;
			// Glossy protective museum glass subtle specular sheen over artwork.
			float glassGlint = exp(-pow(from.x * 1.4 + (y - 0.7) * 0.8, 2.0) * 2.2) * 0.07 * lamp;
			col = texture2D(art, corner + uv * near).rgb * (0.52 + lamp * 0.98 * (1.0 + bloom * 0.16)) + vec3(1.0, 0.92, 0.8) * glassGlint;
		} else {
			float bevel = clamp(0.5 + (from.y - from.x * 0.3) / 2.2, 0.0, 1.0);
			float rim = smoothstep(0.86, 0.872, edge) * (1.0 - smoothstep(0.88, 0.9, edge));
			vec3 wood = vec3(0.14, 0.11, 0.085) * (0.6 + grain * 0.5);
			col = wood * (0.5 + lamp * 0.9) * (0.55 + bevel * 0.75) + vec3(1.0, 0.86, 0.66) * rim * lamp * 0.36 * glow;
		}
	}
	float bar = step(abs(from.x), 0.3) * step(1.4, y) * step(y, 1.47);
	float tube = step(abs(from.x), 0.26) * step(1.385, y) * step(y, 1.405);
	col = mix(col, vec3(0.02, 0.02, 0.025), bar);
	col += vec3(1.0, 0.88, 0.7) * tube * (1.1 + bloom * 0.35);
	float halo = exp(-from.x * from.x * 2.8 - (y - 1.41) * (y - 1.41) * 13.0);
	float wash = exp(-from.x * from.x * 0.75 - (1.41 - y) * (1.41 - y) * 1.5) * (1.0 - step(1.41, y));
	// Lightweight 1-pass volumetric light cone falling from overhead picture fixture.
	float dyCone = max(0.0, 1.41 - y);
	float coneSpread = 0.34 + dyCone * 0.44;
	float cone = exp(-pow(from.x / coneSpread, 2.0) * 1.35) * exp(-dyCone * 0.9) * smoothstep(1.44, 1.35, y);
	col += vec3(1.0, 0.86, 0.64) * (halo * 0.34 + wash * 0.08 + cone * 0.13) * glow;
	return col;
}

void main() {
	vec2 p = (gl_FragCoord.xy - size * 0.5) / (size.y * 0.36);
	vec3 d = vec3(p, 1.0);
	float ct = cos(turn), st = sin(turn);
	d.xz = mat2(ct, st, -st, ct) * d.xz;
	float side = d.x < 0.0 ? -1.0 : 1.0;
	float tx = 2.4 / max(abs(d.x), 0.001);
	float y = d.y * tx;
	float depth = d.z * tx;
	vec3 col;
	if (y < -1.0) {
		float ty = -1.0 / d.y;
		vec2 on = vec2(d.x * ty, d.z * ty + z);
		vec2 fuv = on * 0.35;
		vec3 ground = texture2D(floorTex, fuv).rgb;
		float grit = dot(ground, vec3(0.3333));
		float gx = dot(texture2D(floorTex, fuv + vec2(0.012, 0.0)).rgb, vec3(0.3333));
		float gy = dot(texture2D(floorTex, fuv + vec2(0.0, 0.012)).rgb, vec3(0.3333));
		float ripple = sin(on.y * 9.0 + sin(on.x * 6.0) * 2.0) * sin(on.x * 7.0 + on.y * 2.3);
		float film = smoothstep(-0.3, 0.6, sin(on.x * 1.7 + 1.3) * sin(on.y * 0.9) + sin(on.y * 2.1 - on.x) * 0.4);
		float puddle = film * (0.45 + 0.55 * smoothstep(0.45, 0.12, grit));
		// Derived PBR wet roughness + Fresnel specular reflection.
		float rough = mix(0.72, 0.08, puddle);
		vec3 fn = normalize(vec3((grit - gx) * 3.2 * rough, 1.0, (grit - gy) * 3.2 * rough));
		vec3 viewDir = normalize(-d);
		float fresnel = 0.18 + 0.82 * pow(1.0 - max(dot(fn, viewDir), 0.0), 3.0);
		vec3 ceilDir = normalize(vec3(-on.x * 0.28, 2.2, 0.55));
		float specPow = mix(10.0, 56.0, puddle);
		float fSpec = pow(max(dot(fn, normalize(ceilDir + viewDir)), 0.0), specPow) * mix(0.05, 0.42, puddle) * (1.0 + bloom * 0.3);
		vec3 back = wall(side, depth + z + ripple * 0.05, -2.0 - y + ripple * 0.11 * (1.0 - puddle), true);
		col = vec3(0.022, 0.024, 0.034) + ground * 0.13 + back * mix(0.14, 0.68, puddle) * (0.65 + 0.35 * fresnel) + vec3(1.0, 0.86, 0.66) * fSpec;
		depth = d.z * ty;
	} else if (y > 1.7) {
		float ty = 1.7 / d.y;
		vec2 on = vec2(d.x * ty, d.z * ty + z);
		float grain = texture2D(wallTex, on * 0.34).r;
		float strip = smoothstep(0.2, 0.055, abs(on.x));
		float pool = exp(-abs(on.x) * 1.1);
		col = vec3(0.026, 0.025, 0.024) * (0.65 + grain * 1.1);
		col += vec3(1.0, 0.84, 0.62) * (strip * 0.1 + pool * 0.018 + pow(strip, 0.5) * 0.14 + exp(-abs(on.x) * 2.6) * 0.05) * (1.0 + bloom * 0.35);
		depth = d.z * ty;
	} else {
		col = wall(side, depth + z, y, false);
	}
	float fog = exp(-max(depth, 0.0) * 0.085);
	col = mix(vec3(0.016, 0.018, 0.03), col, fog);
	// Lightweight volumetric atmospheric mist beam down the center corridor.
	float shaft = exp(-abs(p.x) * 2.2) * smoothstep(-0.4, 0.7, p.y) * (1.0 - fog);
	col += vec3(0.92, 0.78, 0.58) * shaft * (0.048 + bloom * 0.055);
	// Highlight-only bloom + soft-shoulder roll-off.
	vec3 hi = max(col - vec3(0.55), vec3(0.0));
	col += hi * (0.24 + bloom * 0.22);
	col = col / (vec3(1.0) + max(col - vec3(0.82), vec3(0.0)) * 0.65);
	col *= 1.0 - 0.42 * smoothstep(0.55, 1.5, length((p - vec2(0.06, -0.04)) * vec2(0.72, 0.8)));
	col += (rand(gl_FragCoord.xy) - 0.5) * 0.02;
	gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}`;

const PLAIN = new Uint8Array([46, 74, 92, 255, 150, 92, 70, 255, 120, 110, 84, 255, 40, 44, 70, 255]);
const isPow2 = (v: number) => v > 0 && (v & (v - 1)) === 0;

function build() {
	const canvas = document.createElement('canvas');
	canvas.className = 'kx-hall';
	const opts: WebGLContextAttributes = { alpha: false, antialias: false, powerPreference: 'low-power' };
	const gl = canvas.getContext('webgl2', opts) ?? canvas.getContext('webgl', opts);
	if (!gl) return null;
	const isWebGL2 = typeof WebGL2RenderingContext !== 'undefined' && gl instanceof WebGL2RenderingContext;
	const onLost = (e: Event) => e.preventDefault();
	canvas.addEventListener('webglcontextlost', onLost);

	const program = gl.createProgram();
	if (!program) {
		canvas.removeEventListener('webglcontextlost', onLost);
		return null;
	}
	const shaders: WebGLShader[] = [];
	for (const [kind, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
		const shader = gl.createShader(kind);
		if (!shader) {
			for (const s of shaders) gl.deleteShader(s);
			gl.deleteProgram(program);
			canvas.removeEventListener('webglcontextlost', onLost);
			return null;
		}
		gl.shaderSource(shader, source);
		gl.compileShader(shader);
		if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
			console.warn('hall shader:', gl.getShaderInfoLog(shader));
			gl.deleteShader(shader);
			for (const s of shaders) gl.deleteShader(s);
			gl.deleteProgram(program);
			canvas.removeEventListener('webglcontextlost', onLost);
			return null;
		}
		gl.attachShader(program, shader);
		shaders.push(shader);
	}
	gl.linkProgram(program);
	for (const s of shaders) gl.deleteShader(s);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
		console.warn('hall link:', gl.getProgramInfoLog(program));
		gl.deleteProgram(program);
		canvas.removeEventListener('webglcontextlost', onLost);
		return null;
	}
	gl.useProgram(program);
	const vbo = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
	const at = gl.getAttribLocation(program, 'at');
	gl.enableVertexAttribArray(at);
	gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
	const [size, z, turn, uBloom] = ['size', 'z', 'turn', 'bloom'].map((name) => gl.getUniformLocation(program, name));

	gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
	const coverTex = gl.createTexture();
	const bindCover = () => {
		gl.activeTexture(gl.TEXTURE0);
		gl.bindTexture(gl.TEXTURE_2D, coverTex);
	};
	bindCover();
	for (const [key, value] of [
		[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
		[gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
		[gl.TEXTURE_MIN_FILTER, gl.LINEAR],
		[gl.TEXTURE_MAG_FILTER, gl.LINEAR]
	])
		gl.texParameteri(gl.TEXTURE_2D, key, value);
	gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 2, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, PLAIN);
	let hung = '';

	let cw = 0;
	let ch = 0;
	let scale = 1;
	let ema = 16;
	let cool = 0;
	let hasDrawn = false;
	let disposed = false;

	const draw = (travel: number, yaw: number, dt = 1 / 60, bloomVal = 0) => {
		if (disposed || gl.isContextLost()) return;
		const stepDt = Math.max(0, Math.min(0.1, dt));
		last = [travel, yaw, stepDt, bloomVal];
		ema += (stepDt * 1000 - ema) * 0.08;
		cool -= stepDt;
		if (cool <= 0) {
			if (ema > 24 && scale > 0.62) {
				scale *= 0.8;
				cool = 1.5;
			} else if (ema < 15 && scale < 1) {
				scale = Math.min(1, scale / 0.8);
				cool = 2.5;
			}
		}
		const liveW = canvas.isConnected ? canvas.clientWidth : 0;
		const liveH = canvas.isConnected ? canvas.clientHeight : 0;
		const wCss = liveW || cw || canvas.parentElement?.clientWidth || window.innerWidth;
		const hCss = liveH || ch || canvas.parentElement?.clientHeight || window.innerHeight;
		if (liveW && liveH) {
			cw = liveW;
			ch = liveH;
		}
		const ratio = Math.min(1.25, window.devicePixelRatio || 1) * scale;
		const width = Math.round(wCss * ratio);
		const height = Math.round(hCss * ratio);
		if (!width || !height) return;
		if (canvas.width !== width || canvas.height !== height) {
			canvas.width = width;
			canvas.height = height;
			gl.viewport(0, 0, width, height);
		}
		gl.uniform2f(size, width, height);
		gl.uniform1f(z, travel % (BAY * 64));
		gl.uniform1f(turn, yaw);
		gl.uniform1f(uBloom, bloomVal);
		gl.drawArrays(gl.TRIANGLES, 0, 3);
		hasDrawn = true;
	};

	const ro = new ResizeObserver(() => {
		cw = canvas.clientWidth;
		ch = canvas.clientHeight;
		if (cw > 0 && ch > 0 && hasDrawn) draw(...last);
	});
	ro.observe(canvas);

	const extraTextures: (WebGLTexture | null)[] = [];
	([['wallTex', '/bahan/plester.webp', 128], ['floorTex', '/bahan/aspal.webp', 40]] as [string, string, number][]).forEach(([name, url, grey], k) => {
		const unit = gl.TEXTURE0 + 1 + k;
		gl.activeTexture(unit);
		const tex = gl.createTexture();
		extraTextures.push(tex);
		gl.bindTexture(gl.TEXTURE_2D, tex);
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([grey, grey, grey, 255]));
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
		gl.uniform1i(gl.getUniformLocation(program, name), 1 + k);
		const img = new Image();
		img.onload = () => {
			if (disposed || gl.isContextLost()) return;
			gl.activeTexture(unit);
			gl.bindTexture(gl.TEXTURE_2D, tex);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
			const canMip = isWebGL2 || (isPow2(img.naturalWidth) && isPow2(img.naturalHeight));
			if (canMip) {
				gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
				gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
				gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
				gl.generateMipmap(gl.TEXTURE_2D);
			} else {
				gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
				gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
				gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
			}
			if (hasDrawn) draw(...last);
		};
		img.onerror = () => {
			// Tetap pakai tekstur warna dasar bila aset tidak ditemukan.
		};
		img.src = url;
	});
	gl.uniform1i(gl.getUniformLocation(program, 'art'), 0);
	bindCover();

	return {
		canvas,
		lost: () => gl.isContextLost(),
		stop() {
			if (disposed) return;
			disposed = true;
			ro.disconnect();
			canvas.removeEventListener('webglcontextlost', onLost);
			if (!gl.isContextLost()) {
				if (coverTex) gl.deleteTexture(coverTex);
				for (const tex of extraTextures) if (tex) gl.deleteTexture(tex);
				if (vbo) gl.deleteBuffer(vbo);
				gl.deleteProgram(program);
			}
		},
		hang(url: string, then: () => void) {
			// Tetap gambar ulang saat Theater dibuka kembali dengan lagu yang sama.
			if (url === hung) {
				then();
				return;
			}
			hung = url;
			if (!url) {
				if (!disposed && !gl.isContextLost()) {
					bindCover();
					gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 2, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, PLAIN);
					then();
				}
				return;
			}
			const load = (cors: boolean) => {
				const img = new Image();
				if (cors) img.crossOrigin = 'anonymous';
				img.onload = () => {
					if (disposed || hung !== url || gl.isContextLost()) return;
					try {
						bindCover();
						gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
					} catch {
						// Tainted: tetap gunakan tekstur yang ada dan tetap render.
					}
					then();
				};
				img.onerror = () => {
					if (disposed || hung !== url) return;
					if (cors) load(false);
					else {
						hung = '';
						then();
					}
				};
				img.src = url;
			};
			load(true);
		},
		draw
	};
}

let made: ReturnType<typeof build> | undefined;
let asked = false;
let last: [number, number, number, number] = [0, 0, 1 / 60, 0];

/** Draw the standing frame again now so canvas clones & Theater re-entry never read blank. */
export function repaint() {
	if (made && !made.lost()) made.draw(...last);
}

export function hall(): Hall | null {
	if (!made || made.lost()) {
		made?.stop();
		made = build();
	}
	if (!made && !asked) {
		asked = true;
		webglOn().catch(() => {});
	}
	return made;
}