// The night behind `angkasa`: one shared WebGL canvas (never one per line) drawing a star field with
// a faint milky way, so the sky has real depth and parallax as the camera travels the curved way.
// Analytic stars and grain: no texture fetches, cheap on an integrated GPU. Falls back to the CSS
// night when WebGL is refused or the mode is light/calm.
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

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
	vec2 i = floor(p), f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

// One layer of stars, parallaxed by depth: nearer layers slide more as the camera travels.
float stars(vec2 p, float depth, float cut) {
	vec2 q = p * depth + vec2(travel * depth * 0.35, 0.0);
	vec2 cell = floor(q);
	vec2 f = fract(q) - 0.5;
	float h = hash(cell);
	if (h < cut) return 0.0;
	vec2 off = vec2(hash(cell + 1.7), hash(cell + 9.3)) - 0.5;
	float d = length(f - off * 0.7);
	float tw = 0.7 + 0.3 * sin(time * (1.0 + h * 3.0) + h * 40.0);
	return smoothstep(0.09, 0.0, d) * tw * (h - cut) / (1.0 - cut);
}

void main() {
	vec2 p = (gl_FragCoord.xy - size * 0.5) / size.y;
	float c = cos(turn), s = sin(turn);
	p = mat2(c, s, -s, c) * p;

	// Deep blue-black, a touch lighter toward the key light above.
	vec3 col = mix(vec3(0.012, 0.016, 0.032), vec3(0.03, 0.045, 0.085), smoothstep(-0.6, 0.7, p.y));

	// The milky way: a soft diagonal band of two-octave noise, barely there.
	float band = exp(-pow((p.y - p.x * 0.35 - 0.1) * 2.6, 2.0));
	float neb = noise(p * 3.0 + travel * 0.05) * 0.6 + noise(p * 7.0) * 0.4;
	col += vec3(0.10, 0.13, 0.22) * band * neb * 0.35;

	// Three star layers, nearer ones brighter and faster.
	col += vec3(0.9, 0.95, 1.0) * stars(p, 26.0, 0.80) * 0.5;
	col += vec3(0.8, 0.88, 1.0) * stars(p, 52.0, 0.86) * 0.7;
	col += vec3(1.0, 0.98, 0.92) * stars(p, 96.0, 0.92) * 0.9;

	// A lens falls off toward the corners; a hair of grain keeps it from reading as a demo.
	col *= 1.0 - 0.4 * smoothstep(0.5, 1.4, length(p * vec2(0.8, 0.9)));
	col += (hash(gl_FragCoord.xy + time) - 0.5) * 0.02;
	gl_FragColor = vec4(col, 1.0);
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
	const [size, travel, turn, time] = ['size', 'travel', 'turn', 'time'].map((n) => gl.getUniformLocation(program, n));

	let cw = 0, ch = 0;
	const ro = new ResizeObserver(() => { cw = canvas.clientWidth; ch = canvas.clientHeight; });
	ro.observe(canvas);
	let scale = 1, ema = 16, cool = 0, clock = 0;

	return {
		canvas,
		lost: () => gl.isContextLost(),
		stop: () => ro.disconnect(),
		draw(t: number, yaw: number, dt = 1 / 60) {
			clock += dt;
			ema += (dt * 1000 - ema) * 0.08;
			cool -= dt;
			if (cool <= 0) {
				if (ema > 24 && scale > 0.64) { scale *= 0.8; cool = 1.5; }
				else if (ema < 15 && scale < 1) { scale = Math.min(1, scale / 0.8); cool = 2.5; }
			}
			const ratio = Math.min(1.5, window.devicePixelRatio) * scale;
			const w = Math.round(cw * ratio), h = Math.round(ch * ratio);
			if (!w || !h) return;
			if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; gl.viewport(0, 0, w, h); }
			gl.uniform2f(size, w, h);
			gl.uniform1f(travel, t);
			gl.uniform1f(turn, yaw);
			gl.uniform1f(time, clock);
			gl.drawArrays(gl.TRIANGLES, 0, 3);
		}
	};
}

let made: ReturnType<typeof build> | undefined;
let asked = false;
export function sky(): ReturnType<typeof build> {
	if (!made || made.lost()) { made?.stop(); made = build(); }
	if (!made && !asked) { asked = true; webglOn().catch(() => {}); }
	return made;
}
