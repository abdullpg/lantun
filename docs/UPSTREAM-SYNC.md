# Syncing with upstream Limusic

Lantun is a fork of `SimoHypers/limusic` (remote `upstream`). The backend and `crates/` came from it;
the UI is Lantun's own ("Panggung") and is rebuilt, not merged. This file says what was taken, what was
left, and how to do the next sync without redoing the thinking.

## Rule

- **Take** the backend (`src-tauri/`, `crates/`), UX and data fixes, and translations.
- **Rebuild** any upstream UI that overlaps a Panggung surface (layout, banners, the player, Settings
  rows), in Lantun's own design, instead of merging its markup.
- **Leave** features that exist to move a person to upstream's app.
- Versions, `productName` and the icon set stay Lantun's (`Cargo.toml`, `tauri.conf.json`, `Cargo.lock`).
- Names are Lantun's: `lantun-app`, `com.lantun.desktop`, `LANTUN_*`, `lantun.sqlite`, `lantun.log`,
  `LantunLoader`. Rename them in anything ported, and run `node scripts/rename-brand.mjs` after taking
  locale files. Limusic's services, and formats that hold existing data (backup format, `limusic:*`
  storage keys, `limusic_*` settings, crypto domain strings), keep the old name.

## Last check: `upstream/dev` `894cf92e` (2.1.0-beta.2 line, checked 2027-01-01)

`crates/` here is split into many files where upstream keeps a few big ones, so fixes are ported by
hand, one by one, with their tests.

Taken: c5a2773b and b64d78d4 (cipher: one load at a time, request limits), 585e7aca (loudness
reference per client), ed6f9b32 (skip during a crossfade swap), dee3fe2e and 19f997f3 (playlist add
heals a stale sign-in; its room-history part does not apply), 5f028ea0 (one saved account per Google
account; matched in Rust because the column is encrypted here), and the fix of upstream issue #1091
(an endless mix is never walked to its last page), written against our UI.

Not needed: 15efd51c (we have no joined-album preload).

Still to look at, engine fixes first:

| Commit | What it fixes |
|---|---|
| 0387fc66 | a refused session keep-alive blocks its own renewal (large change in boot.rs) |
| 4156dffb, 21eb0850 | shuffle of a long playlist: any song first, the last click wins |
| a83b5dfe | karaoke starts over after seeking back |
| ab7c74ae | a late song search renames the playing video |
| fea3fe0f | a linked device shows the wrong place in the song |
| 95cf4e50 | editor: the reading under a word |
| 196869cb | private-session songs stay off scrobbling (only with the private session feature) |
| b0211b2d, 738857b8, a1e35c1b, 4a3ff127 | listen-together timing and member list (tied to the Friends protocol) |
| 54d70b24, cae95067, 8a2ba504 | Linux/macOS: certificates, profile folder permissions, fonts |
| 776d60d8 | Windows: capture of the mini player in OBS |

New upstream features not taken (decide one by one): friends, private session, skipping non-music
parts of videos, lyric translation, Takeout import, chapters, own-library search, rebindable keys.

Open upstream issues worth checking here: #1083 (track notifications stack on Windows), #1064 (right
click on a search result closes the list), #1102 (cursor in theater mode), #1094, #1096, #1098.

## Previous engine sync: `upstream/master` `ca6876eb` (2.0.1, 2026-12-27)

Upstream `master` became the native (GPUI) app: its `ui/` and Tauri shell are gone and the engine moved to
`crates/core`. There is nothing to merge any more, only fixes to carry over by hand. The Tauri line lives on
in `upstream/classic`, which had nothing left to take (move-to-the-new-app prompts, translations, CI).

Taken (bug and security fixes): a95a7418, 6bd48a39, 9f65d588 (crates/innertube); e8d0c436, 4783717e
(crates/player); a607c0ad (crates/listen-protocol and the linked-device filter); d93f6542 (crates/sync-server);
08b2ba12, cd4c9073 (session); b0ee2dd4, d136dfbd, c4ce971b, c39b0104 (streams and PoToken); 3ad6e724,
2896c688 (local files); a8aa7c96 (romanization); 52533114 (Last.fm, its `lastfm.rs` part).

Not yet taken, worth a look next time: shuffle 310685c8 and 5946cd21, queue bulk edits dec47d76, seek bar
and linked phone cc2b0607, lyric file offset 697a75a8, Spotify update a96b80e1 and c67c0736, the
"not offered in your country" message 0d432b68 and b2fcdd17, the window's place 95e2a096.

Left out: everything that is the native app's own (its views, video off screen, equalizer and spectrum,
output device choice), since Lantun has its own of what it wants.

How to carry one over: `git show <commit> -- crates/core/src/<file>`, rewrite the path to the matching file
under `src-tauri/src/` (`youtube/`, `library/`, `services/`, `vocal/`; upstream's `state.rs` is split across
`state/`), and apply with `patch -p1 --fuzz=3`. `crates/core` uses `crate::rt::spawn` where Lantun uses
`tauri::async_runtime::spawn`.

## 2026-12-23, Lantun 2.2.0

Taken: `88488383` (CI only: the macOS karaoke workflow and the retry of dropped Mac jobs).

## Last sync: `v1.6.0-rc.5` plus `c93e3e07` from `upstream/dev` (2026-12-21, Lantun 2.0.0-beta.2)

Taken: lyric drafts as files (`commands.rs` `lyric_draft_*`, `api.ts` `lyricDraft*`, the editor, the
drafts dialog, `lyricsedit.ts`, the draft count in Settings), the backup that no longer carries
`device_link` (#1010, applied by hand to Lantun's own key list, which also holds `groq_api_key`),
translations (`id.json` merged key by key, see below).

Left out, on purpose, all from upstream's "try the new Limusic" flow (D119):

| Piece | Why |
|---|---|
| `src-tauri/src/native.rs`, `native_offer`, `try_native`, the `dirs` dependency | It downloads and installs upstream's native app in place of this one |
| `native::hand_over()` at the top of `run()` | It reads `native_front` from the profile and starts the other app instead. Lantun shares the profile folder (`com.limusic.desktop`) with Limusic, so a person who once pressed Try it there would have their Lantun launches handed to it |
| The banner in `+layout.svelte`, the Settings row, `native.svelte.ts`, the `api.ts` wrappers | The banner sits at `bottom-24`, above a player bar that Panggung no longer has, and promotes the other app |
| `try_native.*` strings | Still in the locale files (upstream owns those catalogues); unused here |

## Next sync

1. Commit your own work first, then `git fetch upstream` and `git merge --no-commit --no-ff <tag>`.
2. Expect conflicts in `Cargo.toml`, `Cargo.lock` (version lines only), `src-tauri/tauri.conf.json`
   (keep `productName`, `mainBinaryName`, version) and `ui/src/lib/locales/id.json`. Resolve the
   versions by taking Lantun's side.
3. `id.json` (and any locale Lantun edits) merges badly by hunk: do a three-way merge by key against the
   merge base. Where both sides changed a key, Lantun's wins (it carries the brand name); where only
   upstream did, upstream's wins.
4. Read every hunk that merged cleanly in a file Lantun also changed (`commands.rs`, `lib.rs`,
   `+layout.svelte`, `SettingsDialog.svelte`): a clean merge can still wire in a feature Lantun left out.
5. `pnpm --dir ui check`, `pnpm --dir ui test`, and `cargo check -p limusic-app` (use another
   `CARGO_TARGET_DIR` while `cargo tauri dev` holds the project's).

Upstream `crates/` had no commits between 1.6.0-rc.4 and 1.6.0-rc.5 or on `dev` after it: the crates
(`innertube`, `player`, `karaoke`, `listen-protocol`) are current with upstream.
