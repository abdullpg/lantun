use super::*;
use serde_json::json;

#[test]
fn a_redirected_watch_url_names_its_twin() {
    let v = serde_json::from_str(include_str!("../../tests/fixtures/resolve_url_redirect.json"))
        .unwrap();
    assert_eq!(redirect_target(&v, "uUaexHgTsUU").as_deref(), Some("0bsObTAGYqM"));
    // A playable id resolves to itself, and a channel or a refusal has no watch target.
    assert_eq!(redirect_target(&v, "0bsObTAGYqM"), None);
    assert_eq!(redirect_target(&json!({"endpoint": {"browseEndpoint": {}}}), "x"), None);
    assert_eq!(redirect_target(&json!({}), "x"), None);
}

#[test]
fn hiding_videos_never_empties_a_radio() {
    let row =
        |id: &str, is_video| SongItem { video_id: id.into(), is_video, ..SongItem::default() };
    let ids = |items: &[SongItem]| items.iter().map(|i| i.video_id.clone()).collect::<Vec<_>>();

    // A mixed page loses its videos, but not the seed.
    let mut mixed = vec![row("seed", true), row("a", false), row("v", true), row("b", false)];
    drop_video_rows(&mut mixed, Some("seed"));
    assert_eq!(ids(&mixed), ["seed", "a", "b"]);

    // A music video's radio is all videos (#586): kept whole.
    let all = vec![row("seed", true), row("v1", true), row("v2", true)];
    let mut page = all.clone();
    drop_video_rows(&mut page, Some("seed"));
    assert_eq!(page, all);

    // Only when the seed is that video: unseeded, or seeded on a song, the videos go.
    let mut page = all.clone();
    drop_video_rows(&mut page, None);
    assert!(page.is_empty());
    let mut page = vec![row("song", false), row("v1", true), row("v2", true)];
    drop_video_rows(&mut page, Some("song"));
    assert_eq!(ids(&page), ["song"]);
}

#[test]
fn built_pages_join_only_where_they_carry_on() {
    let rows = |r: std::ops::Range<u32>| -> Vec<SongItem> {
        r.map(|i| SongItem { set_video_id: Some(format!("S{i}")), ..SongItem::default() }).collect()
    };
    let page = |r, at: Option<u64>| PlaylistContinuation {
        items: rows(r),
        continuation: at.map(|p| ctoken::at(ctoken::SAMPLE, p).unwrap()),
    };
    // Rows 0..100 sat on positions 0..103, so the page built for 100 opens on rows 97..100.
    let mut out = page(0..100, Some(103));
    assert_eq!(join_page(&mut out, 100, page(97..197, Some(203))), Ok(true));
    assert_eq!(out.items, rows(0..197));
    assert_eq!(out.continuation.as_deref().and_then(ctoken::position), Some(203));

    // The last page: no token after it, and nothing to join once the list has ended.
    assert_eq!(join_page(&mut out, 200, page(197..240, None)), Ok(true));
    assert_eq!(out.items.len(), 240);
    assert_eq!(join_page(&mut out, 300, page(240..250, None)), Ok(false));

    let fresh = || page(0..100, Some(103));
    // A gap: the first page ends before the built one starts.
    assert!(join_page(&mut fresh(), 200, page(150..250, Some(303))).is_err());
    // The position ignored: page 1 again, which says so in its own token too.
    assert!(join_page(&mut fresh(), 100, page(0..100, Some(103))).is_err());
    // Rows from well before the overlap.
    assert!(join_page(&mut fresh(), 100, page(50..150, Some(203))).is_err());
    assert!(join_page(&mut fresh(), 100, page(0..0, Some(103))).is_err());
    let mut failed = fresh();
    let _ = join_page(&mut failed, 100, page(50..150, Some(203)));
    assert_eq!(failed.items, rows(0..100), "a page that doesn't join leaves the rows alone");
}

#[test]
fn add_video_action_json() {
    assert_eq!(
        add_video_action("dQw4w9WgXcQ", false),
        json!({ "action": "ACTION_ADD_VIDEO", "addedVideoId": "dQw4w9WgXcQ" })
    );
    assert_eq!(
        add_video_action("dQw4w9WgXcQ", true),
        json!({
            "action": "ACTION_ADD_VIDEO",
            "addedVideoId": "dQw4w9WgXcQ",
            "dedupeOption": "DEDUPE_OPTION_SKIP"
        })
    );
}

#[test]
fn move_video_action_json() {
    assert_eq!(
        move_video_action("SET_123", Some("SET_456")),
        json!({
            "action": "ACTION_MOVE_VIDEO_BEFORE",
            "setVideoId": "SET_123",
            "movedSetVideoIdSuccessor": "SET_456"
        })
    );
    assert_eq!(
        move_video_action("SET_123", None),
        json!({
            "action": "ACTION_MOVE_VIDEO_BEFORE",
            "setVideoId": "SET_123"
        })
    );
}

#[test]
fn strips_vl_prefix() {
    assert_eq!(strip_vl("VLPL123"), "PL123");
    assert_eq!(strip_vl("PL123"), "PL123");
}

/// The image bytes were accepted moments earlier, so the credential is good: a refusal on the
/// attach is the account not being allowed a custom playlist image. Above all it must not come
/// out as "your session expired", which is what a 403 means anywhere else in this crate.
#[test]
fn a_refused_cover_never_reads_as_a_dead_session() {
    assert!(matches!(cover_refusal(Error::SessionExpired), Error::CoverRefused));
    // `edit_playlist`'s STATUS_FAILED rejection, which is how a 200 says no.
    assert!(matches!(
        cover_refusal(Error::Other("YouTube refused the playlist edit.".into())),
        Error::CoverRefused
    ));
    // Nothing reached YouTube at all: still worth a retry, so leave it be.
    assert!(matches!(cover_refusal(Error::VisitorDataNotFound), Error::VisitorDataNotFound));
}

// Both bodies are trimmed captures of the live responses.
#[test]
fn duplicate_add_is_rejected() {
    let ok = json!({ "playlistEditResults": [{ "playlistEditVideoAddedResultData": {
        "setVideoId": "56B44F6D10557CC6", "videoId": "dQw4w9WgXcQ" } }],
        "status": "STATUS_SUCCEEDED" });
    assert!(edit_rejection(&ok).is_none());
    assert_eq!(added_handles(&ok).get("dQw4w9WgXcQ").map(String::as_str), Some("56B44F6D10557CC6"));

    let dup = json!({ "actions": [{ "addToToastAction": { "item": {
        "notificationActionRenderer": { "actionButton": { "buttonRenderer": {
            "command": { "playlistEditEndpoint": { "actions": [{
                "action": "ACTION_ADD_VIDEO",
                "addedVideoId": "dQw4w9WgXcQ",
                "dedupeOption": "DEDUPE_OPTION_SKIP" }] } },
            "text": { "runs": [{ "text": "Add anyway" }] } } },
        "responseText": { "runs": [{ "text": "This track is already in the playlist" }] } } } } }],
        "status": "STATUS_FAILED" });
    assert!(matches!(edit_rejection(&dup), Some(Error::AlreadyInPlaylist)));

    let failed = json!({ "status": "STATUS_FAILED" });
    assert!(matches!(edit_rejection(&failed), Some(Error::Other(_))));
}

#[test]
fn create_playlist_id_parsed() {
    let resp = json!({ "playlistId": "PLnew123", "status": "STATUS_SUCCEEDED" });
    assert_eq!(metadata::find_first_str(&resp, "playlistId").as_deref(), Some("PLnew123"));
}

// --- comments reads: as the account without the healer, never a token across the line ---

use crate::clients::{Clients, METADATA_CLIENT};
use crate::models::comment_write::{REPLY_EDIT_TEXT_FIELD, TEXT_FIELD};
use crate::models::comments::CommentsState;
use crate::test_server::{MockServer, Seen};
use crate::transport::Session;
use std::time::Duration;

fn it_against(server: &MockServer, signed_in: bool) -> InnerTube {
    let session = Session {
        cookie: signed_in.then(|| "SAPISID=fixture-sapisid; PREF=x".to_owned()),
        data_sync_id: signed_in.then(|| "fixture-dsid".to_owned()),
        visitor_data: Some("fixture-visitor".into()),
        ..Default::default()
    };
    let mut it = InnerTube::new(session, None).unwrap();
    it.set_base_url(&server.base_url);
    it
}

fn web() -> YouTubeClient {
    Clients::bundled().get(METADATA_CLIENT).unwrap().clone()
}

fn as_account(req: &Seen) -> bool {
    req.header("cookie").is_some()
        || req.header("authorization").is_some()
        || req.body.contains("onBehalfOfUser")
}

fn is_tab_lookup(req: &Seen) -> bool {
    req.body.contains("\"videoId\"")
}

/// A tab-lookup answer whose comments token records who it was issued to.
fn tab_answer(req: &Seen) -> String {
    let issued_to = if as_account(req) { "tok-account" } else { "tok-anon" };
    json!({ "tabs": [{ "tabRenderer": { "content": { "sectionListRenderer": {
        "continuations": [{ "reloadContinuationData": { "continuation": issued_to } }] } } } }] })
    .to_string()
}

/// A first page that has a header and no threads: parses as `Empty`.
const PAGE: &str = r#"{"x":{"continuationItems":[{"commentsHeaderRenderer":{}}]}}"#;

async fn no_heal(it: &InnerTube) {
    assert!(
        tokio::time::timeout(Duration::from_millis(100), it.session_rejected().notified())
            .await
            .is_err(),
        "a comments request must never wake the healer"
    );
    assert!(it.is_logged_in(), "and the session is untouched");
}

/// A refusal comes back as the HTTP error it was, never as an expired session.
fn is_plain_refusal(e: &Error) -> bool {
    is_refusal(e) && !matches!(e, Error::SessionExpired)
}

#[tokio::test]
async fn a_signed_in_first_page_is_read_as_the_account_and_says_so() {
    let server = MockServer::start(|req| {
        (200, if is_tab_lookup(req) { tab_answer(req) } else { PAGE.to_owned() })
    });
    let it = it_against(&server, true);
    let page = it.comments(&web(), "vid").await.unwrap();
    assert!(page.read_as_account);
    assert_eq!(page.state, CommentsState::Empty);
    let sent = server.requests();
    assert_eq!(sent.len(), 2, "tab lookup, first page");
    assert!(sent.iter().all(as_account));
    assert!(sent.iter().all(|r| r.path.starts_with("/youtubei/v1/next")));
    assert!(sent[0].header("authorization").is_some_and(|a| a.starts_with("SAPISIDHASH ")));
    assert!(sent[1].body.contains("tok-account"), "the token it was issued");
    no_heal(&it).await;
}

/// The first page is refused: the whole chain restarts anonymously, with a FRESH tab lookup,
/// and the account's token is never sent without the account.
#[tokio::test]
async fn a_refused_first_page_redoes_the_whole_chain_anonymously() {
    for status in [401, 403] {
        let server = MockServer::start(move |req| {
            if is_tab_lookup(req) {
                (200, tab_answer(req))
            } else if as_account(req) {
                (status, "{}".into())
            } else if req.body.contains("tok-anon") {
                (200, PAGE.to_owned())
            } else {
                (400, "an account's token in an anonymous request".into())
            }
        });
        let it = it_against(&server, true);
        let page = it.comments(&web(), "vid").await.unwrap();
        assert!(!page.read_as_account);
        assert_eq!(page.state, CommentsState::Empty);

        let sent = server.requests();
        let shape: Vec<(bool, bool)> =
            sent.iter().map(|r| (is_tab_lookup(r), as_account(r))).collect();
        assert_eq!(
            shape,
            [(true, true), (false, true), (true, false), (false, false)],
            "account tab, refused page, then a fresh anonymous tab and page"
        );
        assert!(
            sent.iter().filter(|r| !as_account(r)).all(|r| !r.body.contains("tok-account")),
            "an account's token was replayed anonymously"
        );
        no_heal(&it).await;
    }
}

/// The tab lookup itself is refused: the chain restarts anonymously from the same place.
#[tokio::test]
async fn a_refused_tab_lookup_falls_back_anonymously() {
    let server = MockServer::start(|req| {
        if is_tab_lookup(req) && as_account(req) {
            (403, "{}".into())
        } else if is_tab_lookup(req) {
            (200, tab_answer(req))
        } else {
            (200, PAGE.to_owned())
        }
    });
    let it = it_against(&server, true);
    let page = it.comments(&web(), "vid").await.unwrap();
    assert!(!page.read_as_account);
    let sent = server.requests();
    assert_eq!(sent.len(), 3, "refused tab, anonymous tab, anonymous page");
    assert!(!as_account(&sent[1]) && !as_account(&sent[2]));
    no_heal(&it).await;
}

/// Only a refusal restarts the chain: a 500 would just repeat itself.
#[tokio::test]
async fn other_failures_do_not_restart_the_chain() {
    let server = MockServer::start(|_| (500, "{}".into()));
    let it = it_against(&server, true);
    assert!(matches!(it.comments(&web(), "vid").await, Err(Error::Http(_))));
    assert_eq!(server.requests().len(), 1);
    no_heal(&it).await;
}

/// An `account_menu` answer with someone signed in.
const MENU: &str =
    r#"{"x":{"activeAccountHeaderRenderer":{"accountName":{"runs":[{"text":"Someone"}]}}}}"#;

/// #651: someone else's playlist refuses the add. That is the answer, not a dead session to heal
/// (a heal would sit out its 90 s timeout here, hence the short one).
#[tokio::test]
async fn an_add_to_someone_elses_playlist_is_refused_without_healing() {
    for status in [401, 403] {
        let server = MockServer::start(move |req| match req.path.contains("account_menu") {
            true => (200, MENU.into()),
            false => (status, "{}".into()),
        });
        let it = it_against(&server, true);
        let client = web();
        let add = it.playlist_add(&client, "VLPLtheirs", "vid", false);
        let got = tokio::time::timeout(Duration::from_secs(5), add).await.expect("no heal wait");
        assert!(matches!(got, Err(Error::PlaylistNotEditable)), "{status}: {got:?}");
        assert_eq!(server.requests().len(), 3, "the add, the account, the add again");
        no_heal(&it).await;
    }
}

/// #1078: a stale sign-in refuses the add to the listener's own playlist the same way. It is
/// healed and the song goes in, whether the account is refused too or answered signed out.
#[tokio::test]
async fn an_add_refused_by_a_stale_sign_in_is_healed_and_goes_in() {
    for signed_out in [(401, "{}"), (200, "{}")] {
        let server = MockServer::start(move |req| {
            let fresh = req.header("cookie").is_some_and(|c| c.contains("fresh"));
            match (fresh, req.path.contains("account_menu")) {
                (true, true) => (200, MENU.into()),
                (true, false) => (200, r#"{"status":"STATUS_SUCCEEDED"}"#.into()),
                (false, true) => (signed_out.0, signed_out.1.into()),
                (false, false) => (403, "{}".into()),
            }
        });
        let it = it_against(&server, true);
        let healer = it.clone();
        tokio::spawn(async move {
            healer.session_rejected().notified().await;
            let _heal = healer.begin_heal();
            healer.set_cookie(Some("SAPISID=fixture-sapisid; PREF=fresh".into()));
        });
        let client = web();
        let add = it.playlist_add(&client, "VLPLmine", "vid", false);
        let got = tokio::time::timeout(Duration::from_secs(5), add).await.expect("healed");
        assert!(matches!(got, Ok(true)), "{signed_out:?}: {got:?}");
    }
}

#[tokio::test]
async fn an_add_is_not_sent_again_as_another_account() {
    let server = MockServer::start(|req| match req.path.contains("account_menu") {
        true => (200, "{}".into()),
        false => (403, "{}".into()),
    });
    let it = it_against(&server, true);
    let switcher = it.clone();
    tokio::spawn(async move {
        switcher.session_rejected().notified().await;
        let _heal = switcher.begin_heal();
        switcher.set_cookie(Some("SAPISID=someone-else".into()));
    });
    let client = web();
    let add = it.playlist_add(&client, "VLPLmine", "vid", false);
    let got = tokio::time::timeout(Duration::from_secs(5), add).await.expect("healed");
    assert!(matches!(got, Err(Error::AccountChanged)), "{got:?}");
    let edits = server.requests().iter().filter(|r| r.path.contains("edit_playlist")).count();
    assert_eq!(edits, 1);
}

#[tokio::test]
async fn a_refusal_on_both_sides_is_a_plain_error_not_a_session_one() {
    let server = MockServer::start(|_| (403, "{}".into()));
    let it = it_against(&server, true);
    let err = it.comments(&web(), "vid").await.unwrap_err();
    assert!(is_plain_refusal(&err), "{err:?}");
    assert_eq!(server.requests().len(), 2, "one account attempt, one anonymous");
    no_heal(&it).await;
}

#[tokio::test]
async fn signed_out_is_one_anonymous_chain() {
    let server = MockServer::start(|req| {
        (200, if is_tab_lookup(req) { tab_answer(req) } else { PAGE.to_owned() })
    });
    let it = it_against(&server, false);
    let page = it.comments(&web(), "vid").await.unwrap();
    assert!(!page.read_as_account);
    let sent = server.requests();
    assert_eq!(sent.len(), 2);
    assert!(!sent.iter().any(as_account));
}

/// A sort switch, a page and a replies page carry tokens issued earlier: refused, they come
/// back as a plain error with exactly one request, never as an anonymous retry.
#[tokio::test]
async fn a_refused_continuation_or_replies_page_is_not_retried_anonymously() {
    for status in [401, 403] {
        let server = MockServer::start(move |_| (status, "{}".into()));
        let it = it_against(&server, true);
        let page = it.comments_continuation(&web(), "tok-account", true).await;
        let replies = it.comment_replies(&web(), "tok-account", true).await;
        for err in [page.unwrap_err(), replies.unwrap_err()] {
            assert!(is_plain_refusal(&err), "{err:?}");
        }
        assert_eq!(server.requests().len(), 2, "one request each, no retry");
        assert!(server.requests().iter().all(as_account));
        no_heal(&it).await;
    }
}

/// A token goes back the way it came: issued to an anonymous read, it is sent anonymously
/// even though the app is signed in now.
#[tokio::test]
async fn a_token_goes_back_the_way_it_came() {
    let server = MockServer::start(|_| (200, PAGE.to_owned()));
    let it = it_against(&server, true);
    let anon = it.comments_continuation(&web(), "tok-anon", false).await.unwrap();
    assert!(!anon.read_as_account);
    let acct = it.comments_continuation(&web(), "tok-account", true).await.unwrap();
    assert!(acct.read_as_account);
    it.comment_replies(&web(), "tok-account", true).await.unwrap();
    let sent = server.requests();
    assert!(!as_account(&sent[0]) && as_account(&sent[1]) && as_account(&sent[2]));
}

/// The session went away between the first page and a later one: the account's token is not
/// sent anonymously, nothing goes out, and the caller is told the account changed.
#[tokio::test]
async fn an_account_token_without_the_account_is_an_error_and_sends_nothing() {
    let server = MockServer::start(|_| (200, PAGE.to_owned()));
    let it = it_against(&server, false);
    let err = it.comments_continuation(&web(), "tok-account", true).await.unwrap_err();
    assert!(matches!(err, Error::AccountChanged), "{err:?}");
    assert!(server.requests().is_empty());
}

// --- comment writes ----------------------------------------------------------------------

/// An `Endpoint` command as a read would build it, sending its text as `commentText`.
fn endpoint(path: &str, kind: &'static str, payload: serde_json::Value) -> WriteCommand {
    WriteCommand::Endpoint {
        path: path.to_owned(),
        payload: payload.as_object().cloned().unwrap_or_default(),
        text_field: TEXT_FIELD,
        kind,
    }
}

fn create() -> WriteCommand {
    endpoint("comment/create_comment", "create", json!({ "createCommentParams": "P" }))
}

fn edit() -> WriteCommand {
    endpoint("comment/update_comment", "edit", json!({ "updateCommentParams": "P" }))
}

fn delete() -> WriteCommand {
    WriteCommand::Action("fixture-token".into())
}

/// The request as the server sees it: the server-issued fields and the text, the context ours
/// (a payload can never replace it), the path the command named, and the account's headers.
#[tokio::test]
async fn a_write_replays_the_servers_command_with_the_text() {
    let server = MockServer::start(|_| (200, r#"{"actions":[{"createCommentAction":{}}]}"#.into()));
    let it = it_against(&server, true);
    let cmd = endpoint(
        "comment/create_comment",
        "create",
        json!({ "createCommentParams": "fixture-params", "context": "must-not-win" }),
    );
    it.comment_write(&web(), &cmd, Some("hello"), false).await.unwrap();
    let sent = server.requests();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].path.starts_with("/youtubei/v1/comment/create_comment?"));
    let body: serde_json::Value = serde_json::from_str(&sent[0].body).unwrap();
    assert_eq!(body["createCommentParams"], "fixture-params");
    assert_eq!(body["commentText"], "hello");
    assert!(body["context"].is_object(), "the context is ours: {body}");
    assert!(as_account(&sent[0]));
    assert!(sent[0].header("authorization").is_some_and(|a| a.starts_with("SAPISIDHASH ")));
}

/// A post for another track than the one the composer was read for is refused by the session,
/// so the command (which sends only with a ticket) puts nothing on the wire.
#[tokio::test]
async fn a_post_for_another_track_sends_nothing() {
    let server = MockServer::start(|_| (200, r#"{"actions":[{"createCommentAction":{}}]}"#.into()));
    let it = it_against(&server, true);
    let identity = it.comments_identity().unwrap();
    let mut session = crate::CommentsSession::default();
    session.start("read-for");
    let page = crate::models::comments::parse_comments_page(
        &crate::models::comments::tests::write_page(),
        true,
    );
    session.remember_page(&crate::Provenance::Account(identity.clone()), &page);
    match session.begin_create(&identity, "another-track") {
        Err(e) => assert_eq!(e, crate::ActionError::Unavailable),
        Ok(ticket) => {
            let _ = it.comment_write(&web(), ticket.command(), Some("hello"), false).await;
            panic!("a post for another track was approved");
        }
    }
    assert!(server.requests().is_empty(), "nothing reached the server");
}

/// The answers: a clean 200 is accepted; an `error`, a failed result, or a non-200 is not; and
/// none of them carries the params or the text in what comes back.
#[tokio::test]
async fn write_answers_are_checked_and_errors_never_hold_the_params_or_text() {
    for (status, reply, ok) in [
        (200, r#"{"actions":[{"createCommentAction":{}}]}"#, true),
        (200, r#"{}"#, true),
        (200, r#"{"error":{"code":400}}"#, false),
        (200, r#"{"actionResults":[{"status":"STATUS_FAILED"}]}"#, false),
        (200, r#"{"actionResults":[{"status":"STATUS_SUCCEEDED"}]}"#, true),
        (400, r#"{}"#, false),
        (500, r#"{}"#, false),
    ] {
        let server = MockServer::start(move |_: &Seen| (status, reply.to_owned()));
        let it = it_against(&server, true);
        let cmd = endpoint("comment/x", "reply", json!({ "p": "secret-params" }));
        let got = it.comment_write(&web(), &cmd, Some("secret text"), false).await;
        assert_eq!(got.is_ok(), ok, "{status} {reply}");
        if let Err(e) = &got {
            for shown in [e.to_string(), format!("{e:?}")] {
                assert!(!shown.contains("secret"), "{shown}");
            }
        }
        assert_eq!(server.requests().len(), 1);
    }
}

/// Never sent twice: a lost answer to a post is `WriteUncertain` after exactly one request.
#[tokio::test]
async fn a_lost_answer_to_a_post_is_uncertain_and_never_resent() {
    let server = MockServer::start(|_: &Seen| (0, String::new())); // hang up
    let it = it_against(&server, true);
    let got = it.comment_write(&web(), &create(), Some("hello"), false).await;
    assert!(matches!(got, Err(Error::WriteUncertain)), "{got:?}");
    assert_eq!(server.requests().len(), 1, "exactly one request");
}

/// A path that is not a plain `comment/…` one never reaches the network, even in a command
/// that was built by hand: the host, scheme and port are the fixed base's alone.
#[tokio::test]
async fn a_hostile_command_path_sends_nothing() {
    let server = MockServer::start(|_: &Seen| (200, "{}".into()));
    let it = it_against(&server, true);
    for path in [
        "../browse",
        "comment/../browse",
        "comment//x",
        "comment/x?y=1",
        "comment/x#frag",
        "https://evil.example/comment/x",
        "//evil.example/comment/x",
        "evil.example/comment/x",
        "comment/x@evil.example",
        "comment/%2e%2e/x",
        "browse",
        "",
    ] {
        let got =
            it.comment_write(&web(), &endpoint(path, "edit", json!({})), Some("t"), false).await;
        assert!(matches!(got, Err(Error::Other(_))), "{path}: {got:?}");
    }
    assert!(server.requests().is_empty(), "something was sent");
}

/// A delete that is a perform-action token is the same replay as a vote.
#[tokio::test]
async fn an_action_token_write_goes_to_the_perform_action_path() {
    let server = MockServer::start(|_: &Seen| {
        (200, r#"{"actionResults":[{"status":"STATUS_SUCCEEDED"}]}"#.into())
    });
    let it = it_against(&server, true);
    it.comment_write(&web(), &delete(), None, true).await.unwrap();
    let sent = server.requests();
    assert!(sent[0].path.starts_with(&format!("/youtubei/v1/{COMMENT_ACTION_PATH}")));
    let body: serde_json::Value = serde_json::from_str(&sent[0].body).unwrap();
    assert_eq!(body["actions"], json!(["fixture-token"]));
}

// --- comment actions ---------------------------------------------------------------------

#[test]
fn success_is_a_succeeded_status_in_either_answer_shape() {
    let verdict = |v: &serde_json::Value| answer_verdict(v).0;
    // `actionResults: [..]` (a like) and `actionResult: {..}` (an edit).
    let like =
        json!({ "actionResults": [{ "status": "STATUS_SUCCEEDED", "feedback": "FEEDBACK_LIKE" }] });
    let edit =
        json!({ "actionResult": { "status": "STATUS_SUCCEEDED", "feedbackText": { "runs": [] } } });
    for ok in [&like, &edit] {
        assert_eq!(answer_verdict(ok), (Verdict::Succeeded, "STATUS_SUCCEEDED"), "{ok}");
    }

    // A different status is a rejection in either shape, and so is a top-level error, even
    // beside a success.
    for rejected in [
        json!({ "actionResults": [{ "status": "STATUS_FAILED", "feedback": "FEEDBACK_LIKE" }] }),
        json!({ "actionResult": { "status": "STATUS_FAILED" } }),
        json!({ "actionResults": [{ "status": "nope" }] }),
        json!({ "error": { "code": 400 }, "actionResult": { "status": "STATUS_SUCCEEDED" } }),
    ] {
        assert_eq!(verdict(&rejected), Verdict::Rejected, "{rejected}");
    }
    // The plural array wins when both are there, and only its first entry is the answer.
    let both = json!({ "actionResults": [{ "status": "STATUS_FAILED" }], "actionResult": { "status": "STATUS_SUCCEEDED" } });
    assert_eq!(verdict(&both), Verdict::Rejected);
    let late = json!({ "actionResults": [{ "status": "STATUS_FAILED" }, { "status": "STATUS_SUCCEEDED" }] });
    assert_eq!(verdict(&late), Verdict::Rejected);

    // No status to read: missing, for the caller to decide.
    for missing in [
        json!({}),
        json!(null),
        json!([]),
        json!({ "actionResults": [] }),
        json!({ "actionResults": [{ "feedback": "FEEDBACK_LIKE" }] }),
        json!({ "actionResults": "STATUS_SUCCEEDED" }),
        json!({ "actionResult": {} }),
        json!({ "actionResult": { "feedbackText": "x" } }),
        json!({ "responseContext": {} }),
    ] {
        assert_eq!(answer_verdict(&missing), (Verdict::Missing, "missing"), "{missing}");
    }
    // Only enum-like words are echoed for the log.
    let odd = json!({ "actionResult": { "status": "STATUS_secret value" } });
    assert_eq!(answer_verdict(&odd), (Verdict::Rejected, "unexpected"));
}

/// Both answer shapes through a real request, for a vote, a write and a delete; and what a
/// missing status means for each.
#[tokio::test]
async fn every_action_and_write_accepts_either_shape_and_handles_a_missing_status() {
    const PLURAL: &str = r#"{"actionResults":[{"status":"STATUS_SUCCEEDED"}]}"#;
    const SINGULAR: &str = r#"{"actionResult":{"status":"STATUS_SUCCEEDED","feedbackText":{}}}"#;
    const FAILED: &str = r#"{"actionResult":{"status":"STATUS_FAILED"}}"#;
    const NONE: &str = r#"{"responseContext":{},"trackingParams":"x"}"#;

    for (reply, vote, write, del) in [
        (PLURAL, "ok", "ok", "ok"),
        (SINGULAR, "ok", "ok", "ok"),
        (FAILED, "rejected", "rejected", "rejected"),
        // No status: a vote is a rejection; a write or a delete is accepted.
        (NONE, "rejected", "ok", "ok"),
    ] {
        let server = MockServer::start(move |_: &Seen| (200, reply.to_owned()));
        let it = it_against(&server, true);
        let label = |r: Result<_, Error>| match r {
            Ok(_) => "ok",
            Err(Error::ActionRejected) => "rejected",
            Err(Error::WriteUncertain) => "uncertain",
            Err(_) => "other",
        };
        let got_vote = label(it.comment_action(&web(), "T", "like").await);
        let got_write =
            label(it.comment_write(&web(), &edit(), Some("t"), false).await.map(|_| ()));
        let got_delete = label(it.comment_write(&web(), &delete(), None, true).await.map(|_| ()));
        assert_eq!((got_vote, got_write, got_delete), (vote, write, del), "{reply}");
    }
}

/// An edit is idempotent, so it takes the ordinary path: the transport retries a dropped
/// connection, and a final failure is a plain failure, never `uncertain` (a post or a reply
/// still is, and is still sent once).
#[tokio::test]
async fn an_edit_is_retried_and_never_uncertain_while_a_post_is_sent_once() {
    let server = MockServer::start(|_: &Seen| (0, String::new())); // hang up
    let it = it_against(&server, true);
    let got = it.comment_write(&web(), &edit(), Some("t"), true).await;
    assert!(matches!(&got, Err(Error::Http(_))), "{got:?}");
    assert!(server.requests().len() > 1, "the edit was not retried");

    let before = server.requests().len();
    let got = it.comment_write(&web(), &create(), Some("t"), false).await;
    assert!(matches!(got, Err(Error::WriteUncertain)), "{got:?}");
    assert_eq!(server.requests().len() - before, 1, "a post is sent exactly once");
}

/// A reply's edit goes out as `{context, replyText, updateReplyParams}` to its path, by the
/// ordinary (retrying) path; a 404 or a 400 there is an ordinary error, never success.
#[tokio::test]
async fn a_reply_edit_sends_update_reply_params_and_a_refusal_is_an_error() {
    for status in [404, 400] {
        let server = MockServer::start(move |_: &Seen| {
            (status, r#"{"error":{"code":400,"message":"m","status":"INVALID_ARGUMENT"}}"#.into())
        });
        let it = it_against(&server, true);
        let edit = WriteCommand::Endpoint {
            path: crate::models::comment_write::COMMENT_UPDATE_REPLY_PATH.into(),
            payload: json!({ "updateReplyParams": "P" }).as_object().cloned().unwrap(),
            text_field: REPLY_EDIT_TEXT_FIELD,
            kind: "edit_reply",
        };
        let got = it.comment_write(&web(), &edit, Some("new text"), true).await;
        assert!(
            matches!(&got, Err(Error::Http(e)) if e.status().map(|s| s.as_u16()) == Some(status)),
            "{got:?}"
        );
        let sent = server.requests();
        assert_eq!(sent.len(), 1, "a refusal is not retried");
        assert!(sent[0].path.starts_with("/youtubei/v1/comment/update_comment_reply?"));
        let body: serde_json::Value = serde_json::from_str(&sent[0].body).unwrap();
        let mut keys: Vec<&str> = body.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["context", "replyText", "updateReplyParams"]);
        assert_eq!(body[REPLY_EDIT_TEXT_FIELD], "new text");
    }
}

/// A delete's answer has no status (it carries a `removeCommentAction` and the web client's
/// toast): accepted, as is a bare 200; an `error` is not. A vote with the same answer still
/// needs a status.
#[tokio::test]
async fn a_delete_answer_without_a_status_is_accepted() {
    let answer = r#"{"responseContext":{},"actions":[
            {"clickTrackingParams":"x","removeCommentAction":{"actionResult":{"status":"STATUS_SUCCEEDED"}}},
        {"clickTrackingParams":"y","openPopupAction":{"popup":{}}}]}"#;
    let popup_only =
        r#"{"responseContext":{},"actions":[{"clickTrackingParams":"y","openPopupAction":{}}]}"#;
    let bare = r#"{"responseContext":{}}"#;
    let failed = r#"{"actions":[{"removeCommentAction":{}}],"error":{"code":400}}"#;
    for (reply, ok) in [(answer, true), (popup_only, true), (bare, true), (failed, false)] {
        let server = MockServer::start(move |_: &Seen| (200, reply.to_owned()));
        let it = it_against(&server, true);
        let got = it.comment_write(&web(), &delete(), None, true).await;
        assert_eq!(got.is_ok(), ok, "{reply}");
    }
    let server = MockServer::start(move |_: &Seen| (200, answer.to_owned()));
    let it = it_against(&server, true);
    assert!(matches!(it.comment_action(&web(), "T", "like").await, Err(Error::ActionRejected)));
}

/// Delete is idempotent: a 404 is success, a failure leaves nothing unknown (it can simply
/// be pressed again), a rejection is a rejection, and none of them is `uncertain`.
#[tokio::test]
async fn a_delete_succeeds_on_a_404_and_is_never_uncertain() {
    // 404: already gone, so done.
    let server = MockServer::start(|_: &Seen| (404, "{}".into()));
    let it = it_against(&server, true);
    let got = it.comment_write(&web(), &delete(), None, true).await;
    assert!(matches!(got, Ok(serde_json::Value::Null)), "{got:?}");
    assert_eq!(server.requests().len(), 1);

    // The same 404 on an edit is an error (the comment is gone, the edit did not happen).
    let it = it_against(&server, true);
    let got = it.comment_write(&web(), &edit(), Some("t"), true).await;
    assert!(matches!(&got, Err(e) if e.is_not_found()), "{got:?}");

    // A 500 (what a dead connection looks like after the retries) is a plain failure.
    let server = MockServer::start(|_: &Seen| (500, "{}".into()));
    let it = it_against(&server, true);
    let got = it.comment_write(&web(), &delete(), None, true).await;
    assert!(matches!(&got, Err(Error::Http(_))), "{got:?}");

    // A rejected status is a rejection, in both shapes, and so is an `error` with no status.
    for reply in [
        r#"{"actionResult":{"status":"STATUS_FAILED"}}"#,
        r#"{"actionResults":[{"status":"STATUS_FAILED"}]}"#,
        r#"{"error":{"code":400}}"#,
    ] {
        let server = MockServer::start(move |_: &Seen| (200, reply.to_owned()));
        let it = it_against(&server, true);
        let got = it.comment_write(&web(), &delete(), None, true).await;
        assert!(matches!(got, Err(Error::ActionRejected)), "{reply}");
    }
}

/// The request as the server sees it, and what each answer turns into. The token is in the
/// body and nowhere else, and never in what comes back to the caller.
#[tokio::test]
async fn a_comment_action_posts_the_token_and_checks_the_answer() {
    const TOKEN: &str = "fixture-secret-token";
    for (status, reply, ok) in [
        (
            200,
            r#"{"actionResults":[{"status":"STATUS_SUCCEEDED","feedback":"FEEDBACK_LIKE"}]}"#,
            true,
        ),
        (200, r#"{"actionResults":[{"status":"STATUS_FAILED"}]}"#, false),
        (200, r#"{}"#, false),
        (400, r#"{}"#, false),
        (500, r#"{}"#, false),
    ] {
        let server = MockServer::start(move |_: &Seen| (status, reply.to_owned()));
        let it = it_against(&server, true);
        let got = it.comment_action(&web(), TOKEN, "like").await;
        assert_eq!(got.is_ok(), ok, "{status} {reply}");
        if let Err(e) = &got {
            assert!(!e.to_string().contains(TOKEN), "the token is in an error: {e}");
            assert!(!format!("{e:?}").contains(TOKEN));
        }
        let sent = server.requests();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].path.starts_with(&format!("/youtubei/v1/{COMMENT_ACTION_PATH}")));
        assert!(sent[0].path.contains("prettyPrint=false"));
        let body: serde_json::Value = serde_json::from_str(&sent[0].body).unwrap();
        assert_eq!(body["actions"], json!([TOKEN]), "{{context, actions: [token]}}");
        assert!(body.get("context").is_some());
        assert!(as_account(&sent[0]), "an action is the account's own");
    }
}

const CLOSE_ACTION: &str =
    r#"[{"action":"ACTION_SET_CLOSED_TO_CONTRIBUTIONS","closedToContributions":true}]"#;

#[tokio::test]
async fn enable_collaboration_posts_invite_action_and_returns_valid_link() {
    let server = MockServer::start(|_: &Seen| {
        (
            200,
            r#"{"status":"STATUS_SUCCEEDED","collaborationInviteLink":"https://music.youtube.com/playlist?list=PL123&jct=abc"}"#
                .into(),
        )
    });
    let it = it_against(&server, true);
    let link = it.playlist_enable_collaboration(&web(), "VLPL123", false).await.unwrap();
    assert_eq!(link, "https://music.youtube.com/playlist?list=PL123&jct=abc");
    let sent = server.requests();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].path.starts_with("/youtubei/v1/browse/edit_playlist"));
    let body: serde_json::Value = serde_json::from_str(&sent[0].body).unwrap();
    assert_eq!(body["playlistId"], "PL123");
    assert_eq!(body["actions"], json!([{ "action": "ACTION_CREATE_COLLABORATION_INVITE_LINK" }]));
}

/// Open with nothing to share is worse than closed: the playlist is closed again.
#[tokio::test]
async fn enable_collaboration_without_a_usable_link_closes_it_again() {
    for reply in [
        r#"{"status":"STATUS_SUCCEEDED"}"#,
        r#"{"status":"STATUS_SUCCEEDED","collaborationInviteLink":"https://evil.example/playlist?jct=abc"}"#,
        r#"{"status":"STATUS_SUCCEEDED","collaborationInviteLink":"http://youtube.com/playlist?jct=abc"}"#,
    ] {
        let server = MockServer::start(move |_: &Seen| (200, reply.to_owned()));
        let it = it_against(&server, true);
        let err = it.playlist_enable_collaboration(&web(), "PL123", false).await.unwrap_err();
        assert!(matches!(err, Error::CollaborationRefused), "{reply}: {err:?}");
        let sent = server.requests();
        assert_eq!(sent.len(), 2, "{reply}: closed again");
        let close: serde_json::Value = serde_json::from_str(&sent[1].body).unwrap();
        assert_eq!(
            close["actions"],
            serde_json::from_str::<serde_json::Value>(CLOSE_ACTION).unwrap()
        );
    }
}

#[tokio::test]
async fn enable_collaboration_retries_bad_request_while_privacy_propagates() {
    let attempts = std::sync::atomic::AtomicUsize::new(0);
    let server = MockServer::start(move |_: &Seen| {
        let n = attempts.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if n < 2 {
            (400, r#"{"error":{"code":400,"message":"Precondition check failed"}}"#.into())
        } else {
            (
                200,
                r#"{"status":"STATUS_SUCCEEDED","collaborationInviteLink":"https://www.youtube.com/playlist?list=PL123&jct=xyz"}"#
                    .into(),
            )
        }
    });
    let it = it_against(&server, true);
    let link = it
        .request_invite_link(&web(), "PL123", Duration::from_secs(2), Duration::from_millis(10))
        .await
        .unwrap();
    assert_eq!(link.as_deref(), Some("https://www.youtube.com/playlist?list=PL123&jct=xyz"));
    assert_eq!(server.requests().len(), 3);
}

/// Another link for a playlist people may have joined: a reply without one must not close it.
#[tokio::test]
async fn invite_link_without_a_usable_link_leaves_collaboration_open() {
    let server = MockServer::start(|_: &Seen| (200, r#"{"status":"STATUS_SUCCEEDED"}"#.into()));
    let it = it_against(&server, true);
    let err = it.playlist_invite_link(&web(), "PL123").await.unwrap_err();
    assert!(matches!(err, Error::CollaborationRefused), "{err:?}");
    assert_eq!(server.requests().len(), 1, "no close");
}

/// No privacy change to wait on: a 400 is the answer, asked once.
#[tokio::test]
async fn enable_collaboration_takes_a_bad_request_as_refusal_without_a_wait() {
    let server = MockServer::start(|_: &Seen| {
        (400, r#"{"error":{"code":400,"message":"Precondition check failed"}}"#.into())
    });
    let it = it_against(&server, true);
    let err = it.playlist_enable_collaboration(&web(), "PL123", false).await.unwrap_err();
    assert!(matches!(err, Error::CollaborationRefused), "{err:?}");
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn disable_collaboration_posts_closed_to_contributions() {
    let server = MockServer::start(|_: &Seen| (200, r#"{"status":"STATUS_SUCCEEDED"}"#.into()));
    let it = it_against(&server, true);
    it.playlist_disable_collaboration(&web(), "VLPL123").await.unwrap();
    let sent = server.requests();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].path.starts_with("/youtubei/v1/browse/edit_playlist"));
    let body: serde_json::Value = serde_json::from_str(&sent[0].body).unwrap();
    assert_eq!(body["playlistId"], "PL123");
    assert_eq!(body["actions"], serde_json::from_str::<serde_json::Value>(CLOSE_ACTION).unwrap());
}

/// Closed already (turned off on the website, say) is a 403, and closed is what was asked.
#[tokio::test]
async fn disable_collaboration_takes_forbidden_as_already_closed() {
    let server = MockServer::start(|_: &Seen| {
        (403, r#"{"error":{"code":403,"message":"Forbidden"}}"#.into())
    });
    let it = it_against(&server, true);
    it.playlist_disable_collaboration(&web(), "PL123").await.unwrap();
    assert_eq!(server.requests().len(), 1, "no heal, no retry");
}

#[tokio::test]
async fn join_collaboration_posts_action_and_strips_vl() {
    let server = MockServer::start(|_: &Seen| (200, r#"{"status":"STATUS_SUCCEEDED"}"#.into()));
    let it = it_against(&server, true);
    assert!(it.playlist_join_collaboration(&web(), "VLPL123", "  tok123  ").await.unwrap());
    let sent = server.requests();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].path.starts_with("/youtubei/v1/browse/edit_playlist"));
    let body: serde_json::Value = serde_json::from_str(&sent[0].body).unwrap();
    assert_eq!(body["playlistId"], "PL123");
    assert_eq!(
        body["actions"],
        json!([{ "action": "ACTION_JOIN_COLLABORATION", "joinCollaborationToken": "tok123" }])
    );
}

#[tokio::test]
async fn join_collaboration_sends_nothing_for_an_empty_token() {
    let server = MockServer::start(|_: &Seen| (200, r#"{"status":"STATUS_SUCCEEDED"}"#.into()));
    let it = it_against(&server, true);
    let err = it.playlist_join_collaboration(&web(), "VLPL123", "   ").await.unwrap_err();
    assert!(matches!(err, Error::InviteInvalid), "{err:?}");
    assert!(server.requests().is_empty());
}

/// 400, 403 and 404 are a link that no longer works, asked once.
#[tokio::test]
async fn join_collaboration_reads_the_refusals() {
    for status in [400u16, 403, 404] {
        let server = MockServer::start(move |_: &Seen| {
            (status, format!(r#"{{"error":{{"code":{status}}}}}"#))
        });
        let got =
            it_against(&server, true).playlist_join_collaboration(&web(), "PL123", "tok").await;
        assert!(matches!(got, Err(Error::InviteInvalid)), "{status}: {got:?}");
        assert_eq!(server.requests().len(), 1, "{status}: no heal, no retry");
    }
}

/// A 401 answers both "a collaborator already" and "closed since the link was made", so the
/// page decides: only a playlist someone has joined is marked collaborative.
#[tokio::test]
async fn join_collaboration_takes_a_401_to_the_page() {
    let header = |collab: bool| {
        let facepile = if collab {
            json!({ "avatarStackViewModel": { "rendererContext": { "commandContext": {
                "onTap": { "innertubeCommand": { "showEngagementPanelEndpoint": {
                    "identifier": { "tag": "PAplaylist_collaborate" } } } } } } } })
        } else {
            json!({ "avatarStackViewModel": { "avatars": [{ "avatarViewModel": {} }] } })
        };
        json!({ "contents": { "sectionListRenderer": { "contents": [
            { "musicResponsiveHeaderRenderer": { "facepile": facepile } }
        ] } } })
        .to_string()
    };
    for collab in [true, false] {
        let page = header(collab);
        let server = MockServer::start(move |req: &Seen| {
            if req.path.contains("edit_playlist") {
                (401, r#"{"error":{"code":401}}"#.into())
            } else {
                (200, page.clone())
            }
        });
        let got =
            it_against(&server, true).playlist_join_collaboration(&web(), "PL123", "tok").await;
        if collab {
            assert!(!got.unwrap(), "marked collaborative: already in");
        } else {
            assert!(matches!(got, Err(Error::InviteInvalid)), "not marked: closed, {got:?}");
        }
        let sent = server.requests();
        assert_eq!(sent.len(), 2, "the join, then the page");
        let browse: serde_json::Value = serde_json::from_str(&sent[1].body).unwrap();
        assert_eq!(browse["browseId"], "VLPL123");
    }
}

// --- VISIONOS 1.02 stands in only for a 0.1 that refused (#960) ---

/// VISIONOS 0.1's `/player`, answered by a server that replies `status` with `body`.
async fn visionos_answer(status: u16, body: &'static str) -> Result<PlayerResponse, Error> {
    let server = MockServer::start(move |_| (status, body.to_owned()));
    let visionos = Clients::bundled().get("VISIONOS").unwrap().clone();
    assert_eq!(visionos.client_version, "0.1");
    it_against(&server, false).player(&visionos, "vid", None, None, None).await
}

#[tokio::test]
async fn a_refused_visionos_0_1_hands_over_to_1_02() {
    // What 0.1 answers some visitor IDs since 2026-12-11.
    let precondition = include_str!("../../tests/fixtures/player_visionos_precondition_400.json");
    let bot_check = r#"{"playabilityStatus":{"status":"LOGIN_REQUIRED","reason":"Sign in to confirm you're not a bot"}}"#;
    for (status, body) in [(400, precondition), (200, bot_check)] {
        assert!(player_refused(&visionos_answer(status, body).await), "{status} {body}");
    }
    let clients = Clients::bundled();
    let to = crate::stand_in("VISIONOS").and_then(|k| clients.get(k)).expect("in clients.json");
    assert_eq!((to.client_name.as_str(), to.client_version.as_str()), ("VISIONOS", "1.02"));
    assert_eq!(crate::stand_in("TVHTML5_SIMPLY"), None);
}

#[tokio::test]
async fn an_answer_a_rate_limit_or_a_dead_network_keeps_visionos_0_1() {
    let ok =
        r#"{"playabilityStatus":{"status":"OK"},"streamingData":{"expiresInSeconds":"21540"}}"#;
    assert!(!player_refused(&visionos_answer(200, ok).await), "an OK answer");
    assert!(!player_refused(&visionos_answer(429, "{}").await), "a rate limit");
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let down = reqwest::get(format!("http://{closed}/")).await.unwrap_err();
    assert!(!player_refused(&Err(Error::Http(down))), "a network failure");
}

/// An account YouTube never suggests anything to gets the answer everybody else gets; one it
/// answers, or nobody signed in, asks once.
#[tokio::test]
async fn an_account_without_search_suggestions_asks_without_it() {
    const SOME: &str = r#"{"contents":[{"searchSuggestionsSectionRenderer":{"contents":[
        {"searchSuggestionRenderer":{"suggestion":{"runs":[{"text":"a song"}]}}}]}}]}"#;
    let server = MockServer::start(|req| {
        let empty = as_account(req) && req.body.contains("nothing");
        (200, if empty { "{}".into() } else { SOME.into() })
    });
    let it = it_against(&server, true);
    assert_eq!(it.search_suggestions(&web(), "nothing").await.unwrap().queries.len(), 1);
    let sent = server.requests();
    assert_eq!(sent.iter().map(as_account).collect::<Vec<_>>(), [true, false]);
    assert_eq!(it.search_suggestions(&web(), "song").await.unwrap().queries.len(), 1);
    assert_eq!(server.requests().len(), 3);

    let nobody = MockServer::start(|_| (200, "{}".into()));
    let it = it_against(&nobody, false);
    assert!(it.search_suggestions(&web(), "nothing").await.unwrap().queries.is_empty());
    assert_eq!(nobody.requests().len(), 1);
}
