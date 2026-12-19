# Graph Report - Cthulhu-Git  (2026-12-19)

## Corpus Check
- 3 files · ~188,763 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 3481 nodes · 10120 edges · 138 communities (130 shown, 8 thin omitted)
- Extraction: 90% EXTRACTED · 10% INFERRED · 0% AMBIGUOUS · INFERRED: 1010 edges (avg confidence: 0.83)
- Token cost: 176,529 input · 0 output

## Community Hubs (Navigation)
- History table tests
- Window and worker tests
- Network and Settings tests
- Terminal session and prompt
- Git core: repository info
- Git security tests
- Unusual repository states
- Home screen
- Commit graph layout
- Log and diff parsing
- Repository read integration tests
- Changes panel and diffs
- Branch glow in history
- GitHub sign-in (UI)
- UI test support
- Open repository view
- Commit hover card
- Release workflow (release.yml)
- Settings field defaults tests
- Repository view tests
- Shared egui widgets
- Git discovery
- Interface fonts
- gh import and timeouts
- Settings screen and shell preview
- HTTP transport and limits
- Keychain worker messages
- Release notes 0.0.9
- Git execution and failures
- Terminal grid rendering
- Themes and palette
- Avatar resolution
- Co-author proptests
- Commit accounts from the API
- Shell session lifecycle
- Git discovery tests
- Settings file tests
- Reaping hung processes
- Fetch, pull and switch
- Terminal widget
- Keychain store and errors
- Background tasks
- User shell selection
- Integration git fixtures
- Branches and upstreams
- build.rs script
- Token only to api.github.com
- App folder picker and glances
- UI icons and app logo
- Avatar initials painting
- History rows
- App state (ui/mod)
- Terminal interaction tests
- Release notes 0.0.1-0.0.7
- Settings pages
- Settings file I/O
- Terminal keyboard
- Bundled fonts and licenses
- Avatar URLs
- Advisories workflow
- Interface and suite map docs
- Network and test isolation docs
- Settings documentation
- README and finding git
- Prompted token save
- UI actions and Home state
- Avatar image fetch and retries
- Sync commands
- PTY size
- Security invariants docs
- Terminal PTY bridge
- Graph lane painting
- Avatar disk cache
- Icon enum
- AGENTS.md rules
- Git child process tests
- Avatar lookups
- Git child command setup
- History column settings
- History row painting
- Release notes 0.0.8 and Meslo
- App settings save and fonts
- Sync results and history refresh
- GitHub API errors
- Hover read cache
- Graph sync (app)
- build.yml workflow
- Avatar service cache entries
- Avatar lookup outcomes
- Git failure classification
- build.yml steps
- CI workflow steps
- GitHub remote URLs
- Limits and security policy
- Git parser proptests
- CI workflow triggers
- Icon and text buttons
- Authors and co-authors
- Git version
- Git child capture and reaping
- Font resolution (FONTS.md)
- Home screenshot
- Linux packaging job
- build.yml dispatch inputs
- Terminal mouse reports
- Startup (main.rs)
- Graph lane allocation
- Avatar network workers
- Test rules and write-a-test skill
- Release process
- Repository view screenshot
- History column layout tests
- Themed navigation widgets
- Application icon
- Git core: repo and errors
- CI checks job
- Icon painting
- Bounded pipe reads
- Settings About page
- Icons doc (ICONS.md)
- CI test matrix
- Avatar lookup states
- Avatar image states
- Commit detail panel state
- Discovery inputs
- Stored token source
- Repository open and errors (app)
- Settings page enum
- Diff line kinds
- zizmor configuration
- Graph record parsing
- Release notes: safe.directory hint
- Release notes: terminal
- Release notes: branches sidebar
- CLAUDE.md import
- Cargo package

## God Nodes (most connected - your core abstractions)
1. `GitError` - 97 edges
2. `CthulhuApp` - 75 edges
3. `Palette` - 75 edges
4. `harness()` - 60 edges
5. `Git` - 57 edges
6. `Screen` - 55 edges
7. `Action` - 53 edges
8. `OpenedRepo` - 51 edges
9. `Cthulhu Git 0.0.9 release notes` - 48 edges
10. `TokenError` - 46 edges

## Surprising Connections (you probably didn't know these)
- `Cthulhu Git logo (assets/icon.svg)` --references--> `Cthulhu-Git app icon (512x512 SVG 'Cthulhu-Git submarino fusionado': the Cthulhu-Git mark set in an abyssal underwater scene inside a rounded-square frame)`  [EXTRACTED]
  README.md → assets/icon.svg
- `Bundled interface and terminal fonts listed in Settings → Appearance` --references--> `assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice)`  [INFERRED]
  docs/release-notes/v0.0.8.md → assets/fonts/meslo-lgs-nf/LICENSE.txt
- `Settings schema rules (serde alias, unknown fields ignored, no secrets)` --semantically_similar_to--> `Token never logged or shown; the client wipes its own copies`  [INFERRED] [semantically similar]
  docs/SETTINGS.md → AGENTS.md
- `Fetch, fast-forward pull and branch switch (no commit, push or stage yet)` --semantically_similar_to--> `No commit, push or stage`  [INFERRED] [semantically similar]
  README.md → docs/LIMITS.md
- `Folder dialog: XDG Desktop Portal backend or zenity fallback` --semantically_similar_to--> `FolderPicker (folder_picker.rs)`  [INFERRED] [semantically similar]
  README.md → docs/UI.md

## Import Cycles
- 1-file cycle: `src/ui/mod.rs -> src/ui/mod.rs`
- 1-file cycle: `src/ui/home.rs -> src/ui/home.rs`
- 1-file cycle: `src/ui/widgets.rs -> src/ui/widgets.rs`
- 1-file cycle: `src/ui/settings.rs -> src/ui/settings.rs`
- 1-file cycle: `src/github/http.rs -> src/github/http.rs`
- 1-file cycle: `src/git/reap.rs -> src/git/reap.rs`
- 2-file cycle: `src/ui/mod.rs -> src/ui/test_support.rs -> src/ui/mod.rs`
- 2-file cycle: `src/git/log.rs -> src/git/repo.rs -> src/git/log.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/remotes.rs -> src/git/mod.rs`
- 2-file cycle: `src/ui/home.rs -> src/ui/widgets.rs -> src/ui/home.rs`
- 2-file cycle: `src/ui/settings.rs -> src/ui/test_support.rs -> src/ui/settings.rs`
- 3-file cycle: `src/ui/hover.rs -> src/ui/mod.rs -> src/ui/test_support.rs -> src/ui/hover.rs`
- 3-file cycle: `src/ui/hover.rs -> src/ui/widgets.rs -> src/ui/test_support.rs -> src/ui/hover.rs`
- 3-file cycle: `src/ui/home.rs -> src/ui/test_support.rs -> src/ui/repo_view.rs -> src/ui/home.rs`
- 3-file cycle: `src/ui/mod.rs -> src/ui/test_support.rs -> src/ui/settings.rs -> src/ui/mod.rs`
- 3-file cycle: `src/ui/settings.rs -> src/ui/widgets.rs -> src/ui/test_support.rs -> src/ui/settings.rs`
- 3-file cycle: `src/ui/mod.rs -> src/ui/test_support.rs -> src/ui/terminal.rs -> src/ui/mod.rs`
- 3-file cycle: `src/ui/mod.rs -> src/ui/test_support.rs -> src/ui/repo_view.rs -> src/ui/mod.rs`
- 3-file cycle: `src/ui/repo_view.rs -> src/ui/widgets.rs -> src/ui/test_support.rs -> src/ui/repo_view.rs`
- 4-file cycle: `src/ui/hover.rs -> src/ui/task.rs -> src/ui/mod.rs -> src/ui/test_support.rs -> src/ui/hover.rs`

## Hyperedges (group relationships)
- **Cthulhu-Git app icon composition: abyssal background, skull mark, git-branch tentacles with commits, clipped by the rounded frame** — assets_icon, assets_icon_underwater_background, assets_icon_cthulhu_git_mark, assets_icon_git_branches, assets_icon_icon_frame [EXTRACTED 1.00]
- **Tag-triggered release pipeline** — docs_how_to_changelog_tag_triggered_release, docs_how_to_changelog_release_notes_files, docs_how_to_changelog_checklist, github_workflows_ci, github_workflows_release, github_workflows_build [EXTRACTED 1.00]
- **Theme resolution and application flow** — docs_themes_resolve, docs_themes_registry, docs_themes_apply, docs_themes_visuals, docs_themes_current, docs_themes_palette [EXTRACTED 1.00]
- **Lucide-static UI icon set (ISC license, 24x24, stroke=currentColor so the UI can tint them)** — assets_icons_arrow_down_to_line, assets_icons_arrow_left, assets_icons_circle_user_round, assets_icons_cloud_download, assets_icons_folder, assets_icons_git_branch, assets_icons_github, assets_icons_house, assets_icons_info, assets_icons_key_round, assets_icons_panel_left, assets_icons_panel_right, assets_icons_settings, assets_icons_terminal, assets_icons_type, assets_icons_x [EXTRACTED 1.00]
- **Stopping git and the shell with every process they started** — docs_release_notes_v0_0_6_timeout_process_group_kill, docs_release_notes_v0_0_6_terminal_session_shutdown, docs_release_notes_v0_0_9_windows_process_tree_kill, docs_release_notes_v0_0_9_no_recycled_pid_signal, docs_release_notes_v0_0_9_terminal_restart [INFERRED 0.85]
- **Repository config never runs code: hardening of every git child across releases** — docs_release_notes_v0_0_1_non_mutating_git, docs_release_notes_v0_0_3_branch_read_without_status, docs_release_notes_v0_0_3_inherited_history_guard, docs_release_notes_v0_0_6_git_env_scrub, docs_release_notes_v0_0_8_no_textconv_no_ext_diff, docs_release_notes_v0_0_9_partial_clone_no_connect, docs_release_notes_v0_0_9_no_relative_path_programs, docs_release_notes_v0_0_9_writes_require_dotgit [INFERRED 0.85]
- **Where the GitHub token may go and how its copies are handled** — docs_release_notes_v0_0_5_github_auth_token, docs_release_notes_v0_0_6_picture_url_redaction, docs_release_notes_v0_0_6_keychain_call_timeout, docs_release_notes_v0_0_8_keychain_late_result_discard, docs_release_notes_v0_0_9_token_host_allowlist, docs_release_notes_v0_0_9_github_error_without_url, docs_release_notes_v0_0_9_token_wiping, docs_release_notes_v0_0_9_gh_absolute_paths [INFERRED 0.85]
- **Tests kept off the runner's machine** — agents_dependency_injection, docs_network_transport, _agents_skills_write_a_test_skill_memory_keychain, _agents_skills_write_a_test_skill_test_shell, _agents_skills_write_a_test_skill_self_reexecution, _agents_skills_write_a_test_skill_test_fixtures [INFERRED 0.85]
- **GitHub token confinement to api.github.com** — agents_token_only_to_api_github_com, docs_network_redirect_allowlist, docs_network_http_rs, docs_testing_github_http_token_tests, security_client_promises [INFERRED 0.85]
- **Untrusted repository hardening** — security_repository_untrusted, agents_hardened_git_prefix, agents_read_no_protocol, agents_refuse_without_dot_git, docs_git_exec, tests_git_security [INFERRED 0.85]
- **Supported platforms (Linux, Windows, macOS)** — readme_platform_support, readme_linux_x86_64, readme_windows_x86_64, readme_macos_universal [EXTRACTED 1.00]
- **Requirements to build and run** — readme_rust_toolchain, readme_git_requirement, readme_linux_window_libraries, readme_folder_dialog_portal [EXTRACTED 1.00]
- **Repository states shown on Home cards** — docs_images_home_recent_repository_card, docs_images_home_upstream_sync_status, docs_images_home_detached_head_state, docs_images_home_unborn_branch_state [EXTRACTED 1.00]
- **Repository screen three-pane layout** — docs_images_repository_branch_sidebar, docs_images_repository_commit_history_table, docs_images_repository_commit_detail_panel, docs_images_repository_bottom_toolbar [EXTRACTED 1.00]

## Communities (138 total, 8 thin omitted)

### Community 0 - "History table tests"
Cohesion: 0.06
Nodes (129): HistoryGraph, FontService, a_co_author_is_not_given_the_authors_picture(), a_lit_lane_asks_for_frames_only_while_it_is_visible_and_focused(), a_reload_keeps_the_chosen_commit_and_its_changes_only_while_it_can_still_come_back(), a_tag_name_that_fits_is_painted_whole(), a_thousand_commits_show_the_cap_and_only_the_rows_in_view(), ada_notes() (+121 more)

### Community 1 - "Window and worker tests"
Cohesion: 0.07
Nodes (89): a_file_on_the_command_line_opens_home_with_the_error(), a_folder_outside_a_repository_shows_its_error_where_it_was_picked(), a_missing_folder_on_the_command_line_opens_home_with_the_error(), a_repository_that_lost_its_git_folder_does_not_turn_into_the_one_around_it(), a_save_that_fails_shows_in_settings(), a_switch_shows_where_head_landed_and_what_git_said(), an_opening_folder_holds_every_screen(), AppSettings (+81 more)

### Community 2 - "Network and Settings tests"
Cohesion: 0.06
Nodes (72): decode(), a_keychain_that_fails_leaves_the_token_to_be_removed(), a_saved_token_cannot_be_undone_back_into_the_field(), about_puts_the_copyright_opposite_copy_version_info(), about_shows_the_commit_and_a_repository_url_without_a_token(), appearance_and_terminal_offer_different_bundled_faces(), arb_issue_text(), assert_crc_matches_real_png() (+64 more)

### Community 3 - "Terminal session and prompt"
Cohesion: 0.04
Nodes (51): a_session_that_cannot_be_read_is_never_swept(), alacritty_terminfo_installed(), cell_holds_prompt(), conpty_program(), DETAIL_MIN_HEIGHT, DIM_FACTOR, grid_i32(), GridSize (+43 more)

### Community 4 - "Git core: repository info"
Cohesion: 0.06
Nodes (61): Shows repository name, root folder and branch (no commits, detached HEAD), OVERRIDE_VAR, env_names_match(), Git, GitError, Broken, Command, InsideGitDir (+53 more)

### Community 5 - "Git security tests"
Cohesion: 0.07
Nodes (65): pull_ff_only(), assert_recorded_pid_is_dead(), a_finished_git_returns_while_a_grandchild_holds_stdout(), a_huge_rev_parse_output_is_refused_not_used_as_a_root(), a_repository_planted_in_a_clone_refuses_every_write(), assert_branch_graph_keeps_commit(), assert_child_opens(), assert_did_not_run() (+57 more)

### Community 6 - "Unusual repository states"
Cohesion: 0.09
Nodes (39): switch_branch(), a_bare_repository_opens_at_its_git_dir(), a_corrupt_head_does_not_open(), a_detached_head_opens_whatever_git_warns(), a_detached_head_opens_when_its_history_is_broken(), a_folder_name_ending_in_cr_or_lf_keeps_its_root(), a_folder_that_may_not_be_entered_is_not_blamed_on_git(), a_folder_with_a_quote_and_a_space_opens() (+31 more)

### Community 7 - "Home screen"
Cohesion: 0.08
Nodes (55): a_card_name_stops_before_its_remove_button(), a_card_shows_the_branch_the_commit_and_the_upstream(), a_short_window_scrolls_the_brand_to_its_last_banner(), BRANCH_ICON, branch_line(), BRAND_PANEL, card_body(), CARD_GAP (+47 more)

### Community 8 - "Commit graph layout"
Cohesion: 0.08
Nodes (53): Commit graph: one colored lane per checked branch, joining where histories meet, Neighboring branches get distinct graph colors; checked-out branch keeps the first, a_checked_main_is_principal_ahead_of_detached_head(), a_late_sidebar_row_repeats_a_slot_without_taking_the_principal_color(), a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author(), a_merge_opens_a_lane_and_shifts_the_ones_to_its_right(), a_parent_cycle_is_laid_out_once(), a_parent_outside_the_list_does_not_leave_a_dangling_lane() (+45 more)

### Community 9 - "Log and diff parsing"
Cohesion: 0.07
Nodes (52): Co-authored-by trailers shown in the Author column (+N for more), commit_glance_reads_the_date_and_the_whole_subject(), is_local_stamp(), parse_commit_glance(), a_long_message_is_cut_on_a_character_and_a_long_diff_says_so(), a_unit_separator_inside_the_author_name_stays_in_the_name(), commit_detail_keeps_a_nul_inside_the_message(), commit_detail_lists_co_authors_without_the_author() (+44 more)

### Community 10 - "Repository read integration tests"
Cohesion: 0.12
Nodes (40): branch_graph(), commit_hover(), file_diff(), is_commit_oid(), latest_commit(), opened_history(), sidebar_tips(), a_branch_whose_name_or_hash_is_also_a_tag_head_or_file_still_opens() (+32 more)

### Community 11 - "Changes panel and diffs"
Cohesion: 0.07
Nodes (30): Changes list shows each file's name first, then its folder; renames read 'new name (was old path)', CommitFile, CommitHover, CommitStats, stats_from_files(), a_cut_patch_shows_the_notice_and_its_lines(), a_long_line_scrolls_to_its_end(), Changes (+22 more)

### Community 12 - "Branch glow in history"
Cohesion: 0.04
Nodes (50): AUTHOR_MIN, AVATAR, AVATAR_STEP, BRANCH_MIN, CELL_PAD, CHIP_ICON, CHIP_LIT_BOOST, CHIP_PAD (+42 more)

### Community 13 - "GitHub sign-in (UI)"
Cohesion: 0.10
Nodes (29): github icon (Lucide v1.0.0, ISC, older than the other icons' v1.49.0): Octocat head-and-tail outline, a_delete_clears_the_keychain_flag_only_when_it_worked(), a_failed_check_says_why(), a_failed_save_says_the_token_is_not_saved_and_keeps_the_flag(), a_saved_token_is_verified_once_against_the_user_endpoint(), a_saved_token_the_keychain_does_not_give_is_unread(), an_unreadable_settings_file_does_not_claim_the_keychain(), Change (+21 more)

### Community 14 - "UI test support"
Cohesion: 0.11
Nodes (38): commit(), a_bidi_branch_name_stays_inside_the_bottom_bar(), a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window(), assert_in_window(), bottom_bar_buttons(), fetch_and_pull_sit_beside_the_branch_name(), leaving_the_terminal_any_way_reads_the_repository_again(), the_folder_button_browses_once_and_ignores_a_second_click_while_busy() (+30 more)

### Community 15 - "Open repository view"
Cohesion: 0.10
Nodes (40): RepoContext, AvatarService, Job, CachedCommit, branch(), branch_menu(), branch_metrics(), branch_row() (+32 more)

### Community 16 - "Commit hover card"
Cohesion: 0.09
Nodes (35): a_plain_address_opens_mail_and_any_other_stays_text(), AUTHOR_AVATAR, avatar(), branch_chips(), card(), CARD_WIDTH, CardContext, CO_AUTHOR_AVATAR (+27 more)

### Community 17 - "Release workflow (release.yml)"
Cohesion: 0.05
Nodes (45): needs, uses, with, concurrency, group, env, ACTIONLINT_VERSION, CARGO_TERM_COLOR (+37 more)

### Community 18 - "Settings field defaults tests"
Cohesion: 0.09
Nodes (27): a_bad_column_keeps_only_its_own_default(), bad_font_field_keeps_the_theme(), default_author_avatars(), default_path_is_the_settings_file_the_readme_names(), default_terminal_hidden(), forgetting_the_last_repository_or_a_recent(), history_columns_round_trip_and_stay_independent(), hostile_font_ids_round_trip_and_unknown_names_stay_stored() (+19 more)

### Community 19 - "Repository view tests"
Cohesion: 0.16
Nodes (35): ListedBranch, a_branch_named_like_an_option_is_passed_through_unchanged(), a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name(), assert_marked_current(), assert_no_checkout(), assert_only_checkout(), bottom_row_nodes(), branch_menu_repo() (+27 more)

### Community 20 - "Shared egui widgets"
Cohesion: 0.08
Nodes (22): brand_block(), FOLDER_BUSY, WINDOW_SIZE, current(), a_centered_column_has_the_same_room_on_each_side(), ACTION_BUTTON, bar_frame(), centered_column() (+14 more)

### Community 21 - "Git discovery"
Cohesion: 0.08
Nodes (36): Git discovery: CTHULHU_GIT, then PATH, then per-platform install locations, 'Git did not answer' when git --version takes too long; a Git that does not run is named with its error, a_relative_override_is_anchored_to_the_process_directory(), a_version_probe_that_times_out_is_not_a_missing_git(), anchored_override(), Candidates, duplicate_locations_are_searched_once(), EXE_NAME (+28 more)

### Community 22 - "Interface fonts"
Cohesion: 0.09
Nodes (29): BUILTIN_TERMINAL_ID, DEFAULT_TERMINAL_ID, DEFAULT_UI_ID, definitions(), DEPARTURE_SIZE, EGUI_EMOJI_ID, every_face_pair_builds_both_chains_without_clobbering_the_other(), Face (+21 more)

### Community 23 - "gh import and timeouts"
Cohesion: 0.08
Nodes (26): a_grandchild_holding_stdout_does_not_pin_the_wait(), a_hung_child_is_killed_after_the_timeout(), a_keychain_failure_keeps_its_reason_in_the_right_sentence(), arb_token_input(), find_gh(), gh_cli_token(), gh_fallbacks(), gh_is_found_only_on_absolute_path_entries() (+18 more)

### Community 24 - "Settings screen and shell preview"
Cohesion: 0.07
Nodes (30): ABOUT_LOGO, BAR_TITLE_SIZE, BETWEEN_CARDS, BODY_SIZE, BUTTON_MIN, COLUMN_SPACING, field_font(), HELP_SIZE (+22 more)

### Community 25 - "HTTP transport and limits"
Cohesion: 0.09
Nodes (20): a_body_over_the_cap_is_an_error_not_a_truncation(), a_read_error_is_not_a_short_body(), a_ureq_error_keeps_its_class_when_the_body_reader_wraps_it(), classify_io(), classify_ureq(), HttpError, Connect, NotAllowed (+12 more)

### Community 26 - "Keychain worker messages"
Cohesion: 0.10
Nodes (23): Gone, a_saved_token_loads_until_it_is_deleted(), CommitBook, Job, KeychainReply, Finished, Loaded, Kind (+15 more)

### Community 27 - "Release notes 0.0.9"
Cohesion: 0.06
Nodes (20): GitHub Auth: optional read-only token in Keychain, Credential Manager or Secret Service, GitHub CLI token import skips non-executable files and looks in ~/.local/bin, Switch the checked-out local branch: git switch --no-guess (Git 2.23+) or verified git checkout, Cthulhu Git 0.0.9 release notes, A disabled button says why on hover, Clear errors for an unreadable .git folder and for opening a .git folder itself, A folder that fails to open leaves the open repository on screen with the error, Window appears within a second, showing Home while a slow last repository opens (+12 more)

### Community 28 - "Git execution and failures"
Cohesion: 0.07
Nodes (24): a_read_error_is_not_an_empty_success(), COMMAND_TIMEOUT, dubious_ownership_path(), echo_start(), error_messages_name_the_override_variable(), format_not_found(), format_unsafe(), BadOverride (+16 more)

### Community 29 - "Terminal grid rendering"
Cohesion: 0.09
Nodes (21): alacritty_window_vars(), ansi_color(), cell_rect(), close_all(), dim(), Mark, Beam, mark() (+13 more)

### Community 30 - "Themes and palette"
Cohesion: 0.12
Nodes (24): THEMES.md (theme logic map), Add a theme procedure, Add a color role procedure, theme::apply (activates a theme in the egui context), theme::current (active theme for views), Dark theme (src/ui/theme/dark.rs THEME), Graph lane colors (index 0 principal branch, #3794FF in dark theme), Palette (named color roles) (+16 more)

### Community 31 - "Avatar resolution"
Cohesion: 0.17
Nodes (27): auth_value(), a_commit_lookup_settles_the_person_unless_it_failed_for_now(), a_listing_that_fails_for_now_is_tried_again_for_the_next_person(), a_mailmapped_author_is_found_through_their_commit(), a_new_token_forgets_what_the_api_said(), a_new_token_lifts_a_rate_limit_pause(), a_paused_api_is_provisional_and_says_when_to_retry(), a_private_repository_without_a_token_is_not_asked_again() (+19 more)

### Community 32 - "Co-author proptests"
Cohesion: 0.13
Nodes (25): arb_bytes(), arb_coauthor_line(), arb_commit(), arb_email_addr(), arb_field_name(), arb_key(), arb_oid(), arb_person() (+17 more)

### Community 33 - "Commit accounts from the API"
Cohesion: 0.12
Nodes (20): ApiUser, commit_accounts(), commit_accounts_builds_the_list_url_and_refuses_odd_shas(), commit_listings_with_nulls_missing_fields_or_no_array(), CommitAccount, CommitAccounts, CommitIdents, Ident (+12 more)

### Community 34 - "Shell session lifecycle"
Cohesion: 0.14
Nodes (22): a_shell_is_resized_only_while_it_lives(), apply_key(), bracketed(), child_relative_shell_does_not_execute_a_planted_binary(), close_all_stops_the_shell_before_it_returns(), closing_an_exited_shell_spares_the_process_that_took_its_pid(), copy_selection(), dropped_shell_kills_a_job_that_left_the_session() (+14 more)

### Community 35 - "Git discovery tests"
Cohesion: 0.18
Nodes (29): discover_with(), DiscoverInputs, inputs(), become_setsid_sleeper(), a_git_that_does_not_run_is_named(), a_git_whose_stderr_a_setsid_helper_holds_returns_its_output_if_it_succeeded(), a_relative_override_runs_the_git_in_the_start_directory(), a_silent_git_on_path_is_skipped_for_the_next_one() (+21 more)

### Community 36 - "Settings file tests"
Cohesion: 0.13
Nodes (20): strip_acls(), a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is(), a_directory_at_the_settings_path_is_an_error(), a_null_recent_list_loads_empty(), a_read_only_folder_is_a_write_error(), a_save_replaces_what_it_finds_without_writing_through_it(), a_utf8_bom_before_the_json_still_loads(), assert_parse() (+12 more)

### Community 37 - "Reaping hung processes"
Cohesion: 0.11
Nodes (20): descendant_pids(), group_leader(), is_descendant(), kill_descendants(), kill_group(), kill_group_of(), killing_the_group_after_the_leader_has_exited_stops_what_is_left(), MAX_PPID_STEPS (+12 more)

### Community 38 - "Fetch, pull and switch"
Cohesion: 0.10
Nodes (23): Fetch the upstream and fast-forward-only Pull next to the current branch, a_unicode_space_git_accepts_is_a_legal_branch_name(), assert_switch_args(), branch_name_is_switchable(), checkout_args_end_the_options_before_the_branch(), checkout_args_reject_dotdot_newline_and_check_ref_format(), config_values(), fetch() (+15 more)

### Community 39 - "Terminal widget"
Cohesion: 0.13
Nodes (27): adopt_starting(), an_exited_shell_offers_a_restart_only_in_the_strip(), begin_shell(), begin_test_shell(), clamp_fraction(), drag_split(), end_test_shell(), exited_prompt() (+19 more)

### Community 40 - "Keychain store and errors"
Cohesion: 0.14
Nodes (17): a_keychain_whose_store_panicked_says_its_worker_stopped(), a_save_does_not_write_when_the_stored_value_cannot_be_read(), discarded_error(), Keychain, store_error(), SystemKeychain, TokenError, Failed (+9 more)

### Community 41 - "Background tasks"
Cohesion: 0.09
Nodes (8): Folder button on the repository and Settings bars opens the system dialog, History graph loads on a worker ('Opening history…') so bars are ready first, FolderPicker, a_worker_that_panics_stops_and_wakes_the_window(), Stopped, Task<T>, Wake, Wake<T>

### Community 42 - "User shell selection"
Cohesion: 0.10
Nodes (29): assert_windows_shell(), bare_shell(), chosen_unix_shell(), chosen_unix_shell_with(), ensure_cwd(), env_name_is_safe(), HostOs, Linux (+21 more)

### Community 43 - "Integration git fixtures"
Cohesion: 0.11
Nodes (18): only_a_name_git_lists_lossy_is_said_to_be_not_utf8(), git_command(), git_output(), hermetic_git(), init_main(), isolate(), KEPT_GIT_VARS, process_is_alive() (+10 more)

### Community 44 - "Branches and upstreams"
Cohesion: 0.14
Nodes (29): Branch, branches(), classify_upstream(), commit_count(), committer_time_is_unix_seconds_or_absent(), counts_are_unsigned_integers(), current_branch_is_first_and_unborn_is_inserted(), detached_head_marks_no_branch_current() (+21 more)

### Community 45 - "build.rs script"
Cohesion: 0.12
Nodes (20): embed_source_revision(), embed_windows_resources(), git_executable(), git_line(), GIT_PROGRAM, ICON_SVG, load_svg(), main() (+12 more)

### Community 46 - "Token only to api.github.com"
Cohesion: 0.15
Nodes (21): a_redirect_chain_sends_the_token_only_to_the_api(), ALLOWED, allowed_host(), ALLOWED_HOSTS, API_HOST, API_VERSION, assert_token_only_on_api(), FakeTransport (+13 more)

### Community 47 - "App folder picker and glances"
Cohesion: 0.12
Nodes (12): Context, browse_opens_one_dialog_beside_the_last_repository(), CthulhuApp, GlanceMsg, GlanceScan, GraphLoad, Opening, scan_glances() (+4 more)

### Community 48 - "UI icons and app logo"
Cohesion: 0.08
Nodes (20): arrow-down-to-line icon (Lucide v1.49.0, ISC): downward arrow onto a baseline, arrow-left icon (Lucide v1.49.0, ISC): left-pointing back arrow, circle-user-round icon (Lucide v1.49.0, ISC): user head and shoulders inside a circle (avatar), cloud-download icon (Lucide v1.49.0, ISC): cloud with a downward arrow, folder icon (Lucide v1.49.0, ISC): closed file folder, house icon (Lucide v1.49.0, ISC): house with a door (Home), info icon (Lucide v1.49.0, ISC): letter i inside a circle, key-round icon (Lucide v1.49.0, ISC): key with a round bow (+12 more)

### Community 49 - "Avatar initials painting"
Cohesion: 0.10
Nodes (15): a_person_keeps_one_color_and_people_spread_over_the_lanes(), first_letter(), IMAGE_TTL, initials(), initials_color(), initials_use_the_first_and_last_words(), MAX_DECODE_BYTES, MAX_SIDE (+7 more)

### Community 50 - "History rows"
Cohesion: 0.19
Nodes (25): GraphRow, author_cell(), clear_selected_commit(), click_commit(), column_mins(), divider_id(), empty_history(), focus_target_id() (+17 more)

### Community 51 - "App state (ui/mod)"
Cohesion: 0.12
Nodes (16): a_failed_load_says_why_settings_will_not_be_saved(), a_save_keeps_what_another_window_wrote(), Asked, avatar_cache_dir(), branch(), checked_when_opened(), checking_main_makes_it_the_principal_lane(), HISTORY_LIMIT (+8 more)

### Community 52 - "Terminal interaction tests"
Cohesion: 0.22
Nodes (21): a_drag_selects_from_the_side_it_starts_on(), asked(), BUTTONS, check_sent(), click(), Paste, copied(), drag() (+13 more)

### Community 53 - "Release notes 0.0.1-0.0.7"
Cohesion: 0.18
Nodes (25): Cthulhu Git 0.0.1 release notes, Git 2.15 or newer required (never bundled), Linux packages need glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40), App icon in the Dock, Finder, Windows taskbar/Explorer and Linux menus, Release downloads: universal macOS dmg, Windows x86-64 zip, Linux AppImage, .deb, .rpm, .tar.gz with checksums.txt, Unsigned macOS app (Open Anyway, or xattr -dr com.apple.quarantine), Cthulhu Git 0.0.2 release notes, One swappable dark theme for all screens (+17 more)

### Community 54 - "Settings pages"
Cohesion: 0.23
Nodes (21): appearance_page(), body(), centered_text(), choice_builtin(), choice_row(), colored(), github_page(), help() (+13 more)

### Community 55 - "Settings file I/O"
Cohesion: 0.12
Nodes (10): Settings file: theme, last repository (reopened on launch) and recents, Settings saved by Windows Notepad load (UTF-8 BOM, null recents), FILE_NAME, has_interior_newline(), is_hidden(), MAX_FONT_NAME_BYTES, MAX_RECENT_REPOSITORIES, sanitize_font_name() (+2 more)

### Community 56 - "Terminal keyboard"
Cohesion: 0.14
Nodes (20): alt_letter_key_is_redundant(), Clipboard, Copy, clipboard_key(), consumes(), control_code(), csi_tilde(), cursor_key() (+12 more)

### Community 57 - "Bundled fonts and licenses"
Cohesion: 0.16
Nodes (22): assets/fonts/aspekta/OFL.txt (font licence notice), Aspekta font (Reserved Font Name "Aspekta"), Ivo Dolenc (Aspekta copyright holder, 2025), assets/fonts/departure-mono/OFL.txt (font licence notice), Helena Zhang (copyright holder, 2022–2024), assets/fonts/ibm-plex-sans/OFL.txt (font licence notice), IBM Corp. (Plex copyright holder, 2017), IBM Plex font (Reserved Font Name "Plex") (+14 more)

### Community 58 - "Avatar URLs"
Cohesion: 0.13
Nodes (17): Author avatars from GitHub and Gravatar, cached, initials as fallback, A slow picture tries the next URL instead of being remembered as missing, Avatars asked again after a rate limit, server error or dropped connection; rate-limit wait capped at a day, api_avatars_get_the_size_parameter(), AVATAR_PX, cursor_agent_is_a_known_account(), direct_avatar_url(), github_user_avatar() (+9 more)

### Community 59 - "Advisories workflow"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group, jobs (+13 more)

### Community 60 - "Interface and suite map docs"
Cohesion: 0.17
Nodes (19): every_interface_face_draws_* glyph tests, proptest conventions (prop_assert!, 64 cases, failures as named rows), Self re-execution to isolate an inherited environment or working directory, Co-authored-by trailer parsing (matched like VS Code), Reading the history (graph.rs, log.rs): one git log, 1001 commits, 300 tips, src/ui/app_tests.rs and app_tests/workers.rs, tests/discover.rs and src/git/discover.rs, Parser proptests (proptest_tests.rs, author_tests.rs) (+11 more)

### Community 61 - "Network and test isolation docs"
Cohesion: 0.14
Nodes (20): Keep tests off the runner's machine (settings, network, keychain, gh, shell), memory_keychain() for GitHubAuth tests, plain_sh() and terminal::begin_test_shell, GitHub token sent only to api.github.com over HTTPS, Co-authors not looked up by commit on the GitHub API, GIF avatars not decoded, Avatar requests (avatars.githubusercontent.com, github.com, gravatar.com), AvatarService::disabled() under cfg!(test) (+12 more)

### Community 62 - "Settings documentation"
Cohesion: 0.16
Nodes (17): Token never logged or shown; the client wipes its own copies, SETTINGS.md (settings logic map), Add a setting procedure, eframe app.ron (window position, zoom, layout memory), Avatar cache (.img kept 7 days, .miss kept 1 day), Settings fields (theme, recents, sidebars, fonts, columns, avatars, token flag), Per-OS settings.json location (directories::ProjectDirs), CthulhuApp::font_preview (32-row preview shell) (+9 more)

### Community 63 - "README and finding git"
Cohesion: 0.12
Nodes (20): bin crate (src/main.rs, src/ui/), CTHULHU_GIT override, Finding Git (discover.rs), Known install locations per platform (Xcode stub skipped), No commit, push or stage, Manual checks (folder dialog per OS, how the window looks), FolderPicker (folder_picker.rs), Fetch, fast-forward pull and branch switch (no commit, push or stage yet) (+12 more)

### Community 64 - "Prompted token save"
Cohesion: 0.23
Nodes (7): a_late_save_does_not_overwrite_a_newer_delete(), a_timed_out_save_never_keeps_its_token(), late_save(), lock(), Save, Prompted, Shelf

### Community 65 - "UI actions and Home state"
Cohesion: 0.10
Nodes (19): Action, Browse, Checkout, CloseSettings, Fetch, ForgetRecent, Home, Open (+11 more)

### Community 66 - "Avatar image fetch and retries"
Cohesion: 0.15
Nodes (16): a_rate_limit_or_server_error_is_retried_and_a_404_is_not(), authenticated_user(), fetch_image(), FetchError, Failed, Missing, Unavailable, GitHubUser (+8 more)

### Community 67 - "Sync commands"
Cohesion: 0.13
Nodes (11): left_behind(), run_sync(), SyncCommand, Checkout, Fetch, Pull, Reload, SyncKind (+3 more)

### Community 68 - "PTY size"
Cohesion: 0.14
Nodes (13): a_pointer_hits_the_cell_under_it(), child_can_be_resized(), clamp_cell_px(), fits_alacritty(), grid_metrics(), Metrics, only_a_running_child_can_be_resized(), px() (+5 more)

### Community 69 - "Security invariants docs"
Cohesion: 0.18
Nodes (17): Inherited GIT_* variables scrubbed (except SSH and askpass), Hardened git prefix (repository config never runs code on a read), Reads allowed no protocol (empty GIT_ALLOW_PROTOCOL, GIT_NO_LAZY_FETCH), Fetch, pull and switch refuse a repository without a .git, Security invariants, Settings file never corrupted, overwritten after a failed load, or written through a symlink, Git output, HTTP bodies and images capped in size, Running Git (exec.rs) (+9 more)

### Community 70 - "Terminal PTY bridge"
Cohesion: 0.13
Nodes (9): Bridge, Closer, Notice, Color, Copy, Exited, Size, Write (+1 more)

### Community 71 - "Graph lane painting"
Cohesion: 0.26
Nodes (11): add_crest_disc(), add_crest_segment(), add_glow_disc(), add_glow_segment(), add_rings(), chip_fill(), crest_color(), glow_color() (+3 more)

### Community 72 - "Avatar disk cache"
Cohesion: 0.22
Nodes (13): a_miss_counts_for_the_token_it_was_read_under(), avatar_cache_does_not_follow_temp_symlink(), Cached, Image, Miss, Unknown, DiskCache, fresh() (+5 more)

### Community 73 - "Icon enum"
Cohesion: 0.12
Nodes (16): Icon, ArrowDownToLine, ArrowLeft, CircleUserRound, CloudDownload, Folder, GitBranch, GitHub (+8 more)

### Community 74 - "AGENTS.md rules"
Cohesion: 0.14
Nodes (11): check-other-targets skill, Cross-target clippy and check (x86_64-pc-windows-gnu, x86_64-apple-darwin), ring needs a C compiler per target (MinGW-w64, osxcross), AGENTS.md agent instructions, CI commands (fmt, clippy, test, deny, shear) on Linux, macOS and Windows, Timed-out git killed with its process group or tree (taskkill), lib crate (src/lib.rs: git/, github/, settings.rs), Git timeouts (60 s reads, 1 s version, 3 min writes) (+3 more)

### Community 75 - "Git child process tests"
Cohesion: 0.18
Nodes (13): write_executable(), a_git_that_cannot_start_is_not_blamed_on_the_folder(), a_hung_git_is_killed_with_its_children_after_the_timeout(), child_records_git_no_lazy_fetch(), git_no_lazy_fetch_is_set_without_overriding_a_parent_value(), link_fake(), missing_workdir_is_not_a_spawn_error(), record_git_runs() (+5 more)

### Community 76 - "Avatar lookups"
Cohesion: 0.18
Nodes (8): a_lookup_ends_with_a_picture_a_miss_or_a_retry(), lanterns(), lock(), pending(), person(), settle(), the_last_of_several_token_changes_is_the_one_applied(), until_applied()

### Community 77 - "Git child command setup"
Cohesion: 0.19
Nodes (12): a_git_child_never_prompts_on_the_terminal(), apply_child_path(), capture_in(), command(), git_child_path(), git_child_path_drops_relative_entries_and_appends_missing_extras(), GitOutput, joined() (+4 more)

### Community 78 - "History column settings"
Cohesion: 0.15
Nodes (12): HistoryColumns, .RANGE, lenient_columns(), Column, .ALL, Author, Branch, Graph (+4 more)

### Community 79 - "History row painting"
Cohesion: 0.22
Nodes (12): branch_chip(), BranchChip, ColumnLayout, content(), elided(), history_row(), lane_center(), paint_lanes() (+4 more)

### Community 80 - "Release notes 0.0.8 and Meslo"
Cohesion: 0.14
Nodes (11): Apache License 2.0, assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice), assets/fonts/meslo-lgs-nf/NOTICE.txt (font licence notice), André Berg (copyright holder, 2009, 2010, 2013), Settings window: terminal font family from installed fonts with a preview, Settings as a list of pages: Terminal, History, GitHub Auth, About; font browser as a modal, Cthulhu Git 0.0.8 release notes, A .git gitfile pointing nowhere is reported as not a repository, also on Git 2.56 (+3 more)

### Community 81 - "App settings save and fonts"
Cohesion: 0.17
Nodes (8): Settings, a_change_that_was_not_saved_goes_in_with_the_next_save(), app_for_save(), app_saving(), blocked_load_path(), failed_load_never_overwrites_settings_file(), the_keychain_flag_follows_the_token_into_the_settings_file(), Unreadable<'a>

### Community 82 - "Sync results and history refresh"
Cohesion: 0.20
Nodes (15): CommitDetail, a_failed_history_is_read_again_after_a_sync_that_worked(), a_failed_read_says_why_until_one_works(), a_sync_result_lands_only_on_the_repository_that_ran_it(), an_opened_repository_shows_its_history_opening_at_once(), apply_refresh(), JobError, Git (+7 more)

### Community 83 - "GitHub API errors"
Cohesion: 0.14
Nodes (14): ApiError, Forbidden, Http, Malformed, NotFound, RateLimited, Status, Unauthorized (+6 more)

### Community 84 - "Hover read cache"
Cohesion: 0.25
Nodes (8): a_failed_read_is_asked_again_after_a_good_sync_or_a_while(), a_refresh_asks_again_and_shows_the_old_answer_meanwhile(), Cached, Failed, Pending, Ready, Reads<K, V, W>, the_cache_forgets_the_oldest_commits()

### Community 85 - "Graph sync (app)"
Cohesion: 0.23
Nodes (10): a_history_adds_its_failure_to_the_banner_until_it_loads(), a_history_is_opening_only_while_a_branch_is_checked(), going_back_from_a_failed_history_clears_it_and_asks_again(), load_history(), opening_a_repository_does_not_wait_for_the_history_of_the_last(), repo_on_screen(), Screen, Home (+2 more)

### Community 86 - "build.yml workflow"
Cohesion: 0.13
Nodes (14): env, CARGO_TERM_COLOR, LABEL, MACOSX_DEPLOYMENT_TARGET, RESVG_VERSION, jobs, macos, env (+6 more)

### Community 87 - "Avatar service cache entries"
Cohesion: 0.17
Nodes (11): a_disabled_service_never_queues_work(), a_new_token_forgets_only_what_it_may_change(), Entry, Missing, MissingWithoutRepo, Pending, Ready, Retry (+3 more)

### Community 88 - "Avatar lookup outcomes"
Cohesion: 0.13
Nodes (15): End, Missing, MissingWithoutRepo, Picture, RetryLater, RetryNow, Host, Api (+7 more)

### Community 89 - "Git failure classification"
Cohesion: 0.22
Nodes (13): a_dubious_path_outside_cwd_is_not_offered(), classify_failure(), dubious_ownership_reports_repository_root(), encloses(), NotARepository, UnsafeRepository, host_abs(), is_not_a_repository_message() (+5 more)

### Community 90 - "build.yml steps"
Cohesion: 0.23
Nodes (14): steps, steps, name, run, shell, uses, with, steps (+6 more)

### Community 91 - "CI workflow steps"
Cohesion: 0.20
Nodes (14): steps, ACTIONLINT_VERSION, MACOSX_DEPLOYMENT_TARGET, env, if, name, run, shell (+6 more)

### Community 92 - "GitHub remote URLs"
Cohesion: 0.30
Nodes (12): builds_links(), github_authority(), github_repo(), is_github_host(), parse_github_url(), parses_the_github_url_forms(), picks_upstream_then_origin_then_the_first_github_remote(), rejects_other_hosts_and_unsafe_paths() (+4 more)

### Community 93 - "Limits and security policy"
Cohesion: 0.21
Nodes (13): Docs map, Limits of this version, Non-Unicode repository paths not remembered, Packaging limits (portable Windows zip, unsigned Mac app, Linux x86-64 glibc 2.39), Deleted repository stays in the recent list, One theme, no theme picker, Fetch, pull and switch run the repository's config, Home screen (+5 more)

### Community 94 - "Git parser proptests"
Cohesion: 0.21
Nodes (5): SHORT_OID_LEN, arb_stderr(), arb_text(), arb_version_input(), proptest_config()

### Community 95 - "CI workflow triggers"
Cohesion: 0.15
Nodes (12): concurrency, cancel-in-progress, group, env, CARGO_TERM_COLOR, RUST_BACKTRACE, name, on (+4 more)

### Community 96 - "Icon and text buttons"
Cohesion: 0.31
Nodes (9): hover_tip_frame(), icon_button(), icon_button_blocked(), icon_button_min_size(), icon_button_width(), icon_text_button(), icon_text_button_width(), icon_text_min_size() (+1 more)

### Community 97 - "Authors and co-authors"
Cohesion: 0.29
Nodes (10): fold_as_recorded(), fold_co_authors_email_case_name_alias_and_empty_name(), author_and_co_authors(), email_key(), fold_with_recorded(), folding_a_million_author_aliases_keeps_every_email(), parse_co_authors(), parse_name_and_email() (+2 more)

### Community 98 - "Git version"
Cohesion: 0.18
Nodes (8): apple_suffix_is_not_read_as_a_version_component(), GitVersion, is_prerelease(), parses_plain_version(), parses_windows_suffix(), release_candidate_does_not_meet_the_floor(), version(), version_floor_is_2_15()

### Community 99 - "Git child capture and reaping"
Cohesion: 0.23
Nodes (11): capture(), classify_spawn_error(), NotADirectory, Spawn, UnreadableFolder, has_exited(), output_limit(), reap() (+3 more)

### Community 100 - "Font resolution (FONTS.md)"
Cohesion: 0.36
Nodes (10): FONTS.md (bundled font faces map), Add a face procedure, Bundled font faces (assets/fonts/), FontService::sync (installs both choices with one set_fonts), Noto Color Emoji (in front of egui's Noto Emoji), fonts::resolve_terminal (fallback meslo-lgs-nf; builtin monospace), fonts::resolve_ui (unknown id falls back to ubuntu), TERMINAL_FACES terminal catalog (Meslo LGS NF default) (+2 more)

### Community 101 - "Home screenshot"
Cohesion: 0.18
Nodes (12): Home Screen Screenshot, Detached HEAD State, Home Sidebar (logo, name, version 0.0.9, actions), Open repository... Button, Recent Repositories Grid, Recent Repository Card (name, path, branch, sync state, last commit, remove), Settings Button, Unborn Branch State (no commits yet) (+4 more)

### Community 102 - "Linux packaging job"
Cohesion: 0.17
Nodes (12): APPIMAGETOOL_VERSION, TARGET, linux, windows, env, name, runs-on, timeout-minutes (+4 more)

### Community 103 - "build.yml dispatch inputs"
Cohesion: 0.17
Nodes (12): label, retention-days, description, required, type, on, workflow_call, default (+4 more)

### Community 104 - "Terminal mouse reports"
Cohesion: 0.29
Nodes (9): button_code(), CellHit, handle_pointer(), hit_at(), motion_code(), mouse_report(), mouse_reports_take_the_encoding_the_program_asked_for(), report() (+1 more)

### Community 105 - "Startup (main.rs)"
Cohesion: 0.29
Nodes (7): Launch arguments starting with '-' (Finder's -psn_…) ignored, finder_process_serial_number_is_not_a_repository_path(), main(), startup_folder(), version_flag(), version_flag_is_exact_so_main_can_exit_before_the_leading_dash_rule(), window_icon()

### Community 106 - "Graph lane allocation"
Cohesion: 0.29
Nodes (8): kept_parents(), Lane, Placeholder, Waiting, lane_waiting_for(), layout_row(), occupy(), tip_labels()

### Community 107 - "Avatar network workers"
Cohesion: 0.20
Nodes (7): Net, Reply, LimitEnded, Picture, Status, TimedOut, Shared

### Community 108 - "Test rules and write-a-test skill"
Cohesion: 0.27
Nodes (7): egui_kittest conventions (query_all_by_role_and_label, click_accesskit, step()), Test fixtures (TempRepo, isolate, hermetic_git, src/ui/test_support.rs), write-a-test skill, write_executable (tests/common/executable.rs), Git 2.15 declared minimum (init + symbolic-ref, checkout), Test rules, Branch switch (switch --no-guess, checkout before 2.23, no --force)

### Community 109 - "Release process"
Cohesion: 0.36
Nodes (9): HOW-TO-CHANGELOG.md (release notes and publishing), Release checklist (PR, CI, merge, tag, watch), Recovering from a failed Release workflow, Linux glibc 2.39 baseline (Ubuntu 24.04 runner), Keep a Changelog sections (Added, Changed, Deprecated, Removed, Fixed, Security), Release assets (dmg, zip, AppImage, deb, rpm, tar.gz, checksums.txt), Release notes files (docs/release-notes/<tag>.md), Semantic Versioning tags (annotated vMAJOR.MINOR.PATCH matching Cargo.toml) (+1 more)

### Community 110 - "Repository view screenshot"
Cohesion: 0.31
Nodes (10): Repository view screenshot (cthulhu-demo), Author initials avatars with stacked co-authors, Bottom toolbar (Home, open folder, settings, branch switch, Fetch, Pull, terminal), Branches sidebar (visibility checkboxes, commit count, upstream status), Branch tags at branch tips, Co-authored-by trailers, Latest commit detail panel, Commit graph lanes colored per branch (+2 more)

### Community 111 - "History column layout tests"
Cohesion: 0.38
Nodes (9): a_column_dragged_to_its_minimum_stores_the_smallest_share(), a_narrow_panel_scrolls_instead_of_squeezing(), changing_one_column_never_changes_another(), layout_columns(), layout_survives_zero_and_odd_inputs(), mins(), narrow_columns_leave_free_space_on_the_right(), the_defaults_fill_a_wide_panel_exactly() (+1 more)

### Community 113 - "Application icon"
Cohesion: 0.25
Nodes (9): Cthulhu-Git app icon (512x512 SVG 'Cthulhu-Git submarino fusionado': the Cthulhu-Git mark set in an abyssal underwater scene inside a rounded-square frame), Cthulhu-Git mark: green tentacled Cthulhu skull with glowing Git-orange (#f05032) eyes, dark brow, nose, cheek plates and a root-like beard, with drop shadow, Git-branch tentacles: trunk, inner/outer branches, fronds and forks drawn as a commit graph, with 27 orange (#f05032) commit circles at the nodes, Icon frame: 496x496 rounded square (x/y 8..504 of 512, rx 94) that clips the scene and carries a faint border, macOS app icon (1024x1024 SVG that embeds icon.svg scaled onto Apple's icon grid), Underwater background scene: teal abyss gradient, deep halo, light rays, wave lines, fractal-noise water texture, bubbles, seabed with rocks, vignette, git-branch icon (Lucide v1.49.0, ISC): a branch curving off a vertical trunk between two commit circles, Cthulhu Git logo (assets/icon.svg) (+1 more)

### Community 114 - "Git core: repo and errors"
Cohesion: 0.42
Nodes (7): Fetch works with slash-named remotes; branches named like tags or HEAD open, config_read(), parse_remote_config(), parses_names_with_dots_and_keeps_config_order(), Remote, remotes(), skips_malformed_entries()

### Community 115 - "CI checks job"
Cohesion: 0.22
Nodes (9): uses, with, name, runs-on, timeout-minutes, jobs, build, checks (+1 more)

### Community 116 - "Icon painting"
Cohesion: 0.36
Nodes (3): icon(), paint_icon(), tinted()

### Community 117 - "Bounded pipe reads"
Cohesion: 0.36
Nodes (7): abandoned_reader_error(), CappedRead, finish_both(), pending_reader(), PendingRead, reader_abandoned(), recv_reader()

### Community 118 - "Settings About page"
Cohesion: 0.28
Nodes (6): about_logo(), about_page(), about_row(), AboutInfo, card(), SettingsView

### Community 119 - "Icons doc (ICONS.md)"
Cohesion: 0.29
Nodes (8): Application icon (assets/icon.svg), build.rs icon rendering (window PNG, Windows .ico, interface icons), embed-resource, UI_ICONS (build.rs) and Icon (src/ui/icons.rs), Icons, Lucide interface icons (assets/icons/), assets/icon-macos.svg to AppIcon.icns, resvg

### Community 120 - "CI test matrix"
Cohesion: 0.25
Nodes (8): test, os, fail-fast, matrix, name, runs-on, strategy, timeout-minutes

### Community 121 - "Avatar lookup states"
Cohesion: 0.25
Nodes (8): Step, Ask, Expire, Release, RemoveToken, SetToken, TurnOff, TurnOn

### Community 122 - "Avatar image states"
Cohesion: 0.29
Nodes (6): Done, Loaded, Image, Missing, MissingWithoutRepo, RetryAt

### Community 123 - "Commit detail panel state"
Cohesion: 0.33
Nodes (7): GraphBranch, commit_body(), CommitBody, DetailDate, Failed, Known, Pending

### Community 124 - "Discovery inputs"
Cohesion: 0.33
Nodes (4): from_env_skips_usr_bin_git_only_on_macos(), Git, path_skips_from_env(), supported()

### Community 125 - "Stored token source"
Cohesion: 0.33
Nodes (5): Stored, Keychain, None, Session, Unread

### Community 127 - "Settings page enum"
Cohesion: 0.33
Nodes (6): Page, About, Appearance, GitHubAuth, History, Terminal

### Community 128 - "Diff line kinds"
Cohesion: 0.40
Nodes (5): DiffKind, Added, Hunk, Meta, Removed

### Community 130 - "zizmor configuration"
Cohesion: 0.50
Nodes (3): rules, self-repository, disable

### Community 131 - "Graph record parsing"
Cohesion: 0.67
Nodes (4): is_oid(), parse_graph_record(), parse_parents(), split_idents()

### Community 134 - "Release notes: branches sidebar"
Cohesion: 0.67
Nodes (3): Local branches sidebar: commit count and upstream state (in sync, ahead, behind, gone), current branch bold, Branch checkboxes choose the graph (fallback lane: main, master, trunk, newest tip), History follows up to 300 checked branches; same-commit branches count once

## Knowledge Gaps
- **196 isolated node(s):** `Detached`, `Ask`, `Expire`, `Release`, `RemoveToken` (+191 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 735 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **8 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Bundled interface and terminal fonts listed in Settings → Appearance` connect `Bundled fonts and licenses` to `Release workflow (release.yml)`, `Interface fonts`, `Release notes 0.0.8 and Meslo`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Are the 12 inferred relationships involving `CthulhuApp` (e.g. with `assert_opening_history()` and `assert_second_repo_without_first()`) actually correct?**
  _`CthulhuApp` has 12 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Detached`, `Ask`, `Expire` to the rest of the system?**
  _196 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `History table tests` be split into smaller, more focused modules?**
  _Cohesion score 0.06363000699230846 - nodes in this community are weakly interconnected._
- **Why does `Tag-triggered release (only a pushed v* tag publishes)` connect `Release process` to `Release workflow (release.yml)`?**
  _High betweenness centrality (0.039) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Palette` (e.g. with `paint_card()` and `recent_cards()`) actually correct?**
  _`Palette` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `Window and worker tests` be split into smaller, more focused modules?**
  _Cohesion score 0.066994266994267 - nodes in this community are weakly interconnected._