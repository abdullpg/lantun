import type { Account } from '../api';

/** The same person on the same channel: an `auth-changed` that only re-minted the session. The
 *  picture is left out, its web address can differ between two reads. */
export function sameAccount(a: Account | null | undefined, b: Account): boolean {
	return (
		!!a?.signedIn &&
		b.signedIn &&
		!a.selectionRequired &&
		!b.selectionRequired &&
		(['name', 'handle', 'email', 'channelId', 'canSwitch'] as const).every(
			(k) => (a[k] ?? null) === (b[k] ?? null)
		)
	);
}
