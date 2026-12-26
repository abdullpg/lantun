// Rust words a few notices itself, in English. It now sends a `code` beside `message` for those, so
// the UI can say them in its own language; anything it does not know keeps `message`.
export interface CodedMessage {
	message: string;
	code?: string;
	/** `local_missing`: the song that is gone. */
	title?: string;
	videoId?: string;
}

const CODES = [
	'audio_device_lost',
	'local_missing',
	'lt_host_controls',
	'youtube_kept_copy'
] as const;
type Code = (typeof CODES)[number];

export function eventText(
	p: CodedMessage,
	translate: (key: `errors.${Code}`, params: Record<string, string>) => string
): string {
	const code = CODES.find((c) => c === p.code);
	if (!code || (code === 'local_missing' && !p.title)) return p.message;
	return translate(`errors.${code}`, { title: p.title ?? '' });
}
