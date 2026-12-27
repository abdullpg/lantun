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

## Last engine sync: `upstream/master` `ca6876eb` (2.0.1, 2026-12-27)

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
