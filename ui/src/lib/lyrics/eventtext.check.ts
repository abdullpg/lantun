// node --experimental-strip-types src/lib/eventtext.check.ts
import { eventText } from './eventtext.ts';
import en from '../locales/en.json' with { type: 'json' };
import id from '../locales/id.json' with { type: 'json' };

function ok(condition: boolean, message: string) {
	if (!condition) throw new Error(message);
}

for (const [name, catalog] of Object.entries({ en, id })) {
	const errors: Record<string, string> = catalog.errors;
	const tr = (key: string, params: Record<string, string>) =>
		String(errors[key.slice('errors.'.length)]).replace('{title}', params.title);
	for (const code of ['audio_device_lost', 'local_missing', 'lt_host_controls', 'youtube_kept_copy']) {
		const text = eventText({ message: 'raw', code, title: 'Song A' }, tr);
		ok(text !== 'raw' && text !== 'undefined', `${name}: ${code} has its own wording`);
	}
	ok(
		eventText({ message: 'raw', code: 'local_missing', title: 'Song A' }, tr).includes('Song A'),
		`${name}: the missing file is named`
	);
}
const never = () => 'translated';
ok(eventText({ message: 'raw' }, never) === 'raw', 'No code keeps the message');
ok(eventText({ message: 'raw', code: 'new_code' }, never) === 'raw', 'Unknown code keeps the message');
ok(
	eventText({ message: 'raw', code: 'local_missing' }, never) === 'raw',
	'No title to fill in keeps the message'
);
console.log('ok — coded notices');
