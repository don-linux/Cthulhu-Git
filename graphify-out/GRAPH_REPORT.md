# Graph Report - Cthulhu-Git  (2026-12-27)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 5975 nodes · 16868 edges · 184 communities (166 shown, 18 thin omitted)
- Extraction: 89% EXTRACTED · 11% INFERRED · 0% AMBIGUOUS · INFERRED: 1798 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `6cc87b0f`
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
- Icons and icon buttons
- Git security tests
- Home screen
- Network and Settings tests
- Unusual repository states
- Graph building and principal branch
- GitHub sign-in (UI)
- Git child processes and output
- Generated commits for author tests
- Docs: history and git layer
- Vendored terminal: modes and handler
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
- Commit window: state and files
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
- Vendored terminal: selection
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
- Proptest strategies
- Vendored terminal: PTY event loop
- AGENTS.md rules
- Rust skill: design patterns
- Terminal widget
- Terminal keyboard input
- Vendored syntect: scopes
- History graph rows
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
- Vendored terminal: colors and cursor
- Vendored syntect: HTML output
- Vendored terminal: grid dimensions
- Vendored terminal: line damage tracking
- Syntax definitions: Apache 2.0
- Git discovery inputs and fake launcher
- Home screenshot
- Fake git fixtures
- Diff viewer tests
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
- Vendored syntect: styles and scope selectors
- Shared test fixtures
- Vendored terminal: grid indexes
- Vendored syntect: binary dumps
- Vendored terminal: Alacritty README
- Authors and co-authors
- Kept git executable
- Vendored terminal: usize cell flags
- Syntax definitions: BSD 2-Clause
- Commit files and hover data
- Vendored syntect: changelog
- Avatar test hosts
- Docs: terminal limits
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
- Graph lanes
- Background tasks
- Git discovery inputs
- Docs: settings and start-up
- Vendored syntect: theme settings parsing
- Git watch: window side
- Git watch tests
- main.rs: launch and arguments
- Diff viewer: coloring
- Vendored syntect: README
- Terminal cell marks
- Commit window: staging jobs
- Docs: GitHub requests and rate limits
- Diff viewer: view and coloring
- Docs: terminal fonts
- Docs: bundled fonts and licenses
- Vendored syntect: scoped metadata
- Docs: launch, Home and errors
- Vendored terminal: mode reports
- Vendored syntect: changelog 3.0.0
- Release notes 0.0.11
- File change kinds and stage states
- Vendored syntect: changelog 4.0.0
- Vendored syntect: changelog 5.3.0
- Vendored syntect: changelog 5.1.0
- Vendored syntect: changelog 2.0.0
- Vendored syntect: changelog 5.2.0
- Vendored syntect: changelog, docs and other
- Vendored syntect: highlighting README
- Vendored syntect: Cargo.toml

## God Nodes (most connected - your core abstractions)
1. `Line` - 168 edges
2. `GitError` - 124 edges
3. `Term<T>` - 103 edges
4. `Column` - 98 edges
5. `CthulhuApp` - 94 edges
6. `Palette` - 88 edges
7. `Git` - 84 edges
8. `Column` - 72 edges
9. `Point` - 71 edges
10. `Bundled syntaxes` - 66 edges

## Surprising Connections (you probably didn't know these)
- `ALLOWED_HOSTS` --implements--> `Redirect host allowlist`  [INFERRED]
  src/github/http.rs → docs/NETWORK.md
- `GitHubAuth` --implements--> `GitHub Auth (optional read-only token)`  [INFERRED]
  src/ui/github_auth.rs → docs/NETWORK.md
- `Offline` --implements--> `Transport (main.rs hands the window the real one and the system keychain; tests pass fakes)`  [INFERRED]
  src/ui/test_support.rs → docs/NETWORK.md
- `FakeTransport` --implements--> `Transport (main.rs hands the window the real one and the system keychain; tests pass fakes)`  [INFERRED]
  src/github/http.rs → docs/NETWORK.md
- `UreqTransport` --implements--> `Transport (main.rs hands the window the real one and the system keychain; tests pass fakes)`  [INFERRED]
  src/github/http.rs → docs/NETWORK.md

## Import Cycles
- 1-file cycle: `vendor/alacritty_terminal/src/term/mod.rs -> vendor/alacritty_terminal/src/term/mod.rs`
- 1-file cycle: `vendor/syntect/src/highlighting/theme_load.rs -> vendor/syntect/src/highlighting/theme_load.rs`
- 1-file cycle: `vendor/syntect/src/highlighting/theme_set.rs -> vendor/syntect/src/highlighting/theme_set.rs`
- 1-file cycle: `vendor/syntect/src/parsing/regex.rs -> vendor/syntect/src/parsing/regex.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/grid/storage.rs -> vendor/alacritty_terminal/src/grid/storage.rs`
- 1-file cycle: `vendor/alacritty_terminal/src/term/cell.rs -> vendor/alacritty_terminal/src/term/cell.rs`
- 1-file cycle: `src/ui/home.rs -> src/ui/home.rs`
- 1-file cycle: `src/ui/commit.rs -> src/ui/commit.rs`
- 1-file cycle: `src/ui/settings.rs -> src/ui/settings.rs`
- 1-file cycle: `src/ui/widgets.rs -> src/ui/widgets.rs`
- 1-file cycle: `src/github/http.rs -> src/github/http.rs`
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

## Communities (184 total, 18 thin omitted)

### Community 0 - "Vendored terminal: Term handler"
Cohesion: 0.05
Nodes (8): CSI Ps I moves the cursor forward tabs (0.24.2), damage_cursor_movements(), full_damage(), Term<T>, TermDamage, Full, Partial, TermSize

### Community 1 - "History table tests"
Cohesion: 0.06
Nodes (132): History column widths (independent thousandths of the panel, validated per field), HistoryColumns, .RANGE, lenient_columns(), lenient_per_mille(), a_co_author_is_not_given_the_authors_picture(), a_commit_links_to_the_github_repository_it_was_pushed_to(), a_lit_lane_asks_for_frames_only_while_it_is_visible_and_focused() (+124 more)

### Community 2 - "Whole window tests"
Cohesion: 0.06
Nodes (114): Whole window test (CthulhuApp::new given a disabled AvatarService and an offline GitHubAuth), Window state machine (app_tests.rs, app_tests/commit.rs, app_tests/workers.rs), a_folder_outside_a_repository_shows_its_error_where_it_was_picked(), a_path_that_is_no_folder_on_the_command_line_opens_home_with_the_error(), a_repository_that_lost_its_git_folder_does_not_turn_into_the_one_around_it(), a_running_job_holds_every_screen(), a_save_that_fails_shows_in_settings(), a_switch_shows_where_head_landed_and_what_git_said() (+106 more)

### Community 3 - "Vendored terminal: search tests"
Cohesion: 0.09
Nodes (44): Column, .ALL, Author, Branch, Graph, Hash, Message, a_cell_keeps_the_marks_of_its_character_up_to_a_limit() (+36 more)

### Community 4 - "Repository view tests"
Cohesion: 0.11
Nodes (56): opened(), ListedBranch, a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name(), a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window(), another_commit_starts_at_the_top_of_the_sidebar(), assert_current_row_only_closes(), assert_in_window(), assert_marked_current() (+48 more)

### Community 5 - "Keychain store and errors"
Cohesion: 0.05
Nodes (49): GitHub Auth: optional read-only token in Keychain, Credential Manager or Secret Service, GitHub CLI token import skips non-executable files and looks in ~/.local/bin, a_grandchild_holding_stdout_does_not_pin_the_wait(), a_hung_child_is_killed_after_the_timeout(), a_keychain_failure_keeps_its_reason_in_the_right_sentence(), a_keychain_whose_store_panicked_says_its_worker_stopped(), a_late_save_does_not_overwrite_a_newer_delete(), a_save_does_not_write_when_the_stored_value_cannot_be_read() (+41 more)

### Community 6 - "Settings pages and palette use"
Cohesion: 0.05
Nodes (64): ApiStatus, about_logo(), ABOUT_LOGO, about_page(), about_row(), AboutInfo, account_line(), appearance_page() (+56 more)

### Community 7 - "Git core: errors, repository and staging"
Cohesion: 0.06
Nodes (72): Reading the repository (repo.rs), Repository suites (tests/repo.rs, tests/repo_states.rs), count_commits(), Git, GitError, Broken, Command, InsideGitDir (+64 more)

### Community 8 - "Settings file I/O"
Cohesion: 0.07
Nodes (35): lib crate (src/lib.rs: git/, github/, settings.rs), Settings file: theme, last repository (reopened on launch) and recents, Settings saved by Windows Notepad load (UTF-8 BOM, null recents), Window opens maximized first, then restores saved position, size and maximized state, A history_columns value that is not an object opens with the default widths, Recent and last repositories (at most 10, roots only), a_bad_column_keeps_only_its_own_default(), bad_font_field_keeps_the_theme() (+27 more)

### Community 9 - "Icons and icon buttons"
Cohesion: 0.05
Nodes (57): arrow-down-to-line icon (Lucide v1.49.0, ISC): downward arrow onto a baseline, arrow-left icon (Lucide v1.49.0, ISC): left-pointing back arrow, circle-user-round icon (Lucide v1.49.0, ISC): user head and shoulders inside a circle (avatar), cloud-download icon (Lucide v1.49.0, ISC): cloud with a downward arrow, folder icon (Lucide v1.49.0, ISC): closed file folder, git-commit-horizontal icon (Lucide v1.49.0, ISC): a commit circle on a horizontal line, github icon (Lucide v1.0.0, ISC, older than the other icons' v1.49.0): Octocat head-and-tail outline, house icon (Lucide v1.49.0, ISC): house with a door (Home) (+49 more)

### Community 10 - "Git security tests"
Cohesion: 0.08
Nodes (67): a_filter_that_cannot_be_turned_off_is_refused(), a_finished_git_returns_while_a_grandchild_holds_stdout(), a_huge_rev_parse_output_is_refused_not_used_as_a_root(), a_repository_planted_in_a_clone_refuses_every_write(), assert_child_opens(), assert_did_not_run(), assert_dubious_path_is_quoted(), assert_filter_appended() (+59 more)

### Community 11 - "Home screen"
Cohesion: 0.06
Nodes (69): a_card_name_stops_before_its_remove_button(), a_card_shows_the_branch_the_commit_and_the_upstream(), a_short_window_scrolls_the_brand_to_its_last_banner(), BRANCH_ICON, branch_line(), brand_block(), BRAND_PANEL, card_body() (+61 more)

### Community 12 - "Network and Settings tests"
Cohesion: 0.06
Nodes (70): decode(), relative_time(), relative_times_read_naturally(), a_keychain_that_fails_leaves_the_token_to_be_removed(), a_saved_token_cannot_be_undone_back_into_the_field(), about_puts_the_copyright_opposite_copy_version_info(), about_shows_the_commit_and_a_repository_url_without_a_token(), appearance_and_terminal_offer_different_bundled_faces() (+62 more)

### Community 13 - "Unusual repository states"
Cohesion: 0.09
Nodes (43): Switch the checked-out local branch: git switch --no-guess (Git 2.23+) or verified git checkout, Branch switch and pull work in a partial clone with Git 2.45 or newer, switch_branch(), a_bare_repository_opens_at_its_git_dir(), a_commit_with_an_unusable_date_still_opens(), a_corrupt_head_does_not_open(), a_detached_head_opens_whatever_git_warns(), a_detached_head_opens_when_its_history_is_broken() (+35 more)

### Community 14 - "Graph building and principal branch"
Cohesion: 0.11
Nodes (34): a_checked_main_is_principal_ahead_of_detached_head(), a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author(), a_record_separator_inside_the_subject_stays_in_the_summary(), an_unchecked_checkout_falls_back_to_main_then_master_then_trunk(), choice(), detached_head_is_principal_when_no_default_branch_is_checked(), equal_committer_times_keep_the_earlier_sidebar_row(), every_branch_has_its_own_color_number_and_only_the_principal_paints_the_first() (+26 more)

### Community 15 - "GitHub sign-in (UI)"
Cohesion: 0.09
Nodes (36): GitHub token states (src/ui/github_auth.rs), a_delete_clears_the_keychain_flag_only_when_it_worked(), a_failed_check_says_why(), a_failed_save_says_the_token_is_not_saved_and_keeps_the_flag(), a_saved_token_is_verified_once_against_the_user_endpoint(), a_saved_token_the_keychain_does_not_give_is_unread(), an_unreadable_settings_file_does_not_claim_the_keychain(), Change (+28 more)

### Community 16 - "Git child processes and output"
Cohesion: 0.04
Nodes (82): On Windows a timed-out Git command ends with every program it started, a_dubious_path_outside_cwd_is_not_offered(), a_git_child_never_prompts_on_the_terminal(), a_read_error_is_not_an_empty_success(), abandoned_reader_error(), apple_suffix_is_not_read_as_a_version_component(), apply_child_path(), CappedRead (+74 more)

### Community 17 - "Generated commits for author tests"
Cohesion: 0.12
Nodes (25): arb_bytes(), arb_coauthor_line(), arb_commit(), arb_email_addr(), arb_field_name(), arb_key(), arb_oid(), arb_person() (+17 more)

### Community 18 - "Docs: history and git layer"
Cohesion: 0.11
Nodes (23): Docs map (a change that makes a doc false updates it in the same commit), write-a-test skill, egui_kittest conventions (role and label queries, click_accesskit, step()), proptest conventions (prop_assert!, 64 cases, failures as named rows), Test fixtures (hermetic repositories, git 2.15 floor, planted scripts), Uncommon glyph coverage (every bundled face draws every screen), Co-authored-by trailer parsing (matched like VS Code), Git layer (src/git/) (+15 more)

### Community 19 - "Vendored terminal: modes and handler"
Cohesion: 0.06
Nodes (34): block_selection_works(), clear_saved_lines(), clearing_scrollback_resets_display_offset(), clearing_scrollback_sets_vi_cursor_into_viewport(), clearing_viewport_keeps_history_position(), clearing_viewport_with_vi_mode_keeps_history_position(), Config, damage_public_usage() (+26 more)

### Community 20 - "Repository read integration tests"
Cohesion: 0.11
Nodes (44): commit_hover(), commit_tags(), file_diff(), latest_commit(), SHORT_OID_LEN, pull_ff_only(), a_branch_whose_name_or_hash_is_also_a_tag_head_or_file_still_opens(), a_commit_is_on_a_remote_once_one_of_its_branches_reaches_it() (+36 more)

### Community 21 - "App state and repository opening"
Cohesion: 0.11
Nodes (11): Add a setting procedure, How a repository opens, Workers (a thread, a channel and a repaint per job), FontService, CthulhuApp, Stopped, load(), OpenResult (+3 more)

### Community 22 - "HTTP transport and limits"
Cohesion: 0.07
Nodes (40): a_body_over_the_cap_is_an_error_not_a_truncation(), a_read_error_is_not_a_short_body(), a_redirect_chain_sends_the_token_only_to_the_api(), a_ureq_error_keeps_its_class_when_the_body_reader_wraps_it(), ALLOWED, allowed_host(), ALLOWED_HOSTS, API_HOST (+32 more)

### Community 23 - "Release notes 0.0.1-0.0.8"
Cohesion: 0.12
Nodes (31): Cthulhu Git 0.0.1 release notes, Git 2.15 or newer required (never bundled), Linux packages need glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40), App icon in the Dock, Finder, Windows taskbar/Explorer and Linux menus, Release downloads: universal macOS dmg, Windows x86-64 zip, Linux AppImage, .deb, .rpm, .tar.gz with checksums.txt, Shows repository name, root folder and branch (no commits, detached HEAD), safe.directory hint: shows the git config command to trust another user's repository, Unsigned macOS app (Open Anyway, or xattr -dr com.apple.quarantine) (+23 more)

### Community 24 - "Diff viewer: setup and keys"
Cohesion: 0.08
Nodes (16): a_file_opens_with_no_word_shaded(), CHANGED_WORD_ALPHA, close_on_escape(), COLORS_STOPPED, Compared, compared_view(), editor_theme(), FIRST_PART (+8 more)

### Community 25 - "Terminal prompt and colors"
Cohesion: 0.05
Nodes (42): alacritty_terminfo_installed(), alacritty_window_vars(), ansi_color(), BUTTONS, cell_holds_prompt(), close_all(), DETAIL_MIN_HEIGHT, dim() (+34 more)

### Community 26 - "Window state tests"
Cohesion: 0.09
Nodes (41): apply_refresh(), JobError, Git, loaded_settings(), Refreshed, selected_tips(), SyncOutcome, a_change_that_was_not_saved_goes_in_with_the_next_save() (+33 more)

### Community 27 - "Vendored terminal: Unix PTY"
Cohesion: 0.06
Nodes (16): -q passed to login on macOS when ~/.hushlogin is present, default_shell_command(), from_fd(), get_pw_entry(), die!, new(), Passwd, Pty (+8 more)

### Community 28 - "Avatar images and initials"
Cohesion: 0.08
Nodes (17): a_person_keeps_one_color_and_people_spread_over_the_lanes(), initials(), initials_color(), initials_use_the_first_and_last_words(), Lookup, LOOKUPS, MAX_DECODE_BYTES, MAX_SIDE (+9 more)

### Community 29 - "Vendored terminal: regex search"
Cohesion: 0.09
Nodes (15): screen_cells(), Indexed, Direction, Left, Right, Point, Point<L, C>, point_to_viewport() (+7 more)

### Community 30 - "Vendored terminal: row storage"
Cohesion: 0.09
Nodes (18): char, filled_row(), grow_after_zero(), grow_before_zero(), indexing(), indexing_above_inner_len(), initialize(), MAX_CACHE_SIZE (+10 more)

### Community 31 - "Syntax definitions: MIT"
Cohesion: 0.08
Nodes (50): Ada syntax, AsciiDoc syntax, AWK syntax, Bundled syntaxes, CFML syntax, CMake syntax, cmd-help syntax, CoffeeScript syntax (+42 more)

### Community 32 - "Repository view"
Cohesion: 0.09
Nodes (50): Palette (named color roles), RepoContext, AvatarService, Job, upstream_line(), branch_chips(), tag_chips(), OpenedRepo (+42 more)

### Community 33 - "Terminal interaction tests"
Cohesion: 0.11
Nodes (32): a_drag_selects_from_the_side_it_starts_on(), asked(), check_sent(), click(), click_in_a_row(), clicks_in_a_row_select_a_word_or_a_line(), copied(), drag() (+24 more)

### Community 34 - "History table: rows, columns and labels"
Cohesion: 0.04
Nodes (92): Visible ring on the focused control; history wheel and branch lighting fixes, MAX_TIPS, a_column_dragged_to_its_minimum_stores_the_smallest_share(), a_lit_branch_shows_on_a_row_by_its_dot_or_a_line(), a_narrow_panel_scrolls_instead_of_squeezing(), author_cell(), AUTHOR_MIN, AVATAR (+84 more)

### Community 35 - "Commit hover card"
Cohesion: 0.08
Nodes (35): a_co_authors_row_stays_inside_the_card(), a_date_git_cannot_read_is_said_to_be_unknown(), a_plain_address_opens_mail_and_any_other_stays_text(), AUTHOR_AVATAR, avatar(), CachedCommit, card(), CARD_WIDTH (+27 more)

### Community 36 - "Shared egui widgets"
Cohesion: 0.07
Nodes (23): FOLDER_BUSY, WINDOW_SIZE, a_centered_column_has_the_same_room_on_each_side(), ACTION_BUTTON, bar_frame(), centered_column(), clipboard_toast_id(), CLIPBOARD_TOAST_LIFT (+15 more)

### Community 37 - "Vendored terminal: Windows blocking I/O"
Cohesion: 0.07
Nodes (8): spawn_named(), Interest, Registration, ThreadWaker, UnblockedReader, UnblockedReader<R>, UnblockedWriter, UnblockedWriter<W>

### Community 38 - "Vendored terminal: vi motions"
Cohesion: 0.11
Nodes (51): EventListener, VoidListener, accurate_size_hint(), cell(), grow_reflow(), grow_reflow_disabled(), grow_reflow_multiline(), scroll_down() (+43 more)

### Community 39 - "Vendored terminal: cells"
Cohesion: 0.07
Nodes (13): Cell, CellExtra, grid::Row<Cell>, Hyperlink, HYPERLINK_ID_SUFFIX, HyperlinkInner, line_length_works(), line_length_works_with_wrapline() (+5 more)

### Community 40 - "Commit window: state and files"
Cohesion: 0.18
Nodes (7): change_pane(), find(), header(), notices(), show(), WorkDiffs, WorkTree

### Community 41 - "Git fixtures and commit tests"
Cohesion: 0.09
Nodes (44): literal(), COMMIT_TIMEOUT, WRITE_TIMEOUT, a_status_record_cut_short_is_refused(), Change, EVERYTHING, is_record(), MAX_PATH_BYTES (+36 more)

### Community 42 - "Vendored syntect: highlighter"
Cohesion: 0.08
Nodes (31): can_find_regions(), can_find_regions_with_trailing_newline(), can_highlight_file(), can_highlight_lines(), can_start_again_from_previous_state(), HighlightFile, HighlightFile<'a>, HighlightLines (+23 more)

### Community 43 - "Diff parsing"
Cohesion: 0.10
Nodes (33): a_long_diff_line_is_cut(), a_long_diff_says_so(), a_patch_with_the_whole_file_gives_both_sides(), an_excerpt_says_where_each_stretch_is(), excerpt(), EXCLUDE, FEW_LINES, Notice (+25 more)

### Community 44 - "Vendored terminal: ConPTY"
Cohesion: 0.05
Nodes (20): info icon (Lucide v1.49.0, ISC): letter i inside a circle, Options, Shell, add_windows_env_key_value_to_block(), ClosePseudoConsoleFn, Conpty, ConptyApi, convert_custom_env() (+12 more)

### Community 45 - "Git discovery"
Cohesion: 0.07
Nodes (42): Finding Git (discover.rs), Known install locations per platform (Xcode stub skipped), Git discovery: CTHULHU_GIT, then PATH, then per-platform install locations, 'Git did not answer' when git --version takes too long; a Git that does not run is named with its error, Finding git suite (tests/discover.rs, src/git/discover.rs), inputs, a_relative_override_is_anchored_to_the_process_directory(), a_version_probe_that_times_out_is_not_a_missing_git() (+34 more)

### Community 46 - "GitHub API client and errors"
Cohesion: 0.10
Nodes (38): src/github/ module map (remote, avatar_url, http, client, resolver, token), a_rate_limit_or_server_error_is_retried_and_a_404_is_not(), ApiError, Forbidden, Http, Malformed, NotFound, RateLimited (+30 more)

### Community 47 - "Release notes 0.0.9"
Cohesion: 0.07
Nodes (16): Co-authored-by trailers shown in the Author column (+N for more), Cthulhu Git 0.0.9 release notes, A disabled button says why on hover, Clear errors for an unreadable .git folder and for opening a .git folder itself, A folder that fails to open leaves the open repository on screen with the error, Window appears within a second, showing Home while a slow last repository opens, Fetch works with slash-named remotes; branches named like tags or HEAD open, Lit branch glow animates only while its lane is on screen and the window is in front (+8 more)

### Community 48 - "Vendored terminal: Windows child exit"
Cohesion: 0.08
Nodes (5): child_exit_callback(), ChildExitSender, ChildExitWatcher, event_is_emitted_when_child_exits(), Interest

### Community 49 - "Settings file tests"
Cohesion: 0.14
Nodes (19): a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is(), a_directory_at_the_settings_path_is_an_error(), a_null_recent_list_loads_empty(), a_read_only_folder_is_a_write_error(), a_save_replaces_what_it_finds_without_writing_through_it(), a_utf8_bom_before_the_json_still_loads(), assert_parse(), assert_read_or_write() (+11 more)

### Community 50 - "Vendored syntect: syntax set"
Cohesion: 0.08
Nodes (29): Metadata, ContextId, SyntaxDefinition, assert_ops_contain(), assert_prototype_only_on(), can_add_more_syntaxes_with_builder(), can_clone(), can_find_unlinked_contexts() (+21 more)

### Community 51 - "Vendored terminal: Windows PTY"
Cohesion: 0.10
Nodes (12): ChildEvent, EventedPty, EventedReadWrite, setup_env(), terminfo_exists(), PipeEnd, Reader, Writer (+4 more)

### Community 52 - "Avatar lookup tests"
Cohesion: 0.13
Nodes (15): a_disabled_service_never_queues_work(), a_lookup_ends_with_a_picture_a_miss_or_a_retry(), a_new_token_forgets_only_what_it_may_change(), Entry, Missing, Pending, Ready, Retry (+7 more)

### Community 53 - "Changes window"
Cohesion: 0.11
Nodes (18): Changes list shows each file's name first, then its folder; renames read 'new name (was old path)', a_file_opens_at_its_first_line(), a_long_file_list_lays_out_only_the_rows_in_view(), Changes, diff_pane(), DiffCache, file_counts(), file_list() (+10 more)

### Community 54 - "Vendored terminal: event loop messages"
Cohesion: 0.06
Nodes (19): EventLoop, EventLoopSender, EventLoopSendError, Io, Send, MAX_LOCKED_READ, Msg, Input (+11 more)

### Community 55 - "GitHub remotes and commit accounts"
Cohesion: 0.19
Nodes (16): Commit card on hover: avatar, author, dates, co-authors, message, branches, short stat, hash, Open on GitHub, Commit card opens only from the Author column, builds_links(), github_authority(), github_remotes(), GitHubRemote, GitHubRepo, is_github_host() (+8 more)

### Community 56 - "Reaping hung processes"
Cohesion: 0.12
Nodes (20): descendant_pids(), group_leader(), is_descendant(), kill_descendants(), kill_group(), kill_group_of(), killing_the_group_after_the_leader_has_exited_stops_what_is_left(), MAX_PPID_STEPS (+12 more)

### Community 57 - "Commit window: modal and tests"
Cohesion: 0.14
Nodes (19): a_box_answers_before_git_does(), a_huge_change_lists_its_first_files(), box_named(), changes(), checked(), coloring_stops_when_no_change_is_left(), commit_says_what_it_waits_for(), escape_waits_for_the_commit_to_end() (+11 more)

### Community 58 - "Avatar resolution tests"
Cohesion: 0.12
Nodes (39): Author avatars from GitHub and Gravatar, cached, initials as fallback, A slow picture tries the next URL instead of being remembered as missing, Avatars asked again after a rate limit, server error or dropped connection; rate-limit wait capped at a day, api_avatars_get_the_size_parameter(), sized(), auth_value(), a_commit_lookup_settles_the_person_unless_it_failed_for_now(), a_listing_that_fails_for_now_is_tried_again_for_the_next_person() (+31 more)

### Community 59 - "Window commands and repository reads"
Cohesion: 0.06
Nodes (27): Folder button on the repository and Settings bars opens the system dialog, FolderPicker, EXIT_WAIT, GlanceResult, HISTORY_LIMIT, left_behind(), now_unix(), Opening (+19 more)

### Community 60 - "Security invariants and running git"
Cohesion: 0.14
Nodes (21): Work tree reads turn off every filter.* and stay out of submodules, Inherited GIT_* variables scrubbed (except SSH and askpass), Timed-out git killed with its process group, descendants or Job Object, Hardened git prefix (repository config never runs code on a read), Reads allowed no protocol (empty GIT_ALLOW_PROTOCOL, GIT_NO_LAZY_FETCH), Staging, commit, fetch, pull and switch refuse a repository without a .git, Security invariants, Settings file never corrupted, overwritten after a failed load, or written through a symlink (+13 more)

### Community 61 - "Interface fonts"
Cohesion: 0.15
Nodes (19): Font id resolution (settings id to face; unknown falls back to Ubuntu or Meslo LGS NF), BUILTIN_TERMINAL_ID, DEFAULT_TERMINAL_ID, DEFAULT_UI_ID, definitions(), every_face_pair_builds_both_chains_without_clobbering_the_other(), face_by_id(), faces_are_measured_only_once_egui_has_loaded_them() (+11 more)

### Community 62 - "User shell selection"
Cohesion: 0.06
Nodes (41): bare_shell(), begin_shell(), Bridge, chosen_unix_shell(), Closer, conpty_program(), ensure_cwd(), env_name_is_safe() (+33 more)

### Community 63 - "Git discovery tests"
Cohesion: 0.18
Nodes (28): discover_with(), become_setsid_sleeper(), a_git_that_does_not_run_is_named(), a_git_whose_stderr_a_setsid_helper_holds_returns_its_output_if_it_succeeded(), a_relative_override_runs_the_git_in_the_start_directory(), a_silent_git_on_path_is_skipped_for_the_next_one(), a_timed_out_version_probe_stops_its_setsid_grandchild(), an_override_without_a_usable_version_is_rejected() (+20 more)

### Community 64 - "Terminal shell process tests"
Cohesion: 0.15
Nodes (17): a_shell_takes_a_new_size(), close_all_stops_the_shell_before_it_returns(), closing_an_exited_shell_spares_the_process_that_took_its_pid(), dropped_shell_kills_a_job_that_left_the_session(), plain_sh_in_temp(), process_is_running(), screen_text(), service_adopts_the_shell_and_notices_its_exit() (+9 more)

### Community 65 - "Font licenses: SIL Open Font License"
Cohesion: 0.15
Nodes (19): assets/fonts/aspekta/OFL.txt (font licence notice), Aspekta font (Reserved Font Name "Aspekta"), Ivo Dolenc (Aspekta copyright holder, 2025), assets/fonts/departure-mono/OFL.txt (font licence notice), Helena Zhang (copyright holder, 2022–2024), assets/fonts/ibm-plex-sans/OFL.txt (font licence notice), IBM Corp. (Plex copyright holder, 2017), IBM Plex font (Reserved Font Name "Plex") (+11 more)

### Community 66 - "Themes and palette"
Cohesion: 0.15
Nodes (19): CI commands (fmt, clippy, test, deny, shear) on Linux, macOS and Windows, One theme, no theme picker, THEMES.md (theme logic map), Add a theme procedure, Add a color role procedure, Theme resolution (settings id to palette to egui Visuals), THEME, apply() (+11 more)

### Community 67 - "Branches and upstreams"
Cohesion: 0.16
Nodes (26): Branch, branches(), classify_upstream(), committer_time_is_unix_seconds_or_absent(), counts_are_unsigned_integers(), current_branch_is_first_and_unborn_is_inserted(), detached_head_marks_no_branch_current(), empty_output_is_no_branches() (+18 more)

### Community 68 - "Vendored terminal: selection"
Cohesion: 0.14
Nodes (26): Side, across_adjacent_lines_upward_final_cell_exclusive(), Anchor, between_adjacent_cells_left_to_right(), between_adjacent_cells_right_to_left(), block_is_empty(), block_selection(), line_selection() (+18 more)

### Community 69 - "Repository view fixtures"
Cohesion: 0.09
Nodes (19): bar_buttons(), commit(), drive_settings(), FixtureCommit, graph_tips(), label_values(), linear_graph(), node_is_under() (+11 more)

### Community 70 - "Docs: limits and staging"
Cohesion: 0.08
Nodes (29): Commit command (commit --cleanup=whitespace --message), Index snapshot and restore (write-tree, then reset -q <tree> of the touched paths), Every path passed as a :(literal) pathspec, What is not committed (stage.rs), Commit window lists the first 5,000 changed files, Conflicts are resolved in a terminal, GIF avatars not decoded (only PNG and JPEG), Leaving the commit window puts back what was staged before (+21 more)

### Community 71 - "Release workflow: steps"
Cohesion: 0.09
Nodes (28): Semantic Versioning tags (annotated vMAJOR.MINOR.PATCH matching Cargo.toml), steps, ACTIONLINT_VERSION, GPG_PASSPHRASE, GPG_PRIVATE_KEY, PACKAGES_PUSH_TOKEN, TAG, verify (+20 more)

### Community 72 - "Commit detail and log parsing"
Cohesion: 0.12
Nodes (34): parse_graph_record(), a_long_message_is_cut_on_a_character(), a_unit_separator_inside_the_author_name_stays_in_the_name(), commit_detail_keeps_a_nul_inside_the_message(), commit_detail_lists_co_authors_without_the_author(), CommitDetail, cut_message(), DETAIL_FORMAT (+26 more)

### Community 73 - "Release workflow: jobs"
Cohesion: 0.08
Nodes (26): needs, uses, environment, name, needs, permissions, runs-on, timeout-minutes (+18 more)

### Community 74 - "Vendored syntect: parse state and regexes"
Cohesion: 0.05
Nodes (32): ParsingError, BadMatchIndex, MissingContext, MissingMainContext, UnresolvedContextReference, RegexMatch, SearchCache, StateLevel (+24 more)

### Community 75 - "Vendored syntect: YAML syntax loading"
Cohesion: 0.07
Nodes (37): ScopeRepository, Context, MatchIter<'a>, can_get_valid_captures_from_nested_regex(), can_get_valid_captures_from_regex(), can_get_valid_captures_from_regex2(), can_parse(), can_parse_embed_as_with_prototypes() (+29 more)

### Community 76 - "build.rs script"
Cohesion: 0.15
Nodes (19): embed_source_revision(), embed_windows_resources(), git_executable(), git_line(), GIT_PROGRAM, ICON_SVG, load_svg(), main() (+11 more)

### Community 77 - "Fetch, pull and switch"
Cohesion: 0.11
Nodes (21): Fetch the upstream and fast-forward-only Pull next to the current branch, a_unicode_space_git_accepts_is_a_legal_branch_name(), assert_switch_args(), branch_name_is_switchable(), checkout_args_end_the_options_before_the_branch(), checkout_args_reject_dotdot_newline_and_check_ref_format(), config_values(), fetch() (+13 more)

### Community 78 - "Build workflow package jobs"
Cohesion: 0.06
Nodes (42): Linux glibc 2.39 baseline (Ubuntu 24.04 runner), env, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, MACOSX_DEPLOYMENT_TARGET, RESVG_VERSION, TARGET, jobs (+34 more)

### Community 79 - "Rust skill: style and panics"
Cohesion: 0.11
Nodes (3): Google Rust Style Guide (digest), rust-best-practices skill, Documentation sections (# Examples, # Errors, # Panics, # Safety)

### Community 80 - "Release process and notes 0.0.10"
Cohesion: 0.13
Nodes (17): HOW-TO-CHANGELOG.md (release notes and publishing), Release checklist (PR, CI, merge, tag, watch), Recovering from a failed Release workflow, Keep a Changelog sections (Added, Changed, Deprecated, Removed, Fixed, Security), Release assets (dmg, setup.exe, zip, AppImage, deb, rpm, tar.gz, checksums.txt), Release notes files (docs/release-notes/<tag>.md), Signed APT and RPM indexes and Homebrew Cask updated by the same tag, Release notes template (+9 more)

### Community 81 - "Graph lane painting"
Cohesion: 0.15
Nodes (17): add_crest_disc(), add_crest_segment(), add_glow_disc(), add_glow_segment(), add_rings(), chip_fill(), crest_color(), crest_lobe() (+9 more)

### Community 82 - "Proptest strategies"
Cohesion: 0.33
Nodes (4): arb_stderr(), arb_text(), arb_version_input(), proptest_config()

### Community 83 - "Vendored terminal: PTY event loop"
Cohesion: 0.17
Nodes (4): EventLoop<T, U>, PeekableReceiver<T>, State, Writing

### Community 84 - "AGENTS.md rules"
Cohesion: 0.11
Nodes (14): AGENTS.md (project instructions), BeautifulRust 1.6.0 skills (rust-best-practices, rust-review, rust-port), bin crate (src/main.rs, src/ui/), Git 2.15 declared minimum (init + symbolic-ref, checkout), Repository skills (.agents/skills/: write-a-test, check-other-targets, rust-*), Test rules, CLAUDE.md (imports AGENTS.md), Branch switch (switch --no-guess, checkout before 2.23, no --force) (+6 more)

### Community 86 - "Terminal widget"
Cohesion: 0.15
Nodes (20): the_shell_preview_fits_the_prompt_block_and_keeps_the_pointer(), adopt_starting(), begin_test_shell(), clamp_fraction(), drag_split(), exited_prompt(), focus_id(), leave_direction() (+12 more)

### Community 87 - "Terminal keyboard input"
Cohesion: 0.12
Nodes (26): alt_letter_key(), apply_key(), Clipboard, Copy, clipboard_key(), Paste, consumes(), control_code() (+18 more)

### Community 88 - "Vendored syntect: scopes"
Cohesion: 0.06
Nodes (18): ATOM_LEN_BITS, BasicScopeStackOp, Pop, Push, ClearAmount, All, TopN, lock_global_scope_repo() (+10 more)

### Community 89 - "History graph rows"
Cohesion: 0.15
Nodes (27): a_merge_opens_a_lane_and_shifts_the_ones_to_its_right(), a_parent_cycle_is_laid_out_once(), a_parent_outside_the_list_does_not_leave_a_dangling_lane(), commit(), commit_colors(), connected(), GraphCommit, GraphRow (+19 more)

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
Cohesion: 0.11
Nodes (22): CTHULHU_GIT override, Application icon (assets/icon.svg), embed-resource, Linux hicolor PNG icons (16 to 512 px), assets/icon-macos.svg to AppIcon.icns, resvg, Packaging limits (unsigned Windows and Mac downloads, Linux x86-64 glibc 2.39, no Flatpak), Windows paths over 260 characters refused (+14 more)

### Community 95 - "Avatar URLs"
Cohesion: 0.22
Nodes (14): Avatar requests (avatars.githubusercontent.com, github.com, gravatar.com), Avatars, links and Settings pages without network (network_tests.rs), AVATAR_PX, cursor_agent_is_a_known_account(), direct_avatar_url(), github_user_avatar(), gravatar_hashes_the_normalized_address(), gravatar_url() (+6 more)

### Community 96 - "Vendored syntect: font style flags"
Cohesion: 0.05
Nodes (4): FontStyle, .BOLD, .ITALIC, .UNDERLINE

### Community 97 - "Shared read cache"
Cohesion: 0.20
Nodes (11): a_failed_read_is_asked_again_after_a_good_sync_or_a_while(), a_refresh_asks_again_and_shows_the_old_answer_meanwhile(), Cached, Failed, Ready, Reads, Reads<K, V, W, LIMIT>, State (+3 more)

### Community 98 - "Avatar disk cache"
Cohesion: 0.21
Nodes (13): a_miss_counts_for_the_token_it_was_read_under(), avatar_cache_does_not_follow_temp_symlink(), Cached, Image, Miss, Unknown, DiskCache, fresh() (+5 more)

### Community 100 - "Vendored syntect: theme set and errors"
Cohesion: 0.06
Nodes (30): read_plist(), SettingsError, Plist, ParseThemeError, ColorShemeScopeIsNotObject, ColorShemeSettingsIsNotObject, DuplicateSettings, IncorrectColor (+22 more)

### Community 101 - "Vendored terminal: grid"
Cohesion: 0.04
Nodes (16): Charsets, Cursor, Grid, Grid<G>, Grid<T>, GridCell, GridIterator, Scroll (+8 more)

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
Cohesion: 0.23
Nodes (9): assert_child_ok(), a_git_child_keeps_what_the_user_set_and_fills_in_the_rest(), a_git_that_cannot_start_is_not_blamed_on_the_folder(), a_hung_git_is_killed_with_its_children_after_the_timeout(), a_job_git_leaves_in_the_background_is_not_stopped(), child_records_the_git_environment(), fake_git(), missing_workdir_is_not_a_spawn_error() (+1 more)

### Community 107 - "Vendored terminal: colors and cursor"
Cohesion: 0.12
Nodes (5): Colors, COUNT, RenderableContent, RenderableContent<'a>, RenderableCursor

### Community 108 - "Vendored syntect: HTML output"
Cohesion: 0.09
Nodes (36): Escape, Theme, append_highlighted_html_for_styled_line(), ClassedHTMLGenerator, ClassedHTMLGenerator<'a>, ClassStyle, Spaced, SpacedPrefixed (+28 more)

### Community 109 - "Vendored terminal: grid dimensions"
Cohesion: 0.13
Nodes (5): BidirectionalIterator, Dimensions, GridIterator<'a, T>, GridIterator<'_, T>, (usize, usize)

### Community 110 - "Vendored terminal: line damage tracking"
Cohesion: 0.18
Nodes (4): LineDamageBounds, TermDamageIterator, TermDamageIterator<'a>, TermDamageState

### Community 111 - "Syntax definitions: Apache 2.0"
Cohesion: 0.19
Nodes (14): Apache License 2.0, Caddy syntax, Crystal syntax, Idris2 syntax, Jsonnet syntax, lean4-unicode-input, lean4-unicode-input-component, Lean syntax (+6 more)

### Community 112 - "Git discovery inputs and fake launcher"
Cohesion: 0.39
Nodes (4): answer_version(), main(), read_sidecar(), sidecar()

### Community 113 - "Home screenshot"
Cohesion: 0.16
Nodes (14): Card Close Button, Cthulhu App Icon, Current Branch Label, Dark Theme with Teal Accent, Detached HEAD State, Home Screen Screenshot, Last Commit Summary (subject and date), No Commits Yet State (+6 more)

### Community 114 - "Fake git fixtures"
Cohesion: 0.22
Nodes (11): retention-days, default, description, required, type, compiled_launcher(), install_launcher(), plant_script() (+3 more)

### Community 115 - "Diff viewer tests"
Cohesion: 0.13
Nodes (22): FileView, Excerpt, Texts, a_change_shown_again_gets_the_rest_of_its_colors(), a_link_in_a_file_does_not_open(), a_worker_that_panics_leaves_the_text_and_says_so(), colored(), colors_land_on_a_text_that_is_being_read() (+14 more)

### Community 116 - "Terminal painting and shell session"
Cohesion: 0.09
Nodes (35): bracketed(), button_code(), cell_rect(), CellHit, clamp_cell_px(), copy_selection(), handle_pointer(), hit_at() (+27 more)

### Community 117 - "Vendored terminal: changelog"
Cohesion: 0.24
Nodes (10): alacritty_terminal changelog, alacritty_terminal 0.26.0 (version vendored here), Options::hold replaced with Options::drain_on_exit (0.25.0), escape_args field on tty::Options (Windows argument escaping), ChildEvent::Exited and Event::ChildExit contain ExitStatus (breaking), 0.24.1: shell RCs not sourced on macOS; fixes to search, activation variables, PTY descriptors and ConPTY, tty::unix::from_fd() creates a TTY from pre-opened PTY descriptors (0.24.0), Term is not focused by default (0.24.0, breaking) (+2 more)

### Community 118 - "Application icon"
Cohesion: 0.19
Nodes (13): Cthulhu Git app icon (512x512 SVG): the face of Cthulhu under water, with a beard of tentacles that branch and merge like a git graph, in a rounded-square frame, Tentacle beard: outer and inner tentacles on each side, each with its branch, and the central main and feature tentacles that branch and merge, Commit dots: 23 orange (#f05032) circles with a light highlight, placed along the tentacles, at their forks and joins, and at their tips, Cthulhu Git mark: green Cthulhu face with thick dark outlines (head, tentacle beard, glowing eyes, brows and commit dots) over a drop shadow, Eyes: slanted glowing eyes, orange (#f05032 glow) to pale yellow at the core, under heavy frowning brows, Foreground water: translucent haze, bubbles and a faint wave line drawn over the monster, Git branches and merges as a beard: the commit graph the tentacles draw, with main, feature and a second merge from the left, Head: domed green skull with symmetric dark wrinkles, light highlights, spots on both sides and dark eye sockets (+5 more)

### Community 119 - "Advisories workflow"
Cohesion: 0.08
Nodes (24): serde_json 1.0.157 closes RUSTSEC-2026-0649, -0650 and -0659, name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group (+16 more)

### Community 120 - "Avatar test network"
Cohesion: 0.17
Nodes (8): lock(), Net, Reply, LimitEnded, NoAccount, Picture, Status, TimedOut

### Community 121 - "Dependabot configuration"
Cohesion: 0.11
Nodes (18): patterns, default-days, patterns, actions, diff-viewer, patches, dependency-name, update-types (+10 more)

### Community 122 - "Vendored syntect: syntax metadata"
Cohesion: 0.11
Nodes (16): append_vars(), Dict, indent_rust(), KEYS_WE_USE, load_groups(), load_raw(), load_shell_vars(), LoadMetadata (+8 more)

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

### Community 127 - "Vendored syntect: styles and scope selectors"
Cohesion: 0.06
Nodes (30): Highlighter<'a>, HighlightIterator<'_, 'b>, RangedHighlightIterator<'_, 'b>, ScoredStyle, update_scored(), ScopeSelector, ScopeSelectors, selectors_work() (+22 more)

### Community 128 - "Shared test fixtures"
Cohesion: 0.13
Nodes (16): assert_recorded_pid_is_dead(), hermetic_git(), init_main(), KEPT_GIT_VARS, process_is_alive(), run_isolated(), scratch(), SETSID_PIDFILE_VAR (+8 more)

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
Cohesion: 0.33
Nodes (9): fold_as_recorded(), fold_co_authors_email_case_name_alias_and_empty_name(), author_and_co_authors(), email_key(), fold_with_recorded(), folding_a_million_author_aliases_keeps_every_email(), parse_co_authors(), parse_name_and_email() (+1 more)

### Community 133 - "Kept git executable"
Cohesion: 0.30
Nodes (6): a_git_is_searched_again_only_when_its_file_changed_or_none_was_found(), file_stamp(), FileStamp, Git, Kept, supported()

### Community 136 - "Syntax definitions: BSD 2-Clause"
Cohesion: 0.40
Nodes (5): Apache syntax, BSD 2-Clause License, COBOL syntax, Org mode syntax, zenburn theme

### Community 137 - "Commit files and hover data"
Cohesion: 0.28
Nodes (7): GraphBranch, tip_labels(), CommitFile, CommitHover, CommitStats, stats_from_files(), CommitBody

### Community 138 - "Vendored syntect: changelog"
Cohesion: 0.07
Nodes (28): Changelog, [Version 1.3.0](https://github.com/trishume/syntect/tree/v1.3.0) (2017-04-05), [Version 1.4.0](https://github.com/trishume/syntect/compare/v1.3.0...v1.4.0) (2017-05-25), [Version 1.5.0](https://github.com/trishume/syntect/compare/v1.4.0...v1.5.0) (2017-05-31), [Version 1.6.0](https://github.com/trishume/syntect/compare/v1.5.0...v1.6.0) (2017-06-21), [Version 1.7.0](https://github.com/trishume/syntect/compare/v1.6.0...v1.7.0) (2017-06-30), [Version 1.7.2](https://github.com/trishume/syntect/compare/v1.7.0...v1.7.2) (2017-09-05), [Version 1.7.3](https://github.com/trishume/syntect/compare/v1.7.2...v1.7.3) (2017-09-15) (+20 more)

### Community 139 - "Avatar test hosts"
Cohesion: 0.22
Nodes (8): Host, host(), Api, ApiWithToken, Avatar, Gravatar, png(), the_oldest_picture_leaves_the_gpu_past_the_cap()

### Community 140 - "Docs: terminal limits"
Cohesion: 0.29
Nodes (7): macOS terminal does not sweep the shell's session, Terminal input limits (no input method, middle-click pastes only its own selection), On macOS closing the terminal no longer hangs while the shell is still writing, Terminal selects a word on two clicks and a line on three; middle button pastes on Linux, Terminal tests (src/ui/terminal_tests.rs), Terminal (PTY from alacritty_terminal), Reload

### Community 141 - "Docs: diff viewer"
Cohesion: 0.43
Nodes (7): Excerpt with three lines of context for a file past the limits, Reading one file's change (diff.rs): two whole texts from one patch, Diff caps (50,000 lines, 8 MiB of patch, 16 KiB a line, half a second of coloring), Diff viewer tests (src/ui/diff_view.rs), Diff colors (diff_added and diff_removed roles, rustext-syntax code scheme), Diff viewer shared by View changes and the commit window (diff_view.rs), rustext-egui (DiffEditor)

### Community 142 - "Settings pages"
Cohesion: 0.29
Nodes (7): Page, About, Appearance, GitHubAuth, History, Terminal, PAGES

### Community 144 - "Vendored terminal: events"
Cohesion: 0.09
Nodes (16): Event, Bell, ClipboardLoad, ClipboardStore, ColorRequest, CursorBlinkingChange, Exit, MouseCursorDirty (+8 more)

### Community 145 - "zizmor configuration"
Cohesion: 0.50
Nodes (3): rules, self-repository, disable

### Community 152 - "Graph lanes"
Cohesion: 0.50
Nodes (6): BottomLane, kept_parents(), Lane, lane_waiting_for(), layout_row(), occupy()

### Community 154 - "Background tasks"
Cohesion: 0.15
Nodes (7): History graph loads on a worker ('Opening history…') so bars are ready first, a_worker_that_panics_stops_and_wakes_the_window(), each_part_wakes_the_window_until_the_task_is_dropped(), Stopped, Task<T>, Wake, Wake<T>

### Community 155 - "Git discovery inputs"
Cohesion: 0.33
Nodes (4): DiscoverInputs, from_env_skips_usr_bin_git_only_on_macos(), path_skips_from_env(), inputs()

### Community 156 - "Docs: settings and start-up"
Cohesion: 0.14
Nodes (16): SETTINGS.md (settings logic map), eframe app.ron (window position, zoom, layout memory), Settings fields table, Per-OS settings.json location (directories::ProjectDirs), ui_font and terminal_font ids, CthulhuApp::font_preview (32-row preview shell on the Terminal page), GitHub token in the system keychain (keyring crate, one worker thread), Startup load and startup folder choice (command line, last repository, Home) (+8 more)

### Community 157 - "Vendored syntect: theme settings parsing"
Cohesion: 0.18
Nodes (10): ParseSettings, Color, FontStyle, IncorrectFontStyle, ScopeSelectorIsNotString, StyleModifier, Theme, ThemeItem (+2 more)

### Community 158 - "Git watch: window side"
Cohesion: 0.19
Nodes (9): a_burst_is_read_once_when_it_stops_or_every_second(), Burst, Due, In, Now, LONGEST, QUIET, Unread (+1 more)

### Community 159 - "Git watch tests"
Cohesion: 0.11
Nodes (14): GitFolders, Moved, Index, Refs, Watch, a_git_folder_elsewhere_is_found(), a_link_in_the_refs_is_not_followed(), a_linked_worktree_reports_its_own_index_and_the_shared_refs() (+6 more)

### Community 160 - "main.rs: launch and arguments"
Cohesion: 0.15
Nodes (12): Launch arguments starting with '-' (Finder's -psn_…) ignored, Avatar cache (.img kept 7 days, .miss kept 1 day), a_folder_argument_becomes_absolute_and_a_flag_opens_nothing(), ALLOCATOR, avatar_cache_dir(), main(), startup_folder(), the_version_flag_is_exact() (+4 more)

### Community 162 - "Diff viewer: coloring"
Cohesion: 0.22
Nodes (7): a_worker_nobody_waits_for_stops(), color(), Colors, End, Done, Stopped, Part

### Community 163 - "Vendored syntect: README"
Cohesion: 0.13
Nodes (14): Caching, Example Code, Examples Available, Feature Flags, Features/Goals, Getting Started, Important Links, License and Acknowledgements (+6 more)

### Community 164 - "Terminal cell marks"
Cohesion: 0.40
Nodes (5): Mark, Beam, Fill, Through, Under

### Community 165 - "Commit window: staging jobs"
Cohesion: 0.20
Nodes (12): Snapshot, Answer, Job, Read, Restore, Step, restore(), run_step() (+4 more)

### Community 166 - "Docs: GitHub requests and rate limits"
Cohesion: 0.25
Nodes (14): GitHub token sent only to api.github.com over HTTPS, Commit authors from api.github.com (upstream, origin, first GitHub remote), GitHub Auth (optional read-only token), Network and privacy, GitHub API rate limits (60 an hour, 5,000 with a token) and pauses, Redirect host allowlist, System keychain (Keychain, Credential Manager, Secret Service), Token check (GET /user after a Save or Verify) (+6 more)

### Community 167 - "Diff viewer: view and coloring"
Cohesion: 0.15
Nodes (15): a_change_without_lines_says_why(), a_short_file_comes_with_its_colors(), an_excerpt_is_a_diff_with_its_notice_and_no_line_numbers(), Coloring, compared(), DiffView, escape_closes_the_search_before_the_modal(), focus_new_side() (+7 more)

### Community 168 - "Docs: terminal fonts"
Cohesion: 0.15
Nodes (15): assets/fonts/noto-color-emoji/OFL.txt (font licence notice), FONTS.md (bundled font faces map), Add a face procedure, Aspekta, Bundled font faces (assets/fonts/), Interface face catalog (UI_FACES), Meslo LGS NF (default terminal face, prompt icons), Noto Color Emoji (emoji face) (+7 more)

### Community 169 - "Docs: bundled fonts and licenses"
Cohesion: 0.14
Nodes (20): Apache License 2.0, assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice), assets/fonts/meslo-lgs-nf/NOTICE.txt (font licence notice), André Berg (copyright holder, 2009, 2010, 2013), assets/fonts/ubuntu/LICENCE.txt (font licence notice), assets/fonts/ubuntu-mono/LICENCE.txt (font licence notice), assets/fonts/ubuntu-sans/LICENCE.txt (font licence notice), Ubuntu (default interface face) (+12 more)

### Community 171 - "Docs: launch, Home and errors"
Cohesion: 0.23
Nodes (10): safe.directory error with a trust command, Manual checks (folder dialog per OS, how the window looks), Window state without its screens, and what a launch asks the network and keychain for (state_tests.rs, task.rs), Error panel, Home screen, Interface (src/ui/), Network and keychain built in main.rs (AvatarService, GitHubAuth), used only when the settings say so, Which screen opens on launch (+2 more)

### Community 172 - "Vendored terminal: mode reports"
Cohesion: 0.40
Nodes (4): ModeState, NotSupported, Reset, Set

### Community 175 - "Vendored syntect: changelog 3.0.0"
Cohesion: 0.33
Nodes (6): Breaking changes and upgrading, Breaking rename upgrade guide, Bug Fixes, Major changes and new features, Upgraded dependencies, [Version 3.0.0](https://github.com/trishume/syntect/compare/v2.1.0...v3.0.0) (2018-10-09)

### Community 177 - "Release notes 0.0.11"
Cohesion: 0.33
Nodes (5): Added, Changed, Fixed, Security, Thanks

### Community 178 - "File change kinds and stage states"
Cohesion: 0.16
Nodes (14): ChangeKind, Conflict, Deleted, Modified, New, StageState, Conflict, Partial (+6 more)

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

## Knowledge Gaps
- **352 isolated node(s):** `Full`, `ColorShemeScopeIsNotObject`, `ColorShemeSettingsIsNotObject`, `DuplicateSettings`, `IncorrectColor` (+347 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1278 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **18 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Keep off the runner's machine (settings, network, keychain, gh, shell)` connect `GitHub sign-in (UI)` to `Whole window tests`, `Docs: history and git layer`, `HTTP transport and limits`, `Terminal interaction tests`, `Terminal widget`, `Rust skill: Microsoft guidelines`, `Docs: GitHub requests and rate limits`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._
- **Are the 51 inferred relationships involving `Line` (e.g. with `a_cell_keeps_the_marks_of_its_character_up_to_a_limit()` and `screen_text()`) actually correct?**
  _`Line` has 51 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Full`, `ColorShemeScopeIsNotObject`, `ColorShemeSettingsIsNotObject` to the rest of the system?**
  _352 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Vendored terminal: Term handler` be split into smaller, more focused modules?**
  _Cohesion score 0.04639175257731959 - nodes in this community are weakly interconnected._
- **Why does `M-MOCKABLE-SYSCALLS (file, network, clock and entropy I/O is mockable)` connect `Rust skill: Microsoft guidelines` to `GitHub sign-in (UI)`?**
  _High betweenness centrality (0.048) - this node is a cross-community bridge._
- **Are the 38 inferred relationships involving `Column` (e.g. with `.grow_columns()` and `.shrink_columns()`) actually correct?**
  _`Column` has 38 INFERRED edges - model-reasoned connections that need verification._
- **Should `History table tests` be split into smaller, more focused modules?**
  _Cohesion score 0.06093528578176665 - nodes in this community are weakly interconnected._