//! Staying under YouTube's tolerance: delays, budget and cooldown.

use super::*;

pub(super) fn metadata_client(state: &AppState) -> Result<&innertube::YouTubeClient, String> {
    state.clients.get(innertube::METADATA_CLIENT).ok_or_else(|| "metadata client missing".into())
}

// --- staying welcome on YouTube ------------------------------------------------------------------
//
// Every request an import sends leaves from the user's own IP and, for the writes, from their own
// Google account. YouTube flags both for volume, and a flagged IP is "Sign in to confirm you're
// not a bot" on every song the app plays afterwards, not only on the import. Nobody controls when
// that lifts. So an import goes slower than it could, on purpose, and stops at the first sign that
// YouTube minds:
//
// - one request at a time: a search every 1.2 to 2 s, a write every 3 to 5 s, never in lockstep;
// - a 15 to 25 s break after every 40 requests;
// - at most 600 searches in any hour, counted across restarts; past that the import waits and
//   says until when;
// - a 429 or 403 from YouTube, or a bot check anywhere in the app (`note_playability`), stops the
//   import and keeps every import off YouTube for an hour, also across restarts;
// - no bulk likes, follows or album saves. Mass engagement from one account is what YouTube's spam
//   filters look for, and the playlists are the migration. Liked Songs comes over as a playlist.
//
// ponytail: fixed numbers, chosen conservative with no published limit to aim at. If users report
// pushback below them, lower them here; there is no setting on purpose.

pub(super) const SEARCH_GAP_MS: (u64, u64) = (1_200, 2_000);
pub(super) const WRITE_GAP_MS: (u64, u64) = (3_000, 5_000);
pub(super) const BREAK_EVERY: u32 = 40;
pub(super) const BREAK_MS: (u64, u64) = (15_000, 25_000);
pub(super) const SEARCHES_PER_HOUR: i64 = 600;
pub(super) const HOUR: i64 = 3_600;
pub(super) const COOLDOWN_SECS: i64 = HOUR;
/// `settings` rows: "<window start> <searches in it>", and the unix second the cooldown ends.
pub(super) const BUDGET_KEY: &str = "import_search_budget";
pub(super) const COOLDOWN_KEY: &str = "import_cooldown_until";

pub(super) fn between((lo, hi): (u64, u64)) -> Duration {
    Duration::from_millis(lo + rand::random::<u64>() % (hi - lo))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ask {
    Search,
    Write,
}

pub(super) struct Pacer {
    pub(super) last: Option<Instant>,
    pub(super) since_break: u32,
}

pub(super) static PACER: Mutex<Pacer> = Mutex::new(Pacer { last: None, since_break: 0 });

/// Take the next request slot: `gap` after the last one, or `now` if that has passed. Taken under
/// the lock, so two callers at once (an import and a pasted link) queue one behind the other
/// instead of firing together; time already spent since the last request counts toward the gap.
pub(super) fn reserve(p: &mut Pacer, now: Instant, gap: Duration) -> Instant {
    let at = p.last.map_or(now, |t| (t + gap).max(now));
    p.last = Some(at);
    at
}

/// Unix second of the last bot check the player saw, 0 for none.
pub(super) static BOT_CHECK_AT: AtomicI64 = AtomicI64::new(0);

/// The orchestrator's hook: every playback YouTube refused passes its reason through here. A bot
/// check means the IP is already on thin ice, whatever the import is doing.
///
/// Matched on words because the status is a plain `LOGIN_REQUIRED`, which a region lock answers
/// too. The reason comes in the app's language; these words cover English, German, Spanish,
/// Italian, Dutch, French, Portuguese and Russian. The import's own 429/403 check is the guard
/// that doesn't depend on wording.
pub fn note_playability(reason: Option<&str>) {
    if reason.is_some_and(is_bot_check) {
        BOT_CHECK_AT.store(now_secs(), Ordering::Relaxed);
    }
}

pub(super) fn is_bot_check(reason: &str) -> bool {
    reason
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| matches!(w, "bot" | "bots" | "robot" | "robô" | "робот"))
}

/// Why a step stopped short.
pub(super) enum Halt {
    /// Stopped by the user, or replaced by a newer import: nothing to say.
    Cancelled,
    /// YouTube pushed back, now or within the cooldown. The unix second it ends.
    Cooldown(i64),
    Failed(String),
}

impl Halt {
    /// What the UI is told: a code it words (`cooldown:<until>`), or the message as it is.
    pub(super) fn code(self) -> String {
        match self {
            Halt::Cancelled => "gone".into(),
            Halt::Cooldown(until) => format!("cooldown:{until}"),
            Halt::Failed(m) => m,
        }
    }
}

/// YouTube telling us to slow down: a 429, or the 403 it answers an anonymous search with.
pub(super) fn pushed_back(e: &innertube::Error) -> bool {
    matches!(e, innertube::Error::Http(h) if matches!(h.status().map(|s| s.as_u16()), Some(429 | 403)))
}

/// What an error from YouTube means for the import. Pushback starts the cooldown.
pub(super) fn halt_for(state: &AppState, e: innertube::Error) -> Halt {
    if pushed_back(&e) {
        tracing::warn!(error = %e, "import: YouTube pushed back, cooling down");
        Halt::Cooldown(start_cooldown(state, now_secs()))
    } else {
        Halt::Failed(e.to_string())
    }
}

pub(super) fn cooldown_setting(state: &AppState) -> i64 {
    state.db.get_setting(COOLDOWN_KEY).and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Start the cooldown, or stretch one already running, from `from`. Answers when it ends.
pub(super) fn start_cooldown(state: &AppState, from: i64) -> i64 {
    let until = from + COOLDOWN_SECS;
    let current = cooldown_setting(state);
    if until > current {
        state.db.set_setting(COOLDOWN_KEY, &until.to_string());
    }
    until.max(current)
}

/// When the cooldown ends, if one is running.
pub(super) fn cooldown(state: &AppState) -> Option<i64> {
    let seen = BOT_CHECK_AT.load(Ordering::Relaxed);
    let until = if seen > 0 { start_cooldown(state, seen) } else { cooldown_setting(state) };
    (until > now_secs()).then_some(until)
}

/// When the hourly search budget frees up again, if it is spent. `(window start, searches)`.
pub(super) fn over_budget((start, count): (i64, i64), now: i64) -> Option<i64> {
    (now - start < HOUR && count >= SEARCHES_PER_HOUR).then_some(start + HOUR)
}

/// The budget after one more search.
pub(super) fn spend((start, count): (i64, i64), now: i64) -> (i64, i64) {
    if now - start >= HOUR {
        (now, 1)
    } else {
        (start, count + 1)
    }
}

pub(super) fn budget(state: &AppState) -> (i64, i64) {
    state
        .db
        .get_setting(BUDGET_KEY)
        .and_then(|v| {
            let (a, b) = v.split_once(' ')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((0, 0))
}

/// Wait until the next request to YouTube is welcome, or say why there won't be one. Every
/// import request goes through here: the matching searches, the playlist writes, an update, a
/// pasted Spotify link. `gen` ties the wait to a job, so a stopped import stops waiting.
pub(super) async fn before_youtube(
    state: &AppState,
    gen: Option<u64>,
    ask: Ask,
) -> Result<(), Halt> {
    let check = || -> Result<(), Halt> {
        if let Some(until) = cooldown(state) {
            return Err(Halt::Cooldown(until));
        }
        if gen.is_some_and(|g| !alive(g)) {
            return Err(Halt::Cancelled);
        }
        Ok(())
    };
    check()?;
    if ask == Ask::Search {
        while let Some(at) = over_budget(budget(state), now_secs()) {
            if let Some(g) = gen {
                set_waiting(state, g, Some(at));
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
            check()?;
        }
        if let Some(g) = gen {
            set_waiting(state, g, None);
        }
    }
    let at = {
        let mut p = PACER.lock().unwrap();
        let mut gap = between(if ask == Ask::Search { SEARCH_GAP_MS } else { WRITE_GAP_MS });
        if p.since_break >= BREAK_EVERY {
            p.since_break = 0;
            gap += between(BREAK_MS);
        }
        p.since_break += 1;
        reserve(&mut p, Instant::now(), gap)
    };
    tokio::time::sleep_until(at.into()).await;
    check()?;
    if ask == Ask::Search {
        let (start, count) = spend(budget(state), now_secs());
        state.db.set_setting(BUDGET_KEY, &format!("{start} {count}"));
    }
    Ok(())
}
