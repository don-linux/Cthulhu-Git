# Graph Report - Cthulhu-Git  (2026-12-19)

## Corpus Check
- 109 files · ~186,220 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 19 file(s) not represented in the graph (top: .ttf 9, .toml 4, (none) 3)

## Summary
- 3386 nodes · 10076 edges · 120 communities (116 shown, 4 thin omitted)
- Extraction: 90% EXTRACTED · 10% INFERRED · 0% AMBIGUOUS · INFERRED: 996 edges (avg confidence: 0.82)
- Token cost: 344,098 input · 0 output

## Graph Freshness
- Built from commit: `f6f14275`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Pruebas de la tabla de historial
- Pruebas de la ventana y workers
- Tests de historial y fetch
- Versión de git
- Lectura acotada de pipes
- Hilos de fondo y selector de carpetas
- Brillo de ramas en historial
- Guardado atómico de settings
- Entradas de descubrimiento
- Enum de páginas de Settings
- Pruebas de la vista de repo
- Tarjeta hover de commit
- Vista del repositorio abierto
- Descubrimiento de git
- Transporte HTTP y límites
- Guardado seguro del token
- Sesión y prompt del terminal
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
- Pruebas de red y Settings
- Panel de cambios y diffs
- Ciclo de vida de CthulhuApp
- Mensajes de la app (ui/mod)
- Fetch, pull y switch
- Resolución de avatares
- Seguridad de git (tests)
- Servicio de avatares (UI)
- Soporte de tests UI
- Ciclo de vida del shell
- Ramas y upstreams
- Filas del historial
- Elección del shell del usuario
- Proptest de co-autores
- Núcleo Git: repo y errores
- Widget Terminal
- Token solo hacia api.github.com
- Pintado de carriles del grafo
- Interacción con el terminal (tests)
- Sincronización del grafo (app)
- Páginas de Settings
- Disposición del grafo de commits
- Guardado del token con aviso
- Columnas del historial
- Token e importación de gh
- Tareas en segundo plano
- Autores y co-autores
- Keychain y sus trabajos
- Estados raros de repositorios
- Acciones y pantalla Home
- Puente PTY del terminal
- Resolutor de repos GitHub
- Estados de búsqueda de avatares
- Pantalla Home
- Salida y estado de git
- Elección de ramas del grafo
- Caché en disco de avatares
- Enum de iconos
- Tamaño del PTY
- Widgets de navegación temados
- Anchos de columnas del historial
- Caché de lecturas del hover
- Autenticación GitHub (UI)
- Órdenes de sincronización
- Chips de rama del historial
- Límite de la API en Settings
- Ratón del terminal
- URLs remotas de GitHub
- Captura y parada de hijos git
- Parseo de la versión de git
- Lectura con tope de salida
- Botones con icono y texto
- Botones de icono
- Error de CTHULHU_GIT inválido
- Inputs de build.yml
- Inputs de dispatch de build
- Configuración de zizmor
- Paquete Cargo
- Ejecución de git (exec)
- Parseo de log y diffs
- Workflow build.yml (pasos)
- Workflow CI (pasos y entorno)
- Matar procesos colgados (reap)
- Tests de descubrimiento de git
- Iconos Lucide de la UI
- Script build.rs
- URLs de avatares
- Reglas de AGENTS.md
- Workflow de advisories
- Carga y guardado de settings
- Workflow release (pasos)
- Proceso de publicación
- Workflow release (jobs)
- Apertura de repos y banner
- Proptest de parsers git
- Tests del proceso hijo git
- Arranque (main.rs)
- Workflow CI (disparadores)
- Workflow CI (job checks)
- Workflow CI (matriz de tests)
- Workflow release (publicación)
- Ramas del grafo (notas)
- Icono de la aplicación
- Notas de versión 0.0.1–0.0.5
- Notas de versión 0.0.9
- Notas de versión 0.0.7
- Documentación de settings
- Fuentes empaquetadas y licencias
- Notas 0.0.6: avatares y token
- Invariantes de seguridad (docs)
- README: funciones de la app
- Notas 0.0.8 y Meslo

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
- `Settings schema rules (serde alias, unknown fields ignored, no secrets)` --semantically_similar_to--> `Token never in logs, errors, settings.json or accessibility tree; own copies wiped`  [INFERRED] [semantically similar]
  docs/SETTINGS.md → AGENTS.md
- `Settings stored as JSON in the per-user config folder` --semantically_similar_to--> `Per-OS settings.json location (directories::ProjectDirs)`  [INFERRED] [semantically similar]
  README.md → docs/SETTINGS.md
- `Launch screen selection (CLI folder, then last repository, then Home)` --semantically_similar_to--> `Startup load (Settings::default_path, Settings::load_from)`  [INFERRED] [semantically similar]
  README.md → docs/SETTINGS.md
- `Bundled interface and terminal fonts listed in Settings → Appearance` --references--> `assets/fonts/meslo-lgs-nf/LICENSE.txt (font licence notice)`  [INFERRED]
  docs/release-notes/v0.0.8.md → assets/fonts/meslo-lgs-nf/LICENSE.txt
- `Releases published only by a v* tag` --semantically_similar_to--> `Tag-triggered release (only a pushed v* tag publishes)`  [INFERRED] [semantically similar]
  README.md → docs/HOW-TO-CHANGELOG.md

## Import Cycles
- 1-file cycle: `src/ui/mod.rs -> src/ui/mod.rs`
- 1-file cycle: `src/github/http.rs -> src/github/http.rs`
- 1-file cycle: `src/ui/settings.rs -> src/ui/settings.rs`
- 1-file cycle: `src/ui/widgets.rs -> src/ui/widgets.rs`
- 1-file cycle: `src/ui/home.rs -> src/ui/home.rs`
- 1-file cycle: `src/git/reap.rs -> src/git/reap.rs`
- 2-file cycle: `src/ui/mod.rs -> src/ui/test_support.rs -> src/ui/mod.rs`
- 2-file cycle: `src/git/graph.rs -> src/git/mod.rs -> src/git/graph.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/remotes.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/repo.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/mod.rs -> src/git/sync.rs -> src/git/mod.rs`
- 2-file cycle: `src/git/log.rs -> src/git/mod.rs -> src/git/log.rs`
- 2-file cycle: `src/git/exec.rs -> src/git/mod.rs -> src/git/exec.rs`
- 2-file cycle: `src/git/discover.rs -> tests/common/discover_inputs.rs -> src/git/discover.rs`
- 2-file cycle: `src/git/discover.rs -> src/git/mod.rs -> src/git/discover.rs`
- 2-file cycle: `src/git/branches.rs -> src/git/mod.rs -> src/git/branches.rs`
- 2-file cycle: `src/github/client.rs -> src/github/mod.rs -> src/github/client.rs`
- 2-file cycle: `src/github/http.rs -> src/github/mod.rs -> src/github/http.rs`
- 2-file cycle: `src/github/mod.rs -> src/github/token.rs -> src/github/mod.rs`
- 2-file cycle: `src/github/mod.rs -> src/github/resolver.rs -> src/github/mod.rs`

## Hyperedges (group relationships)
- **Security invariants enforced by tests** — agents_token_only_to_api_github, agents_token_never_exposed, agents_git_env_scrubbing, agents_hardened_git_prefix, agents_git_timeout_kill, agents_size_caps, agents_settings_integrity [EXTRACTED 1.00]
- **Cthulhu-Git app icon composition: abyssal background, skull mark, git-branch tentacles with commits, clipped by the rounded frame** — assets_icon, assets_icon_underwater_background, assets_icon_cthulhu_git_mark, assets_icon_git_branches, assets_icon_icon_frame [EXTRACTED 1.00]
- **Tag-triggered release pipeline** — docs_how_to_changelog_tag_triggered_release, docs_how_to_changelog_release_notes_files, docs_how_to_changelog_checklist, github_workflows_ci, github_workflows_release, github_workflows_build [EXTRACTED 1.00]
- **Theme resolution and application flow** — docs_themes_resolve, docs_themes_registry, docs_themes_apply, docs_themes_visuals, docs_themes_current, docs_themes_palette [EXTRACTED 1.00]
- **Lucide-static UI icon set (ISC license, 24x24, stroke=currentColor so the UI can tint them)** — assets_icons_arrow_down_to_line, assets_icons_arrow_left, assets_icons_circle_user_round, assets_icons_cloud_download, assets_icons_folder, assets_icons_git_branch, assets_icons_github, assets_icons_house, assets_icons_info, assets_icons_key_round, assets_icons_panel_left, assets_icons_panel_right, assets_icons_settings, assets_icons_terminal, assets_icons_type, assets_icons_x [EXTRACTED 1.00]
- **Stopping git and the shell with every process they started** — docs_release_notes_v0_0_6_timeout_process_group_kill, docs_release_notes_v0_0_6_terminal_session_shutdown, docs_release_notes_v0_0_9_windows_process_tree_kill, docs_release_notes_v0_0_9_no_recycled_pid_signal, docs_release_notes_v0_0_9_terminal_restart [INFERRED 0.85]
- **Repository config never runs code: hardening of every git child across releases** — docs_release_notes_v0_0_1_non_mutating_git, docs_release_notes_v0_0_3_branch_read_without_status, docs_release_notes_v0_0_3_inherited_history_guard, docs_release_notes_v0_0_6_git_env_scrub, docs_release_notes_v0_0_8_no_textconv_no_ext_diff, docs_release_notes_v0_0_9_partial_clone_no_connect, docs_release_notes_v0_0_9_no_relative_path_programs, docs_release_notes_v0_0_9_writes_require_dotgit [INFERRED 0.85]
- **Where the GitHub token may go and how its copies are handled** — docs_release_notes_v0_0_5_github_auth_token, docs_release_notes_v0_0_6_picture_url_redaction, docs_release_notes_v0_0_6_keychain_call_timeout, docs_release_notes_v0_0_8_keychain_late_result_discard, docs_release_notes_v0_0_9_token_host_allowlist, docs_release_notes_v0_0_9_github_error_without_url, docs_release_notes_v0_0_9_token_wiping, docs_release_notes_v0_0_9_gh_absolute_paths [INFERRED 0.85]

## Communities (120 total, 4 thin omitted)

### Community 0 - "Pruebas de la tabla de historial"
Cohesion: 0.06
Nodes (136): HistoryGraph, CommitHover, DiffKind, DiffLine, FileDiff, Edge, LaneRow, PaintedText (+128 more)

### Community 1 - "Pruebas de la ventana y workers"
Cohesion: 0.07
Nodes (89): AppSettings, GitRepo, FakeGit, GraphCase, HistoryHit, a_file_on_the_command_line_opens_home_with_the_error(), a_folder_outside_a_repository_shows_its_error_where_it_was_picked(), a_missing_folder_on_the_command_line_opens_home_with_the_error() (+81 more)

### Community 10 - "Tests de historial y fetch"
Cohesion: 0.12
Nodes (38): Fixture, commit_hover(), file_diff(), is_commit_oid(), latest_commit(), sidebar_tips(), a_branch_whose_name_or_hash_is_also_a_tag_head_or_file_still_opens(), a_file_patch_holds_only_that_files_lines() (+30 more)

### Community 107 - "Lectura acotada de pipes"
Cohesion: 0.36
Nodes (7): CappedRead, PendingRead, abandoned_reader_error(), finish_both(), pending_reader(), reader_abandoned(), recv_reader()

### Community 108 - "Hilos de fondo y selector de carpetas"
Cohesion: 0.13
Nodes (4): FolderPicker, Context, scan_glances(), the_folder_picked_in_the_dialog_opens()

### Community 11 - "Brillo de ramas en historial"
Cohesion: 0.04
Nodes (52): FocusTarget, a_lit_branch_shows_on_a_row_by_its_dot_or_a_line(), AUTHOR_MIN, AVATAR, AVATAR_STEP, BRANCH_MIN, CELL_PAD, CHIP_ICON (+44 more)

### Community 110 - "Guardado atómico de settings"
Cohesion: 0.20
Nodes (5): SettingsError, save_lock(), Parse, Write, write_atomically()

### Community 114 - "Entradas de descubrimiento"
Cohesion: 0.29
Nodes (5): DiscoverInputs, from_env_skips_usr_bin_git_only_on_macos(), Git, path_skips_from_env(), supported()

### Community 118 - "Enum de páginas de Settings"
Cohesion: 0.33
Nodes (6): Page, About, Appearance, GitHubAuth, History, Terminal

### Community 12 - "Pruebas de la vista de repo"
Cohesion: 0.13
Nodes (51): ListedBranch, PaintedText, RepoDrive, commit(), a_bidi_branch_name_stays_inside_the_bottom_bar(), a_branch_named_like_an_option_is_passed_through_unchanged(), a_listed_branch_shows_its_lane_color_and_its_counts_under_its_name(), assert_in_window() (+43 more)

### Community 13 - "Tarjeta hover de commit"
Cohesion: 0.08
Nodes (40): GraphBranch, GraphRow, GraphTrace, CachedCommit, CardContext, HoverCache, Segment, row_span() (+32 more)

### Community 14 - "Vista del repositorio abierto"
Cohesion: 0.08
Nodes (47): Upstream, CommitStats, CommitBody, DetailDate, SyncOffer, ViewState, Gone, None (+39 more)

### Community 15 - "Descubrimiento de git"
Cohesion: 0.08
Nodes (38): Candidates, RemoveDir, inputs, a_relative_override_is_anchored_to_the_process_directory(), a_version_probe_that_times_out_is_not_a_missing_git(), anchored_override(), duplicate_locations_are_searched_once(), EXE_NAME (+30 more)

### Community 17 - "Transporte HTTP y límites"
Cohesion: 0.08
Nodes (21): HttpError, HttpResponse, Transport, UreqTransport, Offline, UserEndpoint, AdasCommit, a_body_over_the_cap_is_an_error_not_a_truncation() (+13 more)

### Community 18 - "Guardado seguro del token"
Cohesion: 0.08
Nodes (32): CommitBook, KeychainReply, Performed, SecretStore, a_keychain_failure_keeps_its_reason_in_the_right_sentence(), arb_token_input(), discarded_error(), find_gh() (+24 more)

### Community 2 - "Sesión y prompt del terminal"
Cohesion: 0.04
Nodes (51): GridSize, a_session_that_cannot_be_read_is_never_swept(), alacritty_terminfo_installed(), cell_holds_prompt(), conpty_program(), DETAIL_MIN_HEIGHT, DIM_FACTOR, grid_i32() (+43 more)

### Community 20 - "Widgets compartidos egui"
Cohesion: 0.09
Nodes (16): ClipboardToast, FOLDER_BUSY, WINDOW_SIZE, a_centered_column_has_the_same_room_on_each_side(), ACTION_BUTTON, bar_frame(), centered_column(), clipboard_toast_id() (+8 more)

### Community 21 - "Cliente de la API GitHub"
Cohesion: 0.08
Nodes (35): ApiError, ApiUser, CommitAccount, CommitIdents, FetchError, GitHubUser, Ident, ListedCommit (+27 more)

### Community 22 - "Temas y paleta"
Cohesion: 0.12
Nodes (26): Theme, THEME, apply(), apply_sets_visuals_and_current(), by_id(), DEFAULT_THEME, GRAPH_LANE_COUNT, resolve() (+18 more)

### Community 23 - "Fuentes de la interfaz"
Cohesion: 0.08
Nodes (39): Face, BUILTIN_TERMINAL_ID, DEFAULT_TERMINAL_ID, DEFAULT_UI_ID, definitions(), DEPARTURE_SIZE, EGUI_EMOJI_ID, every_face_pair_builds_both_chains_without_clobbering_the_other() (+31 more)

### Community 24 - "Tests del archivo de settings"
Cohesion: 0.11
Nodes (22): Finish, RestoreMode, strip_acls(), a_corrupt_or_mistyped_file_is_a_parse_error_left_as_is(), a_directory_at_the_settings_path_is_an_error(), a_null_recent_list_loads_empty(), a_read_only_folder_is_a_write_error(), a_save_replaces_what_it_finds_without_writing_through_it() (+14 more)

### Community 25 - "Fixtures de integración git"
Cohesion: 0.09
Nodes (23): TempRepo, only_a_name_git_lists_lossy_is_said_to_be_not_utf8(), write_executable(), assert_opens(), assert_recorded_pid_is_dead(), git_command(), git_output(), hermetic_git() (+15 more)

### Community 26 - "Teclado del terminal"
Cohesion: 0.14
Nodes (20): Clipboard, alt_letter_key_is_redundant(), Copy, clipboard_key(), consumes(), control_code(), csi_tilde(), cursor_key() (+12 more)

### Community 27 - "Pantalla Settings (UI)"
Cohesion: 0.07
Nodes (30): Specimen, ABOUT_LOGO, BAR_TITLE_SIZE, BETWEEN_CARDS, BODY_SIZE, BUTTON_MIN, COLUMN_SPACING, field_font() (+22 more)

### Community 28 - "Pintado del terminal"
Cohesion: 0.09
Nodes (21): Mark, alacritty_window_vars(), ansi_color(), cell_rect(), close_all(), dim(), Beam, mark() (+13 more)

### Community 29 - "Almacén de secretos (keychain)"
Cohesion: 0.18
Nodes (12): SystemKeychain, TokenError, Unreadable, store_error(), Failed, GhNotFound, GhNoToken, GhTimedOut (+4 more)

### Community 3 - "Pruebas de red y Settings"
Cohesion: 0.06
Nodes (70): FontChoice, SettingsHarness, a_keychain_that_fails_leaves_the_token_to_be_removed(), a_saved_token_cannot_be_undone_back_into_the_field(), about_puts_the_copyright_opposite_copy_version_info(), about_shows_the_commit_and_a_repository_url_without_a_token(), appearance_and_terminal_offer_different_bundled_faces(), arb_issue_text() (+62 more)

### Community 30 - "Panel de cambios y diffs"
Cohesion: 0.09
Nodes (20): CommitFile, Changes, DiffCache, a_cut_patch_shows_the_notice_and_its_lines(), a_long_line_scrolls_to_its_end(), diff_pane(), file_counts(), file_list() (+12 more)

### Community 31 - "Ciclo de vida de CthulhuApp"
Cohesion: 0.13
Nodes (10): FontService, CthulhuApp, GlanceMsg, GlanceScan, GraphLoad, Opening, SettingsChange, SyncJob (+2 more)

### Community 33 - "Mensajes de la app (ui/mod)"
Cohesion: 0.09
Nodes (27): CommitDetail, Settings, Asked, JobError, OpenResult, Refreshed, SyncOutcome, Unreadable (+19 more)

### Community 35 - "Fetch, pull y switch"
Cohesion: 0.11
Nodes (21): FetchRequest, SwitchKind, SwitchRequest, a_unicode_space_git_accepts_is_a_legal_branch_name(), assert_switch_args(), branch_name_is_switchable(), checkout_args_end_the_options_before_the_branch(), checkout_args_reject_dotdot_newline_and_check_ref_format() (+13 more)

### Community 38 - "Resolución de avatares"
Cohesion: 0.19
Nodes (29): AvatarQuery, Candidates, RepoContext, gravatar_url(), auth_value(), a_commit_lookup_settles_the_person_unless_it_failed_for_now(), a_listing_that_fails_for_now_is_tried_again_for_the_next_person(), a_mailmapped_author_is_found_through_their_commit() (+21 more)

### Community 4 - "Seguridad de git (tests)"
Cohesion: 0.08
Nodes (63): ChildCheck, Fixture, pull_ff_only(), a_finished_git_returns_while_a_grandchild_holds_stdout(), a_huge_rev_parse_output_is_refused_not_used_as_a_root(), a_repository_planted_in_a_clone_refuses_every_write(), assert_branch_graph_keeps_commit(), assert_child_opens() (+55 more)

### Community 40 - "Servicio de avatares (UI)"
Cohesion: 0.05
Nodes (45): AvatarService, Done, Entry, Job, Loaded, Net, Shared, MAX_BODY (+37 more)

### Community 41 - "Soporte de tests UI"
Cohesion: 0.12
Nodes (23): ActionLog, FixtureCommit, a_long_name_fills_the_bar_and_a_bidi_summary_stays_inside_the_minimum_window(), the_settings_folder_button_sits_right_of_home_and_browses(), about_info(), bar_buttons(), button_covering(), drive_settings() (+15 more)

### Community 43 - "Ciclo de vida del shell"
Cohesion: 0.14
Nodes (22): InputState, ShellSession, StartingShell, a_shell_is_resized_only_while_it_lives(), apply_key(), bracketed(), child_relative_shell_does_not_execute_a_planted_binary(), close_all_stops_the_shell_before_it_returns() (+14 more)

### Community 44 - "Ramas y upstreams"
Cohesion: 0.17
Nodes (24): Branch, ParsedRef, classify_upstream(), committer_time_is_unix_seconds_or_absent(), counts_are_unsigned_integers(), current_branch_is_first_and_unborn_is_inserted(), detached_head_marks_no_branch_current(), empty_output_is_no_branches() (+16 more)

### Community 45 - "Filas del historial"
Cohesion: 0.24
Nodes (22): FocusedCell, LitBranch, RowContext, author_cell(), clear_selected_commit(), click_commit(), divider_id(), focus_target_id() (+14 more)

### Community 47 - "Elección del shell del usuario"
Cohesion: 0.10
Nodes (29): HostOs, ShellArgv, TerminalError, assert_windows_shell(), bare_shell(), chosen_unix_shell(), chosen_unix_shell_with(), ensure_cwd() (+21 more)

### Community 48 - "Proptest de co-autores"
Cohesion: 0.13
Nodes (25): GeneratedCommit, arb_bytes(), arb_coauthor_line(), arb_commit(), arb_email_addr(), arb_field_name(), arb_key(), arb_oid() (+17 more)

### Community 5 - "Núcleo Git: repo y errores"
Cohesion: 0.08
Nodes (62): Git, GitError, CommitGlance, Divergence, RepoGlance, Remote, Head, RepoInfo (+54 more)

### Community 50 - "Widget Terminal"
Cohesion: 0.13
Nodes (27): Terminal, adopt_starting(), an_exited_shell_offers_a_restart_only_in_the_strip(), begin_shell(), begin_test_shell(), clamp_fraction(), drag_split(), end_test_shell() (+19 more)

### Community 51 - "Token solo hacia api.github.com"
Cohesion: 0.13
Nodes (21): FakeTransport, Reply, Request, a_redirect_chain_sends_the_token_only_to_the_api(), ALLOWED, allowed_host(), ALLOWED_HOSTS, API_HOST (+13 more)

### Community 53 - "Pintado de carriles del grafo"
Cohesion: 0.20
Nodes (15): LaneGlow, Ribbon, add_crest_disc(), add_crest_segment(), add_glow_disc(), add_glow_segment(), add_rings(), chip_fill() (+7 more)

### Community 55 - "Interacción con el terminal (tests)"
Cohesion: 0.22
Nodes (21): Row, Strip, a_drag_selects_from_the_side_it_starts_on(), asked(), BUTTONS, check_sent(), click(), Paste (+13 more)

### Community 56 - "Sincronización del grafo (app)"
Cohesion: 0.16
Nodes (13): Screen, a_failed_history_is_read_again_after_a_sync_that_worked(), a_history_adds_its_failure_to_the_banner_until_it_loads(), going_back_from_a_failed_history_clears_it_and_asks_again(), Stopped, load_history(), opening_a_repository_does_not_wait_for_the_history_of_the_last(), repo_on_screen() (+5 more)

### Community 57 - "Páginas de Settings"
Cohesion: 0.19
Nodes (22): AboutInfo, about_logo(), about_page(), about_row(), appearance_page(), body(), card(), centered_text() (+14 more)

### Community 6 - "Disposición del grafo de commits"
Cohesion: 0.08
Nodes (46): BottomLane, ExtraParent, GraphCommit, GraphTip, Lane, Layout, RowCtx, a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author() (+38 more)

### Community 63 - "Guardado del token con aviso"
Cohesion: 0.22
Nodes (9): Prompted, Shelf, a_keychain_whose_store_panicked_says_its_worker_stopped(), a_late_save_does_not_overwrite_a_newer_delete(), a_save_does_not_write_when_the_stored_value_cannot_be_read(), a_saved_token_loads_until_it_is_deleted(), a_timed_out_save_never_keeps_its_token(), late_save() (+1 more)

### Community 64 - "Columnas del historial"
Cohesion: 0.25
Nodes (12): ColumnLayout, a_column_dragged_to_its_minimum_stores_the_smallest_share(), a_narrow_panel_scrolls_instead_of_squeezing(), changing_one_column_never_changes_another(), column_mins(), layout_columns(), layout_survives_zero_and_odd_inputs(), mins() (+4 more)

### Community 65 - "Token e importación de gh"
Cohesion: 0.16
Nodes (12): Token, a_grandchild_holding_stdout_does_not_pin_the_wait(), a_hung_child_is_killed_after_the_timeout(), gh_cli_token(), only_a_gh_that_succeeds_gives_a_token(), parse_trims_and_refuses_what_cannot_be_a_token(), perform_load(), run_with_timeout() (+4 more)

### Community 66 - "Tareas en segundo plano"
Cohesion: 0.13
Nodes (11): Reads, State, Stopped, Task, Wake, Failed, Loading, Ready (+3 more)

### Community 67 - "Autores y co-autores"
Cohesion: 0.26
Nodes (11): Person, fold_as_recorded(), fold_co_authors_email_case_name_alias_and_empty_name(), author_and_co_authors(), email_key(), fold_with_recorded(), folding_a_million_author_aliases_keeps_every_email(), parse_co_authors() (+3 more)

### Community 68 - "Keychain y sus trabajos"
Cohesion: 0.19
Nodes (7): Job, Keychain, Kind, Panicking, Delete, Load, Save

### Community 7 - "Estados raros de repositorios"
Cohesion: 0.09
Nodes (39): ModeRestore, Repo, switch_branch(), a_bare_repository_opens_at_its_git_dir(), a_corrupt_head_does_not_open(), a_detached_head_opens_whatever_git_warns(), a_detached_head_opens_when_its_history_is_broken(), a_folder_name_ending_in_cr_or_lf_keeps_its_root() (+31 more)

### Community 70 - "Acciones y pantalla Home"
Cohesion: 0.10
Nodes (34): HomeState, Action, brand_block(), recent_cards(), remember_brand(), show(), show_brand(), show_narrow() (+26 more)

### Community 75 - "Puente PTY del terminal"
Cohesion: 0.13
Nodes (9): Bridge, Closer, Notice, Color, Copy, Exited, Size, Write (+1 more)

### Community 78 - "Resolutor de repos GitHub"
Cohesion: 0.21
Nodes (9): CommitAccounts, GitHubRepo, Answer, AvatarResolver, RepoState, commit_accounts(), Found, Later (+1 more)

### Community 79 - "Estados de búsqueda de avatares"
Cohesion: 0.07
Nodes (28): End, Host, Lookup, Reply, Step, Missing, MissingWithoutRepo, Picture (+20 more)

### Community 8 - "Pantalla Home"
Cohesion: 0.08
Nodes (44): Facts, Glance, Setup, a_card_name_stops_before_its_remove_button(), a_card_shows_the_branch_the_commit_and_the_upstream(), a_short_window_scrolls_the_brand_to_its_last_banner(), BRANCH_ICON, branch_line() (+36 more)

### Community 80 - "Salida y estado de git"
Cohesion: 0.19
Nodes (12): GitOutput, a_git_child_never_prompts_on_the_terminal(), apply_child_path(), capture_in(), command(), git_child_path(), git_child_path_drops_relative_entries_and_appends_missing_extras(), joined() (+4 more)

### Community 81 - "Elección de ramas del grafo"
Cohesion: 0.24
Nodes (16): GraphCandidate, a_checked_main_is_principal_ahead_of_detached_head(), a_late_sidebar_row_repeats_a_slot_without_taking_the_principal_color(), an_unchecked_checkout_falls_back_to_main_then_master_then_trunk(), choice(), detached_head_is_principal_when_no_default_branch_is_checked(), equal_committer_times_keep_the_earlier_sidebar_row(), graph_tips() (+8 more)

### Community 82 - "Caché en disco de avatares"
Cohesion: 0.22
Nodes (13): Cached, DiskCache, a_miss_counts_for_the_token_it_was_read_under(), avatar_cache_does_not_follow_temp_symlink(), Image, Miss, Unknown, fresh() (+5 more)

### Community 83 - "Enum de iconos"
Cohesion: 0.11
Nodes (17): Icon, ArrowDownToLine, ArrowLeft, CircleUserRound, CloudDownload, Folder, GitBranch, GitHub (+9 more)

### Community 84 - "Tamaño del PTY"
Cohesion: 0.14
Nodes (13): Metrics, a_pointer_hits_the_cell_under_it(), child_can_be_resized(), clamp_cell_px(), fits_alacritty(), grid_metrics(), only_a_running_child_can_be_resized(), px() (+5 more)

### Community 85 - "Widgets de navegación temados"
Cohesion: 0.27
Nodes (6): Palette, choice_builtin(), choice_row(), nav_button(), specimen_row(), selectable_row()

### Community 86 - "Anchos de columnas del historial"
Cohesion: 0.15
Nodes (12): HistoryColumns, Column, HistoryOutput, .RANGE, lenient_columns(), .ALL, Author, Branch (+4 more)

### Community 87 - "Caché de lecturas del hover"
Cohesion: 0.25
Nodes (8): Cached, a_failed_read_is_asked_again_after_a_good_sync_or_a_while(), a_refresh_asks_again_and_shows_the_old_answer_meanwhile(), Failed, Pending, Ready, Reads<K, V, W>, the_cache_forgets_the_oldest_commits()

### Community 9 - "Autenticación GitHub (UI)"
Cohesion: 0.09
Nodes (34): Change, Env, GitHubAuth, Notice, Outcome, Stored, a_delete_clears_the_keychain_flag_only_when_it_worked(), a_failed_check_says_why() (+26 more)

### Community 90 - "Órdenes de sincronización"
Cohesion: 0.13
Nodes (11): SyncCommand, SyncKind, left_behind(), run_sync(), Checkout, Fetch, Pull, Reload (+3 more)

### Community 93 - "Chips de rama del historial"
Cohesion: 0.27
Nodes (7): BranchChip, branch_chip(), elided(), ordered_branches(), scaled(), text_cell(), the_checked_out_branch_is_labeled_before_the_others()

### Community 96 - "Límite de la API en Settings"
Cohesion: 0.36
Nodes (6): RateLimit, ApiStatus, SettingsView, account_line(), requests_left(), the_account_line_follows_the_token_and_the_newest_count()

### Community 99 - "Ratón del terminal"
Cohesion: 0.29
Nodes (9): CellHit, button_code(), handle_pointer(), hit_at(), motion_code(), mouse_report(), mouse_reports_take_the_encoding_the_program_asked_for(), report() (+1 more)

### Community 100 - "URLs remotas de GitHub"
Cohesion: 0.32
Nodes (12): builds_links(), github_authority(), github_repo(), is_github_host(), parse_github_url(), parses_the_github_url_forms(), picks_upstream_then_origin_then_the_first_github_remote(), rejects_other_hosts_and_unsafe_paths() (+4 more)

### Community 102 - "Captura y parada de hijos git"
Cohesion: 0.23
Nodes (11): capture(), classify_spawn_error(), NotADirectory, Spawn, UnreadableFolder, has_exited(), output_limit(), reap() (+3 more)

### Community 103 - "Parseo de la versión de git"
Cohesion: 0.33
Nodes (6): apple_suffix_is_not_read_as_a_version_component(), parses_plain_version(), parses_windows_suffix(), release_candidate_does_not_meet_the_floor(), version(), version_floor_is_2_15()

### Community 104 - "Lectura con tope de salida"
Cohesion: 0.40
Nodes (3): a_read_error_is_not_an_empty_success(), output_over_the_cap_is_cut_at_the_cap_and_flagged(), read_capped()

### Community 105 - "Botones con icono y texto"
Cohesion: 0.31
Nodes (9): hover_tip_frame(), icon_button(), icon_button_blocked(), icon_button_min_size(), icon_button_width(), icon_text_button(), icon_text_button_width(), icon_text_min_size() (+1 more)

### Community 109 - "Botones de icono"
Cohesion: 0.36
Nodes (3): icon(), paint_icon(), tinted()

### Community 119 - "Inputs de build.yml"
Cohesion: 0.40
Nodes (5): retention-days, default, description, required, type

### Community 121 - "Inputs de dispatch de build"
Cohesion: 0.50
Nodes (4): label, description, required, type

### Community 122 - "Configuración de zizmor"
Cohesion: 0.50
Nodes (3): rules, self-repository, disable

### Community 16 - "Ejecución de git (exec)"
Cohesion: 0.08
Nodes (35): a_dubious_path_outside_cwd_is_not_offered(), classify_failure(), COMMAND_TIMEOUT, dubious_ownership_path(), dubious_ownership_reports_repository_root(), echo_start(), encloses(), env_names_match() (+27 more)

### Community 19 - "Parseo de log y diffs"
Cohesion: 0.06
Nodes (52): is_oid(), parse_graph_record(), parse_parents(), a_long_message_is_cut_on_a_character_and_a_long_diff_says_so(), a_unit_separator_inside_the_author_name_stays_in_the_name(), commit_detail_keeps_a_nul_inside_the_message(), commit_detail_lists_co_authors_without_the_author(), commit_tags() (+44 more)

### Community 32 - "Workflow build.yml (pasos)"
Cohesion: 0.06
Nodes (42): env, APPIMAGETOOL_VERSION, CARGO_TERM_COLOR, LABEL, MACOSX_DEPLOYMENT_TARGET, RESVG_VERSION, TARGET, jobs (+34 more)

### Community 37 - "Workflow CI (pasos y entorno)"
Cohesion: 0.20
Nodes (14): steps, ACTIONLINT_VERSION, MACOSX_DEPLOYMENT_TARGET, env, if, name, run, shell (+6 more)

### Community 39 - "Matar procesos colgados (reap)"
Cohesion: 0.11
Nodes (20): descendant_pids(), group_leader(), is_descendant(), kill_descendants(), kill_group(), kill_group_of(), killing_the_group_after_the_leader_has_exited_stops_what_is_left(), MAX_PPID_STEPS (+12 more)

### Community 42 - "Tests de descubrimiento de git"
Cohesion: 0.17
Nodes (29): discover_with(), inputs(), become_setsid_sleeper(), a_git_that_does_not_run_is_named(), a_git_whose_stderr_a_setsid_helper_holds_returns_its_output_if_it_succeeded(), a_relative_override_runs_the_git_in_the_start_directory(), a_silent_git_on_path_is_skipped_for_the_next_one(), a_timed_out_version_probe_stops_its_setsid_grandchild() (+21 more)

### Community 46 - "Iconos Lucide de la UI"
Cohesion: 0.07
Nodes (21): app_logo(), HOVER_TIP_GAP, ICON_SIZE, logo_texture(), LOGO_TEXTURE_ID, TEXTURE_SIZE, arrow-down-to-line icon (Lucide v1.49.0, ISC): downward arrow onto a baseline, arrow-left icon (Lucide v1.49.0, ISC): left-pointing back arrow (+13 more)

### Community 49 - "Script build.rs"
Cohesion: 0.14
Nodes (20): embed_source_revision(), embed_windows_resources(), git_executable(), git_line(), GIT_PROGRAM, ICON_SVG, load_svg(), main() (+12 more)

### Community 52 - "URLs de avatares"
Cohesion: 0.19
Nodes (13): api_avatars_get_the_size_parameter(), AVATAR_PX, cursor_agent_is_a_known_account(), direct_avatar_url(), github_user_avatar(), gravatar_hashes_the_normalized_address(), KNOWN_ACCOUNTS, noreply_addresses_with_an_id_go_straight_to_the_avatar_host() (+5 more)

### Community 54 - "Reglas de AGENTS.md"
Cohesion: 0.07
Nodes (12): egui_kittest conventions (query_all_by_role_and_label, click_accesskit, step), every_interface_face_draws_* glyph tests, Hermetic git fixtures (isolate, hermetic_git), lib crate (git/, github/, settings.rs; no egui), Manual-only checks (folder dialog per OS, window look), memory_keychain() for GitHubAuth tests, Proptest conventions (prop_assert!, 64 cases, PROPTEST_CASES), plain_sh() and terminal::begin_test_shell test shells (+4 more)

### Community 61 - "Workflow de advisories"
Cohesion: 0.09
Nodes (21): name, runs-on, steps, timeout-minutes, concurrency, cancel-in-progress, group, jobs (+13 more)

### Community 69 - "Carga y guardado de settings"
Cohesion: 0.08
Nodes (29): a_bad_column_keeps_only_its_own_default(), bad_font_field_keeps_the_theme(), default_author_avatars(), default_path_is_the_settings_file_the_readme_names(), default_terminal_hidden(), FILE_NAME, forgetting_the_last_repository_or_a_recent(), has_interior_newline() (+21 more)

### Community 72 - "Workflow release (pasos)"
Cohesion: 0.12
Nodes (19): ACTIONLINT_VERSION, steps, env, name, run, shell, uses, with (+11 more)

### Community 74 - "Proceso de publicación"
Cohesion: 0.16
Nodes (16): concurrency, group, env, CARGO_TERM_COLOR, name, on, push, tags (+8 more)

### Community 76 - "Workflow release (jobs)"
Cohesion: 0.18
Nodes (11): needs, uses, with, TAG, jobs, build, verify, env (+3 more)

### Community 77 - "Apertura de repos y banner"
Cohesion: 0.25
Nodes (11): a_failed_read_says_why_until_one_works(), a_history_is_opening_only_while_a_branch_is_checked(), a_sync_result_lands_only_on_the_repository_that_ran_it(), an_opened_repository_shows_its_history_opening_at_once(), app_for_save(), browse_opens_one_dialog_beside_the_last_repository(), leaving_the_terminal_while_a_job_runs_reads_again_after_it(), refreshed() (+3 more)

### Community 88 - "Proptest de parsers git"
Cohesion: 0.16
Nodes (9): short_oid(), short_oid_is_twelve_characters(), SHORT_OID_LEN, arb_stderr(), arb_text(), arb_version_input(), proptest_config(), short_oid_never_splits_a_character() (+1 more)

### Community 89 - "Tests del proceso hijo git"
Cohesion: 0.20
Nodes (12): a_git_that_cannot_start_is_not_blamed_on_the_folder(), a_hung_git_is_killed_with_its_children_after_the_timeout(), child_records_git_no_lazy_fetch(), git_no_lazy_fetch_is_set_without_overriding_a_parent_value(), link_fake(), missing_workdir_is_not_a_spawn_error(), record_git_runs(), reexec_lazy() (+4 more)

### Community 91 - "Arranque (main.rs)"
Cohesion: 0.24
Nodes (7): finder_process_serial_number_is_not_a_repository_path(), main(), startup_folder(), version_flag(), version_flag_is_exact_so_main_can_exit_before_the_leading_dash_rule(), window_icon(), bin crate (main.rs, ui/; egui window)

### Community 92 - "Workflow CI (disparadores)"
Cohesion: 0.14
Nodes (13): concurrency, cancel-in-progress, group, env, CARGO_TERM_COLOR, RUST_BACKTRACE, name, on (+5 more)

### Community 94 - "Workflow CI (job checks)"
Cohesion: 0.22
Nodes (9): uses, with, name, runs-on, timeout-minutes, jobs, build, checks (+1 more)

### Community 95 - "Workflow CI (matriz de tests)"
Cohesion: 0.25
Nodes (8): test, os, fail-fast, matrix, name, runs-on, strategy, timeout-minutes

### Community 98 - "Workflow release (publicación)"
Cohesion: 0.29
Nodes (7): publish, permissions, contents, name, needs, permissions, runs-on

### Community 106 - "Ramas del grafo (notas)"
Cohesion: 0.67
Nodes (3): Local branches sidebar: commit count and upstream state (in sync, ahead, behind, gone), current branch bold, Branch checkboxes choose the graph (fallback lane: main, master, trunk, newest tip), History follows up to 300 checked branches; same-commit branches count once

### Community 113 - "Icono de la aplicación"
Cohesion: 0.33
Nodes (7): Cthulhu-Git app icon (512x512 SVG 'Cthulhu-Git submarino fusionado': the Cthulhu-Git mark set in an abyssal underwater scene inside a rounded-square frame), Cthulhu-Git mark: green tentacled Cthulhu skull with glowing Git-orange (#f05032) eyes, dark brow, nose, cheek plates and a root-like beard, with drop shadow, Git-branch tentacles: trunk, inner/outer branches, fronds and forks drawn as a commit graph, with 27 orange (#f05032) commit circles at the nodes, Icon frame: 496x496 rounded square (x/y 8..504 of 512, rx 94) that clips the scene and carries a faint border, macOS app icon (1024x1024 SVG that embeds icon.svg scaled onto Apple's icon grid), Underwater background scene: teal abyss gradient, deep halo, light rays, wave lines, fractal-noise water texture, bubbles, seabed with rocks, vignette, git-branch icon (Lucide v1.49.0, ISC): a branch curving off a vertical trunk between two commit circles

### Community 34 - "Notas de versión 0.0.1–0.0.5"
Cohesion: 0.15
Nodes (22): Git 2.15 or newer required (never bundled), Linux packages need glibc 2.39 (Ubuntu 24.04, Debian 13, Fedora 40), App icon in the Dock, Finder, Windows taskbar/Explorer and Linux menus, Release downloads: universal macOS dmg, Windows x86-64 zip, Linux AppImage, .deb, .rpm, .tar.gz with checksums.txt, Shows repository name, root folder and branch (no commits, detached HEAD), safe.directory hint: shows the git config command to trust another user's repository, Unsigned macOS app (Open Anyway, or xattr -dr com.apple.quarantine), Git view: repository name, branch, latest commit, collapsible history, Home button (+14 more)

### Community 36 - "Notas de versión 0.0.9"
Cohesion: 0.07
Nodes (17): Switch the checked-out local branch: git switch --no-guess (Git 2.23+) or verified git checkout, Changes list shows each file's name first, then its folder; renames read 'new name (was old path)', A disabled button says why on hover, Clear errors for an unreadable .git folder and for opening a .git folder itself, A folder that fails to open leaves the open repository on screen with the error, Window appears within a second, showing Home while a slow last repository opens, Lit branch glow animates only while its lane is on screen and the window is in front, Up and Down walk the history from a focused hash or message, with a focus ring (+9 more)

### Community 58 - "Notas de versión 0.0.7"
Cohesion: 0.29
Nodes (7): Commit card on hover: avatar, author, dates, co-authors, message, branches, short stat, hash, Open on GitHub, Settings → About: version, build commit and date, license, found Git version, Copy version info, Commit card opens only from the Author column, Folder button on the repository and Settings bars opens the system dialog, History graph loads on a worker ('Opening history…') so bars are ready first, Window opens maximized first, then restores saved position, size and maximized state, Cthulhu Git 0.0.7 release notes

### Community 59 - "Documentación de settings"
Cohesion: 0.15
Nodes (18): Add a setting procedure, eframe app.ron (window position, zoom, layout memory), Avatar cache (.img kept 7 days, .miss kept 1 day), Settings fields (theme, recents, sidebars, fonts, columns, avatars, token flag), Per-OS settings.json location (directories::ProjectDirs), CthulhuApp::font_preview (32-row preview shell), GitHubAuth keychain worker (Change::InKeychain), HistoryColumns (per-mille widths, lenient per-field validation) (+10 more)

### Community 60 - "Fuentes empaquetadas y licencias"
Cohesion: 0.16
Nodes (22): Aspekta font (Reserved Font Name "Aspekta"), Ivo Dolenc (Aspekta copyright holder, 2025), Helena Zhang (copyright holder, 2022–2024), IBM Corp. (Plex copyright holder, 2017), IBM Plex font (Reserved Font Name "Plex"), Inter font, The Inter Project Authors (github.com/rsms/inter, 2016), Obel Mono font (+14 more)

### Community 62 - "Notas 0.0.6: avatares y token"
Cohesion: 0.12
Nodes (9): Integrated terminal in the repository folder (SHELL or /bin/sh; PowerShell on Windows), Author avatars from GitHub and Gravatar, cached, initials as fallback, GitHub Auth: optional read-only token in Keychain, Credential Manager or Secret Service, A slow picture tries the next URL instead of being remembered as missing, GitHub CLI token import skips non-executable files and looks in ~/.local/bin, Avatars asked again after a rate limit, server error or dropped connection; rate-limit wait capped at a day, Token page reports unsaved tokens and keychain failures truthfully, Terminal sends xterm sequences: Alt ESC prefix, control codes, mouse wheel, mouse reports, focus events, F1–F4 modifiers (+1 more)

### Community 71 - "Invariantes de seguridad (docs)"
Cohesion: 0.12
Nodes (14): Branch switch (git switch --no-guess, checkout before 2.23), Co-authored-by trailer parsing (VS Code style), Cthulhu Git desktop Git client (Rust, egui/eframe), CTHULHU_GIT override variable, Fetch and fast-forward pull, Finding Git (discover.rs candidate search), Git layer (src/git/, no GUI dependency), Git timeouts (1 s version, 60 s reads, 3 min writes) (+6 more)

### Community 73 - "README: funciones de la app"
Cohesion: 0.15
Nodes (15): Linux glibc 2.39 baseline (Ubuntu 24.04 runner), Release assets (dmg, zip, AppImage, deb, rpm, tar.gz, checksums.txt), Commit hover card (VS Code Source Control Graph style), Cross-target checks (ring needs a target C compiler), GitHub Auth (optional read-only fine-grained token), GitHub API rate-limit handling (x-ratelimit-reset waits), History table (resizable columns, author and co-author avatars), Icon pipeline (assets/icon.svg rendered with resvg) (+7 more)

### Community 97 - "Notas 0.0.8 y Meslo"
Cohesion: 0.14
Nodes (11): Apache License 2.0, André Berg (copyright holder, 2009, 2010, 2013), Settings window: terminal font family from installed fonts with a preview, Settings as a list of pages: Terminal, History, GitHub Auth, About; font browser as a modal, A .git gitfile pointing nowhere is reported as not a repository, also on Git 2.56, Dock launch with no locale gets UTF-8 in the terminal environment, Meslo LGS NF (default terminal font), A 0.0.7 settings file with terminal_font: null opens Meslo LGS NF (+3 more)

## Knowledge Gaps
- **181 isolated node(s):** `Added`, `Hunk`, `Meta`, `Removed`, `About` (+176 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 709 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `What each test suite covers` connect `Proptest de parsers git` to `Pruebas de la tabla de historial`, `Pruebas de la ventana y workers`, `Sesión y prompt del terminal`, `Pruebas de red y Settings`, `Seguridad de git (tests)`, `Estados raros de repositorios`, `Tests de historial y fetch`, `Pruebas de la vista de repo`, `Descubrimiento de git`, `Ejecución de git (exec)`, `Guardado seguro del token`, `Cliente de la API GitHub`, `Tests del archivo de settings`, `Resolución de avatares`, `Tests de descubrimiento de git`, `Proptest de co-autores`, `Token solo hacia api.github.com`, `Reglas de AGENTS.md`, `Carga y guardado de settings`, `Tests del proceso hijo git`?**
  _High betweenness centrality (0.076) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Palette` (e.g. with `paint_card()` and `recent_cards()`) actually correct?**
  _`Palette` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Added`, `Hunk`, `Meta` to the rest of the system?**
  _181 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Pruebas de la tabla de historial` be split into smaller, more focused modules?**
  _Cohesion score 0.06084081247047709 - nodes in this community are weakly interconnected._
- **Why does `Icon pipeline (assets/icon.svg rendered with resvg)` connect `README: funciones de la app` to `Workflow build.yml (pasos)`, `Script build.rs`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
- **Are the 13 inferred relationships involving `CthulhuApp` (e.g. with `FontService` and `assert_opening_history()`) actually correct?**
  _`CthulhuApp` has 13 INFERRED edges - model-reasoned connections that need verification._
- **Should `Pruebas de la ventana y workers` be split into smaller, more focused modules?**
  _Cohesion score 0.066994266994267 - nodes in this community are weakly interconnected._