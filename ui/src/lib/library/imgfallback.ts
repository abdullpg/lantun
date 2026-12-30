// An <img> whose file cannot be fetched (offline, a dead URL) shows WebKit's broken-image glyph,
// a blue "?" box. This hides it instead, so the tile behind it shows (the muted background, or a
// placeholder the slot draws), and gives each one another go when the network comes back. One
// capture listener for the whole app: `error`/`load` do not bubble.
const broken = new Set<HTMLImageElement>();
const CAP = 400; // a long list offline must not pin hundreds of detached nodes

export function installImgFallback(): () => void {
	const onError = (e: Event) => {
		const img = e.target;
		if (!(img instanceof HTMLImageElement)) return;
		img.dataset.broken = '';
		if (broken.size < CAP) broken.add(img);
	};
	// A picture's first arrival this session comes into focus; one seen before just appears.
	const seen = new Set<string>();
	const sharpen = (img: HTMLImageElement) => {
		const root = document.documentElement;
		if (
			seen.has(img.src) ||
			img.clientWidth < 48 ||
			img.classList.contains('blur-2xl') ||
			root.dataset.motion === 'off'
		) {
			return;
		}
		if (seen.size > 2000) seen.clear();
		seen.add(img.src);
		if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
		// Keep filter untouched under Mono (grayscale) and on non-Chromium (WebKitGTK CPU blur).
		const blur = root.classList.contains('chromium') && !root.classList.contains('theme-mono');
		const duration = root.dataset.motion === 'calm' ? 180 : 320;
		img.animate?.(
			blur
				? [{ filter: 'blur(10px)', opacity: 0.35 }, { filter: 'blur(0)', opacity: 1 }]
				: [{ opacity: 0.35 }, { opacity: 1 }],
			{ duration, easing: 'cubic-bezier(0.2, 0, 0, 1)' }
		);
	};
	const onLoad = (e: Event) => {
		const img = e.target;
		if (img instanceof HTMLImageElement) sharpen(img);
		if (img instanceof HTMLImageElement && 'broken' in img.dataset) {
			delete img.dataset.broken;
			broken.delete(img);
		}
	};
	document.addEventListener('error', onError, true);
	document.addEventListener('load', onLoad, true);
	return () => {
		document.removeEventListener('error', onError, true);
		document.removeEventListener('load', onLoad, true);
	};
}

/** The network is back: ask again for every picture that failed and is still on screen. */
export function retryBrokenImages(): void {
	for (const img of broken) {
		const src = img.getAttribute('src');
		if (!img.isConnected || !src) continue;
		delete img.dataset.broken;
		img.removeAttribute('src');
		img.setAttribute('src', src);
	}
	broken.clear();
}