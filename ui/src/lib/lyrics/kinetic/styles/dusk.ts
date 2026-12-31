// Senja -> Roda 3D Miring (referensi drum lirik miring 3D + latar WebGL atmosferik ringan):
// Baris lewat solid pudar di atas, baris aktif di tengah beralih dari hollow outline ke solid
// accent fill kata-per-kata (otomatis adaptif by-word & by-line), baris mendatang hollow outline
// yang melengkung ke kedalaman. Windowed DOM <= 8 baris + Spring 60fps tanpa beban.
import { Spring, hueOf, paced } from '../core.ts';
import { make, step, type Room, type Scene } from './common.ts';

const VERT = 'attribute vec2 a; void main(){ gl_Position = vec4(a, 0.0, 1.0); }';
const FRAG = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 size;
uniform float scroll;
uniform float time;
uniform float bloom;
uniform float hue;

vec3 hsl2rgb(float h, float s, float l) {
	vec3 rgb = clamp(abs(mod(h * 6.0 + vec3(0.0, 4.0, 2.0), 6.0) - 3.0) - 1.0, 0.0, 1.0);
	return l + s * (rgb - 0.5) * (1.0 - abs(2.0 * l - 1.0));
}

void main() {
	vec2 p = (gl_FragCoord.xy - size * 0.5) / size.y;
	float c = 0.9954, s = -0.0958;
	vec2 rp = mat2(c, s, -s, c) * p;

	vec3 base = vec3(0.048, 0.052, 0.056);
	vec3 tintA = hsl2rgb(fract(hue / 360.0), 0.42, 0.24);
	vec3 tintB = hsl2rgb(fract((hue + 52.0) / 360.0), 0.36, 0.18);

	float g1 = exp(-length((rp - vec2(-0.18 + sin(time * 0.18) * 0.12, -0.26)) * vec2(1.0, 1.35)) * 2.1);
	float g2 = exp(-length((rp - vec2(0.24, 0.16 + cos(time * 0.14) * 0.1)) * vec2(1.1, 1.25)) * 2.3);
	float band = exp(-pow(rp.y * 2.4 - sin(scroll * 0.4 + time * 0.2) * 0.25, 2.0)) * (0.09 + bloom * 0.14);

	vec3 col = base + tintA * g1 * (0.72 + bloom * 0.35) + tintB * g2 * 0.65 + (tintA + vec3(0.25)) * band;
	col *= 1.0 - 0.52 * smoothstep(0.42, 1.28, length(p * vec2(0.76, 0.92)));
	gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}
`;

function createWheelBg() {
	const canvas = document.createElement('canvas');
	canvas.className = 'kx-wheel-gl';
	const opts: WebGLContextAttributes = { alpha: false, antialias: false, powerPreference: 'low-power' };
	const gl = canvas.getContext('webgl2', opts) ?? canvas.getContext('webgl', opts);
	if (!gl) return null;
	const onLost = (e: Event) => e.preventDefault();
	canvas.addEventListener('webglcontextlost', onLost);

	const prog = gl.createProgram();
	if (!prog) {
		canvas.removeEventListener('webglcontextlost', onLost);
		return null;
	}
	const shs: WebGLShader[] = [];
	for (const [k, src] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]] as const) {
		const sh = gl.createShader(k);
		if (!sh) {
			shs.forEach((x) => gl.deleteShader(x));
			gl.deleteProgram(prog);
			canvas.removeEventListener('webglcontextlost', onLost);
			return null;
		}
		gl.shaderSource(sh, src);
		gl.compileShader(sh);
		if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
			gl.deleteShader(sh);
			shs.forEach((x) => gl.deleteShader(x));
			gl.deleteProgram(prog);
			canvas.removeEventListener('webglcontextlost', onLost);
			return null;
		}
		gl.attachShader(prog, sh);
		shs.push(sh);
	}
	gl.linkProgram(prog);
	shs.forEach((x) => gl.deleteShader(x));
	if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
		gl.deleteProgram(prog);
		canvas.removeEventListener('webglcontextlost', onLost);
		return null;
	}
	gl.useProgram(prog);
	const vbo = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
	const loc = gl.getAttribLocation(prog, 'a');
	gl.enableVertexAttribArray(loc);
	gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
	const [uSize, uScroll, uTime, uBloom, uHue] = ['size', 'scroll', 'time', 'bloom', 'hue'].map((n) => gl.getUniformLocation(prog, n));

	let clock = 0;
	let accum = 0;
	let drawn = false;
	let disposed = false;
	let lastArgs: [number, number, number, number] = [0, 1 / 60, 0, 250];

	const draw = (scrollVal: number, dt: number, bloomVal: number, hueDeg: number, force = false) => {
		if (disposed || gl.isContextLost()) return;
		const stepDt = Math.max(0, Math.min(0.1, dt));
		lastArgs = [scrollVal, stepDt, bloomVal, hueDeg];
		clock = (clock + stepDt) % 1000;
		accum += stepDt;
		if (!force && drawn && accum < 0.03) return;
		accum = 0;
		const wCss = canvas.clientWidth || canvas.parentElement?.clientWidth || window.innerWidth;
		const hCss = canvas.clientHeight || canvas.parentElement?.clientHeight || window.innerHeight;
		const w = Math.max(1, Math.round(wCss * 0.75));
		const h = Math.max(1, Math.round(hCss * 0.75));
		if (canvas.width !== w || canvas.height !== h) {
			canvas.width = w;
			canvas.height = h;
			gl.viewport(0, 0, w, h);
		}
		gl.uniform2f(uSize, w, h);
		gl.uniform1f(uScroll, scrollVal);
		gl.uniform1f(uTime, clock);
		gl.uniform1f(uBloom, bloomVal);
		gl.uniform1f(uHue, hueDeg);
		gl.drawArrays(gl.TRIANGLES, 0, 3);
		drawn = true;
	};

	return {
		canvas,
		lost: () => gl.isContextLost(),
		draw,
		forceDraw: () => draw(lastArgs[0], 0, lastArgs[2], lastArgs[3], true),
		stop() {
			if (disposed) return;
			disposed = true;
			canvas.removeEventListener('webglcontextlost', onLost);
			if (!gl.isContextLost()) {
				if (vbo) gl.deleteBuffer(vbo);
				gl.deleteProgram(prog);
			}
		}
	};
}

let sharedBg: ReturnType<typeof createWheelBg> | undefined;
function wheelBg() {
	if (!sharedBg || sharedBg.lost()) {
		sharedBg?.stop();
		sharedBg = createWheelBg();
	}
	return sharedBg;
}

/** Gambar ulang frame WebGL `senja` agar kloning transisi & re-entry Theater tidak pernah blank. */
export function repaintWheel() {
	if (sharedBg && !sharedBg.lost()) sharedBg.forceDraw();
}

type WheelRow = {
	el: HTMLElement;
	spans: HTMLElement[];
};

export function dusk({ host, tl, light, calm }: Room): Scene {
	const wrap = host.appendChild(make('div', '', 'kx-wheel'));
	const bg = !light && !calm ? wheelBg() : null;
	if (bg) wrap.prepend(bg.canvas);
	const stage = wrap.appendChild(make('div', '', 'kx-wheel-stage'));
	const drum = stage.appendChild(make('div', '', 'kx-wheel-drum'));

	const rows = new Map<number, WheelRow>();
	const wheelPos = new Spring(0, 95, 19);
	let activeRow = -1;
	let activeWord = -1;
	let clock = 0;
	let paceStart = 0;
	let paceMs = 240;
	let first = true;
	let cachedHue = 250;

	const readHue = () => {
		const raw = getComputedStyle(host).getPropertyValue('--kx-h').trim();
		const num = Number(raw);
		if (Number.isFinite(num)) cachedHue = num;
		else cachedHue = hueOf(raw) ?? 250;
	};

	const buildRow = (r: number): WheelRow => {
		const el = make('p', '', 'kx-wheel-row');
		const texts = tl.timed ? tl.rows[r].map((w) => w.text) : tl.rows[r][0].text.trim().split(/\s+/);
		const spans = texts.map((t) => make('span', t));
		el.append(...spans.flatMap((s) => [s, ' ']));
		return { el, spans };
	};

	const syncWindow = (center: number) => {
		const from = Math.max(0, center - 3);
		const to = Math.min(tl.rows.length - 1, center + 3);
		for (const [r, item] of rows) {
			if (r < from || r > to) {
				item.el.remove();
				rows.delete(r);
			}
		}
		for (let r = from; r <= to; r++) {
			let item = rows.get(r);
			if (!item) {
				item = buildRow(r);
				rows.set(r, item);
				drum.append(item.el);
			}
			item.el.dataset.state = r < center ? 'past' : r === center ? 'now' : 'next';
		}
	};

	const placeRows = (pos: number, viewH: number) => {
		const radius = Math.max(260, viewH * 0.44);
		for (const [r, item] of rows) {
			const d = r - pos;
			const deg = Math.max(-68, Math.min(68, d * -24));
			const rad = (deg * Math.PI) / 180;
			const y = -Math.sin(rad) * radius * 1.05;
			const z = (Math.cos(rad) - 1) * radius * 0.85;
			const sc = Math.max(0.76, 1 - Math.abs(d) * 0.085);
			const op = Math.max(0, 1 - Math.abs(d) * 0.32);
			const blur = light || Math.abs(d) < 0.7 ? 0 : Math.min(3, (Math.abs(d) - 0.7) * 1.25);
			item.el.style.transform = `translate3d(-50%, calc(-50% + ${y.toFixed(1)}px), ${z.toFixed(1)}px) rotateX(${deg.toFixed(2)}deg) scale(${sc.toFixed(3)})`;
			item.el.style.opacity = op.toFixed(3);
			item.el.style.filter = blur > 0.15 ? `blur(${blur.toFixed(2)}px)` : 'none';
		}
	};

	return {
		show(i) {
			const safe = Math.max(0, i);
			const w = tl.words[safe];
			if (w.row !== activeRow) {
				const jumped = activeRow >= 0 && Math.abs(w.row - activeRow) > 2;
				activeRow = w.row;
				readHue();
				syncWindow(activeRow);
				wheelPos.follow(activeRow, 2.5, 0, first || jumped || calm);
				first = false;
				if (!tl.timed) {
					paceStart = clock;
					const line = tl.rows[activeRow][0];
					const cur = rows.get(activeRow);
					paceMs = paced(cur?.spans.length ?? 1, Math.max(800, line.end - line.start));
				}
				bg?.draw(wheelPos.x, 1 / 60, 0, cachedHue, true);
			}
			activeWord = i;
			for (const [r, item] of rows) {
				if (r < activeRow) {
					item.spans.forEach((s) => s.classList.add('kx-hit'));
				} else if (r > activeRow) {
					item.spans.forEach((s) => s.classList.remove('kx-hit'));
				} else {
					if (tl.timed) {
						item.spans.forEach((s, k) => s.classList.toggle('kx-hit', i >= 0 && k <= w.n));
					} else {
						item.spans.forEach((s, k) => s.classList.toggle('kx-hit', i >= 0 && (calm || k === 0)));
					}
				}
			}
			placeRows(wheelPos.x, host.clientHeight || window.innerHeight);
			const cur = rows.get(activeRow);
			if (!cur || i < 0) return undefined;
			return tl.timed ? cur.spans[Math.min(w.n, cur.spans.length - 1)] : cur.spans[0];
		},
		frame(dt, bloom = 0, speed = 1) {
			const sdt = dt * Math.max(0.5, Math.min(2, speed));
			clock += sdt;
			const pos = step(wheelPos, dt, calm);
			placeRows(pos, host.clientHeight || window.innerHeight);
			if (!tl.timed && !calm && activeRow >= 0 && activeWord >= 0) {
				const cur = rows.get(activeRow);
				if (cur) {
					const upto = Math.min(cur.spans.length - 1, Math.floor(((clock - paceStart) * 1000) / Math.max(60, paceMs)));
					for (let k = 0; k < cur.spans.length; k++) {
						cur.spans[k].classList.toggle('kx-hit', k <= upto);
					}
				}
			}
			if (bg && !bg.lost()) bg.draw(pos, sdt, bloom, cachedHue, false);
		},
		destroy() {
			rows.clear();
			if (bg && bg.canvas.parentElement === wrap) bg.canvas.remove();
		}
	};
}