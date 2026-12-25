# Graph Report - Cthulhu-Git  (2026-12-24)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 5041 nodes · 14605 edges · 157 communities (139 shown, 18 thin omitted)
- Extraction: 89% EXTRACTED · 11% INFERRED · 0% AMBIGUOUS · INFERRED: 1639 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `a8ff0078`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Vendored terminal: Term handler
- History table tests
- Whole window tests
- Vendored terminal: search tests
- Repository view tests
- Keychain store and errors
- Settings pages and palette use
- Git core: errors, repository and staging
- Settings file I/O
- UI icons
- Git security tests
- Home screen
- Network and Settings tests
- Unusual repository states
- History reading and principal branch
- GitHub sign-in (UI)
- Git execution and limits
- Log parsing
- Docs: interface, limits and tests
- Vendored terminal: cursor and mode state
- Repository read integration tests
- App state and repository opening
- HTTP transport and limits
- Release notes 0.0.1-0.0.8
- Diff viewer tests
- Terminal prompt and colors
- Window state tests
- Vendored terminal: Unix PTY
- Avatar images and initials
- Vendored terminal: regex search
- Vendored terminal: row storage
- Syntax definitions: MIT
- Repository view
- Terminal interaction tests
- History table and branch labels
- Commit hover card
- Shared egui widgets
- Vendored terminal: Windows blocking I/O
- Vendored terminal: vi motions
- Vendored terminal: cells
- Commit window: state and files
- Git fixtures and commit tests
- Vendored terminal: selection
- Diff parsing
- Vendored terminal: ConPTY
- Git discovery
- GitHub API client and errors
- Release notes 0.0.9
- Vendored terminal: Windows child exit
- Settings file tests
- Co-author proptests
- Vendored terminal: Windows PTY
- Avatar lookup tests
- Changes window
- Vendored terminal: event loop messages
- GitHub remotes and commit accounts
- Reaping hung processes
- Commit window: modal and tests
- Avatar resolution tests
- Background tasks and history load
- Security invariants and running git
- Interface fonts
- User shell selection
- Git discovery tests
- Terminal shell process tests
- Fonts under the OFL
- Themes and palette
- Branches and upstreams
- Shell session and input
- Test process checks
- Docs: limits and staging
- Release workflow step inputs
- History columns
- Release workflow: channels job
- UI test fixtures
- Icon names
- build.rs script
- Fetch, pull and switch
- Build workflow package jobs
- Rust skill: style and panics
- Release process and notes 0.0.10
- Graph lane painting
- Proptest strategies
- Vendored terminal: PTY event loop
- AGENTS.md rules
- Rust skill: design patterns
- Terminal widget
- Terminal keyboard input
- Vendored terminal: PTY traits
- History table rows
- Vendored terminal: grid dimensions
- Vendored terminal: vi motion kinds
- Rust skill: API guidelines
- README, packages and security policy
- Rust skill: Microsoft guidelines
- Avatar URLs
- Screen actions
- Shared read cache
- Avatar disk cache
- Rust skill: Effective Rust
- Icon buttons
- Vendored terminal: grid and scrolling
- CI workflow
- Rust skills: review and Bevy
- Syntax license notices and themes
- Rust porting skill
- Git child tests
- Terminal font notices
- Sync commands
- Terminal PTY bridge
- Vendored terminal: line damage tracking
- Syntax definitions: Apache 2.0
- Fake git launcher
- Home screenshot
- Fake git fixtures
- Co-author parsing
- Terminal size and pointer cells
- Vendored terminal: changelog
- Application icon
- Advisories workflow
- Avatar test network
- Docs: finding git
- Vendored terminal: colors
- Avatar lookup outcomes
- Repository view screenshot
- Avatar load results
- Avatar lookup steps
- Vendored terminal: fair mutex
- Icon painting
- Release workflow
- Release workflow: publish job
- Vendored terminal: Alacritty README
- Folder dialog handles
- Git discovery inputs
- Vendored terminal: usize cell flags
- Syntax definitions: BSD 2-Clause
- Build workflow input fields
- Release workflow steps
- Avatar test hosts
- Terminal test cell marks
- Docs: diff viewer
- Settings pages
- Release workflow: verify job
- zizmor configuration
- Vendored terminal: mutable row iterator
- Vendored terminal: row iterator
- Syntax definitions: BSD 3-Clause
- Crontab syntax
- Cargo packages
- Vendored terminal: indexed cells
- Release workflow variables
- Avatar cache entries
- Setsid test helpers

## God Nodes (most connected - your core abstractions)
1. `Line` - 167 edges
2. `Column` - 153 edges
3. `GitError` - 119 edges
4. `Term<T>` - 103 edges
5. `CthulhuApp` - 89 edges
6. `Palette` - 88 edges
7. `Git` - 77 edges
8. `Point` - 71 edges
9. `Bundled syntaxes` - 66 edges
10. `harness()` - 62 edges

## Surprising Connections (you probably didn't know these)
- `GitHubAuth` --implements--> `GitHub Auth (optional read-only token)`  [INFERRED]
  src/ui/github_auth.rs → docs/NETWORK.md
- `AppSettings` --implements--> `Window state machine (app_tests.rs, app_tests/commit.rs, app_tests/workers.rs)`  [INFERRED]
  src/ui/app_tests.rs → docs/TESTING.md
- `Keychain` --implements--> `System keychain (Keychain, Credential Manager, Secret Service)`  [INFERRED]
  src/github/token.rs → docs/NETWORK.md
- `SystemKeychain` --implements--> `System keychain (Keychain, Credential Manager, Secret Service)`  [INFERRED]
  src/github/token.rs → docs/NETWORK.md
- `On Windows a timed-out Git command ends with every program it started` --conceptually_related_to--> `GitJob`  [INFERRED]
  docs/release-notes/v0.0.10.md → src/git/reap.rs

## Import Cycles
- 1-file cycle: `vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/term/mod.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/grid/storage.rs -> vendor/alacritty_terminal/src/grid/storage.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/term/cell.rs -> vendor/alacritty_terminal/src/term/cell.rs`
- 1-file cycle: `src/ui/settings.rs -> src/ui/settings.rs`
- 1-file cycle: `src/ui/widgets.rs -> src/ui/widgets.rs`
- 1-file cycle: `src/ui/home.rs -> src/ui/home.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/tty/windows/mod.rs -> vendor/alacritty_terminal/src/tty/windows/mod.rs`
- 1-file cycle: `src/github/http.rs -> src/github/http.rs`
- 1-file cycle: `src/git/reap.rs -> src/git/reap.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/selection.rs -> vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/selection.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/vi_mode.rs -> vendor/alacritty_terminal/src/term/mod.rs`
- 2-file cycle: `src/ui/mod.rs -> src/ui/task.rs -> src/ui/mod.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/grid/mod.rs -> vendor/alacritty_terminal/src/grid/row.rs -> vendor/alacritty_terminal/src/grid/mod.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/grid/mod.rs -> vendor/alacritty_terminal/src/term/cell.rs -> vendor/alacritty_terminal/src/grid/mod.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/grid/mod.rs -> vendor/alacritty_terminal/src/index.rs -> vendor/alacritty_terminal/src/grid/mod.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/grid/mod.rs -> vendor/alacritty_terminal/src/grid/storage.rs -> vendor/alacritty_terminal/src/grid/mod.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/grid/row.rs -> vendor/alacritty_terminal/src/term/cell.rs -> vendor/alacritty_terminal/src/grid/row.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/term/cell.rs -> vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/term/cell.rs`
- 2-file cycle: `src/ui/settings.rs -> src/ui/test_support.rs -> src/ui/settings.rs`
- 2-file cycle: `src/ui/home.rs -> src/ui/widgets.rs -> src/ui/home.rs`

## Hyperedges (group relationships)
- **Layered underwater scene: water behind, the monster, water in front** — assets_icon_underwater_background, assets_icon_cthulhu_git_mark, assets_icon_foreground_water [EXTRACTED 1.00]
- **BSD packages under Colin T.A. Gray's copyright** — assets_syntaxes_syntax_licenses_apache_syntax, assets_syntaxes_syntax_licenses_cobol_syntax, assets_syntaxes_syntax_licenses_zenburn_theme [EXTRACTED 1.00]
- **Repository Card Status at a Glance** — docs_images_home_repository_card, docs_images_home_current_branch_label, docs_images_home_upstream_sync_status, docs_images_home_last_commit_summary [EXTRACTED 1.00]
- **Repository screen three-pane layout** — docs_images_repository_branch_sidebar, docs_images_repository_commit_history_table, docs_images_repository_commit_detail_panel, docs_images_repository_bottom_toolbar [EXTRACTED 1.00]
- **Lucide-static UI icon set (ISC license, 24x24, stroke=currentColor so the UI can tint them)** — assets_icons_arrow_down_to_line, assets_icons_arrow_left, assets_icons_circle_user_round, assets_icons_cloud_download, assets_icons_folder, assets_icons_git_branch, assets_icons_github, assets_icons_house, assets_icons_info, assets_icons_key_round, assets_icons_panel_left, assets_icons_panel_right, assets_icons_settings, assets_icons_terminal, assets_icons_type, assets_icons_x [EXTRACTED 1.00]
- **Stopping git and the shell with every process they started** — docs_release_notes_v0_0_6_timeout_process_group_kill, docs_release_notes_v0_0_6_terminal_session_shutdown, docs_release_notes_v0_0_9_windows_process_tree_kill, docs_release_notes_v0_0_9_no_recycled_pid_signal, docs_release_notes_v0_0_9_terminal_restart [INFERRED 0.85]
- **Contained unsafe policy across the Rust guides** — agents_skills_rust_best_practices_skill_contained_unsafe, agents_skills_rust_best_practices_references_effective_rust_item_16, agents_skills_rust_best_practices_references_microsoft_rust_guidelines_m_unsafe, agents_skills_rust_best_practices_references_rust_design_patterns_contain_unsafety_in_small_modules [INFERRED 0.85]
- **Repository config never runs code: hardening of every git child across releases** — docs_release_notes_v0_0_1_non_mutating_git, docs_release_notes_v0_0_3_branch_read_without_status, docs_release_notes_v0_0_3_inherited_history_guard, docs_release_notes_v0_0_6_git_env_scrub, docs_release_notes_v0_0_8_no_textconv_no_ext_diff, docs_release_notes_v0_0_9_partial_clone_no_connect, docs_release_notes_v0_0_9_no_relative_path_programs, docs_release_notes_v0_0_9_writes_require_dotgit [INFERRED 0.85]
- **Where the GitHub token may go and how its copies are handled** — docs_release_notes_v0_0_5_github_auth_token, docs_release_notes_v0_0_6_picture_url_redaction, docs_release_notes_v0_0_6_keychain_call_timeout, docs_release_notes_v0_0_8_keychain_late_result_discard, docs_release_notes_v0_0_9_token_host_allowlist, docs_release_notes_v0_0_9_github_error_without_url, docs_release_notes_v0_0_9_token_wiping, docs_release_notes_v0_0_9_gh_absolute_paths [INFERRED 0.85]
- **Shared panic policy across the Rust guides** — agents_skills_rust_best_practices_skill_panics_are_not_exceptions, agents_skills_rust_best_practices_skill_failure_mechanism_by_contract, agents_skills_rust_best_practices_references_effective_rust_item_18, agents_skills_rust_best_practices_references_microsoft_rust_guidelines_m_panic_is_stop, agents_skills_rust_best_practices_references_microsoft_rust_guidelines_m_panic_on_bug, agents_skills_rust_best_practices_references_google_rust_style_guide_errors_by_api_contract [INFERRED 0.85]
- **GitHub token protection from entry to request** — docs_network_github_auth, docs_network_token_import, docs_network_system_keychain, docs_network_token_check, docs_network_redirect_allowlist, docs_ui_network_and_keychain_from_main, docs_testing_github_http_token_tests, docs_testing_github_auth_tests [INFERRED 0.95]
- **Release pipeline, from a tag to the installed package** — docs_how_to_changelog_checklist, docs_how_to_changelog_semver_tags, docs_how_to_changelog_release_notes_files, docs_how_to_changelog_tag_triggered_release, github_workflows_release, github_workflows_build, docs_how_to_changelog_release_assets, docs_how_to_changelog_signed_channels, readme_install_script [INFERRED 0.95]
- **Defenses that keep a repository's code from running on a read** — security_repository_untrusted, agents_hardened_git_prefix, agents_filters_off_on_reads, agents_read_no_protocol, docs_git_filters_off, docs_git_absolute_child_path, docs_limits_partial_clones, docs_testing_git_security_suite [INFERRED 0.95]
- **One diff viewer for View changes and the commit window** — docs_ui_diff_viewer, docs_ui_view_changes, docs_ui_commit_window, docs_ui_rustext_egui, docs_ui_egui_version_pin, src_ui_diff_view, docs_testing_diff_viewer_tests [INFERRED 0.95]
- **Staging and committing from the bottom bar, undone when the window is left** — docs_ui_commit_window, docs_git_uncommitted_changes, docs_git_index_snapshot, docs_git_commit_command, docs_limits_leave_restores_staged, docs_testing_commit_suite, docs_testing_commit_window_tests [INFERRED 0.95]
- **Test isolation toolkit (nothing of the runner's machine is touched)** — agents_skills_write_a_test_skill_keep_off_the_runner_s_machine, agents_skills_write_a_test_skill_whole_window_test, agents_skills_write_a_test_skill_test_fixtures, agents_skills_write_a_test_skill_self_re_execution, tests_common_mod_hermetic_git, tests_common_child_assert_child_ok, src_ui_test_support_offline, src_ui_github_auth_memory_keychain, src_ui_github_auth_keychain_that_answers, src_ui_github_auth_offline, src_ui_avatars_avatarservice_disabled, src_ui_app_tests_appsettings_harness, src_ui_terminal_begin_test_shell [INFERRED 0.95]

## Communities (157 total, 18 thin omitted)

### Community 0 - "Vendored terminal: Term handler"
Cohesion: 0.04
Nodes (26): block_selection_works(), clear_saved_lines(), clearing_scrollback_resets_display_offset(), clearing_scrollback_sets_vi_cursor_into_viewport(), clearing_viewport_keeps_history_position(), clearing_viewport_with_vi_mode_keeps_history_position(), damage_cursor_movements(), damage_public_usage() (+18 more)

### Community 1 - "History table tests"
Cohesion: 0.06
Nodes (129): HistoryColumns, .RANGE, a_co_author_is_not_given_the_authors_picture(), a_commit_links_to_the_github_repository_it_was_pushed_to(), a_lit_lane_asks_for_frames_only_while_it_is_visible_and_focused(), a_reload_keeps_the_chosen_commit_and_its_changes_only_while_it_can_still_come_back(), a_tag_name_that_fits_is_painted_whole(), a_thousand_commits() (+121 more)

### Community 2 - "Whole window tests"
Cohesion: 0.06
Nodes (110): a_folder_outside_a_repository_shows_its_error_where_it_was_picked(), a_path_that_is_no_folder_on_the_command_line_opens_home_with_the_error(), a_repository_that_lost_its_git_folder_does_not_turn_into_the_one_around_it(), a_running_job_holds_every_screen(), a_save_that_fails_shows_in_settings(), a_switch_shows_where_head_landed_and_what_git_said(), AppSettings, assert_home() (+102 more)

### Community 3 - "Vendored terminal: search tests"
Cohesion: 0.07
Nodes (63): Grid<T>, accurate_size_hint(), cell(), grow_reflow(), grow_reflow_disabled(), grow_reflow_multiline(), scroll_down(), scroll_down_with_history() (+55 more)

### Community 4 - "Repository view tests"
Cohesion: 0.12
Nodes (52): ListedBranch, a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name(), a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window(), another_commit_starts_at_the_top_of_the_sidebar(), assert_current_row_only_closes(), assert_in_window(), assert_marked_current(), assert_no_checkout() (+44 more)

### Community 5 - "Keychain store and errors"
Cohesion: 0.05
Nodes (50): GitHub token in the system keychain (keyring crate, one worker thread), a_grandchild_holding_stdout_does_not_pin_the_wait(), a_hung_child_is_killed_after_the_timeout(), a_keychain_failure_keeps_its_reason_in_the_right_sentence(), a_keychain_whose_store_panicked_says_its_worker_stopped(), a_late_save_does_not_overwrite_a_newer_delete(), a_save_does_not_write_when_the_stored_value_cannot_be_read(), a_saved_token_loads_until_it_is_deleted() (+42 more)

### Community 6 - "Settings pages and palette use"
Cohesion: 0.06
Nodes (65): ApiStatus, about_logo(), ABOUT_LOGO, about_page(), about_row(), AboutInfo, account_line(), appearance_page() (+57 more)

### Community 7 - "Git core: errors, repository and staging"
Cohesion: 0.05
Nodes (90): Shows repository name, root folder and branch (no commits, detached HEAD), Clear errors for an unreadable .git folder and for opening a .git folder itself, count_commits(), Git, GitError, Broken, Command, InsideGitDir (+82 more)

### Community 8 - "Settings file I/O"
Cohesion: 0.06
Nodes (51): lib crate (src/lib.rs: git/, github/, settings.rs), Settings file never corrupted, overwritten after a failed load, or written through a symlink, Window opens maximized first, then restores saved position, size and maximized state, SETTINGS.md (settings logic map), eframe app.ron (window position, zoom, layout memory), Settings fields table, Per-OS settings.json location (directories::ProjectDirs), ui_font and terminal_font ids (+43 more)

### Community 9 - "UI icons"
Cohesion: 0.07
Nodes (19): arrow-down-to-line icon (Lucide v1.49.0, ISC): downward arrow onto a baseline, arrow-left icon (Lucide v1.49.0, ISC): left-pointing back arrow, circle-user-round icon (Lucide v1.49.0, ISC): user head and shoulders inside a circle (avatar), cloud-download icon (Lucide v1.49.0, ISC): cloud with a downward arrow, folder icon (Lucide v1.49.0, ISC): closed file folder, github icon (Lucide v1.0.0, ISC, older than the other icons' v1.49.0): Octocat head-and-tail outline, house icon (Lucide v1.49.0, ISC): house with a door (Home), key-round icon (Lucide v1.49.0, ISC): key with a round bow (+11 more)

### Community 10 - "Git security tests"
Cohesion: 0.07
Nodes (68): a_filter_that_cannot_be_turned_off_is_refused(), a_finished_git_returns_while_a_grandchild_holds_stdout(), a_huge_rev_parse_output_is_refused_not_used_as_a_root(), a_repository_planted_in_a_clone_refuses_every_write(), assert_child_opens(), assert_did_not_run(), assert_dubious_path_is_quoted(), assert_filter_appended() (+60 more)

### Community 11 - "Home screen"
Cohesion: 0.08
Nodes (51): a_card_name_stops_before_its_remove_button(), a_card_shows_the_branch_the_commit_and_the_upstream(), a_short_window_scrolls_the_brand_to_its_last_banner(), BRANCH_ICON, branch_line(), brand_block(), BRAND_PANEL, card_body() (+43 more)

### Community 12 - "Network and Settings tests"
Cohesion: 0.06
Nodes (71): Uncommon glyph coverage (every bundled face draws every screen), decode(), relative_time(), relative_times_read_naturally(), a_keychain_that_fails_leaves_the_token_to_be_removed(), a_saved_token_cannot_be_undone_back_into_the_field(), about_puts_the_copyright_opposite_copy_version_info(), about_shows_the_commit_and_a_repository_url_without_a_token() (+63 more)

### Community 13 - "Unusual repository states"
Cohesion: 0.09
Nodes (41): switch_branch(), a_bare_repository_opens_at_its_git_dir(), a_commit_with_an_unusable_date_still_opens(), a_corrupt_head_does_not_open(), a_detached_head_opens_whatever_git_warns(), a_detached_head_opens_when_its_history_is_broken(), a_folder_name_ending_in_cr_or_lf_keeps_its_root(), a_folder_that_may_not_be_entered_is_not_blamed_on_git() (+33 more)

### Community 14 - "History reading and principal branch"
Cohesion: 0.07
Nodes (62): History follows the commits of the branches on show, Commit graph: one colored lane per checked branch, joining where histories meet, Neighboring branches get distinct graph colors; checked-out branch keeps the first, a_checked_main_is_principal_ahead_of_detached_head(), a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author(), a_merge_opens_a_lane_and_shifts_the_ones_to_its_right(), a_parent_cycle_is_laid_out_once(), a_parent_outside_the_list_does_not_leave_a_dangling_lane() (+54 more)

### Community 15 - "GitHub sign-in (UI)"
Cohesion: 0.08
Nodes (40): Verify refuses a GitHub App installation token (ghs_), Import from GitHub CLI accepts ghs_ installation tokens, GitHub Auth: optional read-only token in Keychain, Credential Manager or Secret Service, GitHub CLI token import skips non-executable files and looks in ~/.local/bin, Token page reports unsaved tokens and keychain failures truthfully, GitHub token states (src/ui/github_auth.rs), a_delete_clears_the_keychain_flag_only_when_it_worked(), a_failed_check_says_why() (+32 more)

### Community 16 - "Git execution and limits"
Cohesion: 0.04
Nodes (76): a_dubious_path_outside_cwd_is_not_offered(), a_git_child_never_prompts_on_the_terminal(), a_read_error_is_not_an_empty_success(), abandoned_reader_error(), apple_suffix_is_not_read_as_a_version_component(), apply_child_path(), CappedRead, capture() (+68 more)

### Community 17 - "Log parsing"
Cohesion: 0.08
Nodes (44): A commit date Git cannot read no longer keeps its repository from opening, Co-authored-by trailers shown in the Author column (+N for more), commit_glance_reads_the_date_and_the_whole_subject(), is_local_stamp(), parse_commit_glance(), parse_graph_record(), parse_parents(), a_long_message_is_cut_on_a_character() (+36 more)

### Community 18 - "Docs: interface, limits and tests"
Cohesion: 0.09
Nodes (31): Docs map (a change that makes a doc false updates it in the same commit), write-a-test skill, egui_kittest conventions (role and label queries, click_accesskit, step()), proptest conventions (prop_assert!, 64 cases, failures as named rows), Test fixtures (hermetic repositories, git 2.15 floor, planted scripts), Co-authored-by trailer parsing (matched like VS Code), Git layer (src/git/), Reading the history (graph.rs, log.rs): one git log, 1001 commits, 300 tips (+23 more)

### Community 19 - "Vendored terminal: cursor and mode state"
Cohesion: 0.03
Nodes (28): Charsets, Cursor, Grid, GridCell, HYPERLINK_ID_SUFFIX, line_length_works(), line_length_works_with_wrapline(), LineLength (+20 more)

### Community 20 - "Repository read integration tests"
Cohesion: 0.12
Nodes (42): commit_hover(), file_diff(), latest_commit(), pull_ff_only(), a_branch_whose_name_or_hash_is_also_a_tag_head_or_file_still_opens(), a_commit_is_on_a_remote_once_one_of_its_branches_reaches_it(), a_file_patch_holds_only_that_files_lines(), a_file_too_long_to_compare_whole_comes_as_an_excerpt() (+34 more)

### Community 21 - "App state and repository opening"
Cohesion: 0.11
Nodes (10): Add a setting procedure, Window state machine (app_tests.rs, app_tests/commit.rs, app_tests/workers.rs), How a repository opens, Workers (a thread, a channel and a repaint per job), FontService, CthulhuApp, Stopped, Screen (+2 more)

### Community 22 - "HTTP transport and limits"
Cohesion: 0.06
Nodes (46): Whole window test (CthulhuApp::new given a disabled AvatarService and an offline GitHubAuth), GitHub token sent only to api.github.com over HTTPS, Redirect host allowlist, Transport (main.rs hands the window the real one and the system keychain; tests pass fakes), GitHub transport and token tests (http.rs, token.rs), a_body_over_the_cap_is_an_error_not_a_truncation(), a_read_error_is_not_a_short_body(), a_redirect_chain_sends_the_token_only_to_the_api() (+38 more)

### Community 23 - "Release notes 0.0.1-0.0.8"
Cohesion: 0.08
Nodes (35): Cthulhu Git 0.0.1 release notes, Git 2.15 or newer required (never bundled), Linux packages need glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40), App icon in the Dock, Finder, Windows taskbar/Explorer and Linux menus, Release downloads: universal macOS dmg, Windows x86-64 zip, Linux AppImage, .deb, .rpm, .tar.gz with checksums.txt, safe.directory hint: shows the git config command to trust another user's repository, Unsigned macOS app (Open Anyway, or xattr -dr com.apple.quarantine), Cthulhu Git 0.0.2 release notes (+27 more)

### Community 24 - "Diff viewer tests"
Cohesion: 0.06
Nodes (34): a_change_without_lines_says_why(), a_file_opens_with_no_word_shaded(), a_link_in_a_file_does_not_open(), an_excerpt_is_a_diff_with_its_notice_and_no_line_numbers(), CHANGED_WORD_ALPHA, close_on_escape(), COLORING_TIME, Colors (+26 more)

### Community 25 - "Terminal prompt and colors"
Cohesion: 0.06
Nodes (39): alacritty_terminfo_installed(), alacritty_window_vars(), ansi_color(), BUTTONS, cell_holds_prompt(), close_all(), DETAIL_MIN_HEIGHT, dim() (+31 more)

### Community 26 - "Window state tests"
Cohesion: 0.10
Nodes (41): Window state without its screens, and what a launch asks the network and keychain for (state_tests.rs, task.rs), apply_refresh(), JobError, Git, loaded_settings(), Refreshed, selected_tips(), SyncOutcome (+33 more)

### Community 27 - "Vendored terminal: Unix PTY"
Cohesion: 0.06
Nodes (15): default_shell_command(), from_fd(), get_pw_entry(), die!, new(), Passwd, Pty, PTY_CHILD_EVENT_TOKEN (+7 more)

### Community 28 - "Avatar images and initials"
Cohesion: 0.09
Nodes (16): Avatar cache (.img kept 7 days, .miss kept 1 day), a_person_keeps_one_color_and_people_spread_over_the_lanes(), IMAGE_TTL, initials(), initials_color(), initials_use_the_first_and_last_words(), MAX_DECODE_BYTES, MAX_SIDE (+8 more)

### Community 29 - "Vendored terminal: regex search"
Cohesion: 0.08
Nodes (18): screen_cells(), GridIterator, Indexed, Boundary, Cursor, Grid, None, Point (+10 more)

### Community 30 - "Vendored terminal: row storage"
Cohesion: 0.09
Nodes (19): char, filled_row(), grow_after_zero(), grow_before_zero(), indexing(), indexing_above_inner_len(), initialize(), MAX_CACHE_SIZE (+11 more)

### Community 31 - "Syntax definitions: MIT"
Cohesion: 0.08
Nodes (50): Ada syntax, AsciiDoc syntax, AWK syntax, Bundled syntaxes, CFML syntax, CMake syntax, cmd-help syntax, CoffeeScript syntax (+42 more)

### Community 32 - "Repository view"
Cohesion: 0.09
Nodes (51): Palette (named color roles), CommitDetail, Person, RepoContext, AvatarService, Job, tag_chips(), OpenedRepo (+43 more)

### Community 33 - "Terminal interaction tests"
Cohesion: 0.11
Nodes (30): a_drag_selects_from_the_side_it_starts_on(), asked(), check_sent(), click(), click_in_a_row(), clicks_in_a_row_select_a_word_or_a_line(), copied(), drag() (+22 more)

### Community 34 - "History table and branch labels"
Cohesion: 0.04
Nodes (61): a_column_dragged_to_its_minimum_stores_the_smallest_share(), a_lit_branch_shows_on_a_row_by_its_dot_or_a_line(), a_narrow_panel_scrolls_instead_of_squeezing(), AUTHOR_MIN, AVATAR, AVATAR_STEP, BRANCH_MIN, CELL_PAD (+53 more)

### Community 35 - "Commit hover card"
Cohesion: 0.06
Nodes (42): GraphBranch, CommitHover, CommitStats, GitHubRemote, ordered_branches(), the_checked_out_branch_is_labeled_before_the_others(), a_co_authors_row_stays_inside_the_card(), a_date_git_cannot_read_is_said_to_be_unknown() (+34 more)

### Community 36 - "Shared egui widgets"
Cohesion: 0.07
Nodes (24): FOLDER_BUSY, WINDOW_SIZE, a_centered_column_has_the_same_room_on_each_side(), ACTION_BUTTON, bar_frame(), centered_column(), clipboard_toast_id(), CLIPBOARD_TOAST_LIFT (+16 more)

### Community 37 - "Vendored terminal: Windows blocking I/O"
Cohesion: 0.07
Nodes (8): spawn_named(), Interest, Registration, ThreadWaker, UnblockedReader, UnblockedReader<R>, UnblockedWriter, UnblockedWriter<W>

### Community 38 - "Vendored terminal: vi motions"
Cohesion: 0.10
Nodes (41): EventListener, VoidListener, Direction, Left, Right, Config, RenderableContent<'a>, Term (+33 more)

### Community 39 - "Vendored terminal: cells"
Cohesion: 0.11
Nodes (6): Cell, CellExtra, grid::Row<Cell>, Hyperlink, HyperlinkInner, VteHyperlink

### Community 40 - "Commit window: state and files"
Cohesion: 0.09
Nodes (24): StageState, Conflict, Partial, Staged, Unstaged, a_box_answers_before_git_does(), Answer, change_pane() (+16 more)

### Community 41 - "Git fixtures and commit tests"
Cohesion: 0.08
Nodes (47): FileView, Excerpt, Notice, Texts, literal(), pathspecs(), read_view(), stage() (+39 more)

### Community 42 - "Vendored terminal: selection"
Cohesion: 0.14
Nodes (26): Side, across_adjacent_lines_upward_final_cell_exclusive(), Anchor, between_adjacent_cells_left_to_right(), between_adjacent_cells_right_to_left(), block_is_empty(), block_selection(), line_selection() (+18 more)

### Community 43 - "Diff parsing"
Cohesion: 0.10
Nodes (30): a_long_diff_line_is_cut(), a_long_diff_says_so(), a_patch_with_the_whole_file_gives_both_sides(), an_excerpt_says_where_each_stretch_is(), excerpt(), EXCLUDE, FEW_LINES, header_lines() (+22 more)

### Community 44 - "Vendored terminal: ConPTY"
Cohesion: 0.06
Nodes (12): info icon (Lucide v1.49.0, ISC): letter i inside a circle, 0.24.1: shell RCs not sourced on macOS; fixes to search, activation variables, PTY descriptors and ConPTY, add_windows_env_key_value_to_block(), ClosePseudoConsoleFn, Conpty, ConptyApi, convert_custom_env(), CreatePseudoConsoleFn (+4 more)

### Community 45 - "Git discovery"
Cohesion: 0.09
Nodes (38): Git discovery: CTHULHU_GIT, then PATH, then per-platform install locations, 'Git did not answer' when git --version takes too long; a Git that does not run is named with its error, inputs, a_relative_override_is_anchored_to_the_process_directory(), a_version_probe_that_times_out_is_not_a_missing_git(), anchored_override(), Candidates, duplicate_locations_are_searched_once() (+30 more)

### Community 46 - "GitHub API client and errors"
Cohesion: 0.08
Nodes (46): Commit authors from api.github.com (upstream, origin, first GitHub remote), GitHub Auth (optional read-only token), src/github/ module map (remote, avatar_url, http, client, resolver, token), Network and privacy, GitHub API rate limits (60 an hour, 5,000 with a token) and pauses, System keychain (Keychain, Credential Manager, Secret Service), Token check (GET /user after a Save or Verify), Token import (gh auth token, GH_TOKEN, GITHUB_TOKEN) (+38 more)

### Community 47 - "Release notes 0.0.9"
Cohesion: 0.06
Nodes (20): On Windows a timed-out Git command ends with every program it started, Author avatars from GitHub and Gravatar, cached, initials as fallback, A slow picture tries the next URL instead of being remembered as missing, Cthulhu Git 0.0.9 release notes, Avatars asked again after a rate limit, server error or dropped connection; rate-limit wait capped at a day, Changes list shows each file's name first, then its folder; renames read 'new name (was old path)', A disabled button says why on hover, A folder that fails to open leaves the open repository on screen with the error (+12 more)

### Community 48 - "Vendored terminal: Windows child exit"
Cohesion: 0.07
Nodes (6): ChildEvent, child_exit_callback(), ChildExitSender, ChildExitWatcher, event_is_emitted_when_child_exits(), Interest

### Community 49 - "Settings file tests"
Cohesion: 0.11
Nodes (21): Settings file: theme, last repository (reopened on launch) and recents, Settings saved by Windows Notepad load (UTF-8 BOM, null recents), a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is(), a_directory_at_the_settings_path_is_an_error(), a_null_recent_list_loads_empty(), a_read_only_folder_is_a_write_error(), a_save_replaces_what_it_finds_without_writing_through_it(), a_utf8_bom_before_the_json_still_loads() (+13 more)

### Community 50 - "Co-author proptests"
Cohesion: 0.13
Nodes (23): arb_bytes(), arb_coauthor_line(), arb_commit(), arb_email_addr(), arb_field_name(), arb_key(), arb_oid(), arb_person() (+15 more)

### Community 51 - "Vendored terminal: Windows PTY"
Cohesion: 0.13
Nodes (10): cmdline(), Pty, PTY_CHILD_EVENT_TOKEN, PTY_READ_WRITE_TOKEN, push_escaped_arg(), ReadPipe, test_cmdline(), test_escape() (+2 more)

### Community 52 - "Avatar lookup tests"
Cohesion: 0.16
Nodes (13): a_disabled_service_never_queues_work(), a_lookup_ends_with_a_picture_a_miss_or_a_retry(), a_new_token_forgets_only_what_it_may_change(), Ready, Retry, lanterns(), lock(), pending() (+5 more)

### Community 53 - "Changes window"
Cohesion: 0.12
Nodes (23): CommitFile, a_file_opens_at_its_first_line(), a_long_file_list_lays_out_only_the_rows_in_view(), Changes, diff_pane(), DiffCache, file_counts(), file_list() (+15 more)

### Community 54 - "Vendored terminal: event loop messages"
Cohesion: 0.04
Nodes (33): Event, Bell, ClipboardLoad, ClipboardStore, ColorRequest, CursorBlinkingChange, Exit, MouseCursorDirty (+25 more)

### Community 55 - "GitHub remotes and commit accounts"
Cohesion: 0.12
Nodes (22): CommitAccount, CommitAccounts, builds_links(), github_authority(), github_remotes(), GitHubRepo, is_github_host(), lists_upstream_then_origin_then_the_other_github_remotes() (+14 more)

### Community 56 - "Reaping hung processes"
Cohesion: 0.09
Nodes (25): RemoveDir, reap(), stop_group(), stop_leftovers(), descendant_pids(), GitJob, group_leader(), is_descendant() (+17 more)

### Community 57 - "Commit window: modal and tests"
Cohesion: 0.08
Nodes (21): a_huge_change_lists_its_first_files(), box_named(), changes(), checked(), commit_says_what_it_waits_for(), escape_waits_for_the_commit_to_end(), how_a_commit_ends_decides_what_stays(), LIST_WIDTH (+13 more)

### Community 58 - "Avatar resolution tests"
Cohesion: 0.21
Nodes (28): gravatar_url(), auth_value(), a_commit_lookup_settles_the_person_unless_it_failed_for_now(), a_listing_that_fails_for_now_is_tried_again_for_the_next_person(), a_listing_that_keeps_failing_gives_way_to_the_commit(), a_mailmapped_author_is_found_through_their_commit(), a_new_token_forgets_what_the_api_said(), a_new_token_lifts_a_rate_limit_pause() (+20 more)

### Community 59 - "Background tasks and history load"
Cohesion: 0.07
Nodes (23): GraphTip, HistoryGraph, EXIT_WAIT, GlanceResult, GraphLoad, HISTORY_LIMIT, left_behind(), load() (+15 more)

### Community 60 - "Security invariants and running git"
Cohesion: 0.12
Nodes (23): Work tree reads turn off every filter.* and stay out of submodules, Inherited GIT_* variables scrubbed (except SSH and askpass), Timed-out git killed with its process group, descendants or Job Object, Hardened git prefix (repository config never runs code on a read), Reads allowed no protocol (empty GIT_ALLOW_PROTOCOL, GIT_NO_LAZY_FETCH), Staging, commit, fetch, pull and switch refuse a repository without a .git, Security invariants, Git output, HTTP bodies and images capped in size (+15 more)

### Community 61 - "Interface fonts"
Cohesion: 0.10
Nodes (28): FONTS.md (bundled font faces map), Add a face procedure, Bundled font faces (assets/fonts/), Departure Mono (drawn at 11 pt), Font id resolution (settings id to face; unknown falls back to Ubuntu or Meslo LGS NF), Terminal face catalog (TERMINAL_FACES), BUILTIN_TERMINAL_ID, DEFAULT_TERMINAL_ID (+20 more)

### Community 62 - "User shell selection"
Cohesion: 0.11
Nodes (27): bare_shell(), chosen_unix_shell(), conpty_program(), ensure_cwd(), env_name_is_safe(), HostOs, Linux, Macos (+19 more)

### Community 63 - "Git discovery tests"
Cohesion: 0.20
Nodes (26): discover_with(), a_git_that_does_not_run_is_named(), a_git_whose_stderr_a_setsid_helper_holds_returns_its_output_if_it_succeeded(), a_relative_override_runs_the_git_in_the_start_directory(), a_silent_git_on_path_is_skipped_for_the_next_one(), a_timed_out_version_probe_stops_its_setsid_grandchild(), an_override_without_a_usable_version_is_rejected(), broken_candidate_falls_through_to_the_next() (+18 more)

### Community 64 - "Terminal shell process tests"
Cohesion: 0.15
Nodes (18): a_shell_takes_a_new_size(), child_relative_shell_does_not_execute_a_planted_binary(), close_all_stops_the_shell_before_it_returns(), closing_an_exited_shell_spares_the_process_that_took_its_pid(), dropped_shell_kills_a_job_that_left_the_session(), plain_sh_in_temp(), process_is_running(), screen_text() (+10 more)

### Community 65 - "Fonts under the OFL"
Cohesion: 0.10
Nodes (33): assets/fonts/aspekta/OFL.txt (font licence notice), Aspekta font (Reserved Font Name "Aspekta"), Ivo Dolenc (Aspekta copyright holder, 2025), assets/fonts/departure-mono/OFL.txt (font licence notice), Helena Zhang (copyright holder, 2022–2024), assets/fonts/ibm-plex-sans/OFL.txt (font licence notice), IBM Corp. (Plex copyright holder, 2017), IBM Plex font (Reserved Font Name "Plex") (+25 more)

### Community 66 - "Themes and palette"
Cohesion: 0.18
Nodes (18): One theme, no theme picker, THEMES.md (theme logic map), Add a theme procedure, Add a color role procedure, Theme resolution (settings id to palette to egui Visuals), THEME, apply(), apply_sets_visuals_and_current() (+10 more)

### Community 67 - "Branches and upstreams"
Cohesion: 0.17
Nodes (25): Branch, branches(), classify_upstream(), committer_time_is_unix_seconds_or_absent(), counts_are_unsigned_integers(), current_branch_is_first_and_unborn_is_inserted(), detached_head_marks_no_branch_current(), empty_output_is_no_branches() (+17 more)

### Community 68 - "Shell session and input"
Cohesion: 0.15
Nodes (18): Terminal selects a word on two clicks and a line on three; middle button pastes on Linux, bracketed(), button_code(), CellHit, cursor_key(), handle_pointer(), InputState, motion_code() (+10 more)

### Community 69 - "Test process checks"
Cohesion: 1.00
Nodes (3): assert_recorded_pid_is_dead(), process_is_alive(), wait_dead()

### Community 70 - "Docs: limits and staging"
Cohesion: 0.10
Nodes (27): git-commit-horizontal icon (Lucide v1.49.0, ISC): a commit circle on a horizontal line, Index snapshot and restore (write-tree, then reset -q <tree> of the touched paths), Every path passed as a :(literal) pathspec, Reading the repository (repo.rs), What is not committed (stage.rs), Lucide interface icons (assets/icons/), Commit window lists the first 5,000 changed files, Conflicts are resolved in a terminal (+19 more)

### Community 71 - "Release workflow step inputs"
Cohesion: 0.22
Nodes (9): with, fetch-depth, files, generate_release_notes, merge-multiple, name, path, persist-credentials (+1 more)

### Community 72 - "History columns"
Cohesion: 0.20
Nodes (8): Column, .ALL, Author, Branch, Graph, Hash, Message, default_per_mille()

### Community 73 - "Release workflow: channels job"
Cohesion: 0.20
Nodes (10): needs, uses, environment, name, needs, runs-on, timeout-minutes, jobs (+2 more)

### Community 74 - "UI test fixtures"
Cohesion: 0.17
Nodes (20): the_settings_folder_button_sits_right_of_home_and_browses(), about_info(), ActionLog, bar_buttons(), button_covering(), commit(), drive_settings(), FixtureCommit (+12 more)

### Community 75 - "Icon names"
Cohesion: 0.11
Nodes (18): Icon, ArrowDownToLine, ArrowLeft, CircleUserRound, CloudDownload, Folder, GitBranch, GitCommit (+10 more)

### Community 76 - "build.rs script"
Cohesion: 0.14
Nodes (21): embed_source_revision(), embed_windows_resources(), git_executable(), git_line(), GIT_PROGRAM, ICON_SVG, load_svg(), main() (+13 more)

### Community 77 - "Fetch, pull and switch"
Cohesion: 0.10
Nodes (21): Fetch the upstream and fast-forward-only Pull next to the current branch, Switch the checked-out local branch: git switch --no-guess (Git 2.23+) or verified git checkout, Branch switch and pull work in a partial clone with Git 2.45 or newer, a_unicode_space_git_accepts_is_a_legal_branch_name(), assert_switch_args(), branch_name_is_switchable(), checkout_args_end_the_options_before_the_branch(), checkout_args_reject_dotdot_newline_and_check_ref_format() (+13 more)

### Community 78 - "Build workflow package jobs"
Cohesion: 0.06
Nodes (42): Linux glibc 2.39 baseline (Ubuntu 24.04 runner), env, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, MACOSX_DEPLOYMENT_TARGET, RESVG_VERSION, TARGET, jobs (+34 more)

### Community 79 - "Rust skill: style and panics"
Cohesion: 0.11
Nodes (3): Google Rust Style Guide (digest), rust-best-practices skill, Documentation sections (# Examples, # Errors, # Panics, # Safety)

### Community 80 - "Release process and notes 0.0.10"
Cohesion: 0.14
Nodes (15): HOW-TO-CHANGELOG.md (release notes and publishing), Release checklist (PR, CI, merge, tag, watch), Recovering from a failed Release workflow, Keep a Changelog sections (Added, Changed, Deprecated, Removed, Fixed, Security), Release assets (dmg, setup.exe, zip, AppImage, deb, rpm, tar.gz, checksums.txt), Release notes files (docs/release-notes/<tag>.md), Signed APT and RPM indexes and Homebrew Cask updated by the same tag, Release notes template (+7 more)

### Community 81 - "Graph lane painting"
Cohesion: 0.20
Nodes (11): add_crest_disc(), add_crest_segment(), add_glow_disc(), add_glow_segment(), add_rings(), chip_fill(), crest_color(), glow_share() (+3 more)

### Community 82 - "Proptest strategies"
Cohesion: 0.33
Nodes (4): arb_stderr(), arb_text(), arb_version_input(), proptest_config()

### Community 83 - "Vendored terminal: PTY event loop"
Cohesion: 0.18
Nodes (4): EventLoop<T, U>, PeekableReceiver<T>, State, Writing

### Community 84 - "AGENTS.md rules"
Cohesion: 0.14
Nodes (9): AGENTS.md (project instructions), BeautifulRust 1.6.0 skills (rust-best-practices, rust-review, rust-port), bin crate (src/main.rs, src/ui/), CI commands (fmt, clippy, test, deny, shear) on Linux, macOS and Windows, Repository skills (.agents/skills/: write-a-test, check-other-targets, rust-*), Test rules, CLAUDE.md (imports AGENTS.md), Avatars, links and Settings pages without network (network_tests.rs) (+1 more)

### Community 86 - "Terminal widget"
Cohesion: 0.14
Nodes (22): adopt_starting(), begin_shell(), begin_test_shell(), clamp_fraction(), copy_selection(), drag_split(), exited_prompt(), focus_id() (+14 more)

### Community 87 - "Terminal keyboard input"
Cohesion: 0.15
Nodes (21): alt_letter_key(), apply_key(), clipboard_key(), consumes(), control_code(), csi_tilde(), encode_key(), handle_keys() (+13 more)

### Community 88 - "Vendored terminal: PTY traits"
Cohesion: 0.18
Nodes (7): EventedPty, EventedReadWrite, setup_env(), terminfo_exists(), PipeEnd, Reader, Writer

### Community 89 - "History table rows"
Cohesion: 0.14
Nodes (33): GraphRow, author_cell(), branch_chip(), BranchChip, clear_selected_commit(), click_commit(), ColumnLayout, content() (+25 more)

### Community 90 - "Vendored terminal: grid dimensions"
Cohesion: 0.13
Nodes (5): BidirectionalIterator, Dimensions, GridIterator<'a, T>, GridIterator<'_, T>, (usize, usize)

### Community 91 - "Vendored terminal: vi motion kinds"
Cohesion: 0.09
Nodes (22): ViMotion, Bracket, Down, First, FirstOccupied, High, Last, Left (+14 more)

### Community 92 - "Rust skill: API guidelines"
Cohesion: 0.13
Nodes (3): Accessors (foo, foo_mut, take_foo, set_foo, with_foo), Rust API Guidelines (digest), Naming conventions (getters, conversion prefixes, no weasel suffixes)

### Community 93 - "README, packages and security policy"
Cohesion: 0.13
Nodes (20): CTHULHU_GIT override, Application icon (assets/icon.svg), embed-resource, Linux hicolor PNG icons (16 to 512 px), assets/icon-macos.svg to AppIcon.icns, resvg, Packaging limits (unsigned Windows and Mac downloads, Linux x86-64 glibc 2.39, no Flatpak), Windows paths over 260 characters refused (+12 more)

### Community 95 - "Avatar URLs"
Cohesion: 0.11
Nodes (23): Avatar requests (avatars.githubusercontent.com, github.com, gravatar.com), Launch arguments starting with '-' (Finder's -psn_…) ignored, Network and keychain built in main.rs (AvatarService, GitHubAuth), used only when the settings say so, api_avatars_get_the_size_parameter(), AVATAR_PX, cursor_agent_is_a_known_account(), direct_avatar_url(), github_user_avatar() (+15 more)

### Community 96 - "Screen actions"
Cohesion: 0.13
Nodes (16): home_action(), Action, Browse, Checkout, CloseSettings, Commit, Fetch, ForgetRecent (+8 more)

### Community 97 - "Shared read cache"
Cohesion: 0.28
Nodes (7): a_failed_read_is_asked_again_after_a_good_sync_or_a_while(), a_refresh_asks_again_and_shows_the_old_answer_meanwhile(), Cached, Failed, Ready, Reads<K, V, W, LIMIT>, the_cache_forgets_the_read_asked_for_longest_ago()

### Community 98 - "Avatar disk cache"
Cohesion: 0.24
Nodes (12): a_miss_counts_for_the_token_it_was_read_under(), avatar_cache_does_not_follow_temp_symlink(), Cached, Image, Miss, Unknown, DiskCache, fresh() (+4 more)

### Community 100 - "Icon buttons"
Cohesion: 0.30
Nodes (10): icon_button(), icon_button_blocked(), icon_button_min_size(), icon_button_width(), icon(), icon_text_button(), icon_text_button_width(), icon_text_min_size() (+2 more)

### Community 101 - "Vendored terminal: grid and scrolling"
Cohesion: 0.05
Nodes (10): Grid<G>, Grid<T>, Scroll, Bottom, Delta, PageDown, PageUp, Top (+2 more)

### Community 102 - "CI workflow"
Cohesion: 0.05
Nodes (44): check-other-targets skill, aws-lc-sys C compiler per target (MinGW-w64, osxcross), Cross-target clippy and check (x86_64-pc-windows-gnu, x86_64-apple-darwin), uses, name, runs-on, steps, timeout-minutes (+36 more)

### Community 103 - "Rust skills: review and Bevy"
Cohesion: 0.17
Nodes (5): Bevy (digest), Bevy lint allowances (needless_pass_by_value, type_complexity, too_many_arguments), BeautifulRust (lints/lints.toml and lints/clippy.toml), rust-review skill, Severity tiers (Must fix, Should fix, Consider)

### Community 104 - "Syntax license notices and themes"
Cohesion: 0.14
Nodes (16): Licenses of the bundled syntax definitions, 1337-Scheme theme, bat project, Bundled themes, Catppuccin theme, Coldark theme, Dracula theme, gruvbox theme (+8 more)

### Community 105 - "Rust porting skill"
Cohesion: 0.15
Nodes (4): rust-port skill, Language mappings (C, C++, Python, Go, JavaScript, TypeScript to Rust), Observable behavior list (inputs, outputs, failures, quiet edge cases), Porting notes (PORTING.md)

### Community 106 - "Git child tests"
Cohesion: 0.19
Nodes (9): assert_child_ok(), a_git_child_keeps_what_the_user_set_and_fills_in_the_rest(), a_git_that_cannot_start_is_not_blamed_on_the_folder(), a_hung_git_is_killed_with_its_children_after_the_timeout(), a_job_git_leaves_in_the_background_is_not_stopped(), child_records_the_git_environment(), fake_git(), missing_workdir_is_not_a_spawn_error() (+1 more)

### Community 107 - "Terminal font notices"
Cohesion: 0.25
Nodes (9): Apache License 2.0, assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice), assets/fonts/meslo-lgs-nf/NOTICE.txt (font licence notice), André Berg (copyright holder, 2009, 2010, 2013), Meslo LGS NF (default terminal face, prompt icons), Settings window: terminal font family from installed fonts with a preview, Settings as a list of pages: Terminal, History, GitHub Auth, About; font browser as a modal, Meslo LGS NF (default terminal font) (+1 more)

### Community 108 - "Sync commands"
Cohesion: 0.13
Nodes (13): SyncCommand, Checkout, Commit, Fetch, Pull, Reload, SyncJob, SyncKind (+5 more)

### Community 109 - "Terminal PTY bridge"
Cohesion: 0.12
Nodes (13): Bridge, Closer, Notice, Color, Exited, Size, Write, session_to_sweep() (+5 more)

### Community 110 - "Vendored terminal: line damage tracking"
Cohesion: 0.18
Nodes (4): LineDamageBounds, TermDamageIterator, TermDamageIterator<'a>, TermDamageState

### Community 111 - "Syntax definitions: Apache 2.0"
Cohesion: 0.19
Nodes (14): Apache License 2.0, Caddy syntax, Crystal syntax, Idris2 syntax, Jsonnet syntax, lean4-unicode-input, lean4-unicode-input-component, Lean syntax (+6 more)

### Community 112 - "Fake git launcher"
Cohesion: 0.33
Nodes (4): answer_version(), main(), read_sidecar(), sidecar()

### Community 113 - "Home screenshot"
Cohesion: 0.16
Nodes (14): Card Close Button, Cthulhu App Icon, Current Branch Label, Dark Theme with Teal Accent, Detached HEAD State, Home Screen Screenshot, Last Commit Summary (subject and date), No Commits Yet State (+6 more)

### Community 114 - "Fake git fixtures"
Cohesion: 0.46
Nodes (6): compiled_launcher(), install_launcher(), plant_script(), plant_version(), sidecar(), windows_sh()

### Community 115 - "Co-author parsing"
Cohesion: 0.21
Nodes (10): bare_cr_coauthor_samples(), fold_as_recorded(), fold_co_authors_email_case_name_alias_and_empty_name(), parse_co_authors_splits_on_bare_cr_like_the_vscode_regex(), author_and_co_authors(), email_key(), fold_with_recorded(), folding_a_million_author_aliases_keeps_every_email() (+2 more)

### Community 116 - "Terminal size and pointer cells"
Cohesion: 0.11
Nodes (19): cell_rect(), clamp_cell_px(), Clipboard, Copy, Paste, hit_at(), Metrics, px() (+11 more)

### Community 117 - "Vendored terminal: changelog"
Cohesion: 0.17
Nodes (14): alacritty_terminal changelog, alacritty_terminal 0.26.0 (version vendored here), Options::hold replaced with Options::drain_on_exit (0.25.0), escape_args field on tty::Options (Windows argument escaping), ChildEvent::Exited and Event::ChildExit contain ExitStatus (breaking), CSI Ps I moves the cursor forward tabs (0.24.2), tty::unix::from_fd() creates a TTY from pre-opened PTY descriptors (0.24.0), -q passed to login on macOS when ~/.hushlogin is present (+6 more)

### Community 118 - "Application icon"
Cohesion: 0.19
Nodes (13): Cthulhu Git app icon (512x512 SVG): the face of Cthulhu under water, with a beard of tentacles that branch and merge like a git graph, in a rounded-square frame, Tentacle beard: outer and inner tentacles on each side, each with its branch, and the central main and feature tentacles that branch and merge, Commit dots: 23 orange (#f05032) circles with a light highlight, placed along the tentacles, at their forks and joins, and at their tips, Cthulhu Git mark: green Cthulhu face with thick dark outlines (head, tentacle beard, glowing eyes, brows and commit dots) over a drop shadow, Eyes: slanted glowing eyes, orange (#f05032 glow) to pale yellow at the core, under heavy frowning brows, Foreground water: translucent haze, bubbles and a faint wave line drawn over the monster, Git branches and merges as a beard: the commit graph the tentacles draw, with main, feature and a second merge from the left, Head: domed green skull with symmetric dark wrinkles, light highlights, spots on both sides and dark eye sockets (+5 more)

### Community 119 - "Advisories workflow"
Cohesion: 0.08
Nodes (24): serde_json 1.0.157 closes RUSTSEC-2026-0649, -0650 and -0659, name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group (+16 more)

### Community 120 - "Avatar test network"
Cohesion: 0.18
Nodes (8): Net, Reply, LimitEnded, NoAccount, Picture, Status, TimedOut, Shared

### Community 121 - "Docs: finding git"
Cohesion: 0.18
Nodes (10): Git 2.15 declared minimum (init + symbolic-ref, checkout), Finding Git (discover.rs), Known install locations per platform (Xcode stub skipped), PATH search (absolute entries only), Finding git suite (tests/discover.rs, src/git/discover.rs), Cthulhu Git, Git 2.15 or newer on the machine (never bundled), GPL-3.0-or-later license (MIT up to release 0.0.10) (+2 more)

### Community 123 - "Avatar lookup outcomes"
Cohesion: 0.20
Nodes (10): End, Missing, Picture, RetryLater, RetryNow, Undecided, Lookup, LOOKUPS (+2 more)

### Community 124 - "Repository view screenshot"
Cohesion: 0.31
Nodes (10): Repository view screenshot (cthulhu-demo), Author initials avatars with stacked co-authors, Bottom toolbar (Home, open folder, settings, branch switch, Fetch, Pull, terminal), Branches sidebar (visibility checkboxes, commit count, upstream status), Branch tags at branch tips, Co-authored-by trailers, Latest commit detail panel, Commit graph lanes colored per branch (+2 more)

### Community 125 - "Avatar load results"
Cohesion: 0.33
Nodes (6): Done, Loaded, Image, Missing, RetryAt, Undecided

### Community 126 - "Avatar lookup steps"
Cohesion: 0.20
Nodes (10): Step, Ask, AskAsAuthor, AskElsewhere, Expire, Release, RemoveToken, SetToken (+2 more)

### Community 128 - "Icon painting"
Cohesion: 0.24
Nodes (3): app_logo(), logo_texture(), paint_icon()

### Community 129 - "Release workflow"
Cohesion: 0.22
Nodes (8): concurrency, group, env, CARGO_TERM_COLOR, name, on, push, tags

### Community 130 - "Release workflow: publish job"
Cohesion: 0.25
Nodes (8): permissions, publish, permissions, contents, name, needs, permissions, runs-on

### Community 131 - "Vendored terminal: Alacritty README"
Cohesion: 0.38
Nodes (6): Alacritty README (shipped with the vendored alacritty_terminal crate), Alacritty (OpenGL terminal emulator), Alacritty released under the Apache License 2.0, alacritty.toml configuration locations, Requirements (OpenGL ES 2.0, ConPTY on Windows 10 1809), vtebench (terminal throughput benchmark)

### Community 133 - "Git discovery inputs"
Cohesion: 0.22
Nodes (6): DiscoverInputs, from_env_skips_usr_bin_git_only_on_macos(), Git, path_skips_from_env(), supported(), inputs()

### Community 136 - "Syntax definitions: BSD 2-Clause"
Cohesion: 0.40
Nodes (5): Apache syntax, BSD 2-Clause License, COBOL syntax, Org mode syntax, zenburn theme

### Community 137 - "Build workflow input fields"
Cohesion: 0.40
Nodes (5): retention-days, default, description, required, type

### Community 138 - "Release workflow steps"
Cohesion: 0.39
Nodes (8): steps, steps, name, run, shell, uses, working-directory, steps

### Community 139 - "Avatar test hosts"
Cohesion: 0.25
Nodes (7): Host, host(), Api, ApiWithToken, Avatar, Gravatar, png()

### Community 140 - "Terminal test cell marks"
Cohesion: 0.40
Nodes (5): Mark, Beam, Fill, Through, Under

### Community 141 - "Docs: diff viewer"
Cohesion: 0.43
Nodes (7): Excerpt with three lines of context for a file past the limits, Reading one file's change (diff.rs): two whole texts from one patch, Diff caps (50,000 lines, 8 MiB of patch, 16 KiB a line, half a second of coloring), Diff viewer tests (src/ui/diff_view.rs), Diff colors (diff_added and diff_removed roles, rustext-syntax code scheme), Diff viewer shared by View changes and the commit window (diff_view.rs), rustext-egui (DiffEditor)

### Community 142 - "Settings pages"
Cohesion: 0.29
Nodes (7): Page, About, Appearance, GitHubAuth, History, Terminal, PAGES

### Community 144 - "Release workflow: verify job"
Cohesion: 0.33
Nodes (6): Semantic Versioning tags (annotated vMAJOR.MINOR.PATCH matching Cargo.toml), TAG, verify, env, name, runs-on

### Community 145 - "zizmor configuration"
Cohesion: 0.50
Nodes (3): rules, self-repository, disable

### Community 154 - "Release workflow variables"
Cohesion: 0.40
Nodes (5): ACTIONLINT_VERSION, GPG_PASSPHRASE, GPG_PRIVATE_KEY, PACKAGES_PUSH_TOKEN, env

### Community 155 - "Avatar cache entries"
Cohesion: 0.40
Nodes (4): Entry, Missing, Pending, Undecided

## Knowledge Gaps
- **280 isolated node(s):** `Full`, `Bottom`, `Delta`, `PageDown`, `PageUp` (+275 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 996 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **18 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Keep off the runner's machine (settings, network, keychain, gh, shell)` connect `HTTP transport and limits` to `Whole window tests`, `GitHub sign-in (UI)`, `Docs: interface, limits and tests`, `Terminal interaction tests`, `Terminal widget`, `Rust skill: Microsoft guidelines`?**
  _High betweenness centrality (0.054) - this node is a cross-community bridge._
- **Are the 50 inferred relationships involving `Line` (e.g. with `screen_text()` and `select_hello()`) actually correct?**
  _`Line` has 50 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Full`, `Bottom`, `Delta` to the rest of the system?**
  _280 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Vendored terminal: Term handler` be split into smaller, more focused modules?**
  _Cohesion score 0.04317233154442457 - nodes in this community are weakly interconnected._
- **Why does `M-MOCKABLE-SYSCALLS (file, network, clock and entropy I/O is mockable)` connect `Rust skill: Microsoft guidelines` to `HTTP transport and limits`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Are the 91 inferred relationships involving `Column` (e.g. with `.grow_columns()` and `.shrink_columns()`) actually correct?**
  _`Column` has 91 INFERRED edges - model-reasoned connections that need verification._
- **Should `History table tests` be split into smaller, more focused modules?**
  _Cohesion score 0.06453900709219858 - nodes in this community are weakly interconnected._