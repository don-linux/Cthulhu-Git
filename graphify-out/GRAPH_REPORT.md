# Graph Report - Cthulhu-Git  (2026-12-28)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 6242 nodes · 17665 edges · 203 communities (179 shown, 24 thin omitted)
- Extraction: 89% EXTRACTED · 11% INFERRED · 0% AMBIGUOUS · INFERRED: 1897 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `5ae3c425`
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
- Vendored terminal: Term and ANSI modes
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
- Security invariants and running git
- Interface fonts and their licenses
- User shell selection
- Git discovery tests
- Terminal shell process tests
- Vendored syntect: theme selectors
- Themes and palette
- Branches and upstreams
- Whole window tests
- Keyboard shortcuts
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
- Terminal input: keys, mouse and clipboard
- Vendored syntect: scopes
- History table: painting rows and header
- Vendored syntect: parser tests
- Vendored terminal: vi motion kinds
- Rust skill: API guidelines
- README, packages and security policy
- Rust skill: Microsoft guidelines
- Avatar URLs and the launch in main.rs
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
- Avatar lookup outcomes
- Dependabot configuration
- Vendored syntect: syntax metadata
- Vendored syntect: regexes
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
- Vendored terminal: unblocked pipes on Windows
- Background tasks
- Vendored terminal: colors, cursor and keyboard modes
- Docs: settings and start-up
- Vendored syntect: theme settings parsing
- Git watch: window side
- Git watch tests
- Terminals closed on exit
- Release notes: 0.0.3 to 0.0.8 settings and Git safety
- Diff viewer: coloring
- Vendored syntect: README
- Shell session signals
- Vendored terminal: grid rows
- Git parser proptests
- Diff viewer: view and coloring
- Keyboard shortcut tests
- Commit files and stats
- Vendored syntect: scoped metadata
- Docs: locked upgrades
- Startup animation: timeline and painting
- Settings font tests
- Avatar service entries
- Vendored syntect: changelog 3.0.0
- Docs: finding Git and requirements
- Release notes 0.0.11
- File change kinds and stage states
- Keyboard shortcut commands
- Release notes: 0.0.13
- Vendored syntect: changelog 4.0.0
- Vendored syntect: changelog 5.3.0
- Vendored syntect: changelog 5.1.0
- Vendored syntect: changelog 2.0.0
- Vendored syntect: changelog 5.2.0
- Vendored syntect: changelog, docs and other
- Vendored syntect: highlighting README
- Vendored syntect: Cargo.toml
- Sync kinds and folder button
- Commit card tests
- Vendored terminal: selection types
- Graph and chip colors
- Startup animation: when each part appears
- Vendored terminal: grid resize
- Interface icon licenses
- Vendored terminal: mode states
- Relative time and its tests
- Startup animation: line stretches
- Nerd Fonts icon licenses
- Release notes: 0.0.12
- Issue text proptest strategy
- Startup animation: exits

## God Nodes (most connected - your core abstractions)
1. `Line` - 168 edges
2. `GitError` - 129 edges
3. `Term<T>` - 103 edges
4. `CthulhuApp` - 101 edges
5. `Palette` - 99 edges
6. `Column` - 97 edges
7. `Git` - 88 edges
8. `Point` - 72 edges
9. `Column` - 72 edges
10. `Action` - 71 edges

## Surprising Connections (you probably didn't know these)
- `GitHubAuth` --implements--> `GitHub Auth (optional read-only token)`  [INFERRED]
  src/ui/github_auth.rs → docs/NETWORK.md
- `Keychain` --implements--> `System keychain (Keychain, Credential Manager, Secret Service)`  [INFERRED]
  src/github/token.rs → docs/NETWORK.md
- `SystemKeychain` --implements--> `System keychain (Keychain, Credential Manager, Secret Service)`  [INFERRED]
  src/github/token.rs → docs/NETWORK.md
- `DiskCache` --implements--> `Avatar cache (.img kept 7 days, .miss kept 1 day)`  [INFERRED]
  src/ui/avatars.rs → docs/SETTINGS.md
- `ALLOWED_HOSTS` --implements--> `Redirect host allowlist`  [INFERRED]
  src/github/http.rs → docs/NETWORK.md

## Import Cycles
- 1-file cycle: `vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/term/mod.rs`
- 1-file cycle: `vendor/syntect/src/highlighting/theme_load.rs -> vendor/syntect/src/highlighting/theme_load.rs`
- 1-file cycle: `vendor/syntect/src/highlighting/theme_set.rs -> vendor/syntect/src/highlighting/theme_set.rs`
- 1-file cycle: `vendor/syntect/src/parsing/regex.rs -> vendor/syntect/src/parsing/regex.rs`
- 1-file cycle: `src/ui/home.rs -> src/ui/home.rs`
- 1-file cycle: `src/ui/commit.rs -> src/ui/commit.rs`
- 1-file cycle: `src/ui/settings.rs -> src/ui/settings.rs`
- 1-file cycle: `src/ui/widgets.rs -> src/ui/widgets.rs`
- 1-file cycle: `src/github/http.rs -> src/github/http.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/grid/storage.rs -> vendor/alacritty_terminal/src/grid/storage.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/term/cell.rs -> vendor/alacritty_terminal/src/term/cell.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/tty/windows/mod.rs -> vendor/alacritty_terminal/src/tty/windows/mod.rs`
- 1-file cycle: `src/git/reap.rs -> src/git/reap.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/selection.rs -> vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/selection.rs`
- 2-file cycle: `vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/vi_mode.rs -> vendor/alacritty_terminal/src/term/mod.rs`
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

## Communities (203 total, 24 thin omitted)

### Community 0 - "Vendored terminal: Term handler"
Cohesion: 0.05
Nodes (7): damage_cursor_movements(), full_damage(), Term<T>, TermDamage, Full, Partial, TermSize

### Community 1 - "History table tests"
Cohesion: 0.06
Nodes (130): HistoryColumns, .RANGE, FontService, a_co_author_is_not_given_the_authors_picture(), a_commit_links_to_the_github_repository_it_was_pushed_to(), a_lit_lane_asks_for_frames_only_while_it_is_visible_and_focused(), a_reload_keeps_the_chosen_commit_and_its_changes_only_while_it_can_still_come_back(), a_tag_name_that_fits_is_painted_whole() (+122 more)

### Community 2 - "Window tests: workers and slow opens"
Cohesion: 0.10
Nodes (58): a_broken_git_is_named_once_on_home_and_in_about(), a_failed_history_keeps_the_repository_open(), a_loading_history_shows_opening_history_then_the_rows(), a_second_open_never_shows_the_first_repositorys_history(), assert_child_ok(), assert_exact_label(), assert_history_contains(), assert_last_repository() (+50 more)

### Community 3 - "Vendored terminal: search tests"
Cohesion: 0.09
Nodes (60): Column, .ALL, Author, Branch, Graph, Hash, Message, Line (+52 more)

### Community 4 - "Repository view tests"
Cohesion: 0.06
Nodes (84): commit(), opened(), a_card_name_stops_before_its_remove_button(), only_a_card_that_opens_shows_the_hand(), the_home_screen_shows_the_version_browses_and_opens_settings(), a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name(), a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window(), a_right_click_on_a_branch_opens_its_menu() (+76 more)

### Community 5 - "Keychain store and errors"
Cohesion: 0.05
Nodes (50): GitHub token in the system keychain (keyring crate, one worker thread), a_grandchild_holding_stdout_does_not_pin_the_wait(), a_hung_child_is_killed_after_the_timeout(), a_keychain_failure_keeps_its_reason_in_the_right_sentence(), a_keychain_whose_store_panicked_says_its_worker_stopped(), a_late_save_does_not_overwrite_a_newer_delete(), a_save_does_not_write_when_the_stored_value_cannot_be_read(), a_saved_token_loads_until_it_is_deleted() (+42 more)

### Community 6 - "Settings pages and palette use"
Cohesion: 0.05
Nodes (83): about_label(), about_logo(), ABOUT_LOGO, about_page(), about_row(), AboutInfo, appearance_page(), BAR_TITLE_SIZE (+75 more)

### Community 7 - "Git core: errors, repository and staging"
Cohesion: 0.07
Nodes (44): Repository suites (tests/repo.rs, tests/repo_states.rs), env_names_match(), inherited_git_var_is_cleared(), kept_git_variables_are_ssh_and_askpass_only(), rejected(), commit_glance_reads_the_date_and_the_whole_subject(), CommitGlance, Divergence (+36 more)

### Community 8 - "Settings file I/O"
Cohesion: 0.08
Nodes (34): Window opens maximized first, then restores saved position, size and maximized state, A history_columns value that is not an object opens with the default widths, Add a setting procedure, Recent and last repositories (at most 10, roots only), a_bad_column_keeps_only_its_own_default(), bad_font_field_keeps_the_theme(), bad_shortcuts_cost_only_themselves(), FILE_NAME (+26 more)

### Community 9 - "Icons and icon buttons"
Cohesion: 0.05
Nodes (60): arrow-down-to-line icon (Lucide v1.49.0, ISC): downward arrow onto a baseline, arrow-left icon (Lucide v1.49.0, ISC): left-pointing back arrow, cloud-download icon (Lucide v1.49.0, ISC): cloud with a downward arrow, folder icon (Lucide v1.49.0, ISC): closed file folder, git-commit-horizontal icon (Lucide v1.49.0, ISC): a commit circle on a horizontal line, github icon (Lucide v1.0.0, ISC, older than the other icons' v1.49.0): Octocat head-and-tail outline, house icon (Lucide v1.49.0, ISC): house with a door (Home), panel-left icon (Lucide v1.49.0, ISC): rounded window with a left sidebar divider (+52 more)

### Community 10 - "Git security tests"
Cohesion: 0.07
Nodes (66): a_filter_that_cannot_be_turned_off_is_refused(), a_finished_git_returns_while_a_grandchild_holds_stdout(), a_huge_rev_parse_output_is_refused_not_used_as_a_root(), a_repository_planted_in_a_clone_refuses_every_write(), assert_child_opens(), assert_did_not_run(), assert_dubious_path_is_quoted(), assert_filter_appended() (+58 more)

### Community 11 - "Home screen"
Cohesion: 0.06
Nodes (69): a_card_shows_the_branch_the_commit_and_the_upstream(), a_short_window_scrolls_the_brand_to_its_last_banner(), BRANCH_ICON, branch_line(), brand_block(), BRAND_PANEL, card_body(), CARD_GAP (+61 more)

### Community 12 - "Network tests: avatars and image decoding"
Cohesion: 0.10
Nodes (26): decode(), assert_issue_segments(), assert_middle_band(), assert_square(), AVATAR_CHECKBOX, banded(), bmp_1x1(), DAY_SECS (+18 more)

### Community 13 - "Unusual repository states"
Cohesion: 0.09
Nodes (44): latest_commit(), switch_branch(), a_bare_repository_opens_at_its_git_dir(), a_branch_is_deleted_only_after_agreeing_to_what_is_lost(), a_checked_out_branch_is_not_deleted(), a_commit_with_an_unusable_date_still_opens(), a_corrupt_head_does_not_open(), a_detached_head_opens_whatever_git_warns() (+36 more)

### Community 14 - "Graph building and principal branch"
Cohesion: 0.06
Nodes (67): History follows the commits of the branches on show, Commit graph: one colored lane per checked branch, joining where histories meet, Neighboring branches get distinct graph colors; checked-out branch keeps the first, a_checked_main_is_principal_ahead_of_detached_head(), a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author(), a_merge_opens_a_lane_and_shifts_the_ones_to_its_right(), a_parent_cycle_is_laid_out_once(), a_parent_outside_the_list_does_not_leave_a_dangling_lane() (+59 more)

### Community 15 - "GitHub sign-in (UI)"
Cohesion: 0.08
Nodes (36): Verify refuses a GitHub App installation token (ghs_), Import from GitHub CLI accepts ghs_ installation tokens, GitHub token states (src/ui/github_auth.rs), GitHubUser, a_delete_clears_the_keychain_flag_only_when_it_worked(), a_failed_check_says_why(), a_failed_save_says_the_token_is_not_saved_and_keeps_the_flag(), a_saved_token_is_verified_once_against_the_user_endpoint() (+28 more)

### Community 16 - "Git child processes and output"
Cohesion: 0.03
Nodes (92): On Windows a timed-out Git command ends with every program it started, a_dubious_path_outside_cwd_is_not_offered(), a_git_child_never_prompts_on_the_terminal(), a_read_error_is_not_an_empty_success(), abandoned_reader_error(), apple_suffix_is_not_read_as_a_version_component(), apply_child_path(), CappedRead (+84 more)

### Community 17 - "Generated commits for author tests"
Cohesion: 0.14
Nodes (20): arb_bytes(), arb_coauthor_line(), arb_commit(), arb_email_addr(), arb_field_name(), arb_key(), arb_oid(), arb_person() (+12 more)

### Community 18 - "Docs: history and git layer"
Cohesion: 0.10
Nodes (30): Docs map (a change that makes a doc false updates it in the same commit), write-a-test skill, egui_kittest conventions (role and label queries, click_accesskit, step()), proptest conventions (prop_assert!, 64 cases, failures as named rows), Uncommon glyph coverage (every bundled face draws every screen), Co-authored-by trailer parsing (matched like VS Code), Git layer (src/git/), Reading the history (graph.rs, log.rs): one git log, 1001 commits, 300 tips (+22 more)

### Community 19 - "Vendored terminal: Term and ANSI modes"
Cohesion: 0.06
Nodes (34): block_selection_works(), clear_saved_lines(), clearing_scrollback_resets_display_offset(), clearing_scrollback_sets_vi_cursor_into_viewport(), clearing_viewport_keeps_history_position(), clearing_viewport_with_vi_mode_keeps_history_position(), Config, damage_public_usage() (+26 more)

### Community 20 - "Repository read integration tests"
Cohesion: 0.10
Nodes (49): count_commits(), glance(), branch_graph(), head_commit_oid(), commit_hover(), file_diff(), is_oid(), single_value() (+41 more)

### Community 21 - "App state and repository opening"
Cohesion: 0.06
Nodes (34): Reading the repository (repo.rs), Opening a repository no longer counts the commits of every branch, How a repository opens, Workers (a thread, a channel and a repaint per job), FolderPicker, Reload, CthulhuApp, EXIT_WAIT (+26 more)

### Community 22 - "HTTP transport and limits"
Cohesion: 0.06
Nodes (45): Redirect host allowlist, Transport (main.rs hands the window the real one and the system keychain; tests pass fakes), a_body_over_the_cap_is_an_error_not_a_truncation(), a_read_error_is_not_a_short_body(), a_redirect_chain_sends_the_token_only_to_the_api(), a_ureq_error_keeps_its_class_when_the_body_reader_wraps_it(), ALLOWED, allowed_host() (+37 more)

### Community 23 - "Release notes 0.0.1-0.0.8"
Cohesion: 0.10
Nodes (32): Cthulhu Git 0.0.1 release notes, Git 2.15 or newer required (never bundled), Linux packages need glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40), App icon in the Dock, Finder, Windows taskbar/Explorer and Linux menus, Release downloads: universal macOS dmg, Windows x86-64 zip, Linux AppImage, .deb, .rpm, .tar.gz with checksums.txt, Shows repository name, root folder and branch (no commits, detached HEAD), safe.directory hint: shows the git config command to trust another user's repository, Unsigned macOS app (Open Anyway, or xattr -dr com.apple.quarantine) (+24 more)

### Community 24 - "Diff viewer: setup and keys"
Cohesion: 0.07
Nodes (16): a_file_opens_with_no_word_shaded(), CHANGED_WORD_ALPHA, close_on_escape(), COLORS_STOPPED, compared_view(), editor_theme(), FIRST_PART, KEPT (+8 more)

### Community 25 - "Terminal prompt and colors"
Cohesion: 0.05
Nodes (33): alacritty_terminfo_installed(), alt_letter_key(), BUTTONS, cell_holds_prompt(), consumes(), DETAIL_MIN_HEIGHT, DIM_FACTOR, grid_i32() (+25 more)

### Community 26 - "Window state tests"
Cohesion: 0.09
Nodes (43): Window state without its screens, and what a launch asks the network and keychain for (state_tests.rs, task.rs), keychain_that_answers(), apply_refresh(), Refreshed, selected_tips(), SyncJob, SyncOutcome, a_change_that_was_not_saved_goes_in_with_the_next_save() (+35 more)

### Community 27 - "Vendored terminal: Unix PTY"
Cohesion: 0.06
Nodes (14): from_fd(), get_pw_entry(), die!, new(), Passwd, Pty, PTY_CHILD_EVENT_TOKEN, PTY_READ_WRITE_TOKEN (+6 more)

### Community 28 - "Avatar images and initials"
Cohesion: 0.08
Nodes (16): Avatar cache (.img kept 7 days, .miss kept 1 day), a_person_keeps_one_color_and_people_spread_over_the_lanes(), IMAGE_TTL, initials(), initials_color(), initials_use_the_first_and_last_words(), MAX_DECODE_BYTES, MAX_SIDE (+8 more)

### Community 29 - "Vendored terminal: regex search"
Cohesion: 0.08
Nodes (18): screen_cells(), Indexed, Direction, Left, Right, Point, Point<L, C>, Anchor (+10 more)

### Community 30 - "Vendored terminal: row storage"
Cohesion: 0.08
Nodes (20): Row, char, filled_row(), grow_after_zero(), grow_before_zero(), indexing(), indexing_above_inner_len(), initialize() (+12 more)

### Community 31 - "Syntax definitions: MIT"
Cohesion: 0.08
Nodes (50): Ada syntax, AsciiDoc syntax, AWK syntax, Bundled syntaxes, CFML syntax, CMake syntax, cmd-help syntax, CoffeeScript syntax (+42 more)

### Community 32 - "Repository view"
Cohesion: 0.07
Nodes (55): Latest commit sidebar: full hash, author, date, message, Upstream, Gone, None, Tracking, opened_while_history_loads(), upstream_line(), CachedCommit (+47 more)

### Community 33 - "Terminal interaction tests"
Cohesion: 0.13
Nodes (31): a_drag_selects_from_the_side_it_starts_on(), asked(), check_sent(), click(), click_in_a_row(), clicks_in_a_row_select_a_word_or_a_line(), copied(), drag() (+23 more)

### Community 34 - "History table: rows, columns and labels"
Cohesion: 0.04
Nodes (64): GraphBranch, a_column_dragged_to_its_minimum_stores_the_smallest_share(), a_narrow_panel_scrolls_instead_of_squeezing(), AUTHOR_MIN, AVATAR, AVATAR_STEP, BRANCH_MIN, CELL_PAD (+56 more)

### Community 35 - "Commit hover card"
Cohesion: 0.08
Nodes (42): a_co_authors_row_stays_inside_the_card(), a_date_git_cannot_read_is_said_to_be_unknown(), a_failed_read_is_asked_again_after_a_good_sync_or_a_while(), a_message_breaks_between_words(), a_plain_address_opens_mail_and_any_other_stays_text(), AUTHOR_AVATAR, avatar(), branch_chips() (+34 more)

### Community 36 - "Shared egui widgets"
Cohesion: 0.07
Nodes (27): FOLDER_BUSY, a_centered_column_has_the_same_room_on_each_side(), a_notice_shows_in_the_window_for_its_seconds_then_goes(), ACTION_BUTTON, bar_frame(), centered_column(), COPIED_SECS, copy_branch_name() (+19 more)

### Community 37 - "Vendored terminal: Windows blocking I/O"
Cohesion: 0.12
Nodes (5): Interest, Registration, ThreadWaker, UnblockedReader, UnblockedWriter

### Community 38 - "Vendored terminal: vi motions"
Cohesion: 0.11
Nodes (51): EventListener, VoidListener, accurate_size_hint(), cell(), grow_reflow(), grow_reflow_disabled(), grow_reflow_multiline(), scroll_down() (+43 more)

### Community 39 - "Vendored terminal: cells"
Cohesion: 0.06
Nodes (14): GridCell, Cell, CellExtra, grid::Row<Cell>, Hyperlink, HYPERLINK_ID_SUFFIX, HyperlinkInner, line_length_works() (+6 more)

### Community 40 - "Commit window: work tree and jobs"
Cohesion: 0.14
Nodes (10): Snapshot, Answer, Job, Read, Restore, Step, restore(), run_step() (+2 more)

### Community 41 - "Git fixtures and commit tests"
Cohesion: 0.07
Nodes (61): FileView, Excerpt, Notice, Texts, literal(), pathspecs(), read_view(), Git (+53 more)

### Community 42 - "Vendored syntect: highlighter"
Cohesion: 0.05
Nodes (54): can_find_regions(), can_find_regions_with_trailing_newline(), can_highlight_file(), can_highlight_lines(), can_start_again_from_previous_state(), HighlightFile, HighlightFile<'a>, HighlightLines (+46 more)

### Community 43 - "Diff parsing"
Cohesion: 0.11
Nodes (29): a_long_diff_line_is_cut(), a_long_diff_says_so(), a_patch_with_the_whole_file_gives_both_sides(), an_excerpt_says_where_each_stretch_is(), excerpt(), EXCLUDE, FEW_LINES, header_lines() (+21 more)

### Community 44 - "Vendored terminal: ConPTY"
Cohesion: 0.06
Nodes (15): info icon (Lucide v1.49.0, ISC): letter i inside a circle, Options, add_windows_env_key_value_to_block(), ClosePseudoConsoleFn, Conpty, ConptyApi, convert_custom_env(), CreatePseudoConsoleFn (+7 more)

### Community 45 - "Git discovery"
Cohesion: 0.07
Nodes (44): retention-days, default, description, required, type, inputs, a_relative_override_is_anchored_to_the_process_directory(), a_version_probe_that_times_out_is_not_a_missing_git() (+36 more)

### Community 46 - "GitHub API client and errors"
Cohesion: 0.07
Nodes (51): Commit authors from api.github.com (upstream, origin, first GitHub remote), GitHub Auth (optional read-only token), src/github/ module map (remote, avatar_url, http, client, resolver, token), Network and privacy, GitHub API rate limits (60 an hour, 5,000 with a token) and pauses, System keychain (Keychain, Credential Manager, Secret Service), Token check (GET /user after a Save or Verify), Token import (gh auth token, GH_TOKEN, GITHUB_TOKEN) (+43 more)

### Community 47 - "Release notes 0.0.9"
Cohesion: 0.06
Nodes (24): Git discovery: CTHULHU_GIT, then PATH, then per-platform install locations, Co-authored-by trailers shown in the Author column (+N for more), GitHub Auth: optional read-only token in Keychain, Credential Manager or Secret Service, GitHub CLI token import skips non-executable files and looks in ~/.local/bin, Switch the checked-out local branch: git switch --no-guess (Git 2.23+) or verified git checkout, Cthulhu Git 0.0.9 release notes, Changes list shows each file's name first, then its folder; renames read 'new name (was old path)', A disabled button says why on hover (+16 more)

### Community 48 - "Vendored terminal: Windows child exit"
Cohesion: 0.08
Nodes (5): child_exit_callback(), ChildExitSender, ChildExitWatcher, event_is_emitted_when_child_exits(), Interest

### Community 49 - "Settings file tests"
Cohesion: 0.15
Nodes (19): a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is(), a_directory_at_the_settings_path_is_an_error(), a_null_recent_list_loads_empty(), a_read_only_folder_is_a_write_error(), a_save_replaces_what_it_finds_without_writing_through_it(), a_utf8_bom_before_the_json_still_loads(), assert_parse(), assert_read_or_write() (+11 more)

### Community 50 - "Vendored syntect: syntax set"
Cohesion: 0.10
Nodes (24): ContextId, SyntaxDefinition, assert_ops_contain(), assert_prototype_only_on(), can_add_more_syntaxes_with_builder(), can_clone(), can_find_unlinked_contexts(), can_list_added_syntaxes() (+16 more)

### Community 51 - "Vendored terminal: Windows PTY"
Cohesion: 0.07
Nodes (17): ChildEvent, EventedPty, EventedReadWrite, setup_env(), Shell, terminfo_exists(), PipeEnd, Reader (+9 more)

### Community 52 - "Avatar lookup tests"
Cohesion: 0.20
Nodes (12): RepoContext, a_disabled_service_never_queues_work(), a_lookup_ends_with_a_picture_a_miss_or_a_retry(), AvatarService, Job, lanterns(), lock(), pending() (+4 more)

### Community 53 - "Changes window"
Cohesion: 0.13
Nodes (17): a_file_opens_at_its_first_line(), a_long_file_list_lays_out_only_the_rows_in_view(), Changes, diff_pane(), DiffCache, file_counts(), file_list(), LIST_WIDTH (+9 more)

### Community 54 - "Vendored terminal: event loop messages"
Cohesion: 0.06
Nodes (19): EventLoop, EventLoopSender, EventLoopSendError, Io, Send, MAX_LOCKED_READ, Msg, Input (+11 more)

### Community 55 - "GitHub remotes and commit accounts"
Cohesion: 0.30
Nodes (13): builds_links(), github_authority(), github_remotes(), GitHubRemote, is_github_host(), lists_upstream_then_origin_then_the_other_github_remotes(), parse_github_url(), parses_the_github_url_forms() (+5 more)

### Community 56 - "Reaping hung processes"
Cohesion: 0.11
Nodes (20): descendant_pids(), group_leader(), is_descendant(), kill_descendants(), kill_group(), kill_group_of(), killing_the_group_after_the_leader_has_exited_stops_what_is_left(), MAX_PPID_STEPS (+12 more)

### Community 57 - "Commit window: modal and tests"
Cohesion: 0.13
Nodes (23): a_box_answers_before_git_does(), a_huge_change_lists_its_first_files(), box_named(), changes(), checked(), coloring_stops_when_no_change_is_left(), commit_says_what_it_waits_for(), escape_waits_for_the_commit_to_end() (+15 more)

### Community 58 - "Avatar resolution tests"
Cohesion: 0.11
Nodes (38): Author avatars from GitHub and Gravatar, cached, initials as fallback, A slow picture tries the next URL instead of being remembered as missing, Avatars asked again after a rate limit, server error or dropped connection; rate-limit wait capped at a day, sized(), GitHubRepo, a_commit_lookup_settles_the_person_unless_it_failed_for_now(), a_listing_that_fails_for_now_is_tried_again_for_the_next_person(), a_listing_that_keeps_failing_gives_way_to_the_commit() (+30 more)

### Community 60 - "Security invariants and running git"
Cohesion: 0.13
Nodes (23): Work tree reads turn off every filter.* and stay out of submodules, Inherited GIT_* variables scrubbed (except SSH and askpass), Timed-out git killed with its process group, descendants or Job Object, Hardened git prefix (repository config never runs code on a read), Reads allowed no protocol (empty GIT_ALLOW_PROTOCOL, GIT_NO_LAZY_FETCH), Staging, commit, fetch, pull and switch refuse a repository without a .git, Security invariants, Settings file never corrupted, overwritten after a failed load, or written through a symlink (+15 more)

### Community 61 - "Interface fonts and their licenses"
Cohesion: 0.05
Nodes (66): Apache License 2.0, assets/fonts/aspekta/OFL.txt (font licence notice), Aspekta font (Reserved Font Name "Aspekta"), Ivo Dolenc (Aspekta copyright holder, 2025), assets/fonts/departure-mono/OFL.txt (font licence notice), Helena Zhang (copyright holder, 2022–2024), assets/fonts/ibm-plex-sans/OFL.txt (font licence notice), IBM Corp. (Plex copyright holder, 2017) (+58 more)

### Community 62 - "User shell selection"
Cohesion: 0.11
Nodes (26): bare_shell(), chosen_unix_shell(), ensure_cwd(), env_name_is_safe(), HostOs, Linux, Macos, Windows (+18 more)

### Community 63 - "Git discovery tests"
Cohesion: 0.17
Nodes (28): discover_with(), become_setsid_sleeper(), a_git_that_does_not_run_is_named(), a_git_whose_stderr_a_setsid_helper_holds_returns_its_output_if_it_succeeded(), a_relative_override_runs_the_git_in_the_start_directory(), a_silent_git_on_path_is_skipped_for_the_next_one(), a_timed_out_version_probe_stops_its_setsid_grandchild(), an_override_without_a_usable_version_is_rejected() (+20 more)

### Community 64 - "Terminal shell process tests"
Cohesion: 0.16
Nodes (16): a_shell_takes_a_new_size(), close_all_stops_the_shell_before_it_returns(), closing_an_exited_shell_spares_the_process_that_took_its_pid(), dropped_shell_kills_a_job_that_left_the_session(), plain_sh_in_temp(), process_is_running(), screen_text(), spawn_plain_sh() (+8 more)

### Community 65 - "Vendored syntect: theme selectors"
Cohesion: 0.10
Nodes (10): Escape, ScopeSelector, ScopeSelectors, selectors_work(), ThemeSettings, UnderlineOption, None, SquigglyUnderline (+2 more)

### Community 66 - "Themes and palette"
Cohesion: 0.11
Nodes (20): CI commands (fmt, clippy, test, deny, shear) on Linux, macOS and Windows, One theme, no theme picker, THEMES.md (theme logic map), Add a theme procedure, Add a color role procedure, Theme resolution (settings id to palette to egui Visuals), THEME, apply() (+12 more)

### Community 67 - "Branches and upstreams"
Cohesion: 0.15
Nodes (28): Branch, branches(), checked_out_at(), classify_upstream(), committer_time_is_unix_seconds_or_absent(), counts_are_unsigned_integers(), current_branch_is_first_and_unborn_is_inserted(), delete_branch() (+20 more)

### Community 68 - "Whole window tests"
Cohesion: 0.17
Nodes (36): Whole window test (CthulhuApp::new given a disabled AvatarService and an offline GitHubAuth), Window state machine (app_tests.rs, app_tests/commit.rs, app_tests/workers.rs), a_branch_is_deleted_only_after_asking(), a_folder_outside_a_repository_shows_its_error_where_it_was_picked(), a_path_that_is_no_folder_on_the_command_line_opens_home_with_the_error(), a_repository_that_lost_its_git_folder_does_not_turn_into_the_one_around_it(), a_running_job_holds_every_screen(), a_save_that_fails_shows_in_settings() (+28 more)

### Community 69 - "Keyboard shortcuts"
Cohesion: 0.19
Nodes (16): a_shortcut_is_taken_out_of_the_input(), capture(), DISABLE, every_shortcut_that_can_be_chosen_is_read_back(), is_modifier(), keys(), MAC, parse() (+8 more)

### Community 70 - "Docs: limits and staging"
Cohesion: 0.11
Nodes (24): Commit command (commit --cleanup=whitespace --message), Index snapshot and restore (write-tree, then reset -q <tree> of the touched paths), Every path passed as a :(literal) pathspec, What is not committed (stage.rs), Commit window lists the first 5,000 changed files, Conflicts are resolved in a terminal, GIF avatars not decoded (only PNG and JPEG), Leaving the commit window puts back what was staged before (+16 more)

### Community 71 - "Release workflow: steps"
Cohesion: 0.09
Nodes (28): Semantic Versioning tags (annotated vMAJOR.MINOR.PATCH matching Cargo.toml), steps, ACTIONLINT_VERSION, GPG_PASSPHRASE, GPG_PRIVATE_KEY, PACKAGES_PUSH_TOKEN, TAG, verify (+20 more)

### Community 72 - "Commit detail and log parsing"
Cohesion: 0.12
Nodes (34): a_long_message_is_cut_on_a_character(), a_unit_separator_inside_the_author_name_stays_in_the_name(), commit_detail_keeps_a_nul_inside_the_message(), commit_detail_lists_co_authors_without_the_author(), CommitDetail, cut_message(), DETAIL_FORMAT, detail_record() (+26 more)

### Community 73 - "Release workflow: jobs"
Cohesion: 0.08
Nodes (26): needs, uses, environment, name, needs, permissions, runs-on, timeout-minutes (+18 more)

### Community 74 - "Vendored syntect: parse state and regexes"
Cohesion: 0.06
Nodes (35): ParseState, ParsingError, BadMatchIndex, MissingContext, MissingMainContext, UnresolvedContextReference, RegexMatch, SearchCache (+27 more)

### Community 75 - "Vendored syntect: YAML syntax loading"
Cohesion: 0.07
Nodes (36): Context, MatchIter<'a>, can_get_valid_captures_from_nested_regex(), can_get_valid_captures_from_regex(), can_get_valid_captures_from_regex2(), can_parse(), can_parse_embed_as_with_prototypes(), can_parse_ugly_yaml() (+28 more)

### Community 76 - "build.rs script"
Cohesion: 0.07
Nodes (38): averaged(), CURVE_STEPS, embed_source_revision(), embed_windows_resources(), fit(), FIT_SAMPLES, FIT_SIZES, fitted() (+30 more)

### Community 77 - "Fetch, pull and switch"
Cohesion: 0.12
Nodes (20): Fetch the upstream and fast-forward-only Pull next to the current branch, a_unicode_space_git_accepts_is_a_legal_branch_name(), assert_switch_args(), branch_name_is_switchable(), checkout_args_end_the_options_before_the_branch(), checkout_args_reject_dotdot_newline_and_check_ref_format(), fetch(), fetch_request() (+12 more)

### Community 78 - "Build workflow package jobs"
Cohesion: 0.06
Nodes (42): Linux glibc 2.39 baseline (Ubuntu 24.04 runner), env, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, MACOSX_DEPLOYMENT_TARGET, RESVG_VERSION, TARGET, jobs (+34 more)

### Community 79 - "Rust skill: style and panics"
Cohesion: 0.11
Nodes (3): Google Rust Style Guide (digest), rust-best-practices skill, Documentation sections (# Examples, # Errors, # Panics, # Safety)

### Community 80 - "Release process and notes 0.0.10"
Cohesion: 0.15
Nodes (15): HOW-TO-CHANGELOG.md (release notes and publishing), Release checklist (PR, CI, merge, tag, watch), Recovering from a failed Release workflow, Keep a Changelog sections (Added, Changed, Deprecated, Removed, Fixed, Security), Release assets (dmg, setup.exe, zip, AppImage, deb, rpm, tar.gz, checksums.txt), Release notes files (docs/release-notes/<tag>.md), Signed APT and RPM indexes and Homebrew Cask updated by the same tag, Release notes template (+7 more)

### Community 81 - "Graph lane painting"
Cohesion: 0.19
Nodes (17): add_crest_disc(), add_crest_segment(), add_glow_disc(), add_glow_segment(), add_rings(), crest_color(), crest_lobe(), crest_lobe_is_a_spark_that_travels_down_the_branch() (+9 more)

### Community 82 - "Git watch and proptest strategies"
Cohesion: 0.16
Nodes (8): GitFolders, Moved, Index, Refs, Watch, WatchError, Git, System

### Community 83 - "Vendored terminal: PTY event loop"
Cohesion: 0.17
Nodes (4): EventLoop<T, U>, PeekableReceiver<T>, State, Writing

### Community 84 - "AGENTS.md rules"
Cohesion: 0.16
Nodes (6): AGENTS.md (project instructions), BeautifulRust 1.6.0 skills (rust-best-practices, rust-review, rust-port), lib crate (src/lib.rs: git/, github/, settings.rs), Repository skills (.agents/skills/: write-a-test, check-other-targets, rust-*), Test rules, CLAUDE.md (imports AGENTS.md)

### Community 86 - "Terminal widget"
Cohesion: 0.15
Nodes (23): detail_column(), adopt_starting(), begin_shell(), begin_test_shell(), clamp_fraction(), drag_split(), exited_prompt(), focus_id() (+15 more)

### Community 87 - "Terminal input: keys, mouse and clipboard"
Cohesion: 0.09
Nodes (34): apply_key(), bracketed(), button_code(), CellHit, Clipboard, Copy, clipboard_key(), Paste (+26 more)

### Community 88 - "Vendored syntect: scopes"
Cohesion: 0.07
Nodes (16): ATOM_LEN_BITS, BasicScopeStackOp, Pop, Push, lock_global_scope_repo(), pack_as_u16s(), ParseScopeError, TooLong (+8 more)

### Community 89 - "History table: painting rows and header"
Cohesion: 0.19
Nodes (24): GraphRow, author_cell(), branch_chip(), BranchChip, clear_selected_commit(), click_commit(), content(), elided() (+16 more)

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
Cohesion: 0.10
Nodes (24): CTHULHU_GIT override, Application icon (assets/icon.svg), embed-resource, Linux hicolor PNG icons (16 to 512 px), assets/icon-macos.svg to AppIcon.icns, resvg, Linux token saving needs a Secret Service default collection, Keychain can ask again when the Mac app's ad hoc signature changes (+16 more)

### Community 95 - "Avatar URLs and the launch in main.rs"
Cohesion: 0.09
Nodes (24): Avatar requests (avatars.githubusercontent.com, github.com, gravatar.com), Launch arguments starting with '-' (Finder's -psn_…) ignored, Network and keychain built in main.rs (AvatarService, GitHubAuth), used only when the settings say so, api_avatars_get_the_size_parameter(), AVATAR_PX, cursor_agent_is_a_known_account(), direct_avatar_url(), github_user_avatar() (+16 more)

### Community 96 - "Vendored syntect: font style flags"
Cohesion: 0.05
Nodes (4): FontStyle, .BOLD, .ITALIC, .UNDERLINE

### Community 97 - "Shared read cache"
Cohesion: 0.20
Nodes (10): a_refresh_asks_again_and_shows_the_old_answer_meanwhile(), Cached, Failed, Ready, Reads, Reads<K, V, W, LIMIT>, State, Failed (+2 more)

### Community 98 - "Avatar disk cache"
Cohesion: 0.24
Nodes (12): a_miss_counts_for_the_token_it_was_read_under(), avatar_cache_does_not_follow_temp_symlink(), Cached, Image, Miss, Unknown, DiskCache, fresh() (+4 more)

### Community 100 - "Vendored syntect: theme set and errors"
Cohesion: 0.06
Nodes (30): read_plist(), SettingsError, Plist, ParseThemeError, ColorShemeScopeIsNotObject, ColorShemeSettingsIsNotObject, DuplicateSettings, IncorrectColor (+22 more)

### Community 101 - "Vendored terminal: grid"
Cohesion: 0.06
Nodes (16): BidirectionalIterator, Charsets, Cursor, Dimensions, Grid, Grid<G>, Grid<T>, GridIterator (+8 more)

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
Cohesion: 0.24
Nodes (9): assert_child_ok(), a_git_child_keeps_what_the_user_set_and_fills_in_the_rest(), a_git_that_cannot_start_is_not_blamed_on_the_folder(), a_hung_git_is_killed_with_its_children_after_the_timeout(), a_job_git_leaves_in_the_background_is_not_stopped(), child_records_the_git_environment(), fake_git(), missing_workdir_is_not_a_spawn_error() (+1 more)

### Community 107 - "Startup animation: figure in color"
Cohesion: 0.09
Nodes (13): body(), Creature, Growth, Ink, INK, Fade, Flat, INK_REACH (+5 more)

### Community 108 - "Vendored syntect: HTML output"
Cohesion: 0.11
Nodes (35): Color, .BLACK, .WHITE, append_highlighted_html_for_styled_line(), ClassedHTMLGenerator, ClassedHTMLGenerator<'a>, ClassStyle, Spaced (+27 more)

### Community 109 - "Startup animation: traced lines"
Cohesion: 0.06
Nodes (17): COLOR_LAG, DRAW, EMBER, FACE, FADE, FRAME_INSET, FRAME_RADIUS, HEAD (+9 more)

### Community 110 - "Vendored terminal: line damage tracking"
Cohesion: 0.18
Nodes (4): LineDamageBounds, TermDamageIterator, TermDamageIterator<'a>, TermDamageState

### Community 111 - "Syntax definitions: Apache 2.0"
Cohesion: 0.19
Nodes (14): Apache License 2.0, Caddy syntax, Crystal syntax, Idris2 syntax, Jsonnet syntax, lean4-unicode-input, lean4-unicode-input-component, Lean syntax (+6 more)

### Community 112 - "Git discovery inputs and fake launcher"
Cohesion: 0.19
Nodes (7): Folder button on the repository and Settings bars opens the system dialog, DiscoverInputs, inputs(), answer_version(), main(), read_sidecar(), sidecar()

### Community 113 - "Home screenshot"
Cohesion: 0.16
Nodes (14): Card Close Button, Cthulhu App Icon, Current Branch Label, Dark Theme with Teal Accent, Detached HEAD State, Home Screen Screenshot, Last Commit Summary (subject and date), No Commits Yet State (+6 more)

### Community 114 - "Fake git fixtures"
Cohesion: 0.46
Nodes (6): compiled_launcher(), install_launcher(), plant_script(), plant_version(), sidecar(), windows_sh()

### Community 115 - "Diff viewer: texts and worker"
Cohesion: 0.18
Nodes (12): a_change_shown_again_gets_the_rest_of_its_colors(), a_worker_that_panics_leaves_the_text_and_says_so(), DiffView, Notice, Texts, only_the_change_on_screen_is_colored(), plain(), reader_colored_by_hand() (+4 more)

### Community 116 - "Terminal painting and shell session"
Cohesion: 0.08
Nodes (31): ansi_color(), cell_rect(), clamp_cell_px(), dim(), hit_at(), Metrics, paint(), paint_cursor() (+23 more)

### Community 117 - "Vendored terminal: changelog"
Cohesion: 0.18
Nodes (13): alacritty_terminal changelog, alacritty_terminal 0.26.0 (version vendored here), Options::hold replaced with Options::drain_on_exit (0.25.0), escape_args field on tty::Options (Windows argument escaping), ChildEvent::Exited and Event::ChildExit contain ExitStatus (breaking), 0.24.1: shell RCs not sourced on macOS; fixes to search, activation variables, PTY descriptors and ConPTY, CSI Ps I moves the cursor forward tabs (0.24.2), tty::unix::from_fd() creates a TTY from pre-opened PTY descriptors (0.24.0) (+5 more)

### Community 118 - "Application icon"
Cohesion: 0.19
Nodes (13): Cthulhu Git app icon (512x512 SVG): the face of Cthulhu under water, with a beard of tentacles that branch and merge like a git graph, in a rounded-square frame, Tentacle beard: outer and inner tentacles on each side, each with its branch, and the central main and feature tentacles that branch and merge, Commit dots: 23 orange (#f05032) circles with a light highlight, placed along the tentacles, at their forks and joins, and at their tips, Cthulhu Git mark: green Cthulhu face with thick dark outlines (head, tentacle beard, glowing eyes, brows and commit dots) over a drop shadow, Eyes: slanted glowing eyes, orange (#f05032 glow) to pale yellow at the core, under heavy frowning brows, Foreground water: translucent haze, bubbles and a faint wave line drawn over the monster, Git branches and merges as a beard: the commit graph the tentacles draw, with main, feature and a second merge from the left, Head: domed green skull with symmetric dark wrinkles, light highlights, spots on both sides and dark eye sockets (+5 more)

### Community 119 - "Advisories workflow"
Cohesion: 0.08
Nodes (24): serde_json 1.0.157 closes RUSTSEC-2026-0649, -0650 and -0659, name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group (+16 more)

### Community 120 - "Avatar lookup outcomes"
Cohesion: 0.12
Nodes (16): End, Missing, Picture, RetryLater, RetryNow, Undecided, Lookup, LOOKUPS (+8 more)

### Community 121 - "Dependabot configuration"
Cohesion: 0.11
Nodes (18): patterns, default-days, patterns, actions, diff-viewer, patches, dependency-name, update-types (+10 more)

### Community 122 - "Vendored syntect: syntax metadata"
Cohesion: 0.11
Nodes (17): append_vars(), Dict, indent_rust(), KEYS_WE_USE, load_groups(), load_raw(), load_shell_vars(), LoadMetadata (+9 more)

### Community 124 - "Repository view screenshot"
Cohesion: 0.31
Nodes (10): Repository view screenshot (cthulhu-demo), Author initials avatars with stacked co-authors, Bottom toolbar (Home, open folder, settings, branch switch, Fetch, Pull, terminal), Branches sidebar (visibility checkboxes, commit count, upstream status), Branch tags at branch tips, Co-authored-by trailers, Latest commit detail panel, Commit graph lanes colored per branch (+2 more)

### Community 125 - "Avatar load results"
Cohesion: 0.33
Nodes (6): Done, Loaded, Image, Missing, RetryAt, Undecided

### Community 126 - "Avatar lookup steps"
Cohesion: 0.20
Nodes (10): Step, Ask, AskAsAuthor, AskElsewhere, Expire, Release, RemoveToken, SetToken (+2 more)

### Community 127 - "Window tests: commit and watch"
Cohesion: 0.25
Nodes (23): a_commit_takes_the_checked_files_and_closes_the_modal(), a_new_commit_links_to_github_once_it_is_pushed(), a_refused_commit_stays_in_the_modal(), ask_git(), click_box(), come_back(), has_button(), index() (+15 more)

### Community 128 - "Shared test fixtures"
Cohesion: 0.10
Nodes (24): Test fixtures (hermetic repositories, git 2.15 floor, planted scripts), HistoryGraph, reload_graph(), assert_opens(), assert_recorded_pid_is_dead(), git_command(), git_output(), hermetic_git() (+16 more)

### Community 129 - "Vendored terminal: grid indexes"
Cohesion: 0.12
Nodes (15): add(), add_clamp(), add_grid_clamp(), add_none_clamp(), add_wrap(), Boundary, Cursor, Grid (+7 more)

### Community 130 - "Vendored syntect: binary dumps"
Cohesion: 0.11
Nodes (16): can_dump_and_load(), deserialize_from_reader_impl(), dump_binary(), dump_is_deterministic(), dump_to_file(), dump_to_uncompressed_file(), dump_to_writer(), from_binary() (+8 more)

### Community 131 - "Vendored terminal: Alacritty README"
Cohesion: 0.38
Nodes (6): Alacritty README (shipped with the vendored alacritty_terminal crate), Alacritty (OpenGL terminal emulator), Alacritty released under the Apache License 2.0, alacritty.toml configuration locations, Requirements (OpenGL ES 2.0, ConPTY on Windows 10 1809), vtebench (terminal throughput benchmark)

### Community 132 - "Authors and co-authors"
Cohesion: 0.21
Nodes (14): fold_spec(), logical_lines(), match_coauthor_line(), norm_email(), parse_co_authors_crlf_tabs_case_duplicates_and_brackets(), parse_co_authors_very_long_line(), reference_co_authors(), author_and_co_authors() (+6 more)

### Community 133 - "Kept git executable"
Cohesion: 0.30
Nodes (6): a_git_is_searched_again_only_when_its_file_changed_or_none_was_found(), file_stamp(), FileStamp, Git, Kept, supported()

### Community 136 - "Syntax definitions: BSD 2-Clause"
Cohesion: 0.40
Nodes (5): Apache syntax, BSD 2-Clause License, COBOL syntax, Org mode syntax, zenburn theme

### Community 137 - "Terminal shell session"
Cohesion: 0.15
Nodes (10): Bridge, Closer, conpty_program(), Notice, Color, Exited, Size, Write (+2 more)

### Community 138 - "Vendored syntect: changelog"
Cohesion: 0.07
Nodes (28): Changelog, [Version 1.3.0](https://github.com/trishume/syntect/tree/v1.3.0) (2017-04-05), [Version 1.4.0](https://github.com/trishume/syntect/compare/v1.3.0...v1.4.0) (2017-05-25), [Version 1.5.0](https://github.com/trishume/syntect/compare/v1.4.0...v1.5.0) (2017-05-31), [Version 1.6.0](https://github.com/trishume/syntect/compare/v1.5.0...v1.6.0) (2017-06-21), [Version 1.7.0](https://github.com/trishume/syntect/compare/v1.6.0...v1.7.0) (2017-06-30), [Version 1.7.2](https://github.com/trishume/syntect/compare/v1.7.0...v1.7.2) (2017-09-05), [Version 1.7.3](https://github.com/trishume/syntect/compare/v1.7.2...v1.7.3) (2017-09-15) (+20 more)

### Community 139 - "Avatar test hosts"
Cohesion: 0.17
Nodes (8): Host, host(), Api, ApiWithToken, Avatar, Gravatar, Net, Shared

### Community 140 - "Settings page tests"
Cohesion: 0.19
Nodes (17): a_keychain_that_fails_leaves_the_token_to_be_removed(), about_shows_the_commit_and_a_repository_url_without_a_token(), assert_no_token_material(), commands_since(), finish_github_task(), for_each_node(), github_buttons(), hover_leftmost() (+9 more)

### Community 141 - "Docs: diff viewer"
Cohesion: 0.43
Nodes (7): Excerpt with three lines of context for a file past the limits, Reading one file's change (diff.rs): two whole texts from one patch, Diff caps (50,000 lines, 8 MiB of patch, 16 KiB a line, half a second of coloring), Diff viewer tests (src/ui/diff_view.rs), Diff colors (diff_added and diff_removed roles, rustext-syntax code scheme), Diff viewer shared by View changes and the commit window (diff_view.rs), rustext-egui (DiffEditor)

### Community 142 - "Settings pages"
Cohesion: 0.25
Nodes (8): Page, About, Appearance, GitHubAuth, History, Shortcuts, Terminal, PAGES

### Community 144 - "Vendored terminal: events"
Cohesion: 0.09
Nodes (16): Event, Bell, ClipboardLoad, ClipboardStore, ColorRequest, CursorBlinkingChange, Exit, MouseCursorDirty (+8 more)

### Community 145 - "zizmor configuration"
Cohesion: 0.50
Nodes (3): rules, self-repository, disable

### Community 152 - "Vendored terminal: unblocked pipes on Windows"
Cohesion: 0.14
Nodes (3): spawn_named(), UnblockedReader<R>, UnblockedWriter<W>

### Community 154 - "Background tasks"
Cohesion: 0.15
Nodes (7): History graph loads on a worker ('Opening history…') so bars are ready first, a_worker_that_panics_stops_and_wakes_the_window(), each_part_wakes_the_window_until_the_task_is_dropped(), Stopped, Task<T>, Wake, Wake<T>

### Community 155 - "Vendored terminal: colors, cursor and keyboard modes"
Cohesion: 0.09
Nodes (7): motion_code(), Colors, COUNT, RenderableContent, RenderableContent<'a>, RenderableCursor, TermMode

### Community 156 - "Docs: settings and start-up"
Cohesion: 0.11
Nodes (19): SETTINGS.md (settings logic map), eframe app.ron (window position, zoom, layout memory), Settings fields table, Per-OS settings.json location (directories::ProjectDirs), ui_font and terminal_font ids, CthulhuApp::font_preview (32-row preview shell on the Terminal page), History column widths (independent thousandths of the panel, validated per field), Startup load and startup folder choice (command line, last repository, Home) (+11 more)

### Community 157 - "Vendored syntect: theme settings parsing"
Cohesion: 0.18
Nodes (10): ParseSettings, Color, FontStyle, IncorrectFontStyle, ScopeSelectorIsNotString, StyleModifier, Theme, ThemeItem (+2 more)

### Community 158 - "Git watch: window side"
Cohesion: 0.18
Nodes (9): a_burst_is_read_once_when_it_stops_or_every_second(), Burst, Due, In, Now, LONGEST, QUIET, Unread (+1 more)

### Community 159 - "Git watch tests"
Cohesion: 0.25
Nodes (9): a_git_folder_elsewhere_is_found(), a_link_in_the_refs_is_not_followed(), a_linked_worktree_reports_its_own_index_and_the_shared_refs(), LIMIT, only_a_change_the_window_shows_is_reported(), Repo, Row, SILENCE (+1 more)

### Community 160 - "Terminals closed on exit"
Cohesion: 0.22
Nodes (5): alacritty_window_vars(), close_all(), unset_names_ignore_values_and_names_that_are_not_unicode(), text_lines(), vars_to_unset()

### Community 161 - "Release notes: 0.0.3 to 0.0.8 settings and Git safety"
Cohesion: 0.14
Nodes (7): Settings file: theme, last repository (reopened on launch) and recents, Settings saved by Windows Notepad load (UTF-8 BOM, null recents), Cthulhu Git 0.0.8 release notes, A .git gitfile pointing nowhere is reported as not a repository, also on Git 2.56, Dock launch with no locale gets UTF-8 in the terminal environment, Meslo LGS NF (default terminal font), A 0.0.7 settings file with terminal_font: null opens Meslo LGS NF

### Community 162 - "Diff viewer: coloring"
Cohesion: 0.18
Nodes (9): a_worker_nobody_waits_for_stops(), color(), colored(), Colors, Compared, End, Done, Stopped (+1 more)

### Community 163 - "Vendored syntect: README"
Cohesion: 0.13
Nodes (14): Caching, Example Code, Examples Available, Feature Flags, Features/Goals, Getting Started, Important Links, License and Acknowledgements (+6 more)

### Community 164 - "Shell session signals"
Cohesion: 0.25
Nodes (6): session_to_sweep(), should_signal(), signal_pid(), stop_session(), a_session_that_cannot_be_read_is_never_swept(), should_signal_refuses_init_and_this_process()

### Community 166 - "Git parser proptests"
Cohesion: 0.33
Nodes (4): arb_stderr(), arb_text(), arb_version_input(), proptest_config()

### Community 167 - "Diff viewer: view and coloring"
Cohesion: 0.17
Nodes (20): a_change_without_lines_says_why(), a_link_in_a_file_does_not_open(), a_short_file_comes_with_its_colors(), an_excerpt_is_a_diff_with_its_notice_and_no_line_numbers(), Coloring, colors_land_on_a_text_that_is_being_read(), compared(), escape_closes_the_search_before_the_modal() (+12 more)

### Community 168 - "Keyboard shortcut tests"
Cohesion: 0.39
Nodes (5): a_shortcut_is_changed_in_settings_and_reset(), assert_button(), COMMAND, press(), the_terminal_takes_the_keyboard_and_leaves_the_shortcuts()

### Community 169 - "Commit files and stats"
Cohesion: 0.38
Nodes (5): CommitFile, CommitHover, CommitStats, stats_from_files(), CommitBody

### Community 171 - "Docs: locked upgrades"
Cohesion: 0.22
Nodes (8): egui stays at 0.37, GIF avatars, Locked upgrades, Long paths on Windows, The terminal on Windows inherits `GIT_*`, Two versions taken before their week, `vendor/alacritty_terminal`, `vendor/syntect`

### Community 172 - "Startup animation: timeline and painting"
Cohesion: 0.35
Nodes (4): Intro, middle(), ramp(), smooth()

### Community 173 - "Settings font tests"
Cohesion: 0.24
Nodes (20): a_saved_token_cannot_be_undone_back_into_the_field(), about_puts_the_copyright_opposite_copy_version_info(), appearance_and_terminal_offer_different_bundled_faces(), click_face(), click_label(), each_settings_page_marks_its_button_and_draws_its_text(), every_interface_face_draws_every_settings_page(), FontChoice (+12 more)

### Community 174 - "Avatar service entries"
Cohesion: 0.24
Nodes (9): a_new_token_forgets_only_what_it_may_change(), Entry, Missing, Pending, Ready, Retry, Undecided, png() (+1 more)

### Community 175 - "Vendored syntect: changelog 3.0.0"
Cohesion: 0.33
Nodes (6): Breaking changes and upgrading, Breaking rename upgrade guide, Bug Fixes, Major changes and new features, Upgraded dependencies, [Version 3.0.0](https://github.com/trishume/syntect/compare/v2.1.0...v3.0.0) (2018-10-09)

### Community 176 - "Docs: finding Git and requirements"
Cohesion: 0.14
Nodes (13): bin crate (src/main.rs, src/ui/), Git 2.15 declared minimum (init + symbolic-ref, checkout), Finding Git (discover.rs), Known install locations per platform (Xcode stub skipped), PATH search (absolute entries only), Branch switch (switch --no-guess, checkout before 2.23, no --force), Finding git suite (tests/discover.rs, src/git/discover.rs), Cthulhu Git (+5 more)

### Community 177 - "Release notes 0.0.11"
Cohesion: 0.33
Nodes (5): Added, Changed, Fixed, Security, Thanks

### Community 178 - "File change kinds and stage states"
Cohesion: 0.18
Nodes (14): StageState, Conflict, Partial, Staged, Unstaged, change_pane(), file_list(), find() (+6 more)

### Community 179 - "Keyboard shortcut commands"
Cohesion: 0.29
Nodes (7): Command, Browse, Home, OpenSettings, ToggleBranches, ToggleDetail, ToggleTerminal

### Community 180 - "Release notes: 0.0.13"
Cohesion: 0.40
Nodes (4): Added, Changed, Fixed, Thanks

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
Cohesion: 0.22
Nodes (8): SyncKind, Checkout, Commit, DeleteBranch, Fetch, Pull, Restore, home_and_folder()

### Community 190 - "Commit card tests"
Cohesion: 0.40
Nodes (4): history_hover_card_names_the_author_and_coauthor(), hover_is_loading_or_error(), hover_repo(), painted_fonts()

### Community 191 - "Vendored terminal: selection types"
Cohesion: 0.40
Nodes (5): SelectionType, Block, Lines, Semantic, Simple

### Community 193 - "Startup animation: when each part appears"
Cohesion: 0.33
Nodes (6): Commit, grown(), length(), reached(), smooth_inverse(), traced()

### Community 195 - "Interface icon licenses"
Cohesion: 0.40
Nodes (4): Apache License 2.0, Brand marks, Licenses of the interface icons, Rune Icons

### Community 196 - "Vendored terminal: mode states"
Cohesion: 0.40
Nodes (4): ModeState, NotSupported, Reset, Set

### Community 197 - "Relative time and its tests"
Cohesion: 0.60
Nodes (5): relative_time(), relative_times_read_naturally(), assert_monotonic_seconds(), relative_time_larger_differences_do_not_shrink(), time_rank()

### Community 199 - "Nerd Fonts icon licenses"
Cohesion: 0.50
Nodes (3): Icon sets and their licenses, Nerd Fonts icons in OpenMono Nerd, What was changed

### Community 200 - "Release notes: 0.0.12"
Cohesion: 0.50
Nodes (3): Added, Changed, Thanks

### Community 202 - "Startup animation: exits"
Cohesion: 0.67
Nodes (3): Exit, Fade, Land

## Knowledge Gaps
- **373 isolated node(s):** `Full`, `ColorShemeScopeIsNotObject`, `ColorShemeSettingsIsNotObject`, `DuplicateSettings`, `IncorrectColor` (+368 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1358 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **24 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Application icon (assets/icon.svg)` connect `README, packages and security policy` to `Docs: history and git layer`, `build.rs script`, `Release process and notes 0.0.10`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **Are the 51 inferred relationships involving `Line` (e.g. with `a_cell_keeps_the_marks_of_its_character_up_to_a_limit()` and `screen_text()`) actually correct?**
  _`Line` has 51 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Full`, `ColorShemeScopeIsNotObject`, `ColorShemeSettingsIsNotObject` to the rest of the system?**
  _373 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Vendored terminal: Term handler` be split into smaller, more focused modules?**
  _Cohesion score 0.05040611562350693 - nodes in this community are weakly interconnected._
- **Why does `HOW-TO-CHANGELOG.md (release notes and publishing)` connect `Release process and notes 0.0.10` to `Release workflow: steps`, `Build workflow package jobs`, `README, packages and security policy`, `Application icon`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **Are the 25 inferred relationships involving `CthulhuApp` (e.g. with `click_box()` and `come_back()`) actually correct?**
  _`CthulhuApp` has 25 INFERRED edges - model-reasoned connections that need verification._
- **Should `History table tests` be split into smaller, more focused modules?**
  _Cohesion score 0.06453900709219858 - nodes in this community are weakly interconnected._