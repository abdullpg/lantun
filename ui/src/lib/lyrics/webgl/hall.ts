// The hall behind `lorong.ts`: a gallery walked down on a wet night, drawn by one full-screen WebGL
// shader with no geometry. Each bay hangs another piece of the cover of the song playing, and the
// floor gives them back. The plaster and the wet ground are photographs (CC0, `static/bahan`), not
// noise: real grain is what keeps the room from reading as a demo. One canvas for the whole app: a
// context per style change would pile up until the browser drops the rain's.
import { webglOn } from '../../api/system.ts';

export type Hall = {
	canvas: HTMLCanvasElement;
	/** Hang the cover at `url`; `then` once it is on the walls. */
	hang(url: string, then: () => void): void;
	draw(travel: number, turn: number, dt?: number): void;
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
uniform sampler2D art;
uniform sampler2D wallTex;
uniform sampler2D floorTex;

float rand(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

// The wall on one side (-1 left, 1 right), so far along the hall and so high above the eye.
vec3 wall(float side, float along, float y) {
	// The two walls are hung out of step.
	float at = (along + (side > 0.0 ? ${(BAY / 2).toFixed(1)} : 0.0)) / ${BAY.toFixed(1)};
	float bay = floor(at);
	vec2 from = vec2((at - bay - 0.5) * ${BAY.toFixed(1)}, y - 0.2);
	// Plaster out of a photograph, under the lamp of its picture.
	float grain = texture2D(wallTex, vec2(along, y) * 0.5).r;
	float lamp = exp(-from.x * from.x * 0.9 - (y - 1.3) * (y - 1.3) * 0.55);
	vec3 col = vec3(0.064, 0.06, 0.052) * (0.55 + grain * 0.9) + vec3(1.0, 0.84, 0.62) * lamp * 0.2;
	float edge = max(abs(from.x), abs(from.y));
	// The shadow the frame throws down the wall, soft with distance from it.
	float thrown = smoothstep(0.98, 1.06, edge) * (1.0 - smoothstep(1.06, 1.34, edge));
	col *= 1.0 - thrown * 0.35 * (0.3 + lamp);
	if (edge < 0.98) {
		if (edge < 0.86) {
			// A hung record is recognisable, not an arbitrary sliver of its cover. Some bays carry a
			// detail, but every crop stays centred and at least three quarters of the photograph.
			vec2 seed = vec2(bay, side);
			float near = mix(0.74, 1.0, step(0.42, rand(seed)));
			vec2 corner = vec2((1.0 - near) * 0.5);
			// Each wall faces the walker: the print is hung to read from the walk, on both sides.
			vec2 uv = vec2(-side * from.x, from.y) / 1.72 + 0.5;
			col = texture2D(art, corner + uv * near).rgb * (0.5 + lamp * 1.0);
		} else {
			// A dark wooden frame: lit along its top, shaded along its bottom, a bright line where
			// the inner edge catches the lamp.
			float bevel = clamp(0.5 + (from.y - from.x * 0.3) / 2.2, 0.0, 1.0);
			float rim = smoothstep(0.86, 0.872, edge) * (1.0 - smoothstep(0.88, 0.9, edge));
			vec3 wood = vec3(0.14, 0.11, 0.085) * (0.6 + grain * 0.5);
			col = wood * (0.5 + lamp * 0.9) * (0.55 + bevel * 0.75) + vec3(1.0, 0.86, 0.66) * rim * lamp * 0.3;
		}
	}
	// The picture light itself: a dark bar above the frame, its tube glowing steady.
	float bar = step(abs(from.x), 0.3) * step(1.4, y) * step(y, 1.47);
	float tube = step(abs(from.x), 0.26) * step(1.385, y) * step(y, 1.405);
	col = mix(col, vec3(0.02, 0.02, 0.025), bar);
	col += vec3(1.0, 0.88, 0.7) * tube * 1.15;
	// Lens bloom: the tube bleeds a tight halo into the plaster, and a softer wash falls down the
	// wall below it. Analytic, so no blur pass over the whole frame.
	float halo = exp(-from.x * from.x * 3.0 - (y - 1.41) * (y - 1.41) * 14.0);
	float wash = exp(-from.x * from.x * 0.8 - (1.41 - y) * (1.41 - y) * 1.6) * (1.0 - step(1.41, y));
	col += vec3(1.0, 0.86, 0.64) * (halo * 0.38 + wash * 0.08);
	return col;
}

void main() {
	vec2 p = (gl_FragCoord.xy - size * 0.5) / (size.y * 0.36);
	vec3 d = vec3(p, 1.0);
	d.xz = mat2(cos(turn), sin(turn), -sin(turn), cos(turn)) * d.xz;
	float side = d.x < 0.0 ? -1.0 : 1.0;
	float tx = 2.4 / max(abs(d.x), 0.001);
	float y = d.y * tx;
	float depth = d.z * tx;
	vec3 col;
	if (y < -1.0) {
		// Wet ground out of a photograph: what it gives back from the wall, gathered in the smooth
		// dark patches where water lies, broken where the film is thin.
		float ty = -1.0 / d.y;
		vec2 on = vec2(d.x * ty, d.z * ty + z);
		vec3 ground = texture2D(floorTex, on * 0.35).rgb;
		float grit = dot(ground, vec3(0.3333));
		float ripple = sin(on.y * 9.0 + sin(on.x * 6.0) * 2.0) * sin(on.x * 7.0 + on.y * 2.3);
		float film = smoothstep(-0.3, 0.6, sin(on.x * 1.7 + 1.3) * sin(on.y * 0.9) + sin(on.y * 2.1 - on.x) * 0.4);
		float puddle = film * (0.45 + 0.55 * smoothstep(0.45, 0.12, grit));
		vec3 back = wall(side, depth + z + ripple * 0.05, -2.0 - y + ripple * 0.11 * (1.0 - puddle));
		col = vec3(0.024, 0.026, 0.036) + ground * 0.14 + back * mix(0.16, 0.66, puddle);
		depth = d.z * ty;
	} else if (y > 1.7) {
		// The ceiling closes the room: the same plaster, darker than the walls, with one recessed
		// track running above the middle so the corridor has a direction instead of black void.
		float ty = 1.7 / d.y;
		vec2 on = vec2(d.x * ty, d.z * ty + z);
		float grain = texture2D(wallTex, on * 0.34).r;
		float strip = smoothstep(0.2, 0.055, abs(on.x));
		float pool = exp(-abs(on.x) * 1.1);
		col = vec3(0.026, 0.025, 0.024) * (0.65 + grain * 1.1);
		col += vec3(1.0, 0.84, 0.62) * (strip * 0.1 + pool * 0.018 + pow(strip, 0.5) * 0.14 + exp(-abs(on.x) * 2.6) * 0.05);
		depth = d.z * ty;
	} else col = wall(side, depth + z, y);
	col = mix(vec3(0.016, 0.018, 0.03), col, exp(-max(depth, 0.0) * 0.085));
	// A soft knee on the highlights: tube and lit cover bleed a little, the way a lens blooms.
	col += col * col * 0.12;
	// A lens falls off toward its corners, centre a touch off axis like a real viewfinder.
	col *= 1.0 - 0.42 * smoothstep(0.55, 1.5, length((p - vec2(0.06, -0.04)) * vec2(0.72, 0.8)));
	col += (rand(gl_FragCoord.xy) - 0.5) * 0.028;
	gl_FragColor = vec4(col, 1.0);
}`;

/** What hangs there until the cover arrives, or where there is none to be had. */
const PLAIN = new Uint8Array([46, 74, 92, 255, 150, 92, 70, 255, 120, 110, 84, 255, 40, 44, 70, 255]);

function build() {
	const canvas = document.createElement('canvas');
	canvas.className = 'kx-hall';
	// Not there on some Linux setups (and off until asked for there): the words stand on their own.
	const gl = canvas.getContext('webgl', { alpha: false, antialias: false, powerPreference: 'low-power' });
	if (!gl) return null;
	// A lost context may come back; the next line builds a fresh one either way.
	canvas.addEventListener('webglcontextlost', (e) => e.preventDefault());
	const program = gl.createProgram()!;
	for (const [kind, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
		const shader = gl.createShader(kind)!;
		gl.shaderSource(shader, source);
		gl.compileShader(shader);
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
	const [size, z, turn] = ['size', 'z', 'turn'].map((name) => gl.getUniformLocation(program, name));

	gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
	// The cover in unit 0; the room's materials take 1 and 2.
	const coverTex = gl.createTexture();
	const bindCover = () => {
		gl.activeTexture(gl.TEXTURE0);
		gl.bindTexture(gl.TEXTURE_2D, coverTex);
	};
	bindCover();
	// A cover is not a power of two wide: no repeating and no smaller copies.
	for (const [key, value] of [[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_MIN_FILTER, gl.LINEAR]])
		gl.texParameteri(gl.TEXTURE_2D, key, value);
	const plain = () => {
		bindCover();
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 2, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, PLAIN);
	};
	plain();
	let hung = '';

	// The room's own materials: tileable photographs, 512px so they may repeat and mip.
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
			gl.activeTexture(unit);
			gl.bindTexture(gl.TEXTURE_2D, tex);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
			gl.generateMipmap(gl.TEXTURE_2D);
		};
		img.src = url;
	});
	gl.uniform1i(gl.getUniformLocation(program, 'art'), 0);
	bindCover();

	// The CSS size, watched rather than read each frame: a layout read per draw is a layout flush.
	let cw = 0;
	let ch = 0;
	const ro = new ResizeObserver(() => {
		cw = canvas.clientWidth;
		ch = canvas.clientHeight;
	});
	ro.observe(canvas);

	// Render scale: full while the GPU keeps up, smaller when it does not. Checked at most once a
	// second and a half, so it never oscillates on a single busy frame.
	let scale = 1;
	let ema = 16;
	let cool = 0;

	return {
		canvas,
		lost: () => gl.isContextLost(),
		stop: () => ro.disconnect(),
		hang(url: string, then: () => void) {
			if (url === hung) return;
			hung = url;
			// The cover already on the walls stays until the next one is decoded: a slow network, or
			// a refused thumbnail, leaves a gallery with pictures rather than a coloured blank.
			if (!url) return;
			const load = (cors: boolean) => {
				const img = new Image();
				// A picture from another origin may not be read into WebGL unless it says it may.
				if (cors) img.crossOrigin = 'anonymous';
				img.onload = () => {
					if (hung !== url) return;
					try {
						bindCover();
						gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
						then();
					} catch {
						// Tainted (a local file the webview will not share): the plain walls stand.
					}
				};
				img.onerror = () => {
					if (hung !== url) return;
					// A refusal may be a busy moment, or CORS: try once more without the ask.
					if (cors) load(false);
					else hung = '';
				};
				img.src = url;
			};
			load(true);
		},
		draw(travel: number, yaw: number, dt = 1 / 60) {
			last = [travel, yaw, dt];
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
			// Sharp on scaled displays too; the adaptive scale above pays for it when the GPU lags.
			const ratio = Math.min(1.5, window.devicePixelRatio) * scale;
			const width = Math.round(cw * ratio);
			const height = Math.round(ch * ratio);
			if (!width || !height) return;
			if (canvas.width !== width || canvas.height !== height) {
				canvas.width = width;
				canvas.height = height;
				gl.viewport(0, 0, width, height);
			}
			gl.uniform2f(size, width, height);
			// Far enough round that a picture is not seen twice, small enough to stay exact.
			gl.uniform1f(z, travel % (BAY * 64));
			gl.uniform1f(turn, yaw);
			gl.drawArrays(gl.TRIANGLES, 0, 3);
		}
	};
}

let made: ReturnType<typeof build> | undefined;
let asked = false;
let last: [number, number, number] = [0, 0, 1 / 60];

/** Draw the standing frame again now: a WebGL canvas reads blank once the browser has taken its
 *  picture, so a copy of the stage (song change, style change) must ask for it fresh. */
export function repaint() {
	if (made && !made.lost()) made.draw(...last);
}

export function hall(): Hall | null {
	if (!made || made.lost()) {
		made?.stop();
		made = build();
	}
	// Refused: ask the app to allow it, and the next line tries again.
	if (!made && !asked) {
		asked = true;
		webglOn().catch(() => {});
	}
	return made;
}
