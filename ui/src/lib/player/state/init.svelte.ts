// Start-up: event listeners and first load.

import * as api from '../../api';
import * as pl from '../../library/personal';
import { currentLocale, pushLocaleToRust, t } from '../../i18n.svelte';
import { sameAccount } from '../../integrations/account';
import { applyLinkState } from '../../integrations/link.svelte';
import { applyLtState } from '../../integrations/lt.svelte';
import { parseScrobbleConfig } from '../../integrations/scrobble';
import { LIBRARY_SONGS_KEY, clearCached, invalidateCached } from '../../library/pagecache';
import { eventText } from '../../lyrics/eventtext';
import type { CodedMessage } from '../../lyrics/eventtext';
import { whenBackOnline } from '../../system/reconnect';
import { applyLinkedLook, pushLook } from '../../theme/theme.svelte';
import { noteOutsideMute, volFrame } from './controls.svelte';
import { personal, pushSearches, savePersonal } from './home.svelte';
import { applyKaraokeStatus, hasKaraokeError, karaokeByTrack, karaokeConsent, karaokeEta, karaokeEtaStart, karaokeModels, karaokeQueue, karaokeSelection, karaokeStatus, karaokeStreaming, refreshKaraokeAvailability, refreshKaraokeModels, retryKaraoke, syncKaraokeStatus } from './karaoke.svelte';
import { bumpLibraryTrackCount, loadLibrary, loadLibraryExtras, loadSavedIndex, noteSavedIn, noteUnsavedFrom, resetLibraryForAccount } from './library.svelte';
import { forgetLocal, loadBlocked, scanLocal } from './local.svelte';
import { clearPendingPlay, net, playback, refreshDownloadedIds } from './now.svelte';
import { notePlaylistAdd, notePlaylistRemove } from './playlists.svelte';
import { capOverrides, ratings, resetRatingsForAccount } from './rating.svelte';
import { auth, prefs, videoReady, videoUrlFor } from './session.svelte';
import { landRecent } from './starting.svelte';
import { toast } from './toasts.svelte';
import { openChannelPicker, refreshLanguage, refreshView, ui } from './ui.svelte';
import { listen } from '@tauri-apps/api/event';

let started = false;
let onlineListenerRegistered = false;
if (typeof window !== 'undefined' && !onlineListenerRegistered) {
	onlineListenerRegistered = true;
	window.addEventListener('online', () => {
		net.online = true;
		// Automatically retry failed karaoke when network connectivity returns
		if (playback.karaoke && hasKaraokeError()) void retryKaraoke();
	});
	window.addEventListener('offline', () => {
		net.online = false;
	});
}

/**
 * Wire the Tauri event listeners once and seed initial state. Returns a teardown fn.
 *
 * `mini` is the floating-widget window (mini.rs): it runs this same module, and the events are
 * emitted app-wide so it gets playback for free — but it has no library, no local tab, no account
 * menu and no Listen Together UI, so it skips those fetches rather than duplicating the app's.
 * The floating lyrics window (lyricswindow.rs) passes `true` as well, for the same reasons.
 */
export function initApp(mini = false): () => void {
	if (started) return () => {};
	started = true;
	let disposed = false;
	let receivedEffects = false, receivedQueue = false;
	const subs = [
		api.onPlaybackParams((p) => {
			if (disposed) return;
			receivedEffects = true;
			Object.assign(playback, p);
		}),
		api.onNowPlaying((n) => {
			if (disposed) return;
			clearPendingPlay();
			playback.now = n;
			// Nothing of its own to show after a linked device's playback (devicelink).
			if (!n) return;
			playback.rating = n.rating ?? 'indifferent'; // the track's real rating when known
			syncKaraokeStatus();
			// Feeds Shortcuts recency. Every track start lands here, gapless advances included, so
			// it's the one hook that sees them all. Never count plays here: skips and the track
			// restored at launch land here too. Plays are counted in Rust, past the history
			// threshold (#497). Main only: the mini player and the floating lyrics window
			// (both `mini` here) hold a copy of `personal` loaded once, and saving it would write
			// that stale copy over main's searches, pins and recents. Main gets this event too.
			if (!mini) {
				pl.touchPick(personal, n.videoId);
				savePersonal();
			}
			// Warm the music video now rather than when the view opens: the resolve is a round trip
			// to YouTube, and paid here it overlaps the track starting instead of the user's click.
			// Not in the mini player, which has no player view to show it in.
			if (!mini && prefs.musicVideos && !prefs.nativeVideo && n.isVideo) videoUrlFor(n.videoId);
		}),
		// YouTube's own answer for a track whose row never stated one (issue #93). Into the
		// override map as well as the player bar: the same song is on screen as a list row too,
		// and `ratingOf` reads that map for every row that is not the playing one.
		api.onVideoReady((videoId) => {
			if (!disposed) videoReady[videoId] = true;
		}),
		api.onRating((videoId, rating) => {
			if (disposed) return;
			ratings[videoId] = rating;
			capOverrides(ratings);
			if (playback.now?.videoId === videoId) playback.rating = rating;
		}),
		api.onQueueChanged((q) => {
			if (disposed) return;
			receivedQueue = true;
			playback.queue = q;
			landRecent(q.sourceId);
		}),
		// The items did not change, so keep the array we already hold and patch the rest. Splice
		// the playing row back in: `start_current` backfills its duration and artists after the
		// stream resolves, and that repair rides on this event rather than a whole new queue.
		api.onQueueIndex((q) => {
			if (disposed) return;
			const items = playback.queue.items;
			if (q.current && items[q.currentIndex]) items[q.currentIndex] = q.current;
			playback.queue = {
				...playback.queue,
				items,
				currentIndex: q.currentIndex,
				shuffle: q.shuffle,
				dynamic: q.dynamic,
				repeat: q.repeat,
				sourceName: q.sourceName,
				sourceId: q.sourceId,
				prevTrack: q.prevTrack,
				autoplay: q.autoplay
			};
			landRecent(q.sourceId);
		}),
		api.onQueueAppended((q) => {
			if (disposed) return;
			const items = [...playback.queue.items, ...q.items];
			if (items.length !== q.len) {
				// Missed an event. Cheaper to refetch once than to guess at what we are missing.
				api.getQueue()
					.then((full) => {
						if (!disposed) playback.queue = full;
					})
					.catch(() => {});
				return;
			}
			playback.queue = {
				...playback.queue,
				items,
				currentIndex: q.currentIndex
			};
		}),
		api.onPosition((p) => {
			if (disposed) return;
			playback.position = p;
			playback.positionAt = performance.now();
		}),
		api.onDuration((d) => {
			if (!disposed) playback.duration = d;
		}),
		api.onPlaybackState((s) => {
			if (!disposed) playback.paused = s === 'paused';
		}),
		api.onVolume((v) => {
			if (disposed) return;
			// Not while our own drag is in flight: the echo is a value the pointer has already
			// moved past, and applying it would yank the thumb backwards mid-drag.
			if (volFrame !== null) return;
			// Muted from elsewhere (the global hotkey): remember the level, so unmuting here restores it.
			if (v === 0 && playback.volume > 0) noteOutsideMute();
			playback.volume = v;
		}),
		api.onKaraoke((enabled) => {
			if (disposed) return;
			playback.karaoke = enabled;
			if (!enabled) {
				for (const k in karaokeByTrack) delete karaokeByTrack[k];
				for (const k in karaokeStreaming) delete karaokeStreaming[k];
				karaokeQueue.slots = [];
				syncKaraokeStatus();
			}
		}),
		api.onKaraokeQueue((e) => {
			if (!disposed) karaokeQueue.slots = e.slots;
		}),
		api.onKaraokeStreaming((e) => {
			if (disposed) return;
			if (e.on) karaokeStreaming[e.videoId] = true;
			else delete karaokeStreaming[e.videoId];
			if (playback.now?.videoId === e.videoId) syncKaraokeStatus();
		}),
		api.onKaraokeStatus((e) => {
			if (disposed) return;
			const code: api.KaraokeErrorCode | undefined = e.code === 'incomplete_download' ? 'incomplete_download' : e.code ? 'failed' : undefined;
			// An error for no track in particular (karaoke itself stopped): fetch the reason.
			if (e.state === 'error' && !e.videoId) void refreshKaraokeAvailability();
			if (e.state === 'needs-model') {
				const m = e.model ?? karaokeSelection.model;
				if (karaokeModels[m]?.installed) {
					api.karaokeModelGet()
						.then((sel) => {
							if (!disposed && sel) karaokeSelection.model = sel;
						})
						.catch(() => {});
					api.karaokeModelStatus(m)
						.then((st) => {
							if (!disposed && st) karaokeModels[m].installed = st.installed;
						})
						.catch(() => {});
				} else {
					karaokeConsent.model = m;
					karaokeConsent.enableAfter = true;
					karaokeConsent.open = true;
				}
				if (!e.videoId) {
					karaokeStatus.state = e.state;
					karaokeStatus.progress = e.progress;
					karaokeStatus.code = code;
					return;
				}
			}
			if (e.videoId) {
				if (!karaokeByTrack[e.videoId]) {
					const keys = Object.keys(karaokeByTrack);
					if (keys.length >= 10) {
						delete karaokeByTrack[keys[0]];
						delete karaokeEtaStart[keys[0]];
					}
				}
				karaokeByTrack[e.videoId] = {
					state: e.state,
					progress: e.progress,
					code,
					etaSecs: e.state === 'preparing' ? karaokeEta(e.videoId, e.progress) : undefined
				};
				if (e.state !== 'preparing') delete karaokeEtaStart[e.videoId];
				if (playback.now?.videoId === e.videoId) {
					syncKaraokeStatus();
				}
			}
		}),
		api.onKaraokeModel((e) => {
			if (disposed) return;
			const m = e.model ?? karaokeConsent.model ?? karaokeSelection.model;
			const st = karaokeModels[m];
			if (!st) return;
			if (e.state === 'downloading') {
				st.downloading = true;
				st.downloaded = e.downloaded;
				st.total = e.total;
				st.error = undefined;
			} else if (e.state === 'ready') {
				st.installed = true;
				st.downloading = false;
				st.error = undefined;
				const enable = karaokeConsent.enableAfter;
				karaokeConsent.open = false;
				void (async () => {
					try {
						await api.karaokeModelSet(m);
						if (disposed) return;
						karaokeSelection.model = m;
						const status = await api.karaokeEngineStatus();
						if (disposed) return;
						applyKaraokeStatus(status);
						if (enable) {
							playback.karaoke = true;
							await api.setKaraoke(true);
						}
					} catch (err) {
						if (enable && !disposed) {
							playback.karaoke = false;
						}
						if (!disposed) toast.error(String(err));
					}
					karaokeConsent.enableAfter = false;
				})();
			} else if (e.state === 'error') {
				st.downloading = false;
				st.error = e.code;
			} else if (e.state === 'cancelled') {
				st.installed = false;
				st.downloading = false;
				st.downloaded = 0;
				st.error = undefined;
				karaokeConsent.open = false;
				karaokeConsent.enableAfter = false;
			} else if (e.state === 'deleted') {
				st.installed = false;
				st.downloading = false;
				st.downloaded = 0;
				st.error = undefined;
			}
		}),
		listen<CodedMessage>('playback-error', ({ payload }) => {
			if (disposed) return;
			toast.error(eventText(payload, t));
			// No `now-playing` follows a failed load: without this the track stays "loading", its play
			// button spinning and its lyrics waiting (nowlyrics) until another song starts.
			if (playback.now && playback.now.videoId === payload.videoId && playback.now.streamClient === 'loading')
				playback.now.streamClient = 'failed';
		}),
		// auto-skipped an unplayable track
		listen<CodedMessage>('playback-notice', ({ payload }) => {
			if (!disposed) toast(eventText(payload, t));
		}),
		// playlist artwork YouTube wouldn't take
		listen<CodedMessage>('cover-error', ({ payload }) => {
			if (!disposed) toast.error(eventText(payload, t));
		}),
		api.onPlaylistToggled((e) => {
			if (disposed) return;
			if (e.added) {
				noteSavedIn(e.playlistId, [e.song.video_id]);
				if (!mini && e.playlistId !== api.LIKED_MUSIC_ID) {
					bumpLibraryTrackCount(e.playlistId, 1);
					notePlaylistAdd(e.playlistId, [e.song]);
				}
			} else {
				noteUnsavedFrom(e.playlistId, e.song.video_id);
				if (!mini && e.playlistId !== api.LIKED_MUSIC_ID) {
					bumpLibraryTrackCount(e.playlistId, -1);
					if (e.setVideoId) notePlaylistRemove(e.playlistId, e.setVideoId);
				}
			}
			if (e.playlistId === api.LIKED_MUSIC_ID) {
				invalidateCached(LIBRARY_SONGS_KEY);
			}
		}),
		api.onLocalChanged((removed) => {
			if (!disposed) forgetLocal(removed);
		}), // a local file turned out to be gone — drop it everywhere
		api.onAuthChanged((a) => {
			if (disposed) return;
			// A session re-minted behind the user's back (session.rs `refresh_session`, as often as
			// every few minutes) reports the same account. Wiping the library and remounting the page
			// for that blinks the whole window.
			// ponytail: an open comment panel keeps tokens Rust dropped until reopened.
			const same = sameAccount(auth.account, a);
			auth.account = a;
			if (same) {
				console.debug('auth-changed: same account, view kept');
				if (!mini) loadSavedIndex(); // Rust forgot its playlist index
				return;
			}
			resetLibraryForAccount();
			resetRatingsForAccount();
			// Signing out doesn't empty the library: On Repeat and anything saved on this machine
			// are still there, and the backend answers both without touching YouTube.
			if (!mini) {
				loadLibrary(true);
				if (a.signedIn) loadLibraryExtras();
				loadSavedIndex();
			}
			if (!a.signedIn) {
				ui.channelPickerOpen = false;
				ui.channelPickerRequired = false;
				ui.channelIdentities = [];
			}
			clearCached();
			auth.epoch++;
		}),
		api.onAccountSelectionRequired(() => {
			if (!disposed) openChannelPicker(true);
		}),
		api.onLoginError((msg) => {
			if (!disposed) toast.error(msg);
		}),
		api.onLoginDone(() => {
			if (disposed) return;
			toast.success(t('toasts.signed_in'));
			// Signing in again by hand to the same account still reloads what is on screen.
			if (!mini) refreshLanguage();
		}),
		// Listen Together (context/19): mirror the Rust session state; surface notices as toasts.
		// Rust restores the shared clock before applying room playback, even with no UI open.
		api.onLtState((s) => {
			if (!disposed) applyLtState(s);
		}),
		api.onLtNotice((msg) => {
			if (!disposed) toast(msg);
		}),
		api.onLtJoined((user) => {
			if (!disposed) toast(t('dialogs.listen_together.user_joined', { user }));
		}),
		api.onLinkState((s) => {
			if (!disposed) applyLinkState(s);
		})
	];
	const teardown = () => {
		disposed = true;
		started = false;
		subs.forEach((u) => u.then((f) => f()).catch(() => {}));
	};
	api.getQueue()
		.then((q) => {
			// A queue event that beat this snapshot is newer than it.
			if (!disposed && !receivedQueue) playback.queue = q;
		})
		.catch(() => {});
	api.karaokeModelGet()
		.then((sel) => {
			if (!disposed && sel) karaokeSelection.model = sel;
		})
		.catch(() => {});
	void refreshKaraokeModels();
	// The events above are fire-and-forget, and this window missed every one that already fired:
	// on a cold start the backend restores the queue before the UI subscribes, and the mini player
	// is created mid-song. Ask for the current state once rather than guessing at it.
	api.getPlayback()
		.then((s) => {
			if (disposed) return;
			if (!receivedEffects) {
				Object.assign(playback, { speed: s.speed, semitones: s.semitones, reverb: s.reverb });
			}
			playback.volume = s.volume; // before the guard below: the slider is stale either way
			if (playback.now) return; // a real now-playing event beat us to it
			playback.now = s.now;
			playback.rating = s.now?.rating ?? 'indifferent';
			playback.paused = s.paused;
			playback.position = s.position;
			playback.positionAt = performance.now();
			playback.duration = s.duration;
		})
		.catch(() => {});
	if (mini) return teardown;
	refreshDownloadedIds();
	subs.push(api.onDownloadsChanged(() => !disposed && refreshDownloadedIds()));
	// Searches and the look shared with linked devices (src-tauri/src/services/devicelink/sync.rs). Main
	// window only: it owns both, and the mini player would apply each twice.
	subs.push(
		api.onLinkSyncSearches((s) => {
			if (disposed || !pl.mergeSearches(personal, s)) return;
			savePersonal();
			pushSearches();
		}),
		api.onLinkSyncTheme((look) => {
			if (!disposed) applyLinkedLook(look);
		})
	);
	pushSearches(true);
	pushLook();
	// A reload after a dead or hung web process leaves a notice in Rust (#807): this page may be
	// that reload, and a later one of the mini player's arrives as an event. Main only, so the
	// mini player's own reload does not take a notice it never shows.
	const takeRecovery = () =>
		api
			.takeWebRecovery()
			.then((r) => {
				if (!disposed && r) ui.webRecovery = r;
			})
			.catch(() => {});
	subs.push(api.onWebRecovered(takeRecovery));
	takeRecovery();
	api.getSettings()
		.then((s) => {
			if (disposed) return;
			prefs.musicVideos = s.music_videos === 'true';
			prefs.nativeVideo = s.native_video === 'true';
			prefs.ambient = s.ambient_light === 'true';
			prefs.discordRpc = s.discord_rpc === 'true';
			prefs.autoplay = s.autoplay !== 'false';
			prefs.scrobbling = parseScrobbleConfig(s.lastfm_config).enabled;
			prefs.lyricsTranslate = s.lyrics_translate === 'true';
			prefs.offlineMode = s.offline_mode === 'true';
			// Half of what the app shows is YouTube's own text, and Rust asks for it in the language
			// this setting holds (#274). It reads the setting at startup, before the SPA exists to
			// tell it anything, so the two disagree on a fresh install, on a language taken from the
			// system, and on the first launch after this shipped. Put it right and refetch: the pages
			// already on screen were painted in the stale language.
			if (s.locale !== currentLocale.id) {
				pushLocaleToRust(currentLocale.id).then(() => !disposed && refreshLanguage());
			}
		})
		.catch(() => {});
	// Offline the pages show their stored copy, so nothing fails and nothing retries by itself.
	// Rust says when YouTube stops and starts answering (`network`): while it doesn't, the reconnect
	// ladder probes, and that probe is what tells Rust it is back. Then the library and the page on
	// screen are fetched again.
	const refresh = () => {
		if (disposed) return;
		loadLibrary(true);
		if (auth.account?.signedIn) loadLibraryExtras(true);
	};
	window.addEventListener('online', refresh);
	subs.push(Promise.resolve(() => window.removeEventListener('online', refresh)));
	subs.push(
		api.onNetwork((up) => {
			if (disposed) return;
			net.online = up;
			if (!up) return void whenBackOnline(() => {});
			// YouTube's pages only: remounting another (the lyrics editor) could drop unsaved work.
			if (/^\/(?:$|library|playlist\/|album\/|artist\/|search|list|history)/.test(location.pathname))
				refreshView();
			refresh();
		})
	);
	api.getAccount()
		.then((a) => {
			if (disposed) return;
			auth.account = a;
			if (a.signedIn && a.selectionRequired) {
				openChannelPicker(true);
				return;
			}
			loadLibrary();
			// Saved albums and artists too, rather than when the first card menu opens: that menu is
			// already on screen by the time they arrive, offering "Save to library" for albums the
			// account already holds (#364).
			if (a.signedIn) loadLibraryExtras();
			// The crawl behind this is the app's only bulk request, so it runs once here (and on a
			// sign-in), never on navigation. It settles into the background while the first page
			// paints from the stored index. Signed out there is no crawl, and the answer is the
			// playlists on this machine.
			loadSavedIndex();
		})
		.catch(() => {});
	// Scan the local folders once at startup: it seeds the Library's Local tab and, more to the
	// point, prunes shortcuts for music that was deleted while the app was closed.
	scanLocal();
	loadBlocked();
	// Seed the Listen Together state (server URL, any active room after a UI reload).
	api.ltGetState().then((s) => !disposed && applyLtState(s)).catch(() => {});
	api.linkState().then((s) => !disposed && applyLinkState(s)).catch(() => {});
	return teardown;
}