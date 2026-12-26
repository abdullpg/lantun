//! The running import: matching every row and the review list.

use super::*;

impl Job {
    pub(super) fn new(gen: u64, lists: Vec<SourceList>) -> Job {
        let mut rows: Vec<Row> = Vec::new();
        let mut index = HashMap::new();
        let lists = lists
            .into_iter()
            .map(|l| {
                let mut keys = Vec::new();
                let mut seen = HashSet::new();
                for track in l.tracks {
                    let k = key(&track);
                    // Twice in one playlist goes in once: YouTube refuses the second copy anyway.
                    if !seen.insert(k.clone()) {
                        continue;
                    }
                    index.entry(k.clone()).or_insert_with(|| {
                        rows.push(Row {
                            key: k.clone(),
                            track,
                            tier: Tier::Pending,
                            pick: None,
                            candidates: Vec::new(),
                        });
                        rows.len() - 1
                    });
                    keys.push(k);
                }
                Picked { kind: l.kind, name: l.name, cover: l.cover, url: l.url, keys }
            })
            .collect();
        Job {
            gen,
            phase: Phase::Matching,
            lists,
            picked: Vec::new(),
            made: Vec::new(),
            read: 0,
            rows,
            index,
            update_of: None,
            auto: false,
            step: (0, 0),
            waiting_until: None,
            message: None,
            results: Vec::new(),
            recent: VecDeque::new(),
            last_emit: None,
        }
    }

    pub(super) fn resolve(&mut self, i: usize, (tier, pick, candidates): Answer) {
        let row = &mut self.rows[i];
        self.recent.push_front(Recent {
            title: row.track.title.clone(),
            artists: row.track.artists.join(", "),
            tier,
            thumbnail: pick.as_ref().and_then(|p| p.thumbnail.clone()),
        });
        self.recent.truncate(5);
        row.tier = tier;
        row.pick = pick;
        row.candidates = candidates;
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        let count = |t: Tier| self.rows.iter().filter(|r| r.tier == t).count();
        let pending = count(Tier::Pending);
        Snapshot {
            gen: self.gen,
            phase: self.phase,
            total: self.rows.len(),
            done: self.rows.len() - pending,
            matched: count(Tier::Matched),
            check: count(Tier::Check),
            missing: count(Tier::Missing),
            lists: self
                .lists
                .iter()
                .map(|l| ListBrief {
                    kind: l.kind,
                    name: l.name.clone(),
                    count: l.keys.len(),
                    cover: l.cover.clone(),
                    linked: l.url.is_some(),
                })
                .collect(),
            recent: self.recent.iter().cloned().collect(),
            step: [self.step.0, self.step.1],
            waiting_until: self.waiting_until,
            message: self.message.clone(),
            results: self.results.clone(),
            update: self.update_of.clone(),
            auto: self.auto,
        }
    }

    pub(super) fn running(&self) -> bool {
        matches!(self.phase, Phase::Matching | Phase::Creating)
    }
}

/// Run `f` on the job if it is still generation `gen` and still running (not cancelled, not
/// replaced by a newer import).
pub(super) fn with_job<R>(gen: u64, f: impl FnOnce(&mut Job) -> R) -> Option<R> {
    let mut g = IMPORT.lock().unwrap();
    g.job.as_mut().filter(|j| j.gen == gen && j.running()).map(f)
}

pub(super) fn alive(gen: u64) -> bool {
    with_job(gen, |_| ()).is_some()
}

pub(super) fn emit(state: &AppState, gen: u64, force: bool) {
    let snapshot = {
        let mut g = IMPORT.lock().unwrap();
        let Some(j) = g.job.as_mut().filter(|j| j.gen == gen) else {
            return;
        };
        if !force && j.last_emit.is_some_and(|t| t.elapsed() < Duration::from_millis(250)) {
            return;
        }
        j.last_emit = Some(Instant::now());
        j.snapshot()
    };
    let _ = state.app.emit("import-progress", snapshot);
}

pub(super) fn set_waiting(state: &AppState, gen: u64, until: Option<i64>) {
    if with_job(gen, |j| std::mem::replace(&mut j.waiting_until, until) != until) == Some(true) {
        emit(state, gen, true);
    }
}

pub(super) fn finish(state: &AppState, gen: u64, phase: Phase, message: Option<String>) {
    if with_job(gen, |j| {
        j.phase = phase;
        j.waiting_until = None;
        j.message = message;
    })
    .is_some()
    {
        emit(state, gen, true);
    }
}

/// End the job for a [`Halt`]. A cancelled one already says so.
pub(super) fn halt(state: &AppState, gen: u64, h: Halt) {
    if !matches!(h, Halt::Cancelled) {
        finish(state, gen, Phase::Failed, Some(h.code()));
    }
}

// --- reading -------------------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListPreview {
    kind: ListKind,
    name: String,
    owner: Option<String>,
    cover: Option<String>,
    count: usize,
    skipped: usize,
    truncated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    lists: Vec<ListPreview>,
}

pub(super) fn keep(lib: spotify::Library) -> Preview {
    let preview = Preview {
        lists: lib
            .lists
            .iter()
            .map(|l| ListPreview {
                kind: l.kind,
                name: l.name.clone(),
                owner: l.owner.clone(),
                cover: l.cover.clone(),
                count: l.tracks.len(),
                skipped: l.skipped,
                truncated: l.truncated,
            })
            .collect(),
    };
    let mut g = IMPORT.lock().unwrap();
    g.pending = Some(lib);
    g.read += 1;
    preview
}

pub async fn read_link(link: &str) -> Result<Preview, String> {
    let (kind, id) = spotify::parse_link(link).ok_or("not_spotify")?;
    let list = spotify::read_link(kind, &id).await?;
    Ok(keep(spotify::Library { lists: vec![list] }))
}

pub fn read_file(bytes: &[u8], name: &str) -> Result<Preview, String> {
    Ok(keep(spotify::read_file(bytes, name)?))
}

// --- matching phase ------------------------------------------------------------------------------

/// Start matching the picked lists (indices into the last [`Preview`]). Refused while a cooldown
/// runs: the import would only wait on it.
pub fn start(state: &Arc<AppState>, picked: Vec<usize>) -> Result<Snapshot, String> {
    if let Some(until) = cooldown(state) {
        return Err(Halt::Cooldown(until).code());
    }
    let mut g = IMPORT.lock().unwrap();
    if g.job.as_ref().is_some_and(Job::running) {
        return Err("busy".into());
    }
    let lib = g.pending.as_ref().ok_or("nothing_read")?;
    // Try again after a failed create: the lists it finished are left out, so they aren't made
    // twice. Carried on, since the UI asks for the same lists every time.
    let made: Vec<usize> = g
        .job
        .as_ref()
        .filter(|j| j.phase == Phase::Failed && j.read == g.read)
        .map(|j| j.made.clone())
        .unwrap_or_default();
    let picked: Vec<usize> =
        picked.into_iter().filter(|i| *i < lib.lists.len() && !made.contains(i)).collect();
    let lists: Vec<SourceList> = picked.iter().map(|&i| lib.lists[i].clone()).collect();
    let mut job = Job::new(g.gen + 1, lists);
    job.picked = picked;
    job.made = made;
    job.read = g.read;
    g.gen += 1;
    let gen = g.gen;
    let snapshot = job.snapshot();
    g.job = Some(job);
    drop(g);
    tauri::async_runtime::spawn(run_matching(Arc::clone(state), gen));
    Ok(snapshot)
}

pub(super) async fn run_matching(state: Arc<AppState>, gen: u64) {
    let todo: Vec<(usize, String, SourceTrack)> = with_job(gen, |j| {
        j.rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.tier == Tier::Pending)
            .map(|(i, r)| (i, r.key.clone(), r.track.clone()))
            .collect()
    })
    .unwrap_or_default();

    // Everything already known first, so a re-import fills in at once.
    let mut network = Vec::new();
    for (i, key, track) in todo {
        match cached(&state, &key) {
            Some(answer) => {
                with_job(gen, |j| j.resolve(i, answer));
            }
            None => network.push((i, key, track)),
        }
    }
    emit(&state, gen, true);

    let mut failures = 0;
    for (i, key, track) in network {
        match search(&state, Some(gen), &track).await {
            Ok(ranked) => {
                failures = 0;
                let answer = classify(ranked);
                remember(&state, &key, &answer, false);
                with_job(gen, |j| j.resolve(i, answer));
            }
            Err(Halt::Failed(e)) => {
                tracing::warn!(error = %e, "import: search failed");
                failures += 1;
                // An update stops at the first: it would save the Spotify list as applied, and
                // this track would never come over.
                if failures >= 3 || with_job(gen, |j| j.update_of.is_some()).unwrap_or(true) {
                    return finish(&state, gen, Phase::Failed, Some(e));
                }
                // Not remembered: a failed search is not an answer.
                with_job(gen, |j| j.resolve(i, (Tier::Missing, None, Vec::new())));
            }
            Err(h) => return halt(&state, gen, h),
        }
        emit(&state, gen, false);
    }

    let update = with_job(gen, |j| j.update_of.clone()).flatten();
    match update {
        Some(playlist_id) => {
            with_job(gen, |j| j.phase = Phase::Creating);
            emit(&state, gen, true);
            run_update(state, gen, playlist_id).await;
        }
        None => {
            if with_job(gen, |j| j.phase = Phase::Review).is_some() {
                emit(&state, gen, true);
            }
        }
    }
}

// --- review --------------------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRow {
    key: String,
    title: String,
    artists: String,
    album: Option<String>,
    duration_ms: Option<u64>,
    tier: Tier,
    pick: Option<SongItem>,
    /// Left empty for matched rows: there can be thousands, and they rarely need a second look.
    candidates: Vec<SongItem>,
}

pub fn rows(tier: Tier) -> Vec<ReviewRow> {
    let g = IMPORT.lock().unwrap();
    let Some(j) = g.job.as_ref() else {
        return Vec::new();
    };
    j.rows
        .iter()
        .filter(|r| r.tier == tier)
        .map(|r| ReviewRow {
            key: r.key.clone(),
            title: r.track.title.clone(),
            artists: r.track.artists.join(", "),
            album: r.track.album.clone(),
            duration_ms: r.track.duration_ms,
            tier: r.tier,
            pick: r.pick.clone(),
            candidates: if tier == Tier::Matched { Vec::new() } else { r.candidates.clone() },
        })
        .collect()
}

/// The user's call on one row: a song (theirs from now on, in every later import too) or `None`
/// to leave the track out.
pub fn pick(state: &AppState, key: &str, song: Option<SongItem>) -> Result<Snapshot, String> {
    let mut g = IMPORT.lock().unwrap();
    let j = g.job.as_mut().filter(|j| j.phase == Phase::Review).ok_or("gone")?;
    let i = *j.index.get(key).ok_or("gone")?;
    let row = &mut j.rows[i];
    row.tier = if song.is_some() { Tier::Matched } else { Tier::Missing };
    row.pick = song;
    if row.pick.is_some() {
        let answer = (row.tier, row.pick.clone(), row.candidates.clone());
        remember(state, key, &answer, true);
    }
    Ok(j.snapshot())
}

pub fn status() -> Option<Snapshot> {
    IMPORT.lock().unwrap().job.as_ref().map(Job::snapshot)
}

/// Stop a running import (what was written stays written), or put away a finished one.
pub fn cancel(state: &AppState) {
    let mut g = IMPORT.lock().unwrap();
    let gen = match g.job.as_mut() {
        // A background update has no Stop button, and the UI putting the previous update away
        // must not stop the next one.
        Some(j) if j.running() && j.auto => return,
        Some(j) if j.running() => {
            j.phase = Phase::Cancelled;
            j.waiting_until = None;
            j.gen
        }
        _ => {
            g.job = None;
            return;
        }
    };
    drop(g);
    emit(state, gen, true);
}
