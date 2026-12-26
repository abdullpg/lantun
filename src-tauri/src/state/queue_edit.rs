//! The user's queue actions: next and previous, shuffle, repeat, add, remove, move.

use super::*;

impl AppState {
    /// Advance/rewind the queue (OS "next"/"previous" keys + the UI's skip buttons). `play_index`
    /// itself no-ops for guests.
    pub async fn next_in_queue(self: &std::sync::Arc<Self>) {
        if self.link_route(|_| Some(RemoteAction::Next)) {
            return;
        }
        if self.lt.guest_control(RemoteAction::Next).await {
            return;
        }
        self.next_in_queue_local().await;
    }

    /// [`Self::next_in_queue`] on this desktop's own queue, never sent to a linked device: for
    /// callers that mean the queue here, not whatever the player bar shows.
    pub(super) async fn next_in_queue_local(self: &std::sync::Arc<Self>) {
        let i = {
            let q = self.queue.lock().await;
            // Manual next escapes a repeat-one loop (the next track then loops too), so treat One
            // as All here: with any repeat engaged the queue wraps instead of dead-ending.
            let repeat = if q.repeat == RepeatMode::One { RepeatMode::All } else { q.repeat };
            next_index(q.items.len(), q.current, repeat)
        };
        match i {
            Some(i) => self.play_index(i).await,
            // Repeat off at the tail. Autoplay tops the queue up asynchronously (on track start /
            // track end), so the continuation may simply not have landed yet — fetch it now rather
            // than leaving Skip a dead button. Still a no-op when autoplay is off, when the user is
            // a guest, or when the radio returns nothing: there genuinely is no next track then.
            None => {
                let gen = self.generation.load(Ordering::SeqCst);
                if self.extend_queue_radio(gen).await > 0 {
                    let next = self.queue.lock().await.current + 1;
                    self.play_index(next).await;
                }
            }
        }
    }

    /// Previous: rewind first, step back second (issue #187). Past the first few seconds of a
    /// track, Previous restarts it, the convention every other transport follows, so reaching the
    /// earlier track means pressing it again from the top. Guests fall through to `play_index`,
    /// which is where they get the host-only hint.
    pub async fn prev_in_queue(self: &std::sync::Arc<Self>) {
        if self.link_route(|_| Some(RemoteAction::Previous)) {
            return;
        }
        // The host's position decides between rewinding and stepping back.
        if self.lt.guest_control(RemoteAction::Previous).await {
            return;
        }
        if self.current_position() > PREV_REWIND_SECS && !self.lt.is_guest().await {
            let _ = self.user_seek(0.0).await;
            return;
        }
        // Nothing in front of the head of the queue, so the last thing actually played is in
        // whatever this queue replaced. Falls through to the restart below when there is none.
        if self.restore_prev_context().await {
            return;
        }
        let i = self.queue.lock().await.current.saturating_sub(1);
        self.play_index(i).await;
    }

    /// Previous at the head of a queue that replaced another one: put that one back, at the track
    /// and position it was left at. Returns whether it happened.
    ///
    /// Only from the head. Anywhere else Previous has a track of its own to step back to, and the
    /// queue panel shows that order, so stepping somewhere it doesn't show would be a surprise.
    ///
    /// Also the queue panel's "Back to …" line (`prev_track_title`), which is why this is public:
    /// that button isn't Previous, so it works however long the new track has been playing.
    pub async fn restore_prev_context(self: &std::sync::Arc<Self>) -> bool {
        if self.lt.is_guest().await {
            return false; // host-driven; the fall-through hits `play_index`, which says so
        }
        let prev = {
            let mut q = self.queue.lock().await;
            if q.current != 0 {
                return false;
            }
            match q.prev_context.take() {
                Some(prev) => prev,
                None => return false,
            }
        };
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let (video_id, position) = self.queue.lock().await.restore_context(prev);
        // `start_current` consumes this, and only for this exact track.
        if position > 1.0 {
            *self.pending_seek.lock().unwrap() = Some((video_id, position));
        }
        // Until mpv ticks, `current_position` would still report the track we just left.
        self.latest_position.store(0f64.to_bits(), Ordering::SeqCst);
        if self.start_current(gen).await {
            self.prime_lookahead(gen).await;
        }
        true
    }

    /// Shuffle sticky across queues? Default off: turning shuffle on applies to the queue that's
    /// playing, and opening an album/playlist afterwards plays it in order (issue #117).
    pub(super) fn sticky_shuffle(&self) -> bool {
        self.db.get_setting("sticky_shuffle").as_deref() == Some("true")
    }

    /// Shuffle mixes what was added with "Add to queue" into the playlist, instead of keeping it
    /// behind the playlist in its own order. Default off.
    pub(super) fn shuffle_whole_queue(&self) -> bool {
        self.db.get_setting("shuffle_whole_queue").as_deref() == Some("true")
    }

    /// The shuffle button: off, shuffle, dynamic shuffle, off again. Dynamic is skipped where the
    /// queue has no playlist radio to draw suggestions from ([`QueueState::dynamic_allowed`]).
    /// For another linked device it is on and off only (`SetShuffle`), though its status shows
    /// dynamic. A guest's goes to the host as on or off, like the link's, when the room allows
    /// it, else the host-only hint.
    pub async fn toggle_shuffle(self: &std::sync::Arc<Self>) {
        if self.link_route(|v| {
            Some(RemoteAction::SetShuffle { on: !v.status.as_ref().is_some_and(|s| s.shuffle) })
        }) {
            return;
        }
        self.change_shuffle(|cur, dynamic_allowed| match cur {
            Shuffle::Off => Shuffle::On,
            Shuffle::On if dynamic_allowed => Shuffle::Dynamic,
            Shuffle::On | Shuffle::Dynamic => Shuffle::Off,
        })
        .await;
    }

    /// Set a shuffle mode outright (the page shuffle menu). Dynamic where the queue has nothing to
    /// draw on falls back to plain shuffle. Another linked device gets on or off (`SetShuffle`).
    pub async fn set_shuffle_mode(self: &std::sync::Arc<Self>, mode: Shuffle) {
        if self.link_route(|_| Some(RemoteAction::SetShuffle { on: mode != Shuffle::Off })) {
            return;
        }
        self.change_shuffle(|_, dynamic_allowed| match mode {
            Shuffle::Dynamic if !dynamic_allowed => Shuffle::On,
            mode => mode,
        })
        .await;
    }

    /// Set shuffle to what `next` picks from the current mode, read and written under one queue
    /// lock (a held hotkey fires several of these at once, same as `update_repeat`). Off restores
    /// the snapshot, keeping the playing track, minus anything the shuffle already played (see
    /// [`unshuffled`]).
    /// ponytail: OFF restores from the snapshot: tracks added while shuffled are dropped from the
    /// restored order (still playing/played fine; snapshot semantics).
    pub(super) async fn change_shuffle(
        self: &std::sync::Arc<Self>,
        next: impl FnOnce(Shuffle, bool) -> Shuffle,
    ) {
        if self.lt.is_guest().await {
            // To the host when the room allows it (#603); the button follows its broadcast.
            let shown =
                if self.queue.lock().await.room_shuffle { Shuffle::On } else { Shuffle::Off };
            let on = next(shown, false) != Shuffle::Off;
            if !self.lt.guest_control(RemoteAction::SetShuffle { on }).await {
                self.emit_guest_hint();
            }
            return;
        }
        let whole = self.shuffle_whole_queue();
        let dynamic = {
            let mut q = self.queue.lock().await;
            let from = q.shuffle_mode();
            let to = next(from, q.dynamic_allowed());
            if !q.set_shuffle(to, whole) {
                return;
            }
            // The primed lookahead almost certainly points at the wrong song now: drop it (cheap;
            // re-primed below). Except on to dynamic, which moves nothing: the suggestions go in
            // behind the primed track.
            let moved = !(from == Shuffle::On && to == Shuffle::Dynamic);
            if moved && q.lookahead_loaded.take().is_some() {
                let _ = self.player.clear_playlist();
            }
            q.dynamic
        };
        if dynamic {
            // Off the caller's path: the button answers now and the suggestions land a round
            // trip later.
            let me = self.clone();
            tauri::async_runtime::spawn(async move { me.top_up_suggestions().await });
        }
        self.emit_queue().await;
        self.persist_queue().await;
        let gen = self.generation.load(Ordering::SeqCst);
        self.prime_lookahead(gen).await;
        // Un-shuffling can leave nothing upcoming — a full shuffled pass through an album drops
        // every heard track from the restored order. Autoplay's own triggers only fire on track
        // start / track end, so without this the queue panel shows no continuation (and the gapless
        // lookahead has nothing to prime) until the current song runs out. No-op unless the tail is
        // actually near.
        self.extend_queue_radio(gen).await;
        self.lt_broadcast_queue().await;
    }

    /// Set the repeat mode. Repeat-one is enforced by mpv's `loop-file` (seamless, no end-file
    /// event); all/off live in the queue-advance logic (`next_index`). A guest's goes to the host
    /// when the room allows it, else the host-only hint.
    pub async fn set_repeat(self: &std::sync::Arc<Self>, mode: RepeatMode) {
        if self.link_route(|_| {
            let mode = serde_json::to_value(mode).ok()?.as_str()?.to_string();
            Some(RemoteAction::SetRepeat { mode })
        }) {
            return;
        }
        self.update_repeat(|_| mode).await;
    }

    /// Advance repeat mode Off -> All -> One -> Off (the global hotkey; the UI cycles itself).
    pub async fn cycle_repeat(self: &std::sync::Arc<Self>) {
        self.update_repeat(|mode| match mode {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        })
        .await;
    }

    /// The new mode and mpv's `loop-file` are written under one queue lock: a held hotkey fires
    /// several of these at once, and splitting the read from the write lost presses or left mpv
    /// looping a mode the queue no longer had.
    pub(super) async fn update_repeat(
        self: &std::sync::Arc<Self>,
        next: impl FnOnce(RepeatMode) -> RepeatMode,
    ) {
        if self.lt.is_guest().await {
            // To the host when the room allows it (#603); the button follows its broadcast.
            let mode = next(self.queue.lock().await.repeat);
            let mode = serde_json::to_value(mode).ok().and_then(|v| v.as_str().map(str::to_string));
            let sent = match mode {
                Some(mode) => self.lt.guest_control(RemoteAction::SetRepeat { mode }).await,
                None => false,
            };
            if !sent {
                self.emit_guest_hint();
            }
            return;
        }
        {
            let mut q = self.queue.lock().await;
            q.repeat = next(q.repeat);
            let _ = self.player.set_loop_file(q.repeat == RepeatMode::One);
        }
        self.emit_queue().await; // carries the new repeat state to the UI
        self.persist_queue().await;
        // Repeat-all newly on while playing the last track: the wrap target needs priming.
        self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        if self.lt.is_host().await {
            self.lt_broadcast_queue().await; // carries it to the guests' buttons
        }
    }

    /// "Play next" from a ⋯ menu: the tracks land at the "up next" boundary — right after the
    /// current song, behind any earlier manual adds (FIFO) — never buried at the end. `from` is
    /// the album/playlist they came from, for the queue panel's block heading.
    pub async fn play_next(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        from: Option<String>,
    ) {
        self.enqueue(items, true, from, None).await;
    }

    /// "Add to queue": the tracks go at the tail of the queue, behind the playing album or playlist
    /// and ahead of autoplay (see [`enqueue_at`]). `continuation` is the next-page token: the rest
    /// of a long playlist is walked in the background instead of adding only page one.
    pub async fn add_to_queue(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        from: Option<String>,
        continuation: Option<String>,
    ) {
        self.enqueue(items, false, from, continuation).await;
    }

    /// Shared body of "Play next" / "Add to queue". In a session, guests route through the host
    /// (suggest → auto-approve) and the host tags the add with their own name so the room sees who
    /// added it.
    pub(super) async fn enqueue(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        next: bool,
        from: Option<String>,
        continuation: Option<String>,
    ) {
        if items.is_empty() {
            return;
        }
        if self.link_route(|_| {
            let (tracks, _) = remote_list(&items, None);
            let from = from.clone();
            (!tracks.is_empty()).then(|| {
                if next {
                    RemoteAction::PlayNext { tracks, from }
                } else {
                    RemoteAction::AddToQueue { tracks, from }
                }
            })
        }) {
            return;
        }
        if self.lt.is_guest().await {
            // A guest owns no queue: every track goes to the host as its own suggestion, in order.
            for item in items {
                self.lt.suggest(song_to_track(&item)).await;
            }
            return;
        }
        let items = match self.lt.is_host().await {
            false => items,
            true => {
                let by = self.lt.my_username().await.unwrap_or_else(|| "Host".into());
                items
                    .into_iter()
                    .map(|mut i| {
                        i.queued_by = Some(by.clone());
                        i
                    })
                    .collect()
            }
        };
        self.insert_queued(items, next, from.clone()).await;
        if let Some(token) = continuation {
            // After `insert_queued`: an add to an empty queue starts playback, which bumps the
            // generation the walk primes under.
            let gen = self.generation.load(Ordering::SeqCst);
            let epoch = self.queue.lock().await.epoch;
            let me = self.clone();
            tokio::spawn(
                async move { me.fill_playlist(epoch, gen, token, Fill::Queued(from)).await },
            );
        }
    }

    /// Splice a block of manually-queued tracks into the queue, then emit/persist/re-prime and (as
    /// host) broadcast. Shared by "Play next", "Add to queue" and approved guest suggestions.
    ///
    /// `next` ("Play next") marks them `queued` and puts them right behind the playing track,
    /// behind any earlier Play next ([`guest_insert_index`]). "Add to queue" marks them
    /// `queued_end` and puts them at the tail ([`enqueue_at`]). `from` names the album/playlist
    /// they came from, which keeps a walked playlist's later pages with their block.
    pub(super) async fn insert_queued(
        self: &std::sync::Arc<Self>,
        mut items: Vec<SongItem>,
        next: bool,
        from: Option<String>,
    ) {
        if items.is_empty() {
            return;
        }
        for item in &mut items {
            item.queued = next;
            item.queued_end = !next;
            item.queued_from = from.clone();
            // Queued by hand, so it is the user's: switching Autoplay off leaves it be.
            item.autoplay = false;
        }
        let dedupe = self.db.get_setting("prevent_duplicates").as_deref() == Some("true");
        let was_empty = {
            let mut q = self.queue.lock().await;
            let was_empty = q.items.is_empty();
            let before = q.items.get(q.current + 1).map(|i| i.video_id.clone());
            // "Prevent duplicates" is a *move*, not a reject: every existing copy goes, then the
            // tracks are spliced in at the target. `at` is computed after, so a copy removed from
            // before the playing track doesn't push the insert one slot too far.
            let ids: HashSet<&str> = items.iter().map(|i| i.video_id.as_str()).collect();
            let qm = &mut *q; // the guard hands out one borrow; a struct ref splits per field
            let mut removed = dedupe && drop_duplicates(&mut qm.items, &mut qm.current, &ids);
            // Setting or not: a copy already waiting in the manual block is *moved*, never doubled.
            // "Play next" on a row you can see in the queue means move it up, and a second identical
            // row is no answer to that. Context/playlist rows are left alone — queueing one of those
            // is a deliberate copy.
            let cur = qm.current;
            let n = qm.items.len();
            let mut i = 0;
            qm.items.retain(|it| {
                let keep = i <= cur
                    || !((it.queued || it.queued_end) && ids.contains(it.video_id.as_str()));
                i += 1;
                keep
            });
            removed |= qm.items.len() != n;
            if removed {
                if let Some(orig) = qm.shuffle_orig.as_mut() {
                    // Off the snapshot too, or turning shuffle off rebuilds the queue with them.
                    let kept: HashSet<String> =
                        qm.items.iter().map(|i| i.video_id.clone()).collect();
                    orig.retain(|i| kept.contains(&i.video_id));
                }
            }
            let at = if next { guest_insert_index(&q.items, q.current) } else { enqueue_at(&q) };
            // The snapshot takes the new tracks too, or turning shuffle off would delete them. It
            // takes them in their real order: that's what un-shuffle restores.
            if let Some(orig) = q.shuffle_orig.as_mut() {
                orig.extend(items.iter().cloned());
                // Shuffle is on, so a block added from an album/playlist joins it right away
                // rather than waiting for the next toggle (same rule as `shuffle_upcoming`: the
                // block keeps its place, its own tracks get randomized).
                if from.is_some() {
                    use rand::seq::SliceRandom;
                    items.shuffle(&mut rand::thread_rng());
                }
            }
            if !next && q.shuffle_orig.is_some() && self.shuffle_whole_queue() {
                // Shuffling the whole queue: an add made while shuffled lands somewhere random in
                // the mix, between the Play next tracks and autoplay, like the rest of it.
                use rand::Rng;
                let lo = guest_insert_index(&q.items, q.current);
                for item in items {
                    let hi = enqueue_at(&q).max(lo);
                    let to = rand::thread_rng().gen_range(lo..=hi);
                    q.items.insert(to, item);
                }
            } else {
                q.items.splice(at..at, items);
            }
            // Drop the primed lookahead when what plays next moved (an append past the tail
            // retargets a primed repeat-all wrap from index 0 to the new item) or when a different
            // song now sits in the primed slot — otherwise the gapless advance plays the wrong one.
            let expected = next_index(q.items.len(), q.current, q.repeat);
            let after = q.items.get(q.current + 1).map(|i| i.video_id.clone());
            // `removed`: the removals renumbered the queue, so the recorded index no longer means
            // what it did. Cheaper to drop it and let the re-prime below sort it out.
            if q.lookahead_loaded.is_some()
                && (removed || q.lookahead_loaded != expected || before != after)
            {
                q.lookahead_loaded = None;
                let _ = self.player.clear_playlist();
            }
            was_empty
        };
        // Nothing was playing and nothing was queued: an add is the whole queue, so start it —
        // otherwise the tracks sit there paused and the click looks like it did nothing.
        if was_empty {
            self.play_index(0).await; // emits + persists + primes on its way
            self.lt_broadcast_queue().await;
            return;
        }
        self.emit_queue().await;
        self.persist_queue().await;
        // Re-prime: replaces a dropped stale lookahead, and covers the insert-after-last case
        // (no lookahead existed because nothing was next). No-op when still primed correctly.
        self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        self.lt_broadcast_queue().await;
    }

    /// Remove an upcoming track from the queue (host's ✕ on guest adds; also plain local queue
    /// editing outside a session). The currently playing index can't be removed; a guest's
    /// removal goes to the host when the room lets guests control it, and is dropped otherwise.
    pub async fn remove_from_queue(self: &std::sync::Arc<Self>, index: usize) {
        if self.link_route(|v| {
            remote_row(v, index).map(|(index, id)| RemoteAction::Remove { index, id })
        }) {
            return;
        }
        if let Some((index, id)) = self.lt_wire_row(index).await.filter(|(i, _)| *i > 0) {
            if self.lt.guest_control(RemoteAction::Remove { index, id }).await {
                return;
            }
        }
        self.remove_from_queue_local(index).await;
    }

    /// [`Self::remove_from_queue`] on this desktop's own queue, never sent to a linked device. A
    /// failed lookahead and a blocked artist name a row here; routed, the index would land on
    /// whatever row of the phone's queue has it.
    pub(super) async fn remove_from_queue_local(self: &std::sync::Arc<Self>, index: usize) {
        if self.lt.is_guest().await {
            return;
        }
        let stale_lookahead = {
            let mut q = self.queue.lock().await;
            if index >= q.items.len() || index == q.current {
                return;
            }
            q.remove_row(index);
            if index < q.current {
                q.current -= 1;
            }
            match q.lookahead_loaded {
                // mpv holds the removed song as the gapless next — drop it. (Compared against the
                // recorded index, not `current + 1`, so a primed repeat-all wrap target is caught.)
                Some(i) if i == index => {
                    q.lookahead_loaded = None;
                    let _ = self.player.clear_playlist();
                    true
                }
                // The primed entry is the same song at a shifted index.
                Some(i) if i > index => {
                    q.lookahead_loaded = Some(i - 1);
                    false
                }
                _ => false,
            }
        };
        self.emit_queue().await;
        self.persist_queue().await;
        if stale_lookahead {
            self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        }
        self.lt_broadcast_queue().await;
    }

    /// Drop a freshly blocked artist out of the live queue, and skip off them if they are what is
    /// playing. Only upcoming tracks: history stays, because rewriting what you already heard is a
    /// lie, and `remove_from_queue` refuses `current` anyway.
    ///
    /// ponytail: reuses `remove_from_queue` per index instead of one bulk retain, so it emits and
    /// persists once per removed track. Blocking is a once-in-a-while click on a queue of tens, and
    /// that function is the only place the index rebase (`current`,
    /// `lookahead_loaded`, the mpv gapless entry, the LT broadcast) is written correctly. Write a
    /// bulk version only if a real queue makes this visibly slow.
    pub async fn purge_blocked(self: &std::sync::Arc<Self>, bl: &BlockList) -> usize {
        if bl.is_empty() {
            return 0;
        }
        let (upcoming, playing_blocked) = {
            let q = self.queue.lock().await;
            let upcoming: Vec<usize> = q.items[q.current.min(q.items.len())..]
                .iter()
                .enumerate()
                .filter(|(off, item)| *off > 0 && bl.blocks_song(item))
                .map(|(off, _)| q.current + off)
                .collect();
            (upcoming, q.items.get(q.current).is_some_and(|i| bl.blocks_song(i)))
        };
        // Descending: every removal shifts everything after it.
        for i in upcoming.iter().rev() {
            self.remove_from_queue_local(*i).await;
        }
        // After the purge, so the skip cannot land on another blocked track.
        if playing_blocked && !self.player.is_idle() {
            // A guest's skip would be the whole room's (#603); theirs only stops here.
            if !self.lt.is_guest().await {
                self.next_in_queue_local().await;
            }
            // The purge can empty the tail: with repeat off and autoplay dead there is nothing to
            // advance into, and `next_in_queue` leaves the blocked track playing. Pausing is the
            // honest end of a queue that now holds nobody the user still wants to hear.
            let stuck = {
                let q = self.queue.lock().await;
                q.items.get(q.current).is_some_and(|i| bl.blocks_song(i))
            };
            if stuck {
                let _ = self.player.pause();
            }
        }
        if !upcoming.is_empty() || playing_blocked {
            tracing::info!(
                removed = upcoming.len(),
                skipped = playing_blocked,
                "purged a blocked artist from the queue"
            );
        }
        upcoming.len()
    }

    /// Drag-to-reorder in the queue panel: take the track at `from` and drop it at `to`. Only
    /// upcoming tracks move, and only among themselves — the playing track and the history stay
    /// where they are (both indices are clamped past `current`). A guest's goes to the host when
    /// the room lets guests control it.
    ///
    /// ponytail: the other markers stay. A playlist track dragged in among the manual adds is still
    /// a playlist track, so Clear queue leaves it. Adopt-the-block-you-land-in only if that reads
    /// wrong in practice.
    pub async fn move_in_queue(self: &std::sync::Arc<Self>, from: usize, to: usize) {
        if self.link_route(|v| {
            let offset = v.status.as_ref()?.offset;
            Some(RemoteAction::Move { from: offset + from, to: offset + to })
        }) {
            return;
        }
        if self.lt.is_guest().await {
            let current = self.queue.lock().await.current;
            if let (Some(from), Some(to)) =
                (from.checked_sub(current).filter(|&i| i > 0), to.checked_sub(current))
            {
                self.lt.guest_control(RemoteAction::Move { from, to }).await;
            }
            return;
        }
        let stale_lookahead = {
            let mut q = self.queue.lock().await;
            let first = q.current + 1;
            if from < first || from >= q.items.len() || to < first || to >= q.items.len() {
                return;
            }
            if from == to {
                return;
            }
            let before = q.items.get(first).map(|i| i.video_id.clone());
            let mut item = q.items.remove(from);
            // A track you put somewhere yourself is yours: switching Autoplay off no longer takes
            // it, and the panel stops drawing it under the Autoplay divider.
            item.autoplay = false;
            q.items.insert(to, item);
            // Only what plays *next* can invalidate the primed gapless slot; a move deeper in the
            // queue leaves it alone rather than paying for a re-resolve on every drag.
            let expected = next_index(q.items.len(), q.current, q.repeat);
            let stale = q.lookahead_loaded.is_some()
                && (q.lookahead_loaded != expected
                    || before != q.items.get(first).map(|i| i.video_id.clone()));
            if stale {
                q.lookahead_loaded = None;
                let _ = self.player.clear_playlist();
            }
            stale
        };
        self.emit_queue().await;
        self.persist_queue().await;
        if stale_lookahead {
            self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        }
        self.lt_broadcast_queue().await;
    }

    /// Remove every upcoming track the user queued by hand, both "Play next" and "Add to queue"
    /// (the panel's Clear queue). Played/playing items and the playlist context stay.
    pub async fn clear_queued(self: &std::sync::Arc<Self>) {
        if self.link_route(|_| Some(RemoteAction::ClearQueued)) {
            return;
        }
        self.drop_upcoming(|item| item.queued || item.queued_end).await;
    }

    /// The Autoplay switch flipped. Off: the upcoming tracks autoplay brought in go, so the queue
    /// shows what will actually play. On: a tail that has already run low is topped up now, rather
    /// than when the next track starts and notices.
    pub async fn autoplay_changed(self: &std::sync::Arc<Self>, on: bool) {
        if on {
            let gen = self.generation.load(Ordering::SeqCst);
            self.extend_queue_radio(gen).await;
        } else {
            self.drop_upcoming(|item| item.autoplay).await;
        }
        // The switch's own state, even when no row came or went: the queue panels and a linked
        // phone show it.
        self.emit_queue().await;
    }

    /// Remove every upcoming track `pick` matches. Guests: add-only, no clearing.
    pub(super) async fn drop_upcoming(
        self: &std::sync::Arc<Self>,
        pick: impl Fn(&SongItem) -> bool,
    ) {
        if self.lt.is_guest().await {
            return;
        }
        {
            let mut q = self.queue.lock().await;
            if !retain_upcoming(&mut q, |item| !pick(item)) {
                return; // nothing matched, don't touch the lookahead
            }
            // Indices shifted, so a primed lookahead may point at the wrong slot. Drop it
            // unconditionally (cheap; re-primed below), same as toggle_shuffle.
            if q.lookahead_loaded.take().is_some() {
                let _ = self.player.clear_playlist();
            }
        }
        self.emit_queue().await;
        self.persist_queue().await;
        self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        self.lt_broadcast_queue().await;
    }
}
