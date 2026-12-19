# Graph Report - Cthulhu-Git  (2026-12-19)

## Corpus Check
- 109 files · ~186,265 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 19 file(s) not represented in the graph (top: .ttf 9, .toml 4, (none) 3)

## Summary
- 3391 nodes · 10103 edges · 128 communities (123 shown, 5 thin omitted)
- Extraction: 90% EXTRACTED · 10% INFERRED · 0% AMBIGUOUS · INFERRED: 997 edges (avg confidence: 0.82)
- Token cost: 344,098 input · 0 output

## Community Hubs (Navigation)
- Pruebas de la tabla de historial
- Pruebas de la ventana y workers
- Sesión y prompt del terminal
- Pruebas de red y Settings
- Seguridad de git (tests)
- Núcleo Git: repo y errores
- Disposición del grafo de commits
- Estados raros de repositorios
- Pantalla Home
- Autenticación GitHub (UI)
- Tests de historial y fetch
- Brillo de ramas en historial
- Pruebas de la vista de repo
- Tarjeta hover de commit
- Vista del repositorio abierto
- Descubrimiento de git
- Ejecución de git (exec)
- Transporte HTTP y límites
- Token GitHub e importación gh
- Parseo de log y diffs
- Widgets compartidos egui
- Cliente de la API GitHub
- Temas y paleta
- Fuentes de la interfaz
- Tests del archivo de settings
- Fixtures de integración git
- Teclado del terminal
- Pantalla Settings (UI)
- Pintado del terminal
- Almacén de secretos (keychain)
- Visor de diffs
- Estado de CthulhuApp
- Workflow build.yml (pasos)
- Mensajes de la app (ui/mod)
- Notas de versión 0.0.1–0.0.7
- Fetch, pull y switch
- Notas de versión 0.0.9
- Workflow CI (pasos)
- Resolución de avatares
- Matar procesos colgados (reap)
- Pintado de avatares e iniciales
- Soporte de tests UI
- Tests de descubrimiento de git
- Ciclo de vida del shell
- Ramas y upstreams
- Filas del historial
- Iconos Lucide de la UI
- Elección del shell del usuario
- Proptest de co-autores
- Script build.rs
- Widget Terminal
- Token solo hacia api.github.com
- URLs de avatares
- Pintado de carriles del grafo
- Reglas de AGENTS.md
- Interacción con el terminal (tests)
- Sincronización del grafo (app)
- Páginas de Settings
- Settings de la librería
- Documentación de settings
- Fuentes empaquetadas y licencias
- Workflow de advisories
- Servicio de avatares
- Guardado del token con aviso
- Columnas del historial
- Panel de cambios del commit
- Tareas en segundo plano
- Autores y co-autores
- Worker del keychain
- Carga de settings (tests)
- Acciones de la UI
- Invariantes de seguridad (docs)
- Workflow release (pasos)
- README: funciones de la app
- Proceso de publicación
- Puente PTY del terminal
- Workflow release (jobs)
- Fixtures de la vista de repo
- Resolutor de repos GitHub
- Estados de búsqueda de avatares
- Salida y estado de git
- Parseo de registros de commits
- Caché en disco de avatares
- Enum de iconos
- Tamaño del PTY
- Widgets de navegación temados
- Anchos de columnas del historial
- Caché de lecturas del hover
- Proptest de parsers git
- Tests del proceso hijo git
- Banner de sincronización
- Arranque (main.rs)
- Workflow CI (disparadores)
- Notas de versión 0.0.2–0.0.3
- Clasificación de fallos de git
- Repositorios recientes
- Documentación de fuentes
- Notas 0.0.8 y Meslo
- Build multiplataforma
- Ratón del terminal
- URLs remotas de GitHub
- Entradas de caché de avatares
- Captura y parada de hijos git
- Concurrencia de avatares
- Texturas del logo
- Botones con icono y texto
- Trabajos de sincronización
- Lectura acotada de pipes
- Selector de carpetas
- Botones de icono
- Guardado atómico de settings
- Carga de imágenes de avatar
- Vista previa del shell
- Icono de la aplicación
- Entradas de descubrimiento
- Hosts de avatares
- Settings ilegibles al abrir
- Cuerpo del commit
- Enum de páginas de Settings
- Inputs de build.yml
- Tiempos relativos
- Inputs de dispatch de build
- Configuración de zizmor
- Operaciones del keychain
- Información de About
- Durmientes setsid de test
- Paquete Cargo

## God Nodes (most connected - your core abstractions)
1. `GitError` - 97 edges
2. `Palette` - 77 edges
3. `CthulhuApp` - 75 edges
4. `harness()` - 60 edges
5. `Git` - 57 edges
6. `Screen` - 55 edges
7. `Action` - 53 edges
8. `OpenedRepo` - 51 edges
9. `Cthulhu Git 0.0.9 release notes` - 48 edges
10. `TokenError` - 46 edges

## Surprising Connections (you probably didn't know these)
- `Launch screen selection (CLI folder, then last repository, then Home)` --semantically_similar_to--> `Startup load (Settings::default_path, Settings::load_from)`  [INFERRED] [semantically similar]
  README.md → docs/SETTINGS.md
- `Settings schema rules (serde alias, unknown fields ignored, no secrets)` --semantically_similar_to--> `Token never in logs, errors, settings.json or accessibility tree; own copies wiped`  [INFERRED] [semantically similar]
  docs/SETTINGS.md → AGENTS.md
- `Settings stored as JSON in the per-user config folder` --semantically_similar_to--> `Per-OS settings.json location (directories::ProjectDirs)`  [INFERRED] [semantically similar]
  README.md → docs/SETTINGS.md
- `Releases published only by a v* tag` --semantically_similar_to--> `Tag-triggered release (only a pushed v* tag publishes)`  [INFERRED] [semantically similar]
  README.md → docs/HOW-TO-CHANGELOG.md
- `Bundled interface and terminal fonts listed in Settings → Appearance` --references--> `assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice)`  [INFERRED]
  docs/release-notes/v0.0.8.md → assets/fonts/meslo-lgs-nf/LICENSE.txt

## Import Cycles
- 1-file cycle: `src/ui/mod.rs -> src/ui/mod.rs`
- 1-file cycle: `src/ui/home.rs -> src/ui/home.rs`
- 1-file cycle: `src/ui/widgets.rs -> src/ui/widgets.rs`
- 1-file cycle: `src/git/reap.rs -> src/git/reap.rs`
- 1-file cycle: `src/github/http.rs -> src/github/http.rs`
- 1-file cycle: `src/ui/settings.rs -> src/ui/settings.rs`
- 2-file cycle: `src/git/graph.rs -> src/git/mod.rs -> src/git/graph.rs`
- 2-file cycle: `src/git/log.rs -> src/git/mod.rs -> src/git/log.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/remotes.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/repo.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/sync.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/branches.rs -> src/git/mod.rs -> src/git/branches.rs`
- 2-file cycle: `src/git/exec.rs -> src/git/mod.rs -> src/git/exec.rs`
- 2-file cycle: `src/ui/mod.rs -> src/ui/test_support.rs -> src/ui/mod.rs`
- 2-file cycle: `src/git/discover.rs -> src/git/mod.rs -> src/git/discover.rs`
- 2-file cycle: `src/git/discover.rs -> tests/common/discover_inputs.rs -> src/git/discover.rs`
- 2-file cycle: `src/git/glance.rs -> src/git/mod.rs -> src/git/glance.rs`
- 2-file cycle: `src/ui/home.rs -> src/ui/widgets.rs -> src/ui/home.rs`
- 2-file cycle: `src/ui/avatars.rs -> src/ui/mod.rs -> src/ui/avatars.rs`
- 2-file cycle: `src/github/client.rs -> src/github/mod.rs -> src/github/client.rs`

## Hyperedges (group relationships)
- **Security invariants enforced by tests** — agents_token_only_to_api_github, agents_token_never_exposed, agents_git_env_scrubbing, agents_hardened_git_prefix, agents_git_timeout_kill, agents_size_caps, agents_settings_integrity [EXTRACTED 1.00]
- **Theme resolution and application flow** — docs_themes_resolve, docs_themes_registry, docs_themes_apply, docs_themes_visuals, docs_themes_current, docs_themes_palette [EXTRACTED 1.00]
- **Tag-triggered release pipeline** — docs_how_to_changelog_tag_triggered_release, docs_how_to_changelog_release_notes_files, docs_how_to_changelog_checklist, github_workflows_ci, github_workflows_release, github_workflows_build [EXTRACTED 1.00]
- **Repository config never runs code: hardening of every git child across releases** — docs_release_notes_v0_0_1_non_mutating_git, docs_release_notes_v0_0_3_branch_read_without_status, docs_release_notes_v0_0_3_inherited_history_guard, docs_release_notes_v0_0_6_git_env_scrub, docs_release_notes_v0_0_8_no_textconv_no_ext_diff, docs_release_notes_v0_0_9_partial_clone_no_connect, docs_release_notes_v0_0_9_no_relative_path_programs, docs_release_notes_v0_0_9_writes_require_dotgit [INFERRED 0.85]
- **Where the GitHub token may go and how its copies are handled** — docs_release_notes_v0_0_5_github_auth_token, docs_release_notes_v0_0_6_picture_url_redaction, docs_release_notes_v0_0_6_keychain_call_timeout, docs_release_notes_v0_0_8_keychain_late_result_discard, docs_release_notes_v0_0_9_token_host_allowlist, docs_release_notes_v0_0_9_github_error_without_url, docs_release_notes_v0_0_9_token_wiping, docs_release_notes_v0_0_9_gh_absolute_paths [INFERRED 0.85]
- **Stopping git and the shell with every process they started** — docs_release_notes_v0_0_6_timeout_process_group_kill, docs_release_notes_v0_0_6_terminal_session_shutdown, docs_release_notes_v0_0_9_windows_process_tree_kill, docs_release_notes_v0_0_9_no_recycled_pid_signal, docs_release_notes_v0_0_9_terminal_restart [INFERRED 0.85]
- **Lucide-static UI icon set (ISC license, 24x24, stroke=currentColor so the UI can tint them)** — assets_icons_arrow_down_to_line, assets_icons_arrow_left, assets_icons_circle_user_round, assets_icons_cloud_download, assets_icons_folder, assets_icons_git_branch, assets_icons_github, assets_icons_house, assets_icons_info, assets_icons_key_round, assets_icons_panel_left, assets_icons_panel_right, assets_icons_settings, assets_icons_terminal, assets_icons_type, assets_icons_x [EXTRACTED 1.00]
- **Cthulhu-Git app icon composition: abyssal background, skull mark, git-branch tentacles with commits, clipped by the rounded frame** — assets_icon, assets_icon_underwater_background, assets_icon_cthulhu_git_mark, assets_icon_git_branches, assets_icon_icon_frame [EXTRACTED 1.00]

## Communities (128 total, 5 thin omitted)

### Community 0 - "Pruebas de la tabla de historial"
Cohesion: 0.07
Nodes (125): a_co_author_is_not_given_the_authors_picture(), a_lit_lane_asks_for_frames_only_while_it_is_visible_and_focused(), a_reload_keeps_the_chosen_commit_and_its_changes_only_while_it_can_still_come_back(), a_tag_name_that_fits_is_painted_whole(), a_thousand_commits_show_the_cap_and_only_the_rows_in_view(), ada_notes(), aligned_edges(), arrow_keys_walk_the_selection_past_the_visible_rows() (+117 more)

### Community 1 - "Pruebas de la ventana y workers"
Cohesion: 0.07
Nodes (91): What each test suite covers, a_file_on_the_command_line_opens_home_with_the_error(), a_folder_outside_a_repository_shows_its_error_where_it_was_picked(), a_missing_folder_on_the_command_line_opens_home_with_the_error(), a_repository_that_lost_its_git_folder_does_not_turn_into_the_one_around_it(), a_save_that_fails_shows_in_settings(), a_switch_shows_where_head_landed_and_what_git_said(), an_opening_folder_holds_every_screen() (+83 more)

### Community 2 - "Sesión y prompt del terminal"
Cohesion: 0.04
Nodes (51): a_session_that_cannot_be_read_is_never_swept(), alacritty_terminfo_installed(), cell_holds_prompt(), DETAIL_MIN_HEIGHT, DIM_FACTOR, grid_i32(), GridSize, INITIAL_FRACTION (+43 more)

### Community 3 - "Pruebas de red y Settings"
Cohesion: 0.06
Nodes (69): decode(), a_keychain_that_fails_leaves_the_token_to_be_removed(), a_saved_token_cannot_be_undone_back_into_the_field(), about_puts_the_copyright_opposite_copy_version_info(), about_shows_the_commit_and_a_repository_url_without_a_token(), appearance_and_terminal_offer_different_bundled_faces(), arb_issue_text(), assert_crc_matches_real_png() (+61 more)

### Community 4 - "Seguridad de git (tests)"
Cohesion: 0.07
Nodes (67): pull_ff_only(), assert_recorded_pid_is_dead(), a_finished_git_returns_while_a_grandchild_holds_stdout(), a_huge_rev_parse_output_is_refused_not_used_as_a_root(), a_repository_planted_in_a_clone_refuses_every_write(), assert_branch_graph_keeps_commit(), assert_child_opens(), assert_did_not_run() (+59 more)

### Community 5 - "Núcleo Git: repo y errores"
Cohesion: 0.06
Nodes (63): commit_count(), counts_are_unsigned_integers(), parse_count(), Git, GitError, Broken, Command, InsideGitDir (+55 more)

### Community 6 - "Disposición del grafo de commits"
Cohesion: 0.07
Nodes (63): Commit graph: one colored lane per checked branch, joining where histories meet, Neighboring branches get distinct graph colors; checked-out branch keeps the first, a_checked_main_is_principal_ahead_of_detached_head(), a_late_sidebar_row_repeats_a_slot_without_taking_the_principal_color(), a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author(), a_merge_opens_a_lane_and_shifts_the_ones_to_its_right(), a_parent_cycle_is_laid_out_once(), a_parent_outside_the_list_does_not_leave_a_dangling_lane() (+55 more)

### Community 7 - "Estados raros de repositorios"
Cohesion: 0.09
Nodes (39): switch_branch(), a_bare_repository_opens_at_its_git_dir(), a_corrupt_head_does_not_open(), a_detached_head_opens_whatever_git_warns(), a_detached_head_opens_when_its_history_is_broken(), a_folder_name_ending_in_cr_or_lf_keeps_its_root(), a_folder_that_may_not_be_entered_is_not_blamed_on_git(), a_folder_with_a_quote_and_a_space_opens() (+31 more)

### Community 8 - "Pantalla Home"
Cohesion: 0.08
Nodes (51): a_card_name_stops_before_its_remove_button(), a_card_shows_the_branch_the_commit_and_the_upstream(), a_short_window_scrolls_the_brand_to_its_last_banner(), BRANCH_ICON, branch_line(), brand_block(), BRAND_PANEL, card_body() (+43 more)

### Community 9 - "Autenticación GitHub (UI)"
Cohesion: 0.08
Nodes (37): authenticated_user(), GitHubUser, RateLimit, a_delete_clears_the_keychain_flag_only_when_it_worked(), a_failed_check_says_why(), a_failed_save_says_the_token_is_not_saved_and_keeps_the_flag(), a_saved_token_is_verified_once_against_the_user_endpoint(), a_saved_token_the_keychain_does_not_give_is_unread() (+29 more)

### Community 10 - "Tests de historial y fetch"
Cohesion: 0.12
Nodes (40): branch_graph(), HistoryGraph, commit_hover(), file_diff(), is_commit_oid(), latest_commit(), opened_history(), sidebar_tips() (+32 more)

### Community 11 - "Brillo de ramas en historial"
Cohesion: 0.04
Nodes (50): MAX_TIPS, AUTHOR_MIN, AVATAR, AVATAR_STEP, BRANCH_MIN, CELL_PAD, CHIP_ICON, CHIP_LIT_BOOST (+42 more)

### Community 12 - "Pruebas de la vista de repo"
Cohesion: 0.15
Nodes (41): ListedBranch, a_branch_named_like_an_option_is_passed_through_unchanged(), a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name(), assert_in_window(), assert_marked_current(), assert_no_checkout(), assert_only_checkout(), bottom_bar_buttons() (+33 more)

### Community 13 - "Tarjeta hover de commit"
Cohesion: 0.09
Nodes (35): a_plain_address_opens_mail_and_any_other_stays_text(), AUTHOR_AVATAR, avatar(), branch_chips(), CachedCommit, card(), CARD_WIDTH, CardContext (+27 more)

### Community 14 - "Vista del repositorio abierto"
Cohesion: 0.11
Nodes (37): upstream_line(), OpenedRepo, branch(), branch_menu(), branch_metrics(), branch_row(), branch_text(), branches_panel() (+29 more)

### Community 15 - "Descubrimiento de git"
Cohesion: 0.08
Nodes (39): Git discovery: CTHULHU_GIT, then PATH, then per-platform install locations, 'Git did not answer' when git --version takes too long; a Git that does not run is named with its error, inputs, a_relative_override_is_anchored_to_the_process_directory(), a_version_probe_that_times_out_is_not_a_missing_git(), anchored_override(), Candidates, duplicate_locations_are_searched_once() (+31 more)

### Community 16 - "Ejecución de git (exec)"
Cohesion: 0.06
Nodes (33): a_read_error_is_not_an_empty_success(), apple_suffix_is_not_read_as_a_version_component(), COMMAND_TIMEOUT, dubious_ownership_path(), echo_start(), env_names_match(), error_messages_name_the_override_variable(), format_not_found() (+25 more)

### Community 17 - "Transporte HTTP y límites"
Cohesion: 0.08
Nodes (23): a_body_over_the_cap_is_an_error_not_a_truncation(), a_read_error_is_not_a_short_body(), a_ureq_error_keeps_its_class_when_the_body_reader_wraps_it(), classify_io(), classify_ureq(), FakeTransport, HttpError, Connect (+15 more)

### Community 18 - "Token GitHub e importación gh"
Cohesion: 0.07
Nodes (30): GitHub Auth: optional read-only token in Keychain, Credential Manager or Secret Service, GitHub CLI token import skips non-executable files and looks in ~/.local/bin, Token page reports unsaved tokens and keychain failures truthfully, a_grandchild_holding_stdout_does_not_pin_the_wait(), a_hung_child_is_killed_after_the_timeout(), a_keychain_failure_keeps_its_reason_in_the_right_sentence(), a_keychain_whose_store_panicked_says_its_worker_stopped(), arb_token_input() (+22 more)

### Community 19 - "Parseo de log y diffs"
Cohesion: 0.08
Nodes (37): Co-authored-by trailers shown in the Author column (+N for more), DETAIL_FORMAT, FIELD_SEPARATOR, FileDiff, header_lines(), HOVER_FORMAT, hover_record(), hunk_starts() (+29 more)

### Community 20 - "Widgets compartidos egui"
Cohesion: 0.07
Nodes (19): FOLDER_BUSY, WINDOW_SIZE, a_centered_column_has_the_same_room_on_each_side(), ACTION_BUTTON, centered_column(), clipboard_toast_id(), CLIPBOARD_TOAST_LIFT, CLIPBOARD_TOAST_SECS (+11 more)

### Community 21 - "Cliente de la API GitHub"
Cohesion: 0.09
Nodes (34): a_rate_limit_or_server_error_is_retried_and_a_404_is_not(), ApiError, Forbidden, Http, Malformed, NotFound, RateLimited, Status (+26 more)

### Community 22 - "Temas y paleta"
Cohesion: 0.11
Nodes (26): THEMES.md (theme logic map), Add a theme procedure, Add a color role procedure, theme::apply (activates a theme in the egui context), theme::current (active theme for views), Dark theme (src/ui/theme/dark.rs THEME), Graph lane colors (index 0 principal branch, #3794FF in dark theme), Palette (named color roles) (+18 more)

### Community 23 - "Fuentes de la interfaz"
Cohesion: 0.10
Nodes (28): BUILTIN_TERMINAL_ID, DEFAULT_TERMINAL_ID, DEFAULT_UI_ID, definitions(), DEPARTURE_SIZE, EGUI_EMOJI_ID, every_face_pair_builds_both_chains_without_clobbering_the_other(), Face (+20 more)

### Community 24 - "Tests del archivo de settings"
Cohesion: 0.11
Nodes (22): Settings file: theme, last repository (reopened on launch) and recents, Settings saved by Windows Notepad load (UTF-8 BOM, null recents), strip_acls(), a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is(), a_directory_at_the_settings_path_is_an_error(), a_null_recent_list_loads_empty(), a_read_only_folder_is_a_write_error(), a_save_replaces_what_it_finds_without_writing_through_it() (+14 more)

### Community 25 - "Fixtures de integración git"
Cohesion: 0.09
Nodes (23): only_a_name_git_lists_lossy_is_said_to_be_not_utf8(), assert_opens(), assert_same_path(), canonical(), git_command(), git_output(), hermetic_git(), init_main() (+15 more)

### Community 26 - "Teclado del terminal"
Cohesion: 0.10
Nodes (30): alt_letter_key_is_redundant(), apply_key(), bracketed(), Clipboard, Copy, clipboard_key(), Paste, consumes() (+22 more)

### Community 27 - "Pantalla Settings (UI)"
Cohesion: 0.07
Nodes (30): ApiStatus, ABOUT_LOGO, account_line(), BAR_TITLE_SIZE, BETWEEN_CARDS, BODY_SIZE, BUTTON_MIN, COLUMN_SPACING (+22 more)

### Community 28 - "Pintado del terminal"
Cohesion: 0.09
Nodes (22): a_pointer_hits_the_cell_under_it(), alacritty_window_vars(), ansi_color(), cell_rect(), dim(), hit_at(), Mark, Beam (+14 more)

### Community 29 - "Almacén de secretos (keychain)"
Cohesion: 0.12
Nodes (17): discarded_error(), Panicking, perform_load(), revert_save(), SecretStore, store_error(), SystemKeychain, TokenError (+9 more)

### Community 30 - "Visor de diffs"
Cohesion: 0.09
Nodes (22): Changes list shows each file's name first, then its folder; renames read 'new name (was old path)', DiffKind, Added, Hunk, Meta, Removed, DiffLine, a_cut_patch_shows_the_notice_and_its_lines() (+14 more)

### Community 31 - "Estado de CthulhuApp"
Cohesion: 0.12
Nodes (8): Context, FontService, a_change_that_was_not_saved_goes_in_with_the_next_save(), avatar_cache_dir(), CthulhuApp, SettingsChange, the_folder_picked_in_the_dialog_opens(), the_keychain_flag_follows_the_token_into_the_settings_file()

### Community 32 - "Workflow build.yml (pasos)"
Cohesion: 0.08
Nodes (33): APPIMAGETOOL_VERSION, MACOSX_DEPLOYMENT_TARGET, TARGET, jobs, linux, macos, windows, env (+25 more)

### Community 33 - "Mensajes de la app (ui/mod)"
Cohesion: 0.10
Nodes (23): CommitDetail, a_save_keeps_what_another_window_wrote(), app_saving(), apply_refresh(), Asked, branch(), checked_when_opened(), checking_main_makes_it_the_principal_lane() (+15 more)

### Community 34 - "Notas de versión 0.0.1–0.0.7"
Cohesion: 0.11
Nodes (23): Cthulhu Git 0.0.1 release notes, Git 2.15 or newer required (never bundled), Linux packages need glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40), App icon in the Dock, Finder, Windows taskbar/Explorer and Linux menus, Release downloads: universal macOS dmg, Windows x86-64 zip, Linux AppImage, .deb, .rpm, .tar.gz with checksums.txt, Shows repository name, root folder and branch (no commits, detached HEAD), Unsigned macOS app (Open Anyway, or xattr -dr com.apple.quarantine), Cthulhu Git 0.0.4 release notes (+15 more)

### Community 35 - "Fetch, pull y switch"
Cohesion: 0.10
Nodes (23): Fetch the upstream and fast-forward-only Pull next to the current branch, a_unicode_space_git_accepts_is_a_legal_branch_name(), assert_switch_args(), branch_name_is_switchable(), checkout_args_end_the_options_before_the_branch(), checkout_args_reject_dotdot_newline_and_check_ref_format(), config_values(), fetch() (+15 more)

### Community 36 - "Notas de versión 0.0.9"
Cohesion: 0.07
Nodes (18): Switch the checked-out local branch: git switch --no-guess (Git 2.23+) or verified git checkout, Cthulhu Git 0.0.9 release notes, A disabled button says why on hover, Clear errors for an unreadable .git folder and for opening a .git folder itself, A folder that fails to open leaves the open repository on screen with the error, Window appears within a second, showing Home while a slow last repository opens, Fetch works with slash-named remotes; branches named like tags or HEAD open, Lit branch glow animates only while its lane is on screen and the window is in front (+10 more)

### Community 37 - "Workflow CI (pasos)"
Cohesion: 0.08
Nodes (31): uses, with, name, runs-on, steps, timeout-minutes, ACTIONLINT_VERSION, MACOSX_DEPLOYMENT_TARGET (+23 more)

### Community 38 - "Resolución de avatares"
Cohesion: 0.20
Nodes (28): gravatar_url(), auth_value(), a_commit_lookup_settles_the_person_unless_it_failed_for_now(), a_listing_that_fails_for_now_is_tried_again_for_the_next_person(), a_mailmapped_author_is_found_through_their_commit(), a_new_token_forgets_what_the_api_said(), a_new_token_lifts_a_rate_limit_pause(), a_paused_api_is_provisional_and_says_when_to_retry() (+20 more)

### Community 39 - "Matar procesos colgados (reap)"
Cohesion: 0.12
Nodes (20): descendant_pids(), group_leader(), is_descendant(), kill_descendants(), kill_group(), kill_group_of(), killing_the_group_after_the_leader_has_exited_stops_what_is_left(), MAX_PPID_STEPS (+12 more)

### Community 40 - "Pintado de avatares e iniciales"
Cohesion: 0.09
Nodes (15): a_person_keeps_one_color_and_people_spread_over_the_lanes(), first_letter(), IMAGE_TTL, initials(), initials_color(), initials_use_the_first_and_last_words(), MAX_DECODE_BYTES, MAX_SIDE (+7 more)

### Community 41 - "Soporte de tests UI"
Cohesion: 0.14
Nodes (18): shared_fake_script(), the_settings_folder_button_sits_right_of_home_and_browses(), about_info(), ActionLog, bar_buttons(), button_covering(), drive_settings(), hover_tooltip() (+10 more)

### Community 42 - "Tests de descubrimiento de git"
Cohesion: 0.21
Nodes (26): discover_with(), inputs(), a_git_that_does_not_run_is_named(), a_git_whose_stderr_a_setsid_helper_holds_returns_its_output_if_it_succeeded(), a_relative_override_runs_the_git_in_the_start_directory(), a_silent_git_on_path_is_skipped_for_the_next_one(), a_timed_out_version_probe_stops_its_setsid_grandchild(), an_override_without_a_usable_version_is_rejected() (+18 more)

### Community 43 - "Ciclo de vida del shell"
Cohesion: 0.13
Nodes (21): Unreadable, a_shell_is_resized_only_while_it_lives(), child_relative_shell_does_not_execute_a_planted_binary(), close_all(), close_all_stops_the_shell_before_it_returns(), closing_an_exited_shell_spares_the_process_that_took_its_pid(), dropped_shell_kills_a_job_that_left_the_session(), plain_sh() (+13 more)

### Community 44 - "Ramas y upstreams"
Cohesion: 0.15
Nodes (27): Branch, branches(), classify_upstream(), committer_time_is_unix_seconds_or_absent(), current_branch_is_first_and_unborn_is_inserted(), detached_head_marks_no_branch_current(), empty_output_is_no_branches(), FIELD_SEPARATOR (+19 more)

### Community 45 - "Filas del historial"
Cohesion: 0.20
Nodes (24): GraphRow, author_cell(), branch_chip(), BranchChip, clear_selected_commit(), click_commit(), elided(), focus_target_id() (+16 more)

### Community 46 - "Iconos Lucide de la UI"
Cohesion: 0.07
Nodes (19): arrow-down-to-line icon (Lucide v1.49.0, ISC): downward arrow onto a baseline, arrow-left icon (Lucide v1.49.0, ISC): left-pointing back arrow, circle-user-round icon (Lucide v1.49.0, ISC): user head and shoulders inside a circle (avatar), cloud-download icon (Lucide v1.49.0, ISC): cloud with a downward arrow, folder icon (Lucide v1.49.0, ISC): closed file folder, github icon (Lucide v1.0.0, ISC, older than the other icons' v1.49.0): Octocat head-and-tail outline, house icon (Lucide v1.49.0, ISC): house with a door (Home), info icon (Lucide v1.49.0, ISC): letter i inside a circle (+11 more)

### Community 47 - "Elección del shell del usuario"
Cohesion: 0.12
Nodes (26): assert_windows_shell(), bare_shell(), chosen_unix_shell(), chosen_unix_shell_with(), ensure_cwd(), env_name_is_safe(), HostOs, Linux (+18 more)

### Community 48 - "Proptest de co-autores"
Cohesion: 0.17
Nodes (18): arb_bytes(), arb_coauthor_line(), arb_commit(), arb_email_addr(), arb_field_name(), arb_key(), arb_oid(), arb_person() (+10 more)

### Community 49 - "Script build.rs"
Cohesion: 0.14
Nodes (21): embed_source_revision(), embed_windows_resources(), git_executable(), git_line(), GIT_PROGRAM, ICON_SVG, load_svg(), main() (+13 more)

### Community 50 - "Widget Terminal"
Cohesion: 0.15
Nodes (22): adopt_starting(), an_exited_shell_offers_a_restart_only_in_the_strip(), begin_shell(), begin_test_shell(), clamp_fraction(), drag_split(), exited_prompt(), focus_id() (+14 more)

### Community 51 - "Token solo hacia api.github.com"
Cohesion: 0.16
Nodes (18): a_redirect_chain_sends_the_token_only_to_the_api(), ALLOWED, allowed_host(), ALLOWED_HOSTS, API_HOST, API_VERSION, assert_token_only_on_api(), get() (+10 more)

### Community 52 - "URLs de avatares"
Cohesion: 0.12
Nodes (20): Author avatars from GitHub and Gravatar, cached, initials as fallback, A slow picture tries the next URL instead of being remembered as missing, Avatars asked again after a rate limit, server error or dropped connection; rate-limit wait capped at a day, api_avatars_get_the_size_parameter(), AVATAR_PX, cursor_agent_is_a_known_account(), direct_avatar_url(), github_user_avatar() (+12 more)

### Community 53 - "Pintado de carriles del grafo"
Cohesion: 0.20
Nodes (15): add_crest_disc(), add_crest_segment(), add_glow_disc(), add_glow_segment(), add_rings(), chip_fill(), content(), crest_color() (+7 more)

### Community 54 - "Reglas de AGENTS.md"
Cohesion: 0.09
Nodes (9): AGENTS.md (code, security and test rules), egui_kittest conventions (query_all_by_role_and_label, click_accesskit, step), Hermetic git fixtures (isolate, hermetic_git), Manual-only checks (folder dialog per OS, window look), memory_keychain() for GitHubAuth tests, plain_sh() and terminal::begin_test_shell test shells, write_executable for planted scripts (ETXTBSY under cargo test), CLAUDE.md (imports AGENTS.md) (+1 more)

### Community 55 - "Interacción con el terminal (tests)"
Cohesion: 0.25
Nodes (19): a_drag_selects_from_the_side_it_starts_on(), asked(), BUTTONS, check_sent(), click(), copied(), drag(), echo_strip() (+11 more)

### Community 56 - "Sincronización del grafo (app)"
Cohesion: 0.24
Nodes (20): a_failed_history_is_read_again_after_a_sync_that_worked(), a_failed_read_says_why_until_one_works(), a_history_adds_its_failure_to_the_banner_until_it_loads(), a_history_is_opening_only_while_a_branch_is_checked(), a_sync_result_lands_only_on_the_repository_that_ran_it(), an_opened_repository_shows_its_history_opening_at_once(), app_for_save(), going_back_from_a_failed_history_clears_it_and_asks_again() (+12 more)

### Community 57 - "Páginas de Settings"
Cohesion: 0.24
Nodes (21): about_logo(), about_page(), about_row(), appearance_page(), body(), card(), centered_text(), colored() (+13 more)

### Community 58 - "Settings de la librería"
Cohesion: 0.11
Nodes (10): lib crate (git/, github/, settings.rs; no egui), Window opens maximized first, then restores saved position, size and maximized state, FILE_NAME, has_interior_newline(), is_hidden(), MAX_FONT_NAME_BYTES, MAX_RECENT_REPOSITORIES, sanitize_font_name() (+2 more)

### Community 59 - "Documentación de settings"
Cohesion: 0.16
Nodes (17): SETTINGS.md (settings logic map), Add a setting procedure, eframe app.ron (window position, zoom, layout memory), Avatar cache (.img kept 7 days, .miss kept 1 day), Settings fields (theme, recents, sidebars, fonts, columns, avatars, token flag), Per-OS settings.json location (directories::ProjectDirs), CthulhuApp::font_preview (32-row preview shell), GitHubAuth keychain worker (Change::InKeychain) (+9 more)

### Community 60 - "Fuentes empaquetadas y licencias"
Cohesion: 0.16
Nodes (22): assets/fonts/aspekta/OFL.txt (font licence notice), Aspekta font (Reserved Font Name "Aspekta"), Ivo Dolenc (Aspekta copyright holder, 2025), assets/fonts/departure-mono/OFL.txt (font licence notice), Helena Zhang (copyright holder, 2022–2024), assets/fonts/ibm-plex-sans/OFL.txt (font licence notice), IBM Corp. (Plex copyright holder, 2017), IBM Plex font (Reserved Font Name "Plex") (+14 more)

### Community 61 - "Workflow de advisories"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group, jobs (+13 more)

### Community 62 - "Servicio de avatares"
Cohesion: 0.19
Nodes (12): RepoContext, a_disabled_service_never_queues_work(), a_lookup_ends_with_a_picture_a_miss_or_a_retry(), AvatarService, Job, lanterns(), lock(), pending() (+4 more)

### Community 63 - "Guardado del token con aviso"
Cohesion: 0.23
Nodes (8): a_late_save_does_not_overwrite_a_newer_delete(), a_save_does_not_write_when_the_stored_value_cannot_be_read(), a_saved_token_loads_until_it_is_deleted(), a_timed_out_save_never_keeps_its_token(), late_save(), Save, Prompted, Shelf

### Community 64 - "Columnas del historial"
Cohesion: 0.16
Nodes (19): a_column_dragged_to_its_minimum_stores_the_smallest_share(), a_narrow_panel_scrolls_instead_of_squeezing(), changing_one_column_never_changes_another(), column_mins(), ColumnLayout, divider_id(), empty_history(), header() (+11 more)

### Community 65 - "Panel de cambios del commit"
Cohesion: 0.18
Nodes (12): CommitFile, stats_from_files(), Changes, diff_pane(), DiffCache, file_counts(), file_list(), file_row() (+4 more)

### Community 66 - "Tareas en segundo plano"
Cohesion: 0.14
Nodes (7): Folder button on the repository and Settings bars opens the system dialog, History graph loads on a worker ('Opening history…') so bars are ready first, a_worker_that_panics_stops_and_wakes_the_window(), Stopped, Task<T>, Wake, Wake<T>

### Community 67 - "Autores y co-autores"
Cohesion: 0.17
Nodes (17): fold_as_recorded(), fold_co_authors_email_case_name_alias_and_empty_name(), fold_spec(), logical_lines(), match_coauthor_line(), norm_email(), parse_co_authors_crlf_tabs_case_duplicates_and_brackets(), parse_co_authors_very_long_line() (+9 more)

### Community 68 - "Worker del keychain"
Cohesion: 0.18
Nodes (14): CommitBook, Job, Keychain, KeychainReply, Finished, Loaded, lock(), perform_save() (+6 more)

### Community 69 - "Carga de settings (tests)"
Cohesion: 0.18
Nodes (14): a_bad_column_keeps_only_its_own_default(), bad_font_field_keeps_the_theme(), history_columns_round_trip_and_stay_independent(), hostile_font_ids_round_trip_and_unknown_names_stay_stored(), hostile_font_names_are_stored_sanitized(), loading_dedupes_and_caps_hand_edited_recents(), missing_and_unknown_fields_are_tolerated(), missing_flags_take_their_defaults_and_saved_ones_load_back() (+6 more)

### Community 70 - "Acciones de la UI"
Cohesion: 0.10
Nodes (20): home_action(), Action, Browse, Checkout, CloseSettings, Fetch, ForgetRecent, Home (+12 more)

### Community 71 - "Invariantes de seguridad (docs)"
Cohesion: 0.13
Nodes (14): Branch switch (git switch --no-guess, checkout before 2.23), Co-authored-by trailer parsing (VS Code style), Cthulhu Git desktop Git client (Rust, egui/eframe), CTHULHU_GIT override variable, Fetch and fast-forward pull, Finding Git (discover.rs candidate search), Git layer (src/git/, no GUI dependency), Git timeouts (1 s version, 60 s reads, 3 min writes) (+6 more)

### Community 72 - "Workflow release (pasos)"
Cohesion: 0.12
Nodes (19): ACTIONLINT_VERSION, steps, env, name, run, shell, uses, with (+11 more)

### Community 73 - "README: funciones de la app"
Cohesion: 0.16
Nodes (14): README.md (Cthulhu Git overview), Commit hover card (VS Code Source Control Graph style), Cross-target checks (ring needs a target C compiler), GitHub Auth (optional read-only fine-grained token), GitHub API rate-limit handling (x-ratelimit-reset waits), History table (resizable columns, author and co-author avatars), Home screen (recent repository cards, Open repository), Network and privacy (avatar and GitHub API requests) (+6 more)

### Community 74 - "Proceso de publicación"
Cohesion: 0.16
Nodes (16): HOW-TO-CHANGELOG.md (release notes and publishing), Release checklist (PR, CI, merge, tag, watch), Recovering from a failed Release workflow, Keep a Changelog sections (Added, Changed, Deprecated, Removed, Fixed, Security), Release notes files (docs/release-notes/<tag>.md), Semantic Versioning tags (annotated vMAJOR.MINOR.PATCH matching Cargo.toml), Release notes template, concurrency (+8 more)

### Community 75 - "Puente PTY del terminal"
Cohesion: 0.14
Nodes (9): Bridge, Closer, Notice, Color, Copy, Exited, Size, Write (+1 more)

### Community 76 - "Workflow release (jobs)"
Cohesion: 0.11
Nodes (18): needs, uses, with, TAG, jobs, build, publish, verify (+10 more)

### Community 77 - "Fixtures de la vista de repo"
Cohesion: 0.25
Nodes (17): commit(), a_bidi_branch_name_stays_inside_the_bottom_bar(), a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window(), every_control_has_an_accessible_name(), fetch_and_pull_sit_beside_the_branch_name(), leaving_the_terminal_any_way_reads_the_repository_again(), the_terminal_divider_shows_the_resize_cursor_under_the_pointer(), changes_modal() (+9 more)

### Community 78 - "Resolutor de repos GitHub"
Cohesion: 0.21
Nodes (7): GitHubRepo, Answer, Found, Later, Settled, AvatarResolver, RepoState

### Community 79 - "Estados de búsqueda de avatares"
Cohesion: 0.11
Nodes (18): End, Missing, MissingWithoutRepo, Picture, RetryLater, RetryNow, Lookup, LOOKUPS (+10 more)

### Community 80 - "Salida y estado de git"
Cohesion: 0.19
Nodes (12): a_git_child_never_prompts_on_the_terminal(), apply_child_path(), capture_in(), command(), git_child_path(), git_child_path_drops_relative_entries_and_appends_missing_extras(), GitOutput, joined() (+4 more)

### Community 81 - "Parseo de registros de commits"
Cohesion: 0.18
Nodes (17): commit_glance_reads_the_date_and_the_whole_subject(), is_local_stamp(), parse_commit_glance(), is_oid(), parse_graph_record(), parse_parents(), a_long_message_is_cut_on_a_character_and_a_long_diff_says_so(), a_unit_separator_inside_the_author_name_stays_in_the_name() (+9 more)

### Community 82 - "Caché en disco de avatares"
Cohesion: 0.23
Nodes (11): avatar_cache_does_not_follow_temp_symlink(), Cached, Image, Miss, Unknown, DiskCache, fresh(), temporary_cache_path() (+3 more)

### Community 83 - "Enum de iconos"
Cohesion: 0.12
Nodes (17): Icon, ArrowDownToLine, ArrowLeft, CircleUserRound, CloudDownload, Folder, GitBranch, GitHub (+9 more)

### Community 84 - "Tamaño del PTY"
Cohesion: 0.18
Nodes (13): child_can_be_resized(), clamp_cell_px(), conpty_program(), fits_alacritty(), grid_metrics(), Metrics, only_a_running_child_can_be_resized(), px() (+5 more)

### Community 85 - "Widgets de navegación temados"
Cohesion: 0.23
Nodes (7): choice_builtin(), choice_row(), nav_button(), specimen_row(), Palette, bar_frame(), selectable_row()

### Community 86 - "Anchos de columnas del historial"
Cohesion: 0.17
Nodes (12): HistoryColumns, .RANGE, lenient_columns(), Column, .ALL, Author, Branch, Graph (+4 more)

### Community 87 - "Caché de lecturas del hover"
Cohesion: 0.25
Nodes (8): a_failed_read_is_asked_again_after_a_good_sync_or_a_while(), a_refresh_asks_again_and_shows_the_old_answer_meanwhile(), Cached, Failed, Pending, Ready, Reads<K, V, W>, the_cache_forgets_the_oldest_commits()

### Community 88 - "Proptest de parsers git"
Cohesion: 0.17
Nodes (8): Proptest conventions (prop_assert!, 64 cases, PROPTEST_CASES), short_oid(), short_oid_is_twelve_characters(), arb_stderr(), arb_text(), arb_version_input(), proptest_config(), short_oid_never_splits_a_character()

### Community 89 - "Tests del proceso hijo git"
Cohesion: 0.22
Nodes (12): a_git_that_cannot_start_is_not_blamed_on_the_folder(), a_hung_git_is_killed_with_its_children_after_the_timeout(), child_records_git_no_lazy_fetch(), git_no_lazy_fetch_is_set_without_overriding_a_parent_value(), link_fake(), missing_workdir_is_not_a_spawn_error(), record_git_runs(), reexec_lazy() (+4 more)

### Community 90 - "Banner de sincronización"
Cohesion: 0.19
Nodes (9): browse_opens_one_dialog_beside_the_last_repository(), left_behind(), run_sync(), SyncCommand, Checkout, Fetch, Pull, Reload (+1 more)

### Community 91 - "Arranque (main.rs)"
Cohesion: 0.22
Nodes (8): bin crate (main.rs, ui/; egui window), Launch arguments starting with '-' (Finder's -psn_…) ignored, finder_process_serial_number_is_not_a_repository_path(), main(), startup_folder(), version_flag(), version_flag_is_exact_so_main_can_exit_before_the_leading_dash_rule(), window_icon()

### Community 92 - "Workflow CI (disparadores)"
Cohesion: 0.14
Nodes (13): Check commands (fmt, clippy, test, deny, shear), concurrency, cancel-in-progress, group, env, CARGO_TERM_COLOR, RUST_BACKTRACE, name (+5 more)

### Community 93 - "Notas de versión 0.0.2–0.0.3"
Cohesion: 0.20
Nodes (10): safe.directory hint: shows the git config command to trust another user's repository, Cthulhu Git 0.0.2 release notes, One swappable dark theme for all screens, Git view: repository name, branch, latest commit, collapsible history, Home button, History listing: up to 1000 commits newest first, 12-character hash and summary, Home view: Open repository… folder dialog and ten most recent repositories, Cthulhu Git 0.0.3 release notes, Bare repositories open; folder names ending in a newline open as that folder (+2 more)

### Community 94 - "Clasificación de fallos de git"
Cohesion: 0.22
Nodes (13): a_dubious_path_outside_cwd_is_not_offered(), classify_failure(), dubious_ownership_reports_repository_root(), encloses(), NotARepository, UnsafeRepository, host_abs(), is_not_a_repository_message() (+5 more)

### Community 95 - "Repositorios recientes"
Cohesion: 0.21
Nodes (8): default_author_avatars(), default_path_is_the_settings_file_the_readme_names(), default_terminal_hidden(), forgetting_the_last_repository_or_a_recent(), non_unicode_roots_are_not_remembered(), recents_are_capped(), remember_moves_to_front_without_duplicates(), Settings

### Community 96 - "Documentación de fuentes"
Cohesion: 0.32
Nodes (11): every_interface_face_draws_* glyph tests, FONTS.md (bundled font faces map), Add a face procedure, Bundled font faces (assets/fonts/), FontService::sync (installs both choices with one set_fonts), Noto Color Emoji (in front of egui's Noto Emoji), fonts::resolve_terminal (fallback meslo-lgs-nf; builtin monospace), fonts::resolve_ui (unknown id falls back to ubuntu) (+3 more)

### Community 97 - "Notas 0.0.8 y Meslo"
Cohesion: 0.18
Nodes (9): Apache License 2.0, assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice), assets/fonts/meslo-lgs-nf/NOTICE.txt (font licence notice), André Berg (copyright holder, 2009, 2010, 2013), Cthulhu Git 0.0.8 release notes, A .git gitfile pointing nowhere is reported as not a repository, also on Git 2.56, Dock launch with no locale gets UTF-8 in the terminal environment, Meslo LGS NF (default terminal font) (+1 more)

### Community 98 - "Build multiplataforma"
Cohesion: 0.17
Nodes (12): Linux glibc 2.39 baseline (Ubuntu 24.04 runner), Release assets (dmg, zip, AppImage, deb, rpm, tar.gz, checksums.txt), env, CARGO_TERM_COLOR, LABEL, RESVG_VERSION, name, on (+4 more)

### Community 99 - "Ratón del terminal"
Cohesion: 0.26
Nodes (8): button_code(), CellHit, handle_pointer(), motion_code(), mouse_report(), mouse_reports_take_the_encoding_the_program_asked_for(), report(), scroll_or_report()

### Community 100 - "URLs remotas de GitHub"
Cohesion: 0.32
Nodes (12): builds_links(), github_authority(), github_repo(), is_github_host(), parse_github_url(), parses_the_github_url_forms(), picks_upstream_then_origin_then_the_first_github_remote(), rejects_other_hosts_and_unsafe_paths() (+4 more)

### Community 101 - "Entradas de caché de avatares"
Cohesion: 0.22
Nodes (10): a_miss_counts_for_the_token_it_was_read_under(), a_new_token_forgets_only_what_it_may_change(), Entry, Missing, MissingWithoutRepo, Pending, Ready, Retry (+2 more)

### Community 102 - "Captura y parada de hijos git"
Cohesion: 0.23
Nodes (11): capture(), classify_spawn_error(), NotADirectory, Spawn, UnreadableFolder, has_exited(), output_limit(), reap() (+3 more)

### Community 103 - "Concurrencia de avatares"
Cohesion: 0.20
Nodes (7): Net, Reply, LimitEnded, Picture, Status, TimedOut, Shared

### Community 104 - "Texturas del logo"
Cohesion: 0.24
Nodes (3): app_logo(), logo_texture(), paint_icon()

### Community 105 - "Botones con icono y texto"
Cohesion: 0.33
Nodes (7): hover_tip_frame(), icon_button_min_size(), icon_button_width(), icon_text_button(), icon_text_button_width(), icon_text_min_size(), show_hover_tip()

### Community 106 - "Trabajos de sincronización"
Cohesion: 0.20
Nodes (8): JobError, Git, SyncJob, SyncKind, Checkout, Fetch, Pull, SyncOutcome

### Community 107 - "Lectura acotada de pipes"
Cohesion: 0.36
Nodes (7): abandoned_reader_error(), CappedRead, finish_both(), pending_reader(), PendingRead, reader_abandoned(), recv_reader()

### Community 109 - "Botones de icono"
Cohesion: 0.50
Nodes (4): icon_button(), icon_button_blocked(), icon(), tinted()

### Community 110 - "Guardado atómico de settings"
Cohesion: 0.29
Nodes (4): SettingsError, Parse, Write, write_atomically()

### Community 111 - "Carga de imágenes de avatar"
Cohesion: 0.29
Nodes (7): Done, load(), Loaded, Image, Missing, MissingWithoutRepo, RetryAt

### Community 112 - "Vista previa del shell"
Cohesion: 0.36
Nodes (7): page_id(), preview_hit_id(), preview_view_id(), shell_preview(), terminal_row_height(), the_shell_preview_fits_the_prompt_block_and_keeps_the_pointer(), preview_line_count()

### Community 113 - "Icono de la aplicación"
Cohesion: 0.33
Nodes (7): Cthulhu-Git app icon (512x512 SVG 'Cthulhu-Git submarino fusionado': the Cthulhu-Git mark set in an abyssal underwater scene inside a rounded-square frame), Cthulhu-Git mark: green tentacled Cthulhu skull with glowing Git-orange (#f05032) eyes, dark brow, nose, cheek plates and a root-like beard, with drop shadow, Git-branch tentacles: trunk, inner/outer branches, fronds and forks drawn as a commit graph, with 27 orange (#f05032) commit circles at the nodes, Icon frame: 496x496 rounded square (x/y 8..504 of 512, rx 94) that clips the scene and carries a faint border, macOS app icon (1024x1024 SVG that embeds icon.svg scaled onto Apple's icon grid), Underwater background scene: teal abyss gradient, deep halo, light rays, wave lines, fractal-noise water texture, bubbles, seabed with rocks, vignette, git-branch icon (Lucide v1.49.0, ISC): a branch curving off a vertical trunk between two commit circles

### Community 114 - "Entradas de descubrimiento"
Cohesion: 0.29
Nodes (5): DiscoverInputs, from_env_skips_usr_bin_git_only_on_macos(), Git, path_skips_from_env(), supported()

### Community 115 - "Hosts de avatares"
Cohesion: 0.29
Nodes (6): Host, host(), Api, ApiWithToken, Avatar, Gravatar

### Community 116 - "Settings ilegibles al abrir"
Cohesion: 0.33
Nodes (5): a_failed_load_says_why_settings_will_not_be_saved(), blocked_load_path(), failed_load_never_overwrites_settings_file(), loaded_settings(), Unreadable<'a>

### Community 117 - "Cuerpo del commit"
Cohesion: 0.40
Nodes (6): commit_body(), CommitBody, DetailDate, Failed, Known, Pending

### Community 118 - "Enum de páginas de Settings"
Cohesion: 0.33
Nodes (6): Page, About, Appearance, GitHubAuth, History, Terminal

### Community 119 - "Inputs de build.yml"
Cohesion: 0.40
Nodes (5): retention-days, default, description, required, type

### Community 120 - "Tiempos relativos"
Cohesion: 0.60
Nodes (5): relative_time(), relative_times_read_naturally(), assert_monotonic_seconds(), relative_time_larger_differences_do_not_shrink(), time_rank()

### Community 121 - "Inputs de dispatch de build"
Cohesion: 0.50
Nodes (4): label, description, required, type

### Community 122 - "Configuración de zizmor"
Cohesion: 0.50
Nodes (3): rules, self-repository, disable

### Community 123 - "Operaciones del keychain"
Cohesion: 0.50
Nodes (4): Kind, Delete, Load, Save

## Knowledge Gaps
- **181 isolated node(s):** `cthulhu-git`, `None`, `Tracking`, `NotFound`, `NoAnswer` (+176 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 709 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **5 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `What each test suite covers` connect `Pruebas de la ventana y workers` to `Pruebas de la tabla de historial`, `Sesión y prompt del terminal`, `Pruebas de red y Settings`, `Seguridad de git (tests)`, `Estados raros de repositorios`, `Tests de historial y fetch`, `Pruebas de la vista de repo`, `Descubrimiento de git`, `Ejecución de git (exec)`, `Token GitHub e importación gh`, `Cliente de la API GitHub`, `Tests del archivo de settings`, `Resolución de avatares`, `Tests de descubrimiento de git`, `Proptest de co-autores`, `Token solo hacia api.github.com`, `Reglas de AGENTS.md`, `Settings de la librería`, `Proptest de parsers git`, `Tests del proceso hijo git`?**
  _High betweenness centrality (0.079) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Palette` (e.g. with `paint_card()` and `recent_cards()`) actually correct?**
  _`Palette` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `cthulhu-git`, `None`, `Tracking` to the rest of the system?**
  _181 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Pruebas de la tabla de historial` be split into smaller, more focused modules?**
  _Cohesion score 0.06744057490326147 - nodes in this community are weakly interconnected._
- **Why does `GitError` connect `Núcleo Git: repo y errores` to `Seguridad de git (tests)`, `Disposición del grafo de commits`, `Estados raros de repositorios`, `Tests de historial y fetch`, `Tarjeta hover de commit`, `Descubrimiento de git`, `Ejecución de git (exec)`, `Parseo de log y diffs`, `Fixtures de integración git`, `Visor de diffs`, `Estado de CthulhuApp`, `Mensajes de la app (ui/mod)`, `Fetch, pull y switch`, `Tests de descubrimiento de git`, `Ramas y upstreams`, `Sincronización del grafo (app)`, `Salida y estado de git`, `Caché de lecturas del hover`, `Proptest de parsers git`, `Tests del proceso hijo git`, `Clasificación de fallos de git`, `Captura y parada de hijos git`, `Trabajos de sincronización`, `Entradas de descubrimiento`?**
  _High betweenness centrality (0.051) - this node is a cross-community bridge._
- **Are the 13 inferred relationships involving `CthulhuApp` (e.g. with `assert_opening_history()` and `assert_second_repo_without_first()`) actually correct?**
  _`CthulhuApp` has 13 INFERRED edges - model-reasoned connections that need verification._
- **Should `Pruebas de la ventana y workers` be split into smaller, more focused modules?**
  _Cohesion score 0.06885456885456885 - nodes in this community are weakly interconnected._