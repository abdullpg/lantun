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
	const onLoad = (e: Event) => {
		const img = e.target;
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
