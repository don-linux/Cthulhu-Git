# Graph Report - Cthulhu-Git  (2026-12-24)

## Corpus Check
- 160 files · ~251,099 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 22 file(s) not represented in the graph (top: .ttf 9, (none) 5, .toml 4)

## Summary
- 4622 nodes · 13364 edges · 155 communities (133 shown, 22 thin omitted)
- Extraction: 88% EXTRACTED · 12% INFERRED · 0% AMBIGUOUS · INFERRED: 1562 edges (avg confidence: 0.84)
- Token cost: 596,092 input · 0 output

## Community Hubs (Navigation)
- History table tests
- Window and worker tests
- Git discovery
- Git execution and limits
- Settings pages and palette use
- Repository view and diffs
- Network and Settings tests
- UI icons
- Vendored terminal: cells
- Git security tests
- Git core: repository info
- HTTP transport and limits
- Vendored terminal: search tests
- Unusual repository states
- Log and diff parsing
- Repository read integration tests
- App state and folder picker
- Vendored terminal: Unix PTY
- Commit hover card
- Vendored terminal: regex search
- GitHub sign-in (UI)
- Terminal keyboard and prompt
- Settings file I/O
- Home screen
- Terminal interaction tests
- Vendored terminal: renderable content
- GitHub API client and errors
- Window state tests
- Commit graph layout
- History columns and branch labels
- Repository view tests
- Avatar network workers
- Keychain store and errors
- Vendored terminal: Term handler
- Shared egui widgets
- Vendored terminal: row storage
- Vendored terminal: Windows blocking I/O
- Vendored terminal: vi motions
- Vendored terminal: Windows PTY
- Vendored terminal: ConPTY
- Vendored terminal: event loop messages
- Vendored terminal: Windows child exit
- Reaping hung processes
- gh import and timeouts
- UI test support
- User shell selection
- Co-author proptests
- Integration git fixtures
- Build workflow package jobs
- Fetch, pull and switch
- Vendored terminal: selection
- Settings file tests
- Avatar service lookups
- Vendored terminal: index arithmetic
- Release notes 0.0.9
- UI actions and Home layout
- Avatar resolution tests
- Vendored terminal: damage tests
- Themes and palette
- Release workflow steps
- Branches and upstreams
- History column layout
- Shell session and mouse reports
- Interface fonts
- Release notes 0.0.1-0.0.7
- Release workflow jobs
- Vendored terminal: cursor damage
- Terminal grid painting
- Avatar disk cache
- Vendored terminal: events
- build.rs script
- Rust skill: style and panics
- Terminal shell process tests
- Workers and repository opening
- Graph lane painting
- Rust skill: design patterns
- Advisories workflow
- Vendored terminal: PTY event loop
- Terminal shutdown and environment
- Settings documentation
- Vendored terminal: full damage and resize
- Vendored terminal: grid dimensions
- Vendored terminal: line damage tracking
- Vendored terminal: vi motion kinds
- Rust skill: API guidelines
- Terminal widget
- History rows
- Vendored terminal: grid scrolling
- Vendored terminal: PTY traits
- Rust skill: Microsoft guidelines
- Avatar URLs
- Commit accounts from the API
- Hover read cache
- Release notes 0.0.10
- Background tasks
- CI workflow and target checks
- Rust skill: Effective Rust
- Prompted token save
- Release notes 0.0.8
- Vendored terminal: row access
- Changes panel and diffs
- Rust skills: review and Bevy
- Principal branch choice
- AGENTS.md rules
- Rust porting skill
- Fonts under the OFL
- Release notes 0.0.6
- Sync commands
- README overview
- Meslo and Ubuntu font licenses
- Font catalogs (FONTS.md)
- Authors and co-authors
- Platform support and build workflow
- Home screenshot
- CI workflow steps
- Terminal PTY bridge
- Application icon
- Repository view test helpers
- GitHub remote URLs
- Test suite map and skill
- Git parser proptests
- Vendored terminal: colors
- History row painting
- Repository view screenshot
- Avatar lookup steps
- Vendored terminal: fair mutex
- Release process
- Rate limits and avatar cache
- History column settings
- Vendored terminal: changelog
- Icons doc (ICONS.md)
- CI test matrix
- Shell environment and terminfo
- Vendored terminal: cursor style
- CI checks job
- Vendored terminal: Alacritty README
- Vendored terminal: scroll kinds
- Avatar lookup outcomes
- Vendored terminal: grid resize
- Vendored terminal: char cell flags
- Vendored terminal: usize cell flags
- Build workflow dispatch inputs
- Terminal test cell marks
- Departure Mono font
- zizmor configuration
- Noto Color Emoji font
- Release notes: safe.directory hint
- Vendored terminal: mutable row iterator
- Vendored terminal: row iterator
- Cargo packages
- Vendored terminal: indexed cells

## God Nodes (most connected - your core abstractions)
1. `Line` - 167 edges
2. `Column` - 153 edges
3. `Term<T>` - 103 edges
4. `GitError` - 95 edges
5. `Palette` - 80 edges
6. `CthulhuApp` - 78 edges
7. `Point` - 71 edges
8. `harness()` - 61 edges
9. `Git` - 57 edges
10. `Screen` - 56 edges

## Surprising Connections (you probably didn't know these)
- `Timed-out git killed with its process group, descendants or Job Object` --semantically_similar_to--> `run_with_timeout()`  [INFERRED] [semantically similar]
  AGENTS.md → src/github/token.rs
- `Windows paths over 260 characters refused` --conceptually_related_to--> `embed_windows_resources()`  [INFERRED]
  docs/LIMITS.md → build.rs
- `GRAPH_FORMAT` --implements--> `Reading the history (graph.rs, log.rs): one git log, 1001 commits, 300 tips`  [INFERRED]
  src/git/graph.rs → docs/GIT.md
- `GitHub token in the system keychain (keyring crate, one worker thread)` --conceptually_related_to--> `KEYRING_SERVICE`  [INFERRED]
  docs/SETTINGS.md → src/github/token.rs
- `GitHub token in the system keychain (keyring crate, one worker thread)` --conceptually_related_to--> `KEYRING_USER`  [INFERRED]
  docs/SETTINGS.md → src/github/token.rs

## Import Cycles
- 1-file cycle: `src/ui/home.rs -> src/ui/home.rs`
- 1-file cycle: `src/ui/widgets.rs -> src/ui/widgets.rs`
- 1-file cycle: `src/git/reap.rs -> src/git/reap.rs`
- 1-file cycle: `src/github/http.rs -> src/github/http.rs`
- 1-file cycle: `src/ui/settings.rs -> src/ui/settings.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/term/cell.rs -> vendor/alacritty_terminal/src/term/cell.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/term/mod.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/tty/windows/mod.rs -> vendor/alacritty_terminal/src/tty/windows/mod.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/grid/storage.rs -> vendor/alacritty_terminal/src/grid/storage.rs`
- 2-file cycle: `src/git/graph.rs -> src/git/mod.rs -> src/git/graph.rs`
- 2-file cycle: `src/git/log.rs -> src/git/mod.rs -> src/git/log.rs`
- 2-file cycle: `src/git/log.rs -> src/git/repo.rs -> src/git/log.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/remotes.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/repo.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/sync.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/branches.rs -> src/git/mod.rs -> src/git/branches.rs`
- 2-file cycle: `src/git/exec.rs -> src/git/mod.rs -> src/git/exec.rs`
- 2-file cycle: `src/ui/mod.rs -> src/ui/task.rs -> src/ui/mod.rs`
- 2-file cycle: `src/git/discover.rs -> src/git/mod.rs -> src/git/discover.rs`
- 2-file cycle: `src/git/glance.rs -> src/git/mod.rs -> src/git/glance.rs`

## Hyperedges (group relationships)
- **Untrusted repository hardening** — security_repository_untrusted, agents_hardened_git_prefix, agents_read_no_protocol, agents_refuse_without_dot_git, docs_git_exec, docs_testing_git_security_suite [INFERRED 0.85]
- **Repository config never runs code: hardening of every git child across releases** — docs_release_notes_v0_0_1_non_mutating_git, docs_release_notes_v0_0_3_branch_read_without_status, docs_release_notes_v0_0_3_inherited_history_guard, docs_release_notes_v0_0_6_git_env_scrub, docs_release_notes_v0_0_8_no_textconv_no_ext_diff, docs_release_notes_v0_0_9_partial_clone_no_connect, docs_release_notes_v0_0_9_no_relative_path_programs, docs_release_notes_v0_0_9_writes_require_dotgit [INFERRED 0.85]
- **Where the GitHub token may go and how its copies are handled** — docs_release_notes_v0_0_5_github_auth_token, docs_release_notes_v0_0_6_picture_url_redaction, docs_release_notes_v0_0_6_keychain_call_timeout, docs_release_notes_v0_0_8_keychain_late_result_discard, docs_release_notes_v0_0_9_token_host_allowlist, docs_release_notes_v0_0_9_github_error_without_url, docs_release_notes_v0_0_9_token_wiping, docs_release_notes_v0_0_9_gh_absolute_paths [INFERRED 0.85]
- **Stopping git and the shell with every process they started** — docs_release_notes_v0_0_6_timeout_process_group_kill, docs_release_notes_v0_0_6_terminal_session_shutdown, docs_release_notes_v0_0_9_windows_process_tree_kill, docs_release_notes_v0_0_9_no_recycled_pid_signal, docs_release_notes_v0_0_9_terminal_restart [INFERRED 0.85]
- **Lucide-static UI icon set (ISC license, 24x24, stroke=currentColor so the UI can tint them)** — assets_icons_arrow_down_to_line, assets_icons_arrow_left, assets_icons_circle_user_round, assets_icons_cloud_download, assets_icons_folder, assets_icons_git_branch, assets_icons_github, assets_icons_house, assets_icons_info, assets_icons_key_round, assets_icons_panel_left, assets_icons_panel_right, assets_icons_settings, assets_icons_terminal, assets_icons_type, assets_icons_x [EXTRACTED 1.00]
- **Repository screen three-pane layout** — docs_images_repository_branch_sidebar, docs_images_repository_commit_history_table, docs_images_repository_commit_detail_panel, docs_images_repository_bottom_toolbar [EXTRACTED 1.00]
- **Shared panic policy across the Rust guides** — agents_skills_rust_best_practices_skill_panics_are_not_exceptions, agents_skills_rust_best_practices_skill_failure_mechanism_by_contract, agents_skills_rust_best_practices_references_effective_rust_item_18, agents_skills_rust_best_practices_references_microsoft_rust_guidelines_m_panic_is_stop, agents_skills_rust_best_practices_references_microsoft_rust_guidelines_m_panic_on_bug, agents_skills_rust_best_practices_references_google_rust_style_guide_errors_by_api_contract [INFERRED 0.85]
- **Contained unsafe policy across the Rust guides** — agents_skills_rust_best_practices_skill_contained_unsafe, agents_skills_rust_best_practices_references_effective_rust_item_16, agents_skills_rust_best_practices_references_microsoft_rust_guidelines_m_unsafe, agents_skills_rust_best_practices_references_rust_design_patterns_contain_unsafety_in_small_modules [INFERRED 0.85]
- **Test isolation toolkit (nothing of the runner's machine is touched)** — agents_skills_write_a_test_skill_keep_off_the_runner_s_machine, agents_skills_write_a_test_skill_test_fixtures, agents_skills_write_a_test_skill_self_re_execution, tests_common_mod_hermetic_git, tests_common_child_assert_child_ok, src_ui_github_auth_memory_keychain, src_ui_terminal_begin_test_shell, src_ui_avatars_avatarservice_disabled [INFERRED 0.95]
- **GitHub token protection from entry to request** — agents_token_only_to_api_github_com, agents_token_never_exposed, docs_network_github_auth, docs_network_redirect_allowlist, docs_network_token_import, docs_settings_keychain, docs_settings_github_token_in_keyring, docs_testing_github_http_token_tests [INFERRED 0.95]
- **Opening a repository, from the folder to the graph** — docs_ui_startup_screen, docs_ui_repository_open_flow, docs_git_discover, docs_git_repo_reading, docs_git_history_log, docs_git_deferred_counts, docs_settings_recent_repositories, docs_ui_workers [INFERRED 0.95]
- **Release pipeline, from a tag to the installed package** — docs_how_to_changelog_checklist, docs_how_to_changelog_semver_tags, docs_how_to_changelog_release_notes_files, docs_how_to_changelog_tag_triggered_release, github_workflows_release, github_workflows_build, docs_how_to_changelog_release_assets, docs_how_to_changelog_signed_channels, readme_install_script [INFERRED 0.95]
- **Layered underwater scene: water behind, the monster, water in front** — assets_icon_underwater_background, assets_icon_cthulhu_git_mark, assets_icon_foreground_water [EXTRACTED 1.00]
- **Repository Card Status at a Glance** — docs_images_home_repository_card, docs_images_home_current_branch_label, docs_images_home_upstream_sync_status, docs_images_home_last_commit_summary [EXTRACTED 1.00]

## Communities (155 total, 22 thin omitted)

### Community 0 - "History table tests"
Cohesion: 0.07
Nodes (126): a_co_author_is_not_given_the_authors_picture(), a_lit_lane_asks_for_frames_only_while_it_is_visible_and_focused(), a_reload_keeps_the_chosen_commit_and_its_changes_only_while_it_can_still_come_back(), a_tag_name_that_fits_is_painted_whole(), a_thousand_commits(), a_thousand_commits_show_the_cap_and_only_the_rows_in_view(), ada_notes(), aligned_edges() (+118 more)

### Community 1 - "Window and worker tests"
Cohesion: 0.06
Nodes (100): Launch arguments starting with '-' (Finder's -psn_…) ignored, Window state machine (app_tests.rs, app_tests/workers.rs), Which screen opens on launch, a_folder_argument_becomes_absolute_and_a_flag_opens_nothing(), main(), startup_folder(), the_version_flag_is_exact(), version_flag() (+92 more)

### Community 2 - "Git discovery"
Cohesion: 0.04
Nodes (93): CTHULHU_GIT override, Finding Git (discover.rs), Known install locations per platform (Xcode stub skipped), PATH search (absolute entries only), inputs, a_relative_override_is_anchored_to_the_process_directory(), a_version_probe_that_times_out_is_not_a_missing_git(), anchored_override() (+85 more)

### Community 3 - "Git execution and limits"
Cohesion: 0.03
Nodes (91): Docs map (a change that makes a doc false updates it in the same commit), Inherited GIT_* variables scrubbed (except SSH and askpass), Reads allowed no protocol (empty GIT_ALLOW_PROTOCOL, GIT_NO_LAZY_FETCH), Fetch, pull and switch refuse a repository without a .git, Security invariants, Git output, HTTP bodies and images capped in size, Running Git (exec.rs), Git layer (src/git/) (+83 more)

### Community 4 - "Settings pages and palette use"
Cohesion: 0.06
Nodes (68): Graph lane colors (index 0 principal branch, #3794FF in the dark theme), RateLimit, ApiStatus, chip_fill(), about_logo(), ABOUT_LOGO, about_page(), about_row() (+60 more)

### Community 5 - "Repository view and diffs"
Cohesion: 0.05
Nodes (62): Latest commit sidebar: full hash, author, date, message, Repository view and history table tests, Author hover card (like the VS Code Source Control Graph hover), History table, Interface (src/ui/), Repository view, View changes (unified diff of each file of a commit), DiffKind (+54 more)

### Community 6 - "Network and Settings tests"
Cohesion: 0.07
Nodes (64): a_keychain_that_fails_leaves_the_token_to_be_removed(), a_saved_token_cannot_be_undone_back_into_the_field(), about_puts_the_copyright_opposite_copy_version_info(), about_shows_the_commit_and_a_repository_url_without_a_token(), appearance_and_terminal_offer_different_bundled_faces(), arb_issue_text(), assert_issue_segments(), assert_middle_band() (+56 more)

### Community 7 - "UI icons"
Cohesion: 0.05
Nodes (56): arrow-down-to-line icon (Lucide v1.49.0, ISC): downward arrow onto a baseline, arrow-left icon (Lucide v1.49.0, ISC): left-pointing back arrow, circle-user-round icon (Lucide v1.49.0, ISC): user head and shoulders inside a circle (avatar), cloud-download icon (Lucide v1.49.0, ISC): cloud with a downward arrow, folder icon (Lucide v1.49.0, ISC): closed file folder, github icon (Lucide v1.0.0, ISC, older than the other icons' v1.49.0): Octocat head-and-tail outline, house icon (Lucide v1.49.0, ISC): house with a door (Home), key-round icon (Lucide v1.49.0, ISC): key with a round bow (+48 more)

### Community 8 - "Vendored terminal: cells"
Cohesion: 0.05
Nodes (15): Charsets, Cursor, GridCell, Cell, CellExtra, grid::Row<Cell>, Hyperlink, HYPERLINK_ID_SUFFIX (+7 more)

### Community 9 - "Git security tests"
Cohesion: 0.07
Nodes (61): canonical(), a_finished_git_returns_while_a_grandchild_holds_stdout(), a_huge_rev_parse_output_is_refused_not_used_as_a_root(), a_repository_planted_in_a_clone_refuses_every_write(), assert_child_opens(), assert_did_not_run(), assert_dubious_path_is_quoted(), assert_filter_appended() (+53 more)

### Community 10 - "Git core: repository info"
Cohesion: 0.07
Nodes (57): Hardened git prefix (repository config never runs code on a read), Reading the repository (repo.rs), capture_in(), Git, GitError, Broken, Command, InsideGitDir (+49 more)

### Community 11 - "HTTP transport and limits"
Cohesion: 0.06
Nodes (46): GitHub token sent only to api.github.com over HTTPS, src/github/ module map (remote, avatar_url, http, client, resolver, token), Redirect host allowlist, GitHub transport and token tests (http.rs, token.rs), a_body_over_the_cap_is_an_error_not_a_truncation(), a_read_error_is_not_a_short_body(), a_redirect_chain_sends_the_token_only_to_the_api(), a_ureq_error_keeps_its_class_when_the_body_reader_wraps_it() (+38 more)

### Community 12 - "Vendored terminal: search tests"
Cohesion: 0.09
Nodes (51): accurate_size_hint(), cell(), grow_reflow(), grow_reflow_disabled(), grow_reflow_multiline(), scroll_down(), scroll_down_with_history(), scroll_up() (+43 more)

### Community 13 - "Unusual repository states"
Cohesion: 0.09
Nodes (42): latest_commit(), switch_branch(), a_bare_repository_opens_at_its_git_dir(), a_commit_with_an_unusable_date_still_opens(), a_corrupt_head_does_not_open(), a_detached_head_opens_whatever_git_warns(), a_detached_head_opens_when_its_history_is_broken(), a_folder_name_ending_in_cr_or_lf_keeps_its_root() (+34 more)

### Community 14 - "Log and diff parsing"
Cohesion: 0.06
Nodes (59): Hover detail read (git show and for-each-ref --points-at), A commit date Git cannot read no longer keeps its repository from opening, Co-authored-by trailers shown in the Author column (+N for more), parse_graph_record(), parse_parents(), a_long_diff_line_is_cut(), a_long_message_is_cut_on_a_character_and_a_long_diff_says_so(), a_unit_separator_inside_the_author_name_stays_in_the_name() (+51 more)

### Community 15 - "Repository read integration tests"
Cohesion: 0.10
Nodes (48): Merge commits shown against their first parent, Fetch, fast-forward pull and branch switch (no commit, push or stage yet), count_commits(), rejected(), branch_graph(), head_commit_oid(), HistoryGraph, commit_hover() (+40 more)

### Community 16 - "App state and folder picker"
Cohesion: 0.09
Nodes (15): Workers (a thread, a channel and a repaint per job), Context, FolderPicker, FontService, CthulhuApp, GlanceResult, Stopped, Opening (+7 more)

### Community 17 - "Vendored terminal: Unix PTY"
Cohesion: 0.05
Nodes (18): On macOS closing the terminal no longer hangs while the shell is still writing, 0.24.1: shell RCs not sourced on macOS; fixes to search, activation variables, PTY descriptors and ConPTY, tty::unix::from_fd() creates a TTY from pre-opened PTY descriptors (0.24.0), default_shell_command(), from_fd(), get_pw_entry(), die!, new() (+10 more)

### Community 18 - "Commit hover card"
Cohesion: 0.07
Nodes (44): GraphBranch, tip_labels(), a_co_authors_row_stays_inside_the_card(), a_date_git_cannot_read_is_said_to_be_unknown(), a_plain_address_opens_mail_and_any_other_stays_text(), AUTHOR_AVATAR, avatar(), branch_chips() (+36 more)

### Community 19 - "Vendored terminal: regex search"
Cohesion: 0.08
Nodes (17): screen_cells(), GridIterator, Indexed, Direction, Left, Right, Point, Point<L, C> (+9 more)

### Community 20 - "GitHub sign-in (UI)"
Cohesion: 0.09
Nodes (33): a_delete_clears_the_keychain_flag_only_when_it_worked(), a_failed_check_says_why(), a_failed_save_says_the_token_is_not_saved_and_keeps_the_flag(), a_saved_token_is_verified_once_against_the_user_endpoint(), a_saved_token_the_keychain_does_not_give_is_unread(), an_unreadable_settings_file_does_not_claim_the_keychain(), Change, InKeychain (+25 more)

### Community 21 - "Terminal keyboard and prompt"
Cohesion: 0.06
Nodes (38): alt_letter_key(), BUTTONS, cell_holds_prompt(), Clipboard, Copy, clipboard_key(), Paste, consumes() (+30 more)

### Community 22 - "Settings file I/O"
Cohesion: 0.08
Nodes (33): lib crate (src/lib.rs: git/, github/, settings.rs), Settings file never corrupted, overwritten after a failed load, or written through a symlink, Window opens maximized first, then restores saved position, size and maximized state, A history_columns value that is not an object opens with the default widths, Settings suite (tests/settings_files.rs, src/settings.rs), a_bad_column_keeps_only_its_own_default(), bad_font_field_keeps_the_theme(), FILE_NAME (+25 more)

### Community 23 - "Home screen"
Cohesion: 0.08
Nodes (45): Home screen, a_card_name_stops_before_its_remove_button(), a_card_shows_the_branch_the_commit_and_the_upstream(), a_short_window_scrolls_the_brand_to_its_last_banner(), BRANCH_ICON, branch_line(), BRAND_PANEL, card_body() (+37 more)

### Community 24 - "Terminal interaction tests"
Cohesion: 0.10
Nodes (33): term_config(), a_drag_selects_from_the_side_it_starts_on(), asked(), check_sent(), click(), click_in_a_row(), clicks_in_a_row_select_a_word_or_a_line(), copied() (+25 more)

### Community 25 - "Vendored terminal: renderable content"
Cohesion: 0.04
Nodes (21): Grid, INITIAL_TABSTOPS, KEYBOARD_MODE_STACK_MAX_DEPTH, MIN_COLUMNS, MIN_SCREEN_LINES, ModeState, NotSupported, Reset (+13 more)

### Community 26 - "GitHub API client and errors"
Cohesion: 0.07
Nodes (46): Co-authors not looked up by commit on the GitHub API, Verify refuses a GitHub App installation token (ghs_), Commit authors from api.github.com (upstream, origin, first GitHub remote), GitHub Auth (optional read-only token), Token check (GET /user after a Save or Verify), Token import (gh auth token, GH_TOKEN, GITHUB_TOKEN), Import from GitHub CLI accepts ghs_ installation tokens, GitHub token states (src/ui/github_auth.rs) (+38 more)

### Community 27 - "Window state tests"
Cohesion: 0.10
Nodes (39): apply_refresh(), JobError, Git, loaded_settings(), Refreshed, selected_tips(), SyncOutcome, a_change_that_was_not_saved_goes_in_with_the_next_save() (+31 more)

### Community 28 - "Commit graph layout"
Cohesion: 0.09
Nodes (43): History follows the commits of the branches on show, Commit graph: one colored lane per checked branch, joining where histories meet, Neighboring branches get distinct graph colors; checked-out branch keeps the first, a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author(), a_merge_opens_a_lane_and_shifts_the_ones_to_its_right(), a_parent_cycle_is_laid_out_once(), a_parent_outside_the_list_does_not_leave_a_dangling_lane(), a_record_separator_inside_the_subject_stays_in_the_summary() (+35 more)

### Community 29 - "History columns and branch labels"
Cohesion: 0.05
Nodes (45): AUTHOR_MIN, AVATAR, AVATAR_STEP, BRANCH_MIN, CELL_PAD, CHIP_ICON, CHIP_LIT_BOOST, CHIP_PAD (+37 more)

### Community 30 - "Repository view tests"
Cohesion: 0.15
Nodes (39): ListedBranch, a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name(), assert_current_row_only_closes(), assert_in_window(), assert_marked_current(), assert_no_checkout(), assert_only_checkout(), bottom_bar_buttons() (+31 more)

### Community 31 - "Avatar network workers"
Cohesion: 0.06
Nodes (33): a_person_keeps_one_color_and_people_spread_over_the_lanes(), Host, host(), Api, ApiWithToken, Avatar, Gravatar, initials() (+25 more)

### Community 32 - "Keychain store and errors"
Cohesion: 0.12
Nodes (22): System keychain (Keychain, Credential Manager, Secret Service), GitHub token in the system keychain (keyring crate, one worker thread), a_keychain_whose_store_panicked_says_its_worker_stopped(), a_save_does_not_write_when_the_stored_value_cannot_be_read(), a_saved_token_loads_until_it_is_deleted(), a_timed_out_save_never_keeps_its_token(), Keychain, late_save() (+14 more)

### Community 34 - "Shared egui widgets"
Cohesion: 0.07
Nodes (22): Error panel, FOLDER_BUSY, WINDOW_SIZE, a_centered_column_has_the_same_room_on_each_side(), ACTION_BUTTON, bar_frame(), centered_column(), clipboard_toast_id() (+14 more)

### Community 35 - "Vendored terminal: row storage"
Cohesion: 0.09
Nodes (19): Row, filled_row(), grow_after_zero(), grow_before_zero(), indexing(), indexing_above_inner_len(), initialize(), MAX_CACHE_SIZE (+11 more)

### Community 36 - "Vendored terminal: Windows blocking I/O"
Cohesion: 0.07
Nodes (8): spawn_named(), Interest, Registration, ThreadWaker, UnblockedReader, UnblockedReader<R>, UnblockedWriter, UnblockedWriter<W>

### Community 37 - "Vendored terminal: vi motions"
Cohesion: 0.16
Nodes (35): EventListener, VoidListener, Term, advance(), first_occupied(), first_occupied_in_line(), is_boundary(), is_space() (+27 more)

### Community 38 - "Vendored terminal: Windows PTY"
Cohesion: 0.09
Nodes (18): OnResize, WindowSize, Options, Shell, COORD, new(), cmdline(), new() (+10 more)

### Community 39 - "Vendored terminal: ConPTY"
Cohesion: 0.06
Nodes (9): info icon (Lucide v1.49.0, ISC): letter i inside a circle, add_windows_env_key_value_to_block(), ClosePseudoConsoleFn, Conpty, ConptyApi, convert_custom_env(), CreatePseudoConsoleFn, PIPE_CAPACITY (+1 more)

### Community 40 - "Vendored terminal: event loop messages"
Cohesion: 0.08
Nodes (15): Options::hold replaced with Options::drain_on_exit (0.25.0), EventLoop, EventLoopSender, EventLoopSendError, Io, Send, MAX_LOCKED_READ, Msg (+7 more)

### Community 41 - "Vendored terminal: Windows child exit"
Cohesion: 0.08
Nodes (5): child_exit_callback(), ChildExitSender, ChildExitWatcher, event_is_emitted_when_child_exits(), Interest

### Community 42 - "Reaping hung processes"
Cohesion: 0.11
Nodes (26): Timed-out git killed with its process group, descendants or Job Object, On Windows a timed-out Git command ends with every program it started, reap(), stop_group(), stop_leftovers(), descendant_pids(), GitJob, group_leader() (+18 more)

### Community 43 - "gh import and timeouts"
Cohesion: 0.08
Nodes (27): GitHub Auth: optional read-only token in Keychain, Credential Manager or Secret Service, GitHub CLI token import skips non-executable files and looks in ~/.local/bin, Token page reports unsaved tokens and keychain failures truthfully, a_grandchild_holding_stdout_does_not_pin_the_wait(), a_hung_child_is_killed_after_the_timeout(), a_keychain_failure_keeps_its_reason_in_the_right_sentence(), find_gh(), gh_fallbacks() (+19 more)

### Community 44 - "UI test support"
Cohesion: 0.11
Nodes (22): CommitFile, CommitHover, the_settings_folder_button_sits_right_of_home_and_browses(), about_info(), ActionLog, bar_buttons(), button_covering(), commit() (+14 more)

### Community 45 - "User shell selection"
Cohesion: 0.09
Nodes (32): bare_shell(), begin_shell(), chosen_unix_shell(), conpty_program(), ensure_cwd(), env_name_is_safe(), HostOs, Linux (+24 more)

### Community 46 - "Co-author proptests"
Cohesion: 0.13
Nodes (25): arb_bytes(), arb_coauthor_line(), arb_commit(), arb_email_addr(), arb_field_name(), arb_key(), arb_oid(), arb_person() (+17 more)

### Community 47 - "Integration git fixtures"
Cohesion: 0.11
Nodes (24): Test fixtures (hermetic repositories, git 2.15 floor, planted scripts), assert_opens(), assert_recorded_pid_is_dead(), become_setsid_sleeper(), git_command(), git_output(), hermetic_git(), init_main() (+16 more)

### Community 48 - "Build workflow package jobs"
Cohesion: 0.08
Nodes (33): APPIMAGETOOL_VERSION, MACOSX_DEPLOYMENT_TARGET, TARGET, jobs, linux, macos, windows, env (+25 more)

### Community 49 - "Fetch, pull and switch"
Cohesion: 0.09
Nodes (24): Branch switch (switch --no-guess, checkout before 2.23, no --force), Fetch the upstream and fast-forward-only Pull next to the current branch, Switch the checked-out local branch: git switch --no-guess (Git 2.23+) or verified git checkout, Branch switch and pull work in a partial clone with Git 2.45 or newer, Repository suites (tests/repo.rs, tests/repo_states.rs), a_unicode_space_git_accepts_is_a_legal_branch_name(), assert_switch_args(), branch_name_is_switchable() (+16 more)

### Community 50 - "Vendored terminal: selection"
Cohesion: 0.19
Nodes (25): Side, across_adjacent_lines_upward_final_cell_exclusive(), Anchor, between_adjacent_cells_left_to_right(), between_adjacent_cells_right_to_left(), block_is_empty(), block_selection(), line_selection() (+17 more)

### Community 51 - "Settings file tests"
Cohesion: 0.14
Nodes (20): strip_acls(), a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is(), a_directory_at_the_settings_path_is_an_error(), a_null_recent_list_loads_empty(), a_read_only_folder_is_a_write_error(), a_save_replaces_what_it_finds_without_writing_through_it(), a_utf8_bom_before_the_json_still_loads(), assert_parse() (+12 more)

### Community 52 - "Avatar service lookups"
Cohesion: 0.14
Nodes (18): a_disabled_service_never_queues_work(), a_lookup_ends_with_a_picture_a_miss_or_a_retry(), a_new_token_forgets_only_what_it_may_change(), AvatarService, Entry, Missing, Pending, Ready (+10 more)

### Community 53 - "Vendored terminal: index arithmetic"
Cohesion: 0.11
Nodes (15): add(), add_clamp(), add_grid_clamp(), add_none_clamp(), add_wrap(), Boundary, Cursor, Grid (+7 more)

### Community 54 - "Release notes 0.0.9"
Cohesion: 0.07
Nodes (18): Git discovery: CTHULHU_GIT, then PATH, then per-platform install locations, Cthulhu Git 0.0.9 release notes, Changes list shows each file's name first, then its folder; renames read 'new name (was old path)', A disabled button says why on hover, Clear errors for an unreadable .git folder and for opening a .git folder itself, A folder that fails to open leaves the open repository on screen with the error, Window appears within a second, showing Home while a slow last repository opens, Fetch works with slash-named remotes; branches named like tags or HEAD open (+10 more)

### Community 55 - "UI actions and Home layout"
Cohesion: 0.13
Nodes (27): brand_block(), home_action(), HomeState, recent_cards(), remember_brand(), show(), show_brand(), show_narrow() (+19 more)

### Community 56 - "Avatar resolution tests"
Cohesion: 0.22
Nodes (27): auth_value(), a_commit_lookup_settles_the_person_unless_it_failed_for_now(), a_listing_that_fails_for_now_is_tried_again_for_the_next_person(), a_listing_that_keeps_failing_gives_way_to_the_commit(), a_mailmapped_author_is_found_through_their_commit(), a_new_token_forgets_what_the_api_said(), a_new_token_lifts_a_rate_limit_pause(), a_paused_api_is_provisional_and_says_when_to_retry() (+19 more)

### Community 57 - "Vendored terminal: damage tests"
Cohesion: 0.21
Nodes (17): block_selection_works(), clear_saved_lines(), clearing_scrollback_resets_display_offset(), clearing_scrollback_sets_vi_cursor_into_viewport(), clearing_viewport_keeps_history_position(), clearing_viewport_with_vi_mode_keeps_history_position(), Config, damage_public_usage() (+9 more)

### Community 58 - "Themes and palette"
Cohesion: 0.15
Nodes (21): One theme, no theme picker, One swappable dark theme for all screens, THEMES.md (theme logic map), Add a theme procedure, Add a color role procedure, Palette (named color roles), Theme resolution (settings id to palette to egui Visuals), the_shell_preview_fits_the_prompt_block_and_keeps_the_pointer() (+13 more)

### Community 59 - "Release workflow steps"
Cohesion: 0.09
Nodes (28): Semantic Versioning tags (annotated vMAJOR.MINOR.PATCH matching Cargo.toml), steps, ACTIONLINT_VERSION, GPG_PASSPHRASE, GPG_PRIVATE_KEY, PACKAGES_PUSH_TOKEN, TAG, verify (+20 more)

### Community 60 - "Branches and upstreams"
Cohesion: 0.15
Nodes (27): Branch, branches(), classify_upstream(), committer_time_is_unix_seconds_or_absent(), counts_are_unsigned_integers(), current_branch_is_first_and_unborn_is_inserted(), detached_head_marks_no_branch_current(), empty_output_is_no_branches() (+19 more)

### Community 61 - "History column layout"
Cohesion: 0.12
Nodes (23): a_column_dragged_to_its_minimum_stores_the_smallest_share(), a_narrow_panel_scrolls_instead_of_squeezing(), changing_one_column_never_changes_another(), Column, .ALL, Author, Branch, Graph (+15 more)

### Community 62 - "Shell session and mouse reports"
Cohesion: 0.13
Nodes (22): apply_key(), bracketed(), button_code(), CellHit, copy_selection(), handle_pointer(), hit_at(), InputState (+14 more)

### Community 63 - "Interface fonts"
Cohesion: 0.15
Nodes (19): Font id resolution (settings id to face; unknown falls back to Ubuntu or Meslo LGS NF), BUILTIN_TERMINAL_ID, DEFAULT_TERMINAL_ID, DEFAULT_UI_ID, definitions(), every_face_pair_builds_both_chains_without_clobbering_the_other(), face_by_id(), faces_are_measured_only_once_egui_has_loaded_them() (+11 more)

### Community 64 - "Release notes 0.0.1-0.0.7"
Cohesion: 0.15
Nodes (26): Cthulhu Git 0.0.1 release notes, Git 2.15 or newer required (never bundled), Linux packages need glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40), App icon in the Dock, Finder, Windows taskbar/Explorer and Linux menus, Release downloads: universal macOS dmg, Windows x86-64 zip, Linux AppImage, .deb, .rpm, .tar.gz with checksums.txt, Shows repository name, root folder and branch (no commits, detached HEAD), Unsigned macOS app (Open Anyway, or xattr -dr com.apple.quarantine), Cthulhu Git 0.0.2 release notes (+18 more)

### Community 65 - "Release workflow jobs"
Cohesion: 0.08
Nodes (26): needs, uses, environment, name, needs, permissions, runs-on, timeout-minutes (+18 more)

### Community 67 - "Terminal grid painting"
Cohesion: 0.12
Nodes (18): ansi_color(), cell_rect(), clamp_cell_px(), dim(), Metrics, paint(), paint_cursor(), px() (+10 more)

### Community 68 - "Avatar disk cache"
Cohesion: 0.14
Nodes (19): a_miss_counts_for_the_token_it_was_read_under(), avatar_cache_does_not_follow_temp_symlink(), Cached, Image, Miss, Unknown, decode(), DiskCache (+11 more)

### Community 69 - "Vendored terminal: events"
Cohesion: 0.09
Nodes (16): Event, Bell, ClipboardLoad, ClipboardStore, ColorRequest, CursorBlinkingChange, Exit, MouseCursorDirty (+8 more)

### Community 70 - "build.rs script"
Cohesion: 0.14
Nodes (20): embed_source_revision(), embed_windows_resources(), git_executable(), git_line(), GIT_PROGRAM, ICON_SVG, load_svg(), main() (+12 more)

### Community 71 - "Rust skill: style and panics"
Cohesion: 0.11
Nodes (3): Google Rust Style Guide (digest), rust-best-practices skill, Documentation sections (# Examples, # Errors, # Panics, # Safety)

### Community 72 - "Terminal shell process tests"
Cohesion: 0.14
Nodes (19): a_shell_takes_a_new_size(), child_relative_shell_does_not_execute_a_planted_binary(), close_all_stops_the_shell_before_it_returns(), closing_an_exited_shell_spares_the_process_that_took_its_pid(), dropped_shell_kills_a_job_that_left_the_session(), plain_sh(), plain_sh_in_temp(), process_is_running() (+11 more)

### Community 73 - "Workers and repository opening"
Cohesion: 0.12
Nodes (18): Reading the history (graph.rs, log.rs): one git log, 1001 commits, 300 tips, History caps (1000 commits, 300 tips, 50,000 diff lines, 16 KiB message), How a repository opens, GraphTip, MAX_TIPS, CommitDetail, MAX_DIFF_LINES, MAX_MESSAGE_BYTES (+10 more)

### Community 74 - "Graph lane painting"
Cohesion: 0.21
Nodes (15): add_crest_disc(), add_crest_segment(), add_glow_disc(), add_glow_segment(), add_rings(), crest_color(), crest_lobe(), crest_lobe_is_a_spark_that_travels_down_the_branch() (+7 more)

### Community 76 - "Advisories workflow"
Cohesion: 0.09
Nodes (22): serde_json 1.0.157 closes RUSTSEC-2026-0649, -0650 and -0659, name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group (+14 more)

### Community 77 - "Vendored terminal: PTY event loop"
Cohesion: 0.17
Nodes (4): EventLoop<T, U>, PeekableReceiver<T>, State, Writing

### Community 78 - "Terminal shutdown and environment"
Cohesion: 0.10
Nodes (16): macOS terminal does not sweep the shell's session, Terminal input limits (no input method, middle-click pastes only its own selection), Terminal selects a word on two clicks and a line on three; middle button pastes on Linux, Terminal tests (src/ui/terminal_tests.rs), Terminal (PTY from alacritty_terminal), alacritty_window_vars(), close_all(), session_to_sweep() (+8 more)

### Community 79 - "Settings documentation"
Cohesion: 0.12
Nodes (17): Non-Unicode repository paths not remembered, SETTINGS.md (settings logic map), Add a setting procedure, eframe app.ron (window position, zoom, layout memory), Settings fields table, Per-OS settings.json location (directories::ProjectDirs), ui_font and terminal_font ids, CthulhuApp::font_preview (32-row preview shell on the Terminal page) (+9 more)

### Community 80 - "Vendored terminal: full damage and resize"
Cohesion: 0.16
Nodes (3): full_damage(), grow_lines_updates_inactive_cursor_pos(), shrink_lines_updates_inactive_cursor_pos()

### Community 81 - "Vendored terminal: grid dimensions"
Cohesion: 0.13
Nodes (5): BidirectionalIterator, Dimensions, GridIterator<'a, T>, GridIterator<'_, T>, (usize, usize)

### Community 82 - "Vendored terminal: line damage tracking"
Cohesion: 0.13
Nodes (7): LineDamageBounds, TermDamage, Full, Partial, TermDamageIterator, TermDamageIterator<'a>, TermDamageState

### Community 83 - "Vendored terminal: vi motion kinds"
Cohesion: 0.09
Nodes (22): ViMotion, Bracket, Down, First, FirstOccupied, High, Last, Left (+14 more)

### Community 84 - "Rust skill: API guidelines"
Cohesion: 0.13
Nodes (3): Accessors (foo, foo_mut, take_foo, set_foo, with_foo), Rust API Guidelines (digest), Naming conventions (getters, conversion prefixes, no weasel suffixes)

### Community 85 - "Terminal widget"
Cohesion: 0.18
Nodes (18): detail_column(), adopt_starting(), clamp_fraction(), drag_split(), exited_prompt(), focus_id(), leave_direction(), metrics() (+10 more)

### Community 86 - "History rows"
Cohesion: 0.27
Nodes (19): GraphRow, author_cell(), clear_selected_commit(), click_commit(), focus_target_id(), FocusedCell, history_row(), lit_branch() (+11 more)

### Community 88 - "Vendored terminal: PTY traits"
Cohesion: 0.15
Nodes (8): ChildEvent, EventedPty, EventedReadWrite, setup_env(), terminfo_exists(), PipeEnd, Reader, Writer

### Community 90 - "Avatar URLs"
Cohesion: 0.19
Nodes (15): Avatar requests (avatars.githubusercontent.com, github.com, gravatar.com), api_avatars_get_the_size_parameter(), AVATAR_PX, cursor_agent_is_a_known_account(), direct_avatar_url(), github_user_avatar(), gravatar_hashes_the_normalized_address(), gravatar_url() (+7 more)

### Community 91 - "Commit accounts from the API"
Cohesion: 0.20
Nodes (9): GitHubRepo, Answer, Found, Later, Settled, Undecided, AvatarResolver, RepoContext (+1 more)

### Community 92 - "Hover read cache"
Cohesion: 0.20
Nodes (11): a_failed_read_is_asked_again_after_a_good_sync_or_a_while(), a_refresh_asks_again_and_shows_the_old_answer_meanwhile(), Cached, Failed, Ready, Reads, Reads<K, V, W>, State (+3 more)

### Community 93 - "Release notes 0.0.10"
Cohesion: 0.13
Nodes (14): Release assets (dmg, setup.exe, zip, AppImage, deb, rpm, tar.gz, checksums.txt), Packaging limits (unsigned Windows and Mac downloads, Linux x86-64 glibc 2.39, no Flatpak), Cthulhu Git 0.0.10 release notes, Opening a repository no longer counts the commits of every branch, Visible ring on the focused control; history wheel and branch lighting fixes, Git jobs started by a hook outlive a fetch, pull or switch that ends normally, Linux packages keep the MIT text and font notices when dpkg drops /usr/share/doc, Windows downloads and the Mac app are not signed (+6 more)

### Community 94 - "Background tasks"
Cohesion: 0.16
Nodes (6): History graph loads on a worker ('Opening history…') so bars are ready first, a_worker_that_panics_stops_and_wakes_the_window(), Stopped, Task<T>, Wake, Wake<T>

### Community 95 - "CI workflow and target checks"
Cohesion: 0.12
Nodes (16): CI commands (fmt, clippy, test, deny, shear) on Linux, macOS and Windows, check-other-targets skill, aws-lc-sys C compiler per target (MinGW-w64, osxcross), Cross-target clippy and check (x86_64-pc-windows-gnu, x86_64-apple-darwin), concurrency, cancel-in-progress, group, env (+8 more)

### Community 97 - "Prompted token save"
Cohesion: 0.24
Nodes (4): Token never logged or shown; the client wipes its own copies, a_late_save_does_not_overwrite_a_newer_delete(), Prompted, Shelf

### Community 98 - "Release notes 0.0.8"
Cohesion: 0.12
Nodes (8): Settings file: theme, last repository (reopened on launch) and recents, Settings saved by Windows Notepad load (UTF-8 BOM, null recents), Settings window: terminal font family from installed fonts with a preview, Settings as a list of pages: Terminal, History, GitHub Auth, About; font browser as a modal, Cthulhu Git 0.0.8 release notes, A .git gitfile pointing nowhere is reported as not a repository, also on Git 2.56, Dock launch with no locale gets UTF-8 in the terminal environment, A 0.0.7 settings file with terminal_font: null opens Meslo LGS NF

### Community 100 - "Changes panel and diffs"
Cohesion: 0.21
Nodes (10): a_file_opens_at_its_first_line(), a_long_file_list_lays_out_only_the_rows_in_view(), Changes, diff_pane(), DiffCache, file_counts(), file_list(), file_row() (+2 more)

### Community 101 - "Rust skills: review and Bevy"
Cohesion: 0.17
Nodes (5): Bevy (digest), Bevy lint allowances (needless_pass_by_value, type_complexity, too_many_arguments), BeautifulRust (lints/lints.toml and lints/clippy.toml), rust-review skill, Severity tiers (Must fix, Should fix, Consider)

### Community 102 - "Principal branch choice"
Cohesion: 0.24
Nodes (16): a_checked_main_is_principal_ahead_of_detached_head(), an_unchecked_checkout_falls_back_to_main_then_master_then_trunk(), choice(), detached_head_is_principal_when_no_default_branch_is_checked(), equal_committer_times_keep_the_earlier_sidebar_row(), every_branch_has_its_own_color_number_and_only_the_principal_paints_the_first(), graph_tips(), GraphCandidate (+8 more)

### Community 103 - "AGENTS.md rules"
Cohesion: 0.17
Nodes (6): AGENTS.md (project instructions), BeautifulRust 1.6.0 skills (rust-best-practices, rust-review, rust-port), Repository skills (.agents/skills/: write-a-test, check-other-targets, rust-*), Test rules, CLAUDE.md (imports AGENTS.md), Transport (fake in tests; AvatarService::disabled() under cfg!(test))

### Community 104 - "Rust porting skill"
Cohesion: 0.15
Nodes (4): rust-port skill, Language mappings (C, C++, Python, Go, JavaScript, TypeScript to Rust), Observable behavior list (inputs, outputs, failures, quiet edge cases), Porting notes (PORTING.md)

### Community 105 - "Fonts under the OFL"
Cohesion: 0.21
Nodes (15): assets/fonts/aspekta/OFL.txt (font licence notice), Aspekta font (Reserved Font Name "Aspekta"), Ivo Dolenc (Aspekta copyright holder, 2025), assets/fonts/ibm-plex-sans/OFL.txt (font licence notice), IBM Corp. (Plex copyright holder, 2017), IBM Plex font (Reserved Font Name "Plex"), assets/fonts/inter/OFL.txt (font licence notice), Inter font (+7 more)

### Community 106 - "Release notes 0.0.6"
Cohesion: 0.15
Nodes (6): Integrated terminal in the repository folder (SHELL or /bin/sh; PowerShell on Windows), Author avatars from GitHub and Gravatar, cached, initials as fallback, Cthulhu Git 0.0.6 release notes, A slow picture tries the next URL instead of being remembered as missing, Avatars asked again after a rate limit, server error or dropped connection; rate-limit wait capped at a day, Terminal sends xterm sequences: Alt ESC prefix, control codes, mouse wheel, mouse reports, focus events, F1–F4 modifiers

### Community 107 - "Sync commands"
Cohesion: 0.13
Nodes (12): SyncCommand, Checkout, Fetch, Pull, Reload, SyncJob, SyncKind, Checkout (+4 more)

### Community 108 - "README overview"
Cohesion: 0.16
Nodes (14): bin crate (src/main.rs, src/ui/), Git 2.15 declared minimum (init + symbolic-ref, checkout), install.sh sets up the signed APT or DNF repository (--portable for the .tar.gz), Build and run (cargo run, CTHULHU_GIT override), Cthulhu Git, egui/eframe, Folder dialog: XDG Desktop Portal backend or zenity fallback, Git 2.15 or newer on the machine (never bundled) (+6 more)

### Community 109 - "Meslo and Ubuntu font licenses"
Cohesion: 0.21
Nodes (14): Apache License 2.0, assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice), assets/fonts/meslo-lgs-nf/NOTICE.txt (font licence notice), André Berg (copyright holder, 2009, 2010, 2013), assets/fonts/ubuntu/LICENCE.txt (font licence notice), assets/fonts/ubuntu-mono/LICENCE.txt (font licence notice), assets/fonts/ubuntu-sans/LICENCE.txt (font licence notice), Ubuntu (default interface face) (+6 more)

### Community 110 - "Font catalogs (FONTS.md)"
Cohesion: 0.20
Nodes (12): FONTS.md (bundled font faces map), Add a face procedure, Aspekta, Bundled font faces (assets/fonts/), Interface face catalog (UI_FACES), Meslo LGS NF (default terminal face, prompt icons), Obel Mono, Terminal face catalog (TERMINAL_FACES) (+4 more)

### Community 111 - "Authors and co-authors"
Cohesion: 0.27
Nodes (11): Co-authored-by trailer parsing (matched like VS Code), fold_as_recorded(), fold_co_authors_email_case_name_alias_and_empty_name(), author_and_co_authors(), email_key(), fold_with_recorded(), folding_a_million_author_aliases_keeps_every_email(), parse_co_authors() (+3 more)

### Community 112 - "Platform support and build workflow"
Cohesion: 0.18
Nodes (13): Linux glibc 2.39 baseline (Ubuntu 24.04 runner), env, CARGO_TERM_COLOR, RESVG_VERSION, name, on, workflow_call, permissions (+5 more)

### Community 113 - "Home screenshot"
Cohesion: 0.16
Nodes (14): Card Close Button, Cthulhu App Icon, Current Branch Label, Dark Theme with Teal Accent, Detached HEAD State, Home Screen Screenshot, Last Commit Summary (subject and date), No Commits Yet State (+6 more)

### Community 114 - "CI workflow steps"
Cohesion: 0.20
Nodes (14): steps, ACTIONLINT_VERSION, MACOSX_DEPLOYMENT_TARGET, env, if, name, run, shell (+6 more)

### Community 115 - "Terminal PTY bridge"
Cohesion: 0.20
Nodes (8): Bridge, Closer, Notice, Color, Exited, Size, Write, pty_pid()

### Community 116 - "Application icon"
Cohesion: 0.19
Nodes (13): Cthulhu Git app icon (512x512 SVG): the face of Cthulhu under water, with a beard of tentacles that branch and merge like a git graph, in a rounded-square frame, Tentacle beard: outer and inner tentacles on each side, each with its branch, and the central main and feature tentacles that branch and merge, Commit dots: 23 orange (#f05032) circles with a light highlight, placed along the tentacles, at their forks and joins, and at their tips, Cthulhu Git mark: green Cthulhu face with thick dark outlines (head, tentacle beard, glowing eyes, brows and commit dots) over a drop shadow, Eyes: slanted glowing eyes, orange (#f05032 glow) to pale yellow at the core, under heavy frowning brows, Foreground water: translucent haze, bubbles and a faint wave line drawn over the monster, Git branches and merges as a beard: the commit graph the tentacles draw, with main, feature and a second merge from the left, Head: domed green skull with symmetric dark wrinkles, light highlights, spots on both sides and dark eye sockets (+5 more)

### Community 117 - "Repository view test helpers"
Cohesion: 0.33
Nodes (12): commit(), a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window(), another_commit_starts_at_the_top_of_the_sidebar(), fetch_and_pull_sit_beside_the_branch_name(), leaving_the_terminal_any_way_reads_the_repository_again(), the_terminal_divider_shows_the_resize_cursor_under_the_pointer(), changes_modal(), opened() (+4 more)

### Community 118 - "GitHub remote URLs"
Cohesion: 0.32
Nodes (12): builds_links(), github_authority(), github_repo(), is_github_host(), parse_github_url(), parses_the_github_url_forms(), picks_upstream_then_origin_then_the_first_github_remote(), rejects_other_hosts_and_unsafe_paths() (+4 more)

### Community 119 - "Test suite map and skill"
Cohesion: 0.18
Nodes (10): write-a-test skill, egui_kittest conventions (role and label queries, click_accesskit, step()), proptest conventions (prop_assert!, 64 cases, failures as named rows), Uncommon glyph coverage (every bundled face draws every screen), Finding git suite (tests/discover.rs, src/git/discover.rs), Manual checks (folder dialog per OS, how the window looks), Avatars, links and Settings pages without network (network_tests.rs), In-file screen tests (home, settings, widgets, hover, changes) (+2 more)

### Community 120 - "Git parser proptests"
Cohesion: 0.23
Nodes (5): Parser tests that never panic (proptest_tests.rs, author_tests.rs), arb_stderr(), arb_text(), arb_version_input(), proptest_config()

### Community 122 - "History row painting"
Cohesion: 0.29
Nodes (8): branch_chip(), BranchChip, content(), elided(), lane_center(), scaled(), text_cell(), trace_ends()

### Community 123 - "Repository view screenshot"
Cohesion: 0.31
Nodes (10): Repository view screenshot (cthulhu-demo), Author initials avatars with stacked co-authors, Bottom toolbar (Home, open folder, settings, branch switch, Fetch, Pull, terminal), Branches sidebar (visibility checkboxes, commit count, upstream status), Branch tags at branch tips, Co-authored-by trailers, Latest commit detail panel, Commit graph lanes colored per branch (+2 more)

### Community 124 - "Avatar lookup steps"
Cohesion: 0.20
Nodes (10): Step, Ask, AskAsAuthor, AskElsewhere, Expire, Release, RemoveToken, SetToken (+2 more)

### Community 126 - "Release process"
Cohesion: 0.33
Nodes (8): HOW-TO-CHANGELOG.md (release notes and publishing), Release checklist (PR, CI, merge, tag, watch), Recovering from a failed Release workflow, Keep a Changelog sections (Added, Changed, Deprecated, Removed, Fixed, Security), Release notes files (docs/release-notes/<tag>.md), Signed APT and RPM indexes and Homebrew Cask updated by the same tag, Release notes template, body_path

### Community 127 - "Rate limits and avatar cache"
Cohesion: 0.22
Nodes (9): GIF avatars not decoded (only PNG and JPEG), GitHub API rate limits (60 an hour, 5,000 with a token) and pauses, Avatar cache (.img kept 7 days, .miss kept 1 day), DEFAULT_PAUSE_SECS, MAX_PAUSE_SECS, UNREACHABLE_SECS, IMAGE_TTL, MISS_TTL (+1 more)

### Community 128 - "History column settings"
Cohesion: 0.36
Nodes (7): History column widths (independent thousandths of the panel, validated per field), HistoryColumns, .RANGE, lenient_columns(), lenient_per_mille(), HistoryOutput, SetHistoryColumns

### Community 129 - "Vendored terminal: changelog"
Cohesion: 0.31
Nodes (9): alacritty_terminal changelog, alacritty_terminal 0.26.0 (version vendored here), escape_args field on tty::Options (Windows argument escaping), ChildEvent::Exited and Event::ChildExit contain ExitStatus (breaking), CSI Ps I moves the cursor forward tabs (0.24.2), -q passed to login on macOS when ~/.hushlogin is present, Term is not focused by default (0.24.0, breaking), ChildExit (+1 more)

### Community 130 - "Icons doc (ICONS.md)"
Cohesion: 0.29
Nodes (8): Application icon (assets/icon.svg), build.rs icon rendering (window PNG, Windows .ico, interface icons), embed-resource, UI_ICONS (build.rs) and Icon (src/ui/icons.rs), Icons, Lucide interface icons (assets/icons/), assets/icon-macos.svg to AppIcon.icns, resvg

### Community 131 - "CI test matrix"
Cohesion: 0.25
Nodes (8): test, os, fail-fast, matrix, name, runs-on, strategy, timeout-minutes

### Community 132 - "Shell environment and terminfo"
Cohesion: 0.25
Nodes (8): alacritty_terminfo_installed(), locale_is_unset(), shell_env(), shell_env_from(), terminfo_installed(), shell_env_names_the_terminal_and_a_locale_and_blanks_the_token_on_windows(), terminfo_is_found_where_alacritty_looks(), the_shell_starts_in_the_repository_with_the_terminal_name_and_true_color()

### Community 134 - "CI checks job"
Cohesion: 0.29
Nodes (7): uses, name, runs-on, timeout-minutes, jobs, build, checks

### Community 135 - "Vendored terminal: Alacritty README"
Cohesion: 0.38
Nodes (6): Alacritty README (shipped with the vendored alacritty_terminal crate), Alacritty (OpenGL terminal emulator), Alacritty released under the Apache License 2.0, alacritty.toml configuration locations, Requirements (OpenGL ES 2.0, ConPTY on Windows 10 1809), vtebench (terminal throughput benchmark)

### Community 136 - "Vendored terminal: scroll kinds"
Cohesion: 0.29
Nodes (6): Scroll, Bottom, Delta, PageDown, PageUp, Top

### Community 137 - "Avatar lookup outcomes"
Cohesion: 0.33
Nodes (6): End, Missing, Picture, RetryLater, RetryNow, Undecided

### Community 142 - "Build workflow dispatch inputs"
Cohesion: 0.40
Nodes (5): retention-days, default, description, required, type

### Community 143 - "Terminal test cell marks"
Cohesion: 0.40
Nodes (5): Mark, Beam, Fill, Through, Under

### Community 145 - "Departure Mono font"
Cohesion: 0.50
Nodes (4): assets/fonts/departure-mono/OFL.txt (font licence notice), Helena Zhang (copyright holder, 2022–2024), Departure Mono (drawn at 11 pt), DEPARTURE_SIZE

### Community 146 - "zizmor configuration"
Cohesion: 0.50
Nodes (3): rules, self-repository, disable

### Community 147 - "Noto Color Emoji font"
Cohesion: 0.67
Nodes (3): assets/fonts/noto-color-emoji/OFL.txt (font licence notice), Noto Color Emoji (emoji face), NOTO_COLOR_EMOJI

## Knowledge Gaps
- **260 isolated node(s):** `cthulhu-git`, `None`, `Tracking`, `NotFound`, `NoAnswer` (+255 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 919 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **22 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Column` connect `Vendored terminal: search tests` to `Vendored terminal: cells`, `Vendored terminal: regex search`, `Terminal keyboard and prompt`, `Vendored terminal: renderable content`, `Vendored terminal: Term handler`, `Vendored terminal: row storage`, `Vendored terminal: vi motions`, `Vendored terminal: selection`, `Vendored terminal: index arithmetic`, `Vendored terminal: damage tests`, `Vendored terminal: cursor damage`, `Vendored terminal: full damage and resize`, `Vendored terminal: grid dimensions`, `Vendored terminal: grid scrolling`, `Vendored terminal: row access`, `Vendored terminal: grid resize`?**
  _High betweenness centrality (0.052) - this node is a cross-community bridge._
- **Are the 50 inferred relationships involving `Line` (e.g. with `screen_text()` and `select_hello()`) actually correct?**
  _`Line` has 50 INFERRED edges - model-reasoned connections that need verification._
- **What connects `cthulhu-git`, `None`, `Tracking` to the rest of the system?**
  _260 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `History table tests` be split into smaller, more focused modules?**
  _Cohesion score 0.06568658116984673 - nodes in this community are weakly interconnected._
- **Why does `Repository skills (.agents/skills/: write-a-test, check-other-targets, rust-*)` connect `AGENTS.md rules` to `Rust skill: style and panics`, `CI workflow and target checks`, `Rust skills: review and Bevy`, `Rust porting skill`, `Test suite map and skill`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
- **Are the 91 inferred relationships involving `Column` (e.g. with `.grow_columns()` and `.shrink_columns()`) actually correct?**
  _`Column` has 91 INFERRED edges - model-reasoned connections that need verification._
- **Should `Window and worker tests` be split into smaller, more focused modules?**
  _Cohesion score 0.06123831459151877 - nodes in this community are weakly interconnected._