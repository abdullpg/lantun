// The hall behind `lorong.ts`: a gallery walked down on a wet night, drawn by one full-screen WebGL
// shader with no geometry. Each bay hangs another piece of the cover of the song playing, and the
// floor gives them back. One shared canvas for the app to avoid leaking WebGL contexts.
import { webglOn } from '../../api/system.ts';

export type Hall = {
	canvas: HTMLCanvasElement;
	/** Hang the cover at `url`; `then` once it is on the walls. */
	hang(url: string, then: () => void): void;
	draw(travel: number, turn: number, dt?: number, bloom?: number): void;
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

float rand(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

// The wall on one side (-1 left, 1 right), so far along the hall and so high above the eye.
vec3 wall(float side, float along, float y) {
	float at = (along + (side > 0.0 ? ${(BAY / 2).toFixed(1)} : 0.0)) / ${BAY.toFixed(1)};
	float bay = floor(at);
	vec2 from = vec2((at - bay - 0.5) * ${BAY.toFixed(1)}, y - 0.2);
	float grain = texture2D(wallTex, vec2(along, y) * 0.5).r;
	float lamp = exp(-from.x * from.x * 0.9 - (y - 1.3) * (y - 1.3) * 0.55);
	float glow = 1.0 + bloom * 0.42;
	vec3 col = vec3(0.064, 0.06, 0.052) * (0.55 + grain * 0.9) + vec3(1.0, 0.84, 0.62) * lamp * 0.2 * glow;
	float edge = max(abs(from.x), abs(from.y));
	float thrown = smoothstep(0.98, 1.06, edge) * (1.0 - smoothstep(1.06, 1.34, edge));
	col *= 1.0 - thrown * 0.35 * (0.3 + lamp);
	if (edge < 0.98) {
		if (edge < 0.86) {
			vec2 seed = vec2(bay, side);
			float near = mix(0.74, 1.0, step(0.42, rand(seed)));
			vec2 corner = vec2((1.0 - near) * 0.5);
			vec2 uv = vec2(-side * from.x, from.y) / 1.72 + 0.5;
			col = texture2D(art, corner + uv * near).rgb * (0.52 + lamp * 0.98 * (1.0 + bloom * 0.16));
		} else {
			float bevel = clamp(0.5 + (from.y - from.x * 0.3) / 2.2, 0.0, 1.0);
			float rim = smoothstep(0.86, 0.872, edge) * (1.0 - smoothstep(0.88, 0.9, edge));
			vec3 wood = vec3(0.14, 0.11, 0.085) * (0.6 + grain * 0.5);
			col = wood * (0.5 + lamp * 0.9) * (0.55 + bevel * 0.75) + vec3(1.0, 0.86, 0.66) * rim * lamp * 0.34 * glow;
		}
	}
	float bar = step(abs(from.x), 0.3) * step(1.4, y) * step(y, 1.47);
	float tube = step(abs(from.x), 0.26) * step(1.385, y) * step(y, 1.405);
	col = mix(col, vec3(0.02, 0.02, 0.025), bar);
	col += vec3(1.0, 0.88, 0.7) * tube * (1.1 + bloom * 0.35);
	float halo = exp(-from.x * from.x * 2.8 - (y - 1.41) * (y - 1.41) * 13.0);
	float wash = exp(-from.x * from.x * 0.75 - (1.41 - y) * (1.41 - y) * 1.5) * (1.0 - step(1.41, y));
	col += vec3(1.0, 0.86, 0.64) * (halo * 0.36 + wash * 0.09) * glow;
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
		vec3 ground = texture2D(floorTex, on * 0.35).rgb;
		float grit = dot(ground, vec3(0.3333));
		float ripple = sin(on.y * 9.0 + sin(on.x * 6.0) * 2.0) * sin(on.x * 7.0 + on.y * 2.3);
		float film = smoothstep(-0.3, 0.6, sin(on.x * 1.7 + 1.3) * sin(on.y * 0.9) + sin(on.y * 2.1 - on.x) * 0.4);
		float puddle = film * (0.45 + 0.55 * smoothstep(0.45, 0.12, grit));
		vec3 back = wall(side, depth + z + ripple * 0.05, -2.0 - y + ripple * 0.11 * (1.0 - puddle));
		col = vec3(0.024, 0.026, 0.036) + ground * 0.14 + back * mix(0.16, 0.68, puddle);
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
	} else col = wall(side, depth + z, y);
	col = mix(vec3(0.016, 0.018, 0.03), col, exp(-max(depth, 0.0) * 0.085));
	// Highlight-only bloom + soft-shoulder roll-off: lampu & sorotan hangat tanpa klip putih datar.
	vec3 hi = max(col - vec3(0.55), vec3(0.0));
	col += hi * (0.26 + bloom * 0.24);
	col = col / (vec3(1.0) + max(col - vec3(0.82), vec3(0.0)) * 0.65);
	col *= 1.0 - 0.42 * smoothstep(0.55, 1.5, length((p - vec2(0.06, -0.04)) * vec2(0.72, 0.8)));
	col += (rand(gl_FragCoord.xy) - 0.5) * 0.024;
	gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}`;

const PLAIN = new Uint8Array([46, 74, 92, 255, 150, 92, 70, 255, 120, 110, 84, 255, 40, 44, 70, 255]);

function build() {
	const canvas = document.createElement('canvas');
	canvas.className = 'kx-hall';
	const gl = canvas.getContext('webgl', { alpha: false, antialias: false, powerPreference: 'low-power' });
	if (!gl) return null;
	canvas.addEventListener('webglcontextlost', (e) => e.preventDefault());
	const program = gl.createProgram()!;
	for (const [kind, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
		const shader = gl.createShader(kind)!;
		gl.shaderSource(shader, source);
		gl.compileShader(shader);
		if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
			console.warn('hall shader:', gl.getShaderInfoLog(shader));
			return null;
		}
		gl.attachShader(program, shader);
	}
	gl.linkProgram(program);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
	gl.useProgram(program);
	gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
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
	for (const [key, value] of [[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_MIN_FILTER, gl.LINEAR]])
		gl.texParameteri(gl.TEXTURE_2D, key, value);
	gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 2, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, PLAIN);
	let hung = '';

	let cw = 0;
	let ch = 0;
	let scale = 1;
	let ema = 16;
	let cool = 0;
	let hasDrawn = false;

	const draw = (travel: number, yaw: number, dt = 1 / 60, bloomVal = 0) => {
		if (gl.isContextLost()) return;
		last = [travel, yaw, dt, bloomVal];
		ema += (dt * 1000 - ema) * 0.08;
		cool -= dt;
		if (cool <= 0) {
			if (ema > 24 && scale > 0.64) {
				scale *= 0.8;
				cool = 1.5;
			} else if (ema < 15 && scale < 1) {
				scale = Math.min(1, scale / 0.8);
				cool = 2.5;
			}
		}
		// Fallback ukuran bila ResizeObserver belum sempat menembak pada frame pertama.
		const wCss = cw || canvas.clientWidth || canvas.parentElement?.clientWidth || window.innerWidth;
		const hCss = ch || canvas.clientHeight || canvas.parentElement?.clientHeight || window.innerHeight;
		const ratio = Math.min(1.5, window.devicePixelRatio || 1) * scale;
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

	([['wallTex', '/bahan/plester.webp', 128], ['floorTex', '/bahan/aspal.webp', 40]] as [string, string, number][]).forEach(([name, url, grey], k) => {
		const unit = gl.TEXTURE0 + 1 + k;
		gl.activeTexture(unit);
		const tex = gl.createTexture();
		gl.bindTexture(gl.TEXTURE_2D, tex);
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([grey, grey, grey, 255]));
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
		gl.uniform1i(gl.getUniformLocation(program, name), 1 + k);
		const img = new Image();
		img.onload = () => {
			if (gl.isContextLost()) return;
			gl.activeTexture(unit);
			gl.bindTexture(gl.TEXTURE_2D, tex);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
			gl.generateMipmap(gl.TEXTURE_2D);
			if (hasDrawn) draw(...last);
		};
		img.src = url;
	});
	gl.uniform1i(gl.getUniformLocation(program, 'art'), 0);
	bindCover();

	return {
		canvas,
		lost: () => gl.isContextLost(),
		stop: () => ro.disconnect(),
		hang(url: string, then: () => void) {
			if (url === hung) return;
			hung = url;
			if (!url) return;
			const load = (cors: boolean) => {
				const img = new Image();
				if (cors) img.crossOrigin = 'anonymous';
				img.onload = () => {
					if (hung !== url || gl.isContextLost()) return;
					try {
						bindCover();
						gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
						then();
					} catch {
						// Tainted: keep existing wall texture.
					}
				};
				img.onerror = () => {
					if (hung !== url) return;
					if (cors) load(false);
					else hung = '';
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

/** Draw the standing frame again now so canvas clones never read blank. */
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