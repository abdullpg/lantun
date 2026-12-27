// What the lyrics are about, and what the stage does about it: the colour of its light, the glow on a
// word that names a feeling, the sticker slapped on, and the way one picture gives way to the next.
// Pure, so `feel.check.ts` can pin it down.
import type { Word } from './core.ts';

export type Mood = 'sedih' | 'cinta' | 'api' | 'malam' | 'pergi' | 'senang' | 'telepon';

const LEXICON: Record<Mood, RegExp> = {
	sedih: /^(cry(ing)?|cried|tears?|sad|hurts?|pain|broken|lonely|alone|sorry|miss(ing|ed)?|nangis|menangis|sedih|luka|terluka|sakit|rindu|sepi|sendiri|maaf|hancur|kecewa)$/,
	cinta: /^(love[ds]?|loving|lover|heart|kiss(ed|ing)?|baby|darling|honey|cinta|sayang|hati|kasih|peluk|cium|jatuhcinta)$/,
	api: /^(fire|burn(ing|t)?|mad|hate|fight|war|kill|scream|damn|api|marah|benci|bakar|perang|teriak)$/,
	malam: /^(night|tonight|midnight|moon|stars?|sleep(ing)?|dream(s|ing)?|dark|malam|bulan|bintang|tidur|mimpi|gelap)$/,
	pergi: /^(go|gone|going|leave|leaving|left|goodbye|bye|away|run(ning)?|pergi|pulang|tinggalkan|ditinggal|hilang|jauh|pamit|lari)$/,
	senang: /^(happy|dance|dancing|party|fun|smile|laugh(ing)?|sunshine|yeah|senang|bahagia|tawa|joget|senyum|pesta|asik)$/,
	telepon: /^(phone|call(ed|ing)?|text(ed|ing)?|message|telepon|telpon|chat|pesan|ponsel)$/
};
const MOODS = Object.keys(LEXICON) as Mood[];

/** The feeling one word names, or none. */
export function feelOf(word: string): Mood | '' {
	const bare = word.toLowerCase().replace(/[^\p{L}]/gu, '');
	return MOODS.find((m) => LEXICON[m].test(bare)) ?? '';
}

/** The feeling named most in these lines. A line timed as a whole is one entry, so it is split. */
export function moodOfLines(rows: Word[][]): Mood | '' {
	const count = new Map<Mood, number>();
	for (const text of rows.flat().flatMap((w) => w.text.split(/\s+/))) {
		const mood = feelOf(text);
		if (mood) count.set(mood, (count.get(mood) ?? 0) + 1);
	}
	return [...count].sort((a, b) => b[1] - a[1])[0]?.[0] ?? '';
}

/** The colour of the lamp for a feeling: 0 warm, 1 cool, 2 rose; undefined leaves it to the section. */
export const gradeOf: Record<Mood | '', number | undefined> = { sedih: 1, malam: 1, telepon: 1, cinta: 2, api: 0, senang: 0, pergi: 1, '': undefined };

/** The characters (`static/stiker`), each with what it blurts out, by feeling. */
const STICKERS: Record<Mood | '', [who: string, says: string][]> = {
	sedih: [['troppi', 'nangis dulu ges'], ['patapim', 'sabar ya bestie'], ['troppi', 'mental aman?'], ['patapim', 'kok sakit sih']],
	cinta: [['balerina', 'cie baper'], ['bananini', 'salting brutal'], ['balerina', 'mleyot aku'], ['bananini', 'uhuy']],
	api: [['bombardiro', 'bombardir!'], ['tungtung', 'awas ngamuk'], ['bombardiro', 'gas poll']],
	malam: [['lirili', 'belum tidur?'], ['ambalabu', 'begadang lagi'], ['lirili', 'overthinking jam 2']],
	pergi: [['ambalabu', 'dah, pamit'], ['camelo', 'jangan pergi dong'], ['ambalabu', 'ditinggal lagi']],
	senang: [['bananini', 'gokil!'], ['tralalero', 'joget dulu'], ['tralalero', 'asik banget']],
	telepon: [['patapim', 'di-read doang'], ['camelo', 'angkat woy'], ['patapim', 'centang satu']],
	'': [
		['tungtung', 'TUNG TUNG TUNG'], ['tralalero', 'tralalero tralala'], ['camelo', 'anomali terdeteksi'], ['patapim', 'brr brr patapim'],
		['bombardiro', 'bombardiro datang'], ['lirili', 'lirili larila'], ['tungtung', 'sahuuur!'], ['balerina', 'cappuccina mode'],
		['bananini', 'wkwkwk'], ['troppi', 'relate bgt']
	]
};

/** The sticker for a section: the same song gets the same ones, and no two running are alike. */
export function stickerFor(mood: Mood | '', section: number, seed: number) {
	const set = STICKERS[mood];
	const [who, says] = set[(seed + section) % set.length];
	return { who, says };
}

export type Turn = 'tembus' | 'sapu' | 'buka' | 'tenggelam' | 'mekar' | 'hantam' | 'gelap';

/** How one picture should give way to the next: by the silence before it, whether the chorus is
 *  arriving, what is being sung about and how fast. */
export function turnFor(at: { gap: number; chorus: boolean; mood: Mood | ''; speed: number; section: number }): Turn {
	if (at.gap > 4000) return 'gelap';
	if (at.chorus) return 'buka';
	if (at.mood === 'sedih' || at.mood === 'malam' || at.mood === 'pergi') return 'tenggelam';
	if (at.mood === 'cinta' || at.mood === 'senang') return 'mekar';
	if (at.mood === 'api') return 'hantam';
	if (at.speed > 3) return 'sapu';
	return at.section % 2 ? 'sapu' : 'tembus';
}

/** Each turn as the old picture leaving and the new one arriving. Nothing moves up or down. */
export const TURNS: Record<Turn, { out: Keyframe[]; outMs: number; in: Keyframe[]; inMs: number; delay: number; ease: string }> = {
	// Through the old picture, into the new one behind it.
	tembus: {
		out: [{ opacity: 1 }, { opacity: 0, transform: 'scale(1.35)', filter: 'blur(9px)' }], outMs: 300,
		in: [{ opacity: 0, transform: 'scale(.78)', filter: 'blur(8px)' }, { opacity: 1, transform: 'none', filter: 'none' }], inMs: 620, delay: 110,
		ease: 'cubic-bezier(.16,1,.3,1)'
	},
	// A whip of the camera to one side.
	sapu: {
		out: [{ opacity: 1 }, { opacity: 0, transform: 'translateX(-55%) skewX(12deg)', filter: 'blur(16px)' }], outMs: 230,
		in: [{ opacity: 0, transform: 'translateX(55%) skewX(-12deg)', filter: 'blur(16px)' }, { opacity: 1, transform: 'none', filter: 'none' }], inMs: 430, delay: 90,
		ease: 'cubic-bezier(.12,.9,.2,1)'
	},
	// The chorus opens from the middle, over what was there.
	buka: {
		out: [{ opacity: 1 }, { opacity: 1, offset: 0.6 }, { opacity: 0, transform: 'scale(1.08)' }], outMs: 640,
		in: [{ clipPath: 'circle(0% at 50% 50%)', transform: 'scale(1.18)' }, { clipPath: 'circle(80% at 50% 50%)', transform: 'none' }], inMs: 700, delay: 0,
		ease: 'cubic-bezier(.7,0,.2,1)'
	},
	// The colour drains and the picture sinks out of focus.
	tenggelam: {
		out: [{ opacity: 1, filter: 'none' }, { opacity: 0, transform: 'scale(.94)', filter: 'blur(12px) saturate(0)' }], outMs: 900,
		in: [{ opacity: 0, transform: 'scale(1.07)', filter: 'blur(16px)' }, { opacity: 1, transform: 'none', filter: 'none' }], inMs: 1200, delay: 250,
		ease: 'cubic-bezier(.4,0,.2,1)'
	},
	// Burnt out to light, and the next one comes through it.
	mekar: {
		out: [{ opacity: 1, filter: 'none' }, { opacity: 0, transform: 'scale(1.12)', filter: 'brightness(2.6) blur(10px)' }], outMs: 420,
		in: [{ opacity: 0, transform: 'scale(1.05)', filter: 'brightness(2.6) blur(10px)' }, { opacity: 1, transform: 'none', filter: 'none' }], inMs: 820, delay: 160,
		ease: 'cubic-bezier(.22,.8,.3,1)'
	},
	// A hard cut that lands.
	hantam: {
		out: [{ opacity: 1 }, { opacity: 0 }], outMs: 70,
		in: [{ transform: 'scale(1.55)', filter: 'blur(5px)' }, { transform: 'scale(.97)', filter: 'none', offset: 0.7 }, { transform: 'none' }], inMs: 340, delay: 0,
		ease: 'cubic-bezier(.2,.9,.2,1)'
	},
	// After a long silence: through the dark.
	gelap: {
		out: [{ opacity: 1 }, { opacity: 0 }], outMs: 380,
		in: [{ opacity: 0, transform: 'scale(1.04)' }, { opacity: 1, transform: 'none' }], inMs: 900, delay: 420,
		ease: 'ease-out'
	}
};
