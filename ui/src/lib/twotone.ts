// A display title in two tones: the first word in the text colour, the rest in the accent. One word,
// a long title (a YouTube shelf name) or a script without spaces stays in one colour.
export function twoTone(title: string): [string, string] {
	const words = title.trim().split(/\s+/);
	if (words.length < 2 || words.length > 5) return [title, ''];
	return [words[0], words.slice(1).join(' ')];
}
