//! The queue itself: what `QueueState` can do, and the pure list operations behind it.

use super::*;

impl QueueState {
    /// Forget the primed next track and its karaoke marks, so an EOF loads it explicitly instead
    /// of trusting a preload that is gone. True if one was primed (the caller clears the player).
    pub(super) fn forget_lookahead(&mut self) -> bool {
        let primed = self.lookahead_loaded.take().is_some();
        self.lookahead_is_karaoke = false;
        self.lookahead_karaoke_model = None;
        primed
    }

    /// A `load` just replaced mpv's playlist with the current track: nothing is primed behind it,
    /// and the karaoke slots name only it.
    pub(super) fn loaded(&mut self, cur: crate::karaoke::PrepareRequest) {
        self.forget_lookahead();
        self.karaoke_cur = Some(cur);
        self.karaoke_next = None;
        self.karaoke_next2 = None;
    }

    /// What the shuffle button shows.
    pub(super) fn shows_shuffle(&self) -> bool {
        self.shuffle_orig.is_some() || self.room_shuffle
    }

    /// Take one row out of the queue, and its copy out of the pre-shuffle snapshot, or turning
    /// shuffle off rebuilds the queue with it back in. Matched whole, so of two copies of a song
    /// (two playlist rows, different `set_video_id`) the right one goes. Never by video id alone:
    /// adds carried into a shuffled `play_tracks` are not in the snapshot, and one that is also in
    /// the playlist would take the playlist's row with it. `current` is the caller's to fix.
    pub(super) fn remove_row(&mut self, index: usize) -> SongItem {
        let item = self.items.remove(index);
        if let Some(orig) = self.shuffle_orig.as_mut() {
            if let Some(at) = orig.iter().position(|s| *s == item) {
                orig.remove(at);
            }
        }
        item
    }

    /// `on_starving` wants another fresh link for `vid`: which one this is (from 1), or `None` once
    /// this play has had [`MAX_STARVE_RELOADS`].
    pub(super) fn starve_reload(&mut self, vid: &str) -> Option<u8> {
        let n = match &self.starved {
            Some((id, n)) if id == vid => *n,
            _ => 0,
        };
        (n < MAX_STARVE_RELOADS).then(|| {
            self.starved = Some((vid.to_owned(), n + 1));
            n + 1
        })
    }

    /// Move the play pointer within the same queue.
    pub(super) fn seek_to(&mut self, index: usize) {
        self.current = index;
        // Every advance and every jump routes through here, which makes it the one place the
        // one-retry marker can go stale. Without this it is "retried once, ever": a track that
        // was retried in the morning gets no retry tonight.
        self.retried = None;
        self.starved = None;
        // Past the head, Previous has a track of its own, and coming back to the head later (a
        // repeat-all wrap, a click on the first row) must not swap this queue for a stale one.
        if index > 0 {
            self.prev_context = None;
        }
    }

    /// Set this queue aside so Previous can come back to it. `position` is mpv's.
    ///
    /// Takes `items`, `shuffle_orig` and `dynamic` rather than cloning them, so this may only be
    /// called from a caller that replaces them immediately afterwards, which is exactly what a
    /// queue replacement is. Anything that reads them (`shuffle_orig.is_some()` and `dynamic` for
    /// sticky shuffle, `upcoming_queued` for the carried manual adds) has to read them before this.
    pub(super) fn keep_context(&mut self, position: f64) {
        // A new queue is a new play even of the same song (play it again from a card), so it gets
        // fresh links again. Not cleared by a load: a reload must not refill its own budget.
        self.starved = None;
        if self.items.is_empty() {
            return;
        }
        // Clamped, so `restore_context` can index with it: a queue whose tail was trimmed under a
        // pointer sitting on it would otherwise be a panic hours later, in an unrelated press.
        let current = self.current.min(self.items.len() - 1);
        self.prev_context = Some(PrevContext {
            items: std::mem::take(&mut self.items),
            current,
            shuffle_orig: self.shuffle_orig.take(),
            dynamic: std::mem::take(&mut self.dynamic),
            radio_seed: self.radio_seed.take(),
            source_name: self.source_name.take(),
            source_id: self.source_id.take(),
            radio: self.radio,
            position,
        });
    }

    /// Put a kept queue back. Returns the track to start and where to resume it.
    pub(super) fn restore_context(&mut self, prev: PrevContext) -> (String, f64) {
        let video_id = prev.items[prev.current].video_id.clone();
        self.items = prev.items;
        self.epoch += 1;
        self.current = prev.current;
        self.shuffle_orig = prev.shuffle_orig;
        self.dynamic = prev.dynamic;
        self.radio_seed = prev.radio_seed;
        self.source_name = prev.source_name;
        self.source_id = prev.source_id;
        self.radio = prev.radio;
        self.lookahead_loaded = None; // mpv's primed next belongs to the queue we just dropped
        self.hydrating = None; // as does any radio still being fetched for it
        self.retried = None;
        self.starved = None;
        (video_id, prev.position)
    }

    /// The last row a suggestion can't go in front of: the track after the playing one, whether or
    /// not it's primed yet. A prime still resolving would land on a row that's no longer next and
    /// be thrown away, leaving nothing primed. Further on when the lookahead sits further on.
    pub(super) fn suggestion_pivot(&self) -> usize {
        let primed = self.lookahead_loaded.filter(|&i| i > self.current).unwrap_or(self.current);
        primed.max(self.current + 1)
    }

    pub(super) fn shuffle_mode(&self) -> Shuffle {
        match (self.shuffle_orig.is_some(), self.dynamic) {
            (false, _) => Shuffle::Off,
            (true, false) => Shuffle::On,
            (true, true) => Shuffle::Dynamic,
        }
    }

    /// Dynamic shuffle draws on the radio of the playlist or album that's playing. A radio, a mix
    /// or a queue started from one song is all suggestions already, and a playlist on this machine
    /// or a local album has no radio to draw on, so those keep the two-state button.
    pub(super) fn dynamic_allowed(&self) -> bool {
        !self.radio
            && self.radio_seed.is_some()
            && self.source_id.is_some()
            && !is_mix(self.source_id.as_deref())
    }

    /// Move shuffle to `next`. Turning it on snapshots the order and shuffles what's still to
    /// play; on to dynamic only marks the queue, the suggestions arrive with their fetch
    /// ([`AppState::top_up_suggestions`]). Turning it off restores the snapshot, which never holds
    /// a suggestion, so they all go with it. Returns whether anything changed.
    pub(super) fn set_shuffle(&mut self, next: Shuffle, whole: bool) -> bool {
        let cur = self.shuffle_mode();
        if cur == next || self.items.is_empty() {
            return false;
        }
        match (cur, next) {
            (Shuffle::Off, _) => {
                self.shuffle_orig = Some(self.items.clone());
                let current = self.current;
                shuffle_upcoming(&mut self.items, current, whole);
            }
            (_, Shuffle::Off) => {
                let mut orig = self.shuffle_orig.take().unwrap_or_default();
                let playing = self.items[self.current].clone();
                // What's playing stays playing. A suggestion isn't in the snapshot, and without
                // this `unshuffled` would point the queue at whichever row sits at its index
                // there while mpv carries on with the suggestion. It goes in behind the last of
                // the playlist's own tracks to play, so the playlist carries on from there.
                if !orig.iter().any(|i| i.video_id == playing.video_id) {
                    let at = self.items[..self.current]
                        .iter()
                        .rev()
                        .find(|i| !i.suggested)
                        .and_then(|prev| orig.iter().position(|o| o.video_id == prev.video_id))
                        .map_or(0, |p| p + 1);
                    orig.insert(at, playing.clone());
                }
                // The shuffled prefix (through the playing track) is what's already been played:
                // the restored order must not offer any of it again.
                let heard: HashSet<String> =
                    self.items[..=self.current].iter().map(|i| i.video_id.clone()).collect();
                let (items, idx) = unshuffled(orig, &heard, &playing.video_id, self.current);
                self.items = items;
                self.current = idx;
            }
            (Shuffle::Dynamic, Shuffle::On) => {
                retain_upcoming(self, |i| !i.suggested);
            }
            // On to dynamic: nothing to move until the suggestions arrive.
            _ => {}
        }
        self.dynamic = next == Shuffle::Dynamic;
        if self.dynamic {
            // Turned on afresh: the queue may have changed since an anchor's page came back with
            // nothing new for it (a manual add that held its one song, since removed).
            self.suggest_dry = None;
        }
        true
    }
}

impl Shuffle {
    pub(crate) fn parse(mode: &str) -> Option<Self> {
        match mode {
            "off" => Some(Self::Off),
            "on" => Some(Self::On),
            "dynamic" => Some(Self::Dynamic),
            _ => None,
        }
    }
}

/// Where an "Add to queue" lands: the tail of the queue, behind the rest of the album or playlist
/// that is playing and everything added before it, so it plays when they are done (#369). "Play
/// next" is the way to hear something sooner. Ahead of autoplay's continuation, though: that is
/// filler the user never picked, and it tops itself up forever.
///
/// A radio is that kind of filler from its first track, so there an add goes behind the manual
/// adds right after the playing track instead.
pub(super) fn enqueue_at(q: &QueueState) -> usize {
    let start = (q.current + 1).min(q.items.len());
    if q.radio {
        let mut at = start;
        while q.items.get(at).is_some_and(|i| i.queued || i.queued_end) {
            at += 1;
        }
        return at;
    }
    q.items[start..].iter().position(|i| i.autoplay).map_or(q.items.len(), |p| start + p)
}

/// Where the rest of the playing album or playlist goes as its pages arrive: behind what is
/// already queued of it, in front of the user's own adds at the tail and of autoplay.
pub(super) fn context_end(q: &QueueState) -> usize {
    let mut at = (q.current + 1).min(q.items.len());
    while q.items.get(at).is_some_and(|i| i.queued) {
        at += 1;
    }
    q.items[at..].iter().position(|i| i.queued_end || i.autoplay).map_or(q.items.len(), |p| at + p)
}

/// Drop every copy of `ids` already in the queue, so a manual add moves the track instead of
/// duplicating it (the "prevent duplicates" setting). The playing track is never dropped, and
/// `current` follows its own track down. Returns whether anything went.
pub(super) fn drop_duplicates(
    items: &mut Vec<SongItem>,
    current: &mut usize,
    ids: &HashSet<&str>,
) -> bool {
    let mut removed = false;
    for i in (0..items.len()).rev() {
        if i != *current && ids.contains(items[i].video_id.as_str()) {
            items.remove(i);
            if i < *current {
                *current -= 1;
            }
            removed = true;
        }
    }
    removed
}

/// Keep only the upcoming tracks `keep` accepts; played and playing ones always stay. Returns
/// whether anything went. The pre-shuffle snapshot loses the same tracks, or turning shuffle off
/// would bring them back.
pub(super) fn retain_upcoming(q: &mut QueueState, keep: impl Fn(&SongItem) -> bool) -> bool {
    let cur = q.current;
    let before = q.items.len();
    let mut i = 0;
    q.items.retain(|item| {
        let k = i <= cur || keep(item);
        i += 1;
        k
    });
    if q.items.len() == before {
        return false;
    }
    if let Some(orig) = q.shuffle_orig.as_mut() {
        let left: HashSet<&str> = q.items.iter().map(|i| i.video_id.as_str()).collect();
        orig.retain(|item| keep(item) || left.contains(item.video_id.as_str()));
    }
    true
}

/// Where a "Play next" track goes: right after the current song, behind any earlier "Play next"
/// adds (`queued`, FIFO — includes solo adds, guest suggestions, and host adds), ahead of anything
/// added with "Add to queue" (`queued_end`) and of the upcoming playlist.
pub(super) fn guest_insert_index(items: &[SongItem], current: usize) -> usize {
    let mut at = (current + 1).min(items.len());
    while items.get(at).map(|i| i.queued).unwrap_or(false) {
        at += 1;
    }
    at
}

/// The queue index that plays after `current`, honoring repeat-all wrap. `None` at the tail
/// when repeat is off (exhausted) or one (mpv loops the file itself — the queue never advances).
pub(super) fn next_index(len: usize, current: usize, repeat: RepeatMode) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let next = current + 1;
    if next < len {
        Some(next)
    } else if repeat == RepeatMode::All {
        Some(0)
    } else {
        None
    }
}

/// Un-shuffle: restore the snapshot, re-locate the playing track in it, then drop from what's
/// still *upcoming* anything the shuffle already played (`heard`). Restoring verbatim re-queues
/// those: shuffle through a whole album and the tracks that happen to sit after the last shuffled
/// one in album order come back as "up next" the moment shuffle goes off, even though they just
/// played. Heard tracks *behind* the playing one stay — they're the hidden history, and removing
/// them would only move the playing track's index for no visible gain.
/// ponytail: dupes match by videoId — the same song twice in one queue keeps only its first copy
/// past the playing track; harmless (identical items).
pub(super) fn unshuffled(
    orig: Vec<SongItem>,
    heard: &HashSet<String>,
    playing_id: &str,
    fallback: usize,
) -> (Vec<SongItem>, usize) {
    let idx = orig
        .iter()
        .position(|i| i.video_id == playing_id)
        .unwrap_or_else(|| fallback.min(orig.len().saturating_sub(1)));
    let mut items = orig;
    let mut i = 0;
    items.retain(|it| {
        let keep = i <= idx || !heard.contains(&it.video_id);
        i += 1;
        keep
    });
    // Manual adds go back where they belong rather than wherever the snapshot happens to hold them
    // (they're appended to it as they're made): "Play next" to the boundary, "Add to queue" behind
    // the playlist (#369). They're queue state, not playlist order. Order among them is kept.
    let tail = items.split_off((idx + 1).min(items.len()));
    let (next, rest): (Vec<_>, Vec<_>) = tail.into_iter().partition(|it| it.queued);
    let (added, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|it| it.queued_end);
    items.extend(next);
    items.extend(rest);
    items.extend(added);
    (items, idx)
}

/// The unplayed manual adds (after `current`, either marker) — carried into a new queue on a
/// context switch so what the user lined up survives them playing something else.
pub(super) fn upcoming_queued(items: &[SongItem], current: usize) -> Vec<SongItem> {
    items.iter().skip(current + 1).filter(|i| i.queued || i.queued_end).cloned().collect()
}

/// Fisher–Yates over the *upcoming* items only — the playing track and the already-played prefix
/// stay put, and the leading run of manually-queued tracks keeps its spot: "Next in queue" plays
/// next regardless of shuffle (Spotify semantics). Autoplay tracks stay *behind* the remaining
/// queue tracks (each section shuffled within itself) — shuffle never promotes radio filler ahead
/// of the playlist. Dynamic shuffle's suggestions come out first and are lined up again behind
/// the new order ([`interleave_suggestions`]), so they stay spread through it instead of clumping.
pub(super) fn shuffle_upcoming(items: &mut Vec<SongItem>, current: usize, whole: bool) {
    use rand::seq::SliceRandom;
    let first = (current + 1).min(items.len());
    let (lifted, kept): (Vec<_>, Vec<_>) =
        items.split_off(first).into_iter().partition(|i| i.suggested);
    items.extend(kept);
    let mut start = first;
    while items.get(start).is_some_and(|i| i.queued || (!whole && i.queued_end)) {
        start += 1;
    }
    shuffle_added_runs(&mut items[first..start]);
    if whole && start < items.len() {
        // "Shuffle the whole queue": the playlist and what was added to it are one mix. Play next
        // stays next (pinned above), autoplay stays last: it is filler that tops up from the end.
        items[start..].shuffle(&mut rand::thread_rng());
        items[start..].sort_by_key(|i| i.autoplay);
    } else if start < items.len() {
        // The playlist, then what was added at the tail (#369), then autoplay. Each group stays
        // where it is and is shuffled within itself: an add plays after the playlist, shuffled or
        // not. Stable, so the adds keep their order through the sort.
        let rest = &mut items[start..];
        rest.sort_by_key(|i| (i.autoplay, i.queued_end));
        let playlist = rest.iter().take_while(|i| !i.autoplay && !i.queued_end).count();
        let added = playlist + rest[playlist..].iter().take_while(|i| !i.autoplay).count();
        rest[..playlist].shuffle(&mut rand::thread_rng());
        shuffle_added_runs(&mut rest[playlist..added]);
        rest[added..].shuffle(&mut rand::thread_rng());
    }
    interleave_suggestions(items, current, lifted, whole);
}
