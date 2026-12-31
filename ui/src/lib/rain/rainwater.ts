// The water filling the window, drawn over the page on its own WebGL2 canvas: the body taking up
// light with depth, the caustic net the waves focus, shafts of light, the bright surface line with its
// foam, and the air rising through. The page shows through; what is behind the glass is bent and
// mirrored by RainGlass's own shader from the same surface.
import type { Bubble } from './flood.ts';

/** Surface samples are this many CSS pixels apart. */
export const STEP = 4;
const MOST = 40;

export interface WaterFrame {
	/** The window, CSS pixels. */
	w: number;
	h: number;
	time: number;
	/** How deep the water stands, CSS pixels. */
	depth: number;
	/** The surface's y every `STEP` pixels across. */
	surface: Float32Array;
	bubbles: Bubble[];
}

const VERT = `#version 300 es
in vec2 p; out vec2 uv;
void main() { uv = vec2(p.x, -p.y) * 0.5 + 0.5; gl_Position = vec4(p, 0.0, 1.0); }`;

const FRAG = `#version 300 es
precision highp float;
in vec2 uv; out vec4 colour;
uniform sampler2D uSurf;
uniform vec2 uSize;
uniform float uTime, uDepth;
uniform vec3 uBubble[${MOST}]; // x, y, radius
uniform int uCount;
float surf(float x) {
	float at = clamp(x / ${STEP}.0, 0.0, float(textureSize(uSurf, 0).x - 1));
	int i = int(at);
	int next = min(i + 1, textureSize(uSurf, 0).x - 1);
	return mix(texelFetch(uSurf, ivec2(i, 0), 0).r, texelFetch(uSurf, ivec2(next, 0), 0).r, fract(at));
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
	vec2 i = floor(p), f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
/** Light focused by a moving surface: the bright net on the floor of a pool. */
float caustic(vec2 at, float t) {
	vec2 p = mod(at * 6.28318, 6.28318) - 250.0;
	vec2 i = p;
	float c = 1.0;
	for (int n = 0; n < 4; n++) {
		float s = t * (1.0 - 3.5 / float(n + 1));
		i = p + vec2(cos(s - i.x) + sin(s + i.y), sin(s - i.y) + cos(s + i.x));
		c += 1.0 / length(vec2(p.x / (sin(i.x + s) / 0.005), p.y / (cos(i.y + s) / 0.005)));
	}
	return clamp(pow(abs(1.17 - pow(c / 4.0, 1.4)), 8.0), 0.0, 1.0);
}
/** Laid over what is there, straight alpha in, premultiplied out. */
void over(inout vec4 base, vec3 c, float a) {
	base = vec4(c * a, a) + base * (1.0 - a);
}
void main() {
	vec2 px = uv * uSize;
	float top = surf(px.x);
	float deep = px.y - top;
	float room = smoothstep(10.0, 90.0, uDepth);
	// The far side of the surface, seen across it: the same sea read the other way round, so a
	// smaller swell rolls behind the near one and the water has a top to it, not just an edge.
	float far = mix(top, surf(uSize.x - px.x), 0.6) - 11.0 * room;
	if (uDepth < 0.6 || (deep < -3.0 && px.y < far - 3.0)) { colour = vec4(0.0); return; }
	float slope = (surf(px.x + 4.0) - surf(px.x - 4.0)) / 8.0;
	float body = smoothstep(-0.7, 0.7, deep);
	float d = max(deep, 0.0);
	float down = clamp(d / max(uDepth, 1.0), 0.0, 1.0);
	// The sun: high above the window, left of the middle. across is how far from under it.
	float across = (px.x - uSize.x * 0.3) / (uSize.x * 0.34);
	float under = exp(-across * across);
	vec4 out_ = vec4(0.0);
	float back = (1.0 - body) * smoothstep(-1.0, 1.0, px.y - far);
	over(out_, mix(vec3(0.05, 0.2, 0.3), vec3(0.14, 0.42, 0.52), under), back * room * 0.24);
	over(out_, vec3(0.7, 0.9, 0.98), exp(-abs(px.y - far) * 1.3) * (1.0 - body) * room * (0.22 + 0.2 * under));
	// Clear teal at the top, sea blue below it, near black in the deep: red is taken first.
	vec3 tint = mix(vec3(0.05, 0.33, 0.45), vec3(0.01, 0.14, 0.28), smoothstep(0.0, 260.0, d));
	tint = mix(tint, vec3(0.003, 0.04, 0.105), smoothstep(160.0, 640.0, d));
	over(out_, tint, body * (0.11 + 0.25 * (1.0 - exp(-d / 240.0))));
	// The net of light, coarser and fainter further down, wavering with the surface above it.
	float net = caustic(vec2(px.x + slope * 60.0, deep * 1.4) / 260.0, uTime * 0.55);
	over(out_, vec3(0.64, 0.95, 0.98), body * net * room * (0.19 + 0.09 * under) * exp(-d / 230.0));
	// Shafts of sunlight, all spreading from the one sun and crossing as the surface moves.
	vec2 sun = vec2(uSize.x * 0.3, uSize.y - uDepth - uSize.y * 0.7);
	float ang = atan(px.x - sun.x, px.y - sun.y);
	float beam = noise(vec2(ang * 26.0 + uTime * 0.12, uTime * 0.22)) * 0.6
		+ noise(vec2(ang * 61.0 - uTime * 0.17, 5.0 + uTime * 0.31)) * 0.4;
	beam = smoothstep(0.4, 0.82, beam) * exp(-d / (110.0 + uDepth * 0.45)) * exp(-ang * ang * 1.1);
	over(out_, vec3(0.66, 0.93, 0.93), body * room * beam * smoothstep(0.0, 46.0, d) * 0.15);
	over(out_, vec3(0.5, 0.88, 0.9), body * room * under * exp(-d / 110.0) * 0.07);
	// Darker out to the sides the deeper it goes, as light thins away from the sun.
	float side = abs(uv.x - 0.5) * 2.0;
	over(out_, vec3(0.0, 0.015, 0.045), body * room * smoothstep(0.1, 1.0, down) * side * side * 0.22);
	// Specks hanging in the water, catching what light there is.
	vec2 cell = (px + vec2(uTime * 5.0, -uTime * 2.0)) / 38.0;
	vec2 id = floor(cell);
	float h = hash(id);
	if (h > 0.74) {
		vec2 at = vec2(hash(id + 3.1), hash(id + 7.7)) * 0.64 + 0.18
			+ 0.08 * vec2(sin(uTime * 0.7 + h * 40.0), cos(uTime * 0.5 + h * 23.0));
		float speck = smoothstep(1.7, 0.3, length(fract(cell) - at) * 38.0);
		over(out_, vec3(0.75, 0.92, 0.95), body * room * speck * smoothstep(20.0, 90.0, d) * (0.1 + 0.1 * under));
	}
	// Seen at a grazing angle the surface mirrors: a bright skin, brighter on the steep faces.
	float fresnel = 0.02 + 0.98 * pow(1.0 - 1.0 / sqrt(1.0 + slope * slope * 30.0), 5.0);
	over(out_, vec3(0.72, 0.9, 1.0), body * exp(-d / 9.0) * (0.22 + 0.5 * fresnel));
	over(out_, vec3(0.93, 0.98, 1.0), exp(-abs(deep) * 1.1) * 0.8);
	float foam = smoothstep(0.06, 0.22, abs(slope)) + 0.35;
	over(out_, vec3(0.95, 0.98, 1.0), smoothstep(0.62, 0.92, noise(vec2(px.x / 3.2 - uTime * 3.0, deep / 2.4 + uTime))) * exp(-abs(deep - 2.0) / 3.5) * foam * room * 0.7);
	// The sun's glitter, broken up on the crests under it.
	float glint = smoothstep(0.74, 0.94, noise(vec2(px.x / 2.6 + uTime * 7.0, uTime * 5.0)));
	over(out_, vec3(1.0, 0.99, 0.94), glint * under * room * exp(-abs(deep - 1.5) / 2.0) * 0.9);
	for (int i = 0; i < uCount; i++) {
		vec3 b = uBubble[i];
		vec2 d = px - b.xy;
		if (abs(d.x) > b.z + 2.0 || abs(d.y) > b.z + 2.0) continue;
		float r = length(d);
		over(out_, vec3(0.86, 0.97, 1.0), smoothstep(1.4, 0.0, abs(r - b.z)) * 0.7 + smoothstep(b.z, b.z - 1.0, r) * 0.1);
		over(out_, vec3(1.0), smoothstep(b.z * 0.42, 0.0, length(d + b.z * 0.38)) * 0.9);
	}
	colour = out_;
}`;

export function makeWater(canvas: HTMLCanvasElement) {
	const gl = canvas.getContext('webgl2', { alpha: true, premultipliedAlpha: true, antialias: false });
	if (!gl || gl.isContextLost()) return null;
	const program = gl.createProgram();
	if (!program) return null;
	const shaders: WebGLShader[] = [];
	for (const [type, source] of [
		[gl.VERTEX_SHADER, VERT],
		[gl.FRAGMENT_SHADER, FRAG]
	] as const) {
		const shader = gl.createShader(type);
		if (!shader) {
			for (const s of shaders) gl.deleteShader(s);
			gl.deleteProgram(program);
			return null;
		}
		gl.shaderSource(shader, source);
		gl.compileShader(shader);
		if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
			console.warn('water:', gl.getShaderInfoLog(shader));
			gl.deleteShader(shader);
			for (const s of shaders) gl.deleteShader(s);
			gl.deleteProgram(program);
			return null;
		}
		gl.attachShader(program, shader);
		shaders.push(shader);
	}
	gl.linkProgram(program);
	for (const s of shaders) gl.deleteShader(s);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
		console.warn('water:', gl.getProgramInfoLog(program));
		gl.deleteProgram(program);
		return null;
	}
	gl.useProgram(program);
	const buffer = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
	const p = gl.getAttribLocation(program, 'p');
	gl.enableVertexAttribArray(p);
	gl.vertexAttribPointer(p, 2, gl.FLOAT, false, 0, 0);
	const surfTex = gl.createTexture();
	gl.activeTexture(gl.TEXTURE0);
	gl.bindTexture(gl.TEXTURE_2D, surfTex);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
	const at = (name: string) => gl.getUniformLocation(program, name);
	gl.uniform1i(at('uSurf'), 0);
	const size = at('uSize');
	const time = at('uTime');
	const depth = at('uDepth');
	const bubble = at('uBubble');
	const count = at('uCount');
	const bubbles = new Float32Array(MOST * 3);
	let dry = false;
	let surfLen = 0;
	let disposed = false;

	return {
		draw(s: WaterFrame) {
			if (disposed || gl.isContextLost() || !s.surface.length) return;
			// A dry window needs clearing once, not thirty times a second.
			if (s.depth < 0.6) {
				if (dry) return;
				dry = true;
				gl.clearColor(0, 0, 0, 0);
				gl.clear(gl.COLOR_BUFFER_BIT);
				return;
			}
			dry = false;
			// Soft stuff: the window's own pixels are resolution enough.
			const [w, h] = [Math.max(1, Math.round(s.w)), Math.max(1, Math.round(s.h))];
			if (canvas.width !== w || canvas.height !== h) {
				canvas.width = w;
				canvas.height = h;
				gl.viewport(0, 0, w, h);
			}
			gl.activeTexture(gl.TEXTURE0);
			gl.bindTexture(gl.TEXTURE_2D, surfTex);
			if (s.surface.length === surfLen) {
				gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, s.surface.length, 1, gl.RED, gl.FLOAT, s.surface);
			} else {
				surfLen = s.surface.length;
				gl.texImage2D(gl.TEXTURE_2D, 0, gl.R32F, surfLen, 1, 0, gl.RED, gl.FLOAT, s.surface);
			}
			const n = Math.min(MOST, s.bubbles.length);
			for (let i = 0; i < n; i++) bubbles.set([s.bubbles[i].x, s.bubbles[i].y, s.bubbles[i].r], i * 3);
			gl.uniform2f(size, s.w, s.h);
			gl.uniform1f(time, s.time);
			gl.uniform1f(depth, s.depth);
			gl.uniform3fv(bubble, bubbles);
			gl.uniform1i(count, n);
			gl.drawArrays(gl.TRIANGLES, 0, 3);
		},
		dispose() {
			if (disposed) return;
			disposed = true;
			if (!gl.isContextLost()) {
				if (surfTex) gl.deleteTexture(surfTex);
				if (buffer) gl.deleteBuffer(buffer);
				gl.deleteProgram(program);
			}
		}
	};
}