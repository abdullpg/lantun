// The night behind `angkasa` (dan ambient volumetric gelap): satu kanvas WebGL bersama.
// Dioptimalkan: DPR cap 1.0, pace ~30fps, precision-safe hash, + volumetric starlight veil ringan.
import { webglOn } from '../../api/system.ts';

const VERTEX = 'attribute vec2 at; void main() { gl_Position = vec4(at, 0.0, 1.0); }';
const FRAGMENT = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 size;
uniform float travel;
uniform float turn;
uniform float time;
uniform float bloom;

float hash(vec2 p) {
	vec3 p3 = fract(vec3(p.xyx) * 0.1031);
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.x + p3.y) * p3.z);
}
float noise(vec2 p) {
	vec2 i = floor(p), f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

float stars(vec2 p, float depth, float cut) {
	vec2 q = p * depth + vec2(travel * depth * 0.35, 0.0);
	vec2 cell = floor(q);
	vec2 f = fract(q) - 0.5;
	float h = hash(cell);
	if (h < cut) return 0.0;
	vec2 off = vec2(hash(cell + 1.7), hash(cell + 9.3)) - 0.5;
	float d = length(f - off * 0.68);
	float tw = 0.72 + 0.28 * sin(time * (1.0 + h * 2.6) + h * 40.0);
	float core = smoothstep(0.095, 0.0, d);
	float halo = smoothstep(0.24, 0.0, d) * (0.14 + bloom * 0.15);
	return (core + halo) * tw * (h - cut) / (1.0 - cut);
}

void main() {
	vec2 p = (gl_FragCoord.xy - size * 0.5) / size.y;
	float c = cos(turn), s = sin(turn);
	p = mat2(c, s, -s, c) * p;

	vec3 col = mix(vec3(0.011, 0.015, 0.03), vec3(0.028, 0.042, 0.08), smoothstep(-0.6, 0.7, p.y));

	// Nebula + lightweight volumetric light veil.
	float band = exp(-pow((p.y - p.x * 0.35 - 0.08) * 2.5, 2.0));
	float neb = noise(p * 3.2 + vec2(travel * 0.04, 0.0));
	col += vec3(0.095, 0.125, 0.21) * band * (0.55 + neb * 0.65) * (0.36 + bloom * 0.2);

	float ray = exp(-pow((p.x * 0.85 + p.y * 0.35 - sin(time * 0.15) * 0.18) * 2.1, 2.0)) * smoothstep(-0.6, 0.8, p.y);
	col += vec3(0.16, 0.2, 0.32) * ray * (0.09 + bloom * 0.12);

	float lift = 1.0 + bloom * 0.32;
	col += vec3(0.86, 0.92, 1.0) * stars(p, 30.0, 0.82) * 0.62 * lift;
	col += vec3(1.0, 0.97, 0.92) * stars(p, 68.0, 0.88) * 0.86 * lift;

	col *= 1.0 - 0.38 * smoothstep(0.5, 1.4, length(p * vec2(0.8, 0.9)));
	col = col / (vec3(1.0) + max(col - vec3(0.85), vec3(0.0)) * 0.5);
	col += (hash(gl_FragCoord.xy + fract(time) * 60.0) - 0.5) * 0.016;
	gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}`;

function build() {
	const canvas = document.createElement('canvas');
	canvas.className = 'kx-sky';
	const opts: WebGLContextAttributes = { alpha: false, antialias: false, powerPreference: 'low-power' };
	const gl = canvas.getContext('webgl2', opts) ?? canvas.getContext('webgl', opts);
	if (!gl) return null;
	const onLost = (e: Event) => e.preventDefault();
	canvas.addEventListener('webglcontextlost', onLost);

	const program = gl.createProgram();
	if (!program) {
		canvas.removeEventListener('webglcontextlost', onLost);
		return null;
	}
	const shaders: WebGLShader[] = [];
	for (const [kind, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
		const sh = gl.createShader(kind);
		if (!sh) {
			for (const s of shaders) gl.deleteShader(s);
			gl.deleteProgram(program);
			canvas.removeEventListener('webglcontextlost', onLost);
			return null;
		}
		gl.shaderSource(sh, source);
		gl.compileShader(sh);
		if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
			console.warn('sky shader:', gl.getShaderInfoLog(sh));
			gl.deleteShader(sh);
			for (const s of shaders) gl.deleteShader(s);
			gl.deleteProgram(program);
			canvas.removeEventListener('webglcontextlost', onLost);
			return null;
		}
		gl.attachShader(program, sh);
		shaders.push(sh);
	}
	gl.linkProgram(program);
	for (const s of shaders) gl.deleteShader(s);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
		console.warn('sky link:', gl.getProgramInfoLog(program));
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
	const [size, travel, turn, time, uBloom] = ['size', 'travel', 'turn', 'time', 'bloom'].map((n) => gl.getUniformLocation(program, n));

	let cw = 0;
	let ch = 0;
	let scale = 1;
	let ema = 16;
	let cool = 0;
	let clock = 0;
	let accum = 0;
	let hasDrawn = false;
	let disposed = false;

	const render = (t: number, yaw: number, dt = 1 / 60, bloomVal = 0, force = false) => {
		if (disposed || gl.isContextLost()) return;
		const stepDt = Math.max(0, Math.min(0.1, dt));
		last = [t, yaw, stepDt, bloomVal];
		clock = (clock + stepDt) % 1000;
		accum += stepDt;
		// Pace 30fps untuk menghemat GPU secara drastis tanpa perubahan visual.
		if (!force && hasDrawn && accum < 0.028) return;
		const usedDt = accum || stepDt;
		accum = 0;
		ema += (usedDt * 1000 - ema) * 0.08;
		cool -= usedDt;
		if (cool <= 0) {
			if (ema > 42 && scale > 0.64) { scale *= 0.85; cool = 1.5; }
			else if (ema < 34 && scale < 1) { scale = Math.min(1, scale / 0.85); cool = 2.5; }
		}
		const liveW = canvas.isConnected ? canvas.clientWidth : 0;
		const liveH = canvas.isConnected ? canvas.clientHeight : 0;
		const wCss = liveW || cw || canvas.parentElement?.clientWidth || window.innerWidth;
		const hCss = liveH || ch || canvas.parentElement?.clientHeight || window.innerHeight;
		if (liveW && liveH) {
			cw = liveW;
			ch = liveH;
		}
		// Cap DPR di 1.0: bintang & nebula lembut tetap tajam dengan penghematan >55% pixel fill.
		const ratio = Math.min(1.0, window.devicePixelRatio || 1) * scale;
		const w = Math.round(wCss * ratio);
		const h = Math.round(hCss * ratio);
		if (!w || !h) return;
		if (canvas.width !== w || canvas.height !== h) {
			canvas.width = w;
			canvas.height = h;
			gl.viewport(0, 0, w, h);
		}
		gl.uniform2f(size, w, h);
		gl.uniform1f(travel, t);
		gl.uniform1f(turn, yaw);
		gl.uniform1f(time, clock);
		gl.uniform1f(uBloom, bloomVal);
		gl.drawArrays(gl.TRIANGLES, 0, 3);
		hasDrawn = true;
	};

	const ro = new ResizeObserver(() => {
		cw = canvas.clientWidth;
		ch = canvas.clientHeight;
		if (cw > 0 && ch > 0 && hasDrawn) render(last[0], last[1], last[2], last[3], true);
	});
	ro.observe(canvas);

	return {
		canvas,
		lost: () => gl.isContextLost(),
		stop() {
			if (disposed) return;
			disposed = true;
			ro.disconnect();
			canvas.removeEventListener('webglcontextlost', onLost);
			if (!gl.isContextLost()) {
				if (vbo) gl.deleteBuffer(vbo);
				gl.deleteProgram(program);
			}
		},
		draw: (t: number, yaw: number, dt = 1 / 60, bloomVal = 0) => render(t, yaw, dt, bloomVal, false),
		forceDraw: () => render(last[0], last[1], last[2], last[3], true)
	};
}

let made: ReturnType<typeof build> | undefined;
let asked = false;
let last: [number, number, number, number] = [0, 0, 1 / 60, 0];

/** Redraw frame terakhir agar kloning transisi & re-entry Theater tidak pernah blank. */
export function repaintSky() {
	if (made && !made.lost()) made.forceDraw();
}

export function sky(): ReturnType<typeof build> {
	if (!made || made.lost()) { made?.stop(); made = build(); }
	if (!made && !asked) { asked = true; webglOn().catch(() => {}); }
	return made;
}