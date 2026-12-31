// <lantun-logo>: the Lantun mark, alive. One file, no dependencies, drop it in any page.
//
//   <script src="lantun-logo.js"></script>
//   <lantun-logo style="width:200px;height:200px"></lantun-logo>
//
//   mode="intro"  (default) L rises, the ball buds off it, lands, bounces to rest, then idles
//   mode="loop"   endless: the ball comes out of the L's body, bounces and melts back in
//                 (seamless, period 2.4 s), for loading states
//   mode="still"  the resting logo
//   bare          no coral tile, only L and ball
//   interactive   leans towards the pointer (light and depth follow), click replays
//   speed="1.5"   playback rate
//   --lantun-tile / --lantun-ink / --lantun-ball   colours
//   el.play()  el.seek(seconds)  el.snapshot(seconds) -> PNG data URL  el.duration
//
// One WebGL2 fragment shader over signed distance fields: inflated dough for the L, a glass marble for
// the ball, GGX lighting, a graded output. Without WebGL2 it stays a still SVG.
// Each element owns a GL context (browsers allow about 16), so use it for hero spots, not list rows.
(() => {
	// Same outline as LogoMark.svelte and favicon.svg; lantun-logo.check.mjs fails if they drift.
	const FOOT =
		'M50 44C50 30 92 24 95 42L104 108C106 122 116 123 132 119C160 113 180 126 178 146C176 170 146 172 108 171C66 170 48 162 48 132Z';
	const TILE = 'M100 2C172 2 198 28 198 100S172 198 100 198 2 172 2 100 28 2 100 2Z';
	const DUR = 2.5;
	const PERIOD = 2.4;

	const clamp = (v) => Math.min(1, Math.max(0, v));
	const smooth = (v) => ((v = clamp(v)), v * v * (3 - 2 * v));
	const lerp = (a, b, u) => a + (b - a) * u;
	const spring = (s, damp, freq) => (s <= 0 ? 0 : 1 - Math.exp(-damp * s) * Math.cos(freq * s));
	const wobble = (s) => (s <= 0 ? 0 : Math.exp(-9 * s) * Math.sin(20 * s));

	/** Everything that moves, at time t, in the 200x200 logo space. Pure. */
	function pose(t, mode = 'intro') {
		const out = { tile: [1, 1], l: [1, 1, 0, 1], ball: [146, 70, 23, 0], tint: 1, squash: 0, splash: [0, 0] };
		if (mode === 'still') return out;
		// the L gives way under a landing; a `splash` of dough flies off if it was hard enough
		const hit = (since, splash = 0) => {
			const w = wobble(since);
			out.l[0] *= 1 + 0.12 * w;
			out.l[1] *= 1 - 0.16 * w;
			out.l[2] += 0.035 * w;
			if (splash && since >= 0 && since < 0.36) out.splash = [since, splash];
		};
		const ball = out.ball;
		// The ball swells out of the stem, stretches a neck, snaps off and falls onto the foot.
		// `s` counts from the moment it starts to show; it lands at 0.85.
		const born = (s) => {
			if (s < 0) return ball.splice(0, 4, 72, 70, 0, 0);
			out.tint = smooth((s - 0.3) / 0.32);
			if (s < 0.35) {
				const e = smooth(s / 0.35);
				ball.splice(0, 4, lerp(72, 82, e), lerp(70, 30, e), 23 * e, 30);
			} else {
				const u = (s - 0.35) / 0.5;
				ball.splice(0, 4, lerp(82, 146, u), 30 - 20 * u + 86 * u * u, 23, 30 * (1 - smooth((u - 0.55) / 0.35)));
			}
		};
		// on the foot: flattened and gooey for 0.07 s
		const contact = (s, force) => {
			out.squash = force * Math.sin((Math.PI * s) / 0.07);
			ball[1] = 96 + 8 * out.squash; // deep enough to meet the foot as it gives way
			ball[3] = 7 * out.squash;
		};

		if (mode === 'loop') {
			const c = ((t % PERIOD) + PERIOD) % PERIOD;
			const air = (u, height) => 96 - 4 * height * u * (1 - u);
			if (c < 0.85) born(c);
			else if (c < 0.92) contact(c - 0.85, 1);
			else if (c < 1.42) ball[1] = air((c - 0.92) / 0.5, 44);
			else if (c < 1.49) contact(c - 1.42, 0.6);
			else if (c < 1.79) ball[1] = air((c - 1.49) / 0.3, 18);
			else {
				// back into the body: sinks into the foot, turns cream again and shrinks to nothing
				const e = smooth((c - 1.79) / 0.55);
				ball.splice(0, 4, 146, lerp(96, 142, e), 23 * (1 - smooth((c - 2.0) / 0.34)), 32 * e);
				out.tint = 1 - smooth((c - 1.85) / 0.35);
			}
			hit(c - 0.85, 1);
			hit(c - 1.42, 0.6);
			hit(c - 2.0);
			return out;
		}

		out.tile = [0.6 + 0.4 * spring(t, 9, 11), clamp(t / 0.14)];
		const rise = spring(t - 0.15, 8, 12);
		out.l = [1 / Math.sqrt(Math.max(rise, 0.45)), Math.max(rise, 0.02), 0, clamp((t - 0.15) / 0.08)];

		if (t < 1.55) born(t - 0.7);
		else if (t < 1.62) contact(t - 1.55, 1);
		else if (t < 2.25) {
			const u = (t - 1.62) / 0.63;
			ball[1] = lerp(96, 70, u) - 120 * u * (1 - u);
		} else {
			// a sine, so it leaves y = 70 at the speed the ball arrived with
			ball[1] = 70 + 8.3 * Math.exp(-9 * (t - 2.25)) * Math.sin(18 * (t - 2.25));
		}
		hit(t - 1.55, 1);

		if (t >= DUR) {
			// Idle: breathe and float; every six seconds the ball taps the foot again.
			const s = t - DUR;
			const c = s % 6;
			const calm = smooth(c / 0.4) * (1 - smooth((c - 4.2) / 0.4));
			const breath = Math.sin((s * Math.PI * 2) / 3.4);
			out.l[1] *= 1 + 0.012 * breath;
			ball[1] += 2.5 * breath * calm;
			const w = (c - 4.6) / 0.9;
			if (w > 0 && w < 0.45) ball[1] += 26 * (w / 0.45) ** 2;
			else if (w >= 0.45 && w < 0.52) {
				out.squash = Math.sin((Math.PI * (w - 0.45)) / 0.07);
				ball[1] += 26 + 8 * out.squash;
				ball[3] = 7 * out.squash;
			} else if (w >= 0.52 && w < 1) {
				const v = (w - 0.52) / 0.48;
				ball[1] += 26 * (1 - v) - 32 * v * (1 - v);
			}
			hit(c - 5.0, 0.7);
		}
		return out;
	}

	// Four beads of dough thrown off a landing: x, y, radius each.
	function beads([since, force]) {
		const out = new Float32Array(12);
		if (!force) return out;
		const size = 4.6 * force * (1 - smooth(since / 0.36));
		[[-78, -118, 1], [-34, -160, 0.7], [46, -150, 0.85], [88, -96, 0.6]].forEach(([vx, vy, k], i) => {
			out.set([146 + vx * since, 120 + vy * force * since + 360 * since * since, size * k], i * 3);
		});
		return out;
	}

	// ---- signed distance fields: exact distance to each outline, sampled once ----
	const N = 256;
	function field(d, out, channel) {
		const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
		path.setAttribute('d', d);
		const length = path.getTotalLength();
		const pts = Array.from({ length: 128 }, (_, i) => path.getPointAtLength((i / 128) * length));
		const xs = pts.map((p) => p.x);
		const ys = pts.map((p) => p.y);
		for (let j = 0; j < N; j++) {
			const y = ((j + 0.5) * 200) / N;
			for (let i = 0; i < N; i++) {
				const x = ((i + 0.5) * 200) / N;
				let best = Infinity;
				let inside = false;
				for (let a = 0, b = 127; a < 128; b = a++) {
					const ex = xs[b] - xs[a];
					const ey = ys[b] - ys[a];
					const wx = x - xs[a];
					const wy = y - ys[a];
					const h = clamp((wx * ex + wy * ey) / (ex * ex + ey * ey || 1));
					best = Math.min(best, (wx - ex * h) ** 2 + (wy - ey * h) ** 2);
					if (ys[a] > y !== ys[b] > y && x < xs[a] + (ex * (y - ys[a])) / ey) inside = !inside;
				}
				out[(j * N + i) * 2 + channel] = inside ? -Math.sqrt(best) : Math.sqrt(best);
			}
		}
	}
	let fields; // both outlines, computed once for every element on the page
	function sdfData() {
		if (!fields) {
			fields = new Float32Array(N * N * 2);
			field(TILE, fields, 0);
			field(FOOT, fields, 1);
		}
		return fields;
	}

	const VERT = `#version 300 es
	void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;

	const FRAG = `#version 300 es
	precision highp float;
	uniform sampler2D uSdf;
	uniform float uPx, uSpin;
	uniform vec3 uTile;     // scale, alpha, bare
	uniform vec4 uL;        // sx, sy, skew, alpha
	uniform vec4 uBall;     // x, y, r, neck
	uniform vec4 uSmear;    // axis, stretch, tint
	uniform vec3 uDrop[4];  // beads of dough: x, y, r
	uniform vec2 uLight, uShift;
	uniform vec3 cTile, cInk, cBall;
	out vec4 o;

	float hash(vec2 p) {
		p = fract(p * vec2(123.34, 456.21));
		p += dot(p, p + 45.32);
		return fract(p.x * p.y);
	}
	float noise(vec2 p) {
		vec2 i = floor(p), f = fract(p);
		f = f * f * (3.0 - 2.0 * f);
		return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + 1.0), f.x), f.y);
	}
	vec2 sdf(vec2 p) {
		vec2 uv = p / 200.0;
		return texture(uSdf, uv).rg + length(uv - clamp(uv, 0.0, 1.0)) * 200.0;
	}
	// p in the L's own space, so its grain squashes with it
	vec2 local(vec2 p) {
		vec2 a = vec2(108.0, 171.0), q = p - a;
		q.x += uL.z * q.y;
		return a + q / uL.xy;
	}
	float ball(vec2 p) {
		if (uBall.z <= 0.0) return 1000.0;
		vec2 d = p - uBall.xy;
		vec2 e = vec2(dot(d, uSmear.xy) / uSmear.z, dot(d, vec2(-uSmear.y, uSmear.x)) * sqrt(uSmear.z));
		return (length(e) - uBall.z) * min(uSmear.z, 1.0 / sqrt(uSmear.z));
	}
	// distance to everything melted together; y = how much of this point is dough
	vec2 scene(vec2 p) {
		float a = sdf(local(p)).g * min(uL.x, uL.y);
		for (int i = 0; i < 4; i++) {
			if (uDrop[i].z <= 0.0) continue;
			float b = length(p - uDrop[i].xy) - uDrop[i].z;
			float h = clamp(0.5 + 0.5 * (b - a) / 6.0, 0.0, 1.0);
			a = mix(b, a, h) - 6.0 * h * (1.0 - h);
		}
		float b = ball(p), k = max(uBall.w, 0.001);
		float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
		return vec2(mix(b, a, h) - k * h * (1.0 - h), h);
	}

	// the normal of an edge rounded over 'radius' units
	vec3 rounded(vec2 grad, float d, float radius, float lift) {
		float t = clamp(-d / radius, 0.05, 1.0);
		float slope = min((1.0 - t) / sqrt(t * (2.0 - t)), 3.0);
		return normalize(vec3(grad / max(length(grad), 0.001) * slope * lift, 1.0));
	}
	// GGX key light, neutral ambient with the coral floor bouncing into the lower faces
	vec3 lit(vec3 albedo, float rough, vec3 n, vec3 key) {
		vec3 bounce = pow(cTile, vec3(2.2));
		vec3 h = normalize(key + vec3(0.0, 0.0, 1.0));
		float nl = max(dot(n, key), 0.0), nv = max(n.z, 0.05), nh = max(dot(n, h), 0.0);
		float a2 = pow(rough, 4.0), k = (rough + 1.0) * (rough + 1.0) / 8.0;
		float D = a2 / (3.14159 * pow(nh * nh * (a2 - 1.0) + 1.0, 2.0));
		float G = 0.25 / ((nv * (1.0 - k) + k) * (nl * (1.0 - k) + k));
		float F = 0.04 + 0.96 * pow(1.0 - h.z, 5.0);
		vec3 sun = vec3(1.0, 0.96, 0.9) * 0.82;
		vec3 amb = vec3(0.41) + max(n.y, 0.0) * bounce * 0.55 + max(-n.y, 0.0) * vec3(0.05, 0.08, 0.15);
		return albedo * (amb + sun * nl) + D * G * F * sun * nl * 3.14159 + pow(1.0 - n.z, 3.0) * bounce * 0.22;
	}
	// highlights roll off, then contrast, saturation and a warm-light / cool-shadow split
	vec3 grade(vec3 c) {
		c = min(c, 0.88) + 0.12 * (1.0 - exp(-max(c - 0.88, 0.0) / 0.12));
		c = pow(c, vec3(1.0 / 2.2));
		c = mix(c, c * c * (3.0 - 2.0 * c), 0.2);
		float l = dot(c, vec3(0.299, 0.587, 0.114));
		c = mix(vec3(l), c, 1.07);
		c += (1.0 - l) * (1.0 - l) * vec3(-0.012, 0.0, 0.024) + l * l * vec3(0.012, 0.004, -0.01);
		return clamp(c + (hash(gl_FragCoord.xy) - 0.5) / 255.0, 0.0, 1.0);
	}

	void main() {
		// view is -8..208 so the overshoot has room
		float aa = 216.0 / uPx;
		float fine = clamp(1.8 - aa, 0.0, 1.0); // grain fades out at small sizes instead of crawling
		vec2 p = vec2(gl_FragCoord.x, uPx - gl_FragCoord.y) * aa - 8.0;
		vec3 key = normalize(vec3(uLight, 0.9));
		o = vec4(0.0);

		// the tile: a matte coral slab with a rounded rim, a pool of light and soft shadows
		vec2 q = (p - 100.0 - uShift) / uTile.x + 100.0;
		float td = sdf(q).r * uTile.x;
		float cover = clamp(0.5 - td / aa, 0.0, 1.0) * uTile.y * (1.0 - uTile.z);
		if (cover > 0.0) {
			vec2 g = vec2(sdf(q + vec2(2.0, 0.0)).r - sdf(q - vec2(2.0, 0.0)).r, sdf(q + vec2(0.0, 2.0)).r - sdf(q - vec2(0.0, 2.0)).r);
			float tooth = (noise(q * 0.75) - 0.5) * 0.11 * fine + (noise(q * 0.045) - 0.5) * 0.09;
			vec3 col = lit(pow(cTile, vec3(2.2)) * (1.0 + tooth), 0.55, rounded(g, td, 11.0, 0.7), key);
			col *= 1.14 - 0.3 * smoothstep(0.0, 1.0, length(p - vec2(58.0, 46.0)) / 185.0);
			float cast_ = 1.0 - smoothstep(-6.0, 16.0, scene(p + uLight * 15.0).x);
			float touch = 1.0 - smoothstep(0.0, 9.0, scene(p).x);
			col *= mix(vec3(1.0), vec3(0.4, 0.2, 0.27), max(cast_ * 0.62, touch * 0.4) * uL.w);
			o = vec4(grade(col) * cover, cover);
		}

		vec2 s = scene(p);
		float fa = clamp(0.5 - s.x / aa, 0.0, 1.0) * uL.w;
		if (fa <= 0.0) return;
		float wl = smoothstep(0.3, 0.7, s.y);
		vec2 grad = vec2(
			scene(p + vec2(3.0, 0.0)).x - scene(p - vec2(3.0, 0.0)).x,
			scene(p + vec2(0.0, 3.0)).x - scene(p - vec2(0.0, 3.0)).x
		);
		vec3 n = rounded(grad, s.x, 21.0, 0.85);

		// dough: inflated, faintly mottled and grainy
		vec2 lp = local(p);
		vec2 bump = vec2(noise(lp * 0.55 + vec2(0.5, 0.0)) - noise(lp * 0.55 - vec2(0.5, 0.0)), noise(lp * 0.55 + vec2(0.0, 0.5)) - noise(lp * 0.55 - vec2(0.0, 0.5)));
		vec3 dough = pow(cInk, vec3(2.2)) * (1.0 + (noise(lp * 0.08) - 0.5) * 0.09);
		vec3 nd = normalize(n + vec3(bump * 0.24 * fine, 0.0));

		// marble: a true sphere, with a swirl inside that rolls as it travels
		vec2 d = p - uBall.xy, perp = vec2(-uSmear.y, uSmear.x);
		vec2 e = vec2(dot(d, uSmear.xy) / uSmear.z, dot(d, perp) * sqrt(uSmear.z)) / max(uBall.z, 0.001);
		vec2 face = uSmear.xy * e.x + perp * e.y;
		vec3 ns = vec3(face, sqrt(max(1.0 - dot(face, face), 0.0)));
		vec2 roll = mat2(cos(uSpin), sin(uSpin), -sin(uSpin), cos(uSpin)) * face / (0.55 + 0.45 * ns.z);
		float vein = smoothstep(0.55, 0.98, sin(roll.x * 3.4 + sin(roll.y * 4.2 + roll.x * 2.0) * 1.7));
		vec3 marble = pow(cBall, vec3(2.2)) + vein * vec3(0.012, 0.085, 0.075) * ns.z;
		marble += smoothstep(0.8, 1.0, noise(roll * 11.0)) * 0.05 * fine;

		float isBall = (1.0 - wl) * step(0.001, uBall.z);
		n = normalize(mix(nd, ns, isBall));
		vec3 albedo = mix(dough, mix(marble, dough, 1.0 - uSmear.w), isBall);
		vec3 col = lit(albedo, mix(0.44, 0.2, isBall), n, key);

		// the marble mirrors a studio softbox (where the flat logo has its highlight) and the floor
		vec3 r = reflect(vec3(0.0, 0.0, -1.0), n);
		vec2 off = (r.xy - vec2(-0.53, -0.62)) * vec2(1.0, 1.45);
		float gloss = isBall * uSmear.w;
		col = mix(col, pow(cInk, vec3(2.2)) * 1.25, (1.0 - smoothstep(0.3, 0.42, length(off))) * gloss * step(12.0, uBall.z));
		col += pow(cTile, vec3(2.2)) * smoothstep(0.15, 0.95, r.y) * (0.06 + 0.5 * pow(1.0 - n.z, 2.0)) * gloss;

		// the marble shades the dough it flies over
		float under = (1.0 - smoothstep(-7.0, 10.0, ball(p + uLight * 13.0))) * (1.0 - isBall);
		col *= mix(vec3(1.0), vec3(0.56, 0.42, 0.42), under * 0.55 * uSmear.w);

		o = vec4(grade(col) * fa, fa) + o * (1.0 - fa);
	}`;

	if (typeof customElements === 'undefined') {
		globalThis.LantunLogo = { pose, DUR, PERIOD, FOOT };
		return;
	}

	const STILL_SVG = `<svg viewBox="-8 -8 216 216" aria-hidden="true"><path class="tile" d="${TILE}"/><path class="ink" d="${FOOT}"/><circle class="dot" cx="146" cy="70" r="23"/><ellipse class="ink" cx="139" cy="62" rx="7" ry="5"/></svg>`;
	const STYLE = `<style>:host{display:inline-block;width:200px;height:200px;contain:strict}
		:host([interactive]){cursor:pointer}
		canvas,svg{display:block;width:100%;height:100%}
		.tile{fill:var(--lantun-tile,#ff6f59)}.ink{fill:var(--lantun-ink,#fff4e4)}.dot{fill:var(--lantun-ball,#14211f)}
		:host([bare]) .tile{display:none}</style>`;

	class LantunLogo extends HTMLElement {
		static observedAttributes = ['mode', 'speed', 'bare'];

		constructor() {
			super();
			this.attachShadow({ mode: 'open' });
		}

		get mode() {
			return this.getAttribute('mode') || 'intro';
		}
		get duration() {
			return this.mode === 'loop' ? PERIOD : DUR;
		}

		connectedCallback() {
			if (!this.hasAttribute('aria-hidden')) {
				this.setAttribute('role', 'img');
				this.setAttribute('aria-label', this.getAttribute('aria-label') || 'Lantun');
			}
			this.shadowRoot.innerHTML = STYLE + STILL_SVG;
			this._still = matchMedia('(prefers-reduced-motion: reduce)');
			this._lean = [0, 0];
			this._aim = [0, 0];
			this._held = null;
			this._seen = true;
			this._t0 = performance.now();
			if (!this._setup()) return;
			this._wake = () => this._schedule();
			this._resize = new ResizeObserver(() => this._draw(this._time()));
			this._resize.observe(this);
			this._watch = new IntersectionObserver(([e]) => {
				this._seen = e.isIntersecting;
				this._schedule();
			});
			this._watch.observe(this);
			document.addEventListener('visibilitychange', this._wake);
			this._still.addEventListener('change', this._wake);
			this.onpointermove = (e) => {
				if (!this.hasAttribute('interactive')) return;
				const r = this.getBoundingClientRect();
				this._aim = [((e.clientX - r.left) / r.width) * 2 - 1, ((e.clientY - r.top) / r.height) * 2 - 1];
			};
			this.onpointerleave = () => (this._aim = [0, 0]);
			this.onclick = () => this.hasAttribute('interactive') && this.play();
			this._draw(this._time());
			this._schedule();
		}

		disconnectedCallback() {
			cancelAnimationFrame(this._raf);
			this._raf = 0;
			this._resize?.disconnect();
			this._watch?.disconnect();
			document.removeEventListener('visibilitychange', this._wake);
			this._still?.removeEventListener('change', this._wake);
			const gl = this._gl;
			this._gl = null;
			gl?.getExtension('WEBGL_lose_context')?.loseContext();
		}

		attributeChangedCallback() {
			if (this._gl) this.play();
		}

		play() {
			this._held = null;
			this._t0 = performance.now();
			this._schedule();
		}
		seek(t) {
			this._held = t;
			cancelAnimationFrame(this._raf);
			this._raf = 0;
			this._draw(t);
		}
		snapshot(t = this.duration) {
			this.seek(t);
			return this._canvas?.toDataURL('image/png');
		}

		_setup() {
			const canvas = document.createElement('canvas');
			const gl = canvas.getContext('webgl2', { antialias: false });
			if (!gl) return false;
			const prog = gl.createProgram();
			for (const [type, src] of [
				[gl.VERTEX_SHADER, VERT],
				[gl.FRAGMENT_SHADER, FRAG]
			]) {
				const sh = gl.createShader(type);
				gl.shaderSource(sh, src);
				gl.compileShader(sh);
				gl.attachShader(prog, sh);
			}
			gl.linkProgram(prog);
			if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
				console.warn('lantun-logo:', gl.getAttachedShaders(prog).map((s) => gl.getShaderInfoLog(s)).join(''));
				return false;
			}
			gl.useProgram(prog);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG16F, N, N, 0, gl.RG, gl.FLOAT, sdfData());
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
			this._u = {};
			for (const n of ['uPx', 'uSpin', 'uTile', 'uL', 'uBall', 'uSmear', 'uDrop', 'uLight', 'uShift', 'cTile', 'cInk', 'cBall'])
				this._u[n] = gl.getUniformLocation(prog, n);
			const css = getComputedStyle(this);
			const norm = document.createElement('canvas').getContext('2d');
			for (const [u, name, fallback] of [
				['cTile', '--lantun-tile', '#ff6f59'],
				['cInk', '--lantun-ink', '#fff4e4'],
				['cBall', '--lantun-ball', '#14211f']
			]) {
				norm.fillStyle = fallback;
				norm.fillStyle = css.getPropertyValue(name).trim() || fallback;
				const n = parseInt(norm.fillStyle.slice(1), 16);
				gl.uniform3f(this._u[u], (n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255);
			}
			canvas.addEventListener('webglcontextlost', () => {
				if (this._gl !== gl) return; // our own loseContext on disconnect
				this._gl = null;
				this.shadowRoot.innerHTML = STYLE + STILL_SVG;
			});
			this.shadowRoot.querySelector('svg').replaceWith(canvas);
			this._gl = gl;
			this._canvas = canvas;
			return true;
		}

		_time() {
			if (this._held !== null) return this._held;
			if (this._still.matches || this.mode === 'still') return DUR;
			const speed = Number(this.getAttribute('speed')) || 1;
			return ((performance.now() - this._t0) / 1000) * speed;
		}

		_schedule() {
			if (this._raf || !this._gl) return;
			this._raf = requestAnimationFrame((now) => {
				this._raf = 0;
				const moving = this._held === null && !this._still.matches && this.mode !== 'still';
				const t = this._time();
				// half rate once it is only idling
				if (!(moving && this.mode === 'intro' && t > DUR && now - this._last < 30)) {
					this._last = now;
					this._draw(t);
				}
				if (moving && this._seen && !document.hidden) this._schedule();
			});
		}

		_draw(t) {
			const gl = this._gl;
			if (!gl) return;
			const px = Math.min(2048, Math.max(1, Math.round(this.clientWidth * devicePixelRatio)));
			if (this._canvas.width !== px) this._canvas.width = this._canvas.height = px;
			const rest = this.mode === 'still' || (this._still.matches && this._held === null);
			const mode = rest ? 'still' : this.mode;
			const p = pose(t, mode);
			const was = pose(t - 1 / 60, mode);
			const vx = (p.ball[0] - was.ball[0]) * 60;
			const vy = (p.ball[1] - was.ball[1]) * 60;
			const speed = Math.hypot(vx, vy);
			// squash on contact, otherwise stretch along the way it is travelling
			const smear =
				p.squash > 0
					? [0, 1, 1 - 0.22 * p.squash]
					: speed > 1
						? [vx / speed, vy / speed, 1 + Math.min(speed / 1400, 0.28)]
						: [0, 1, 1];
			const lean = this._lean;
			lean[0] += (this._aim[0] - lean[0]) * 0.12;
			lean[1] += (this._aim[1] - lean[1]) * 0.12;
			// once at rest the key light drifts, so the surfaces never look frozen
			const drift = mode === 'intro' ? smooth((t - DUR) / 2) * 0.16 : 0;
			const u = this._u;
			gl.viewport(0, 0, px, px);
			gl.uniform1f(u.uPx, px);
			gl.uniform1f(u.uSpin, (p.ball[0] - 146) / 23);
			gl.uniform3f(u.uTile, p.tile[0], p.tile[1], this.hasAttribute('bare') ? 1 : 0);
			gl.uniform4f(u.uL, p.l[0], p.l[1], p.l[2] + lean[0] * 0.05, p.l[3]);
			gl.uniform4f(u.uBall, p.ball[0] + lean[0] * 4, p.ball[1] + lean[1] * 3, p.ball[2], p.ball[3]);
			gl.uniform4f(u.uSmear, smear[0], smear[1], smear[2], p.tint);
			gl.uniform3fv(u.uDrop, beads(p.splash));
			gl.uniform2f(u.uLight, -0.5 + lean[0] * 0.7 + drift * Math.sin(t * 0.8), -0.7 + lean[1] * 0.5 + drift * Math.cos(t * 0.55));
			gl.uniform2f(u.uShift, -lean[0] * 2, -lean[1] * 2); // the tile sits further back than the ball
			gl.clearColor(0, 0, 0, 0);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.drawArrays(gl.TRIANGLES, 0, 3);
		}
	}

	globalThis.LantunLogo = { pose, DUR, PERIOD, FOOT };
	if (!customElements.get('lantun-logo')) customElements.define('lantun-logo', LantunLogo);
})();
