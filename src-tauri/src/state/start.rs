//! Starting something to play: a song, a list, a radio, a row of the queue.

use super::*;

impl AppState {
    /// Start a fresh queue from one track (a search-result click), then hydrate the radio via
    /// `next` (skipped when autoplay is off) and prime the gapless lookahead.
    pub async fn play_song(self: &std::sync::Arc<Self>, seed: SongItem) {
        self.play_song_at(seed, None).await;
    }

    /// [`Self::play_song`], opening the track `start` seconds in (a lyric search hit). A linked
    /// device and a Listen Together guest play from the top: their actions carry no position.
    pub async fn play_song_at(self: &std::sync::Arc<Self>, seed: SongItem, start: Option<f64>) {
        if self.link_route(|_| {
            let track = song_to_track(&seed);
            crate::listentogether::shareable(&track).then_some(RemoteAction::PlayTrack { track })
        }) {
            return;
        }
        if self.lt.is_guest().await {
            // Guests follow the host; clicking a song adds it to the shared queue instead
            // (Spotify-Jam-style). The host client auto-approves and stamps who added it.
            self.lt.suggest(song_to_track(&seed)).await;
            return;
        }
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let video_id = seed.video_id.clone();
        let sticky = self.sticky_shuffle();

        // A local file isn't a videoId YouTube has ever heard of: it has no radio, and asking for
        // one offline (where local music earns its keep) is a guaranteed-failing request.
        // Autoplay off means the song plays and the queue ends there (#238): the radio hydrated
        // below is exactly the "recommended tracks" that setting turns off.
        let no_radio = crate::local::is_local_song(&video_id) || !self.autoplay_enabled();
        let position = self.current_position();

        {
            let mut q = self.queue.lock().await;
            // Unplayed manual adds survive a context switch (Spotify semantics): they follow the
            // new track, ahead of its radio (hydration appends behind them).
            let mut carried = upcoming_queued(&q.items, q.current);
            // Both of these read what `keep_context` is about to take, so they go before it.
            let shuffled = q.shuffle_orig.is_some();
            q.keep_context(position);
            // No radio behind it, so don't promise one in the header.
            q.source_name = (!no_radio).then(|| format!("{} Radio", seed.title));
            q.items = vec![seed];
            q.items.append(&mut carried);
            q.epoch += 1;
            q.current = 0;
            q.lookahead_loaded = None;
            q.radio_seed = None; // single-song queue → autoplay re-seeds from the last track
            q.source_id = None;
            q.radio = false;
            // Hold off the autoplay early trigger `start_current` is about to spawn: this queue is
            // one track long, so it would fetch the very radio being hydrated below (#255).
            q.hydrating = (!no_radio).then_some(gen);
            // Shuffle carries into the new queue only when it's sticky (re-snapshotted after
            // radio hydration); otherwise a new context starts unshuffled.
            q.shuffle_orig = (sticky && shuffled).then(|| q.items.clone());
        }

        // Taken by `start_current`, as in `play_index_at`. `latest_position` stays: `keep_context`
        // above reads it for the queue being replaced.
        if let Some(pos) = start.filter(|s| s.is_finite() && *s > 0.0) {
            *self.pending_seek.lock().unwrap() = Some((video_id.clone(), pos));
        }

        if !self.start_current(gen).await {
            self.end_hydration(gen).await;
            return;
        }

        if no_radio {
            self.prime_lookahead(gen).await;
            return;
        }

        // Hydrate up-next radio (context/08) — non-fatal if it fails. Seed the radio playlist
        // directly (`RDAMVM<videoId>`): a bare next(videoId) returns only the seed song + an
        // automixPreviewVideoRenderer, so the queue would never grow past one track.
        let radio_id = format!("RDAMVM{video_id}");
        let hydrated = self
            .it
            .next(
                self.clients.get(innertube::METADATA_CLIENT).unwrap(),
                Some(&video_id),
                Some(&radio_id),
            )
            .await;
        self.end_hydration(gen).await; // autoplay may top this queue up from here on
        match hydrated {
            Ok(mut next) => {
                self.freshen_radio(&mut next.items);
                let mut q = self.queue.lock().await;
                if self.generation.load(Ordering::SeqCst) != gen {
                    return; // superseded
                }
                // Deduped against the queue, not just against the seed: a carried manual add can
                // be in the radio page too, and it should stay where the user put it.
                let mut seen: HashSet<String> =
                    q.items.iter().map(|i| i.video_id.clone()).collect();
                let had_album = q.items.get(q.current).is_some_and(|i| i.album.is_some());
                for item in next.items {
                    if seen.insert(item.video_id.clone()) {
                        q.items.push(item);
                    } else if let Some(have) =
                        q.items.iter_mut().find(|i| i.video_id == item.video_id)
                    {
                        // Search and home cards carry no album name; the radio's own row for the
                        // same track does (#309). Nor its video twin, signed in (#442), nor the
                        // "Save to library" toggle: a search row comes from an anonymous request
                        // and has no account to carry one for (#680).
                        adopt_twin(have, &item);
                        adopt_year(have, &item);
                        have.album = have.album.take().or(item.album);
                        have.library = have.library.take().or(item.library);
                    }
                }
                // The seed is already playing and Last.fm, Discord and the OS media widget were
                // told it has no album. Sent under the queue lock, so it can't overtake the next
                // track's `set_track` / `set_metadata`.
                if let Some(album) = q
                    .items
                    .get(q.current)
                    .filter(|i| !had_album && i.video_id == video_id)
                    .and_then(|i| i.album.as_deref())
                {
                    if let Some(m) = &self.media {
                        m.set_album(album);
                    }
                    if let Some(d) = &self.discord {
                        d.set_album(&video_id, album);
                    }
                    self.lastfm.set_album(&video_id, album);
                }
                // Shuffle on → the radio hydration is part of the queue: snapshot it as the
                // "original" order, then shuffle the upcoming tracks. (Runs before the lookahead
                // is primed, so nothing stale is in mpv.)
                if q.shuffle_orig.is_some() {
                    q.shuffle_orig = Some(q.items.clone());
                    let cur = q.current;
                    shuffle_upcoming(&mut q.items, cur, self.shuffle_whole_queue());
                }
                drop(q);
                self.emit_queue().await;
                // `start_current` already sent the room this track with a queue of one: the radio
                // only exists from here, and guests would see nothing after it until it ends.
                self.lt_broadcast_queue().await;
            }
            Err(e) => tracing::warn!(error = %e, "next() radio hydration failed"),
        }

        self.prime_lookahead(gen).await;
    }

    /// Play a finite list of tracks (a playlist/album). `start` is the clicked track; `None`
    /// means "just play the playlist" (the header Play button) — first track, or any track when
    /// shuffle is on. Unlike `play_song` this seeds NO radio — the given items *are* the queue
    /// (context/08: playlist playback). `source_id` (the page's playlist/album playlist id) makes
    /// autoplay continue with that context's radio when the queue runs out. `source_name` is the
    /// page title for the queue panel's "Next from" header; `shuffle` (the page Shuffle buttons)
    /// turns shuffle ON for this queue — the backend owns the randomization, so un-shuffle can
    /// restore the true order and every re-shuffle is fresh.
    ///
    /// `continuation` is the playlist page's next-page token, if it has one: the queue is seeded
    /// from the tracks the page had loaded and the rest is walked in the background
    /// ([`Self::fill_playlist`]) so a long playlist starts playing now instead of after ~50
    /// chained round trips.
    ///
    /// `dynamic` is an explicit pick from the page shuffle menu, which implies shuffle either way:
    /// `Some(true)` dynamic, `Some(false)` plain. `None` leaves it to sticky shuffle.
    #[allow(clippy::too_many_arguments)]
    pub async fn play_tracks(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        start: Option<usize>,
        source_id: Option<String>,
        source_name: Option<String>,
        shuffle: bool,
        continuation: Option<String>,
        dynamic: Option<bool>,
    ) {
        let shuffle = shuffle || dynamic.is_some();
        if items.is_empty() {
            return;
        }
        if self.link_route(|_| {
            let (tracks, start) = remote_list(&items, start);
            (!tracks.is_empty()).then(|| RemoteAction::PlayTracks {
                tracks,
                start,
                source_id: source_id.clone(),
                source_name: source_name.clone(),
                shuffle,
            })
        }) {
            return;
        }
        if self.lt.is_guest().await {
            self.emit_guest_hint();
            return;
        }
        // A mix has no "rest of the playlist" worth walking (see `is_mix`) — drop the token.
        let continuation = continuation.filter(|_| !is_mix(source_id.as_deref()));
        let sticky = self.sticky_shuffle();
        let position = self.current_position();
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let epoch = {
            let mut q = self.queue.lock().await;
            // Explicitly requested by a page Shuffle button, or already on and set to stick
            // across queues (issue #117: off by default, so an album opened while shuffle is on
            // plays in order).
            let keep_shuffled = shuffle || (sticky && q.shuffle_orig.is_some());
            // Asked for, or sticking under the same rule as shuffle. Checked against the new
            // queue below: it needs a radio to draw on.
            let keep_dynamic = dynamic.unwrap_or(sticky && q.dynamic);
            let start = match start {
                Some(i) => i.min(items.len() - 1),
                None if keep_shuffled => {
                    rand::Rng::gen_range(&mut rand::thread_rng(), 0..items.len())
                }
                None => 0,
            };
            // Unplayed manual adds survive a context switch (Spotify semantics) — spliced back in
            // right after the new current track, ahead of the new context.
            let carried = upcoming_queued(&q.items, q.current);
            // After `keep_shuffled` and `carried`, both of which read what this takes.
            q.keep_context(position);
            q.items = items;
            q.epoch += 1;
            q.current = start;
            q.lookahead_loaded = None;
            q.source_id = source_id.clone();
            q.radio_seed = radio_seed_for(source_id);
            q.source_name = source_name;
            q.radio = false; // a chosen playlist/album; `start_radio` sets it back on for its own
            q.hydrating = None; // a `play_song` radio still in flight is for a queue that's gone
            if keep_shuffled {
                // Snapshot the real playlist order (for un-shuffle), then play the clicked track
                // first with everything else shuffled behind it. Carried adds are spliced in
                // after — un-shuffle drops them, same as adds made while shuffled (snapshot
                // semantics, see toggle_shuffle).
                q.shuffle_orig = Some(q.items.clone());
                let start = q.current;
                q.current = shuffle_new_queue(&mut q.items, start);
            } else {
                q.shuffle_orig = None; // non-sticky shuffle ends with the queue it was turned on for
            }
            // The suggestions themselves come from `start_current`'s top-up below.
            q.dynamic = keep_shuffled && keep_dynamic && q.dynamic_allowed();
            // Carried adds keep their meaning in the new queue: Play next right after the clicked
            // track, Add to queue behind the new playlist (#369).
            let (next, added): (Vec<_>, Vec<_>) = carried.into_iter().partition(|i| i.queued);
            let at = q.current + 1;
            q.items.splice(at..at, next);
            let mix = keep_shuffled && !added.is_empty() && self.shuffle_whole_queue();
            q.items.extend(added);
            if mix {
                let cur = q.current;
                shuffle_upcoming(&mut q.items, cur, true);
            }
            q.epoch
        };
        // start_current emits now-playing + queue + persists; prime the gapless lookahead after.
        if self.start_current(gen).await {
            self.prime_lookahead(gen).await;
        }
        if let Some(token) = continuation {
            let me = self.clone();
            tokio::spawn(async move { me.fill_playlist(epoch, gen, token, Fill::Playing).await });
        }
    }

    /// Start a radio (context/08): an endless YouTube-generated queue seeded on a song, artist,
    /// album or playlist. `kind` is one of `song` / `artist` / `album` / `playlist` and `id` the
    /// matching videoId or browseId; `name` is what the queue header calls it.
    ///
    /// A radio *is* a playlist id — the whole feature is a prefix convention plus one `/next`
    /// call. Songs and playlists build theirs client-side (`RDAMVM…` / `RDAMPL…`); artists can't,
    /// so theirs comes off the artist page (`radio_playlist_id`). Once started it continues
    /// through the same autoplay path as any other queue ([`Self::extend_queue_radio`]), which is
    /// why this only has to install a first page and a seed.
    pub async fn start_radio(
        self: &std::sync::Arc<Self>,
        kind: &str,
        id: &str,
        name: Option<String>,
        start: Option<f64>,
    ) -> Result<(), String> {
        if self.lt.is_guest().await {
            self.emit_guest_hint();
            return Ok(());
        }
        // Guarded here rather than in each menu: everything without a YouTube item behind it
        // (files on disk, the locally-built On Repeat) would otherwise reach `/next` as an id
        // YouTube has never heard of.
        if crate::local::is_local_song(id)
            || id.starts_with(crate::local::ALBUM_PREFIX)
            || id.starts_with(crate::local::ARTIST_PREFIX)
            || id == ON_REPEAT_ID
            || is_local_playlist(id)
        {
            return Err("This has no radio behind it.".into());
        }
        let client = self.clients.get(innertube::METADATA_CLIENT).ok_or("no metadata client")?;
        // Resolve the seed to (videoId?, radio playlist id). Album and artist need a page fetch:
        // an album's radio keys off its audio playlist, not its `MPRE…` browseId, and an artist
        // radio id is server-supplied.
        let (video_id, playlist_id) = match kind {
            "song" => (Some(id.to_owned()), format!("RDAMVM{id}")),
            "playlist" => (None, radio_seed_for(Some(id.to_owned())).unwrap()),
            "album" => {
                let page = self.it.album(client, id).await.map_err(|e| e.to_string())?;
                let pl = page.playlist_id.ok_or("This album has no radio.")?;
                (None, radio_seed_for(Some(pl)).unwrap())
            }
            "artist" => {
                let page = self.it.artist(client, id).await.map_err(|e| e.to_string())?;
                match page.radio_playlist_id {
                    Some(pl) => (None, pl),
                    // No radio button on the header: fall back to a radio on this artist's most
                    // played track, which is roughly what that button seeds anyway.
                    None => {
                        let top = page.top_songs.first().ok_or("This artist has no radio.")?;
                        (Some(top.video_id.clone()), format!("RDAMVM{}", top.video_id))
                    }
                }
            }
            other => return Err(format!("unknown radio kind: {other}")),
        };

        let (mut items, seed) = self.fetch_radio(video_id.as_deref(), &playlist_id).await?;
        // The seed song comes back inside the first page (usually first, but the panel decides):
        // start there so a radio on song X actually opens on X. Only what follows it is reordered,
        // and a radio with no seed song (artist, album, playlist) is reordered whole.
        let seed_at = video_id.as_ref().and_then(|v| items.iter().position(|i| &i.video_id == v));
        self.freshen_radio(&mut items[seed_at.map_or(0, |i| i + 1)..]);
        let title = name.map(|n| format!("{n} Radio"));

        // Radio on the song that's already playing: splice instead of replacing, so the track
        // keeps playing without a re-buffer (Metrolist's `startRadioSeamlessly`).
        let playing_seed = {
            let q = self.queue.lock().await;
            video_id.is_some() && q.items.get(q.current).map(|i| &i.video_id) == video_id.as_ref()
        };
        // A shared link's `t=`: only a song radio has a seed track to start partway into.
        let start = start.filter(|s| kind == "song" && s.is_finite() && *s > 0.0);
        if playing_seed && !self.player.is_idle() {
            self.splice_radio(items, seed, title).await;
            if let Some(pos) = start {
                self.user_seek(pos).await?;
            }
            return Ok(());
        }
        // Handed to `loadfile` as `start=` (see `start_current`); mpv drops a seek sent before the
        // file is loaded. Keyed on the seed's id, so it can't land on a different track.
        // `latest_position` is left alone on purpose: `play_tracks` below reads it as the position
        // the replaced queue is resumed at (`keep_context`), and that is not the link's offset.
        if let (Some(pos), Some(vid), Some(_)) = (start, video_id.as_ref(), seed_at) {
            *self.pending_seek.lock().unwrap() = Some((vid.clone(), pos));
        }
        self.play_tracks(items, Some(seed_at.unwrap_or(0)), Some(seed), title, false, None, None)
            .await;
        self.queue.lock().await.radio = true;
        Ok(())
    }

    /// Fetch a radio's first page, escalating when YouTube hands back a dead one. Returns the
    /// tracks plus the playlist id that actually produced them (autoplay's seed, which is not
    /// necessarily the one asked for).
    ///
    /// A `RDAMVM…` radio for an obscure or region-locked track routinely answers with the seed
    /// song and nothing else, and "start radio" then looks like it did nothing. So: ask the song
    /// what mix it belongs to (`automixPreviewVideoRenderer`) and take that instead.
    ///
    /// ponytail: two rungs, not Metrolist's three — the third scrapes the Related tab, which needs
    /// a whole endpoint + an ATV-only filter to salvage the cases these two already miss. Add it
    /// if songs turn up that reach here and still come back empty.
    pub(super) async fn fetch_radio(
        &self,
        video_id: Option<&str>,
        playlist_id: &str,
    ) -> Result<(Vec<SongItem>, String), String> {
        const NO_RADIO: &str = "YouTube has no radio for this.";
        let client = self.clients.get(innertube::METADATA_CLIENT).ok_or("no metadata client")?;
        let first =
            self.it.next(client, video_id, Some(playlist_id)).await.map_err(|e| e.to_string())?;
        if first.items.len() > 1 {
            return Ok((first.items, playlist_id.to_owned()));
        }
        let Some(video_id) = video_id else { return Err(NO_RADIO.into()) };
        let bare = self.it.next(client, Some(video_id), None).await.map_err(|e| e.to_string())?;
        if let Some(mix) = bare.automix_playlist_id {
            let page = self
                .it
                .next(client, Some(video_id), Some(&mix))
                .await
                .map_err(|e| e.to_string())?;
            if page.items.len() > 1 {
                return Ok((page.items, mix));
            }
        }
        if bare.items.len() > 1 {
            return Ok((bare.items, format!("RDAMVM{video_id}")));
        }
        Err(NO_RADIO.into())
    }

    /// Install a radio behind the track that's already playing: history and the current song stay,
    /// everything after them becomes the radio. Manual "add to queue" items are carried rather
    /// than destroyed (same rule as a context switch in `play_tracks`) — Metrolist silently drops
    /// them, which on a desktop app is just losing the user's work.
    pub(super) async fn splice_radio(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        seed: String,
        title: Option<String>,
    ) {
        {
            let mut q = self.queue.lock().await;
            if !self.sticky_shuffle() {
                q.shuffle_orig = None; // a radio is a new context, so a non-sticky shuffle ends here
            }
            splice_radio_into(&mut q, items, seed, title);
            // Whatever mpv had primed as the gapless next belongs to the old queue.
            if q.lookahead_loaded.take().is_some() {
                let _ = self.player.clear_playlist();
            }
        }
        self.emit_queue().await;
        self.persist_queue().await;
        self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        self.lt_broadcast_queue().await;
    }

    /// Walk the rest of a playlist in the background and append it to the playing queue, page by
    /// page. The alternative (what the UI used to do) is loading every page *before* starting
    /// playback: continuation tokens are chained, so that's ~50 sequential round trips on a
    /// 5000-track playlist, all of them before the first note.
    ///
    /// Shuffle stays a real shuffle. Each arriving page is mixed through the *unplayed* tail
    /// ([`append_page`]), so the only track not drawn from the full playlist is the one already
    /// playing — and the walk is long finished before it ends.
    ///
    /// Guarded by `epoch` ([`QueueState::epoch`]): if the user starts something else mid-walk, the
    /// pages are dropped rather than appended to a queue they don't belong to. Skipping around
    /// inside this queue doesn't stop it. `gen` is the load the walk started under, only for
    /// priming. [`Fill`] says which queue the pages join.
    pub(super) async fn fill_playlist(
        self: &std::sync::Arc<Self>,
        epoch: u64,
        gen: u64,
        mut token: String,
        fill: Fill,
    ) {
        // ponytail: ~5k tracks at 100/page. A bound so a playlist that keeps handing out tokens
        // can't walk forever; raise it if a real playlist ever hits the cap.
        const MAX_PAGES: usize = 50;
        let Some(client) = self.clients.get(innertube::METADATA_CLIENT) else { return };
        let mut pages = 0;
        // The first page goes out at once so the panel visibly starts filling; after that the
        // walk emits at most once a second. Every page is a *full* payload (the rows changed),
        // and a 50-page walk of a 5,000-track playlist sends ~67 MB of JSON through
        // `webview.eval` if each one is announced. The final state is emitted after the loop.
        let mut last_emit: Option<std::time::Instant> = None;
        for _ in 0..MAX_PAGES {
            let page = match self.it.playlist_continuation(client, &token).await {
                Ok(page) => page,
                // A page that fails ends the walk — better a short queue than a stalled one.
                Err(e) => {
                    tracing::warn!(error = %e, "playlist fill stopped early");
                    break;
                }
            };
            if page.items.is_empty() {
                break; // an empty page is the end, token or not
            }
            let mut items = page.items;
            // The rest of an added playlist belongs to the same block: same markers, same heading,
            // and its order left alone (shuffle is about the playlist that's playing).
            if let Fill::Queued(from) = &fill {
                for item in &mut items {
                    item.queued_end = true;
                    item.queued_from = from.clone();
                }
            }
            {
                let mut q = self.queue.lock().await;
                if q.epoch != epoch {
                    return; // another queue owns the state now: don't touch it, don't persist
                }
                let before = q.items.get(q.current + 1).map(|i| i.video_id.clone());
                let whole = self.shuffle_whole_queue();
                append_page(&mut q, items, matches!(fill, Fill::Playing), whole);
                // An append can retarget a primed repeat-all wrap (index 0 → the new tail), and a
                // page landing in front of the tail adds can take the primed slot; drop the
                // lookahead when it stops pointing at what plays next, same check as
                // `insert_queued`. `append_page` leaves a still-valid slot alone, so the common
                // case re-primes to a no-op instead of re-resolving on every page.
                let expected = next_index(q.items.len(), q.current, q.repeat);
                let after = q.items.get(q.current + 1).map(|i| i.video_id.clone());
                if q.lookahead_loaded.is_some()
                    && (q.lookahead_loaded != expected || before != after)
                {
                    q.lookahead_loaded = None;
                    let _ = self.player.clear_playlist();
                }
            }
            pages += 1;
            if last_emit.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1)) {
                last_emit = Some(std::time::Instant::now());
                self.emit_queue().await;
            }
            // Only while nothing has been skipped since the walk began. A skip loads its own track
            // and primes behind it; priming while that load is still resolving hands mpv a next
            // entry for a playlist `loadfile` is about to replace.
            // ponytail: after a skip the walk stops re-priming, so a page that lands behind a
            // current track that was the last one gets no gapless handoff (the track-end fallback
            // loads it instead). Re-prime once the skip's load has settled if that gap matters.
            if self.generation.load(Ordering::SeqCst) == gen {
                self.prime_lookahead(gen).await;
            }
            match page.continuation {
                Some(next) => token = next,
                None => break,
            }
        }
        // Persist/broadcast once at the end, not per page: the queue JSON grows with every page and
        // nothing else reads it mid-walk.
        if pages > 0 {
            tracing::info!(pages, "playlist fill appended pages");
            self.emit_queue().await; // whatever the throttle above held back
            self.persist_queue().await;
            self.lt_broadcast_queue().await;
        }
    }

    /// Play/pause toggle that also starts a *restored* (or exhausted) queue: if mpv has nothing
    /// loaded but the queue is non-empty, load the current track (applying any resume position);
    /// otherwise just toggle mpv. Keeps the UI's single play/pause button working after a restart.
    pub async fn resume_or_toggle(self: &std::sync::Arc<Self>) {
        let mut playing = false;
        if self.link_route(|v| {
            playing = !v.playing;
            Some(if v.playing { RemoteAction::Pause } else { RemoteAction::Play })
        }) {
            // Shown at once; the other device's answer follows within a round trip.
            let _ = self.app.emit("playback-state", if playing { "playing" } else { "paused" });
            return;
        }
        if self.lt.is_guest().await {
            // Guest playback is host-driven: the host's app runs it if the room allows (#603).
            let playing = self.is_playing.load(Ordering::Relaxed);
            let action = if playing { RemoteAction::Pause } else { RemoteAction::Play };
            if self.lt.guest_control(action).await {
                // Shown at once; the host's broadcast moves this player within a round trip. If
                // it never comes (the host dropped off), the real state goes back up.
                let _ = self.app.emit("playback-state", if playing { "paused" } else { "playing" });
                let me = self.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                    let playing = me.is_playing.load(Ordering::Relaxed);
                    me.emit_own("playback-state", if playing { "playing" } else { "paused" });
                });
            }
            return;
        }
        if self.player.is_idle() {
            let (idx, has_items) = {
                let q = self.queue.lock().await;
                (q.current, !q.items.is_empty())
            };
            if has_items {
                self.play_index(idx).await;
                return;
            }
        }
        let _ = self.player.toggle();
    }

    /// Jump to a specific queue index.
    pub async fn play_index(self: &std::sync::Arc<Self>, index: usize) {
        self.play_index_at(index, None).await;
    }

    /// [`Self::play_index`], opening the track `start` seconds in (a comment's timecode). Goes
    /// through `pending_seek` like every other start offset: mpv drops a seek sent before the file
    /// is loaded, so it can't be issued after this returns.
    pub async fn play_index_at(self: &std::sync::Arc<Self>, index: usize, start: Option<f64>) {
        // ponytail: the remote's PlayIndex carries no start, so a timecode on a linked phone plays
        // from the top. Add `start` to the action if that ever matters.
        if self.link_route(|v| {
            remote_row(v, index).map(|(index, id)| RemoteAction::PlayIndex { index, id })
        }) {
            return;
        }
        if self.lt.is_guest().await {
            if let Some((index, id)) = self.lt_wire_row(index).await {
                if self.lt.guest_control(RemoteAction::PlayIndex { index, id }).await {
                    return;
                }
            }
            self.emit_guest_hint(); // guest playback is host-driven
            return;
        }
        let (gen, video_id) = {
            let mut q = self.queue.lock().await;
            if index >= q.items.len() {
                return;
            }
            // Only once there is a row to load: a bump alone would strand a load in flight.
            let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
            q.seek_to(index);
            q.lookahead_loaded = None;
            (gen, q.items[index].video_id.clone())
        };
        if let Some(pos) = start.filter(|s| s.is_finite() && *s > 0.0) {
            *self.pending_seek.lock().unwrap() = Some((video_id.clone(), pos));
        }
        // The next mpv tick is seconds away because the track must be resolved first. Until then
        // `latest_position` is still the value that pause/exit persistence will write, so seed it
        // from `pending_seek` when that saved position belongs to this exact video. A different
        // track must start at zero instead of inheriting the restored track's position.
        let resume = self
            .pending_seek
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(pending_id, _)| pending_id == &video_id)
            .map_or(0.0, |(_, position)| *position);
        self.latest_position.store(resume.to_bits(), Ordering::SeqCst);
        if self.start_current(gen).await {
            self.prime_lookahead(gen).await;
        }
    }

    /// The Song/Video switch (#442): play the current track's other version, from where it is. The
    /// row trades its id for its `counterpart` and keeps the old one there, so the switch goes back
    /// the same way. The reload is the failed-track retry's (`on_track_failed`).
    pub async fn switch_version(self: &std::sync::Arc<Self>) {
        if self.lt.is_guest().await {
            self.emit_guest_hint();
            return;
        }
        {
            let mut q = self.queue.lock().await;
            let cur = q.current;
            let pos = self.current_position();
            // `q.duration` doubles as the proof mpv is on this file, as in `on_track_failed`.
            let resume = q.duration > 0.0 && pos > 1.0 && pos < q.duration;
            let Some(item) = q.items.get_mut(cur) else { return };
            let old = item.video_id.clone();
            let pos = twin_position(pos, &item.counterpart_segments);
            if !swap_version(item) {
                return;
            }
            // A video's cut runs its own length; `backfill_metadata` reads it off `/player`.
            item.duration = None;
            if resume {
                *self.pending_seek.lock().unwrap() = Some((item.video_id.clone(), pos));
            }
            // Un-shuffling rebuilds the queue from this copy, which would bring the old one back.
            if let Some(orig) = q.shuffle_orig.as_mut() {
                if let Some(o) = orig.iter_mut().find(|i| i.video_id == old) {
                    swap_version(o);
                }
            }
            q.lookahead_loaded = None;
        }
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        if self.start_current(gen).await {
            self.prime_lookahead(gen).await;
        }
    }

    /// Whether this id is in the queue as a music video.
    pub async fn is_queued_video(&self, video_id: &str) -> bool {
        self.queue.lock().await.items.iter().any(|i| i.video_id == video_id && i.is_video)
    }

    /// The song a queued music video is the other version of (#767): its id, and the segments that
    /// take a moment of the song to the video (`twin_position`). `None` for anything but a video
    /// YouTube pairs with a song.
    pub async fn video_twin(&self, video_id: &str) -> Option<(String, Vec<innertube::Segment>)> {
        let q = self.queue.lock().await;
        let mut row = q.items.iter().find(|i| i.video_id == video_id && i.is_video)?.clone();
        swap_version(&mut row).then(|| (row.video_id, row.counterpart_segments))
    }

    /// The music video settings changed: move the queue's rows onto the version they now pick, so
    /// the next song follows the switch, not the setting its album was opened under (#464). The
    /// playing row is left alone, it has its own Song/Video switch. Also run when a playlist's
    /// twins arrive (#542). True when a row moved, the queue then emitted and persisted.
    pub async fn apply_version_preference(self: &std::sync::Arc<Self>) -> bool {
        if self.lt.is_guest().await {
            return false;
        }
        let video = wants_video(&self.db);
        let stale_lookahead = {
            let mut q = self.queue.lock().await;
            let q = &mut *q;
            let cur = q.current;
            let primed_id = |q: &QueueState| {
                q.lookahead_loaded.and_then(|i| q.items.get(i)).map(|i| i.video_id.clone())
            };
            let primed = primed_id(q);
            let playing = q.items.get(cur).map(|i| i.video_id.clone());
            let mut changed = false;
            for (i, item) in q.items.iter_mut().enumerate() {
                changed |= i != cur && prefer_version(item, video);
            }
            // Un-shuffling rebuilds the queue from this copy, which would bring the old ones back.
            for item in q.shuffle_orig.iter_mut().flatten() {
                changed |= Some(&item.video_id) != playing.as_ref() && prefer_version(item, video);
            }
            if !changed {
                return false;
            }
            // mpv holds the old version as the gapless next.
            let stale = primed.is_some() && primed != primed_id(q);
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
        true
    }

    /// Starts the restored queue when playback on startup is enabled.
    ///
    /// Called after [`Self::restore_queue`]. Guests in a Listen Together room leave playback to the
    /// host, and an already active player must not be started a second time.
    pub async fn play_on_start(self: &std::sync::Arc<Self>) {
        let enabled = || self.db.get_setting("play_on_start").as_deref() == Some("true");
        if !enabled() {
            return;
        }
        let Some(item) = self.current_item().await else { return };
        crate::UI_MOUNTED.notified().await;
        // Login launches can run before Wi-Fi or DNS is ready (#483); a local file needs no
        // network. The other checks come after the wait: in that minute the user can start
        // something, join a room as a guest or turn this off.
        if !crate::local::is_local_song(&item.video_id) && !crate::http::wait_for_network().await {
            return;
        }
        // A linked phone already playing keeps the music; routed, this index would land on its queue.
        if !enabled() || !self.player.is_idle() || self.showing_remote() || self.lt.is_guest().await
        {
            return;
        }
        let current = self.queue.lock().await.current;
        self.play_index(current).await;
    }
}

/// Inside a run of manual adds: a whole album/playlist added is a set of tracks like any other, so
/// shuffle each such run in place (un-shuffle restores the real order from the snapshot). Songs
/// queued one at a time carry no `queued_from` and keep their FIFO order: "play this next, then
/// that" is an order the user stated, not one to randomize.
pub(super) fn shuffle_added_runs(items: &mut [SongItem]) {
    use rand::seq::SliceRandom;
    let mut i = 0;
    while i < items.len() {
        let Some(from) = items[i].queued_from.clone() else {
            i += 1;
            continue;
        };
        let mut end = i + 1;
        while end < items.len() && items[end].queued_from.as_deref() == Some(from.as_str()) {
            end += 1;
        }
        items[i..end].shuffle(&mut rand::thread_rng());
        i = end;
    }
}

/// Append a background-walked playlist page ([`AppState::fill_playlist`]) to a queue that's
/// already playing. The page goes onto `shuffle_orig` in its true order too, so un-shuffle still
/// restores the *whole* playlist and not just the part that had loaded when playback started.
///
/// With shuffle on and `playing`, the unplayed tail is re-shuffled so the new page is mixed through
/// it instead of sitting at the end. The pivot is the primed gapless slot when there is one: that
/// track is already loaded into mpv, so moving it would desync what mpv plays next from what the
/// queue says is next. It was drawn from the same random tail anyway.
///
/// The playing playlist's pages go in front of what the user added at the tail ([`context_end`]),
/// which plays when the playlist is done. A page walked in for "Add to queue" passes
/// `playing: false` and goes right behind its own block, so a second add made while the first is
/// still loading stays behind all of it.
pub(super) fn append_page(q: &mut QueueState, page: Vec<SongItem>, playing: bool, whole: bool) {
    if let Some(orig) = q.shuffle_orig.as_mut() {
        orig.extend(page.iter().cloned());
    }
    if playing {
        let pivot = q.lookahead_loaded.filter(|&i| i > q.current).unwrap_or(q.current);
        // Dynamic shuffle can suggest a song from a page the walk hadn't reached yet. Now it's a
        // playlist track, so the suggestion goes, unless it's playing or primed: mpv holds those.
        let mut page = page;
        {
            let ids: HashSet<&str> = page.iter().map(|i| i.video_id.as_str()).collect();
            let mut i = 0;
            q.items.retain(|item| {
                let keep = i <= pivot || !item.suggested || !ids.contains(item.video_id.as_str());
                i += 1;
                keep
            });
        }
        // One that stays (heard, playing or primed) becomes the playlist's row in place, and the
        // page's copy (one: a playlist can hold a song twice) doesn't go in again. In place, not
        // dropped: left marked as a suggestion, plain shuffle would take a primed one back out and
        // the playlist would lose the song. Same video id, so whatever mpv holds is still right.
        let end = pivot.min(q.items.len().saturating_sub(1));
        for i in 0..q.items.len().min(end + 1) {
            if !q.items[i].suggested {
                continue;
            }
            if let Some(at) = page.iter().position(|p| p.video_id == q.items[i].video_id) {
                q.items[i] = page.remove(at);
            }
        }
        let at = context_end(q);
        q.items.splice(at..at, page);
        if q.shuffle_orig.is_some() {
            shuffle_upcoming(&mut q.items, pivot, whole);
        }
    } else {
        let from = page.first().and_then(|i| i.queued_from.clone());
        let cur = q.current;
        let at = q
            .items
            .iter()
            .rposition(|i| i.queued_end && i.queued_from == from)
            .filter(|&p| p > cur)
            .map_or_else(|| enqueue_at(q), |p| p + 1);
        q.items.splice(at..at, page);
    }
}

/// A mix (`RD…`, reached as the `VLRD…` browseId) is a generated, effectively endless feed rather
/// than a playlist with an end, and `extend_queue_radio` already tops the queue up from its tail.
/// Walking its continuations would fetch page after page for no gain.
pub(super) fn is_mix(source_id: Option<&str>) -> bool {
    source_id.is_some_and(|id| id.strip_prefix("VL").unwrap_or(id).starts_with("RD"))
}

/// The YouTube playlist a queue's `source_id` names, to ask `/next` about (#542). Not a playlist
/// on this machine, nor a mix (YouTube generated its rows), nor an album, whose page already
/// pairs its rows (`InnerTube::album`).
pub(super) fn playlist_context(source_id: Option<&str>) -> Option<String> {
    let id = source_id.filter(|id| !is_local_playlist(id))?;
    let id = id.strip_prefix("VL").unwrap_or(id);
    (!id.starts_with("RD") && !id.starts_with("OLAK5uy_")).then(|| id.to_owned())
}

/// Shuffle a *fresh* queue around the clicked track (shuffle was already on when it started,
/// Spotify semantics): the clicked track plays first, everything else follows in random order.
/// Returns the new current index (always 0). The swap is fine — everything past 0 is shuffled.
pub(super) fn shuffle_new_queue(items: &mut Vec<SongItem>, start: usize) -> usize {
    if !items.is_empty() {
        let last = items.len() - 1;
        items.swap(0, start.min(last));
        shuffle_upcoming(items, 0, false); // a fresh queue holds no adds yet
    }
    0
}

/// How much life a cached stream URL needs left before replaying it is worth it: the whole track,
/// plus a minute for the load. Sizing this off the load alone is what broke seeking in hour-long
/// videos (see the call site, issue #188). `duration_secs` is 0 when the queue row has no length,
/// which degrades to the old behavior rather than refusing every cache hit.
pub(super) fn cache_horizon(now: i64, duration_secs: i64) -> i64 {
    now + 60 + duration_secs.max(0)
}

/// Parse a `"m:ss"` / `"h:mm:ss"` duration string to ms (0 if absent/unparseable).
pub(crate) fn parse_duration_ms(s: Option<&str>) -> i64 {
    let Some(s) = s else { return 0 };
    let parts: Vec<i64> = s.split(':').filter_map(|p| p.trim().parse().ok()).collect();
    let secs = match parts.as_slice() {
        [s] => *s,
        [m, s] => m * 60 + s,
        [h, m, s] => h * 3600 + m * 60 + s,
        _ => 0,
    };
    secs * 1000
}

/// A queue row's own length in seconds (0 when it states none).
pub(super) fn row_secs(item: &SongItem) -> f64 {
    parse_duration_ms(item.duration.as_deref()) as f64 / 1000.0
}

pub(super) fn format_duration(ms: i64) -> String {
    let total = ms / 1000;
    match total / 3600 {
        0 => format!("{}:{:02}", total / 60, total % 60),
        h => format!("{}:{:02}:{:02}", h, (total % 3600) / 60, total % 60),
    }
}

/// Trade a row's id for its `counterpart` (#442), keeping the old one as the way back. False when
/// there is none.
pub(crate) fn swap_version(item: &mut SongItem) -> bool {
    let Some(other) = item.counterpart.take() else { return false };
    item.counterpart = Some(std::mem::replace(&mut item.video_id, other));
    item.is_video = !item.is_video;
    // Only a pair trades: an album row has art of its own but none for the video it swapped out.
    if let (Some(a), Some(b)) = (item.thumbnail.as_mut(), item.counterpart_thumbnail.as_mut()) {
        std::mem::swap(a, b);
    }
    for seg in &mut item.counterpart_segments {
        std::mem::swap(&mut seg.start_ms, &mut seg.twin_start_ms);
    }
    // `twin_position` walks them in this version's order.
    item.counterpart_segments.sort_by_key(|s| s.start_ms);
    true
}

/// Give each row the twin a playlist's own `/next` pairs it with (#542), over the one it had. A
/// row matches either side of a pair: a playlist entry reaches the queue as the video it holds or
/// as the song YouTube serves it as. True when anything changed.
pub(super) fn adopt_playlist_twins<'a>(
    rows: impl Iterator<Item = &'a mut SongItem>,
    pairs: &[SongItem],
) -> bool {
    let mut twins = std::collections::HashMap::new();
    for pair in pairs {
        let Some(other) = &pair.counterpart else { continue };
        let mut flipped = pair.clone();
        swap_version(&mut flipped);
        twins.insert(other.as_str(), flipped);
        twins.insert(pair.video_id.as_str(), pair.clone());
    }
    let mut changed = false;
    for row in rows {
        let Some(twin) = twins.get(row.video_id.as_str()) else { continue };
        if row.counterpart != twin.counterpart {
            row.counterpart = None; // the playlist's twin replaces it, art and segments too
        }
        changed |= adopt_twin(row, twin);
    }
    changed
}

/// Take `from`'s release year when `into` has none: search, Home and playlist rows carry no year,
/// a `/next` row for the same track does (#664). True when it changed.
pub(super) fn adopt_year(into: &mut SongItem, from: &SongItem) -> bool {
    if into.year.is_some() || from.year.is_none() {
        return false;
    }
    into.year = from.year.clone();
    true
}

/// Take `from`'s twin, with its art and segments, when `into` has none, or fill in what `into`
/// lacks for the same twin. True when anything changed.
pub(super) fn adopt_twin(into: &mut SongItem, from: &SongItem) -> bool {
    let Some(twin) = &from.counterpart else { return false };
    match &into.counterpart {
        None => {
            into.counterpart = Some(twin.clone());
            into.counterpart_thumbnail = from.counterpart_thumbnail.clone();
            into.counterpart_segments = from.counterpart_segments.clone();
            true
        }
        // An album page names the video but carries neither its art nor the segments (#535).
        Some(have) if have == twin => {
            let mut learned = false;
            if into.counterpart_thumbnail.is_none() && from.counterpart_thumbnail.is_some() {
                into.counterpart_thumbnail = from.counterpart_thumbnail.clone();
                learned = true;
            }
            if into.counterpart_segments.is_empty() && !from.counterpart_segments.is_empty() {
                into.counterpart_segments = from.counterpart_segments.clone();
                learned = true;
            }
            learned
        }
        Some(_) => false,
    }
}

/// Where `pos` (seconds into this version) falls in its counterpart, through the segment playing
/// (#520, #535). An intro or a break in the video has no moment in the song, so it lands where the
/// song picks up again; past the last segment, at its end. No segments: the same timestamp.
pub(crate) fn twin_position(pos: f64, segments: &[innertube::Segment]) -> f64 {
    let ms = (pos * 1000.0).round() as i64;
    let twin_ms = match segments.iter().find(|s| ms < s.start_ms + s.duration_ms) {
        Some(s) => s.twin_start_ms + (ms - s.start_ms).max(0),
        None => match segments.last() {
            Some(s) => s.twin_start_ms + s.duration_ms,
            None => return pos,
        },
    };
    twin_ms as f64 / 1000.0
}

/// The lock `video_id`'s resolves take turns on. Entries nobody holds any more are dropped here,
/// so the map only ever holds the ids being resolved right now.
pub(super) fn resolve_turn(
    busy: &std::sync::Mutex<std::collections::HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    video_id: &str,
) -> Arc<tokio::sync::Mutex<()>> {
    let mut busy = busy.lock().unwrap();
    busy.retain(|_, turn| Arc::strong_count(turn) > 1);
    busy.entry(video_id.to_owned()).or_default().clone()
}
