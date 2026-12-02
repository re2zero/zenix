# src/ — Main GPUI Application

## OVERVIEW
Core GPUI application for zenix desktop frontend. All UI, state, IPC, and system integration.

**DTK re-shell (2026-12-02).** Branch `feat/dtk-shell`, plan `.relay/PLAN.md`, milestone R1 (R0, R1-1..R1-6 done). The UI runs on **dtk-gpui v0.1.1 + gpui-kit 0.11.0 over `gpui-pre 0.3.14`**; the old ely component library has left the dependency graph entirely (R2-1), and `src/ui/dtk/` is zenix's own DTK skin layer (theme/icons/buttons/forms/layout/shell/feedback/navigation/settings/primitives/typography) that every shell surface now draws with. R1-5 rebuilt the conversation on `gpui-base`: streaming markdown is `TextViewState::markdown` + `set_text`, the composer is a self-drawn card around a bare `TextareaState`, history/approval gates/code highlighting (a local lexer over the skin's `Syntax` palette, no syntect) all dtk. R1-6 moved the terminal's chrome and find field off ely-core. `lib.rs` registers `gpui_kit::assets::Assets`, then `config::init`, `ui::theme::init_dtk` and `ui::dtk::init` before the first window; the window frame is dtk's `WindowFrame` + `Titlebar`. The older U0–U8 and M-milestone paragraphs below describe the retired shells and are kept as history.

The M1–M18 history below (gpui-kit 0.7.3, `src/shell/`, the registry contributions) describes the retired shell and is kept only as history; those modules no longer exist. The current surface list is `src/ui/`.

## STRUCTURE
```
src/
├── main.rs            # Thin binary: calls zenix::run()
├── lib.rs             # Startup path (`run`) + public SDK for plugins/sub-apps
├── cli.rs             # The binary's non-window verbs (`zenix mcp-agent`, `--help`)
├── bin/zenix-probe.rs # Daemon endpoint smoke gate (Welcome+Snapshot+Surface)
├── util.rs            # Shared helpers (timestamp_now)
├── ui/                # The window root (U2-1..U4, re-shelled on DTK)
│   ├── mod.rs         # Module docs + the DTK primitive vocabulary table
│   ├── dtk/           # zenix's DTK skin: theme/icons/buttons/forms/layout/shell/feedback/navigation/settings/primitives/typography (R1-4)
│   ├── shell.rs       # Root: the one connection, LiveState pulls, the pane grid + chat entities, keymap/palette/aside state, close guard, AppShell composition
│   ├── chrome.rs      # Identity strip with the search trigger and chat toggle, rail, sidebar column, tab strip, status bar with the prefix cap, the grid's slot
│   ├── sidebar.rs     # The sidebar views: rows, head counts, source feet
│   ├── commands.rs    # The command directory: ids, locale labels, chords, local/daemon dispatch (U2-4)
│   ├── keymap.rs      # Prefix keymap (ctrl-b; the palette's claimed chord; plugin chords from Catalog) (U2-4)
│   ├── palette.rs     # The DTK CommandPalette over commands / workspaces / plugin actions, MRU ring (U2-4)
│   ├── settings.rs    # The seven-page settings dialog over a scrim: Page table, nav groups, State, reset, focus takeover (U3-1)
│   ├── chat.rs        # The conversation: TextView streaming markdown, bare-Textarea composer, tool/approval/error cards, welcome, session history (R1-5)
│   ├── aside.rs       # The conversation column, its header and unread badge, the 34px rail (the fleet tab retired 2026-11-02)
│   ├── empty.rs       # The first-run block over the grid: four directory entries + the daemon card (reason, log tail, start in place) (U3-5)
│   ├── toast.rs       # The one short-lived message stack: refusals, unsent commands, host failures (U3-5)
│   ├── review.rs      # The focused repo's changes sheet (U7)
│   ├── machines.rs    # The multi-machine roster sheet (2026-11-02)
│   ├── events_panel.rs# The status bar's debug event log (2026-11-03)
│   ├── windows.rs     # The one window-opening face: geometry side-car, close guard, focus (U8/W9)
│   ├── ime.rs         # The IME candidate anchor (2026-11-03)
│   └── theme.rs       # Appearance bridge: config → DTK skin (mode/accent/syntax/density) (R1-1)
├── fleet/             # The cockpit's data: per-agent status transitions over the API lane (M9)
├── plugins/           # herdr plugin host (M8)
│   ├── model.rs       # The daemon's plugin vocabulary, as plugin.* reports it
│   ├── api.rs         # The plugin.* methods, one call each, over the JSON API lane
│   ├── host.rs        # The registry cache, its worker thread, and the shell's requests
│   ├── actions.rs     # One action as the palette, keymap and MCP bridge see it (Catalog)
│   ├── paths.rs       # The state/config dirs the daemon hands every plugin command
│   ├── ui_manifest.rs # zenix-ui.toml: what a plugin declares for this host to show
│   └── trust.rs       # A manifest → the commands it would run, and its hazards (M8c)
├── terminal/          # Cell painting + semantic input (M3)
│   ├── mod.rs         # Grid geometry, hit testing, key/mouse mapping
│   ├── painter/       # Cell-grid painter (glyphs, images, graphics, regions parts)
│   ├── regions.rs     # Per-pane cached paint regions
│   ├── splits.rs      # Split hit testing and ratios
│   ├── split_drag.rs  # A split border drag → layout.set_split_ratio (one request in flight)
│   ├── cards.rs       # Pane card geometry: content rect, border bands, channel tone
│   ├── selection.rs   # Pointer selection and the text a release copies
│   ├── links.rs       # OSC-8/inline links, hover and activation
│   ├── copy_mode.rs   # Keyboard copy mode over pane.copy_motion
│   ├── find.rs        # Scrollback search over pane.copy_search
│   ├── input.rs       # The Linux weak input handler (IME lifetime)
│   ├── theme.rs       # Terminal colors: the chrome's ANSI 16, packed
│   └── view.rs        # TerminalView: paints one daemon surface, maps input, drags splits
├── herdr/             # Endpoint facade: Connection (connect/requests) + LiveState
├── config/            # The client's config: schema, diagnostics, store/global (~/.config/zenix/config.json)
├── sys.rs             # System info collector (CPU, mem, net, disk)
├── client/mod.rs      # Herdr binary manager (install, start, endpoint socket)
├── provider/          # Agent CLI catalog (name, config dir, capabilities)
├── api_provider/      # REST API for external integrations
├── mcp/               # Model Context Protocol integration
│   ├── mod.rs         # The orchestrator entry and its socket; the config-management half is gone
│   ├── handler.rs     # The orchestrator's tools, plus every plugin action (M8c)
│   ├── plugin_tools.rs# A plugin action as an MCP tool: naming, context, outcome
│   ├── agent_bridge.rs# The reverse bridge: `zenix mcp-agent`, one tool, stdio (M9)
│   └── sse.rs         # The unix-socket listener an agent connects to
├── config_adapters/   # Per-agent config adapters
├── i18n.rs            # rust-i18n wiring (strings in locales/zenix.yml)
└── platform.rs        # Platform-specific code (Linux/macOS/Windows)
```

## WHERE TO LOOK
| Task | Location | Notes |
|------|----------|-------|
| App entry point | ../src/lib.rs (`run`) + main.rs | `gpui_platform::application()` with `gpui_kit::assets::Assets`; `config::init`, `ui::theme::init_dtk` and `ui::dtk::init` before the first window |
| The window root | ui/mod.rs | The real chrome (AppShell / ActivityBar / TabBar / StatusBar); the pane grid (`terminal::view::TerminalView`); the command surface (`commands.rs` / `keymap.rs` / `palette.rs`); the DTK vocabulary table lives here |
| The appearance bridge | ui/theme.rs | The config's four layers → DTK skin (`Mode` / `Palette` / accent / syntax / density), no face of zenix's own; `sync` is called before the first window |
| Command directory & keymap | ui/commands.rs, ui/keymap.rs | One table (id + locale label + chords + local/daemon dispatch); Ctrl-B prefix, `secondary-shift-p` claimed outright, plugin chords rebuilt from `Catalog` on each registry pulse |
| Command palette | ui/palette.rs | The DTK `CommandPalette` over commands / workspaces / plugin actions; encoded row values, MRU ring, and the picked value's resolution |
| Settings dialog | ui/settings.rs | 7 pages over a scrim (appearance / terminal / models / keys / plugins / MCP / about); `Page` table + nav groups, `State` (open/page/providers), `reset_page`, focus takeover/trap; entry `view.settings` = `secondary-comma`, rail gear, palette |
| Chat panel | ui/chat.rs | `ChatView`: `TextView` streaming markdown (keyed `TextViewState`), bare-`TextareaState` composer with `/` menu, permission/model/context menus, reasoning/tool/approval/error cards, welcome starters, sessions in `ai/zenix-ai.db` (rename, two-step delete, unread count) |
| Fleet data | fleet/mod.rs | `Stream` (`pane.agent_status_changed`, per pane), `FleetState` (the sidebar's fleet view draws it; the old aside fleet tab/TAIL reads retired 2026-11-02) |
| Chat aside | ui/aside.rs | The conversation column (a drag on its left edge; double-click resets 372px), its header with new chat / history / close and unread badge, the 34px rail when `layout.aside_visible` is off |
| First-run block | ui/empty.rs | The four entries over the grid and the daemon card: reason, `zenix/herdr-server.log` tail, copy command, start in place (U3-5) |
| Toasts | ui/toast.rs | The DTK `Toaster`/`ToastViewport`; refused requests, unsent commands, worktree/plugin failures (U3-5) |
| Workspace shell | ui/shell.rs, ui/chrome.rs | `Root` owns the one connection + pushed state; `chrome.rs` draws the identity strip, rail, sidebar, tab strip and status bar |
| Client settings | config/mod.rs | Schema, schema diagnostics, and the config global |
| Daemon event stream | events/mod.rs, ui/sidebar.rs | One session-wide subscription, drawn beside the plugin hooks (`plugin-events`) |
| Plugin host | plugins/{host,api,model}.rs | `plugin.*` over the JSON API lane; reads are on demand, nothing is pushed |
| Plugin-declared UI | plugins/ui_manifest.rs | `zenix-ui.toml` is read for what the manager and the trust review show |
| Plugin management | ui/manager.rs | The 480px drawer: contract, graded argv, slots, actions, panes, logs; enable / unlink (U3-4) |
| Plugin actions over MCP | mcp/plugin_tools.rs | `plugin.action.list` → tools, `invoke` → the log ring, stdout and exit code (M8c) |
| Reverse MCP bridge | cli.rs, mcp/agent_bridge.rs | `zenix mcp-agent`: stdio MCP, exactly one tool (`agent_send`), no window and no daemon dependency beyond the API socket |
| Pre-link trust review | plugins/trust.rs, ui/trust.rs | Manifest → argv list + hazards; `plugin.link` only after it is read |
| Plugin API surface | lib.rs | Public exports only |
| Daemon smoke gate | bin/zenix-probe.rs | `cargo run --bin zenix-probe` |
| Endpoint facade | herdr/connection.rs, herdr/state.rs | Commands out, snapshots in |
| Terminal painting | terminal/view.rs, terminal/painter/ | One daemon surface painted natively, one card per pane; Root pushes each pulse's LiveState in (`sync`) and the observers push the theme/metrics |
| Config parsing | config/mod.rs | JSONC, walked against the schema; problems become diagnostics |
| Herdr lifecycle | client/mod.rs | Endpoint socket via `herdr_client::ConnectTarget` |
| Endpoint protocol/client | ../vendor/herdr-protocol, ../vendor/herdr-client | Copy-only vendored crates |
| Agent CLI catalog | provider/mod.rs, provider/builtin.rs | 8 known agent CLIs: name, config dir, MCP config file |
| Terminal colors | terminal/theme.rs | The chrome palette's ANSI 16 packed for the grid, plus the xterm cube/ramp; `ui::theme::ThemeSettings::terminal_theme` builds it |
| System stats | sys.rs | sysinfo crate; `SystemInfo`/`CpuSamples` are the SDK re-export, nothing in the tree calls `collect` |
| Platform code | platform.rs | Linux/macOS/Windows gated |
| I18n keys | i18n.rs, ../locales/zenix.yml | rust-i18n `t("key")` |

## CONVENTIONS
- **UI depends on the DTK shell + `gpui-pre` only**: `use gpui::*` for GPUI, `crate::ui::dtk::*` for drawing primitives and the palette; `dtk-gpui` (pinned at `aa7b939`) and `gpui-kit 0.11.0` are the shell's own stack, and the retired `ely-*` crates must never come back into the graph
- **Text rasterization stays on `swash 0.2.10`**: both `gpui-pre-wgpu` and `cosmic-text` accept caret `0.2.6`, but 0.2.8 leaves `entry.size` / `entry.coords` stale when its hinting cache reuses an LRU entry, rasterizing small text at a neighbouring size; do not let a lockfile refresh pull it back down
- **GPUI Entity pattern**: State in Entity, actions via Context
- **No state mutation in render()**. The one recorded exception is `TerminalView`'s paint path calling `Regions::views`: the painter's per-pane views are entities that must be created/updated while a frame is being built, and GPUI offers no `compute_view` at this pin. `window.use_keyed_state` has the same constraint — only from `request_layout`/`prepaint`/`paint`, never from a click callback.
- **Async via cx.spawn()** — never block on GPUI event loop
- **FocusHandle** for keyboard/input focus management
- **Config = one global, one writer**: client settings live in the config global (`config/mod.rs`,
  `~/.config/zenix/config.json`). Read them with `config::get(cx)` and change them with
  `config::update(cx, …)`, which moves the in-memory value, the client's behavior and the file
  together; a view must not keep a second copy of a setting. Settings the *daemon* acts on
  (pane shell, new-workspace cwd, scrollback, keybindings, plugins) belong in its own
  `config.toml` — the boundary is spelled out in `config`'s module docs.
- **A hand-edited file must not break or fool the client**: every load walks the file against
  `config::SECTIONS`, drops unknown keys, falls back per field on a wrong type, clamps a number
  out of range, and reports each as a `Diagnostic` the settings panel and status bar show.
- **Endpoint is the state truth**: workspace/tab/pane/agent state comes from `ClientEvent::Snapshot` pushes — no polling
- **Every shell surface is a module of `ui/`, and every command is one row of `ui/commands.rs`**: the
  keymap binds that table's chords, the palette draws its rows, and the chrome's own triggers call the
  same `Root::run_command` — so a command cannot be reachable in one place and different in another.
- **One UI face from the root, one mono from the terminal**: `Root`'s outermost frame sets
  `.font_family(cx.theme().font_family)` so inherited text (markdown bodies, source feet, status
  text) speaks the skin's UI face; `TerminalView` names `cx.theme().mono_family` because its cells
  need a fixed advance. Never install a zenix font or name another face — inheriting text would fall
  back to gpui's platform default (IBM Plex Sans), the split the U4-5 report caught.
  Do not add a second table, a second dispatch, or a contribution registry.
- **A plugin's declaration is data, never code**: `zenix-ui.toml` names herdr actions and built-in
  slot kinds; the client shows it (the manager's contract page, the trust review's slots) and never
  executes it. The host adds no plugin format, no installer and no permission system of its own;
  reading it can only downgrade (unknown `view` → `kv`, unknown `placement` → drawer, unknown field →
  ignored, a newer schema version → skipped whole), and every downgrade leaves a warning.
- **One cell metric**: the advance width the painter lays cells out with is the one every hit
  test, region view and IME cursor must use. `TerminalView` keeps the measured value (`cell`)
  and it is refreshed inside the canvas prepaint, because the painter's metrics are only
  available while a frame is built; a stale copy silently shifts every mouse hit and every
  drawn border by a growing offset.
- **A bridged tool's name is this client's, not the daemon's** (`mcp/plugin_tools.rs`): the daemon's
  action id is dotted, and a tool name is read by an MCP client, so the mapping folds it into
  `[A-Za-z0-9_]` inside the specification's 64 characters. The mapping is a pure function of the
  qualified id and the list and the call each rebuild it, so neither side caches a table that can go
  stale. A bridged call answers with the command's own outcome, which means waiting on the log ring:
  `plugin.action.invoke` returns as soon as the daemon has spawned the command.
- **Nothing is linked before its commands have been read** (`plugins/trust.rs`): linking hands herdr a
  directory whose commands run as the user. The review shows every argv the manifest declares plus
  the hazards worth stopping on; it reads one file and runs nothing.
- **The cockpit follows the fleet one connection at a time** (`fleet/mod.rs`): `events.subscribe`
  cannot be renegotiated, so a fleet that gained or lost an agent is followed by dropping that
  connection and subscribing to the new pane set, which is why the worker polls its own watch
  between reads (`ApiStream::next_line_within`, the one poll-shaped reader on that lane). The
  per-pane stream also spells its kind with dots (`pane.agent_status_changed`) where the
  session-wide one writes underscores (`pane_created`), and it replays nothing: a status that has
  not moved since the client started watching has no transition and no start time, and the panel
  says so instead of inventing one.
- **No local PTY**: daemon panes are the only terminal source

## ANTI-PATTERNS
- ❌ Building without the daemon seed — `scripts/fetch-herdr.sh` writes `res/herdr`; a dev build without it silently uses whatever herdr is installed
- ❌ unwrap() in production paths
- ❌ Mutating state in render() anywhere other than the recorded `terminal/view.rs`
  `Regions::views` call site (and `window.use_keyed_state` while a frame is built)
- ❌ Deriving the cell advance width outside the canvas prepaint (`cell`) — hit tests and drawn borders then disagree
- ❌ Platform #[cfg] outside platform.rs
- ❌ Hardcoded colors bypassing theme provider
- ❌ Adding a shell command anywhere but `ui/commands.rs`'s directory — the chord, the palette row and the chrome trigger read the one table
- ❌ Letting a declaration carry an executable action of its own instead of a herdr action id
- ❌ A setting kept in a view struct beside the config (the two drift; write it through `config::update`)
- ❌ Editing vendored `../vendor/herdr-{protocol,client}/**` instead of re-syncing it
