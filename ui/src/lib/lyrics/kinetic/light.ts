// Ambient stage key-light: bergerak halus dalam batas aman panggung sehingga menerangi komposisi
// secara natural tanpa terasa seperti bola senter yang terlambat mengejar tiap kata.

export function lamp(root: HTMLElement) {
	const [spot] = [...root.children] as HTMLElement[];
	return {
		/** Arahkan key-light lembut menuju pusat kata aktif (dengan batas aman 18%..82%). */
		aim(word: HTMLElement, held: boolean, stageBox?: DOMRect, wordBox?: DOMRect) {
			const all = stageBox ?? root.getBoundingClientRect();
			const at = wordBox ?? word.getBoundingClientRect();
			if (!all.width || !at.width) return;
			const rawX = (at.x + at.width / 2 - all.x) / all.width;
			const rawY = (at.y + at.height / 2 - all.y) / all.height;
			// Diredam ke arah pusat agar cahaya menyelimuti komposisi dan tidak loncat ekstrem.
			const x = (0.5 + (Math.max(0.18, Math.min(0.82, rawX)) - 0.5) * 0.55) * all.width;
			const y = (0.5 + (Math.max(0.2, Math.min(0.8, rawY)) - 0.5) * 0.55) * all.height;
			spot.style.translate = `${Math.round(x)}px ${Math.round(y)}px`;
			spot.style.scale = held ? '1.16' : '1';
		}
	};
}