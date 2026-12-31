// The song's own cover poured out as a slow liquid behind the words.
// Sampul di-bake 1x per lagu; dilengkapi fallback bilinear downscale-upscale untuk WebKitGTK
// (Linux) di mana `CanvasRenderingContext2D.filter` diabaikan secara diam-diam.
const W = 128;
const H = 72;
const STAMP = 96;
const BLUR_TINY = 14;

export function pour(canvas: HTMLCanvasElement) {
	canvas.width = W;
	canvas.height = H;
	const g = canvas.getContext('2d', { alpha: false })!;
	const baked = document.createElement('canvas');
	baked.width = baked.height = STAMP;
	const bg = baked.getContext('2d')!;
	const tiny = document.createElement('canvas');
	tiny.width = tiny.height = BLUR_TINY;
	const tg = tiny.getContext('2d')!;
	let bakedFor = '';
	let hasBaked = false;
	let t = 0;
	let push = 0;

	function bake(cover: HTMLImageElement) {
		const key = cover.currentSrc || cover.src;
		if (hasBaked && key === bakedFor) return;
		bakedFor = key;
		bg.clearRect(0, 0, STAMP, STAMP);
		bg.save();
		let filtered = false;
		try {
			if ('filter' in bg) {
				bg.filter = 'blur(5px) saturate(2.25) contrast(1.14)';
				filtered = bg.filter !== 'none' && bg.filter !== '';
			}
			if (filtered) {
				bg.drawImage(cover, -6, -6, STAMP + 12, STAMP + 12);
			}
		} catch {
			filtered = false;
		}
		if (!filtered) {
			// Fallback blur bilinear murah untuk WebKitGTK tanpa Canvas 2D filter.
			bg.filter = 'none';
			tg.clearRect(0, 0, BLUR_TINY, BLUR_TINY);
			tg.imageSmoothingEnabled = true;
			tg.drawImage(cover, -1, -1, BLUR_TINY + 2, BLUR_TINY + 2);
			bg.imageSmoothingEnabled = true;
			bg.drawImage(tiny, 0, 0, STAMP, STAMP);
		}
		bg.restore();
		hasBaked = true;
	}

	return {
		stir(by: number) {
			push = Math.min(3, push + by);
		},
		frame(dt: number, cover: HTMLImageElement | undefined, bright: boolean, bloom = 0) {
			t += dt * (1 + push * 2.5);
			push *= Math.exp(-dt * 3);
			g.globalCompositeOperation = 'source-over';
			g.fillStyle = '#0e0d0c';
			g.fillRect(0, 0, W, H);
			if (!cover?.naturalWidth) return;
			bake(cover);
			g.drawImage(baked, -W * 0.15, -W * 0.45, W * 1.3, W * 1.3);
			for (let k = 0; k < 3; k++) {
				const size = W * (0.85 - k * 0.17);
				g.save();
				g.translate(W * (0.5 + 0.38 * Math.sin(t * 0.13 + k * 2.1)), H * (0.5 + 0.42 * Math.cos(t * 0.1 + k * 1.4)));
				g.rotate(t * (0.07 + k * 0.03) * (k % 2 ? -1 : 1) + k * 1.9);
				g.globalAlpha = 0.72;
				g.drawImage(baked, -size / 2, -size / 2, size, size);
				g.restore();
			}
			g.globalAlpha = 1;
			g.fillStyle = `rgb(8 6 10 / ${bright ? 0.22 : 0.38})`;
			g.fillRect(0, 0, W, H);
			g.globalCompositeOperation = 'screen';
			const lift = Math.min(0.24, push * 0.07 + bloom * 0.16);
			for (const [rgb, phase] of [
				['255 190 120', 0],
				['130 160 255', 3.1]
			] as const) {
				const x = W * (0.5 + 0.55 * Math.sin(t * 0.21 + phase));
				const y = H * (0.35 + 0.4 * Math.cos(t * 0.16 + phase));
				const pool = g.createRadialGradient(x, y, 0, x, y, W * (0.4 + push * 0.05 + bloom * 0.08));
				pool.addColorStop(0, `rgb(${rgb} / ${(0.32 + lift).toFixed(3)})`);
				pool.addColorStop(1, `rgb(${rgb} / 0)`);
				g.fillStyle = pool;
				g.fillRect(0, 0, W, H);
			}
			g.globalCompositeOperation = 'source-over';
		}
	};
}