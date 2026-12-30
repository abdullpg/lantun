// The night behind `angkasa`: one shared WebGL canvas drawing a parallax star field + milky way.
// Termasuk fallback dimensi frame pertama, soft bloom bintang, dan ekspor `repaintSky()` untuk kloning mulus.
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

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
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
	float d = length(f - off * 0.7);
	float tw = 0.7 + 0.3 * sin(time * (1.0 + h * 3.0) + h * 40.0);
	float core = smoothstep(0.09, 0.0, d);
	float halo = smoothstep(0.24, 0.0, d) * (0.14 + bloom * 0.16);
	return (core + halo) * tw * (h - cut) / (1.0 - cut);
}

void main() {
	vec2 p = (gl_FragCoord.xy - size * 0.5) / size.y;
	float c = cos(turn), s = sin(turn);
	p = mat2(c, s, -s, c) * p;

	vec3 col = mix(vec3(0.012, 0.016, 0.032), vec3(0.03, 0.045, 0.085), smoothstep(-0.6, 0.7, p.y));

	float band = exp(-pow((p.y - p.x * 0.35 - 0.1) * 2.6, 2.0));
	float neb = noise(p * 3.0 + travel * 0.05) * 0.6 + noise(p * 7.0) * 0.4;
	col += vec3(0.10, 0.13, 0.22) * band * neb * (0.35 + bloom * 0.18);

	float lift = 1.0 + bloom * 0.35;
	col += vec3(0.9, 0.95, 1.0) * stars(p, 26.0, 0.80) * 0.5 * lift;
	col += vec3(0.8, 0.88, 1.0) * stars(p, 52.0, 0.86) * 0.7 * lift;
	col += vec3(1.0, 0.98, 0.92) * stars(p, 96.0, 0.92) * 0.9 * lift;

	col *= 1.0 - 0.4 * smoothstep(0.5, 1.4, length(p * vec2(0.8, 0.9)));
	col = col / (vec3(1.0) + max(col - vec3(0.85), vec3(0.0)) * 0.5);
	col += (hash(gl_FragCoord.xy + time) - 0.5) * 0.02;
	gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}`;

function build() {
	const canvas = document.createElement('canvas');
	canvas.className = 'kx-sky';
	const gl = canvas.getContext('webgl', { alpha: false, antialias: false, powerPreference: 'low-power' });
	if (!gl) return null;
	canvas.addEventListener('webglcontextlost', (e) => e.preventDefault());
	const program = gl.createProgram()!;
	for (const [kind, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
		const sh = gl.createShader(kind)!;
		gl.shaderSource(sh, source);
		gl.compileShader(sh);
		if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
			console.warn('sky shader:', gl.getShaderInfoLog(sh));
			return null;
		}
		gl.attachShader(program, sh);
	}
	gl.linkProgram(program);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
	gl.useProgram(program);
	gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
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
	let hasDrawn = false;

	const draw = (t: number, yaw: number, dt = 1 / 60, bloomVal = 0) => {
		if (gl.isContextLost()) return;
		last = [t, yaw, dt, bloomVal];
		clock += dt;
		ema += (dt * 1000 - ema) * 0.08;
		cool -= dt;
		if (cool <= 0) {
			if (ema > 24 && scale > 0.64) { scale *= 0.8; cool = 1.5; }
			else if (ema < 15 && scale < 1) { scale = Math.min(1, scale / 0.8); cool = 2.5; }
		}
		const wCss = cw || canvas.clientWidth || canvas.parentElement?.clientWidth || window.innerWidth;
		const hCss = ch || canvas.clientHeight || canvas.parentElement?.clientHeight || window.innerHeight;
		const ratio = Math.min(1.5, window.devicePixelRatio || 1) * scale;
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
		if (cw > 0 && ch > 0 && hasDrawn) draw(...last);
	});
	ro.observe(canvas);

	return {
		canvas,
		lost: () => gl.isContextLost(),
		stop: () => ro.disconnect(),
		draw
	};
}

let made: ReturnType<typeof build> | undefined;
let asked = false;
let last: [number, number, number, number] = [0, 0, 1 / 60, 0];

/** Redraw frame terakhir agar kloning transisi untuk style `angkasa` tidak blank hitam. */
export function repaintSky() {
	if (made && !made.lost()) made.draw(...last);
}

export function sky(): ReturnType<typeof build> {
	if (!made || made.lost()) { made?.stop(); made = build(); }
	if (!made && !asked) { asked = true; webglOn().catch(() => {}); }
	return made;
}