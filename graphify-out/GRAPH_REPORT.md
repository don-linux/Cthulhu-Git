# Graph Report - Cthulhu-Git  (2026-12-24)

## Corpus Check
- 168 files · ~296,157 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 22 file(s) not represented in the graph (top: .ttf 9, (none) 5, .toml 4)

## Summary
- 5026 nodes · 14509 edges · 154 communities (136 shown, 18 thin omitted)
- Extraction: 89% EXTRACTED · 11% INFERRED · 0% AMBIGUOUS · INFERRED: 1574 edges (avg confidence: 0.84)
- Token cost: 384,228 input · 0 output

## Community Hubs (Navigation)
- Vendored terminal: Term handler
- History table tests
- Git execution and limits
- Avatar network workers
- Vendored terminal: search tests
- Repository view tests
- Keychain store and errors
- History table and branch labels
- Staging, commits and their tests
- Git security tests
- Network and Settings tests
- UI icons
- Settings pages and palette use
- Unusual repository states
- Vendored terminal: grid rows and resize
- Repository read integration tests
- Repository view
- HTTP transport and limits
- Background worker tests
- Home screen
- Settings file I/O
- GitHub sign-in (UI)
- Terminal prompt and colors
- Commit hover card
- Vendored terminal: Unix PTY
- App state and repository opening
- Vendored terminal: regex search
- Syntax definitions: MIT
- Whole window tests
- Diff viewer tests
- CI workflow
- Vendored terminal: Windows blocking I/O
- Commit window: state and files
- Vendored terminal: vi motions
- Terminal shell process tests
- Shared egui widgets
- Build workflow package jobs
- UI module and background tasks
- Log parsing
- Shell session and mouse reports
- Vendored terminal: row storage
- Git core: repository info
- Window state tests
- Vendored terminal: Windows child exit
- Vendored terminal: ConPTY
- Git discovery
- GitHub API client and errors
- Vendored terminal: selection
- Release notes 0.0.1-0.0.8
- Vendored terminal: Windows PTY
- Diff parsing
- Vendored terminal: event loop messages
- History reading and principal branch
- Reaping hung processes
- Changes window
- Avatar resolution tests
- Release notes 0.0.9
- Integration git fixtures
- Git discovery tests
- Settings file tests
- Vendored terminal: cells
- Docs: interface, git layer and tests
- Terminal keyboard input
- Commit window: modal and tests
- User shell selection
- Branches and upstreams
- Vendored terminal: grid scrolling
- Interface fonts
- Release workflow steps
- Fetch, pull and switch
- Co-author proptests
- Terminal interaction tests
- Security invariants and running git
- Vendored terminal: events
- Release workflow jobs
- Graph lane painting
- Diff viewer
- Docs: limits and commit window
- Advisories workflow
- Rust skill: style and panics
- Themes and palette
- Settings documentation
- Vendored terminal: PTY event loop
- Rust skill: design patterns
- build.rs script
- README, packages and security policy
- Release process and notes 0.0.10
- GitHub remotes and network docs
- Vendored terminal: grid dimensions
- Vendored terminal: vi motion kinds
- Rust skill: API guidelines
- Release notes 0.0.6
- Terminal widget
- Vendored terminal: colors
- History column widths
- Authors and co-authors
- Rust skill: Microsoft guidelines
- Fonts under the OFL
- Avatar URLs
- Commit flow tests
- Shared read cache
- Sync commands
- Vendored terminal: line damage tracking
- Vendored terminal: PTY traits
- Rust skill: Effective Rust
- Docs: history and repository view
- Commit accounts from the API
- Rust skills: review and Bevy
- Syntax license notices and themes
- UI actions
- Commit graph layout
- AGENTS.md rules
- Rust porting skill
- Git version probe tests
- Meslo and Ubuntu font licenses
- Syntax definitions: Apache 2.0
- Home screenshot
- Font catalogs (FONTS.md)
- Application icon
- Terminal PTY bridge
- Vendored terminal: changelog
- Docs: reading a repository
- Test-writing skill and child helper
- Fake git launcher
- Program start (main.rs)
- Fake git fixtures
- Repository view screenshot
- Commit graph lanes
- Avatar lookup steps
- Vendored terminal: fair mutex
- Terminal shutdown
- Vendored terminal: tab stops
- Terminal test cell marks
- Settings page list
- Vendored terminal: Alacritty README
- Graph log parsing
- Vendored terminal: usize cell flags
- Syntax definitions: BSD 2-Clause
- Vendored terminal: mode state
- Vendored terminal: OSC 52 clipboard
- Departure Mono font
- zizmor configuration
- Vendored terminal: mutable row iterator
- Test pointer presses
- Vendored terminal: row iterator
- Syntax definitions: BSD 3-Clause
- Crontab syntax
- Cargo packages
- Vendored terminal: indexed cells

## God Nodes (most connected - your core abstractions)
1. `Line` - 167 edges
2. `Column` - 153 edges
3. `GitError` - 118 edges
4. `Term<T>` - 103 edges
5. `CthulhuApp` - 89 edges
6. `Palette` - 88 edges
7. `Git` - 76 edges
8. `Point` - 71 edges
9. `Bundled syntaxes` - 66 edges
10. `MIT License` - 62 edges

## Surprising Connections (you probably didn't know these)
- `Windows packaged as a per-user installer and a portable zip` --conceptually_related_to--> `windows`  [INFERRED]
  docs/release-notes/v0.0.10.md → .github/workflows/build.yml
- `verify` --implements--> `Semantic Versioning tags (annotated vMAJOR.MINOR.PATCH matching Cargo.toml)`  [INFERRED]
  .github/workflows/release.yml → docs/HOW-TO-CHANGELOG.md
- `channels` --implements--> `Signed APT and RPM indexes and Homebrew Cask updated by the same tag`  [INFERRED]
  .github/workflows/release.yml → docs/HOW-TO-CHANGELOG.md
- `A commit date Git cannot read no longer keeps its repository from opening` --conceptually_related_to--> `unix_time()`  [INFERRED]
  docs/release-notes/v0.0.10.md → src/git/log.rs
- `On Windows a timed-out Git command ends with every program it started` --conceptually_related_to--> `GitJob`  [INFERRED]
  docs/release-notes/v0.0.10.md → src/git/reap.rs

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
- 2-file cycle: `src/git/mod.rs -> src/git/stage.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/sync.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/branches.rs -> src/git/mod.rs -> src/git/branches.rs`
- 2-file cycle: `src/git/exec.rs -> src/git/mod.rs -> src/git/exec.rs`
- 2-file cycle: `src/ui/mod.rs -> src/ui/task.rs -> src/ui/mod.rs`
- 2-file cycle: `src/git/diff.rs -> src/git/log.rs -> src/git/diff.rs`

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
- **GitHub token protection from entry to request** — agents_token_only_to_api_github_com, agents_token_never_exposed, docs_network_github_auth, docs_network_redirect_allowlist, docs_network_token_import, docs_settings_keychain, docs_settings_github_token_in_keyring, docs_testing_github_http_token_tests [INFERRED 0.95]
- **Release pipeline, from a tag to the installed package** — docs_how_to_changelog_checklist, docs_how_to_changelog_semver_tags, docs_how_to_changelog_release_notes_files, docs_how_to_changelog_tag_triggered_release, github_workflows_release, github_workflows_build, docs_how_to_changelog_release_assets, docs_how_to_changelog_signed_channels, readme_install_script [INFERRED 0.95]
- **Defenses that keep a repository's code from running on a read** — security_repository_untrusted, agents_hardened_git_prefix, agents_filters_off_on_reads, agents_read_no_protocol, docs_git_filters_off, docs_git_absolute_child_path, docs_limits_partial_clones, docs_testing_git_security_suite [INFERRED 0.95]
- **One diff viewer from the git patch to the screen** — docs_git_file_change_reading, docs_git_excerpt_fallback, docs_limits_diff_caps, docs_ui_diff_viewer, docs_ui_view_changes, docs_ui_commit_window, docs_ui_rustext_egui, docs_themes_diff_colors, docs_testing_diff_viewer_tests [INFERRED 0.95]
- **Staging and committing from the bottom bar, undone when the window is left** — docs_ui_commit_window, docs_git_uncommitted_changes, docs_git_index_snapshot, docs_git_commit_command, docs_limits_leave_restores_staged, docs_testing_commit_suite, docs_testing_commit_window_tests [INFERRED 0.95]
- **Test isolation toolkit (nothing of the runner's machine is touched)** — agents_skills_write_a_test_skill_keep_off_the_runner_s_machine, agents_skills_write_a_test_skill_test_fixtures, agents_skills_write_a_test_skill_self_re_execution, tests_common_mod_hermetic_git, tests_common_child_assert_child_ok, src_ui_github_auth_memory_keychain, src_ui_terminal_begin_test_shell, src_ui_avatars_avatarservice_disabled [INFERRED 0.95]

## Communities (154 total, 18 thin omitted)

### Community 0 - "Vendored terminal: Term handler"
Cohesion: 0.03
Nodes (33): block_selection_works(), clear_saved_lines(), clearing_scrollback_resets_display_offset(), clearing_scrollback_sets_vi_cursor_into_viewport(), clearing_viewport_keeps_history_position(), clearing_viewport_with_vi_mode_keeps_history_position(), Config, damage_cursor_movements() (+25 more)

### Community 1 - "History table tests"
Cohesion: 0.06
Nodes (125): a_co_author_is_not_given_the_authors_picture(), a_lit_lane_asks_for_frames_only_while_it_is_visible_and_focused(), a_reload_keeps_the_chosen_commit_and_its_changes_only_while_it_can_still_come_back(), a_tag_name_that_fits_is_painted_whole(), a_thousand_commits(), a_thousand_commits_show_the_cap_and_only_the_rows_in_view(), ada_notes(), AdasCommit (+117 more)

### Community 2 - "Git execution and limits"
Cohesion: 0.03
Nodes (100): a_dubious_path_outside_cwd_is_not_offered(), a_git_child_never_prompts_on_the_terminal(), a_read_error_is_not_an_empty_success(), abandoned_reader_error(), apple_suffix_is_not_read_as_a_version_component(), apply_child_path(), CappedRead, capture() (+92 more)

### Community 3 - "Avatar network workers"
Cohesion: 0.04
Nodes (80): Transport (fake in tests; AvatarService::disabled() under cfg!(test)), Avatar cache (.img kept 7 days, .miss kept 1 day), RepoContext, a_disabled_service_never_queues_work(), a_lookup_ends_with_a_picture_a_miss_or_a_retry(), a_miss_counts_for_the_token_it_was_read_under(), a_new_token_forgets_only_what_it_may_change(), a_person_keeps_one_color_and_people_spread_over_the_lanes() (+72 more)

### Community 4 - "Vendored terminal: search tests"
Cohesion: 0.07
Nodes (63): Grid<T>, accurate_size_hint(), cell(), grow_reflow(), grow_reflow_disabled(), grow_reflow_multiline(), scroll_down(), scroll_down_with_history() (+55 more)

### Community 5 - "Repository view tests"
Cohesion: 0.07
Nodes (74): ListedBranch, a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name(), a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window(), another_commit_starts_at_the_top_of_the_sidebar(), assert_current_row_only_closes(), assert_in_window(), assert_marked_current(), assert_no_checkout() (+66 more)

### Community 6 - "Keychain store and errors"
Cohesion: 0.05
Nodes (50): GitHub token in the system keychain (keyring crate, one worker thread), a_grandchild_holding_stdout_does_not_pin_the_wait(), a_hung_child_is_killed_after_the_timeout(), a_keychain_failure_keeps_its_reason_in_the_right_sentence(), a_keychain_whose_store_panicked_says_its_worker_stopped(), a_late_save_does_not_overwrite_a_newer_delete(), a_save_does_not_write_when_the_stored_value_cannot_be_read(), a_saved_token_loads_until_it_is_deleted() (+42 more)

### Community 7 - "History table and branch labels"
Cohesion: 0.05
Nodes (85): GraphRow, a_column_dragged_to_its_minimum_stores_the_smallest_share(), a_narrow_panel_scrolls_instead_of_squeezing(), author_cell(), AUTHOR_MIN, AVATAR, AVATAR_STEP, branch_chip() (+77 more)

### Community 8 - "Staging, commits and their tests"
Cohesion: 0.07
Nodes (63): FileView, Excerpt, Texts, literal(), pathspecs(), read_view(), has_git_folder(), a_status_record_cut_short_is_refused() (+55 more)

### Community 9 - "Git security tests"
Cohesion: 0.07
Nodes (68): assert_recorded_pid_is_dead(), canonical(), process_is_alive(), shared_script(), wait_dead(), a_filter_that_cannot_be_turned_off_is_refused(), a_finished_git_returns_while_a_grandchild_holds_stdout(), a_huge_rev_parse_output_is_refused_not_used_as_a_root() (+60 more)

### Community 10 - "Network and Settings tests"
Cohesion: 0.06
Nodes (70): decode(), relative_time(), relative_times_read_naturally(), a_keychain_that_fails_leaves_the_token_to_be_removed(), a_saved_token_cannot_be_undone_back_into_the_field(), about_puts_the_copyright_opposite_copy_version_info(), about_shows_the_commit_and_a_repository_url_without_a_token(), appearance_and_terminal_offer_different_bundled_faces() (+62 more)

### Community 11 - "UI icons"
Cohesion: 0.05
Nodes (56): arrow-down-to-line icon (Lucide v1.49.0, ISC): downward arrow onto a baseline, arrow-left icon (Lucide v1.49.0, ISC): left-pointing back arrow, circle-user-round icon (Lucide v1.49.0, ISC): user head and shoulders inside a circle (avatar), cloud-download icon (Lucide v1.49.0, ISC): cloud with a downward arrow, folder icon (Lucide v1.49.0, ISC): closed file folder, git-commit-horizontal icon (Lucide v1.49.0, ISC): a commit circle on a horizontal line, github icon (Lucide v1.0.0, ISC, older than the other icons' v1.49.0): Octocat head-and-tail outline, house icon (Lucide v1.49.0, ISC): house with a door (Home) (+48 more)

### Community 12 - "Settings pages and palette use"
Cohesion: 0.06
Nodes (59): ABOUT_LOGO, about_page(), about_row(), AboutInfo, appearance_page(), BAR_TITLE_SIZE, BETWEEN_CARDS, body() (+51 more)

### Community 13 - "Unusual repository states"
Cohesion: 0.09
Nodes (43): Switch the checked-out local branch: git switch --no-guess (Git 2.23+) or verified git checkout, Branch switch and pull work in a partial clone with Git 2.45 or newer, switch_branch(), a_bare_repository_opens_at_its_git_dir(), a_commit_with_an_unusable_date_still_opens(), a_corrupt_head_does_not_open(), a_detached_head_opens_whatever_git_warns(), a_detached_head_opens_when_its_history_is_broken() (+35 more)

### Community 14 - "Vendored terminal: grid rows and resize"
Cohesion: 0.05
Nodes (12): Charsets, Cursor, Grid, GridCell, Row, Row<T>, Storage, HYPERLINK_ID_SUFFIX (+4 more)

### Community 15 - "Repository read integration tests"
Cohesion: 0.10
Nodes (52): count_commits(), rejected(), glance(), branch_graph(), GraphTip, head_commit_oid(), commit_hover(), file_diff() (+44 more)

### Community 16 - "Repository view"
Cohesion: 0.08
Nodes (48): Palette (named color roles), CommitStats, chip_fill(), upstream_line(), CachedCommit, OpenedRepo, branch_menu(), branch_metrics() (+40 more)

### Community 17 - "HTTP transport and limits"
Cohesion: 0.07
Nodes (41): Redirect host allowlist, a_body_over_the_cap_is_an_error_not_a_truncation(), a_read_error_is_not_a_short_body(), a_redirect_chain_sends_the_token_only_to_the_api(), a_ureq_error_keeps_its_class_when_the_body_reader_wraps_it(), ALLOWED, allowed_host(), ALLOWED_HOSTS (+33 more)

### Community 18 - "Background worker tests"
Cohesion: 0.10
Nodes (56): a_broken_git_is_named_once_on_home_and_in_about(), a_failed_history_keeps_the_repository_open(), a_loading_history_shows_opening_history_then_the_rows(), a_second_open_never_shows_the_first_repositorys_history(), assert_child_ok(), assert_exact_label(), assert_history_contains(), assert_last_repository() (+48 more)

### Community 19 - "Home screen"
Cohesion: 0.08
Nodes (49): a_card_name_stops_before_its_remove_button(), a_short_window_scrolls_the_brand_to_its_last_banner(), BRANCH_ICON, branch_line(), brand_block(), BRAND_PANEL, card_body(), CARD_GAP (+41 more)

### Community 20 - "Settings file I/O"
Cohesion: 0.07
Nodes (34): lib crate (src/lib.rs: git/, github/, settings.rs), Settings file: theme, last repository (reopened on launch) and recents, Settings saved by Windows Notepad load (UTF-8 BOM, null recents), A history_columns value that is not an object opens with the default widths, Recent and last repositories (at most 10, roots only), a_bad_column_keeps_only_its_own_default(), bad_font_field_keeps_the_theme(), FILE_NAME (+26 more)

### Community 21 - "GitHub sign-in (UI)"
Cohesion: 0.09
Nodes (36): a_delete_clears_the_keychain_flag_only_when_it_worked(), a_failed_check_says_why(), a_failed_save_says_the_token_is_not_saved_and_keeps_the_flag(), a_saved_token_is_verified_once_against_the_user_endpoint(), a_saved_token_the_keychain_does_not_give_is_unread(), an_unreadable_settings_file_does_not_claim_the_keychain(), Change, InKeychain (+28 more)

### Community 22 - "Terminal prompt and colors"
Cohesion: 0.05
Nodes (37): alacritty_terminfo_installed(), alacritty_window_vars(), ansi_color(), BUTTONS, cell_holds_prompt(), DETAIL_MIN_HEIGHT, dim(), DIM_FACTOR (+29 more)

### Community 23 - "Commit hover card"
Cohesion: 0.07
Nodes (38): GraphBranch, GitHubRepo, a_co_authors_row_stays_inside_the_card(), a_date_git_cannot_read_is_said_to_be_unknown(), a_plain_address_opens_mail_and_any_other_stays_text(), AUTHOR_AVATAR, avatar(), branch_chips() (+30 more)

### Community 24 - "Vendored terminal: Unix PTY"
Cohesion: 0.06
Nodes (15): tty::unix::from_fd() creates a TTY from pre-opened PTY descriptors (0.24.0), from_fd(), get_pw_entry(), die!, new(), Passwd, Pty, PTY_CHILD_EVENT_TOKEN (+7 more)

### Community 25 - "App state and repository opening"
Cohesion: 0.11
Nodes (14): Window state machine (app_tests.rs, app_tests/commit.rs, app_tests/workers.rs), How a repository opens, Workers (a thread, a channel and a repaint per job), CthulhuApp, JobError, Git, Stopped, load() (+6 more)

### Community 26 - "Vendored terminal: regex search"
Cohesion: 0.08
Nodes (16): screen_cells(), Indexed, Boundary, Cursor, Grid, None, Point, Point<L, C> (+8 more)

### Community 27 - "Syntax definitions: MIT"
Cohesion: 0.08
Nodes (50): Ada syntax, AsciiDoc syntax, AWK syntax, Bundled syntaxes, CFML syntax, CMake syntax, cmd-help syntax, CoffeeScript syntax (+42 more)

### Community 28 - "Whole window tests"
Cohesion: 0.16
Nodes (37): a_folder_outside_a_repository_shows_its_error_where_it_was_picked(), a_path_that_is_no_folder_on_the_command_line_opens_home_with_the_error(), a_repository_that_lost_its_git_folder_does_not_turn_into_the_one_around_it(), a_running_job_holds_every_screen(), a_save_that_fails_shows_in_settings(), a_switch_shows_where_head_landed_and_what_git_said(), AppSettings, assert_home() (+29 more)

### Community 29 - "Diff viewer tests"
Cohesion: 0.09
Nodes (24): a_change_without_lines_says_why(), a_file_opens_with_no_word_shaded(), a_link_in_a_file_does_not_open(), an_excerpt_is_a_diff_with_its_notice_and_no_line_numbers(), CHANGED_WORD_ALPHA, COLORING_TIME, document(), editor_theme() (+16 more)

### Community 30 - "CI workflow"
Cohesion: 0.05
Nodes (44): check-other-targets skill, aws-lc-sys C compiler per target (MinGW-w64, osxcross), Cross-target clippy and check (x86_64-pc-windows-gnu, x86_64-apple-darwin), uses, name, runs-on, steps, timeout-minutes (+36 more)

### Community 31 - "Vendored terminal: Windows blocking I/O"
Cohesion: 0.07
Nodes (8): spawn_named(), Interest, Registration, ThreadWaker, UnblockedReader, UnblockedReader<R>, UnblockedWriter, UnblockedWriter<W>

### Community 32 - "Commit window: state and files"
Cohesion: 0.09
Nodes (23): StageState, Conflict, Partial, Staged, Unstaged, Answer, change_pane(), file_list() (+15 more)

### Community 33 - "Vendored terminal: vi motions"
Cohesion: 0.15
Nodes (37): VoidListener, Direction, Left, Right, Term, advance(), first_occupied(), first_occupied_in_line() (+29 more)

### Community 34 - "Terminal shell process tests"
Cohesion: 0.10
Nodes (30): term_config(), a_shell_takes_a_new_size(), child_relative_shell_does_not_execute_a_planted_binary(), close_all_stops_the_shell_before_it_returns(), closing_an_exited_shell_spares_the_process_that_took_its_pid(), dropped_shell_kills_a_job_that_left_the_session(), focused_terminal_keeps_escape_tab_and_arrows_until_ctrl_tab(), is_descendant() (+22 more)

### Community 35 - "Shared egui widgets"
Cohesion: 0.08
Nodes (22): FOLDER_BUSY, a_centered_column_has_the_same_room_on_each_side(), ACTION_BUTTON, bar_frame(), centered_column(), clipboard_toast_id(), CLIPBOARD_TOAST_LIFT, CLIPBOARD_TOAST_SECS (+14 more)

### Community 36 - "Build workflow package jobs"
Cohesion: 0.06
Nodes (42): Linux glibc 2.39 baseline (Ubuntu 24.04 runner), env, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, MACOSX_DEPLOYMENT_TARGET, RESVG_VERSION, TARGET, jobs (+34 more)

### Community 37 - "UI module and background tasks"
Cohesion: 0.07
Nodes (21): Window state without its screens (state_tests.rs, task.rs), HistoryGraph, FolderPicker, Reads, EXIT_WAIT, GlanceResult, GraphLoad, HISTORY_LIMIT (+13 more)

### Community 38 - "Log parsing"
Cohesion: 0.10
Nodes (40): parse_graph_record(), parse_parents(), a_long_message_is_cut_on_a_character(), a_unit_separator_inside_the_author_name_stays_in_the_name(), commit_detail_keeps_a_nul_inside_the_message(), commit_detail_lists_co_authors_without_the_author(), commit_tags(), CommitDetail (+32 more)

### Community 39 - "Shell session and mouse reports"
Cohesion: 0.09
Nodes (32): bracketed(), button_code(), cell_rect(), CellHit, clamp_cell_px(), handle_pointer(), hit_at(), Metrics (+24 more)

### Community 40 - "Vendored terminal: row storage"
Cohesion: 0.09
Nodes (18): char, filled_row(), grow_after_zero(), grow_before_zero(), indexing(), indexing_above_inner_len(), initialize(), MAX_CACHE_SIZE (+10 more)

### Community 41 - "Git core: repository info"
Cohesion: 0.10
Nodes (34): OVERRIDE_VAR, commit_glance_reads_the_date_and_the_whole_subject(), CommitGlance, Divergence, divergence_parses_ahead_and_behind(), divergence_rejects_malformed_counts(), GLANCE_FORMAT, is_local_stamp() (+26 more)

### Community 42 - "Window state tests"
Cohesion: 0.12
Nodes (36): apply_refresh(), Refreshed, selected_tips(), SyncJob, SyncOutcome, a_change_that_was_not_saved_goes_in_with_the_next_save(), a_failed_history_is_read_again_after_a_sync_that_worked(), a_failed_read_says_why_until_one_works() (+28 more)

### Community 43 - "Vendored terminal: Windows child exit"
Cohesion: 0.08
Nodes (6): ChildEvent, child_exit_callback(), ChildExitSender, ChildExitWatcher, event_is_emitted_when_child_exits(), Interest

### Community 44 - "Vendored terminal: ConPTY"
Cohesion: 0.06
Nodes (11): info icon (Lucide v1.49.0, ISC): letter i inside a circle, add_windows_env_key_value_to_block(), ClosePseudoConsoleFn, Conpty, ConptyApi, convert_custom_env(), CreatePseudoConsoleFn, new() (+3 more)

### Community 45 - "Git discovery"
Cohesion: 0.08
Nodes (33): Git discovery: CTHULHU_GIT, then PATH, then per-platform install locations, 'Git did not answer' when git --version takes too long; a Git that does not run is named with its error, anchored_override(), Candidates, duplicate_locations_are_searched_once(), EXE_NAME, file_without_execute_bit_is_not_a_candidate(), find_git_in() (+25 more)

### Community 46 - "GitHub API client and errors"
Cohesion: 0.09
Nodes (37): a_rate_limit_or_server_error_is_retried_and_a_404_is_not(), ApiError, Forbidden, Http, Malformed, NotFound, RateLimited, Status (+29 more)

### Community 47 - "Vendored terminal: selection"
Cohesion: 0.14
Nodes (26): Side, across_adjacent_lines_upward_final_cell_exclusive(), Anchor, between_adjacent_cells_left_to_right(), between_adjacent_cells_right_to_left(), block_is_empty(), block_selection(), line_selection() (+18 more)

### Community 48 - "Release notes 0.0.1-0.0.8"
Cohesion: 0.09
Nodes (37): Cthulhu Git 0.0.1 release notes, Git 2.15 or newer required (never bundled), Linux packages need glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40), App icon in the Dock, Finder, Windows taskbar/Explorer and Linux menus, Release downloads: universal macOS dmg, Windows x86-64 zip, Linux AppImage, .deb, .rpm, .tar.gz with checksums.txt, Shows repository name, root folder and branch (no commits, detached HEAD), Unsigned macOS app (Open Anyway, or xattr -dr com.apple.quarantine), Cthulhu Git 0.0.2 release notes (+29 more)

### Community 49 - "Vendored terminal: Windows PTY"
Cohesion: 0.10
Nodes (16): OnResize, WindowSize, Options, Shell, COORD, cmdline(), new(), Pty (+8 more)

### Community 50 - "Diff parsing"
Cohesion: 0.10
Nodes (31): a_long_diff_line_is_cut(), a_long_diff_says_so(), a_patch_with_the_whole_file_gives_both_sides(), an_excerpt_says_where_each_stretch_is(), excerpt(), EXCLUDE, FEW_LINES, Notice (+23 more)

### Community 51 - "Vendored terminal: event loop messages"
Cohesion: 0.09
Nodes (14): EventLoop, EventLoopSender, EventLoopSendError, Io, Send, MAX_LOCKED_READ, Msg, Input (+6 more)

### Community 52 - "History reading and principal branch"
Cohesion: 0.11
Nodes (33): History follows the commits of the branches on show, Commit graph: one colored lane per checked branch, joining where histories meet, Neighboring branches get distinct graph colors; checked-out branch keeps the first, a_checked_main_is_principal_ahead_of_detached_head(), an_unchecked_checkout_falls_back_to_main_then_master_then_trunk(), choice(), detached_head_is_principal_when_no_default_branch_is_checked(), equal_committer_times_keep_the_earlier_sidebar_row() (+25 more)

### Community 53 - "Reaping hung processes"
Cohesion: 0.10
Nodes (22): stop_leftovers(), descendant_pids(), GitJob, group_leader(), is_descendant(), kill_descendants(), kill_group(), kill_group_of() (+14 more)

### Community 54 - "Changes window"
Cohesion: 0.12
Nodes (18): Changes list shows each file's name first, then its folder; renames read 'new name (was old path)', a_file_opens_at_its_first_line(), a_long_file_list_lays_out_only_the_rows_in_view(), Changes, diff_pane(), DiffCache, file_counts(), file_list() (+10 more)

### Community 55 - "Avatar resolution tests"
Cohesion: 0.18
Nodes (31): GitHub API rate limits (60 an hour, 5,000 with a token) and pauses, auth_value(), a_commit_lookup_settles_the_person_unless_it_failed_for_now(), a_listing_that_fails_for_now_is_tried_again_for_the_next_person(), a_listing_that_keeps_failing_gives_way_to_the_commit(), a_mailmapped_author_is_found_through_their_commit(), a_new_token_forgets_what_the_api_said(), a_new_token_lifts_a_rate_limit_pause() (+23 more)

### Community 56 - "Release notes 0.0.9"
Cohesion: 0.06
Nodes (20): safe.directory hint: shows the git config command to trust another user's repository, Co-authored-by trailers shown in the Author column (+N for more), GitHub Auth: optional read-only token in Keychain, Credential Manager or Secret Service, GitHub CLI token import skips non-executable files and looks in ~/.local/bin, Cthulhu Git 0.0.9 release notes, A disabled button says why on hover, Clear errors for an unreadable .git folder and for opening a .git folder itself, A folder that fails to open leaves the open repository on screen with the error (+12 more)

### Community 57 - "Integration git fixtures"
Cohesion: 0.10
Nodes (19): assert_opens(), hermetic_git(), init_main(), KEPT_GIT_VARS, run_isolated(), scratch(), SETSID_PIDFILE_VAR, SETSID_SLEEP (+11 more)

### Community 58 - "Git discovery tests"
Cohesion: 0.17
Nodes (29): discover_with(), become_setsid_sleeper(), a_git_that_does_not_run_is_named(), a_git_whose_stderr_a_setsid_helper_holds_returns_its_output_if_it_succeeded(), a_relative_override_runs_the_git_in_the_start_directory(), a_silent_git_on_path_is_skipped_for_the_next_one(), a_timed_out_version_probe_stops_its_setsid_grandchild(), an_override_without_a_usable_version_is_rejected() (+21 more)

### Community 59 - "Settings file tests"
Cohesion: 0.13
Nodes (21): Settings suite (tests/settings_files.rs, src/settings.rs), strip_acls(), a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is(), a_directory_at_the_settings_path_is_an_error(), a_null_recent_list_loads_empty(), a_read_only_folder_is_a_write_error(), a_save_replaces_what_it_finds_without_writing_through_it(), a_utf8_bom_before_the_json_still_loads() (+13 more)

### Community 60 - "Vendored terminal: cells"
Cohesion: 0.10
Nodes (7): Cell, CellExtra, grid::Row<Cell>, Hyperlink, HyperlinkInner, LineLength, VteHyperlink

### Community 61 - "Docs: interface, git layer and tests"
Cohesion: 0.10
Nodes (25): Docs map (a change that makes a doc false updates it in the same commit), Finding Git (discover.rs), Excerpt with three lines of context for a file past the limits, Reading one file's change (diff.rs): two whole texts from one patch, Git layer (src/git/), Known install locations per platform (Xcode stub skipped), PATH search (absolute entries only), safe.directory error with a trust command (+17 more)

### Community 62 - "Terminal keyboard input"
Cohesion: 0.11
Nodes (26): alt_letter_key(), apply_key(), Clipboard, Copy, clipboard_key(), Paste, consumes(), control_code() (+18 more)

### Community 63 - "Commit window: modal and tests"
Cohesion: 0.13
Nodes (22): a_box_answers_before_git_does(), a_huge_change_lists_its_first_files(), box_named(), changes(), checked(), commit_says_what_it_waits_for(), escape_waits_for_the_commit_to_end(), how_a_commit_ends_decides_what_stays() (+14 more)

### Community 64 - "User shell selection"
Cohesion: 0.11
Nodes (27): bare_shell(), chosen_unix_shell(), conpty_program(), ensure_cwd(), env_name_is_safe(), HostOs, Linux, Macos (+19 more)

### Community 65 - "Branches and upstreams"
Cohesion: 0.14
Nodes (28): Branch, branches(), classify_upstream(), committer_time_is_unix_seconds_or_absent(), counts_are_unsigned_integers(), current_branch_is_first_and_unborn_is_inserted(), detached_head_marks_no_branch_current(), empty_output_is_no_branches() (+20 more)

### Community 66 - "Vendored terminal: grid scrolling"
Cohesion: 0.11
Nodes (9): Grid<G>, Grid<T>, GridIterator, Scroll, Bottom, Delta, PageDown, PageUp (+1 more)

### Community 67 - "Interface fonts"
Cohesion: 0.15
Nodes (19): Font id resolution (settings id to face; unknown falls back to Ubuntu or Meslo LGS NF), BUILTIN_TERMINAL_ID, DEFAULT_TERMINAL_ID, DEFAULT_UI_ID, definitions(), every_face_pair_builds_both_chains_without_clobbering_the_other(), face_by_id(), faces_are_measured_only_once_egui_has_loaded_them() (+11 more)

### Community 68 - "Release workflow steps"
Cohesion: 0.09
Nodes (28): Semantic Versioning tags (annotated vMAJOR.MINOR.PATCH matching Cargo.toml), steps, ACTIONLINT_VERSION, GPG_PASSPHRASE, GPG_PRIVATE_KEY, PACKAGES_PUSH_TOKEN, TAG, verify (+20 more)

### Community 69 - "Fetch, pull and switch"
Cohesion: 0.11
Nodes (21): Fetch the upstream and fast-forward-only Pull next to the current branch, a_unicode_space_git_accepts_is_a_legal_branch_name(), assert_switch_args(), branch_name_is_switchable(), checkout_args_end_the_options_before_the_branch(), checkout_args_reject_dotdot_newline_and_check_ref_format(), config_values(), fetch() (+13 more)

### Community 70 - "Co-author proptests"
Cohesion: 0.16
Nodes (18): arb_bytes(), arb_coauthor_line(), arb_commit(), arb_email_addr(), arb_field_name(), arb_key(), arb_oid(), arb_person() (+10 more)

### Community 71 - "Terminal interaction tests"
Cohesion: 0.19
Nodes (19): a_drag_selects_from_the_side_it_starts_on(), asked(), check_sent(), click(), click_in_a_row(), clicks_in_a_row_select_a_word_or_a_line(), copied(), drag() (+11 more)

### Community 72 - "Security invariants and running git"
Cohesion: 0.13
Nodes (22): Work tree reads turn off every filter.* and stay out of submodules, Inherited GIT_* variables scrubbed (except SSH and askpass), Timed-out git killed with its process group, descendants or Job Object, Hardened git prefix (repository config never runs code on a read), Reads allowed no protocol (empty GIT_ALLOW_PROTOCOL, GIT_NO_LAZY_FETCH), Staging, commit, fetch, pull and switch refuse a repository without a .git, Security invariants, Settings file never corrupted, overwritten after a failed load, or written through a symlink (+14 more)

### Community 73 - "Vendored terminal: events"
Cohesion: 0.09
Nodes (17): Event, Bell, ClipboardLoad, ClipboardStore, ColorRequest, CursorBlinkingChange, Exit, MouseCursorDirty (+9 more)

### Community 74 - "Release workflow jobs"
Cohesion: 0.08
Nodes (26): needs, uses, environment, name, needs, permissions, runs-on, timeout-minutes (+18 more)

### Community 75 - "Graph lane painting"
Cohesion: 0.19
Nodes (17): add_crest_disc(), add_crest_segment(), add_glow_disc(), add_glow_segment(), add_rings(), crest_color(), crest_lobe(), crest_lobe_is_a_spark_that_travels_down_the_branch() (+9 more)

### Community 76 - "Diff viewer"
Cohesion: 0.11
Nodes (10): close_on_escape(), Colors, Compared, compared_view(), DiffView, Notice, Texts, layout_id() (+2 more)

### Community 77 - "Docs: limits and commit window"
Cohesion: 0.12
Nodes (23): Index snapshot and restore (write-tree, then reset -q <tree> of the touched paths), Every path passed as a :(literal) pathspec, What is not committed (stage.rs), Commit window lists the first 5,000 changed files, Conflicts are resolved in a terminal, Leaving the commit window puts back what was staged before, Limits of this version, Linux token saving needs a Secret Service default collection (+15 more)

### Community 78 - "Advisories workflow"
Cohesion: 0.08
Nodes (24): serde_json 1.0.157 closes RUSTSEC-2026-0649, -0650 and -0659, name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group (+16 more)

### Community 79 - "Rust skill: style and panics"
Cohesion: 0.11
Nodes (3): Google Rust Style Guide (digest), rust-best-practices skill, Documentation sections (# Examples, # Errors, # Panics, # Safety)

### Community 80 - "Themes and palette"
Cohesion: 0.18
Nodes (17): One theme, no theme picker, One swappable dark theme for all screens, Add a theme procedure, Theme resolution (settings id to palette to egui Visuals), THEME, apply(), apply_sets_visuals_and_current(), by_id() (+9 more)

### Community 81 - "Settings documentation"
Cohesion: 0.11
Nodes (18): SETTINGS.md (settings logic map), Add a setting procedure, eframe app.ron (window position, zoom, layout memory), Settings fields table, Per-OS settings.json location (directories::ProjectDirs), ui_font and terminal_font ids, CthulhuApp::font_preview (32-row preview shell on the Terminal page), Startup load and startup folder choice (command line, last repository, Home) (+10 more)

### Community 82 - "Vendored terminal: PTY event loop"
Cohesion: 0.16
Nodes (4): EventLoop<T, U>, PeekableReceiver<T>, State, Writing

### Community 84 - "build.rs script"
Cohesion: 0.16
Nodes (18): embed_source_revision(), embed_windows_resources(), git_executable(), git_line(), GIT_PROGRAM, ICON_SVG, load_svg(), main() (+10 more)

### Community 85 - "README, packages and security policy"
Cohesion: 0.11
Nodes (23): CTHULHU_GIT override, Application icon (assets/icon.svg), embed-resource, Linux hicolor PNG icons (16 to 512 px), assets/icon-macos.svg to AppIcon.icns, resvg, Packaging limits (unsigned Windows and Mac downloads, Linux x86-64 glibc 2.39, no Flatpak), Windows paths over 260 characters refused (+15 more)

### Community 86 - "Release process and notes 0.0.10"
Cohesion: 0.13
Nodes (18): HOW-TO-CHANGELOG.md (release notes and publishing), Release checklist (PR, CI, merge, tag, watch), Recovering from a failed Release workflow, Keep a Changelog sections (Added, Changed, Deprecated, Removed, Fixed, Security), Release assets (dmg, setup.exe, zip, AppImage, deb, rpm, tar.gz, checksums.txt), Release notes files (docs/release-notes/<tag>.md), Signed APT and RPM indexes and Homebrew Cask updated by the same tag, Release notes template (+10 more)

### Community 87 - "GitHub remotes and network docs"
Cohesion: 0.16
Nodes (21): Commit authors from api.github.com (upstream, origin, first GitHub remote), GitHub Auth (optional read-only token), src/github/ module map (remote, avatar_url, http, client, resolver, token), Network and privacy, System keychain (Keychain, Credential Manager, Secret Service), Token check (GET /user after a Save or Verify), Token import (gh auth token, GH_TOKEN, GITHUB_TOKEN), MAX_BODY (+13 more)

### Community 88 - "Vendored terminal: grid dimensions"
Cohesion: 0.13
Nodes (5): BidirectionalIterator, Dimensions, GridIterator<'a, T>, GridIterator<'_, T>, (usize, usize)

### Community 89 - "Vendored terminal: vi motion kinds"
Cohesion: 0.09
Nodes (22): ViMotion, Bracket, Down, First, FirstOccupied, High, Last, Left (+14 more)

### Community 90 - "Rust skill: API guidelines"
Cohesion: 0.13
Nodes (3): Accessors (foo, foo_mut, take_foo, set_foo, with_foo), Rust API Guidelines (digest), Naming conventions (getters, conversion prefixes, no weasel suffixes)

### Community 91 - "Release notes 0.0.6"
Cohesion: 0.10
Nodes (7): On Windows a timed-out Git command ends with every program it started, Integrated terminal in the repository folder (SHELL or /bin/sh; PowerShell on Windows), Author avatars from GitHub and Gravatar, cached, initials as fallback, Cthulhu Git 0.0.6 release notes, A slow picture tries the next URL instead of being remembered as missing, Avatars asked again after a rate limit, server error or dropped connection; rate-limit wait capped at a day, Terminal sends xterm sequences: Alt ESC prefix, control codes, mouse wheel, mouse reports, focus events, F1–F4 modifiers

### Community 92 - "Terminal widget"
Cohesion: 0.18
Nodes (18): adopt_starting(), begin_shell(), begin_test_shell(), clamp_fraction(), drag_split(), exited_prompt(), focus_id(), leave_direction() (+10 more)

### Community 93 - "Vendored terminal: colors"
Cohesion: 0.14
Nodes (5): Colors, COUNT, RenderableContent, RenderableContent<'a>, RenderableCursor

### Community 94 - "History column widths"
Cohesion: 0.14
Nodes (15): History column widths (independent thousandths of the panel, validated per field), HistoryColumns, .RANGE, lenient_columns(), lenient_per_mille(), Column, .ALL, Author (+7 more)

### Community 95 - "Authors and co-authors"
Cohesion: 0.17
Nodes (17): fold_as_recorded(), fold_co_authors_email_case_name_alias_and_empty_name(), fold_spec(), logical_lines(), match_coauthor_line(), norm_email(), parse_co_authors_crlf_tabs_case_duplicates_and_brackets(), parse_co_authors_very_long_line() (+9 more)

### Community 97 - "Fonts under the OFL"
Cohesion: 0.17
Nodes (19): assets/fonts/aspekta/OFL.txt (font licence notice), Aspekta font (Reserved Font Name "Aspekta"), Ivo Dolenc (Aspekta copyright holder, 2025), assets/fonts/ibm-plex-sans/OFL.txt (font licence notice), IBM Corp. (Plex copyright holder, 2017), IBM Plex font (Reserved Font Name "Plex"), assets/fonts/inter/OFL.txt (font licence notice), Inter font (+11 more)

### Community 98 - "Avatar URLs"
Cohesion: 0.19
Nodes (15): Avatar requests (avatars.githubusercontent.com, github.com, gravatar.com), api_avatars_get_the_size_parameter(), AVATAR_PX, cursor_agent_is_a_known_account(), direct_avatar_url(), github_user_avatar(), gravatar_hashes_the_normalized_address(), gravatar_url() (+7 more)

### Community 99 - "Commit flow tests"
Cohesion: 0.35
Nodes (16): a_commit_takes_the_checked_files_and_closes_the_modal(), a_refused_commit_stays_in_the_modal(), ask_git(), click_box(), come_back(), has_button(), index(), leaving_the_modal_puts_back_what_was_staged() (+8 more)

### Community 100 - "Shared read cache"
Cohesion: 0.22
Nodes (10): a_failed_read_is_asked_again_after_a_good_sync_or_a_while(), a_refresh_asks_again_and_shows_the_old_answer_meanwhile(), Cached, Failed, Ready, Reads<K, V, W, LIMIT>, State, Failed (+2 more)

### Community 101 - "Sync commands"
Cohesion: 0.11
Nodes (15): SyncCommand, Checkout, Commit, Fetch, Pull, Reload, SyncKind, Checkout (+7 more)

### Community 102 - "Vendored terminal: line damage tracking"
Cohesion: 0.14
Nodes (7): LineDamageBounds, TermDamage, Full, Partial, TermDamageIterator, TermDamageIterator<'a>, TermDamageState

### Community 103 - "Vendored terminal: PTY traits"
Cohesion: 0.18
Nodes (7): EventedPty, EventedReadWrite, setup_env(), terminfo_exists(), PipeEnd, Reader, Writer

### Community 105 - "Docs: history and repository view"
Cohesion: 0.16
Nodes (16): Co-authored-by trailer parsing (matched like VS Code), Reading the history (graph.rs, log.rs): one git log, 1001 commits, 300 tips, Hover detail read (git show and for-each-ref --points-at), Co-authors not looked up by commit on the GitHub API, GIF avatars not decoded (only PNG and JPEG), History caps (1000 commits, 300 branch tips, 16 KiB message), Merge commits shown against their first parent, Partial clones not fully covered (+8 more)

### Community 106 - "Commit accounts from the API"
Cohesion: 0.21
Nodes (9): CommitAccount, CommitAccounts, Answer, Found, Later, Settled, Undecided, AvatarResolver (+1 more)

### Community 107 - "Rust skills: review and Bevy"
Cohesion: 0.17
Nodes (5): Bevy (digest), Bevy lint allowances (needless_pass_by_value, type_complexity, too_many_arguments), BeautifulRust (lints/lints.toml and lints/clippy.toml), rust-review skill, Severity tiers (Must fix, Should fix, Consider)

### Community 108 - "Syntax license notices and themes"
Cohesion: 0.14
Nodes (16): Licenses of the bundled syntax definitions, 1337-Scheme theme, bat project, Bundled themes, Catppuccin theme, Coldark theme, Dracula theme, gruvbox theme (+8 more)

### Community 109 - "UI actions"
Cohesion: 0.14
Nodes (15): home_action(), Action, Browse, Checkout, CloseSettings, Commit, Fetch, ForgetRecent (+7 more)

### Community 110 - "Commit graph layout"
Cohesion: 0.25
Nodes (16): a_merge_opens_a_lane_and_shifts_the_ones_to_its_right(), a_parent_cycle_is_laid_out_once(), a_parent_outside_the_list_does_not_leave_a_dangling_lane(), commit(), commit_colors(), connected(), GraphCommit, layout_graph() (+8 more)

### Community 111 - "AGENTS.md rules"
Cohesion: 0.17
Nodes (6): AGENTS.md (project instructions), BeautifulRust 1.6.0 skills (rust-best-practices, rust-review, rust-port), CI commands (fmt, clippy, test, deny, shear) on Linux, macOS and Windows, Repository skills (.agents/skills/: write-a-test, check-other-targets, rust-*), Test rules, CLAUDE.md (imports AGENTS.md)

### Community 112 - "Rust porting skill"
Cohesion: 0.15
Nodes (4): rust-port skill, Language mappings (C, C++, Python, Go, JavaScript, TypeScript to Rust), Observable behavior list (inputs, outputs, failures, quiet edge cases), Porting notes (PORTING.md)

### Community 113 - "Git version probe tests"
Cohesion: 0.15
Nodes (14): retention-days, default, description, required, type, inputs, a_relative_override_is_anchored_to_the_process_directory(), a_version_probe_that_times_out_is_not_a_missing_git() (+6 more)

### Community 114 - "Meslo and Ubuntu font licenses"
Cohesion: 0.21
Nodes (14): Apache License 2.0, assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice), assets/fonts/meslo-lgs-nf/NOTICE.txt (font licence notice), André Berg (copyright holder, 2009, 2010, 2013), assets/fonts/ubuntu/LICENCE.txt (font licence notice), assets/fonts/ubuntu-mono/LICENCE.txt (font licence notice), assets/fonts/ubuntu-sans/LICENCE.txt (font licence notice), Ubuntu (default interface face) (+6 more)

### Community 115 - "Syntax definitions: Apache 2.0"
Cohesion: 0.19
Nodes (14): Apache License 2.0, Caddy syntax, Crystal syntax, Idris2 syntax, Jsonnet syntax, lean4-unicode-input, lean4-unicode-input-component, Lean syntax (+6 more)

### Community 116 - "Home screenshot"
Cohesion: 0.16
Nodes (14): Card Close Button, Cthulhu App Icon, Current Branch Label, Dark Theme with Teal Accent, Detached HEAD State, Home Screen Screenshot, Last Commit Summary (subject and date), No Commits Yet State (+6 more)

### Community 117 - "Font catalogs (FONTS.md)"
Cohesion: 0.19
Nodes (11): assets/fonts/noto-color-emoji/OFL.txt (font licence notice), FONTS.md (bundled font faces map), Add a face procedure, Bundled font faces (assets/fonts/), Meslo LGS NF (default terminal face, prompt icons), Noto Color Emoji (emoji face), Terminal face catalog (TERMINAL_FACES), Face (+3 more)

### Community 118 - "Application icon"
Cohesion: 0.19
Nodes (13): Cthulhu Git app icon (512x512 SVG): the face of Cthulhu under water, with a beard of tentacles that branch and merge like a git graph, in a rounded-square frame, Tentacle beard: outer and inner tentacles on each side, each with its branch, and the central main and feature tentacles that branch and merge, Commit dots: 23 orange (#f05032) circles with a light highlight, placed along the tentacles, at their forks and joins, and at their tips, Cthulhu Git mark: green Cthulhu face with thick dark outlines (head, tentacle beard, glowing eyes, brows and commit dots) over a drop shadow, Eyes: slanted glowing eyes, orange (#f05032 glow) to pale yellow at the core, under heavy frowning brows, Foreground water: translucent haze, bubbles and a faint wave line drawn over the monster, Git branches and merges as a beard: the commit graph the tentacles draw, with main, feature and a second merge from the left, Head: domed green skull with symmetric dark wrinkles, light highlights, spots on both sides and dark eye sockets (+5 more)

### Community 119 - "Terminal PTY bridge"
Cohesion: 0.22
Nodes (7): Bridge, Closer, Notice, Color, Exited, Size, Write

### Community 120 - "Vendored terminal: changelog"
Cohesion: 0.19
Nodes (12): alacritty_terminal changelog, alacritty_terminal 0.26.0 (version vendored here), Options::hold replaced with Options::drain_on_exit (0.25.0), escape_args field on tty::Options (Windows argument escaping), ChildEvent::Exited and Event::ChildExit contain ExitStatus (breaking), 0.24.1: shell RCs not sourced on macOS; fixes to search, activation variables, PTY descriptors and ConPTY, CSI Ps I moves the cursor forward tabs (0.24.2), -q passed to login on macOS when ~/.hushlogin is present (+4 more)

### Community 121 - "Docs: reading a repository"
Cohesion: 0.17
Nodes (10): Git 2.15 declared minimum (init + symbolic-ref, checkout), Reading the repository (repo.rs), Branch switch (switch --no-guess, checkout before 2.23, no --force), Opening a repository no longer counts the commits of every branch, Repository suites (tests/repo.rs, tests/repo_states.rs), Cthulhu Git, Git 2.15 or newer on the machine (never bundled), GPL-3.0-or-later license (MIT up to release 0.0.10) (+2 more)

### Community 122 - "Test-writing skill and child helper"
Cohesion: 0.20
Nodes (7): write-a-test skill, egui_kittest conventions (role and label queries, click_accesskit, step()), proptest conventions (prop_assert!, 64 cases, failures as named rows), Test fixtures (hermetic repositories, git 2.15 floor, planted scripts), Uncommon glyph coverage (every bundled face draws every screen), assert_child_ok(), a_git_child_keeps_what_the_user_set_and_fills_in_the_rest()

### Community 123 - "Fake git launcher"
Cohesion: 0.27
Nodes (6): DiscoverInputs, inputs(), answer_version(), main(), read_sidecar(), sidecar()

### Community 124 - "Program start (main.rs)"
Cohesion: 0.27
Nodes (8): bin crate (src/main.rs, src/ui/), egui/eframe, a_folder_argument_becomes_absolute_and_a_flag_opens_nothing(), main(), startup_folder(), the_version_flag_is_exact(), version_flag(), window_icon()

### Community 125 - "Fake git fixtures"
Cohesion: 0.33
Nodes (7): compiled_launcher(), install_launcher(), plant_script(), plant_version(), sidecar(), windows_sh(), plant_windows_fake()

### Community 126 - "Repository view screenshot"
Cohesion: 0.31
Nodes (10): Repository view screenshot (cthulhu-demo), Author initials avatars with stacked co-authors, Bottom toolbar (Home, open folder, settings, branch switch, Fetch, Pull, terminal), Branches sidebar (visibility checkboxes, commit count, upstream status), Branch tags at branch tips, Co-authored-by trailers, Latest commit detail panel, Commit graph lanes colored per branch (+2 more)

### Community 127 - "Commit graph lanes"
Cohesion: 0.36
Nodes (8): BottomLane, kept_parents(), Lane, lane_waiting_for(), layout_row(), occupy(), RowCtx, tip_labels()

### Community 128 - "Avatar lookup steps"
Cohesion: 0.20
Nodes (10): Step, Ask, AskAsAuthor, AskElsewhere, Expire, Release, RemoveToken, SetToken (+2 more)

### Community 130 - "Terminal shutdown"
Cohesion: 0.25
Nodes (6): session_to_sweep(), should_signal(), signal_pid(), stop_session(), a_session_that_cannot_be_read_is_never_swept(), should_signal_refuses_init_and_this_process()

### Community 132 - "Terminal test cell marks"
Cohesion: 0.25
Nodes (6): Mark, Beam, mark(), Fill, Through, Under

### Community 133 - "Settings page list"
Cohesion: 0.29
Nodes (7): Page, About, Appearance, GitHubAuth, History, Terminal, PAGES

### Community 134 - "Vendored terminal: Alacritty README"
Cohesion: 0.38
Nodes (6): Alacritty README (shipped with the vendored alacritty_terminal crate), Alacritty (OpenGL terminal emulator), Alacritty released under the Apache License 2.0, alacritty.toml configuration locations, Requirements (OpenGL ES 2.0, ConPTY on Windows 10 1809), vtebench (terminal throughput benchmark)

### Community 136 - "Graph log parsing"
Cohesion: 0.40
Nodes (6): a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author(), a_record_separator_inside_the_subject_stays_in_the_summary(), malformed_graph_records_are_rejected(), parse_graph_log(), record(), record_with()

### Community 139 - "Syntax definitions: BSD 2-Clause"
Cohesion: 0.40
Nodes (5): Apache syntax, BSD 2-Clause License, COBOL syntax, Org mode syntax, zenburn theme

### Community 140 - "Vendored terminal: mode state"
Cohesion: 0.40
Nodes (4): ModeState, NotSupported, Reset, Set

### Community 141 - "Vendored terminal: OSC 52 clipboard"
Cohesion: 0.40
Nodes (5): Osc52, CopyPaste, Disabled, OnlyCopy, OnlyPaste

### Community 143 - "Departure Mono font"
Cohesion: 0.50
Nodes (4): assets/fonts/departure-mono/OFL.txt (font licence notice), Helena Zhang (copyright holder, 2022–2024), Departure Mono (drawn at 11 pt), DEPARTURE_SIZE

### Community 144 - "zizmor configuration"
Cohesion: 0.50
Nodes (3): rules, self-repository, disable

## Knowledge Gaps
- **280 isolated node(s):** `cthulhu-git`, `None`, `Tracking`, `Texts`, `Excerpt` (+275 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 994 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **18 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Keep off the runner's machine (settings, network, keychain, gh, shell)` connect `Terminal shell process tests` to `Avatar network workers`, `HTTP transport and limits`, `Background worker tests`, `GitHub sign-in (UI)`, `Settings documentation`, `Terminal widget`, `Rust skill: Microsoft guidelines`, `Test-writing skill and child helper`?**
  _High betweenness centrality (0.046) - this node is a cross-community bridge._
- **Are the 50 inferred relationships involving `Line` (e.g. with `screen_text()` and `select_hello()`) actually correct?**
  _`Line` has 50 INFERRED edges - model-reasoned connections that need verification._
- **What connects `cthulhu-git`, `None`, `Tracking` to the rest of the system?**
  _280 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Vendored terminal: Term handler` be split into smaller, more focused modules?**
  _Cohesion score 0.03450778037571555 - nodes in this community are weakly interconnected._
- **Why does `M-MOCKABLE-SYSCALLS (file, network, clock and entropy I/O is mockable)` connect `Rust skill: Microsoft guidelines` to `Terminal shell process tests`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Are the 91 inferred relationships involving `Column` (e.g. with `.grow_columns()` and `.shrink_columns()`) actually correct?**
  _`Column` has 91 INFERRED edges - model-reasoned connections that need verification._
- **Should `History table tests` be split into smaller, more focused modules?**
  _Cohesion score 0.06422687936607235 - nodes in this community are weakly interconnected._