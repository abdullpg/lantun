import { twoTone } from './twotone.ts';

const eq = (title: string, want: string) => {
	const got = twoTone(title).join('|');
	if (got !== want) throw new Error(`FAIL: ${title} -> ${got}, want ${want}`);
};
eq('Jump back in', 'Jump|back in');
eq('Albums', 'Albums|');
eq('A very long shelf title from YouTube here', 'A very long shelf title from YouTube here|');
eq('おすすめ', 'おすすめ|');
console.log('ok');
