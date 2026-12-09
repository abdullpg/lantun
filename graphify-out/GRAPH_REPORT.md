# Graph Report - limusic-master  (2026-12-09)

## Corpus Check
- Large corpus: 730 files · ~1,075,891 words. Semantic extraction will be expensive (many Claude tokens). Consider running on a subfolder.

## Summary
- 11475 nodes · 28271 edges · 323 communities (305 shown, 18 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 972 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- UI Ikon dan Halaman Utama
- Komponen UI (bits-ui)
- Dependensi Tauri dan Tema
- Klien API dan Tipe Data
- Halaman Album Artis Playlist
- Beranda dan Kontrol Putar
- Pustaka Lokal dan Model
- Kontrol Transport dan Mini Player
- Editor Lirik dan Review
- Akun dan Sesi
- Admin Akun Lirik
- Backend Lirik Limusic
- Antrean dan Hashing
- Impor Playlist
- Audio Player Rust
- Equalizer
- Transport Innertube dan Tes
- Parser Lirik
- Endpoint Komentar dan Tes
- Backup dan Unduhan
- Community 20
- Community 21
- Community 22
- Community 23
- Community 24
- Community 25
- Community 26
- Community 27
- Community 28
- Community 29
- Community 30
- Community 31
- Community 32
- Community 33
- Community 34
- Community 35
- Community 36
- Community 37
- Community 38
- Community 39
- Community 40
- Community 41
- Community 42
- Community 43
- Community 44
- Community 45
- Community 46
- Community 47
- Community 48
- Community 49
- Community 50
- Community 51
- Community 52
- Community 53
- Community 54
- Community 55
- Community 56
- Community 57
- Community 58
- Community 59
- Community 60
- Community 61
- Community 62
- Community 63
- Community 64
- Community 65
- Community 66
- Community 67
- Community 68
- Community 69
- Community 70
- Community 71
- Community 72
- Community 73
- Community 74
- Community 75
- Community 76
- Community 77
- Community 78
- Community 79
- Community 80
- Community 81
- Community 82
- Community 83
- Community 84
- Community 85
- Community 86
- Community 87
- Community 88
- Community 89
- Community 90
- Community 91
- Community 92
- Community 93
- Community 94
- Community 95
- Community 96
- Community 97
- Community 98
- Community 99
- Community 100
- Community 101
- Community 102
- Community 103
- Community 104
- Community 105
- Community 106
- Community 107
- Community 108
- Community 109
- Community 110
- Community 111
- Community 112
- Community 113
- Community 114
- Community 115
- Community 116
- Community 117
- Community 118
- Community 119
- Community 120
- Community 121
- Community 122
- Community 123
- Community 124
- Community 125
- Community 126
- Community 127
- Community 128
- Community 129
- Community 130
- Community 131
- Community 132
- Community 133
- Community 134
- Community 135
- Community 136
- Community 137
- Community 138
- Community 139
- Community 140
- Community 141
- Community 142
- Community 143
- Community 144
- Community 145
- Community 146
- Community 147
- Community 148
- Community 149
- Community 150
- Community 151
- Community 152
- Community 153
- Community 154
- Community 155
- Community 156
- Community 157
- Community 158
- Community 159
- Community 160
- Community 161
- Community 162
- Community 163
- Community 164
- Community 165
- Community 166
- Community 167
- Community 168
- Community 169
- Community 170
- Community 171
- Community 172
- Community 173
- Community 174
- Community 175
- Community 176
- Community 177
- Community 178
- Community 179
- Community 180
- Community 181
- Community 182
- Community 183
- Community 184
- Community 185
- Community 186
- Community 187
- Community 188
- Community 189
- Community 190
- Community 191
- Community 192
- Community 193
- Community 194
- Community 195
- Community 196
- Community 197
- Community 198
- Community 199
- Community 200
- Community 201
- Community 202
- Community 203
- Community 204
- Community 205
- Community 206
- Community 207
- Community 208
- Community 209
- Community 210
- Community 211
- Community 212
- Community 213
- Community 214
- Community 215
- Community 216
- Community 217
- Community 218
- Community 219
- Community 220
- Community 221
- Community 222
- Community 223
- Community 224
- Community 225
- Community 226
- Community 227
- Community 228
- Community 229
- Community 230
- Community 231
- Community 232
- Community 233
- Community 234
- Community 235
- Community 236
- Community 237
- Community 238
- Community 239
- Community 240
- Community 241
- Community 242
- Community 243
- Community 244
- Community 245
- Community 246
- Community 247
- Community 248
- Community 249
- Community 250
- Community 251
- Community 252
- Community 253
- Community 254
- Community 255
- Community 256
- Community 257
- Community 258
- Community 259
- Community 260
- Community 261
- Community 262
- Community 263
- Community 264
- Community 265
- Community 266
- Community 267
- Community 268
- Community 269
- Community 270
- Community 271
- Community 272
- Community 273
- Community 274
- Community 275
- Community 276
- Community 278
- Community 279
- Community 280
- Community 281
- Community 282
- Community 283
- Community 284
- Community 285
- Community 286
- Community 287
- Community 288
- Community 289
- Community 290
- Community 291
- Community 292
- Community 293
- Community 294
- Community 295
- Community 296
- Community 297
- Community 298
- Community 299
- Community 300
- Community 301
- Community 302
- Community 303
- Community 304
- Community 305
- Community 306
- Community 307
- Community 308
- Community 309
- Community 311
- Community 314
- Community 315
- Community 316
- Community 317
- Community 318
- Community 319

## God Nodes (most connected - your core abstractions)
1. `AppState` - 403 edges
2. `t()` - 327 edges
3. `Db` - 206 edges
4. `St` - 204 edges
5. `svelte` - 125 edges
6. `@hugeicons/svelte` - 116 edges
7. `YouTubeClient` - 95 edges
8. `initApp()` - 84 edges
9. `cn()` - 84 edges
10. `InnerTube` - 78 edges

## Surprising Connections (you probably didn't know these)
- `every_action_and_write_accepts_either_shape_and_handles_a_missing_status()` --references--> `label`  [INFERRED]
  crates/innertube/src/endpoints.rs → .github/ISSUE_TEMPLATE/bug_report.yml
- `library_toggle()` --references--> `icon`  [INFERRED]
  crates/innertube/src/models/metadata.rs → src-tauri/tauri.conf.json
- `before_youtube()` --references--> `check`  [INFERRED]
  src-tauri/src/import.rs → ui/package.json
- `Desktop playlist page with sidebar library` --conceptually_related_to--> `Limusic GitHub banner (crimson, lime logo, desktop mockup)`  [AMBIGUOUS]
  website/src/assets/screen-playlist.webp → assets/docs/limusic-github-image.png
- `Website Open Graph image (same as social preview)` --semantically_similar_to--> `Limusic social preview (crimson, lime slice, laptop mockup)`  [INFERRED] [semantically similar]
  website/public/og.png → assets/docs/limusic-social-preview.png

## Import Cycles
- 1-file cycle: `src-tauri/src/state.rs -> src-tauri/src/state.rs`
- 1-file cycle: `src-tauri/src/orchestrator.rs -> src-tauri/src/orchestrator.rs`
- 1-file cycle: `src-tauri/src/lib.rs -> src-tauri/src/lib.rs`
- 1-file cycle: `crates/innertube/src/rustypipe_fallback.rs -> crates/innertube/src/rustypipe_fallback.rs`
- 1-file cycle: `src-tauri/src/tray.rs -> src-tauri/src/tray.rs`
- 1-file cycle: `crates/player/src/lib.rs -> crates/player/src/lib.rs`
- 1-file cycle: `crates/karaoke/src/runtime.rs -> crates/karaoke/src/runtime.rs`
- 1-file cycle: `src-tauri/src/autopause.rs -> src-tauri/src/autopause.rs`
- 1-file cycle: `src-tauri/src/http.rs -> src-tauri/src/http.rs`
- 1-file cycle: `src-tauri/src/playcache.rs -> src-tauri/src/playcache.rs`
- 1-file cycle: `src-tauri/src/webhealth.rs -> src-tauri/src/webhealth.rs`
- 1-file cycle: `src-tauri/src/mini.rs -> src-tauri/src/mini.rs`
- 1-file cycle: `src-tauri/src/spectrum.rs -> src-tauri/src/spectrum.rs`
- 2-file cycle: `crates/innertube/src/clients.rs -> crates/innertube/src/lib.rs -> crates/innertube/src/clients.rs`
- 2-file cycle: `crates/innertube/src/blocklist.rs -> crates/innertube/src/lib.rs -> crates/innertube/src/blocklist.rs`
- 2-file cycle: `crates/innertube/src/lib.rs -> crates/innertube/src/transport.rs -> crates/innertube/src/lib.rs`
- 2-file cycle: `crates/innertube/src/comments_session.rs -> crates/innertube/src/lib.rs -> crates/innertube/src/comments_session.rs`
- 2-file cycle: `crates/player/src/lib.rs -> crates/player/src/rack.rs -> crates/player/src/lib.rs`
- 2-file cycle: `crates/player/src/lib.rs -> crates/player/src/video.rs -> crates/player/src/lib.rs`
- 2-file cycle: `crates/player/src/apo.rs -> crates/player/src/lib.rs -> crates/player/src/apo.rs`

## Hyperedges (group relationships)
- **UI performance rules and history** — docs_ui_performance_effect_pricing, docs_ui_perf_complaints_why_hard, docs_superpowers_specs_2026_12_07_motion_liner_lyrics_jank [INFERRED 0.75]
- **Lyrics search feature (spec, plan, FTS table)** — docs_superpowers_specs_2026_12_06_cari_lirik_design_fts5_choice, docs_superpowers_plans_2026_12_06_cari_lirik_plan, docs_superpowers_plans_2026_12_06_cari_lirik_lyrics_fts [EXTRACTED 1.00]
- **Desktop app screenshots used on website** — website_src_assets_screen_album, website_src_assets_screen_listen_together, website_src_assets_screen_lyrics, website_src_assets_screen_mini, website_src_assets_screen_playlist, website_src_assets_screen_video [INFERRED 0.85]
- **Android app screenshots** — website_src_assets_android_home, website_src_assets_android_lyrics, website_src_assets_android_player [INFERRED 0.85]
- **Brand and social preview images** — assets_docs_limusic_github_image, assets_docs_limusic_social_preview, website_public_og, website_src_assets_logo [INFERRED 0.85]

## Communities (323 total, 18 thin omitted)

### Community 0 - "UI Ikon dan Halaman Utama"
Cohesion: 0.01
Nodes (223): @hugeicons/svelte, addToQueue(), AlbumPage, ArtistRun, getGoogleAccounts(), HistoryGroup, HomeSection, isDownloaded() (+215 more)

### Community 1 - "Komponen UI (bits-ui)"
Cohesion: 0.02
Nodes (131): bits-ui, svelte, tailwind-variants, empty, focused, onkeydown(), open, reducedMotion (+123 more)

### Community 2 - "Dependensi Tauri dan Tema"
Cohesion: 0.01
Nodes (189): mode-watcher, @tauri-apps/api, @tauri-apps/plugin-clipboard-manager, @tauri-apps/plugin-dialog, @tauri-apps/plugin-process, @tauri-apps/plugin-updater, dependencies, mode-watcher@^1.1.0 (+181 more)

### Community 3 - "Klien API dan Tipe Data"
Cohesion: 0.01
Nodes (190): AccountIdentity, ArtistCarousel, AutoEqEntry, BackupCounts, BackupManifest, BackupRestored, BlockedArtist, cancelDownload() (+182 more)

### Community 4 - "Halaman Album Artis Playlist"
Cohesion: 0.02
Nodes (163): ArtistPage, BrowseItem, downloadTracks(), getAlbum(), getPlaylist(), ON_REPEAT_ID, PlaylistPage, SearchSuggestions (+155 more)

### Community 5 - "Beranda dan Kontrol Putar"
Cohesion: 0.02
Nodes (164): getHome(), getHomeMore(), getLiveNow(), HomeChip, HomePage, setAlbumSaved(), setShuffle(), topArtists() (+156 more)

### Community 6 - "Pustaka Lokal dan Model"
Cohesion: 0.02
Nodes (159): add_local_folder(), add_to_queue(), ALBUM_MOVED_PREFIX, back_to_previous(), BETA_MANIFEST, block_artist(), BOOLEAN_UI_SETTINGS, BUTTON_LAYOUT (+151 more)

### Community 7 - "Kontrol Transport dan Mini Player"
Cohesion: 0.02
Nodes (144): DISCORD_URL, nextTrack(), prevTrack(), quitApp(), setMiniCompact(), setRepeat(), setVolume(), togglePause() (+136 more)

### Community 8 - "Editor Lirik dan Review"
Cohesion: 0.02
Nodes (134): limusicLiveRevision(), limusicMyRejection(), limusicReview(), limusicReviewRevision(), limusicSubmit(), lyricsEditorStart(), setCrossfadeHold(), setPlaybackParams() (+126 more)

### Community 9 - "Akun dan Sesi"
Cohesion: 0.02
Nodes (122): me, sameAccount(), Account, addLocalFolder(), karaokeDeviceSet(), karaokeModelCancel(), karaokeModelDownload(), KaraokeModelId (+114 more)

### Community 10 - "Admin Akun Lirik"
Cohesion: 0.02
Nodes (114): limusicAdminAccounts(), limusicAdminUpdate(), limusicCancel(), limusicNotes(), limusicNotesSeen(), limusicProviders(), limusicRename(), limusicSignIn() (+106 more)

### Community 11 - "Backend Lirik Limusic"
Cohesion: 0.05
Nodes (122): limusic_cancel(), limusic_notes(), limusic_providers(), limusic_review_claim(), limusic_review_queue(), limusic_review_revision(), limusic_submit(), client() (+114 more)

### Community 12 - "Antrean dan Hashing"
Cohesion: 0.03
Nodes (116): shareable_id(), a_cached_url_must_outlive_the_track_it_is_replayed_for(), a_crossfade_flip_forgets_the_primed_track(), a_guest_row_is_counted_as_the_guest_sees_it(), a_later_playlist_page_takes_over_its_own_suggestions(), a_play_counts_halfway_in_or_at_thirty_seconds(), a_playlist_twin_replaces_the_bare_one_from_either_side(), a_replaced_queue_comes_back_where_it_was_left() (+108 more)

### Community 13 - "Impor Playlist"
Cohesion: 0.03
Nodes (117): importCancel(), importCreate(), importPick(), importReadFile(), importReadLink(), importReadPath(), importResolve(), importRows() (+109 more)

### Community 14 - "Audio Player Rust"
Cohesion: 0.04
Nodes (77): AudioConfig, AudioQuality, Auto, High, Low, AudioTrack, BaseUrl, ContentPlaybackContext (+69 more)

### Community 15 - "Equalizer"
Cohesion: 0.02
Nodes (86): autoeqIndex(), playIndex(), {
		eq,
		selected = $bindable(),
		onEdit,
		onAdd,
		onRemove
	}, FREQ, Q, SCALE, TYPES, applied (+78 more)

### Community 16 - "Transport Innertube dan Tes"
Cohesion: 0.04
Nodes (61): a_404_is_not_found_and_other_failures_are_not(), a_heal_running_past_the_timeout_is_waited_out(), a_heal_that_did_not_help_is_not_repeated(), a_heal_that_re_minted_nothing_still_releases_the_waiter(), a_heal_that_starts_and_ends_between_polls_still_releases_the_waiter(), a_refusal_through_post_no_heal_never_wakes_the_healer(), a_rotated_cookie_replaces_the_stored_one(), a_write_is_sent_once_and_a_lost_answer_is_uncertain() (+53 more)

### Community 17 - "Parser Lirik"
Cohesion: 0.03
Nodes (100): lyricsParse(), playbackClock(), Singers, artistNames(), autoSplit(), buildLines(), buildSingers(), canon() (+92 more)

### Community 18 - "Endpoint Komentar dan Tes"
Cohesion: 0.05
Nodes (81): a_comment_action_posts_the_token_and_checks_the_answer(), a_delete_answer_without_a_status_is_accepted(), a_delete_succeeds_on_a_404_and_is_never_uncertain(), a_hostile_command_path_sends_nothing(), a_lost_answer_to_a_post_is_uncertain_and_never_resent(), a_post_for_another_track_sends_nothing(), a_redirected_watch_url_names_its_twin(), a_refusal_on_both_sides_is_a_plain_error_not_a_session_one() (+73 more)

### Community 19 - "Backup dan Unduhan"
Cohesion: 0.03
Nodes (88): backupExport(), backupLive(), backupManifest(), backupRestore(), downloadTrack(), getPlaylistInviteLink(), getPlaylistSuggestions(), removeDownload() (+80 more)

### Community 20 - "Community 20"
Cohesion: 0.03
Nodes (92): limusicLiveLyrics(), limusicMe(), LimusicQueue, LimusicQueueItem, limusicReviewClaim(), limusicReviewQueue(), lyricsRomanize(), lyricsWordReadings() (+84 more)

### Community 21 - "Community 21"
Cohesion: 0.05
Nodes (101): text_or_runs(), a_colon_in_a_name_is_not_a_duration(), a_duration_only_subtitle_has_no_artist(), a_linked_album_beats_a_localized_play_count(), a_localized_play_count_is_still_a_play_count(), a_localized_type_label_is_not_an_artist(), a_playlist_pairs_each_song_with_the_video_it_holds(), a_row_carries_the_contributor_who_added_it() (+93 more)

### Community 22 - "Community 22"
Cohesion: 0.04
Nodes (18): RemoteView, prefix(), AppState, auth_selection_pending(), identity_selection_key(), identity_snapshot(), Listen, persisted_choice() (+10 more)

### Community 23 - "Community 23"
Cohesion: 0.03
Nodes (92): blockArtist(), editPlaylistDetails(), getArtist(), getArtistAppearsOn(), getBrowseGrid(), getHistory(), searchCards(), subscribe() (+84 more)

### Community 24 - "Community 24"
Cohesion: 0.06
Nodes (65): a_device_that_isnt_playing_cant_change_the_room(), a_link_room_outlives_its_devices_until_the_ttl(), a_player_that_drops_freezes_the_position(), an_empty_token_reconnect_cant_reach_a_link_device(), caps_count_link_rooms_apart(), claim(), CODE_ALPHABET, Conn (+57 more)

### Community 25 - "Community 25"
Cohesion: 0.07
Nodes (11): YouTubeClient, Value, add_video_action(), added_handles(), custom_thumbnail_key(), duplicate_add_is_rejected(), edit_rejection(), edited_thumbnail() (+3 more)

### Community 26 - "Community 26"
Cohesion: 0.03
Nodes (15): a_song_owed_to_the_cache_survives_failures_until_the_limit(), AudioCacheRow, auth_identity_projections_are_updated_and_cleared_together(), Db, .PROTECTED_SETTINGS, DownloadRow, ImportMatch, local_playlist_track_reordering() (+7 more)

### Community 27 - "Community 27"
Cohesion: 0.03
Nodes (87): getPlayCounts(), getPlaylistMore(), importSetAuto(), importSource(), loadMyPlays(), lastPlaylistAdd, lastPlaylistRemove, anchor (+79 more)

### Community 28 - "Community 28"
Cohesion: 0.06
Nodes (84): a_facepile_that_opens_the_collaborate_panel_marks_the_playlist_collaborative(), a_headerless_podcast_playlist_points_at_its_show_page(), album_playlist_id(), album_tracks_inherit_the_header_artist_only_when_they_have_none(), album_video_flags(), album_video_flags_align_with_parsed_items(), AlbumPage, an_album_page_stamps_its_title_over_a_localized_play_count() (+76 more)

### Community 29 - "Community 29"
Cohesion: 0.05
Nodes (70): getRecap(), KEY, cache, fmt(), hourName(), long(), movedLine(), nf() (+62 more)

### Community 30 - "Community 30"
Cohesion: 0.03
Nodes (83): theaterFullscreen(), hold(), wipe(), album, albumId, arrive(), attempt, bare (+75 more)

### Community 31 - "Community 31"
Cohesion: 0.08
Nodes (35): a_live_file_ignores_start_and_seeks_the_next_one_does_not(), a_refused_spectrum_leaves_playback_alone(), cold_gain_updates_skip_filter_probes(), crossfade_does_not_wait_for_effect_updates(), eq_parameters_retune_live(), Error, InvalidParams, NoPitchFilter (+27 more)

### Community 32 - "Community 32"
Cohesion: 0.04
Nodes (80): allowFontFile(), getMatugenTheme(), onMatugenThemeChanged(), startMatugenWatcher(), stopMatugenWatcher(), accentNow, ACCENTS, chooseFont() (+72 more)

### Community 33 - "Community 33"
Cohesion: 0.03
Nodes (72): clearQueued(), getMoodArt(), getMoods(), Mood, MoodSection, playPlaylist(), SearchResults, play() (+64 more)

### Community 34 - "Community 34"
Cohesion: 0.05
Nodes (51): a_cached_stream_round_trips_its_client(), a_listen_grows_and_clears(), a_v0_4_11_database_upgrades_cleanly(), a_v0_5_12_database_upgrades_cleanly(), a_v0_8_1_database_upgrades_cleanly(), assert_upgrades_cleanly(), audio_cache_clear_forgets_every_row_and_returns_every_path(), audio_cache_eviction_is_a_no_op_under_the_limit() (+43 more)

### Community 35 - "Community 35"
Cohesion: 0.07
Nodes (20): shareable(), is_local_song(), adopt_twin(), adopt_year(), drop_duplicates(), Fill, Playing, Queued (+12 more)

### Community 36 - "Community 36"
Cohesion: 0.04
Nodes (26): premultiplied_bgra(), attach(), Bar, button(), BUTTON_CREATED, buttons(), Glyph, icon_from_bgra() (+18 more)

### Community 37 - "Community 37"
Cohesion: 0.05
Nodes (72): best_by_duration_skips_remixes_and_wrong_cuts(), decode_xml_entities(), duration_str_secs(), elrc_keeps_non_ascii_text_intact(), FILE_MAX_BYTES, FLAKY_MISS_SECS, genius_block_text(), genius_clean() (+64 more)

### Community 38 - "Community 38"
Cohesion: 0.04
Nodes (65): chooseLyricsSource(), getLyrics(), LimusicLyricState, limusicLyricState(), limusicReport(), LimusicReportReason, LimusicSubmitted, limusicVote() (+57 more)

### Community 39 - "Community 39"
Cohesion: 0.05
Nodes (50): db_err(), GONE, PLAYLIST_INDEX_MAX_PAGES, rate(), reset_global_hotkeys(), set_global_hotkeys(), write_rating(), action_from_args() (+42 more)

### Community 40 - "Community 40"
Cohesion: 0.08
Nodes (65): a_replies_page_offers_edit_and_delete_on_the_viewers_own_replies_only(), a_reply_with_the_same_toolbar_payloads_gets_the_same_state(), a_thread_without_its_entity_is_skipped(), a_written_comment_is_the_answers_thread_when_it_carries_one(), a_written_comment_takes_edit_and_delete_from_its_surface_in_the_answer(), ALL_VOTES, an_answer_without_the_comment_gives_none(), an_appended_page_has_threads_and_a_further_token_but_no_header() (+57 more)

### Community 41 - "Community 41"
Cohesion: 0.04
Nodes (60): clearListeningHistory(), config, data, hourFmt, { hours }, ICONS, percent, secs (+52 more)

### Community 42 - "Community 42"
Cohesion: 0.05
Nodes (55): a_playlist_brings_its_options_a_file_none(), af_chain(), afir_normalization_probes_options_in_compatibility_order(), apply_filters(), AudioFilters, band_levels_map_astats_decibels(), choose_afir_normalization(), crossfade_timing_and_equal_power() (+47 more)

### Community 43 - "Community 43"
Cohesion: 0.08
Nodes (15): PrepareRequest, register(), has_proxy(), a_load_forgets_what_was_primed_behind_the_old_track(), a_load_in_flight_is_marked_until_it_ends(), a_superseded_load_leaves_the_newer_mark(), karaoke_prepare_request(), karaoke_slot_info() (+7 more)

### Community 44 - "Community 44"
Cohesion: 0.06
Nodes (63): column(), csv_exports(), data_export(), Embed, EMBED_ALBUM, embed_album_and_track(), embed(), embed_list() (+55 more)

### Community 45 - "Community 45"
Cohesion: 0.05
Nodes (67): autoeqApply(), deleteEqPreset(), exportEqApo(), exportEqPresets(), getRack(), importEqApo(), importEqPresets(), listEqPresets() (+59 more)

### Community 46 - "Community 46"
Cohesion: 0.06
Nodes (47): a_missing_runtime_is_not_installed(), a_relative_path_is_refused_before_ort_is_touched(), a_tampered_runtime_is_refused_before_anything_loads(), check_directml_module(), check_loaded_vc(), check_vc(), from_env(), init_from() (+39 more)

### Community 47 - "Community 47"
Cohesion: 0.07
Nodes (31): a_downloaded_track_crosses_without_its_local_thumbnail_path(), apply_playback(), device_ids_are_uuids(), Inner, keep_linkable(), LinkCommand, Changed, HostLost (+23 more)

### Community 48 - "Community 48"
Cohesion: 0.07
Nodes (38): BASE_URL, ModelId, .ALL, Balanced, Best, .DEFAULT, Light, ModelSpec (+30 more)

### Community 49 - "Community 49"
Cohesion: 0.09
Nodes (44): a_cut_connection_resumes_where_it_stopped(), a_host_off_the_list_is_never_contacted(), a_server_that_ignores_ranges_starts_over(), a_stalled_download_times_out_and_keeps_its_part(), a_whole_download_is_verified_and_moved_into_place(), a_wrong_file_is_refused_and_removed(), body(), Cancel (+36 more)

### Community 50 - "Community 50"
Cohesion: 0.06
Nodes (23): backoff_delay(), Inner, Join, Approve, Ask, Known, LtSession, scrub_local_thumbnail() (+15 more)

### Community 51 - "Community 51"
Cohesion: 0.05
Nodes (58): Reverb, activeBuiltin, activeSaved, base, BUILTIN_ICONS, closeNaming(), commit(), deletePreset() (+50 more)

### Community 52 - "Community 52"
Cohesion: 0.09
Nodes (53): a_reply_needs_a_dialog_with_a_reply_button(), a_reply_needs_createreplyparams_and_takes_its_path_from_the_response_or_the_constant(), a_replys_edit_is_matched_by_its_own_dialog_structure(), action_token(), an_edit_without_a_usable_path_falls_back_to_the_constant_and_a_hostile_one_is_not_used(), anything_that_does_not_match_the_structure_offers_nothing(), button_command(), COMMENT_CREATE_PATH (+45 more)

### Community 53 - "Community 53"
Cohesion: 0.07
Nodes (15): unregister_growing(), Ctx, IDLE_UNLOAD, KaraokeEngine, KaraokeStream, KaraokeStream<'a>, locked(), StreamEntry (+7 more)

### Community 54 - "Community 54"
Cohesion: 0.10
Nodes (33): a_comment_takes_one_action_at_a_time_and_a_failure_changes_nothing(), a_comment_that_is_gone_is_forgotten_whatever_was_in_flight(), a_page_read_before_a_clear_is_not_remembered(), a_reload_does_not_clobber_a_comment_mid_action(), a_write_holds_its_comment_busy_and_a_delete_forgets_it(), account(), action_tokens_are_only_usable_by_the_identity_they_were_issued_to(), ActionError (+25 more)

### Community 55 - "Community 55"
Cohesion: 0.05
Nodes (28): main(), cpu_threads_for_percent(), CreateDxgiFactory1, D3d12CreateDevice, DEFAULT_CPU_PERCENT, describe(), DevicePref, Auto (+20 more)

### Community 56 - "Community 56"
Cohesion: 0.08
Nodes (50): a_copy_without_credentials_holds_no_secret(), a_file_from_a_later_release_is_refused(), a_full_file_round_trips(), a_hand_edited_section_cannot_write_another_sections_rows(), a_section_the_file_lacks_is_refused(), a_settings_restore_leaves_every_other_row_alone(), AccountRow, accounts() (+42 more)

### Community 57 - "Community 57"
Cohesion: 0.07
Nodes (23): main(), CACHE_EXT, Pcm, read_cached(), test_cache_codec_peak_normalization(), test_cache_codec_roundtrip(), write_cached(), read_flac() (+15 more)

### Community 58 - "Community 58"
Cohesion: 0.06
Nodes (37): autostart_entry_lost(), AUTOSTARTED, backward_jump_emits_immediately(), close_hides(), close_hides_unless_explicitly_disabled(), dispatch_open_links(), fatal(), features_off() (+29 more)

### Community 59 - "Community 59"
Cohesion: 0.06
Nodes (46): EqPreset, Rack, RackModule, fitBands(), sameEq(), adding, dragging, missing (+38 more)

### Community 60 - "Community 60"
Cohesion: 0.05
Nodes (42): SongItem, a, afterBackfill, ambiguous, b, backward, beforeBackfill, beforeKeys (+34 more)

### Community 61 - "Community 61"
Cohesion: 0.06
Nodes (45): a_taken_down_album_is_found_by_its_title_and_artist(), album_card(), BetaUpdate, check_beta_update(), custom_cover(), get_account(), get_account_identities(), get_album() (+37 more)

### Community 62 - "Community 62"
Cohesion: 0.06
Nodes (40): listeningStats(), recapHourSongs(), recapSongDays(), TopSong, createData(), markFailed(), load(), songGrid (+32 more)

### Community 63 - "Community 63"
Cohesion: 0.06
Nodes (46): bandsDb(), at(), bass, p, send, sent, state(), FLOOR_DBFS (+38 more)

### Community 64 - "Community 64"
Cohesion: 0.07
Nodes (31): stop_matugen_watcher(), follows_writes_behind_a_symlink(), path(), read(), start(), stop(), THEME_PATH, watch() (+23 more)

### Community 65 - "Community 65"
Cohesion: 0.07
Nodes (25): has_path_structure(), sanitize_error(), test_sanitize_error(), coreml_provider(), COREML_STATIC_SHAPES, Device, CoreMl, Cpu (+17 more)

### Community 66 - "Community 66"
Cohesion: 0.04
Nodes (45): activeIndex, activeKey, activeLines, animateSynced, ask(), browsing, canResize, canRomanize (+37 more)

### Community 67 - "Community 67"
Cohesion: 0.06
Nodes (44): client_line(), Playback, DEVICE, device_link_lines(), guest_control_lines(), link_status_roundtrips(), LinkItem, LinkStatus (+36 more)

### Community 68 - "Community 68"
Cohesion: 0.04
Nodes (44): lastfmPreview(), lastfmProfile(), listenbrainzProfile(), ScrobblePreview, ScrobbleTrack, at, draft, EDIT_ORDER (+36 more)

### Community 69 - "Community 69"
Cohesion: 0.09
Nodes (45): Entry, HANDLE, Load, Period, Profile, songsOf(), useApi(), Work (+37 more)

### Community 70 - "Community 70"
Cohesion: 0.07
Nodes (21): download_model(), install_runtime(), MODEL_HOSTS, coreml_matches_the_cpu(), pearson_correlation(), relative_l2_error(), ScratchGuard, SimpleLcg (+13 more)

### Community 71 - "Community 71"
Cohesion: 0.06
Nodes (46): concurrency, cancel-in-progress, group, MPV_DEV_SHA256, MPV_DEV_URL, MPV_DIR, STATIC_VCRUNTIME, jobs (+38 more)

### Community 72 - "Community 72"
Cohesion: 0.05
Nodes (39): bgCount, edge, grabbing, head, held, lanes, loopAt, minWidth (+31 more)

### Community 73 - "Community 73"
Cohesion: 0.08
Nodes (18): available(), AVAILABLE, HANDLE, handle_menu(), icon_pixmap(), init(), LAST_VISIBLE, LimusicTray (+10 more)

### Community 74 - "Community 74"
Cohesion: 0.05
Nodes (12): create(), KINDS, set_playing(), STATE, CHILD, GRAB_MAX_W, install(), LAST (+4 more)

### Community 75 - "Community 75"
Cohesion: 0.06
Nodes (41): allow_font_file(), app_icon_path(), autoeq_apply(), backup_export(), can_self_update(), close_mini(), copy_recap_card(), diagnostics() (+33 more)

### Community 76 - "Community 76"
Cohesion: 0.06
Nodes (45): clsx, @fontsource-variable/dm-sans, @fontsource-variable/google-sans, @fontsource-variable/montserrat, @fontsource-variable/outfit, @internationalized/date, shadcn-svelte, svelte-check (+37 more)

### Community 77 - "Community 77"
Cohesion: 0.06
Nodes (34): layerchart, layerchart@^2.8.0, {
		bars,
		monthly,
		peak
	}, byKey, config, context, spansYears, step (+26 more)

### Community 78 - "Community 78"
Cohesion: 0.08
Nodes (36): app_root(), clk_tck(), count_fds(), descendants_are_found_within_four_hops(), descends_from(), EPOCH, fd_kind(), fd_kinds_drop_numbers_and_inodes() (+28 more)

### Community 79 - "Community 79"
Cohesion: 0.06
Nodes (40): createPlaylist(), isLocalId(), isLocalPlaylist(), add(), anywayAdds, box, chosen, close() (+32 more)

### Community 80 - "Community 80"
Cohesion: 0.08
Nodes (35): ListeningStats, TopArtist, RecapCard, RecapData, byArtist(), kindOf(), BURST, CONFETTI (+27 more)

### Community 81 - "Community 81"
Cohesion: 0.07
Nodes (27): band(), clamp(), EqBand, EqConfig, EqMode, Graphic10, Graphic15, Graphic31 (+19 more)

### Community 82 - "Community 82"
Cohesion: 0.06
Nodes (37): import_source(), apply(), AUTO_EVERY, between(), BOT_CHECK_AT, bot_checks(), BREAK_EVERY, BREAK_MS (+29 more)

### Community 83 - "Community 83"
Cohesion: 0.12
Nodes (39): import_create(), add_all(), alive(), Answer, apply_account(), apply_local(), before_youtube(), budget() (+31 more)

### Community 84 - "Community 84"
Cohesion: 0.14
Nodes (43): ask(), best_by_duration(), better(), editor_source(), from_parsed(), from_parsed_derives_synced_from_the_lines(), genius_get(), genius_search_url() (+35 more)

### Community 85 - "Community 85"
Cohesion: 0.06
Nodes (27): ambient_frame(), ambient_wanted(), available(), AVAILABLE, EPOCH, FRAMES, GetProc, GL_COLOR_ATTACHMENT0 (+19 more)

### Community 86 - "Community 86"
Cohesion: 0.11
Nodes (40): ArchiveKind, Tgz, Zip, ZipRange, current(), extract_archive_entry(), extract_part(), extract_remote_zip() (+32 more)

### Community 87 - "Community 87"
Cohesion: 0.08
Nodes (31): level01(), { active }, kick(), paint(), peaks, raw, s, tick() (+23 more)

### Community 88 - "Community 88"
Cohesion: 0.08
Nodes (35): a_local_song_offers_no_album_to_go_to(), a_missing_file_is_not_playable(), a_scan_reports_what_left_the_disk(), add_folder(), ALBUM_PREFIX, allow_covers(), allow_music_paths(), ARTIST_PREFIX (+27 more)

### Community 89 - "Community 89"
Cohesion: 0.08
Nodes (21): build_slots(), DesiredSet, .MAX_DESIRED, MAX_TRACK_SECS, RETRY_DELAYS, RetryState, Active, Exhausted (+13 more)

### Community 90 - "Community 90"
Cohesion: 0.09
Nodes (35): a_lyric_goes_to_the_destination_for_its_language_unless_already_there(), a_short_or_ambiguous_lyric_guesses_nothing(), a_slow_translation_never_undoes_a_source_picked_meanwhile(), adopt_translations(), an_answer_with_the_wrong_number_of_lines_is_refused(), an_indonesian_lyric_with_few_function_words_is_still_indonesian(), chunks(), chunks_keep_every_line_in_order_under_the_size() (+27 more)

### Community 91 - "Community 91"
Cohesion: 0.09
Nodes (38): Android(), ANDROID_FEATURES, App(), Community(), Download(), DownloadCard, EXTRAS, FEATURES (+30 more)

### Community 92 - "Community 92"
Cohesion: 0.08
Nodes (23): decrypt(), decrypting_an_unencrypted_value_is_a_no_op(), decrypting_garbage_with_the_prefix_is_none_rather_than_a_credential(), encrypt(), FALLBACK_DIR, fallback_path(), init(), key() (+15 more)

### Community 93 - "Community 93"
Cohesion: 0.06
Nodes (11): main(), BUNDLED, bundled_clients_parse(), client_numeric_ids_are_strings(), Clients, LYRICS_TIMED_CLIENT, MAIN_CLIENT, METADATA_CLIENT (+3 more)

### Community 94 - "Community 94"
Cohesion: 0.12
Nodes (17): fnv1a_64(), InstrumentalCache, PinSlot, Current, Next, sanitize_track_id(), test_cache_basic_operations(), test_cache_eviction_and_keep() (+9 more)

### Community 95 - "Community 95"
Cohesion: 0.08
Nodes (21): Mpv, a_video_follows_its_audio_file(), add_video(), apply_vid(), deck_swapped(), embed(), file_loaded(), GlDisplay (+13 more)

### Community 96 - "Community 96"
Cohesion: 0.07
Nodes (39): @hugeicons/react, motion, oxlint, @types/node, @types/react, @types/react-dom, @vitejs/plugin-react, dependencies (+31 more)

### Community 97 - "Community 97"
Cohesion: 0.08
Nodes (26): playback_data(), PlaybackData, PlaybackPing, a_cached_cover_is_asked_for_small(), apply_new_limit(), cache_dir(), CACHING, cleanup_stale_parts() (+18 more)

### Community 98 - "Community 98"
Cohesion: 0.09
Nodes (34): ACTIVE, cancel(), CHUNK, cleanup_stale_parts(), content_ext(), DlError, Cancelled, Io (+26 more)

### Community 99 - "Community 99"
Cohesion: 0.09
Nodes (17): CALL_TIMEOUT, cipher_defaults_sp_to_signature(), CIPHER_LABEL, cipher_missing_url_is_none(), CipherDeobfuscator, DISCOVERY_JS, finds_n_in_a_query_and_in_a_playlist_path(), Inner (+9 more)

### Community 100 - "Community 100"
Cohesion: 0.09
Nodes (27): comment_action(), comment_create(), comment_delete(), comment_edit(), comment_reply(), comment_text(), CommentActionOutcome, comments_token_origin() (+19 more)

### Community 101 - "Community 101"
Cohesion: 0.08
Nodes (29): API_KEY, API_ROOT, API_SECRET, api_sig_is_sorted_concat_md5(), ApiError, AUTH_POLL_EVERY, AUTH_POLL_TRIES, AUTH_URL (+21 more)

### Community 102 - "Community 102"
Cohesion: 0.10
Nodes (29): proxied(), LABEL, MIN, SIZE, toggle(), only_an_upload_carries_the_cookie(), a_reordered_jar_is_not_a_fresher_one(), ADD_ACCOUNT_URL (+21 more)

### Community 103 - "Community 103"
Cohesion: 0.08
Nodes (27): Box, k, createGlow(), bind(), freeCells(), pass(), program(), texture() (+19 more)

### Community 104 - "Community 104"
Cohesion: 0.07
Nodes (33): copyRecapCard(), previewPlay(), previewStop(), previewVolume(), saveRecapCard(), canPlay, createCard(), choices (+25 more)

### Community 105 - "Community 105"
Cohesion: 0.12
Nodes (29): Module, a_burst_of_changes_is_one_late_write(), db(), delete_preset(), edit_presets(), EqPreset, export_presets(), FILE_MAX_BYTES (+21 more)

### Community 106 - "Community 106"
Cohesion: 0.09
Nodes (19): chain_follows_the_order_and_ends_in_the_safety_limiter(), Compressor, Effect, Bass, Compressor, Equalizer, Limiter, Stereo (+11 more)

### Community 107 - "Community 107"
Cohesion: 0.10
Nodes (26): every_surface_yields_a_scrobbleable_artist(), search_all(), search_suggestions(), network_down(), note_network(), a_hanging_network_shows_the_copy_quickly_and_only_what_plays(), a_page_seen_online_is_served_when_the_network_is_gone(), a_slow_answer_lands_after_the_copy_and_replaces_it() (+18 more)

### Community 108 - "Community 108"
Cohesion: 0.09
Nodes (20): a_name_without_a_suffix_is_kept_whole(), is_own(), is_playing(), MPRIS_PATH, MPRIS_PREFIX, other_bus_names_are_not_players(), player_id(), PLAYER_IFACE (+12 more)

### Community 109 - "Community 109"
Cohesion: 0.09
Nodes (23): a_downloaded_tracks_local_thumbnail_never_crosses_the_wire(), a_host_runs_guest_controls_only_when_allowed(), a_silent_handshake_fails_instead_of_hanging(), auto_admit_approves_instead_of_listing(), connect_first(), CONNECT_TIMEOUT, connect_ws(), dead_address_does_not_block_the_live_one() (+15 more)

### Community 110 - "Community 110"
Cohesion: 0.12
Nodes (13): a_session_token_can_be_stored_again_after_invalidation(), CALL_TIMEOUT, EXPIRY_MARGIN, MINT_BUDGET, Minter, PoTokenGenerator, session_token_invalid_for_wrong_id(), session_token_invalid_when_expired() (+5 more)

### Community 111 - "Community 111"
Cohesion: 0.12
Nodes (27): a_cover_is_saved_once_and_reused(), clear(), clearing_caches_drops_every_copy(), DIR, drain(), FAILED, files(), localize() (+19 more)

### Community 112 - "Community 112"
Cohesion: 0.10
Nodes (29): isSpectrum(), stepPeaks(), addAt(), DB_LABELS, DB_LINES, draw(), {
		eq,
		selected = $bindable(),
		onEdit,
		onAdd,
		onRemove
	}, F_LINES (+21 more)

### Community 113 - "Community 113"
Cohesion: 0.07
Nodes (26): ALBUM_URL, APP_ID, ARTIST_URL, BADGE_URL, CONNECT_RETRY_MAX, CONNECT_RETRY_MIN, discord_thumb(), DURATION_GRACE (+18 more)

### Community 114 - "Community 114"
Cohesion: 0.18
Nodes (25): a_plain_load_still_cuts_straight_over(), automatic_crossfade_runs_both_effected_decks_in_real_time(), band_energy(), clock_reads_follow_the_wall_clock_at_any_tempo(), consecutive_gapless_tracks_keep_their_boundary_notes(), crossfade_turned_off_mid_song_reprimes_as_a_gapless_append(), crossfade_turned_on_mid_song_reprimes_as_a_preload(), effects() (+17 more)

### Community 115 - "Community 115"
Cohesion: 0.15
Nodes (28): a_collab_counts_for_each_artist_and_a_file_for_its_lead(), a_long_video_is_time_listened_but_not_a_song(), a_streak_lives_until_a_whole_day_is_missed(), credits(), familiar_artists_rank_by_plays(), FirstSong, hour_songs(), hours_land_in_their_weekday_row() (+20 more)

### Community 116 - "Community 116"
Cohesion: 0.06
Nodes (30): concurrency, cancel-in-progress, group, environment, runs-on, steps, name, url (+22 more)

### Community 117 - "Community 117"
Cohesion: 0.13
Nodes (23): artworkAccent(), cache, hue(), pickAccent(), read(), scratchCtx(), toAccent(), at() (+15 more)

### Community 118 - "Community 118"
Cohesion: 0.06
Nodes (4): DeepPartial, LocaleInfo, Translations, translations

### Community 119 - "Community 119"
Cohesion: 0.11
Nodes (12): apply_metadata(), handle_event(), media_timeline_uses_listening_seconds(), MediaHandle, MediaUpdate, Album, Duration, Metadata (+4 more)

### Community 120 - "Community 120"
Cohesion: 0.07
Nodes (22): CODA, F_B, F_D, F_G, F_H, F_J, F_LG, F_LH (+14 more)

### Community 121 - "Community 121"
Cohesion: 0.15
Nodes (23): a_window_counts_by_its_middle(), anchored(), ASKED, bottom_right(), close(), COMPACT, COMPACT_KEY, contains() (+15 more)

### Community 122 - "Community 122"
Cohesion: 0.09
Nodes (30): lyrics_providers(), a_cached_lyric_is_rechecked_when_it_is_old_enough_and_limusic_could_win(), a_recheck_replaces_the_cache_only_for_a_newer_or_new_answer(), apply_recheck(), cached(), Fresh, Gone, New (+22 more)

### Community 123 - "Community 123"
Cohesion: 0.11
Nodes (10): CHUNK, chunk_end(), chunks_tile_the_window(), MAX_REGISTRATIONS, STALL, start(), total_from_content_range(), total_is_read_from_content_range() (+2 more)

### Community 124 - "Community 124"
Cohesion: 0.13
Nodes (17): BUNDLED, bundled_asset_is_valid(), ignores_junk(), parse_table(), parses_registry_and_expands_aliases(), PlayerConfig, PlayerConfigStore, RawEntry (+9 more)

### Community 125 - "Community 125"
Cohesion: 0.18
Nodes (17): a_channel_id_matches_through_the_runs(), a_collab_is_blocked_when_any_run_is(), a_name_matches_regardless_of_case_and_padding(), a_row_with_no_runs_matches_on_the_whole_artists_string(), an_empty_list_blocks_nothing(), BlockList, card(), cards_match_by_artist_browse_id_and_by_run() (+9 more)

### Community 126 - "Community 126"
Cohesion: 0.11
Nodes (6): BYTES_PER_FRAME, GrowingWav, header(), HEADER_LEN, SAMPLE_RATE, written_out_of_order_and_read_back_whole()

### Community 127 - "Community 127"
Cohesion: 0.13
Nodes (23): ENV_KEYS, FRESH_LOG_BYTES, FRESH_RUN, header(), include_previous(), install_kind(), log_text(), MAX_CHARS (+15 more)

### Community 128 - "Community 128"
Cohesion: 0.12
Nodes (28): add_to_local_playlist(), add_to_playlist(), clear_cover_on_youtube(), collab_key(), cover_key(), CoverResult, create_playlist(), delete_playlist() (+20 more)

### Community 129 - "Community 129"
Cohesion: 0.19
Nodes (12): a_notify_sent_before_wait_is_not_lost(), a_panic_under_the_lock_does_not_poison_it(), a_panicking_job_fails_and_the_next_one_runs(), a_quick_off_and_on_keeps_the_running_job(), BoardState, finish_ignores_a_job_that_was_already_taken(), isolate(), JobBoard (+4 more)

### Community 130 - "Community 130"
Cohesion: 0.10
Nodes (16): open_external(), connect(), disconnect(), emit_state(), LastfmHandle, Msg, Album, Config (+8 more)

### Community 131 - "Community 131"
Cohesion: 0.13
Nodes (26): addToLocalPlaylist(), addToPlaylist(), deletePlaylist(), joinPlaylistCollaboration(), moveInPlaylist(), offlineReason(), online(), rate() (+18 more)

### Community 132 - "Community 132"
Cohesion: 0.12
Nodes (25): forgetVideoStream(), switchVersion(), bufferedAt(), dormant, hidden, mpvNow(), parking, resumeVideo() (+17 more)

### Community 133 - "Community 133"
Cohesion: 0.16
Nodes (20): at(), bytes(), encode(), fields(), leaves_other_shapes_alone(), moves_the_position_and_keeps_the_rest(), only(), OUTER (+12 more)

### Community 134 - "Community 134"
Cohesion: 0.10
Nodes (16): cipher_registries_cover_the_current_player(), direct_clients_resolve_and_stream(), find_rows(), Leg, Capped, Failed, NotTestableHere, Streams (+8 more)

### Community 135 - "Community 135"
Cohesion: 0.14
Nodes (20): a_refused_listen_names_what_the_user_has_to_fix(), calls_go_to_the_root_they_are_given(), clean_root(), connect(), custom_root_is_normalized_and_validated(), DEFAULT_ROOT, disconnect(), emit_problem() (+12 more)

### Community 136 - "Community 136"
Cohesion: 0.11
Nodes (24): lyrics_editor_start(), as_shown(), Cache, Briefly, No, Yes, cached_or_fetched(), cached_row() (+16 more)

### Community 137 - "Community 137"
Cohesion: 0.10
Nodes (18): decode_to_wav(), audio_device_errors_are_not_dead_streams(), event_loop(), friendly_error(), is_ao_init_failed(), PlayerEvent, AudioDeviceLost, Duration (+10 more)

### Community 138 - "Community 138"
Cohesion: 0.16
Nodes (21): a_saved_list_is_used_without_the_network(), allowed(), CACHE, cached(), downloads_the_list_and_a_profile(), Entry, fetch_eq(), get() (+13 more)

### Community 139 - "Community 139"
Cohesion: 0.11
Nodes (24): import_start(), import_status(), import_update(), Job, ListBrief, ListResult, Phase, Cancelled (+16 more)

### Community 140 - "Community 140"
Cohesion: 0.08
Nodes (24): CommentAction, canAct(), isActing(), requestDelete(), shownCount(), acting, author, canDelete (+16 more)

### Community 141 - "Community 141"
Cohesion: 0.10
Nodes (22): appName, art, badge, buttons, {
		cfg,
		track,
		enabled,
		paused = false,
		position = 0,
		duration = 0
	}, line1, line1Slot, line2 (+14 more)

### Community 142 - "Community 142"
Cohesion: 0.11
Nodes (16): ActionTicket, Entry, ActionTokens, availability_needs_both_a_vote_and_a_token(), available_actions(), Comment, CommentAction, Dislike (+8 more)

### Community 143 - "Community 143"
Cohesion: 0.16
Nodes (24): browse_kind_from_id(), browse_target(), BrowseItem, bucket_item(), card_shelf_main(), list_item_to_browse_item(), parse_carousel_item(), parse_search_all() (+16 more)

### Community 144 - "Community 144"
Cohesion: 0.12
Nodes (18): QueueState, maxSecs, auto(), inPl, left, long, row, song() (+10 more)

### Community 145 - "Community 145"
Cohesion: 0.12
Nodes (11): a_topic_channel_is_its_artist(), channel_artist(), FallbackError, AgeRestricted, NoAudio, RustyPipe, Unavailable, map_err() (+3 more)

### Community 146 - "Community 146"
Cohesion: 0.13
Nodes (15): CACHE_TTL, Error, Http, Io, NoHash, extract_hash(), get(), hash_from_escaped_iframe_api() (+7 more)

### Community 147 - "Community 147"
Cohesion: 0.21
Nodes (11): Bridge, destroy_and_wait(), Error, BadWebview, Build, Eval, Gone, Timeout (+3 more)

### Community 148 - "Community 148"
Cohesion: 0.15
Nodes (21): album_cards(), album_score(), artist_score(), key(), norm(), normalizing(), query(), rank() (+13 more)

### Community 149 - "Community 149"
Cohesion: 0.10
Nodes (21): linkCancelPairing(), LinkDevice, linkStartPairing(), linkUnlink(), cancelPairing(), confirmOpen, countdown, expired (+13 more)

### Community 150 - "Community 150"
Cohesion: 0.09
Nodes (21): onLyricsUpdated(), at, dur, handoff(), key, lead(), line, lines (+13 more)

### Community 151 - "Community 151"
Cohesion: 0.12
Nodes (18): onSpectrum(), setSpectrum(), {
		wash,
		washVars,
		mesh,
		glow,
		live,
		boost
	}, a, b, c, hold, sent (+10 more)

### Community 152 - "Community 152"
Cohesion: 0.10
Nodes (20): play(), removeFromQueue(), song(), clockSecs(), confirmDelete, deleteConfirmed(), drafts, hydrateVisiblePage() (+12 more)

### Community 153 - "Community 153"
Cohesion: 0.10
Nodes (17): ServerSort, setPlaylistSort(), key(), counts, items, tied, collator, persistedSort() (+9 more)

### Community 154 - "Community 154"
Cohesion: 0.13
Nodes (20): getLineWords(), glide(), Anchor, a, est, last, note, timed (+12 more)

### Community 155 - "Community 155"
Cohesion: 0.13
Nodes (17): bands, { class: className = '', radial = false }, draw(), grouped(), laidOut, level(), onBands(), pageVisible (+9 more)

### Community 156 - "Community 156"
Cohesion: 0.12
Nodes (17): blockWindows(), atBottom, atTop, COUNTS, empty, full, past, tiny (+9 more)

### Community 157 - "Community 157"
Cohesion: 0.17
Nodes (22): built_pages_join_only_where_they_carry_on(), playlist_pages_match_the_walk(), import_rows(), best(), classify(), cover_by_someone_else_is_not_a_match(), explicit_breaks_the_tie(), featured_artist_in_the_title() (+14 more)

### Community 158 - "Community 158"
Cohesion: 0.09
Nodes (20): ClientMessage, ApproveJoin, ApproveSuggestion, CreateRoom, JoinLink, JoinRoom, KickUser, LeaveRoom (+12 more)

### Community 159 - "Community 159"
Cohesion: 0.09
Nodes (21): concurrency, cancel-in-progress, group, jobs, live, runs-on, steps, timeout-minutes (+13 more)

### Community 160 - "Community 160"
Cohesion: 0.10
Nodes (18): a, b, code, commandEnd, commandStart, concurrent, deferred(), failed (+10 more)

### Community 161 - "Community 161"
Cohesion: 0.11
Nodes (11): a_failed_connect_retries_soon_then_backs_off(), DiscordHandle, Msg, Album, Duration, Enabled, Position, Track (+3 more)

### Community 162 - "Community 162"
Cohesion: 0.10
Nodes (18): LyricLine, boxH, boxW, drawn, headEl, laneH, lastW, {
		lines,
		cur,
		durationMs,
		position,
		running,
		head,
		label,
		onselect
	} (+10 more)

### Community 163 - "Community 163"
Cohesion: 0.11
Nodes (19): dir, en, files, fr, here, indexed, ix, ixFr (+11 more)

### Community 164 - "Community 164"
Cohesion: 0.14
Nodes (15): network_reachable(), client_no_redirect(), DOWN, network_reachable(), note_late_answer(), proxied_builder(), PROXY, set_proxy() (+7 more)

### Community 165 - "Community 165"
Cohesion: 0.10
Nodes (20): concurrency, cancel-in-progress, group, jobs, linux-karaoke-gpu, runs-on, steps, timeout-minutes (+12 more)

### Community 166 - "Community 166"
Cohesion: 0.16
Nodes (19): auto_pass(), begin_update(), cancel(), cooldown(), cooldown_setting(), due(), forget_source(), list_keys() (+11 more)

### Community 167 - "Community 167"
Cohesion: 0.18
Nodes (17): EVERY, full_copy(), known_songs(), lyric_hits(), lyric_hits_are_one_per_known_song(), LyricHit, MAX_LYRIC_HITS, MAX_PAGES (+9 more)

### Community 168 - "Community 168"
Cohesion: 0.11
Nodes (14): PrevContext, QueueState, RepeatMode, All, Off, One, saved_karaoke_model(), saved_volume() (+6 more)

### Community 169 - "Community 169"
Cohesion: 0.15
Nodes (15): Budget, budget_allows(), .MAX, .WINDOW, log_health_soon(), recovery_enabled(), responsive_changed(), still_hung() (+7 more)

### Community 170 - "Community 170"
Cohesion: 0.12
Nodes (16): moveInQueue(), onDrop(), moveTarget(), canDropAt(), down, end, items, itemsMissing (+8 more)

### Community 171 - "Community 171"
Cohesion: 0.13
Nodes (15): artRoom(), bake(), Wash, washes, blur(), at(), pass(), dot (+7 more)

### Community 172 - "Community 172"
Cohesion: 0.10
Nodes (20): compilerOptions, allowArbitraryExtensions, allowImportingTsExtensions, erasableSyntaxOnly, jsx, lib, module, moduleDetection (+12 more)

### Community 173 - "Community 173"
Cohesion: 0.27
Nodes (17): a_name_already_blocked_by_an_id_entry_is_not_stored_twice(), a_name_is_stored_once_however_it_is_typed(), add(), an_id_entry_supersedes_the_name_only_entry_for_the_same_name(), block(), block_list(), BLOCKED_SETTING, BlockedArtist (+9 more)

### Community 174 - "Community 174"
Cohesion: 0.18
Nodes (18): LocalTrack, a_collaboration_counts_under_the_first_artist(), a_tagged_album_artist_beats_the_per_track_artists(), a_two_disc_album_plays_disc_by_disc(), album_artist(), album_id_of(), album_page(), albums_of() (+10 more)

### Community 175 - "Community 175"
Cohesion: 0.11
Nodes (19): groqModels(), translateLyrics(), autoLoaded, configured, directions, key, loading, loadModels() (+11 more)

### Community 176 - "Community 176"
Cohesion: 0.16
Nodes (13): startError, joined(), times(), formatClock(), parseClock(), parseYtStart(), splitTimecodes(), TimeSpan (+5 more)

### Community 177 - "Community 177"
Cohesion: 0.11
Nodes (19): RemoteAction, AddToQueue, ClearQueued, Move, Next, Pause, Play, PlayIndex (+11 more)

### Community 178 - "Community 178"
Cohesion: 0.19
Nodes (15): a_graphic_curve_is_fitted_and_round_trips(), APO_MAX_BYTES, filter(), fit_graphic(), limits_and_rejects(), number(), PARAMETRIC, parse_apo() (+7 more)

### Community 179 - "Community 179"
Cohesion: 0.21
Nodes (5): check_response(), pause_freezes_and_hides(), Presence, run(), Sent

### Community 180 - "Community 180"
Cohesion: 0.11
Nodes (15): hourFmt, { hours }, longDay, max, ROWS, SHADES, shortDay, tag (+7 more)

### Community 181 - "Community 181"
Cohesion: 0.15
Nodes (15): addedLabel(), addedTitle(), availableColumns(), CELL, all, COLUMNS, DEFAULT_COLUMNS, END (+7 more)

### Community 182 - "Community 182"
Cohesion: 0.11
Nodes (18): aliases, components, hooks, lib, ui, utils, registries, @react-bits (+10 more)

### Community 183 - "Community 183"
Cohesion: 0.22
Nodes (11): Api, APP_ID, call(), FDO, GNOME, inhibit(), inhibits_and_releases_on_this_desktop(), REASON (+3 more)

### Community 184 - "Community 184"
Cohesion: 0.16
Nodes (10): build(), Capture, current_fbo(), gl_fns(), gl_proc(), GlFns, grab(), install() (+2 more)

### Community 185 - "Community 185"
Cohesion: 0.12
Nodes (13): gsap, @gsap/react, ogl, react, gsap@^3.15.0, @gsap/react@^2.1.2, ogl@^1.0.11, react@^19.2.7 (+5 more)

### Community 186 - "Community 186"
Cohesion: 0.29
Nodes (17): a_config_change_repushes_the_current_card(), a_late_album_repushes_only_its_own_track(), a_late_length_repushes_the_bar(), aged_positions_are_corrected(), card_sent_50s_ago_triggers_push(), card_sent_5s_ago_and_on_timeline_never_pushes(), dropping_show_paused_while_paused_clears_the_card(), Config (+9 more)

### Community 187 - "Community 187"
Cohesion: 0.11
Nodes (17): app, macOSPrivateApi, security, windows, enable, scope, build, beforeBuildCommand (+9 more)

### Community 188 - "Community 188"
Cohesion: 0.19
Nodes (15): LyricWord, UNSPACED, boxes(), far(), labels(), line(), names, w() (+7 more)

### Community 189 - "Community 189"
Cohesion: 0.12
Nodes (14): MeterLevels, onMeters(), setMeters(), { active, gain }, clipped, levels, SIDES, switching (+6 more)

### Community 190 - "Community 190"
Cohesion: 0.13
Nodes (12): queue(), artwork, at(), box, detach, eq(), eqp(), from() (+4 more)

### Community 191 - "Community 191"
Cohesion: 0.12
Nodes (16): aliases, components, hooks, lib, ui, utils, iconLibrary, menuAccent (+8 more)

### Community 192 - "Community 192"
Cohesion: 0.12
Nodes (16): commentCreate(), getCommentReplies(), cancelDelete(), commentId(), comments, loadMoreReplies(), submitCreate(), toggleReplies() (+8 more)

### Community 193 - "Community 193"
Cohesion: 0.19
Nodes (15): blankEdit(), cap(), Field, FIELDS, fromPano(), fromWebScrobblerEdits(), fromWebScrobblerRegex(), Imported (+7 more)

### Community 194 - "Community 194"
Cohesion: 0.12
Nodes (16): compilerOptions, allowImportingTsExtensions, erasableSyntaxOnly, lib, module, moduleDetection, noEmit, noFallthroughCasesInSwitch (+8 more)

### Community 195 - "Community 195"
Cohesion: 0.12
Nodes (15): if, runs-on, steps, jobs, gate, name, on, pull_request_target (+7 more)

### Community 196 - "Community 196"
Cohesion: 0.20
Nodes (14): a_file_with_no_album_never_borrows_artwork(), a_folder_of_loose_files_is_one_album_by_various_artists(), album_key(), album_key_is_stable_and_filename_safe(), cover_for(), embedded_cover(), folder_key(), number() (+6 more)

### Community 197 - "Community 197"
Cohesion: 0.27
Nodes (5): apply_rule(), LbSent, now_secs(), Resolved, Scrobbler

### Community 198 - "Community 198"
Cohesion: 0.17
Nodes (15): Comment, CommentsHeader, CommentsState, CommentThread, CommentVote, Box, cancelDraft(), composing() (+7 more)

### Community 199 - "Community 199"
Cohesion: 0.12
Nodes (14): big, dayCount, days, minutes, r, repeats, rolled, { stats } (+6 more)

### Community 200 - "Community 200"
Cohesion: 0.15
Nodes (10): results, cards, empty, ix, songs, indexCards(), Indexed, indexSongs() (+2 more)

### Community 201 - "Community 201"
Cohesion: 0.17
Nodes (11): edit_actions_stay_inside_the_enums_youtube_accepts(), PlaylistSort, Album, .ALL, Artist, Default, Newest, Oldest (+3 more)

### Community 202 - "Community 202"
Cohesion: 0.13
Nodes (14): description, label, options, placeholder, render, body, attributes, id (+6 more)

### Community 203 - "Community 203"
Cohesion: 0.21
Nodes (8): a_fresh_sign_in_replaces_the_same_accounts_dead_row(), account_key(), account_key_needs_a_sapisid(), accounts_round_trip_refresh_and_remove(), opening_the_db_rekeys_and_dedupes_accounts(), restore_account_moves_the_active_pointer_with_the_projections(), StoredAccount, a_sign_in_keeps_only_its_own_accounts_channel()

### Community 204 - "Community 204"
Cohesion: 0.22
Nodes (9): a_stale_reading_and_a_pause_drop_to_silence(), bands(), GEN, LEAD, Pacer, readings_arrive_after_the_lead_and_only_when_they_change(), set(), STALE (+1 more)

### Community 205 - "Community 205"
Cohesion: 0.35
Nodes (7): a_play_that_never_registered_reports_nothing(), Due, EVERY, play(), reports_every_stretch_heard_once_and_closes_the_play(), Target, Watch

### Community 206 - "Community 206"
Cohesion: 0.13
Nodes (15): debugApplicationIdSuffix, bundle, active, android, category, createUpdaterArtifacts, icon, linux (+7 more)

### Community 207 - "Community 207"
Cohesion: 0.25
Nodes (8): parse_lyrics_plain(), parse_lyrics_timed(), parses_plain_shelf_with_footer(), parses_timed_lines_and_skips_credits(), plain_none_when_absent(), PlainLyrics, timed_empty_when_absent(), TimedLyricLine

### Community 208 - "Community 208"
Cohesion: 0.21
Nodes (7): Client, Context, Locale, Request, ThirdParty, User, YouTubeClient

### Community 209 - "Community 209"
Cohesion: 0.15
Nodes (9): files, here, array, files, here, keys, list, own (+1 more)

### Community 210 - "Community 210"
Cohesion: 0.29
Nodes (7): apply(), bundled(), current(), custom_path(), path(), scaled(), set_app_icon()

### Community 211 - "Community 211"
Cohesion: 0.30
Nodes (10): empty(), handle(), id_from(), only_the_right_token_and_kind_route(), ProxyBody, resolve_window(), route(), serve() (+2 more)

### Community 212 - "Community 212"
Cohesion: 0.27
Nodes (13): a_broken_rule_is_reported_and_skipped(), an_edit_is_final_and_can_skip(), default_config_changes_nothing(), finish(), keyless_edits_match_on_metadata(), named_groups_move_text_between_fields(), resolve(), rule() (+5 more)

### Community 213 - "Community 213"
Cohesion: 0.19
Nodes (12): bare_title(), get(), lrclib_get(), lrclib_search(), lrclib_search_by(), LrclibTrack, lrcred(), lrcred_search() (+4 more)

### Community 214 - "Community 214"
Cohesion: 0.21
Nodes (14): commentAction(), commentDelete(), commentEdit(), commentReply(), commentsErrorKind(), actOnComment(), confirmDelete(), dropGone() (+6 more)

### Community 215 - "Community 215"
Cohesion: 0.18
Nodes (14): patchLibraryPlaylist(), fetchSort(), applyEdit(), cacheKey(), fetchSorted(), current(), fillPass(), fillSetVideoIds() (+6 more)

### Community 216 - "Community 216"
Cohesion: 0.15
Nodes (13): with, cache, cache-dependency-path, compression-level, if-no-files-found, name, node-version, path (+5 more)

### Community 217 - "Community 217"
Cohesion: 0.15
Nodes (13): with, cache, cache-dependency-path, cache-on-failure, if-no-files-found, name, node-version, path (+5 more)

### Community 218 - "Community 218"
Cohesion: 0.19
Nodes (9): set_rect(), hide_native_video(), RecoveryReason, Crashed, Unresponsive, RecoverySlot, reload(), taking_the_slot_empties_it_and_the_latest_wins() (+1 more)

### Community 219 - "Community 219"
Cohesion: 0.17
Nodes (12): listenbrainzConnect(), listenbrainzDisconnect(), listenbrainzStatus(), onListenBrainzProblem(), onListenBrainzState(), connectLb(), connectListenBrainz(), disconnectListenBrainz() (+4 more)

### Community 220 - "Community 220"
Cohesion: 0.19
Nodes (10): arm(), c2, cancel, delays, LADDER_MS, probe(), _test, check() (+2 more)

### Community 221 - "Community 221"
Cohesion: 0.28
Nodes (12): initZoom(), arm(), bindWheel(), onKey(), onWheel(), release(), track(), LEVELS (+4 more)

### Community 222 - "Community 222"
Cohesion: 0.15
Nodes (12): compilerOptions, allowJs, checkJs, esModuleInterop, forceConsistentCasingInFileNames, moduleResolution, resolveJsonModule, rewriteRelativeImportExtensions (+4 more)

### Community 223 - "Community 223"
Cohesion: 0.17
Nodes (12): with, cache, cache-dependency-path, if-no-files-found, name, node-version, path, persist-credentials (+4 more)

### Community 224 - "Community 224"
Cohesion: 0.30
Nodes (5): proxy(), Preview, preview_play(), preview_stop(), preview_volume()

### Community 225 - "Community 225"
Cohesion: 0.26
Nodes (7): empty(), handle(), only_the_right_token_routes(), ProxyBody, serve(), start(), video_id_from()

### Community 226 - "Community 226"
Cohesion: 0.26
Nodes (12): getComments(), getCommentsMore(), apply(), clearList(), fresh(), loadComments(), loadMoreComments(), readFailed() (+4 more)

### Community 227 - "Community 227"
Cohesion: 0.29
Nodes (8): follow(), FRAME, hop(), progress(), sweep(), enhancedWordStyle(), getWordProgress(), getWordTransform()

### Community 228 - "Community 228"
Cohesion: 0.30
Nodes (10): flowChips(), Card, drawCard(), fit(), halftone(), load(), logo(), pill() (+2 more)

### Community 229 - "Community 229"
Cohesion: 0.24
Nodes (8): Playback, PlaybackKind, ChangeTrack, Pause, Play, Seek, SetVolume, SyncQueue

### Community 230 - "Community 230"
Cohesion: 0.20
Nodes (11): Floating lyrics window (second webview), Fitur Visual implementation plan, Spectrum analyzer via mpv @viz lavfi filter, Liner (B) licence prohibits copying code and UI design, Lyrics scroll jank root causes, Recap visual: Seri Piringan art direction, Why UI performance is hard (three engines), Price every effect against an always-repainting page (+3 more)

### Community 231 - "Community 231"
Cohesion: 0.25
Nodes (5): react-dom, react-dom@^19.2.7, Limusic logo (green swoosh, red music note), Listen(), readInvite()

### Community 232 - "Community 232"
Cohesion: 0.35
Nodes (9): content_type(), Meta, meta_for(), no_stall(), probe(), pump_chunks(), Registration, upstream_get() (+1 more)

### Community 233 - "Community 233"
Cohesion: 0.18
Nodes (11): chinese(), japanese_reads_particles_and_breaks_words(), japanese_run(), korean(), korean_applies_the_sound_changes(), korean_line_keeps_the_english(), link(), mixed_scripts_get_a_space_at_the_seam() (+3 more)

### Community 234 - "Community 234"
Cohesion: 0.22
Nodes (8): Block, builtAt, { current }, inline(), parse(), Span, FORK_CHANGELOG, ReleaseNote

### Community 235 - "Community 235"
Cohesion: 0.18
Nodes (8): pathEl, {
		pct,
		paused,
		duration = 0,
		dragging = false,
		strokeWidth = 3.5,
		thumbWidth = 4,
		thumbHeight = 18,
		maxAmp = 2.8,
		wavelength = 20
	}, svgEl, thumbEl, unplayedEl, moving, Theme, theme

### Community 236 - "Community 236"
Cohesion: 0.18
Nodes (9): cfg, again, cfg, pano, wsEdits, wsRegex, parseScrobbleConfig(), SCROBBLE_DEFAULTS (+1 more)

### Community 237 - "Community 237"
Cohesion: 0.29
Nodes (4): attach(), EP_NAME, register(), REGISTERED

### Community 238 - "Community 238"
Cohesion: 0.20
Nodes (10): Contribution rules (accepted issue, 2 PRs max), libmpv dynamic linking per platform, Linux release built on pinned ubuntu-24.04 (glibc floor), Limusic (native YouTube Music client), Metrolist (Android YouTube Music client), Tauri 2 + Rust + libmpv stack, Landing page, Listen Together page (+2 more)

### Community 239 - "Community 239"
Cohesion: 0.27
Nodes (5): GEN, Levels, Meters, set(), TICK

### Community 240 - "Community 240"
Cohesion: 0.22
Nodes (4): @sveltejs/adapter-static, @sveltejs/kit, @sveltejs/adapter-static@^3.0.10, @sveltejs/kit@^2.69.1

### Community 241 - "Community 241"
Cohesion: 0.33
Nodes (8): die(), has_platform(), latest_run(), semver_gt(), release.sh script, TAURI_SIGNING_PRIVATE_KEY, TAURI_SIGNING_PRIVATE_KEY_PASSWORD, wait_for_run()

### Community 242 - "Community 242"
Cohesion: 0.22
Nodes (6): ENDPOINT, GROWING, pump_growing(), register_growing(), Registry, REGISTRY

### Community 243 - "Community 243"
Cohesion: 0.47
Nodes (7): apply(), blank_artists_count_as_none(), names_the_track_and_its_artists(), no_artists_leaves_the_track_alone(), nothing_current_is_the_app_name(), song(), title()

### Community 244 - "Community 244"
Cohesion: 0.22
Nodes (9): addRule(), closeEditor(), onImport(), removeEdit(), save(), saveEdit(), set(), mergeImport() (+1 more)

### Community 245 - "Community 245"
Cohesion: 0.39
Nodes (8): a_links_target_follows_what_the_line_shows(), a_local_file_is_never_linked(), button_for(), full_track(), link_for(), missing_metadata_drops_the_slot(), text_for(), the_default_config_is_the_old_card()

### Community 246 - "Community 246"
Cohesion: 0.22
Nodes (9): GH_TOKEN, HOMEBREW_NO_AUTO_UPDATE, HOMEBREW_NO_ENV_HINTS, HOMEBREW_NO_INSTALL_CLEANUP, LASTFM_API_KEY, LASTFM_API_SECRET, TAURI_SIGNING_PRIVATE_KEY, TAURI_SIGNING_PRIVATE_KEY_PASSWORD (+1 more)

### Community 247 - "Community 247"
Cohesion: 0.50
Nodes (8): a_new_track_waits_for_its_length_then_pushes_once(), a_paused_card_does_not_drift_into_a_push(), a_paused_card_does_not_refresh_after_50s(), Playing, now_ms(), show_when_paused_waits_for_real_playback(), Track, track()

### Community 248 - "Community 248"
Cohesion: 0.25
Nodes (9): Class, class(), Alphabet, Cjk, Hangul, Keep, Punct, classes() (+1 more)

### Community 249 - "Community 249"
Cohesion: 0.22
Nodes (9): desktop, schemes, plugins, deep-link, updater, endpoints, pubkey, windows (+1 more)

### Community 250 - "Community 250"
Cohesion: 0.31
Nodes (7): appIconPath(), setAppIcon(), appIcon, chooseAppIcon(), loadAppIcon(), pickAppIcon(), resetAppIcon()

### Community 251 - "Community 251"
Cohesion: 0.22
Nodes (3): Position, SpotlightCard(), SpotlightCardProps

### Community 252 - "Community 252"
Cohesion: 0.32
Nodes (5): BY_MORE, BY_TITLE, kind(), more_button_beats_title(), same_kind_in_every_language()

### Community 253 - "Community 253"
Cohesion: 0.25
Nodes (7): concurrency, cancel-in-progress, group, jobs, name, permissions, contents

### Community 254 - "Community 254"
Cohesion: 0.25
Nodes (8): steps, continue-on-error, id, if, name, run, shell, uses

### Community 255 - "Community 255"
Cohesion: 0.25
Nodes (8): APPIMAGE_EXTRACT_AND_RUN, GH_TOKEN, LASTFM_API_KEY, LASTFM_API_SECRET, NO_STRIP, TAURI_SIGNING_PRIVATE_KEY, TAURI_SIGNING_PRIVATE_KEY_PASSWORD, env

### Community 256 - "Community 256"
Cohesion: 0.39
Nodes (7): import_read(), import_read_file(), keep(), ListPreview, Preview, read_file(), read_link()

### Community 257 - "Community 257"
Cohesion: 0.39
Nodes (7): build_injection(), cfg(), extract_sts(), IIFE_TAIL, injection_lands_inside_iife(), injection_skips_unknown_player(), sts_extracted()

### Community 258 - "Community 258"
Cohesion: 0.36
Nodes (3): Rule, ScrobbleConfig, spawn()

### Community 259 - "Community 259"
Cohesion: 0.36
Nodes (8): align(), editor_words_share_the_line_reading(), japanese_pieces(), join(), Piece, Kana, Text, word_readings_in()

### Community 260 - "Community 260"
Cohesion: 0.25
Nodes (7): app, windows, bundle, macOS, targets, minimumSystemVersion, $schema

### Community 261 - "Community 261"
Cohesion: 0.25
Nodes (8): scripts, build, check, check:watch, dev, prepare, preview, test

### Community 262 - "Community 262"
Cohesion: 0.32
Nodes (8): nativeVideoRect(), holeFor(), measure(), holeFor(), measure(), overlap(), setHole(), send()

### Community 263 - "Community 263"
Cohesion: 0.29
Nodes (7): tag, on, workflow_dispatch, description, required, type, inputs

### Community 264 - "Community 264"
Cohesion: 0.29
Nodes (6): concurrency, cancel-in-progress, group, name, permissions, contents

### Community 265 - "Community 265"
Cohesion: 0.29
Nodes (7): steps, id, if, name, run, timeout-minutes, uses

### Community 266 - "Community 266"
Cohesion: 0.29
Nodes (7): tag, on, workflow_dispatch, description, required, type, inputs

### Community 267 - "Community 267"
Cohesion: 0.29
Nodes (6): concurrency, cancel-in-progress, group, name, permissions, contents

### Community 268 - "Community 268"
Cohesion: 0.29
Nodes (7): steps, id, if, name, run, shell, uses

### Community 269 - "Community 269"
Cohesion: 0.29
Nodes (7): tag, on, workflow_dispatch, description, required, type, inputs

### Community 270 - "Community 270"
Cohesion: 0.33
Nodes (5): fill(), fill_skips_latin_lines_and_defers_to_apple(), fill_times_a_word_synced_reading_by_its_words(), time_reading(), time_readings()

### Community 271 - "Community 271"
Cohesion: 0.33
Nodes (4): DriftWall(), factor(), Tile, Hero()

### Community 272 - "Community 272"
Cohesion: 0.38
Nodes (7): parse_range(), ranges_parse_the_ways_ffmpeg_sends_them(), Want, Bounded, From, Full, Suffix

### Community 273 - "Community 273"
Cohesion: 0.38
Nodes (7): lyrics_word_readings(), a_latin_line_with_a_look_alike_gets_no_reading(), is_japanese(), is_kana(), readings(), the_whole_song_decides_japanese_or_chinese(), word_readings()

### Community 274 - "Community 274"
Cohesion: 0.38
Nodes (5): a_cached_video_url_lives_then_expires(), get_url(), put_url(), the_video_url_map_clears_at_its_cap(), VideoUrls

### Community 275 - "Community 275"
Cohesion: 0.29
Nodes (6): bundle, resources, targets, libmpv-2.dll, vcruntime, $schema

### Community 276 - "Community 276"
Cohesion: 0.43
Nodes (4): find(), list, plain(), searchHeadphones()

### Community 278 - "Community 278"
Cohesion: 0.33
Nodes (5): blank_issues_enabled, contact_links, about, name, url

### Community 279 - "Community 279"
Cohesion: 0.33
Nodes (6): GH_TOKEN, LASTFM_API_KEY, LASTFM_API_SECRET, TAURI_SIGNING_PRIVATE_KEY, TAURI_SIGNING_PRIVATE_KEY_PASSWORD, env

### Community 280 - "Community 280"
Cohesion: 0.33
Nodes (6): innertube, karaoke, limusic-app, listen-protocol, player, sync-server

### Community 281 - "Community 281"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

### Community 283 - "Community 283"
Cohesion: 0.33
Nodes (4): Status, Connected, Connecting, Disconnected

### Community 284 - "Community 284"
Cohesion: 0.60
Nodes (3): countPart(), subtitleCount(), withSubtitleCount()

### Community 285 - "Community 285"
Cohesion: 0.33
Nodes (5): plugins, rules, react/only-export-components, react/rules-of-hooks, $schema

### Community 286 - "Community 286"
Cohesion: 0.40
Nodes (5): Desktop offline downloads out of scope, downloads SQLite table, resolve_for_keeping (always High quality), accounts table and active-account settings projection, App data dir com.limusic.desktop

### Community 287 - "Community 287"
Cohesion: 0.40
Nodes (5): env, runs-on, timeout-minutes, RUSTFLAGS, build

### Community 288 - "Community 288"
Cohesion: 0.40
Nodes (5): default, description, required, type, dry_run

### Community 289 - "Community 289"
Cohesion: 0.40
Nodes (5): default, description, required, type, dry_run

### Community 290 - "Community 290"
Cohesion: 0.40
Nodes (5): default, description, required, type, dry_run

### Community 291 - "Community 291"
Cohesion: 0.60
Nodes (4): bad(), HOME, appdir-foreign-check.sh script, step()

### Community 292 - "Community 292"
Cohesion: 0.40
Nodes (5): Act, Clear, Idle, Push, Wait

### Community 293 - "Community 293"
Cohesion: 0.40
Nodes (4): allowBuilds, esbuild, @hugeicons/svelte, @tailwindcss/oxide

### Community 294 - "Community 294"
Cohesion: 0.40
Nodes (4): compilerOptions, paths, files, references

### Community 295 - "Community 295"
Cohesion: 0.50
Nodes (4): Limusic GitHub banner (crimson, lime logo, desktop mockup), Tagline: Ad-free & Feature Rich Music Player, Limusic social preview (crimson, lime slice, laptop mockup), Website Open Graph image (same as social preview)

### Community 296 - "Community 296"
Cohesion: 0.50
Nodes (4): CommentsState, Disabled, Empty, Ok

### Community 297 - "Community 297"
Cohesion: 0.67
Nodes (4): lyrics_fts FTS5 trigram table, Cari Lewat Lirik implementation plan, FTS5 index chosen over direct scan, search_lyrics command

### Community 298 - "Community 298"
Cohesion: 0.50
Nodes (4): runs-on, timeout-minutes, jobs, build

### Community 299 - "Community 299"
Cohesion: 0.50
Nodes (4): runs-on, timeout-minutes, jobs, build

### Community 300 - "Community 300"
Cohesion: 0.50
Nodes (4): env, MPV_DEV_SHA256, MPV_DEV_URL, MPV_DIR

### Community 301 - "Community 301"
Cohesion: 0.83
Nodes (3): bundle_deps_of(), elf64(), fix-appdir-tls.sh script

### Community 302 - "Community 302"
Cohesion: 0.67
Nodes (3): CARGO_INCREMENTAL, stream-health-local.sh script, smoke()

### Community 304 - "Community 304"
Cohesion: 0.67
Nodes (4): Microsoft DirectML 1.15.4, Karaoke (vocal removal) third-party notices, ONNX Runtime 1.24.4, UVR MDX-Net models

### Community 305 - "Community 305"
Cohesion: 0.50
Nodes (4): seek(), seekTo(), onSeekCommit(), onSeekCommit()

### Community 306 - "Community 306"
Cohesion: 0.83
Nodes (3): cancelRestore(), restoreTo(), settle()

### Community 307 - "Community 307"
Cohesion: 0.67
Nodes (3): Ask, Search, Write

## Ambiguous Edges - Review These
- `Limusic GitHub banner (crimson, lime logo, desktop mockup)` → `Desktop playlist page with sidebar library`  [AMBIGUOUS]
  website/src/assets/screen-playlist.webp · relation: conceptually_related_to

## Knowledge Gaps
- **348 isolated node(s):** `innertube`, `Anonymous`, `Unknown`, `Busy`, `Unavailable` (+343 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 4118 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **18 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `before_youtube()` connect `Community 83` to `Community 261`, `Community 166`, `Community 82`, `Community 307`, `Community 22`?**
  _High betweenness centrality (0.452) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Db` (e.g. with `native_chrome()` and `.load()`) actually correct?**
  _`Db` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `innertube`, `Anonymous`, `Unknown` to the rest of the system?**
  _348 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `UI Ikon dan Halaman Utama` be split into smaller, more focused modules?**
  _Cohesion score 0.012566508916873881 - nodes in this community are weakly interconnected._
- **Why does `scripts` connect `Community 261` to `Community 76`?**
  _High betweenness centrality (0.452) - this node is a cross-community bridge._
- **Should `Komponen UI (bits-ui)` be split into smaller, more focused modules?**
  _Cohesion score 0.021279182879377433 - nodes in this community are weakly interconnected._

### Low-confidence Hints
_AMBIGUOUS edges — the extractor was unsure. Verify before acting on these._

- **What is the exact relationship between `Limusic GitHub banner (crimson, lime logo, desktop mockup)` and `Desktop playlist page with sidebar library`?**
  _Edge tagged AMBIGUOUS (relation: conceptually_related_to) - confidence is low._