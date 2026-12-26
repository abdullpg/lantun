//! Keeping the queue fed: autoplay radio and suggestions.

use super::*;

impl AppState {
    /// Autoplay enabled? Default on; only an explicit `"false"` disables it (mirrors
    /// `history_enabled`).
    pub(super) fn autoplay_enabled(&self) -> bool {
        self.db.get_setting("autoplay").map(|v| v != "false").unwrap_or(true)
    }

    /// Reorder a radio page so the songs you heard lately come last. YouTube ranks a radio the same
    /// way every time it is asked for the same seed, so every radio on a song, and every autoplay
    /// after the same playlist, used to open on the same handful of tracks.
    pub(super) fn freshen_radio(&self, items: &mut [SongItem]) {
        const RECENT: i64 = 30 * 24 * 3600;
        let heard = self.db.last_played(now_secs() - RECENT).into_iter().collect();
        freshen(items, &heard);
    }

    /// Lift the hold `play_song` put on the autoplay trigger while it hydrated a radio, unless a
    /// newer queue has taken it over in the meantime (its own `play_song` clears it).
    pub(super) async fn end_hydration(&self, gen: u64) {
        let mut q = self.queue.lock().await;
        if q.hydrating == Some(gen) {
            q.hydrating = None;
        }
    }

    /// Extend the queue with radio continuation when it's nearly out (autoplay). Returns how many
    /// tracks were appended. Guards: setting on, repeat Off, not a guest, tail near (last two
    /// tracks), generation unchanged across the network call. Continuation matches where the queue
    /// came from: playlist/album radio (`radio_seed`) or song radio seeded from the last track.
    /// Dedupes against the entire current queue; caps at `AUTOPLAY_BATCH` per hop. When the radio
    /// returns nothing new, playback later stops exactly as pre-autoplay (no retry loop).
    pub(super) async fn extend_queue_radio(self: &std::sync::Arc<Self>, gen: u64) -> usize {
        const AUTOPLAY_BATCH: usize = 20;
        if !self.autoplay_enabled() || self.lt.is_guest().await {
            return 0;
        }
        let (last_video, seed) = {
            let q = self.queue.lock().await;
            if q.hydrating == Some(gen) {
                // This queue's own `play_song` is already fetching its radio (#255). Keyed to the
                // generation: a marker left by a queue that has since been replaced (`play_index`
                // and the other load paths bump the generation without clearing it) must not stop
                // the new queue from topping itself up.
                return 0;
            }
            if q.repeat != RepeatMode::Off {
                return 0; // the queue never exhausts under repeat
            }
            if q.items.len().saturating_sub(q.current) > 2 {
                return 0; // tail not near yet
            }
            let Some(last) = q.items.last() else { return 0 };
            // Nothing to continue from when the queue ends on a local file: its path is not a
            // videoId, and a queue of local music is exactly the case that has to work offline.
            if q.radio_seed.is_none() && crate::local::is_local_song(&last.video_id) {
                return 0;
            }
            let seed = q.radio_seed.clone().unwrap_or_else(|| format!("RDAMVM{}", last.video_id));
            (last.video_id.clone(), seed)
        };
        let Some(client) = self.clients.get(innertube::METADATA_CLIENT) else { return 0 };
        // Snapshot → network → re-lock, same discipline as `prime_lookahead`; the generation check
        // between them is what makes it safe, and `absorb_radio` dedupes against the queue as it
        // is after the fetch, so whatever grew it meanwhile can't come back as a duplicate.
        let fresh = match self.it.next(client, Some(&last_video), Some(&seed)).await {
            Ok(next) => next.items,
            Err(e) => {
                tracing::warn!(error = %e, "autoplay radio fetch failed");
                return 0;
            }
        };
        let added = self.absorb_radio(fresh, gen, &seed, AUTOPLAY_BATCH).await;
        if added > 0 {
            return added;
        }
        // A radio window can come back entirely blocked. Re-requesting the same seed from the same
        // anchor returns the same page, so escalate the way `start_radio` does: a song radio on the
        // last track, which `fetch_radio` bounces through `automixPreviewVideoRenderer` into a
        // different mix. Once, only when the user actually blocks anyone, so an install that has
        // blocked nobody keeps today's exact behavior.
        if self.generation.load(Ordering::SeqCst) != gen {
            return 0; // user moved on; a second fetch would be thrown away too
        }
        if crate::blocked::list(&self.db).is_empty() {
            return 0;
        }
        let song_seed = format!("RDAMVM{last_video}");
        let Ok((fresh, seed)) = self.fetch_radio(Some(&last_video), &song_seed).await else {
            return 0;
        };
        self.absorb_radio(fresh, gen, &seed, AUTOPLAY_BATCH).await
    }

    /// Dynamic shuffle: line up more suggestions when the ones ahead are running low. One `/next`
    /// on the playlist's radio, anchored on the playing track; [`suggestion_anchor`] makes this a
    /// no-op for almost every track start, and a page with nothing new isn't asked for twice.
    /// Keyed to the queue (`epoch`), not the load: a skip within the queue doesn't void the page.
    pub(super) async fn top_up_suggestions(self: &std::sync::Arc<Self>) {
        if self.lt.is_guest().await {
            return;
        }
        let Some(client) = self.clients.get(innertube::METADATA_CLIENT) else { return };
        let whole = self.shuffle_whole_queue();
        let (epoch, seed, anchor) = {
            let mut q = self.queue.lock().await;
            let epoch = q.epoch;
            let Some(anchor) = suggestion_anchor(&q, whole) else { return };
            let dry = q.suggest_dry.as_ref().is_some_and(|(e, a)| *e == epoch && *a == anchor);
            if dry || q.suggest_inflight == Some(epoch) {
                return;
            }
            let Some(seed) = q.radio_seed.clone() else { return };
            q.suggest_inflight = Some(epoch);
            (epoch, seed, anchor)
        };
        let page = match self.it.next(client, Some(&anchor), Some(&seed)).await {
            Ok(page) => Some(page),
            Err(e) => {
                // Not marked dry: the next track start asks again.
                tracing::warn!(error = %e, "dynamic shuffle: suggestion fetch failed");
                None
            }
        };
        let failed = page.is_none();
        let mut fresh = page.map(|p| p.items).unwrap_or_default();
        // Before the cap `interleave_suggestions` applies: songs you haven't heard lately first.
        self.freshen_radio(&mut fresh);
        // Joined a room while we fetched: the queue is the host's now.
        let guest = self.lt.is_guest().await;
        let added = {
            let mut q = self.queue.lock().await;
            if q.suggest_inflight == Some(epoch) {
                q.suggest_inflight = None;
            }
            if guest || q.epoch != epoch || !q.dynamic {
                return; // another queue, or switched off while we fetched
            }
            // The playlist's radio is mostly the playlist: drop what it already holds, including
            // the pages a background walk hasn't reached in `items` yet but has in the snapshot.
            let mut have: HashSet<String> = q
                .items
                .iter()
                .chain(q.shuffle_orig.iter().flatten())
                .map(|i| i.video_id.clone())
                .collect();
            fresh.retain(|i| have.insert(i.video_id.clone()));
            // Dry means the radio had nothing new, not that there was nowhere to put it: a page
            // walked in later can make room for the same answer.
            if fresh.is_empty() && !failed {
                q.suggest_dry = Some((epoch, anchor));
            }
            let next_id = |q: &QueueState| {
                let at = next_index(q.items.len(), q.current, q.repeat);
                (at, at.and_then(|i| q.items.get(i)).map(|i| i.video_id.clone()))
            };
            let (_, before) = next_id(&q);
            let pivot = q.suggestion_pivot();
            let added = interleave_suggestions(&mut q.items, pivot, fresh, whole);
            // The pivot keeps suggestions behind the next track, but at the end of a repeat-all
            // queue the next track is the wrap to the top, and a suggestion at the tail comes
            // first. mpv would otherwise play the primed wrap. Same check as `fill_playlist`.
            let (expected, after) = next_id(&q);
            if q.lookahead_loaded.is_some() && (q.lookahead_loaded != expected || before != after) {
                q.lookahead_loaded = None;
                let _ = self.player.clear_playlist();
            }
            added
        };
        if added > 0 {
            tracing::info!(added, seed = %seed, "dynamic shuffle lined up suggestions");
            self.emit_queue().await;
            self.persist_queue().await;
            self.lt_broadcast_queue().await;
            // A no-op when the primed track is still next.
            self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        }
    }

    /// Append a fetched radio page to the tail of the queue and run the bookkeeping that follows.
    /// Returns how many tracks landed. The generation check lives here because every caller was on
    /// the network right before it.
    pub(super) async fn absorb_radio(
        self: &std::sync::Arc<Self>,
        mut fresh: Vec<SongItem>,
        gen: u64,
        seed: &str,
        cap: usize,
    ) -> usize {
        if self.generation.load(Ordering::SeqCst) != gen {
            return 0; // user moved on while we fetched
        }
        // Switched off while we fetched: `autoplay_changed` has already cleared the tail, and
        // appending now would put back the tracks the switch just took away.
        if !self.autoplay_enabled() {
            return 0;
        }
        // Before the cap: the batch that lands is the songs you haven't heard, when there are any.
        self.freshen_radio(&mut fresh);
        let (added, trimmed) = {
            let mut q = self.queue.lock().await;
            // Against the queue as it is *now*, not a snapshot from before the fetch: a playlist
            // fill, a guest add or `play_song`'s own hydration can all have appended something
            // while we were on the network, and dropping a stale set on top of it duplicates.
            let existing: HashSet<String> = q.items.iter().map(|i| i.video_id.clone()).collect();
            let added = merge_radio(&mut q.items, fresh, existing, cap);
            // Not while shuffle is on: `shuffle_orig` is a parallel clone of the list and rebasing
            // both consistently is a bigger change than this one. Deliberate, see plan 039.
            let trimmed = if added > 0 && q.shuffle_orig.is_none() {
                let cur = q.current;
                let dropped = trim_played(&mut q.items, cur, KEEP_PLAYED);
                if dropped > 0 {
                    q.current -= dropped;
                    // Only ever set to `current` or `current + 1`, so this never underflows.
                    q.lookahead_loaded = q.lookahead_loaded.map(|i| i.saturating_sub(dropped));
                }
                dropped
            } else {
                0
            };
            (added, trimmed)
        };
        if added > 0 {
            tracing::info!(added, trimmed, seed = %seed, "autoplay extended the queue");
            if trimmed == 0 {
                self.emit_queue_appended(added).await;
            } else {
                self.emit_queue().await; // the front moved, so indices shifted: send the truth
            }
            self.persist_queue().await;
            self.lt_broadcast_queue().await;
            // Appending at the tail never touches a primed lookahead slot; this covers the
            // "current was last, nothing was primed" case.
            self.prime_lookahead(gen).await;
        }
        added
    }
}

/// The autoplay radio seed for a queue source: playlist/album pages pass their playlist id
/// (`VL…` browseId or bare `OLAK5uy_…`/`PL…`) → `RDAMPL<id>` playlist radio. `None` (single
/// song / artist top-songs) → no pinned seed; autoplay seeds `RDAMVM<last video>` at extension
/// time instead. A playlist on this machine has no YouTube radio, so it gets no seed either, while
/// keeping its `source_id` (that is what the player's "Remove from this playlist" writes to).
pub(super) fn radio_seed_for(source_id: Option<String>) -> Option<String> {
    source_id.filter(|id| !is_local_playlist(id)).map(|id| {
        let id = id.strip_prefix("VL").unwrap_or(&id);
        // A mix id already *is* a radio playlist; wrapping it in another `RDAMPL` asks for a
        // playlist YouTube has never heard of. This is the seed that continues a mix past the page
        // the UI had loaded, since `fill_playlist` deliberately doesn't walk one.
        if id.starts_with("RD") {
            id.to_owned()
        } else {
            format!("RDAMPL{id}")
        }
    })
}

/// Replace everything after the playing track with a radio, keeping the history, the current song
/// and any unplayed manual adds. Deduped against what survives, so the seed can't come round again
/// two tracks later. The tracks aren't marked `autoplay`: this queue is what the user asked for,
/// not filler appended behind one.
pub(super) fn splice_radio_into(
    q: &mut QueueState,
    items: Vec<SongItem>,
    seed: String,
    title: Option<String>,
) {
    let carried = upcoming_queued(&q.items, q.current);
    q.items.truncate(q.current + 1);
    q.items.extend(carried);
    let mut seen: HashSet<String> = q.items.iter().map(|i| i.video_id.clone()).collect();
    for item in items {
        if seen.insert(item.video_id.clone()) {
            q.items.push(item);
        }
    }
    q.radio_seed = Some(seed);
    q.source_name = title;
    q.source_id = None; // a radio is nobody's playlist to edit
    q.radio = true;
    // A radio is all suggestions already (`dynamic_allowed`).
    q.dynamic = false;

    // Shuffle is sticky across queues: re-snapshot the new order as the "original", then shuffle
    // what's upcoming (same handling as a radio hydration in `play_song`).
    if q.shuffle_orig.is_some() {
        q.shuffle_orig = Some(q.items.clone());
        let cur = q.current;
        // A radio's adds already sit right behind the playing track, pinned either way.
        shuffle_upcoming(&mut q.items, cur, false);
    }
}

/// How many already-played rows an endlessly-extending queue keeps behind the play pointer.
///
/// Autoplay appends forever and nothing used to drop anything, so a long session grew the item list
/// without bound (measured 336,776 bytes of `queue_json` on a real install). Every append re-emits
/// the whole list as a JavaScript source string and rewrites the whole blob, so the per-track cost
/// rose with how long you had been listening. 200 is past any plausible scroll-back in the panel.
pub(super) const KEEP_PLAYED: usize = 200;

/// The track the panel's "Back to …" offers, which is the one `restore_prev_context` would start.
/// `None` unless the restore is actually reachable: a kept queue, and the pointer still at the head
/// of the one that replaced it. So the line appears with the new queue and goes away by itself the
/// moment playback moves on from it.
pub(super) fn prev_track_title(q: &QueueState) -> Option<&str> {
    if q.current != 0 {
        return None;
    }
    let prev = q.prev_context.as_ref()?;
    Some(prev.items[prev.current].title.as_str())
}

/// Drop played rows beyond `keep` from the front, returning how many were removed so the caller can
/// rebase every index that pointed into `items`.
pub(super) fn trim_played(
    items: &mut Vec<innertube::SongItem>,
    current: usize,
    keep: usize,
) -> usize {
    let drop = current.saturating_sub(keep);
    if drop == 0 {
        return 0;
    }
    items.drain(..drop);
    drop
}

/// [`AppState::freshen_radio`]'s order: songs not in `heard` keep YouTube's order and go first,
/// then the heard ones, least recently heard first, so a page heard end to end still rotates.
pub(super) fn freshen(items: &mut [SongItem], heard: &std::collections::HashMap<String, i64>) {
    // Stable, and `None` sorts before any `Some`.
    items.sort_by_key(|i| heard.get(&i.video_id).copied());
}

/// Append radio-continuation tracks to the queue: dedupe against `existing` (the whole current
/// queue + everything appended this hop), cap at `cap`, and mark each as `autoplay` so the UI can
/// show where the chosen queue ends and autoplay begins. Returns how many were appended.
pub(super) fn merge_radio(
    items: &mut Vec<SongItem>,
    fresh: Vec<SongItem>,
    mut existing: HashSet<String>,
    cap: usize,
) -> usize {
    let mut added = 0;
    for mut item in fresh {
        if added >= cap {
            break;
        }
        if !existing.insert(item.video_id.clone()) {
            continue; // already in the queue (or appended this hop)
        }
        item.autoplay = true;
        items.push(item);
        added += 1;
    }
    added
}

/// Dynamic shuffle's spacing: this many of the playlist's own tracks, then a suggestion.
pub(super) const DYNAMIC_EVERY: usize = 2;

/// Dynamic shuffle asks for more suggestions once this few are left ahead.
pub(super) const DYNAMIC_AHEAD: usize = 3;

/// A row a suggestion may follow: one of the playlist's own tracks. Not a Play next row, and not
/// an Add to queue row either, unless the whole queue is shuffled as one mix.
pub(super) fn takes_suggestion(item: &SongItem, whole: bool) -> bool {
    !item.suggested && !item.autoplay && !item.queued && (whole || !item.queued_end)
}

/// Where suggestions go, as indices into `items` before any goes in: one after every
/// [`DYNAMIC_EVERY`] playlist tracks, carrying on after the last suggestion already there so
/// nothing in place moves. Only past `pivot` (the playing track, or the primed one behind it), and
/// not into autoplay. The count runs back from there to the last suggestion, so the tracks already
/// heard count: the playing one is the first of every three, not a free one before the count.
pub(super) fn suggestion_slots(items: &[SongItem], pivot: usize, whole: bool) -> Vec<usize> {
    let start = (pivot + 1).min(items.len());
    let mut at = items[start..].iter().rposition(|i| i.suggested).map_or(start, |p| start + p + 1);
    let mut run = items[..at]
        .iter()
        .rev()
        .take_while(|i| !i.suggested)
        .filter(|i| takes_suggestion(i, whole))
        .count();
    let mut slots = Vec::new();
    loop {
        // Only straight after one of the playlist's own tracks: a count that came due inside a
        // Play next block waits for the block to end and the next playlist track to play.
        if run >= DYNAMIC_EVERY && at > 0 && takes_suggestion(&items[at - 1], whole) {
            slots.push(at);
            run = 0;
        }
        if at >= items.len() || items[at].autoplay {
            return slots;
        }
        run += usize::from(takes_suggestion(&items[at], whole));
        at += 1;
    }
}

/// Line `fresh` up in [`suggestion_slots`], marked. What doesn't fit is dropped. Returns how many
/// went in.
pub(super) fn interleave_suggestions(
    items: &mut Vec<SongItem>,
    pivot: usize,
    fresh: Vec<SongItem>,
    whole: bool,
) -> usize {
    let slots = suggestion_slots(items, pivot, whole);
    let placed: Vec<_> = slots.into_iter().zip(fresh).collect();
    // Back to front, so each index is still the one it was computed against.
    for (at, mut item) in placed.iter().rev().cloned() {
        item.suggested = true;
        items.insert(at, item);
    }
    placed.len()
}

/// The track dynamic shuffle's next radio page should be anchored on, when it wants one: the
/// playing track. `None` while more than [`DYNAMIC_AHEAD`] suggestions are lined up, or when
/// there's nowhere left to put another ([`suggestion_slots`]).
pub(super) fn suggestion_anchor(q: &QueueState, whole: bool) -> Option<String> {
    let current = q.items.get(q.current).filter(|_| q.dynamic)?;
    let ahead = &q.items[q.current + 1..];
    let ahead = &ahead[..ahead.iter().position(|i| i.autoplay).unwrap_or(ahead.len())];
    if ahead.iter().filter(|i| i.suggested).count() > DYNAMIC_AHEAD {
        return None;
    }
    let room = !suggestion_slots(&q.items, q.suggestion_pivot(), whole).is_empty();
    (room && !crate::local::is_local_song(&current.video_id)).then(|| current.video_id.clone())
}
