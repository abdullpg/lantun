function same(got: string[], want: string[]) {
	if (got.join('|') !== want.join('|')) throw new Error(`broken: got ${got.join('|')}`);
}
import { searchHeadphones } from './autoeq.ts';

const list = ['Sony WH-1000XM4', 'AüR Audio Aure', 'Apple AirPods Pro', 'Pro Ears AirPods'].map((name) => ({ name }));
const find = (q: string) => searchHeadphones(list, q).map((e) => e.name);

same(find('  '), []);
same(find('wh1000 sony'), ['Sony WH-1000XM4']);
same(find('aur'), ['AüR Audio Aure']);
same(find('pro'), ['Pro Ears AirPods', 'Apple AirPods Pro']);
same(find('nothing'), []);
console.log('ok');
