# Graph Report - Cthulhu-Git  (2026-12-28)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 6122 nodes · 17169 edges · 204 communities (181 shown, 23 thin omitted)
- Extraction: 89% EXTRACTED · 11% INFERRED · 0% AMBIGUOUS · INFERRED: 1816 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `10e02e38`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Vendored terminal: Term handler
- History table tests
- Window tests: workers and slow opens
- Vendored terminal: search tests
- Repository view tests
- Keychain store and errors
- Settings pages and palette use
- Git core: errors, repository and staging
- Settings file I/O
- Icons and icon buttons
- Git security tests
- Home screen
- Network tests: avatars and image decoding
- Unusual repository states
- Graph building and principal branch
- GitHub sign-in (UI)
- Git child processes and output
- Generated commits for author tests
- Docs: history and git layer
- Vendored terminal: modes, colors and rows
- Repository read integration tests
- App state and repository opening
- HTTP transport and limits
- Release notes 0.0.1-0.0.8
- Diff viewer: setup and keys
- Terminal prompt and colors
- Window state tests
- Vendored terminal: Unix PTY
- Avatar images and initials
- Vendored terminal: regex search
- Vendored terminal: row storage
- Syntax definitions: MIT
- Repository view
- Terminal interaction tests
- History table: rows, columns and labels
- Commit hover card
- Shared egui widgets
- Vendored terminal: Windows blocking I/O
- Vendored terminal: vi motions
- Vendored terminal: cells
- Commit window: work tree and jobs
- Git fixtures and commit tests
- Vendored syntect: highlighter
- Diff parsing
- Vendored terminal: ConPTY
- Git discovery
- GitHub API client and errors
- Release notes 0.0.9
- Vendored terminal: Windows child exit
- Settings file tests
- Vendored syntect: syntax set
- Vendored terminal: Windows PTY
- Avatar lookup tests
- Changes window
- Vendored terminal: event loop messages
- GitHub remotes and commit accounts
- Reaping hung processes
- Commit window: modal and tests
- Avatar resolution tests
- Window commands and repository reads
- Security invariants and running git
- Interface fonts
- User shell selection
- Git discovery tests
- Terminal shell process tests
- Font licenses: SIL Open Font License
- Themes and palette
- Branches and upstreams
- Whole window tests
- Repository view fixtures
- Docs: limits and staging
- Release workflow: steps
- Commit detail and log parsing
- Release workflow: jobs
- Vendored syntect: parse state and regexes
- Vendored syntect: YAML syntax loading
- build.rs script
- Fetch, pull and switch
- Build workflow package jobs
- Rust skill: style and panics
- Release process and notes 0.0.10
- Graph lane painting
- Git watch and proptest strategies
- Vendored terminal: PTY event loop
- AGENTS.md rules
- Rust skill: design patterns
- Terminal widget
- Terminal keyboard input
- Vendored syntect: scopes
- History table: painting rows and header
- Vendored syntect: parser tests
- Vendored terminal: vi motion kinds
- Rust skill: API guidelines
- README, packages and security policy
- Rust skill: Microsoft guidelines
- Avatar URLs
- Vendored syntect: font style flags
- Shared read cache
- Avatar disk cache
- Rust skill: Effective Rust
- Vendored syntect: theme set and errors
- Vendored terminal: grid
- CI workflow
- Rust skills: review and Bevy
- Syntax license notices and themes
- Rust porting skill
- Git child tests
- Startup animation: figure in color
- Vendored syntect: HTML output
- Startup animation: traced lines
- Vendored terminal: line damage tracking
- Syntax definitions: Apache 2.0
- Git discovery inputs and fake launcher
- Home screenshot
- Fake git fixtures
- Diff viewer: texts and worker
- Terminal painting and shell session
- Vendored terminal: changelog
- Application icon
- Advisories workflow
- Avatar test network
- Dependabot configuration
- Vendored syntect: syntax metadata
- Avatar lookup outcomes
- Repository view screenshot
- Avatar load results
- Avatar lookup steps
- Window tests: commit and watch
- Shared test fixtures
- Vendored terminal: grid indexes
- Vendored syntect: binary dumps
- Vendored terminal: Alacritty README
- Authors and co-authors
- Kept git executable
- Vendored terminal: usize cell flags
- Syntax definitions: BSD 2-Clause
- Terminal shell session
- Vendored syntect: changelog
- Avatar test hosts
- Settings page tests
- Docs: diff viewer
- Settings pages
- Vendored terminal: events
- zizmor configuration
- Vendored terminal: mutable row iterator
- Vendored terminal: row iterator
- Syntax definitions: BSD 3-Clause
- Crontab syntax
- Cargo packages
- Vendored terminal: indexed cells
- Window actions
- Background tasks
- Terminal pointer and mouse reports
- Docs: settings and start-up
- Vendored syntect: theme settings parsing
- Git watch: window side
- Git watch tests
- main.rs: launch and arguments
- Release notes: 0.0.3 to 0.0.8 settings and Git safety
- Diff viewer: coloring
- Vendored syntect: README
- Terminal cell marks
- Vendored terminal: grid rows
- Docs: network, token and keychain
- Diff viewer: view and coloring
- Docs: terminal fonts
- Docs: bundled fonts and licenses
- Vendored syntect: scoped metadata
- Docs: interface, limits and locked upgrades
- Startup animation: timeline and painting
- Settings font tests
- Avatar service entries
- Vendored syntect: changelog 3.0.0
- Docs: finding Git and requirements
- Release notes 0.0.11
- File change kinds and stage states
- Release notes: 0.0.4 to 0.0.7 cards and Settings pages
- Vendored terminal: PTY polling
- Vendored syntect: changelog 4.0.0
- Vendored syntect: changelog 5.3.0
- Vendored syntect: changelog 5.1.0
- Vendored syntect: changelog 2.0.0
- Vendored syntect: changelog 5.2.0
- Vendored syntect: changelog, docs and other
- Vendored syntect: highlighting README
- Vendored syntect: Cargo.toml
- Sync kinds and folder button
- Vendored terminal: fair mutex
- Release workflow: trigger and settings
- Graph and chip colors
- Startup animation: when each part appears
- Vendored terminal: grid resize
- Interface icon licenses
- Build workflow: retention input
- Relative time and its tests
- Font licenses: Departure Mono
- Nerd Fonts icon licenses
- Release notes: 0.0.12
- Font licenses: Noto Color Emoji
- Startup animation: exits
- Setsid sleeper test helper

## God Nodes (most connected - your core abstractions)
1. `Line` - 168 edges
2. `GitError` - 124 edges
3. `Term<T>` - 103 edges
4. `Column` - 98 edges
5. `CthulhuApp` - 97 edges
6. `Palette` - 91 edges
7. `Git` - 84 edges
8. `Column` - 72 edges
9. `Point` - 71 edges
10. `Bundled syntaxes` - 66 edges

## Surprising Connections (you probably didn't know these)
- `GitHubAuth` --implements--> `GitHub Auth (optional read-only token)`  [INFERRED]
  src/ui/github_auth.rs → docs/NETWORK.md
- `FakeTransport` --implements--> `Transport (main.rs hands the window the real one and the system keychain; tests pass fakes)`  [INFERRED]
  src/github/http.rs → docs/NETWORK.md
- `RateLimit` --implements--> `GitHub API rate limits (60 an hour, 5,000 with a token) and pauses`  [INFERRED]
  src/github/client.rs → docs/NETWORK.md
- `UreqTransport` --implements--> `Transport (main.rs hands the window the real one and the system keychain; tests pass fakes)`  [INFERRED]
  src/github/http.rs → docs/NETWORK.md
- `Keychain` --implements--> `System keychain (Keychain, Credential Manager, Secret Service)`  [INFERRED]
  src/github/token.rs → docs/NETWORK.md

## Import Cycles
- 1-file cycle: `vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/term/mod.rs`
- 1-file cycle: `vendor/syntect/src/highlighting/theme_set.rs -> vendor/syntect/src/highlighting/theme_set.rs`
- 1-file cycle: `vendor/syntect/src/parsing/regex.rs -> vendor/syntect/src/parsing/regex.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/grid/storage.rs -> vendor/alacritty_terminal/src/grid/storage.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/term/cell.rs -> vendor/alacritty_terminal/src/term/cell.rs`
- 1-file cycle: `src/ui/home.rs -> src/ui/home.rs`
- 1-file cycle: `src/ui/commit.rs -> src/ui/commit.rs`
- 1-file cycle: `src/ui/settings.rs -> src/ui/settings.rs`
- 1-file cycle: `src/ui/widgets.rs -> src/ui/widgets.rs`
- 1-file cycle: `vendor/syntect/src/highlighting/theme_load.rs -> vendor/syntect/src/highlighting/theme_load.rs`
- 1-file cycle: `src/github/http.rs -> src/github/http.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/tty/windows/mod.rs -> vendor/alacritty_terminal/src/tty/windows/mod.rs`
- 1-file cycle: `src/git/reap.rs -> src/git/reap.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/vi_mode.rs -> vendor/alacritty_terminal/src/term/mod.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/selection.rs -> vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/selection.rs`
- 2-file cycle: `vendor/syntect/src/highlighting/mod.rs -> vendor/syntect/src/highlighting/selector.rs -> vendor/syntect/src/highlighting/mod.rs`
- 2-file cycle: `vendor/syntect/src/highlighting/highlighter.rs -> vendor/syntect/src/highlighting/mod.rs -> vendor/syntect/src/highlighting/highlighter.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/tty/windows/conpty.rs -> vendor/alacritty_terminal/src/tty/windows/mod.rs -> vendor/alacritty_terminal/src/tty/windows/conpty.rs`
- 2-file cycle: `vendor/syntect/src/parsing/metadata.rs -> vendor/syntect/src/parsing/syntax_set.rs -> vendor/syntect/src/parsing/metadata.rs`
- 2-file cycle: `vendor/syntect/src/parsing/metadata.rs -> vendor/syntect/src/parsing/mod.rs -> vendor/syntect/src/parsing/metadata.rs`

## Hyperedges (group relationships)
- **Layered underwater scene: water behind, the monster, water in front** — assets_icon_underwater_background, assets_icon_cthulhu_git_mark, assets_icon_foreground_water [EXTRACTED 1.00]
- **BSD packages under Colin T.A. Gray's copyright** — assets_syntaxes_syntax_licenses_apache_syntax, assets_syntaxes_syntax_licenses_cobol_syntax, assets_syntaxes_syntax_licenses_zenburn_theme [EXTRACTED 1.00]
- **Repository Card Status at a Glance** — docs_images_home_repository_card, docs_images_home_current_branch_label, docs_images_home_upstream_sync_status, docs_images_home_last_commit_summary [EXTRACTED 1.00]
- **Repository screen three-pane layout** — docs_images_repository_branch_sidebar, docs_images_repository_commit_history_table, docs_images_repository_commit_detail_panel, docs_images_repository_bottom_toolbar [EXTRACTED 1.00]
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

## Communities (204 total, 23 thin omitted)

### Community 0 - "Vendored terminal: Term handler"
Cohesion: 0.05
Nodes (24): block_selection_works(), clear_saved_lines(), clearing_scrollback_resets_display_offset(), clearing_scrollback_sets_vi_cursor_into_viewport(), clearing_viewport_keeps_history_position(), clearing_viewport_with_vi_mode_keeps_history_position(), Config, damage_cursor_movements() (+16 more)

### Community 1 - "History table tests"
Cohesion: 0.06
Nodes (128): a_co_author_is_not_given_the_authors_picture(), a_commit_links_to_the_github_repository_it_was_pushed_to(), a_lit_lane_asks_for_frames_only_while_it_is_visible_and_focused(), a_reload_keeps_the_chosen_commit_and_its_changes_only_while_it_can_still_come_back(), a_tag_name_that_fits_is_painted_whole(), a_thousand_commits(), a_thousand_commits_show_the_cap_and_only_the_rows_in_view(), ada_notes() (+120 more)

### Community 2 - "Window tests: workers and slow opens"
Cohesion: 0.10
Nodes (55): a_broken_git_is_named_once_on_home_and_in_about(), a_failed_history_keeps_the_repository_open(), a_loading_history_shows_opening_history_then_the_rows(), a_second_open_never_shows_the_first_repositorys_history(), assert_child_ok(), assert_exact_label(), assert_history_contains(), assert_last_repository() (+47 more)

### Community 3 - "Vendored terminal: search tests"
Cohesion: 0.09
Nodes (61): Column, .ALL, Author, Branch, Graph, Hash, Message, a_cell_keeps_the_marks_of_its_character_up_to_a_limit() (+53 more)

### Community 4 - "Repository view tests"
Cohesion: 0.11
Nodes (52): opened(), a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name(), a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window(), another_commit_starts_at_the_top_of_the_sidebar(), assert_current_row_only_closes(), assert_in_window(), assert_marked_current(), assert_no_checkout() (+44 more)

### Community 5 - "Keychain store and errors"
Cohesion: 0.06
Nodes (48): GitHub token in the system keychain (keyring crate, one worker thread), a_grandchild_holding_stdout_does_not_pin_the_wait(), a_hung_child_is_killed_after_the_timeout(), a_keychain_failure_keeps_its_reason_in_the_right_sentence(), a_keychain_whose_store_panicked_says_its_worker_stopped(), a_late_save_does_not_overwrite_a_newer_delete(), a_save_does_not_write_when_the_stored_value_cannot_be_read(), a_saved_token_loads_until_it_is_deleted() (+40 more)

### Community 6 - "Settings pages and palette use"
Cohesion: 0.06
Nodes (69): ApiStatus, is_builtin_terminal(), token_field_id(), about_label(), about_logo(), ABOUT_LOGO, about_page(), about_row() (+61 more)

### Community 7 - "Git core: errors, repository and staging"
Cohesion: 0.05
Nodes (83): Clear errors for an unreadable .git folder and for opening a .git folder itself, Repository suites (tests/repo.rs, tests/repo_states.rs), count_commits(), counts_are_unsigned_integers(), parse_count(), capture(), capture_in(), classify_spawn_error() (+75 more)

### Community 8 - "Settings file I/O"
Cohesion: 0.10
Nodes (31): ui_font and terminal_font ids, Recent and last repositories (at most 10, roots only), a_bad_column_keeps_only_its_own_default(), bad_font_field_keeps_the_theme(), FILE_NAME, forgetting_the_last_repository_or_a_recent(), has_interior_newline(), history_columns_round_trip_and_stay_independent() (+23 more)

### Community 9 - "Icons and icon buttons"
Cohesion: 0.06
Nodes (48): arrow-down-to-line icon (Lucide v1.49.0, ISC): downward arrow onto a baseline, arrow-left icon (Lucide v1.49.0, ISC): left-pointing back arrow, cloud-download icon (Lucide v1.49.0, ISC): cloud with a downward arrow, folder icon (Lucide v1.49.0, ISC): closed file folder, github icon (Lucide v1.0.0, ISC, older than the other icons' v1.49.0): Octocat head-and-tail outline, house icon (Lucide v1.49.0, ISC): house with a door (Home), panel-left icon (Lucide v1.49.0, ISC): rounded window with a left sidebar divider, panel-right icon (Lucide v1.49.0, ISC): rounded window with a right sidebar divider (+40 more)

### Community 10 - "Git security tests"
Cohesion: 0.08
Nodes (67): a_filter_that_cannot_be_turned_off_is_refused(), a_finished_git_returns_while_a_grandchild_holds_stdout(), a_huge_rev_parse_output_is_refused_not_used_as_a_root(), a_repository_planted_in_a_clone_refuses_every_write(), assert_child_opens(), assert_did_not_run(), assert_dubious_path_is_quoted(), assert_filter_appended() (+59 more)

### Community 11 - "Home screen"
Cohesion: 0.08
Nodes (52): a_card_name_stops_before_its_remove_button(), a_card_shows_the_branch_the_commit_and_the_upstream(), a_short_window_scrolls_the_brand_to_its_last_banner(), BRANCH_ICON, branch_line(), brand_block(), BRAND_PANEL, card_body() (+44 more)

### Community 12 - "Network tests: avatars and image decoding"
Cohesion: 0.07
Nodes (31): decode(), about_shows_the_commit_and_a_repository_url_without_a_token(), arb_issue_text(), assert_issue_segments(), assert_middle_band(), assert_no_token_material(), assert_square(), AVATAR_CHECKBOX (+23 more)

### Community 13 - "Unusual repository states"
Cohesion: 0.09
Nodes (41): switch_branch(), a_bare_repository_opens_at_its_git_dir(), a_commit_with_an_unusable_date_still_opens(), a_corrupt_head_does_not_open(), a_detached_head_opens_whatever_git_warns(), a_detached_head_opens_when_its_history_is_broken(), a_folder_name_ending_in_cr_or_lf_keeps_its_root(), a_folder_that_may_not_be_entered_is_not_blamed_on_git() (+33 more)

### Community 14 - "Graph building and principal branch"
Cohesion: 0.07
Nodes (67): History follows the commits of the branches on show, Commit graph: one colored lane per checked branch, joining where histories meet, Neighboring branches get distinct graph colors; checked-out branch keeps the first, a_checked_main_is_principal_ahead_of_detached_head(), a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author(), a_merge_opens_a_lane_and_shifts_the_ones_to_its_right(), a_parent_cycle_is_laid_out_once(), a_parent_outside_the_list_does_not_leave_a_dangling_lane() (+59 more)

### Community 15 - "GitHub sign-in (UI)"
Cohesion: 0.07
Nodes (38): Verify refuses a GitHub App installation token (ghs_), Import from GitHub CLI accepts ghs_ installation tokens, GitHub Auth: optional read-only token in Keychain, Credential Manager or Secret Service, GitHub CLI token import skips non-executable files and looks in ~/.local/bin, Token page reports unsaved tokens and keychain failures truthfully, GitHub token states (src/ui/github_auth.rs), a_delete_clears_the_keychain_flag_only_when_it_worked(), a_failed_check_says_why() (+30 more)

### Community 16 - "Git child processes and output"
Cohesion: 0.04
Nodes (71): On Windows a timed-out Git command ends with every program it started, a_dubious_path_outside_cwd_is_not_offered(), a_git_child_never_prompts_on_the_terminal(), a_read_error_is_not_an_empty_success(), abandoned_reader_error(), apple_suffix_is_not_read_as_a_version_component(), apply_child_path(), CappedRead (+63 more)

### Community 17 - "Generated commits for author tests"
Cohesion: 0.12
Nodes (28): arb_bytes(), arb_coauthor_line(), arb_commit(), arb_email_addr(), arb_field_name(), arb_key(), arb_oid(), arb_person() (+20 more)

### Community 18 - "Docs: history and git layer"
Cohesion: 0.11
Nodes (22): write-a-test skill, egui_kittest conventions (role and label queries, click_accesskit, step()), proptest conventions (prop_assert!, 64 cases, failures as named rows), Uncommon glyph coverage (every bundled face draws every screen), Co-authored-by trailer parsing (matched like VS Code), Reading the history (graph.rs, log.rs): one git log, 1001 commits, 300 tips, Hover detail read (git show and for-each-ref --points-at), Co-authors not looked up by commit on the GitHub API (+14 more)

### Community 19 - "Vendored terminal: modes, colors and rows"
Cohesion: 0.03
Nodes (28): SelectionType, Block, Lines, Semantic, Simple, Colors, COUNT, INITIAL_TABSTOPS (+20 more)

### Community 20 - "Repository read integration tests"
Cohesion: 0.11
Nodes (43): branch_graph(), HistoryGraph, file_diff(), latest_commit(), pull_ff_only(), a_branch_whose_name_or_hash_is_also_a_tag_head_or_file_still_opens(), a_commit_is_on_a_remote_once_one_of_its_branches_reaches_it(), a_file_patch_holds_only_that_files_lines() (+35 more)

### Community 21 - "App state and repository opening"
Cohesion: 0.09
Nodes (16): Window state machine (app_tests.rs, app_tests/commit.rs, app_tests/workers.rs), How a repository opens, Workers (a thread, a channel and a repaint per job), FontService, CthulhuApp, Stopped, load(), Screen (+8 more)

### Community 22 - "HTTP transport and limits"
Cohesion: 0.07
Nodes (41): Redirect host allowlist, GitHub transport and token tests (http.rs, token.rs), a_body_over_the_cap_is_an_error_not_a_truncation(), a_read_error_is_not_a_short_body(), a_redirect_chain_sends_the_token_only_to_the_api(), a_ureq_error_keeps_its_class_when_the_body_reader_wraps_it(), ALLOWED, allowed_host() (+33 more)

### Community 23 - "Release notes 0.0.1-0.0.8"
Cohesion: 0.10
Nodes (31): Cthulhu Git 0.0.1 release notes, Git 2.15 or newer required (never bundled), Linux packages need glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40), App icon in the Dock, Finder, Windows taskbar/Explorer and Linux menus, Release downloads: universal macOS dmg, Windows x86-64 zip, Linux AppImage, .deb, .rpm, .tar.gz with checksums.txt, Shows repository name, root folder and branch (no commits, detached HEAD), safe.directory hint: shows the git config command to trust another user's repository, Unsigned macOS app (Open Anyway, or xattr -dr com.apple.quarantine) (+23 more)

### Community 24 - "Diff viewer: setup and keys"
Cohesion: 0.07
Nodes (16): a_file_opens_with_no_word_shaded(), CHANGED_WORD_ALPHA, close_on_escape(), COLORS_STOPPED, compared_view(), editor_theme(), FIRST_PART, KEPT (+8 more)

### Community 25 - "Terminal prompt and colors"
Cohesion: 0.05
Nodes (44): alacritty_terminfo_installed(), alacritty_window_vars(), ansi_color(), BUTTONS, cell_holds_prompt(), close_all(), DETAIL_MIN_HEIGHT, dim() (+36 more)

### Community 26 - "Window state tests"
Cohesion: 0.11
Nodes (42): Window state without its screens, and what a launch asks the network and keychain for (state_tests.rs, task.rs), apply_refresh(), JobError, Git, loaded_settings(), Refreshed, selected_tips(), SyncOutcome (+34 more)

### Community 27 - "Vendored terminal: Unix PTY"
Cohesion: 0.06
Nodes (17): OnResize, EventedPty, EventedReadWrite, from_fd(), get_pw_entry(), die!, new(), Passwd (+9 more)

### Community 28 - "Avatar images and initials"
Cohesion: 0.09
Nodes (17): a_person_keeps_one_color_and_people_spread_over_the_lanes(), initials(), initials_color(), initials_use_the_first_and_last_words(), Lookup, LOOKUPS, MAX_DECODE_BYTES, MAX_SIDE (+9 more)

### Community 29 - "Vendored terminal: regex search"
Cohesion: 0.08
Nodes (14): screen_cells(), Indexed, Point, Point<L, C>, Anchor, Selection, SelectionRange, point_to_viewport() (+6 more)

### Community 30 - "Vendored terminal: row storage"
Cohesion: 0.07
Nodes (20): Row, char, filled_row(), grow_after_zero(), grow_before_zero(), indexing(), indexing_above_inner_len(), initialize() (+12 more)

### Community 31 - "Syntax definitions: MIT"
Cohesion: 0.08
Nodes (50): Ada syntax, AsciiDoc syntax, AWK syntax, Bundled syntaxes, CFML syntax, CMake syntax, cmd-help syntax, CoffeeScript syntax (+42 more)

### Community 32 - "Repository view"
Cohesion: 0.09
Nodes (47): CommitDetail, AvatarService, ListedBranch, OpenedRepo, branch_menu(), branch_metrics(), branch_row(), branch_text() (+39 more)

### Community 33 - "Terminal interaction tests"
Cohesion: 0.11
Nodes (33): a_drag_selects_from_the_side_it_starts_on(), asked(), check_sent(), click(), click_in_a_row(), clicks_in_a_row_select_a_word_or_a_line(), copied(), drag() (+25 more)

### Community 34 - "History table: rows, columns and labels"
Cohesion: 0.04
Nodes (56): a_column_dragged_to_its_minimum_stores_the_smallest_share(), a_narrow_panel_scrolls_instead_of_squeezing(), AUTHOR_MIN, AVATAR, AVATAR_STEP, BRANCH_MIN, CELL_PAD, changing_one_column_never_changes_another() (+48 more)

### Community 35 - "Commit hover card"
Cohesion: 0.07
Nodes (42): GraphBranch, a_co_authors_row_stays_inside_the_card(), a_date_git_cannot_read_is_said_to_be_unknown(), a_plain_address_opens_mail_and_any_other_stays_text(), AUTHOR_AVATAR, avatar(), branch_chips(), CachedCommit (+34 more)

### Community 36 - "Shared egui widgets"
Cohesion: 0.08
Nodes (22): FOLDER_BUSY, a_card_and_a_row_show_the_keyboard_focus(), a_centered_column_has_the_same_room_on_each_side(), ACTION_BUTTON, bar_frame(), centered_column(), clipboard_toast_id(), CLIPBOARD_TOAST_LIFT (+14 more)

### Community 37 - "Vendored terminal: Windows blocking I/O"
Cohesion: 0.07
Nodes (8): spawn_named(), Interest, Registration, ThreadWaker, UnblockedReader, UnblockedReader<R>, UnblockedWriter, UnblockedWriter<W>

### Community 38 - "Vendored terminal: vi motions"
Cohesion: 0.09
Nodes (55): EventListener, VoidListener, accurate_size_hint(), cell(), grow_reflow(), grow_reflow_disabled(), grow_reflow_multiline(), scroll_down() (+47 more)

### Community 39 - "Vendored terminal: cells"
Cohesion: 0.07
Nodes (13): Cell, CellExtra, grid::Row<Cell>, Hyperlink, HYPERLINK_ID_SUFFIX, HyperlinkInner, line_length_works(), line_length_works_with_wrapline() (+5 more)

### Community 40 - "Commit window: work tree and jobs"
Cohesion: 0.14
Nodes (9): Answer, Job, Read, Restore, Step, restore(), run_step(), WorkDiffs (+1 more)

### Community 41 - "Git fixtures and commit tests"
Cohesion: 0.08
Nodes (53): literal(), a_status_record_cut_short_is_refused(), Change, ChangeKind, Conflict, Deleted, Modified, New (+45 more)

### Community 42 - "Vendored syntect: highlighter"
Cohesion: 0.05
Nodes (51): can_find_regions(), can_find_regions_with_trailing_newline(), can_highlight_file(), can_highlight_lines(), can_start_again_from_previous_state(), HighlightFile, HighlightFile<'a>, HighlightLines (+43 more)

### Community 43 - "Diff parsing"
Cohesion: 0.09
Nodes (36): a_long_diff_line_is_cut(), a_long_diff_says_so(), a_patch_with_the_whole_file_gives_both_sides(), an_excerpt_says_where_each_stretch_is(), excerpt(), EXCLUDE, FEW_LINES, FileView (+28 more)

### Community 44 - "Vendored terminal: ConPTY"
Cohesion: 0.05
Nodes (22): info icon (Lucide v1.49.0, ISC): letter i inside a circle, WindowSize, Options, Shell, add_windows_env_key_value_to_block(), ClosePseudoConsoleFn, Conpty, ConptyApi (+14 more)

### Community 45 - "Git discovery"
Cohesion: 0.07
Nodes (41): Git discovery: CTHULHU_GIT, then PATH, then per-platform install locations, 'Git did not answer' when git --version takes too long; a Git that does not run is named with its error, inputs, a_relative_override_is_anchored_to_the_process_directory(), a_version_probe_that_times_out_is_not_a_missing_git(), anchored_override(), Candidates, duplicate_locations_are_searched_once() (+33 more)

### Community 46 - "GitHub API client and errors"
Cohesion: 0.07
Nodes (43): Commit authors from api.github.com (upstream, origin, first GitHub remote), src/github/ module map (remote, avatar_url, http, client, resolver, token), a_rate_limit_or_server_error_is_retried_and_a_404_is_not(), ApiError, Forbidden, Http, Malformed, NotFound (+35 more)

### Community 47 - "Release notes 0.0.9"
Cohesion: 0.06
Nodes (19): Co-authored-by trailers shown in the Author column (+N for more), Switch the checked-out local branch: git switch --no-guess (Git 2.23+) or verified git checkout, Cthulhu Git 0.0.9 release notes, Changes list shows each file's name first, then its folder; renames read 'new name (was old path)', A disabled button says why on hover, A folder that fails to open leaves the open repository on screen with the error, Window appears within a second, showing Home while a slow last repository opens, Fetch works with slash-named remotes; branches named like tags or HEAD open (+11 more)

### Community 48 - "Vendored terminal: Windows child exit"
Cohesion: 0.08
Nodes (6): ChildEvent, child_exit_callback(), ChildExitSender, ChildExitWatcher, event_is_emitted_when_child_exits(), Interest

### Community 49 - "Settings file tests"
Cohesion: 0.14
Nodes (19): a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is(), a_directory_at_the_settings_path_is_an_error(), a_null_recent_list_loads_empty(), a_read_only_folder_is_a_write_error(), a_save_replaces_what_it_finds_without_writing_through_it(), a_utf8_bom_before_the_json_still_loads(), assert_parse(), assert_read_or_write() (+11 more)

### Community 50 - "Vendored syntect: syntax set"
Cohesion: 0.09
Nodes (29): Context, context_iter(), ContextId, MatchIter, MatchIter<'a>, SyntaxDefinition, assert_ops_contain(), assert_prototype_only_on() (+21 more)

### Community 51 - "Vendored terminal: Windows PTY"
Cohesion: 0.17
Nodes (7): PipeEnd, Reader, Writer, Pty, ReadPipe, with_key(), WritePipe

### Community 52 - "Avatar lookup tests"
Cohesion: 0.16
Nodes (14): a_disabled_service_never_queues_work(), a_lookup_ends_with_a_picture_a_miss_or_a_retry(), a_new_token_forgets_only_what_it_may_change(), Ready, Retry, host(), lanterns(), pending() (+6 more)

### Community 53 - "Changes window"
Cohesion: 0.11
Nodes (20): git-commit-horizontal icon (Lucide v1.49.0, ISC): a commit circle on a horizontal line, Lucide interface icons (assets/icons/), Palette (named color roles), a_file_opens_at_its_first_line(), a_long_file_list_lays_out_only_the_rows_in_view(), Changes, diff_pane(), DiffCache (+12 more)

### Community 54 - "Vendored terminal: event loop messages"
Cohesion: 0.09
Nodes (14): EventLoop, EventLoopSender, EventLoopSendError, Io, Send, MAX_LOCKED_READ, Msg, Input (+6 more)

### Community 55 - "GitHub remotes and commit accounts"
Cohesion: 0.30
Nodes (13): builds_links(), github_authority(), github_remotes(), GitHubRemote, is_github_host(), lists_upstream_then_origin_then_the_other_github_remotes(), parse_github_url(), parses_the_github_url_forms() (+5 more)

### Community 56 - "Reaping hung processes"
Cohesion: 0.12
Nodes (20): descendant_pids(), group_leader(), is_descendant(), kill_descendants(), kill_group(), kill_group_of(), killing_the_group_after_the_leader_has_exited_stops_what_is_left(), MAX_PPID_STEPS (+12 more)

### Community 57 - "Commit window: modal and tests"
Cohesion: 0.10
Nodes (22): a_box_answers_before_git_does(), a_huge_change_lists_its_first_files(), box_named(), changes(), checked(), coloring_stops_when_no_change_is_left(), commit_says_what_it_waits_for(), escape_waits_for_the_commit_to_end() (+14 more)

### Community 58 - "Avatar resolution tests"
Cohesion: 0.11
Nodes (39): GitHub API rate limits (60 an hour, 5,000 with a token) and pauses, GitHubRepo, a_commit_lookup_settles_the_person_unless_it_failed_for_now(), a_listing_that_fails_for_now_is_tried_again_for_the_next_person(), a_listing_that_keeps_failing_gives_way_to_the_commit(), a_mailmapped_author_is_found_through_their_commit(), a_new_token_forgets_what_the_api_said(), a_new_token_lifts_a_rate_limit_pause() (+31 more)

### Community 59 - "Window commands and repository reads"
Cohesion: 0.08
Nodes (13): FolderPicker, EXIT_WAIT, GlanceResult, GraphLoad, HISTORY_LIMIT, Opening, OpenResult, scan_glances() (+5 more)

### Community 60 - "Security invariants and running git"
Cohesion: 0.15
Nodes (21): Work tree reads turn off every filter.* and stay out of submodules, Inherited GIT_* variables scrubbed (except SSH and askpass), Timed-out git killed with its process group, descendants or Job Object, Hardened git prefix (repository config never runs code on a read), Reads allowed no protocol (empty GIT_ALLOW_PROTOCOL, GIT_NO_LAZY_FETCH), Staging, commit, fetch, pull and switch refuse a repository without a .git, Security invariants, Settings file never corrupted, overwritten after a failed load, or written through a symlink (+13 more)

### Community 61 - "Interface fonts"
Cohesion: 0.15
Nodes (18): Font id resolution (settings id to face; unknown falls back to Ubuntu or Meslo LGS NF), BUILTIN_TERMINAL_ID, DEFAULT_TERMINAL_ID, DEFAULT_UI_ID, definitions(), every_face_pair_builds_both_chains_without_clobbering_the_other(), face_by_id(), faces_are_measured_only_once_egui_has_loaded_them() (+10 more)

### Community 62 - "User shell selection"
Cohesion: 0.11
Nodes (27): bare_shell(), chosen_unix_shell(), conpty_program(), ensure_cwd(), env_name_is_safe(), HostOs, Linux, Macos (+19 more)

### Community 63 - "Git discovery tests"
Cohesion: 0.19
Nodes (27): discover_with(), a_git_that_does_not_run_is_named(), a_git_whose_stderr_a_setsid_helper_holds_returns_its_output_if_it_succeeded(), a_relative_override_runs_the_git_in_the_start_directory(), a_silent_git_on_path_is_skipped_for_the_next_one(), a_timed_out_version_probe_stops_its_setsid_grandchild(), an_override_without_a_usable_version_is_rejected(), broken_candidate_falls_through_to_the_next() (+19 more)

### Community 64 - "Terminal shell process tests"
Cohesion: 0.14
Nodes (17): a_shell_takes_a_new_size(), child_relative_shell_does_not_execute_a_planted_binary(), close_all_stops_the_shell_before_it_returns(), closing_an_exited_shell_spares_the_process_that_took_its_pid(), dropped_shell_kills_a_job_that_left_the_session(), plain_sh_in_temp(), process_is_running(), screen_text() (+9 more)

### Community 65 - "Font licenses: SIL Open Font License"
Cohesion: 0.21
Nodes (15): assets/fonts/aspekta/OFL.txt (font licence notice), Aspekta font (Reserved Font Name "Aspekta"), Ivo Dolenc (Aspekta copyright holder, 2025), assets/fonts/ibm-plex-sans/OFL.txt (font licence notice), IBM Corp. (Plex copyright holder, 2017), IBM Plex font (Reserved Font Name "Plex"), assets/fonts/inter/OFL.txt (font licence notice), Inter font (+7 more)

### Community 66 - "Themes and palette"
Cohesion: 0.15
Nodes (19): One theme, no theme picker, One swappable dark theme for all screens, THEMES.md (theme logic map), Add a theme procedure, Add a color role procedure, Theme resolution (settings id to palette to egui Visuals), THEME, apply() (+11 more)

### Community 67 - "Branches and upstreams"
Cohesion: 0.17
Nodes (25): Branch, branches(), classify_upstream(), committer_time_is_unix_seconds_or_absent(), current_branch_is_first_and_unborn_is_inserted(), detached_head_marks_no_branch_current(), empty_output_is_no_branches(), finish() (+17 more)

### Community 68 - "Whole window tests"
Cohesion: 0.18
Nodes (34): a_folder_outside_a_repository_shows_its_error_where_it_was_picked(), a_path_that_is_no_folder_on_the_command_line_opens_home_with_the_error(), a_repository_that_lost_its_git_folder_does_not_turn_into_the_one_around_it(), a_running_job_holds_every_screen(), a_save_that_fails_shows_in_settings(), a_switch_shows_where_head_landed_and_what_git_said(), AppSettings, assert_home() (+26 more)

### Community 69 - "Repository view fixtures"
Cohesion: 0.08
Nodes (26): the_settings_folder_button_sits_right_of_home_and_browses(), about_info(), bar_buttons(), button_covering(), commit(), describe_action(), drive_settings(), FixtureCommit (+18 more)

### Community 70 - "Docs: limits and staging"
Cohesion: 0.09
Nodes (29): Docs map (a change that makes a doc false updates it in the same commit), Commit command (commit --cleanup=whitespace --message), Git layer (src/git/), Index snapshot and restore (write-tree, then reset -q <tree> of the touched paths), Every path passed as a :(literal) pathspec, Reading the repository (repo.rs), What is not committed (stage.rs), Commit window lists the first 5,000 changed files (+21 more)

### Community 71 - "Release workflow: steps"
Cohesion: 0.09
Nodes (28): Semantic Versioning tags (annotated vMAJOR.MINOR.PATCH matching Cargo.toml), steps, ACTIONLINT_VERSION, GPG_PASSPHRASE, GPG_PRIVATE_KEY, PACKAGES_PUSH_TOKEN, TAG, verify (+20 more)

### Community 72 - "Commit detail and log parsing"
Cohesion: 0.10
Nodes (41): parse_graph_record(), a_long_message_is_cut_on_a_character(), a_unit_separator_inside_the_author_name_stays_in_the_name(), author_and_co_authors(), commit_detail_keeps_a_nul_inside_the_message(), commit_detail_lists_co_authors_without_the_author(), commit_hover(), commit_tags() (+33 more)

### Community 73 - "Release workflow: jobs"
Cohesion: 0.12
Nodes (18): needs, uses, environment, name, needs, permissions, runs-on, timeout-minutes (+10 more)

### Community 74 - "Vendored syntect: parse state and regexes"
Cohesion: 0.05
Nodes (32): Escape, ParseState, ParsingError, BadMatchIndex, MissingContext, MissingMainContext, UnresolvedContextReference, RegexMatch (+24 more)

### Community 75 - "Vendored syntect: YAML syntax loading"
Cohesion: 0.08
Nodes (34): can_get_valid_captures_from_nested_regex(), can_get_valid_captures_from_regex(), can_get_valid_captures_from_regex2(), can_parse(), can_parse_embed_as_with_prototypes(), can_parse_ugly_yaml(), can_use_fallback_name(), ConsumingCaptureIndexParser (+26 more)

### Community 76 - "build.rs script"
Cohesion: 0.09
Nodes (29): CURVE_STEPS, embed_source_revision(), embed_windows_resources(), git_executable(), git_line(), GIT_PROGRAM, ICON_SVG, ink() (+21 more)

### Community 77 - "Fetch, pull and switch"
Cohesion: 0.12
Nodes (19): Fetch the upstream and fast-forward-only Pull next to the current branch, a_unicode_space_git_accepts_is_a_legal_branch_name(), assert_switch_args(), branch_name_is_switchable(), checkout_args_end_the_options_before_the_branch(), checkout_args_reject_dotdot_newline_and_check_ref_format(), fetch_request(), fetch_request_rejects_what_cannot_be_fetched_or_would_change_the_refspec() (+11 more)

### Community 78 - "Build workflow package jobs"
Cohesion: 0.06
Nodes (42): Linux glibc 2.39 baseline (Ubuntu 24.04 runner), env, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, MACOSX_DEPLOYMENT_TARGET, RESVG_VERSION, TARGET, jobs (+34 more)

### Community 79 - "Rust skill: style and panics"
Cohesion: 0.11
Nodes (3): Google Rust Style Guide (digest), rust-best-practices skill, Documentation sections (# Examples, # Errors, # Panics, # Safety)

### Community 80 - "Release process and notes 0.0.10"
Cohesion: 0.13
Nodes (16): HOW-TO-CHANGELOG.md (release notes and publishing), Release checklist (PR, CI, merge, tag, watch), Recovering from a failed Release workflow, Keep a Changelog sections (Added, Changed, Deprecated, Removed, Fixed, Security), Release assets (dmg, setup.exe, zip, AppImage, deb, rpm, tar.gz, checksums.txt), Release notes files (docs/release-notes/<tag>.md), Signed APT and RPM indexes and Homebrew Cask updated by the same tag, Release notes template (+8 more)

### Community 81 - "Graph lane painting"
Cohesion: 0.19
Nodes (17): add_crest_disc(), add_crest_segment(), add_glow_disc(), add_glow_segment(), add_rings(), crest_color(), crest_lobe(), crest_lobe_is_a_spark_that_travels_down_the_branch() (+9 more)

### Community 82 - "Git watch and proptest strategies"
Cohesion: 0.10
Nodes (9): arb_stderr(), arb_text(), arb_version_input(), proptest_config(), GitFolders, Watch, WatchError, Git (+1 more)

### Community 83 - "Vendored terminal: PTY event loop"
Cohesion: 0.16
Nodes (4): EventLoop<T, U>, PeekableReceiver<T>, State, Writing

### Community 84 - "AGENTS.md rules"
Cohesion: 0.14
Nodes (9): AGENTS.md (project instructions), BeautifulRust 1.6.0 skills (rust-best-practices, rust-review, rust-port), bin crate (src/main.rs, src/ui/), CI commands (fmt, clippy, test, deny, shear) on Linux, macOS and Windows, Repository skills (.agents/skills/: write-a-test, check-other-targets, rust-*), Test rules, CLAUDE.md (imports AGENTS.md), Avatars, links and Settings pages without network (network_tests.rs) (+1 more)

### Community 86 - "Terminal widget"
Cohesion: 0.21
Nodes (14): begin_test_shell(), clamp_fraction(), drag_split(), exited_prompt(), focus_id(), leave_direction(), metrics(), report_focus() (+6 more)

### Community 87 - "Terminal keyboard input"
Cohesion: 0.14
Nodes (22): alt_letter_key(), apply_key(), Clipboard, Copy, clipboard_key(), Paste, consumes(), control_code() (+14 more)

### Community 88 - "Vendored syntect: scopes"
Cohesion: 0.04
Nodes (28): ScopeSelector, ScopeSelectors, selectors_work(), ThemeSettings, UnderlineOption, None, SquigglyUnderline, StippledUnderline (+20 more)

### Community 89 - "History table: painting rows and header"
Cohesion: 0.15
Nodes (30): GraphRow, author_cell(), branch_chip(), BranchChip, clear_selected_commit(), click_commit(), ColumnLayout, content() (+22 more)

### Community 90 - "Vendored syntect: parser tests"
Cohesion: 0.08
Nodes (49): can_avoid_infinite_stack_depth(), can_compare_parse_states(), can_include_backrefs(), can_include_nested_backrefs(), can_parse_backrefs(), can_parse_context_included_in_prototype_via_named_reference(), can_parse_empty_but_consuming_set_that_does_not_loop(), can_parse_includes() (+41 more)

### Community 91 - "Vendored terminal: vi motion kinds"
Cohesion: 0.09
Nodes (22): ViMotion, Bracket, Down, First, FirstOccupied, High, Last, Left (+14 more)

### Community 92 - "Rust skill: API guidelines"
Cohesion: 0.13
Nodes (3): Accessors (foo, foo_mut, take_foo, set_foo, with_foo), Rust API Guidelines (digest), Naming conventions (getters, conversion prefixes, no weasel suffixes)

### Community 93 - "README, packages and security policy"
Cohesion: 0.12
Nodes (21): CTHULHU_GIT override, Application icon (assets/icon.svg), embed-resource, Icons, Linux hicolor PNG icons (16 to 512 px), assets/icon-macos.svg to AppIcon.icns, resvg, Packaging limits (unsigned Windows and Mac downloads, Linux x86-64 glibc 2.39, no Flatpak) (+13 more)

### Community 95 - "Avatar URLs"
Cohesion: 0.20
Nodes (15): Avatar requests (avatars.githubusercontent.com, github.com, gravatar.com), api_avatars_get_the_size_parameter(), AVATAR_PX, cursor_agent_is_a_known_account(), direct_avatar_url(), github_user_avatar(), gravatar_hashes_the_normalized_address(), gravatar_url() (+7 more)

### Community 96 - "Vendored syntect: font style flags"
Cohesion: 0.05
Nodes (4): FontStyle, .BOLD, .ITALIC, .UNDERLINE

### Community 97 - "Shared read cache"
Cohesion: 0.20
Nodes (11): a_failed_read_is_asked_again_after_a_good_sync_or_a_while(), a_refresh_asks_again_and_shows_the_old_answer_meanwhile(), Cached, Failed, Ready, Reads, Reads<K, V, W, LIMIT>, State (+3 more)

### Community 98 - "Avatar disk cache"
Cohesion: 0.24
Nodes (12): a_miss_counts_for_the_token_it_was_read_under(), avatar_cache_does_not_follow_temp_symlink(), Cached, Image, Miss, Unknown, DiskCache, fresh() (+4 more)

### Community 100 - "Vendored syntect: theme set and errors"
Cohesion: 0.07
Nodes (22): read_plist(), SettingsError, Plist, can_parse_common_themes(), ThemeSet, Error, Fmt, Io (+14 more)

### Community 101 - "Vendored terminal: grid"
Cohesion: 0.05
Nodes (17): BidirectionalIterator, Charsets, Cursor, Dimensions, Grid, Grid<G>, Grid<T>, GridCell (+9 more)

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
Cohesion: 0.22
Nodes (9): assert_child_ok(), a_git_child_keeps_what_the_user_set_and_fills_in_the_rest(), a_git_that_cannot_start_is_not_blamed_on_the_folder(), a_hung_git_is_killed_with_its_children_after_the_timeout(), a_job_git_leaves_in_the_background_is_not_stopped(), child_records_the_git_environment(), fake_git(), missing_workdir_is_not_a_spawn_error() (+1 more)

### Community 107 - "Startup animation: figure in color"
Cohesion: 0.09
Nodes (13): body(), Creature, Growth, Ink, INK, Fade, Flat, INK_REACH (+5 more)

### Community 108 - "Vendored syntect: HTML output"
Cohesion: 0.11
Nodes (35): Color, .BLACK, .WHITE, append_highlighted_html_for_styled_line(), ClassedHTMLGenerator, ClassedHTMLGenerator<'a>, ClassStyle, Spaced (+27 more)

### Community 109 - "Startup animation: traced lines"
Cohesion: 0.06
Nodes (19): COLOR_LAG, DRAW, EMBER, FACE, FADE, first_stretch(), FRAME_INSET, FRAME_RADIUS (+11 more)

### Community 110 - "Vendored terminal: line damage tracking"
Cohesion: 0.13
Nodes (7): LineDamageBounds, TermDamage, Full, Partial, TermDamageIterator, TermDamageIterator<'a>, TermDamageState

### Community 111 - "Syntax definitions: Apache 2.0"
Cohesion: 0.19
Nodes (14): Apache License 2.0, Caddy syntax, Crystal syntax, Idris2 syntax, Jsonnet syntax, lean4-unicode-input, lean4-unicode-input-component, Lean syntax (+6 more)

### Community 112 - "Git discovery inputs and fake launcher"
Cohesion: 0.27
Nodes (6): DiscoverInputs, inputs(), answer_version(), main(), read_sidecar(), sidecar()

### Community 113 - "Home screenshot"
Cohesion: 0.16
Nodes (14): Card Close Button, Cthulhu App Icon, Current Branch Label, Dark Theme with Teal Accent, Detached HEAD State, Home Screen Screenshot, Last Commit Summary (subject and date), No Commits Yet State (+6 more)

### Community 114 - "Fake git fixtures"
Cohesion: 0.46
Nodes (6): compiled_launcher(), install_launcher(), plant_script(), plant_version(), sidecar(), windows_sh()

### Community 115 - "Diff viewer: texts and worker"
Cohesion: 0.21
Nodes (9): a_worker_that_panics_leaves_the_text_and_says_so(), DiffView, Notice, Texts, only_the_change_on_screen_is_colored(), plain(), reader_colored_by_hand(), red() (+1 more)

### Community 116 - "Terminal painting and shell session"
Cohesion: 0.12
Nodes (20): cell_rect(), clamp_cell_px(), hit_at(), Metrics, paint(), paint_cursor(), px(), same_window_size() (+12 more)

### Community 117 - "Vendored terminal: changelog"
Cohesion: 0.18
Nodes (13): alacritty_terminal changelog, alacritty_terminal 0.26.0 (version vendored here), Options::hold replaced with Options::drain_on_exit (0.25.0), escape_args field on tty::Options (Windows argument escaping), ChildEvent::Exited and Event::ChildExit contain ExitStatus (breaking), 0.24.1: shell RCs not sourced on macOS; fixes to search, activation variables, PTY descriptors and ConPTY, CSI Ps I moves the cursor forward tabs (0.24.2), tty::unix::from_fd() creates a TTY from pre-opened PTY descriptors (0.24.0) (+5 more)

### Community 118 - "Application icon"
Cohesion: 0.19
Nodes (13): Cthulhu Git app icon (512x512 SVG): the face of Cthulhu under water, with a beard of tentacles that branch and merge like a git graph, in a rounded-square frame, Tentacle beard: outer and inner tentacles on each side, each with its branch, and the central main and feature tentacles that branch and merge, Commit dots: 23 orange (#f05032) circles with a light highlight, placed along the tentacles, at their forks and joins, and at their tips, Cthulhu Git mark: green Cthulhu face with thick dark outlines (head, tentacle beard, glowing eyes, brows and commit dots) over a drop shadow, Eyes: slanted glowing eyes, orange (#f05032 glow) to pale yellow at the core, under heavy frowning brows, Foreground water: translucent haze, bubbles and a faint wave line drawn over the monster, Git branches and merges as a beard: the commit graph the tentacles draw, with main, feature and a second merge from the left, Head: domed green skull with symmetric dark wrinkles, light highlights, spots on both sides and dark eye sockets (+5 more)

### Community 119 - "Advisories workflow"
Cohesion: 0.08
Nodes (24): serde_json 1.0.157 closes RUSTSEC-2026-0649, -0650 and -0659, name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group (+16 more)

### Community 120 - "Avatar test network"
Cohesion: 0.18
Nodes (8): Net, Reply, LimitEnded, NoAccount, Picture, Status, TimedOut, Shared

### Community 121 - "Dependabot configuration"
Cohesion: 0.11
Nodes (18): patterns, default-days, patterns, actions, diff-viewer, patches, dependency-name, update-types (+10 more)

### Community 122 - "Vendored syntect: syntax metadata"
Cohesion: 0.11
Nodes (17): append_vars(), Dict, indent_rust(), KEYS_WE_USE, load_groups(), load_raw(), load_shell_vars(), LoadMetadata (+9 more)

### Community 123 - "Avatar lookup outcomes"
Cohesion: 0.33
Nodes (6): End, Missing, Picture, RetryLater, RetryNow, Undecided

### Community 124 - "Repository view screenshot"
Cohesion: 0.31
Nodes (10): Repository view screenshot (cthulhu-demo), Author initials avatars with stacked co-authors, Bottom toolbar (Home, open folder, settings, branch switch, Fetch, Pull, terminal), Branches sidebar (visibility checkboxes, commit count, upstream status), Branch tags at branch tips, Co-authored-by trailers, Latest commit detail panel, Commit graph lanes colored per branch (+2 more)

### Community 125 - "Avatar load results"
Cohesion: 0.29
Nodes (6): Done, Loaded, Image, Missing, RetryAt, Undecided

### Community 126 - "Avatar lookup steps"
Cohesion: 0.20
Nodes (10): Step, Ask, AskAsAuthor, AskElsewhere, Expire, Release, RemoveToken, SetToken (+2 more)

### Community 127 - "Window tests: commit and watch"
Cohesion: 0.22
Nodes (27): a_commit_takes_the_checked_files_and_closes_the_modal(), a_new_commit_links_to_github_once_it_is_pushed(), a_refused_commit_stays_in_the_modal(), ask_git(), click_box(), come_back(), has_button(), index() (+19 more)

### Community 128 - "Shared test fixtures"
Cohesion: 0.13
Nodes (17): Test fixtures (hermetic repositories, git 2.15 floor, planted scripts), assert_opens(), assert_recorded_pid_is_dead(), hermetic_git(), init_main(), KEPT_GIT_VARS, process_is_alive(), run_isolated() (+9 more)

### Community 129 - "Vendored terminal: grid indexes"
Cohesion: 0.11
Nodes (15): add(), add_clamp(), add_grid_clamp(), add_none_clamp(), add_wrap(), Boundary, Cursor, Grid (+7 more)

### Community 130 - "Vendored syntect: binary dumps"
Cohesion: 0.11
Nodes (16): can_dump_and_load(), deserialize_from_reader_impl(), dump_binary(), dump_is_deterministic(), dump_to_file(), dump_to_uncompressed_file(), dump_to_writer(), from_binary() (+8 more)

### Community 131 - "Vendored terminal: Alacritty README"
Cohesion: 0.38
Nodes (6): Alacritty README (shipped with the vendored alacritty_terminal crate), Alacritty (OpenGL terminal emulator), Alacritty released under the Apache License 2.0, alacritty.toml configuration locations, Requirements (OpenGL ES 2.0, ConPTY on Windows 10 1809), vtebench (terminal throughput benchmark)

### Community 132 - "Authors and co-authors"
Cohesion: 0.36
Nodes (6): email_key(), fold_with_recorded(), folding_a_million_author_aliases_keeps_every_email(), parse_name_and_email(), Person, display_name()

### Community 133 - "Kept git executable"
Cohesion: 0.30
Nodes (6): a_git_is_searched_again_only_when_its_file_changed_or_none_was_found(), file_stamp(), FileStamp, Git, Kept, supported()

### Community 136 - "Syntax definitions: BSD 2-Clause"
Cohesion: 0.40
Nodes (5): Apache syntax, BSD 2-Clause License, COBOL syntax, Org mode syntax, zenburn theme

### Community 137 - "Terminal shell session"
Cohesion: 0.11
Nodes (19): adopt_starting(), begin_shell(), Bridge, Closer, copy_selection(), InputState, Notice, Color (+11 more)

### Community 138 - "Vendored syntect: changelog"
Cohesion: 0.07
Nodes (28): Changelog, [Version 1.3.0](https://github.com/trishume/syntect/tree/v1.3.0) (2017-04-05), [Version 1.4.0](https://github.com/trishume/syntect/compare/v1.3.0...v1.4.0) (2017-05-25), [Version 1.5.0](https://github.com/trishume/syntect/compare/v1.4.0...v1.5.0) (2017-05-31), [Version 1.6.0](https://github.com/trishume/syntect/compare/v1.5.0...v1.6.0) (2017-06-21), [Version 1.7.0](https://github.com/trishume/syntect/compare/v1.6.0...v1.7.0) (2017-06-30), [Version 1.7.2](https://github.com/trishume/syntect/compare/v1.7.0...v1.7.2) (2017-09-05), [Version 1.7.3](https://github.com/trishume/syntect/compare/v1.7.2...v1.7.3) (2017-09-15) (+20 more)

### Community 139 - "Avatar test hosts"
Cohesion: 0.40
Nodes (5): Host, Api, ApiWithToken, Avatar, Gravatar

### Community 140 - "Settings page tests"
Cohesion: 0.19
Nodes (19): a_keychain_that_fails_leaves_the_token_to_be_removed(), each_settings_page_marks_its_button_and_draws_its_text(), finish_github_task(), for_each_node(), github_buttons(), history_hover_card_names_the_author_and_coauthor(), hover_leftmost(), is_marked() (+11 more)

### Community 141 - "Docs: diff viewer"
Cohesion: 0.43
Nodes (7): Excerpt with three lines of context for a file past the limits, Reading one file's change (diff.rs): two whole texts from one patch, Diff caps (50,000 lines, 8 MiB of patch, 16 KiB a line, half a second of coloring), Diff viewer tests (src/ui/diff_view.rs), Diff colors (diff_added and diff_removed roles, rustext-syntax code scheme), Diff viewer shared by View changes and the commit window (diff_view.rs), rustext-egui (DiffEditor)

### Community 142 - "Settings pages"
Cohesion: 0.29
Nodes (7): Page, About, Appearance, GitHubAuth, History, Terminal, PAGES

### Community 144 - "Vendored terminal: events"
Cohesion: 0.10
Nodes (16): Event, Bell, ClipboardLoad, ClipboardStore, ColorRequest, CursorBlinkingChange, Exit, MouseCursorDirty (+8 more)

### Community 145 - "zizmor configuration"
Cohesion: 0.50
Nodes (3): rules, self-repository, disable

### Community 152 - "Window actions"
Cohesion: 0.11
Nodes (19): home_action(), Action, Browse, Checkout, CloseSettings, Commit, Fetch, ForgetRecent (+11 more)

### Community 154 - "Background tasks"
Cohesion: 0.17
Nodes (6): a_worker_that_panics_stops_and_wakes_the_window(), each_part_wakes_the_window_until_the_task_is_dropped(), Stopped, Task<T>, Wake, Wake<T>

### Community 155 - "Terminal pointer and mouse reports"
Cohesion: 0.15
Nodes (16): bracketed(), button_code(), CellHit, cursor_key(), handle_pointer(), motion_code(), mouse_report(), paste_bytes() (+8 more)

### Community 156 - "Docs: settings and start-up"
Cohesion: 0.12
Nodes (17): SETTINGS.md (settings logic map), Add a setting procedure, eframe app.ron (window position, zoom, layout memory), Settings fields table, Per-OS settings.json location (directories::ProjectDirs), CthulhuApp::font_preview (32-row preview shell on the Terminal page), History column widths (independent thousandths of the panel, validated per field), Startup load and startup folder choice (command line, last repository, Home) (+9 more)

### Community 157 - "Vendored syntect: theme settings parsing"
Cohesion: 0.10
Nodes (21): ParseSettings, Color, FontStyle, ParseThemeError, ColorShemeScopeIsNotObject, ColorShemeSettingsIsNotObject, DuplicateSettings, IncorrectColor (+13 more)

### Community 158 - "Git watch: window side"
Cohesion: 0.20
Nodes (8): a_burst_is_read_once_when_it_stops_or_every_second(), Burst, Due, In, Now, LONGEST, QUIET, Unread

### Community 159 - "Git watch tests"
Cohesion: 0.21
Nodes (12): Moved, Index, Refs, a_git_folder_elsewhere_is_found(), a_link_in_the_refs_is_not_followed(), a_linked_worktree_reports_its_own_index_and_the_shared_refs(), LIMIT, only_a_change_the_window_shows_is_reported() (+4 more)

### Community 160 - "main.rs: launch and arguments"
Cohesion: 0.15
Nodes (11): Avatar cache (.img kept 7 days, .miss kept 1 day), a_folder_argument_becomes_absolute_and_a_flag_opens_nothing(), ALLOCATOR, avatar_cache_dir(), main(), startup_folder(), the_version_flag_is_exact(), version_flag() (+3 more)

### Community 161 - "Release notes: 0.0.3 to 0.0.8 settings and Git safety"
Cohesion: 0.12
Nodes (5): Settings file: theme, last repository (reopened on launch) and recents, Settings saved by Windows Notepad load (UTF-8 BOM, null recents), Cthulhu Git 0.0.8 release notes, A .git gitfile pointing nowhere is reported as not a repository, also on Git 2.56, Dock launch with no locale gets UTF-8 in the terminal environment

### Community 162 - "Diff viewer: coloring"
Cohesion: 0.17
Nodes (9): a_worker_nobody_waits_for_stops(), color(), colored(), Colors, Compared, End, Done, Stopped (+1 more)

### Community 163 - "Vendored syntect: README"
Cohesion: 0.13
Nodes (14): Caching, Example Code, Examples Available, Feature Flags, Features/Goals, Getting Started, Important Links, License and Acknowledgements (+6 more)

### Community 164 - "Terminal cell marks"
Cohesion: 0.40
Nodes (5): Mark, Beam, Fill, Through, Under

### Community 166 - "Docs: network, token and keychain"
Cohesion: 0.27
Nodes (10): Whole window test (CthulhuApp::new given a disabled AvatarService and an offline GitHubAuth), GitHub Auth (optional read-only token), Network and privacy, System keychain (Keychain, Credential Manager, Secret Service), Token check (GET /user after a Save or Verify), Token import (gh auth token, GH_TOKEN, GITHUB_TOKEN), Transport (main.rs hands the window the real one and the system keychain; tests pass fakes), Network and keychain built in main.rs (AvatarService, GitHubAuth), used only when the settings say so (+2 more)

### Community 167 - "Diff viewer: view and coloring"
Cohesion: 0.17
Nodes (23): a_change_shown_again_gets_the_rest_of_its_colors(), a_change_without_lines_says_why(), a_link_in_a_file_does_not_open(), a_short_file_comes_with_its_colors(), an_excerpt_is_a_diff_with_its_notice_and_no_line_numbers(), Coloring, colors_land_on_a_text_that_is_being_read(), compared() (+15 more)

### Community 168 - "Docs: terminal fonts"
Cohesion: 0.20
Nodes (12): FONTS.md (bundled font faces map), Add a face procedure, Aspekta, Bundled font faces (assets/fonts/), Interface face catalog (UI_FACES), Meslo LGS NF (default terminal face, prompt icons), Obel Mono, Terminal face catalog (TERMINAL_FACES) (+4 more)

### Community 169 - "Docs: bundled fonts and licenses"
Cohesion: 0.21
Nodes (14): Apache License 2.0, assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice), assets/fonts/meslo-lgs-nf/NOTICE.txt (font licence notice), André Berg (copyright holder, 2009, 2010, 2013), assets/fonts/ubuntu/LICENCE.txt (font licence notice), assets/fonts/ubuntu-mono/LICENCE.txt (font licence notice), assets/fonts/ubuntu-sans/LICENCE.txt (font licence notice), Ubuntu (default interface face) (+6 more)

### Community 171 - "Docs: interface, limits and locked upgrades"
Cohesion: 0.11
Nodes (17): lib crate (src/lib.rs: git/, github/, settings.rs), safe.directory error with a trust command, Non-Unicode repository paths not remembered, Manual checks (folder dialog per OS, how the window looks), Error panel, Home screen, Interface (src/ui/), Which screen opens on launch (+9 more)

### Community 172 - "Startup animation: timeline and painting"
Cohesion: 0.35
Nodes (4): Intro, middle(), ramp(), smooth()

### Community 173 - "Settings font tests"
Cohesion: 0.27
Nodes (14): a_saved_token_cannot_be_undone_back_into_the_field(), about_puts_the_copyright_opposite_copy_version_info(), appearance_and_terminal_offer_different_bundled_faces(), assert_no_terminal_face(), click_label(), every_interface_face_draws_every_settings_page(), FontChoice, obel_on_one_surface_does_not_change_the_other() (+6 more)

### Community 174 - "Avatar service entries"
Cohesion: 0.17
Nodes (6): Entry, Missing, Pending, Undecided, Job, lock()

### Community 175 - "Vendored syntect: changelog 3.0.0"
Cohesion: 0.33
Nodes (6): Breaking changes and upgrading, Breaking rename upgrade guide, Bug Fixes, Major changes and new features, Upgraded dependencies, [Version 3.0.0](https://github.com/trishume/syntect/compare/v2.1.0...v3.0.0) (2018-10-09)

### Community 176 - "Docs: finding Git and requirements"
Cohesion: 0.17
Nodes (11): Git 2.15 declared minimum (init + symbolic-ref, checkout), Finding Git (discover.rs), Known install locations per platform (Xcode stub skipped), PATH search (absolute entries only), Branch switch (switch --no-guess, checkout before 2.23, no --force), Finding git suite (tests/discover.rs, src/git/discover.rs), Cthulhu Git, Git 2.15 or newer on the machine (never bundled) (+3 more)

### Community 177 - "Release notes 0.0.11"
Cohesion: 0.33
Nodes (5): Added, Changed, Fixed, Security, Thanks

### Community 178 - "File change kinds and stage states"
Cohesion: 0.17
Nodes (15): StageState, Conflict, Partial, Staged, Unstaged, change_pane(), file_list(), find() (+7 more)

### Community 179 - "Release notes: 0.0.4 to 0.0.7 cards and Settings pages"
Cohesion: 0.20
Nodes (10): Settings window: terminal font family from installed fonts with a preview, Commit card on hover: avatar, author, dates, co-authors, message, branches, short stat, hash, Open on GitHub, Cthulhu Git 0.0.7 release notes, Settings → About: version, build commit and date, license, found Git version, Copy version info, Commit card opens only from the Author column, Folder button on the repository and Settings bars opens the system dialog, History graph loads on a worker ('Opening history…') so bars are ready first, Settings as a list of pages: Terminal, History, GitHub Auth, About; font browser as a modal (+2 more)

### Community 181 - "Vendored syntect: changelog 4.0.0"
Cohesion: 0.50
Nodes (4): Breaking changes and upgrading, Headline feature: pure-Rust `fancy-regex` engine option, Other changes, [Version 4.0.0](https://github.com/trishume/syntect/compare/v3.3.0...v4.0.0) (2020-03-29)

### Community 182 - "Vendored syntect: changelog 5.3.0"
Cohesion: 0.50
Nodes (4): Dependencies, Fixes, Improvements, [Version 5.3.0](https://github.com/trishume/syntect/compare/v5.2.0...v5.3.0)

### Community 183 - "Vendored syntect: changelog 5.1.0"
Cohesion: 0.50
Nodes (4): Dependencies, Improvements, Other, [Version 5.1.0](https://github.com/trishume/syntect/compare/v5.0.0...v5.1.0) (2023-08-01)

### Community 184 - "Vendored syntect: changelog 2.0.0"
Cohesion: 0.67
Nodes (3): Breaking changes, Other notable changes, [Version 2.0.0](https://github.com/trishume/syntect/compare/v1.8.2...v2.0.0) (2018-01-02)

### Community 185 - "Vendored syntect: changelog 5.2.0"
Cohesion: 0.67
Nodes (3): Dependencies, Improvements, [Version 5.2.0](https://github.com/trishume/syntect/compare/v5.1.0...v5.2.0) (2024-02-07)

### Community 189 - "Sync kinds and folder button"
Cohesion: 0.20
Nodes (7): SyncKind, Checkout, Commit, Fetch, Pull, Restore, home_and_folder()

### Community 191 - "Release workflow: trigger and settings"
Cohesion: 0.22
Nodes (8): concurrency, group, env, CARGO_TERM_COLOR, name, on, push, tags

### Community 193 - "Startup animation: when each part appears"
Cohesion: 0.33
Nodes (6): Commit, grown(), length(), reached(), smooth_inverse(), traced()

### Community 195 - "Interface icon licenses"
Cohesion: 0.40
Nodes (4): Apache License 2.0, Brand marks, Licenses of the interface icons, Rune Icons

### Community 196 - "Build workflow: retention input"
Cohesion: 0.40
Nodes (5): retention-days, default, description, required, type

### Community 197 - "Relative time and its tests"
Cohesion: 0.60
Nodes (5): relative_time(), relative_times_read_naturally(), assert_monotonic_seconds(), relative_time_larger_differences_do_not_shrink(), time_rank()

### Community 198 - "Font licenses: Departure Mono"
Cohesion: 0.50
Nodes (4): assets/fonts/departure-mono/OFL.txt (font licence notice), Helena Zhang (copyright holder, 2022–2024), Departure Mono (drawn at 11 pt), DEPARTURE_SIZE

### Community 199 - "Nerd Fonts icon licenses"
Cohesion: 0.50
Nodes (3): Icon sets and their licenses, Nerd Fonts icons in OpenMono Nerd, What was changed

### Community 200 - "Release notes: 0.0.12"
Cohesion: 0.50
Nodes (3): Added, Changed, Thanks

### Community 201 - "Font licenses: Noto Color Emoji"
Cohesion: 0.67
Nodes (3): assets/fonts/noto-color-emoji/OFL.txt (font licence notice), Noto Color Emoji (emoji face), NOTO_COLOR_EMOJI

### Community 202 - "Startup animation: exits"
Cohesion: 0.67
Nodes (3): Exit, Fade, Land

## Knowledge Gaps
- **355 isolated node(s):** `Fmt`, `Io`, `LoadingError`, `ParsingError`, `ScopeError` (+350 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1335 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **23 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Interface (src/ui/)` connect `Docs: interface, limits and locked upgrades` to `Settings pages and palette use`, `Git core: errors, repository and staging`, `Settings file I/O`, `Icons and icon buttons`, `GitHub sign-in (UI)`, `Docs: history and git layer`, `App state and repository opening`, `Avatar images and initials`, `Shared egui widgets`, `GitHub API client and errors`, `Interface fonts`, `Themes and palette`, `Docs: limits and staging`, `AGENTS.md rules`, `README, packages and security policy`, `Docs: diff viewer`, `Docs: settings and start-up`, `Docs: network, token and keychain`, `Docs: terminal fonts`?**
  _High betweenness centrality (0.042) - this node is a cross-community bridge._
- **Are the 51 inferred relationships involving `Line` (e.g. with `a_cell_keeps_the_marks_of_its_character_up_to_a_limit()` and `screen_text()`) actually correct?**
  _`Line` has 51 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Fmt`, `Io`, `LoadingError` to the rest of the system?**
  _355 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Vendored terminal: Term handler` be split into smaller, more focused modules?**
  _Cohesion score 0.048599439775910365 - nodes in this community are weakly interconnected._
- **Why does `Keep off the runner's machine (settings, network, keychain, gh, shell)` connect `Docs: network, token and keychain` to `Window tests: workers and slow opens`, `Keychain store and errors`, `GitHub sign-in (UI)`, `Docs: history and git layer`, `HTTP transport and limits`, `Terminal interaction tests`, `Terminal widget`, `Rust skill: Microsoft guidelines`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._
- **Are the 38 inferred relationships involving `Column` (e.g. with `.grow_columns()` and `.shrink_columns()`) actually correct?**
  _`Column` has 38 INFERRED edges - model-reasoned connections that need verification._
- **Should `History table tests` be split into smaller, more focused modules?**
  _Cohesion score 0.06196581196581197 - nodes in this community are weakly interconnected._