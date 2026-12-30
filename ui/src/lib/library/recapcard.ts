// The Recap's share card: a 1080x1920 story image drawn on a canvas, saved or copied as a PNG.
// Drawn by hand, not captured from the slides: none of the three webviews can screenshot its own
// page, and a DOM-to-SVG copy taints the canvas on WebKit. Covers load with CORS (googleusercontent
// and ytimg allow it, see `artroom.svelte.ts`, and so does Tauri's asset protocol, which serves a
// downloaded song's cover); anything else is never drawn, so the canvas can't taint and `toBlob`
// can't throw.
// The Recap's own stage, the same for everyone whatever their theme: dark, lit by the song's cover,
// the app's glass and type. The image leaves the app.
import { MARK, MARK_WIDTH } from '../components/shell/LogoMark.svelte';
import { flowChips } from './recap.ts';

export interface Card {
	/** "Recap 2026" */
	heading: string;
	/** Already formatted: "18,572" */
	minutes: string;
	minutesLabel: string;
	songLabel: string;
	song: { title: string; artist: string; cover?: string };
	artistsLabel: string;
	artists: string[];
	songsLabel: string;
	songs: string[];
	/** Bottom right, the listener type. */
	badge?: string;
	/** Chips above the footer, each only when set and when it fits in two rows; they trim the lists
	 *  to four rows, or three when they need the second row. Already formatted: "Busiest month: July". */
	busiestMonth?: string;
	bestStreak?: string;
	discovery?: string;
	/** The one filled chip: "+24% vs last year". */
	change?: string;
}

const W = 1080;
const H = 1920;
const PAD = 88;
const BG = '#0b0c0f';
const INK = '#eef2f1';
const DIM = 'rgba(238,242,241,0.65)';
const TEAL = '#7fe0c6';
const FONT = "'Google Sans Variable', ui-sans-serif, sans-serif";
/** The handwriting of the Recap's margin notes. */
const HAND = "'Caveat Variable', 'Google Sans Variable', cursive";

const load = (src: string) =>
	new Promise<HTMLImageElement | null>((done) => {
		const img = new Image();
		let settled = false;
		const finish = (out: HTMLImageElement | null) => {
			if (settled) return;
			settled = true;
			clearTimeout(timer);
			img.onload = img.onerror = null;
			done(out);
		};
		const timer = setTimeout(() => finish(null), 10_000);
		img.crossOrigin = 'anonymous';
		img.onload = () => finish(img);
		img.onerror = () => finish(null);
		img.src = src;
	});

function rounded(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
	ctx.beginPath();
	ctx.moveTo(x + r, y);
	ctx.arcTo(x + w, y, x + w, y + h, r);
	ctx.arcTo(x + w, y + h, x, y + h, r);
	ctx.arcTo(x, y + h, x, y, r);
	ctx.arcTo(x, y, x + w, y, r);
	ctx.closePath();
}

/** `text` cut to `max` px with an ellipsis, by code point so an emoji is never split. */
function fit(ctx: CanvasRenderingContext2D, text: string, max: number): string {
	if (ctx.measureText(text).width <= max) return text;
	const chars = Array.from(text);
	let [lo, hi] = [0, chars.length];
	while (lo < hi) {
		const mid = (lo + hi + 1) >> 1;
		if (ctx.measureText(chars.slice(0, mid).join('') + '…').width <= max) lo = mid;
		else hi = mid - 1;
	}
	return chars.slice(0, lo).join('').trimEnd() + '…';
}

function logo(ctx: CanvasRenderingContext2D, x: number, y: number, size: number, color: string) {
	ctx.save();
	ctx.translate(x, y);
	ctx.scale(size / 200, size / 200);
	ctx.strokeStyle = color;
	ctx.lineWidth = MARK_WIDTH;
	ctx.lineCap = 'round';
	ctx.lineJoin = 'round';
	ctx.stroke(new Path2D(MARK));
	ctx.restore();
}

/** The cover's colours over the whole card: a few pixels of it, doubled back up (CoverLight's way). */
function light(ctx: CanvasRenderingContext2D, cover: HTMLImageElement | null) {
	ctx.fillStyle = BG;
	ctx.fillRect(0, 0, W, H);
	if (!cover) return;
	let from: CanvasImageSource = cover;
	for (let n = 6; n <= 192; n *= 2) {
		const step = document.createElement('canvas');
		step.width = step.height = n;
		step.getContext('2d')?.drawImage(from, 0, 0, n, n);
		from = step;
	}
	ctx.globalAlpha = 0.5;
	ctx.drawImage(from, 0, 0, W, H);
	ctx.globalAlpha = 1;
	const veil = ctx.createLinearGradient(0, 0, 0, H);
	veil.addColorStop(0, 'rgba(11,12,15,0.25)');
	veil.addColorStop(1, 'rgba(11,12,15,0.82)');
	ctx.fillStyle = veil;
	ctx.fillRect(0, 0, W, H);
}

/** The app's glass: a faint fill and a hairline. */
function plate(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
	rounded(ctx, x, y, w, h, r);
	ctx.fillStyle = 'rgba(255,255,255,0.07)';
	ctx.fill();
	ctx.lineWidth = 2;
	ctx.strokeStyle = 'rgba(255,255,255,0.14)';
	ctx.stroke();
}

/** The record peeking out of the sleeve. */
function record(ctx: CanvasRenderingContext2D, x: number, y: number, r: number) {
	for (let d = r; d > 0; d -= 5) {
		ctx.beginPath();
		ctx.arc(x, y, d, 0, Math.PI * 2);
		ctx.fillStyle = Math.round((r - d) / 5) % 2 ? '#1b1d23' : '#0e0f13';
		ctx.fill();
	}
	ctx.beginPath();
	ctx.arc(x, y, r, 0, Math.PI * 2);
	ctx.lineWidth = 2;
	ctx.strokeStyle = 'rgba(255,255,255,0.12)';
	ctx.stroke();
}

/** Draws with everything turned `deg` about (`cx`, `cy`): the card's pieces lie at angles, as the
 *  slides' do. */
function leaning(ctx: CanvasRenderingContext2D, cx: number, cy: number, deg: number, draw: () => void) {
	ctx.save();
	ctx.translate(cx, cy);
	ctx.rotate((deg * Math.PI) / 180);
	ctx.translate(-cx, -cy);
	draw();
	ctx.restore();
}

/** A pill of `text`, right-aligned at `right` or centred on `cx`, filled or outlined. */
function pill(
	ctx: CanvasRenderingContext2D,
	text: string,
	at: { right?: number; cx?: number },
	y: number,
	font: string,
	fill: string | null,
	ink: string
) {
	ctx.font = font;
	const w = ctx.measureText(text).width + 56;
	const h = 64;
	const x = at.right !== undefined ? at.right - w : (at.cx ?? 0) - w / 2;
	rounded(ctx, x, y - h / 2, w, h, h / 2);
	if (fill) {
		ctx.fillStyle = fill;
		ctx.fill();
	} else {
		ctx.lineWidth = 4;
		ctx.strokeStyle = ink;
		ctx.stroke();
	}
	ctx.fillStyle = ink;
	ctx.textAlign = 'center';
	ctx.textBaseline = 'middle';
	ctx.fillText(text, x + w / 2, y + 2);
}

/** The card as PNG bytes. */
export async function drawCard(d: Card): Promise<Uint8Array> {
	const canvas = document.createElement('canvas');
	canvas.width = W;
	canvas.height = H;
	const ctx = canvas.getContext('2d');
	if (!ctx) throw new Error('no canvas');
	const font = (weight: number, px: number) => `${weight} ${px}px ${FONT}`;
	// A weight the page hasn't drawn yet is only fetched on demand, and the canvas won't wait.
	await Promise.all(
		[font(400, 40), font(500, 40), font(600, 40), font(700, 40), `700 40px ${HAND}`].map((f) =>
			document.fonts.load(f).catch(() => null)
		)
	);
	// `asset:` on Linux and macOS, `http://asset.localhost` on Windows: covers of downloaded songs.
	const src = d.song.cover;
	const cover = src && /^(https:|asset:|http:\/\/asset\.localhost\/)/.test(src) ? await load(src) : null;

	light(ctx, cover);
	// The year, huge and faint, climbing behind the sleeve.
	const year = /\d{4}/.exec(d.heading)?.[0];
	if (year) {
		leaning(ctx, W / 2, 520, -12, () => {
			ctx.fillStyle = 'rgba(238,242,241,0.07)';
			ctx.font = font(700, 560);
			ctx.textAlign = 'center';
			ctx.textBaseline = 'middle';
			ctx.fillText(year, W / 2, 520);
		});
	}

	// Header: the mark and the name, the year's title in a pill.
	logo(ctx, PAD, 98, 76, TEAL);
	ctx.fillStyle = INK;
	ctx.font = font(600, 52);
	ctx.textAlign = 'left';
	ctx.textBaseline = 'alphabetic';
	ctx.fillText('Lantun', PAD + 92, 156);
	pill(ctx, d.heading, { right: W - PAD }, 138, font(500, 32), 'rgba(255,255,255,0.1)', INK);

	// The song of the year: its sleeve, the record half out, the pair centred.
	const side = 560;
	const [px, py] = [(W - side * 1.22) / 2, 250];
	ctx.save();
	ctx.translate(W / 2, py + side / 2);
	ctx.rotate((-5 * Math.PI) / 180);
	ctx.translate(-W / 2, -(py + side / 2));
	record(ctx, px + side * 0.72, py + side / 2, side * 0.47);
	ctx.save();
	ctx.shadowColor = 'rgba(0,0,0,0.5)';
	ctx.shadowBlur = 70;
	ctx.shadowOffsetY = 30;
	rounded(ctx, px, py, side, side, 40);
	ctx.fillStyle = '#16181d';
	ctx.fill();
	ctx.restore();
	ctx.save();
	rounded(ctx, px, py, side, side, 40);
	ctx.clip();
	if (cover) {
		// Cropped to a square from the middle: a video thumbnail is 16:9.
		const s = Math.min(cover.naturalWidth, cover.naturalHeight);
		ctx.drawImage(cover, (cover.naturalWidth - s) / 2, (cover.naturalHeight - s) / 2, s, s, px, py, side, side);
	} else {
		logo(ctx, px + side * 0.3, py + side * 0.3, side * 0.4, TEAL);
	}
	const gloss = ctx.createLinearGradient(px, py, px + side * 0.7, py + side * 0.9);
	gloss.addColorStop(0, 'rgba(255,255,255,0.18)');
	gloss.addColorStop(0.45, 'rgba(255,255,255,0)');
	ctx.fillStyle = gloss;
	ctx.fillRect(px, py, side, side);
	ctx.restore();
	ctx.restore();

	ctx.textAlign = 'center';
	ctx.textBaseline = 'alphabetic';
	leaning(ctx, W / 2, 894, -4, () => {
		ctx.fillStyle = TEAL;
		ctx.font = `700 60px ${HAND}`;
		ctx.fillText(fit(ctx, d.songLabel, W - 2 * PAD), W / 2, 906);
	});
	ctx.fillStyle = INK;
	ctx.font = font(700, 76);
	ctx.fillText(fit(ctx, d.song.title, W - 2 * PAD), W / 2, 988);
	ctx.fillStyle = DIM;
	ctx.font = font(400, 40);
	ctx.fillText(fit(ctx, d.song.artist, W - 2 * PAD), W / 2, 1046);

	// Minutes: a solid sticker, the loudest thing on the card after the cover.
	leaning(ctx, W / 2, 1232, -2.5, () => {
		rounded(ctx, PAD + 20, 1108, W - 2 * PAD - 40, 248, 40);
		ctx.save();
		ctx.shadowColor = 'rgba(0,0,0,0.45)';
		ctx.shadowBlur = 50;
		ctx.shadowOffsetY = 22;
		ctx.fillStyle = INK;
		ctx.fill();
		ctx.restore();
		ctx.fillStyle = BG;
		ctx.font = font(700, 176);
		ctx.textAlign = 'center';
		ctx.textBaseline = 'alphabetic';
		ctx.fillText(fit(ctx, d.minutes, W - 2 * PAD - 120), W / 2, 1272);
		ctx.font = font(500, 36);
		ctx.fillText(fit(ctx, d.minutesLabel, W - 2 * PAD - 120), W / 2, 1326);
	});

	// The facts' places, left to right and then on a second row; what fits in neither is left out.
	const chips = [d.change, d.busiestMonth, d.bestStreak, d.discovery].filter((c): c is string => !!c);
	const chipFont = font(500, 28);
	ctx.font = chipFont;
	const widths = chips.map((c) => ctx.measureText(c).width + 56);
	const first = flowChips(widths, W - 2 * PAD, 16);
	const second = flowChips(widths.slice(first.length), W - 2 * PAD, 16);
	const listRows = !chips.length ? 5 : second.length ? 3 : 4;

	// Top artists and top songs, side by side.
	const colW = W / 2 - PAD - 30;
	const columns: [string, string[], number][] = [
		[d.artistsLabel, d.artists, PAD],
		[d.songsLabel, d.songs, W / 2 + 30]
	];
	ctx.textAlign = 'left';
	for (const [label, rows, x] of columns) {
		ctx.fillStyle = DIM;
		ctx.font = font(500, 32);
		ctx.fillText(fit(ctx, label, colW), x, 1442);
		rows.slice(0, listRows).forEach((row, i) => {
			const y = 1512 + i * 62;
			ctx.fillStyle = TEAL;
			ctx.font = font(600, 36);
			ctx.fillText(String(i + 1), x, y);
			ctx.fillStyle = INK;
			ctx.font = font(500, 36);
			ctx.fillText(fit(ctx, row, colW - 50), x + 50, y);
		});
	}

	// Facts: the change filled, the rest glass.
	[...first, ...second].forEach((x, i) => {
		const lit = chips[i] === d.change;
		const y = !second.length ? 1776 : i < first.length ? 1704 : 1778;
		pill(ctx, chips[i], { cx: PAD + x + widths[i] / 2 }, y, chipFont, lit ? TEAL : 'rgba(255,255,255,0.1)', lit ? BG : INK);
	});

	// Footer.
	ctx.fillStyle = DIM;
	ctx.font = font(500, 34);
	ctx.textAlign = 'left';
	ctx.textBaseline = 'alphabetic';
	ctx.fillText('github.com/abdullpg/lantun', PAD, H - 62);
	if (d.badge) pill(ctx, d.badge, { right: W - PAD }, H - 74, font(600, 30), TEAL, BG);

	const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/png'));
	if (!blob) throw new Error('no image');
	return new Uint8Array(await blob.arrayBuffer());
}