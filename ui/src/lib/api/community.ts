// Limusic Lyrics accounts, voting, review and publishing.

import type { LyricLine, Lyrics, Singers } from './lyrics';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { UnlistenFn } from '@tauri-apps/api/event';

// --- Limusic Lyrics account (`limusic.rs`) ---
export interface LimusicAccount {
	/** Null while the account is anonymous: it has no public name. */
	handle: string | null;
	anonymous: boolean;
	avatar_url: string | null;
	score: number;
	joined_at: number;
	role: 'user' | 'reviewer' | 'lead' | 'admin' | '';
	trusted: boolean;
	can_review: boolean;
	/** Reviewers' notes on this account's lyrics not read yet. */
	unread_notes: number;
}
export interface LimusicAccountState {
	/** There is a session: an anonymous one counts. */
	signed_in: boolean;
	handle: string | null;
	/** The session is an anonymous account (no handle). */
	anonymous: boolean;
	/** A code (`expired`, `banned`, `failed`, `session_ended`) when a sign-in or a session ended badly. */
	error?: string | null;
}
export interface LimusicProviders {
	/** The identities that can be linked. May be empty. */
	providers: string[];
	/** The service has anonymous accounts: the gate for contributing at all. False for an older
	 *  service, a 404 or no connection. */
	anonymous: boolean;
}
export const limusicProviders = () => invoke<LimusicProviders>('limusic_providers');
export const limusicStatus = () => invoke<LimusicAccountState>('limusic_status');
/** Opens the browser; resolves with the code to compare with the confirm page. With an anonymous
 *  session the identity is linked to it, with none a linked account is made. The outcome arrives
 *  through `onLimusicAccount`. Rejects with a code (`rate_limited`, `unavailable`, ...). */
export const limusicSignIn = (provider: string) => invoke<string>('limusic_sign_in', { provider });
export const limusicCancel = () => invoke<void>('limusic_cancel');
export const limusicSignOut = () => invoke<void>('limusic_sign_out');
export const limusicMe = () => invoke<LimusicAccount | null>('limusic_me');
/** Rejects with the service's code: `taken`, `invalid`, `rate_limited`, `unauthorized`. */
export const limusicRename = (handle: string) => invoke<LimusicAccount>('limusic_rename', { handle });
/** A cached lyric was replaced behind the one on screen (a newer Limusic revision, or Limusic has
 *  the song now, or its lyric was taken down). The payload is the video id: ask again. */
export const onLyricsUpdated = (cb: (videoId: string) => void): Promise<UnlistenFn> =>
	listen<string>('lyrics-updated', (e) => cb(e.payload));
/** The lyric Limusic has live for a song: its votes, mine, and whether it is my own work. */
export interface LimusicLyricState {
	revision: number;
	up: number;
	down: number;
	my_vote: -1 | 0 | 1;
	own: boolean;
}
/** `null` when the song has no live lyric. Rejects with a code when the service can't say. */
export const limusicLyricState = (videoId: string) =>
	invoke<LimusicLyricState | null>('limusic_lyric_state', { videoId });
/** 1, -1, or 0 to take the vote back. The first one makes an anonymous account, silently.
 *  Rejects with the service's code: `own`, `not_found`, `rate_limited`, `banned`, `unavailable`. */
export const limusicVote = (videoId: string, value: -1 | 0 | 1) =>
	invoke<Pick<LimusicLyricState, 'up' | 'down' | 'my_vote'>>('limusic_vote', { videoId, value });
export type LimusicReportReason = 'wrong_song' | 'timing' | 'text' | 'abuse';
/** Rejects with the service's code, as a vote does. */
export const limusicReport = (videoId: string, reason: LimusicReportReason, note?: string) =>
	invoke<void>('limusic_report', { videoId, reason, note: note || null });
export const onLimusicAccount = (cb: (s: LimusicAccountState) => void): Promise<UnlistenFn> =>
	listen<LimusicAccountState>('limusic-account', (e) => cb(e.payload));
export interface LimusicSubmission {
	video_id: string;
	lines: LyricLine[];
	title: string;
	artist: string;
	album?: string;
	duration?: number;
	base_revision: number | null;
	/** `{}` for no names. Absent (a draft from before names) keeps the live lyric's. */
	singers?: Singers;
	/** Marks the song as having no lyrics; `lines` is empty then. */
	instrumental?: boolean;
}
export type LimusicSubmitted =
	| { kind: 'published'; revision: number }
	| { kind: 'pending'; revision: number }
	| { kind: 'failed'; code: string; detail: string | null };
export const limusicSubmit = (submission: LimusicSubmission) =>
	invoke<LimusicSubmitted>('limusic_submit', { submission });
/** The song's live revision on the service now, null when it has no live lyric. Rejects when the
 *  service can't be asked. */
export const limusicLiveRevision = (videoId: string) =>
	invoke<number | null>('limusic_live_revision', { videoId });
// Review (reviewers only). Every call rejects with the service's code: `forbidden`,
// `unauthorized`, `not_found`, `not_reviewable`, `stale`, `rate_limited`, `unavailable`.
export interface LimusicQueueItem {
	revision: number;
	video_id: string;
	title: string;
	artist: string;
	duration: number | null;
	/** Null when the sender is anonymous. */
	author: string | null;
	/** `new`, `edit`, or `reported` (a live lyric with enough open reports). */
	kind: string;
	created_at: number;
	reports: number;
	/** Another reviewer who has it open. */
	reviewing?: string | null;
}
export interface LimusicQueue {
	items: LimusicQueueItem[];
	/** Pass as `after` for the next page, null on the last. */
	next: number | null;
}
export interface LimusicRevision {
	revision: number;
	video_id: string;
	status: string;
	kind: string;
	author: string | null;
	title: string;
	artist: string;
	album: string | null;
	duration: number | null;
	base_revision: number | null;
	note: string | null;
	created_at: number;
	/** The submitted lines, ready for `LyricsView`'s `preview`. */
	lyrics: Lyrics | null;
	/** It marks the song as having no lyrics (`lyrics` is null then). */
	instrumental: boolean;
	/** The author's revisions that went live, and those a reviewer rejected. Absent for mirrored ones. */
	author_record: { approved: number; rejected: number } | null;
}
/** Oldest first, 50 a page. */
export const limusicReviewQueue = (after?: number) =>
	invoke<LimusicQueue>('limusic_review_queue', { after: after ?? null });
/** Mark the submission this reviewer has open, null to let go. Resolves with another reviewer who
 *  has it already (this one then holds nothing), else null. */
export const limusicReviewClaim = (revision: number | null) =>
	invoke<{ by: string; since: number } | null>('limusic_review_claim', { revision });
export const limusicReviewRevision = (revision: number) =>
	invoke<LimusicRevision>('limusic_review_revision', { revision });
/** The song's live community lyric from the service itself (never a lyrics provider), or null. */
export const limusicLiveLyrics = (videoId: string) =>
	invoke<Lyrics | null>('limusic_live_lyrics', { videoId });
/** Resolves with the service's status: `published`, `rejected`, or `reverted` (a live lyric taken
 *  down). An approval also replaces the song's cached lyric here. */
export const limusicReview = (
	revision: number,
	videoId: string,
	verdict: 'approve' | 'reject',
	reason?: string,
	/** With an approval of a pending revision: the reviewer's fix, live in place of what was sent. */
	lines?: LyricLine[],
	/** The fix's names, with `lines` only. Absent keeps the author's. */
	singers?: Singers
) =>
	invoke<string>('limusic_review', {
		revision,
		videoId,
		verdict,
		reason: reason ?? null,
		lines: lines ?? null,
		singers: singers ?? null
	});
/** A reviewer turned down my latest version of a song, and nothing went live after it. */
export interface LimusicRejection {
	/** That version, which `limusicReviewRevision` still returns to its author. */
	revision: number;
	reason: string | null;
	at: number | null;
}
export const limusicMyRejection = (videoId: string) =>
	invoke<LimusicRejection | null>('limusic_my_rejection', { videoId });

// Lyric editor drafts: one file per song, the same files the native app reads, so a draft started
// in either app opens in the other. Before that they lived in localStorage under
// `lyrics_draft:<id>`; the first draft call moves those to files, the newer copy winning.
const OLD_DRAFT_PREFIX = 'lyrics_draft:';
let draftQueue: Promise<unknown> | null = null;
/** Runs after every draft call before it, so a save never lands after the delete that follows. */
function draftCall<T>(f: () => Promise<T>): Promise<T> {
	draftQueue ??= moveOldDrafts();
	const p = draftQueue.then(f);
	draftQueue = p.catch(() => {});
	return p;
}
async function moveOldDrafts() {
	const savedAt = (raw: string | null) => {
		try {
			return Number(JSON.parse(raw ?? '').savedAt) || 0;
		} catch {
			return -1;
		}
	};
	let keys: string[] = [];
	try {
		keys = Object.keys(localStorage).filter((k) => k.startsWith(OLD_DRAFT_PREFIX));
	} catch {
		return;
	}
	for (const key of keys) {
		const videoId = key.slice(OLD_DRAFT_PREFIX.length);
		try {
			const old = localStorage.getItem(key);
			const file = await invoke<string | null>('lyric_draft_read', { videoId });
			if (old && (file === null || savedAt(old) > savedAt(file)))
				await invoke('lyric_draft_write', { videoId, json: old });
			localStorage.removeItem(key);
		} catch {
			// Not a video id, or the disk refused: left where it is for the next launch.
		}
	}
}
export const lyricDraftRead = (videoId: string) =>
	draftCall(() => invoke<string | null>('lyric_draft_read', { videoId }));
/** `null` deletes the draft, and a copy the move left in localStorage, which would come back. */
export const lyricDraftWrite = (videoId: string, json: string | null) =>
	draftCall(async () => {
		if (json === null) {
			try {
				localStorage.removeItem(OLD_DRAFT_PREFIX + videoId);
			} catch {
				// Storage unavailable; the file delete below still runs.
			}
		}
		await invoke<void>('lyric_draft_write', { videoId, json });
	});
/** Every stored draft as `[videoId, json]`, unchecked. */
export const lyricDrafts = () => draftCall(() => invoke<[string, string][]>('lyric_drafts'));
/** One linked account on the lyrics team page (admins only). */
export interface LimusicMember {
	handle: string;
	avatar_url: string | null;
	role: 'user' | 'reviewer' | 'lead' | 'admin';
	banned: boolean;
	score: number;
	approved: number;
	rejected: number;
	joined_at: number;
	/** This is the admin looking: no controls on it. */
	you: boolean;
	/** How this account reviews. Null from an older service. */
	reviews: LimusicReviewStats | null;
}
export interface LimusicReviewStats {
	total: number;
	approved: number;
	fixed: number;
	rejected: number;
	taken_down: number;
	/** Its approvals that were taken down since. */
	overturned: number;
	last_30_days: number;
	last_at: number | null;
}
/** What a reviewer decided about my lyrics, never who. */
export interface LimusicNote {
	id: number;
	revision: number;
	video_id: string;
	title: string;
	artist: string;
	verdict: 'approve' | 'reject' | 'takedown';
	fixed: boolean;
	reason: string | null;
	at: number;
	unread: boolean;
}
export const limusicNotes = () => invoke<LimusicNote[]>('limusic_notes');
export const limusicNotesSeen = (last: number) => invoke<void>('limusic_notes_seen', { last });
/** Staff then contributors with points for an empty `q`, else the handles holding it. */
export const limusicAdminAccounts = (q: string) => invoke<LimusicMember[]>('limusic_admin_accounts', { q });
export const limusicAdminUpdate = (handle: string, change: { role?: LimusicMember['role']; banned?: boolean }) =>
	invoke<LimusicMember>('limusic_admin_update', { handle, role: change.role ?? null, banned: change.banned ?? null });
/** Puts an earlier revision of the song back, or `null` for no lyric. Resolves with the live one. */
export const limusicRevert = (videoId: string, toRevision: number | null, reason?: string) =>
	invoke<number | null>('limusic_revert', { videoId, toRevision, reason: reason ?? null });