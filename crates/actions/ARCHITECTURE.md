# Architecture

The actions service is the desktop's action layer: **typed actions** every app
declares in a manifest, the **router** that is the one decision point for what an agent may do
(Cedar rules, a breaker, a confirmation only the person can answer), the **MCP edge**, and the
**ACP client host** (`bardo-agent`) that runs outside coding agents for the assistant panel.
The agents are outside programs (Claude Code, Codex, Gemini and the like) reached over ACP and
MCP; the desktop has no AI stack of its own. This file is the map of the code.
`CONVENTIONS.md` holds the rules; `FINDINGS.md` the open items and every `todo!()`.
`docs/agent-interface.md` is the design for how agents reach actions (the edges, and what the
manifest takes from MCP: watches, suggestions, asking for a missing value, list changes, finding
actions in steps).

Reading order: section 1 (find the crate), section 3 (find the home), section 4 (find the
trait), section 5 (the gate in one picture), section 6 (copy the recipe).

## 1. Crates and layers

| Crate | Purpose | I/O |
| --- | --- | --- |
| `action-vocab` | the bottom of the stack (P): ids and units (`ActionRef`, `Handle`, `Millis`, ...), `Value`, `Args` and `ParamType`, `CallRequest` and `Origin`, `Caller` and `CallerRole` (who is calling), `CallClass` and `Classification`, RFC 3339 `when`, `Workspace`, the `Clock` seam and the text marks (`hides`, `reorders`, `plain_text`). Split out of `action-core` (D4.13b); nothing re-exports it |
| `action-manifest` | the manifest (P): what an app declares, `validate` and `ValidManifest` (an indexed kind must declare `<kind>.open`, see FINDINGS "f4-actions-3"), `parse` (a manifest file as TOML, only behind the `manifest-file` feature) and the JSON-to-`Args` reader the MCP edge uses (`args_from_json`) | none |
| `permission-core` | the permission model (P): rulings and strictness (`Ruling`, `AskReason`, `Strictness`), the modes and their rows (`Mode`), grants per action and per Space (`ActionGrant`, `reconcile`), standing grants and the rule for offering one (`StandingGrant`, `may_offer`, `find_standing_for`), limits (`Limit`, `limited`), rule files (`rule_text`) and the administrator's floor (`Floor`), what a caller has seen and where its arguments go (`SessionSaw`, `SinkIntegrity`), and the outside agent's own actions and the commands it runs (`exec_*`, `execute`). Split out of `action-core` (D4.10a); nothing re-exports it. `sandbox`'s `AbsPath` and `Cover` are named from `sandbox` | none |
| `action-core` | the vocabulary above `action-vocab`, `action-manifest` and `permission-core`: context, previews, calls and every way they end, the undo journal, confirmation, the kill switch (`KillSwitch`, `halted`), the denial breaker (`Breaker`, `note`, `repeated`), the shadow index, audit records, `AgentConfig` and the settings rows, `tool_schema` (the JSON Schema of an action's arguments), and the `EventSink` and `LinkError` seams | none |
| `action-wire` | the `Intents1` wire (P); nothing re-exports it: `IntentsRequest` and `IntentsReply` (every member of `org.bardo.Intents1`: manifests, index, search, perform, dry run, preview, suggest, undo, context, and the control members for halt, journal and grants), `Member` (the fieldless name of each request), `CallerId`, `Envelope`, `JournalFilter`, `UndoReport` and `WireRefusal`. Sits above `action-core` | none |
| `action-store` | the actions service's disk and timers under the pure core: `write_atomic` (over `atomic-write-file`: temporary file, fsync, rename, directory fsync) and `read_optional`, the grant file's disk rules (`read_grant_file`, `read_grant_list`, `write_grant_list`, `GrantFileError`) and the `WriteLock` a grant store holds as a field, the runtime-free waits on a peer (`within`, `until`, `stop_after`, `Cancel`, `Stop`, `Waits`; only the portable `companion-tasks` takes them over its clock seam, while the runtime crates `agent-launch` and `agent-acp-host` call `tokio::time::timeout` and keep only `Waits`) with `thread_sleep`, the timer under `SystemClock`, and `SystemClock`, the one system `Clock`. Client/IO tier: it names no app, window or label | files, threads |
| `permission-policy` | the Cedar schema and the built-in policies (`policy/`: `core.cedar` and the one preset `presets/default/`, whose rules read the call's mode rows), `PolicyRequest` (its context carries the facts the router gathers: grant, halt, repeat, limit, taint, and the `mode` and its three `rows`), `Pdp::load` (strict validation), `Pdp::layered` (one set from `PolicySource`s of the layers core, preset, person and administrator: each source parses and validates on its own, a permit in the administrator layer and a duplicate `@id` are refused, a bad person source is left out and reported, a bad preset falls back to the built-in preset, `Presets` (the one set that rules every call), a bad administrator source is an error) and `Pdp::decide` (two Cedar queries, `perform` and `perform_unasked`, onto `Deny`, `Ask` and `Allow`) | cedar-policy only; the caller reads the files |
| `action-context` | what the router remembers and shows, pure: `state` (`RouterState`, `SessionRecord`, the one lock's contents), `session` (`session_step`, the breaker pause), `journal` (the `UndoJournal`), `registry` (the `Registry`), `index` (`index_step`), `labels` (what a caller's values are believed as), `who`, `asks` (the sheets open now) and `spacing`. It names nothing of `Router` or `Seams`; `action-router` depends on it | none |
| `action-gate` | the pure steps of a call's way through the router, over `action-context`: `facts` and `gate` (a mapping from the ruling), `call` (`call_step`, the lifecycle), `classify`, `consent` (standing consent per data class), `argcheck`, `may_make`, `policylog`, `prepared` (`Prepared`, `Early`) and `driven` (`Driven`, `Run`), `confirm` (the sheet's facts), `standing_ctx` and `standing_facts` (what standing grants say of a call), `terminal` (`held`), `limits` (`rule_limit`) and `spans` (the trace span). It names nothing of `Router` or `Seams`; `action-router` depends on it | none |
| `action-router` | the pure router over `action-context` and `action-gate` (the pure steps named in the `action-gate` row, such as `gate`, `call_step` and `turn_start`, live there; the session record, handles, tasks, `Wal`, `rebuild`, the journal and the registry named below live there): `permits` and `acting_role`, `gate` (a mapping from the ruling; the halt, budget, repeat, limit and taint reach Cedar as `facts`), `Watch` (what a requester may see and say while its request is in flight), the companion's notes, recall and policy narrowing, `session_step`, the `HandleTable` and `planner_view`, `index_step`, the `UndoJournal`, the `Registry`, `assemble` and `inbound_line` for messages, tasks, `call_step`, the session's durable record (`Wal`: entries queued under the lock, `Router::flush`, the write-ahead taint `ahead_of_reveal`, `settle`; `Session.Stored` (`stored`: the log read through the router, only the sessions the caller may bring back), `Router::restore_session`, `adopt_sessions`, the pure `rebuild`; a helper's conversation seat is a log entry of its own, and a second open of it returns the live or stored session), the restore points (`checkpoint_step` at every `Session.Turn` with a workspace, before the host is told: saved, skipped with a reason or nothing; `Checkpoint.List` and `.Plan`; `Checkpoint.WatchAgent`, `.Handover` and `.Watched` (`handover`: a conversation with an agent app moving between the actions service and the app's own terminal program stays one session, a watch session the terminal marks while it is there, with a `Hand` note in the log); `checkpoints_perform` and `checkpoints_dry_run`, the served half of the built-in `org.bardo.Checkpoints` provider; `prune_checkpoints`), the `acp_agent` role (the host of an external coding agent: `Who::agent`, `Voice::Agent` whose arguments are as trusted as a planner that has seen nothing untrusted, program grants, one-use approvals from a permission request the person allowed, the pseudo-app only for that role), `Router<S: Seams>` and its seams **A turn start's read.** `Origin::TurnStart` is a claim the router checks itself (`turn_start`): only `memory.recall` of the memory app, as the main planner (never a worker, reader or computer-use run), in a session whose newest turn came from a launcher, a field or an editor, is let past the first-use question (the consent is a pass, a recorded denial still stands; every other rule, the budget and the audit apply); any other use of the claim is refused outright, never asked. The planner's own call of the same action asks as before.; `Checkpoint.WatchAgent` answers `Watching`: when an open watch session already holds that app's id for the conversation and the host opened it for one of the companion's helpers (it was handed over), that session is answered as `Held::Companion` and nothing is created; otherwise a new watch session is created and named, `Held::Terminal` | none (seams are passed in) |
| `agent-acp-core` | Our own rules for the Agent Client Protocol, pure (tier P: no tokio, fs, clock or wording). `confine` (a file call reaches the session's directory only; secrets refused), `tool_req` (a permission request that names a place the agent may not reach is refused before anyone is asked), `names`, `call` (an agent's request becomes an `AgentCall` of the `org.bardo.AcpAgent` pseudo-app), `court` (the `Court` seam the router answers through: `call` and `registry`), `taint` (what the agent says it did is a display record; what it brought in taints the session), `strikes`, `cause` (`AgentError`, the faults an agent session answers with, and the step a start failed at, for the log), `command_deadline` and `fault` (the protocol errors the host answers the agent with). The wire types are the SDK's `schema` only; the connection is `agent-acp-host`'s | `agent-client-protocol` (schema types), `action-core`, `action-manifest`, `permission-core`, `provenance` |
| `agent-acp-host` | the ACP client host: `AcpSession`, an external agent (Claude Code through its adapter, Gemini CLI) driven as a session over a `Spawn` seam. `start` opens the agent in a folder, `prompt` begins a turn, `next_event` (cancel-safe) yields the agent's `session/update`s as the SDK's `SessionUpdate`, its `session/request_permission` as the SDK's `RequestPermissionRequest` (answered by `answer_permission` with one of the options it offered), and `TurnEnded`; `cancel` and `close` end it. We are the ACP client, on the SDK's client role (`link.rs` registers one handler per request the agent may send and hands each, with its `Responder`, to the session through one channel; the session keeps the state machine and the SDK does the framing, id matching and dispatch; the agent's process is a `Spawn::Transport`, `agent-launch`'s `StdioWire` being `capped_lines` over its stdio); we offer `fs/read_text_file`, `fs/write_text_file` and (only when the sandbox is there) `terminal/*`. **The host decides nothing about files and commands.** Each request is formed into an `AgentCall` (its path confined first: `acp_core::confine` keeps `fs/*` inside the session's directory, lexically, then links via `Files::real`, then the descriptor again at the open in `OsFiles`; secrets refused even inside; a refusal never becomes a call and `Strikes` pauses the turn after five in a row) and made through the `Court` seam (`IntentsCourt` over `action-client`, role `acp_agent`) as a router call of the `org.bardo.AcpAgent` pseudo-app (`permission_core::agent_app`; declarations in `manifests/org.bardo.AcpAgent.toml`: `acpagent.files.read`, `.files.write`, `.files.sensitive` (asks every time), `.terminal.run`, `.reported`), so the policy point, taint, breaker and audit apply, the actor is `acp:<program>` and standing grants are `GrantCaller::AcpAgent(program)`. The router's `Perform` for the pseudo-app arrives at `Performer`, which reads, writes or starts the command only for the held request (`StageId`) the call names; the text of a write and a command's argument vector never go to the router or a sheet. A permission request is the person's to answer (the agent asks before a tool of its own): one that names a place the agent may not reach is refused, one for the desktop's own tool edge is answered "once" (the call is ruled when it reaches the edge), the rest go out as `Event::Permission`. A file served taints the session (`TaintSource` says which one) and is remembered by the `Performer` (`Served`: its path and token-like strings) so a later command can be told as derived from it or not; a `tool_call` the agent reports that brought content in is told to the router so the taint is the router's. `edge` is the per-session tool socket through which the agent reaches the desktop's actions. `Terminals` holds the `terminal/*` client methods over `sandbox`; `create` runs only what the router allowed (it is `Execute`, gated as `Outbound`), `kill` and `release` are never gated, and `capabilities` turns the `terminal` client capability on only when the sandbox is there | `agent-acp-core`, `action-tools`, `agent-client-protocol`, `action-client`, `action-store`, `sandbox`, tokio |
| `action-host` | the host side of a confirm sheet, for a program that draws no window (tier C): `ConfirmSheet` (what a host implements to ask its person; it answers with the person's `SheetChoice`, or none for a sheet closed), `SheetConfirmer` (a `ConfirmSheet` as the router's `Confirmer`; it mints the receipt itself, so a sheet can say yes or no but a model can never forge a yes), and `EditorDesk` (a `ConfirmSheet` whose open sheets wait for an editor's choice, and a `SheetDesk` the session host reads them from). The one system clock is `base_clock::SystemClock`; the receipt's clock is passed in | none (the clock is passed in) |
| `sandbox-core`, `sandbox`, `sandbox-enter`, `sandbox-fake` (`crates/sandbox/`; was `actions-shell`) | the sandboxed shell tool (S8), portable. `sandbox-core` is data and decisions only, no process or file: the `Sandbox` and `Job` seam; `Shell`, the terminal table (it starts nothing the sandbox cannot confine: `ShellFault::Start(StartFault::Cannot)`); `bwrap_args` and `agent_bwrap_args` (the agent's environment is not in the arguments); `Limits`, checked once when made or read; `NetworkMode::{None, EndpointOnly, Allowlist, Host}` and `AgentNet`; `egress` (host patterns and the policy: named hosts only, deny over allow, no loopback or private address); `EnterPlan` and `LandlockLevel`; `redact`, `Tail`, `shown` (bounded, masked, valid UTF-8 output; a long output is a `Handle` for a planner via `view`); `sandbox_env` (allowlist, fixed `PATH` and `HOME`). `sandbox` is the Linux side: `BwrapSandbox` (bubblewrap as a separate process, never linked: read-only root, `/home` `/root` `/run` `/tmp` and the like emptied, write only to the working directory, no network, cleared environment, own session, killed on drop) and `Detected` (the startup probe: bubblewrap, or the reason there is none); `forward` (the forwarder inside the sandbox and the `Bridge` outside, std only; the program `sandbox::cli::forward_main`, which `agent-acp-bin` ships as the binary `bardo-agent-net-forward`, starts the agent behind the forwarder); `egress` (the filtering `Proxy` that serves the allowlist mode's socket outside; it sees the host and port, never a body). `sandbox-enter` is the exec stage, shipped as `bardo-agent-net-enter`, that applies Landlock inside the sandbox and reports `landlock=full|files-only|none` on its standard error before it starts the agent; the only crate that links Landlock. `sandbox-fake` is for tests only: `FakeSandbox` (records the `RunSpec`s it is given, scripted output, shows kill and drop in `Seen`), a dev-dependency of the crates that test against a sandbox. The gate's rules for the `Execute` effect are in action-core; the agent sandbox owns its `CannotSandbox` and `SandboxState` (paths are `base-path`'s), which bardo-agent-acp (`bulk`) converts to action-core's | none (std processes only; no actions crate) |
| `agent-acp-bin` | the `bardo-agent` process: the ACP client host on the session bus, for the assistant in the shell. It serves `org.bardo.Agent1` (`Agents`: the programs of `agents.toml` that are installed; `Open(agent, cwd)`: starts the agent through `agent-launch` and opens an `agent-acp-host` `AcpSession`, answering `/org/bardo/Agent/session/<n>`) and `org.bardo.AgentSession1` on each session object (`Prompt`, which returns when the agent's turn has ended, `Cancel`, `Answer`, `Close`; the signals `Update`, `Ask` and `Ended` go to the caller that opened the session alone, each `Update` and `Ask` the agent client protocol's own JSON). Only the shell may call (`agent-acp-callers.toml`); a session ends when its caller closes it or leaves the bus. The proxies for the caller are `agent-acp-dbus`. It also owns `org.bardo.AcpAgent`, which the shipped `actiond.toml` lists under `acp_agent`: it serves the pseudo-app's provider (`PerformerProvider` over the `Performer`), so an agent's file and command calls are made as router calls and performed only after the router allowed them, and each session's `IntentsCourt` makes them. Sheets are the router's, through actiond's confirmer. Off unless `agent.acp.agents` is on. It reads no environment below `main`: `run` takes the closure, and `places::Places` reads the directories, `PATH` and the login variables once. The other two binaries are the exec stage and the forwarder every agent starts behind (`bardo-agent-net-enter`, `bardo-agent-net-forward`, from `sandbox-enter` and `sandbox::cli`) | zbus, tokio (the bus and the runtime) |
| `agent-launch` | starts the external coding agents `agent-acp-host` drives: `AgentsFile` (`agents.toml`: program, command or a registry id with a pinned version, `model`, `sign_in`, route `handoff` / `login`, network mode (`none`, `allowlist` with `allow`, `deny` and `ports` checked as `Reach` when the file is read, `host`), read-only and read-write binds, plain variables, login command), `Accounts` (the seam to the accounts service: register, sessions, grants, process credentials, revocations, login requests; `DbusAccounts` behind feature `dbus`), `AgentSpawn` (the real `Spawn`: a launcher session, the key route, the environment built from nothing, a bubblewrap process via `Procs`, the filter of an `allowlist` agent kept for exactly the session's life, the exec stage when `bardo-agent-net-enter` is beside the host, and every duty undone on close), `Confinement` (how far a running agent is held, in plain words: "Files and network limited", "Files limited, network not limited by the kernel", "Not limited by the kernel", and "Can reach only: ..."), `Supervisor` (register, end the process of a revoked credential, run the agent's own login visibly through `LoginRunner`) | the bus behind `dbus`; tokio; bubblewrap as a separate process |
| `agent-registry` | the coding-agent registry as values, pure (tier P): `Snapshot` (the registry's JSON, typed), `Slug` (a name safe as a directory), `Sha256Hex`, `Platform` (built from the OS and architecture names the caller gives), `AgentsDir` (the layout of the agents directory as paths), `Record` (`installed.toml`: what was installed and how it was checked, as a value and as text), `Launch` (the program, its arguments and the home it signs in inside, from a record) and `Offered` (`state/<id>/offered.toml`: the models and sign-in ways the agent listed and whether the last start was `SignedIn`, `NeedsSignIn` or `Unknown`; `after` sets its write counter, which stands in for a clock). Reads no disk, network or environment | `serde`, `serde_json`, `sha2`, `thiserror`, `toml` |
| `bardo-agents` | installs coding agents from the agent registry; the actions service ships no list of its own: `install` (a named version: download through the `Fetch` seam, SHA-256 checked against the registry's digest, unpacked under the agents directory it owns; a node package through the `Run` seam, a python package through `uv` in the same seam; the preference is binary, then node, then python), `standing` (what the list offers against what is installed, read only), `store` (the install record and `offered.toml` read and written, atomically for the latter, and what is installed listed; `bardo-agent` writes `offered.toml` whenever a session with it opens). An update is `install` of the newer version the person names; nothing runs by itself. The `bardo-agents` binary is the only caller that reaches the network, through `curl`. The Settings rows (`action-settings`) and the launcher (`agent-launch`) read the records through `agent-registry` and do not link this crate | `agent-registry`, `action-store`, `flate2`, `tar`, `zip`; `curl` as a separate process |
| `action-dbus` | `org.bardo.Intents1` (Registry, Index, Search, Run, Context, Control, Request), `IntentProvider1`, `IntentReach1` (on the same object as `IntentProvider1`: `Reach() -> s`, JSON `{"<action>": "offered" | "hidden"}`, and the signal `ReachChanged`; `ReachServer` is what a provider serves and `IntentReachProxy` what bardo-actiond asks. A provider whose actions follow a setting uses it to switch actions its installed manifest declares between `hidden` and `offered`; bardo-actiond asks the owner of the app's own bus name, checked as for `Perform`, caches the answer per app (`LiveReach`, bardo-actiond `reach.rs`), asks again on `ReachChanged` and when the name appears or vanishes, and lays it over the manifest on each load, so `Registry.Manifests`, `ManifestChanged` and every agent's menu see it. Another action, another reach value, an error, a timeout or a missing interface leaves the file's value) and `Confirm1` as zbus proxies and skeletons, `introspection`, `IntentsError`, bus names and paths, and `callers` (who is calling a daemon) | zbus |
| `action-provider` | the app side of Intents1: `IntentProvider`, `ContextSource`, and behind feature `dbus` `serve`, `serve_on`, `serve_on_with` (`IntentProvider1` on the app's own name, answering bardo-actiond alone; `ServeError`). No router, no caller code | none |
| `action-client` | the caller side (`Intents` over a `Transport`: `InProcess`, `DbusTransport` behind feature `dbus` (on by default for a consumer outside the workspace; the workspace declares the crate with `default-features = false` and each desktop crate names `dbus`), whose `connect` finds or activates bardo-actiond and whose `call` carries all 20 members, and `Transport::watch` / `Intents::perform_watched` (a `Run.Perform` whose `Progress` is heard: `Previewing`, `Confirming(id)`, `Dispatched`; nothing waits for the caller); `requested` waits for a Request object's `Response`) | per transport |
| `action-fake` | test only: fixture manifests, `FakeMail`, `FakeFiles`, `FakeMenu`, `ScriptedConfirmer`, `FixedClock` (a virtual clock: `advance`, `asked`, `next_ask`), `RecordingSink`, `MemoryGrants`, `FakeSeams`, `fake_router` | none |
| `action-cli` | `bardo-do`: every app drivable from a command line generated from its manifest. A thin client over `action-client` with caller role `cli`: the command grammar, the parameter mapping, `describe` as a JSON Schema, the exit codes, text and JSON output and shell completion. It reaches the bus only through `action-client`, and never the router, Cedar or the policy point | per transport (the binary: the session bus) |
| `action-tools` | the tools an outside agent is offered, pure: `tools`, `offered` (by action-manifest's `is_offered`), `find`, `tool_of`, `tool_name`, `hints_of`, `tool_label`, `outcome_json`, `ToolSpec`/`ToolName`, `ToolFault`/`ToolRefusal`, the one tool list and tool-call preparation (`listing`, `prepare`), and the lines of the per-session edge (`EdgeRequest`, `EdgeReply`, `EdgeToken`). bardo-actions-mcp re-exports some of them; both it and bardo-agent-acp's per-session edge call `listing` and `prepare` and keep only their transport | none |
| `bardo-actions-mcp` | the MCP edge: `tools`, `tool_name`, `hints_of`, `tool_label` (from action-tools), the `agent.mcp.expose` switch (a `bool`, off by default; `settings.rs` reads `actions/settings.toml` through `action-settings`, again at every request, because this crate may not link a watcher), `ToolFault`, `McpEdge` over `rmcp`, which serves `list_tools` and `call_tool`; the binary (`McpConfig`, `claim`, `start`, `run(args, env)`: the library reads no environment; `main.rs` passes it in, and `DaemonFault::Io` holds the `io::Error`): stdio or `--socket`, off unless the settings file says `agent.mcp.expose = true`, one bus name (`org.bardo.ActionsMcp`, the `mcp` role); `--host-socket PATH` is instead the bridge an external ACP agent starts (`BoundEdge`: no bus, the session's token in `BARDO_EDGE_TOKEN`) | rmcp |
| `action-settings` | the person's settings (design/22 section 3.27): `read` (text in, `AgentSettings` out: lenient, a bad value falls back per key and is a `Fallback`), the key table (`keys.rs`, held to the schema by tests), `Locator` (`$XDG_CONFIG_HOME/actions/settings.toml`, then `$XDG_CONFIG_DIRS`), `SCHEMA` (`dist/settings/actions.settings.toml`), and `agents/`: `read_agents` (the `agents.toml` text and the agents directory in, one `AgentRow` per entry out: label, `Source` / `Install`, `ModelState` with `Availability`, `Offers`, `SignInState`; plain-words lines), `write_agent_choice` / `edit_agent_choice` (the model and sign-in way of one entry, edited in place with `toml_edit`, comments kept) and `RefreshRequest` (the arguments of `bardo-agent PROGRAM --refresh`; there is no settings bus). No bus, no runtime, no watcher: bardo-actiond owns the directory watch | the settings file |

| `bardo-actiond` | the daemon and its library: `ActiondConfig` (and the shipped `dist/actiond.toml`), the cross-app broker over the router: `HostedLink` (which answers the built-in providers in process), `AuditLog`, `DbusLink`, `SheetConfirmer`, `FileGrants`, `SystemSeams`, `Peers` (who is on a connection: the process the accounts service's `ProcCallers` names through `actiond-callers.toml`, and the roles `actiond.toml` lists for that app that its callers-file role backs; a terminal's child, by `action_wire::is_terminal_scope`, only when nothing names the process; `ProcRoot`, `/proc` unless the harness's main passes another root in `HarnessSeams`), `serve` / `serve_on` (one handler per `Intents1` interface), `signals` (`Marks`, `changes`, `pump`: the signals that say the router's state changed), `SettingsWatch` (the directory watch on `actions/settings.toml`; `apply_next` puts each change in force on the router through `Router::apply_settings`), `watch_logind` (the end of the person's session), `start` / `run` (the daemon). The library reads no environment: `run(env)` and `run_with(.., env)` take the process's lookup (`&impl Fn(&str) -> Option<String>`) from `main.rs`. | everything |
| `action-log` | the daemons' one log setup: `init(name)` starts a `tracing` subscriber that writes a line per event to standard error (the journal keeps it; with the journal's `<priority>` prefix when `JOURNAL_STREAM` is set). bardo-voiced, bardo-readerd and action-checkpoint-git log refusals and faults through `tracing` events: kinds and typed reasons only, never a prompt, an utterance or a key. With its `otlp` feature (bardo-actiond and bardo-companiond forward it; off by default) `init` also records spans and sends them as OTLP/HTTP JSON to an `http://` collector named by `OTEL_EXPORTER_OTLP_ENDPOINT` (`docs/telemetry.md`); a span is exported as its declared fields only | `tracing` (`serde_json`, `thiserror` behind `otlp`) |
| `action-procroot` | what the daemons read under a `/proc` tree, the one copy: `terminal_scope(root, pid)` (the `TerminalScope` the cgroup of a process names, from `<root>/<pid>/cgroup`) and `own_uid()` (the user the daemon runs as, from the system's `/proc/self`). Which tree is the daemon's choice, the accounts service's `ProcRoot` (`System`, or `Fake(dir)` in a test build), which bardo-actiond and bardo-companiond both take from their `main` through `HarnessSeams`; bardo-actiond's `Peers`, bardo-companiond's `Speakers`, bardo-voiced's `Peers`, the ACP tool edge and the app link use these two functions | `action-core`, `account-core` |

Layers (checked by `cargo xtask check layers`, rules in `layers.toml` at the bardo root; dev-dependencies are outside it). Every crate has one tier, named in the `[[tiers]]` entry of that check:

| Tier | Crates | Rule |
| --- | --- | --- |
| P, pure | `action-vocab`, `action-manifest`, `permission-core`, `action-core`, `action-wire`, `permission-policy`, `action-context`, `action-gate`, `action-router`, `action-tools`, `agent-acp-core`, `agent-registry` | No `std::fs`, `std::env`, `std::process`, `std::net`, `SystemTime::now`, `Instant::now`, `thread::sleep` or `tokio::` in `src/`; no dependency on tokio, zbus, rustix, nix, hyper, reqwest, Bardo, `ui-*` or any `*-dbus` crate; depends only on P crates |
| C, client / IO | `action-store`, `action-fake`, `agent-acp-host`, `agent-launch`, `agent-install`, `action-settings`, `action-settings-fs`, `action-dbus`, `agent-acp-dbus`, `action-client`, `action-provider`, `action-log`, `action-procroot` | May do IO. No app or UI words in `src/`: the identifiers `Label` (other than prov's provenance `Label`), `Help`, `Sheet`, `SettingRow`, `ui_settings`; depends on P or C crates |
| A, app / daemon | `bardo-actiond`, `bardo-actions-mcp`, `action-cli`, `agent-acp-bin` | Wiring. No `env::var` outside `main.rs` and `src/bin/`; may depend on any tier |

Dependencies point down: P to P, C to P or C, A to anything. The tiers are one `[[tiers]]` entry in
`layers.toml`: a crate depends (directly, every feature, normal and build) only on crates of its own
tier or a lower one. The per-tier source bans are `[[source]]` rules there (the pure tier's list above
in `src/`, the client tier's words, the program tier's `env::var` outside `main.rs` and `src/bin/`),
and a pure crate's direct dependencies on a bus, runtime, system-call layer, HTTP client, UI crate or
program are `[[direct]]` rules. A `pub use ...::*` fails the source rule; a `pub use` of a whole external
crate or module, a crate missing from the table and the 500-line report are not checked any more. The
reach rules in `layers.toml` hold what each crate reaches through any path (cargo tree), and a test-only
switch (the proc root, the fixture tree) is named only by the harness.

The actions service reaches the accounts service (`account-core`, `account-client`,
`account-client-dbus`, `account-dbus`), the `prov` repo and Bardo's view-only `ui-intents`. Nothing of the
shell may enter any tree of these crates (a `[[reach]]` rule in `layers.toml` with dev-dependencies and every feature on).

`action-cli` (`bardo-do`) reaches the bus only through `action-client` (today it has no direct normal dependency on `action-dbus` or `zbus`; the layer check no longer pins that), and none of `action-router`, `permission-policy` or `cedar-policy` anywhere in its tree. A terminal has no way around bardo-actiond's gate.

External boundaries: see `layers.toml` at the bardo root, checked by `cargo xtask check layers` (the rules and their reasons are written
there). `zbus` is behind `action-dbus` and `action-client`'s `dbus` feature only; the pure set
never reaches an effect crate; `cedar-policy` only through `permission-policy`; `rmcp` only in
`bardo-actions-mcp`.

## 1a. Portable core and desktop extras

The rule (Bardo design/36): everything except the desktop environment is cross-platform, and
the desktop's features are additive extras that are probed at run time and absent from foreign
builds. For the actions service that makes two sets.

**Portable core: an in-app agent.** These crates build with `--no-default-features` on macOS and
Windows, reach no `zbus`, `inotify`, `landlock`, `pipewire` or `/proc`, and carry no D-Bus type
in a public signature: `action-vocab`, `action-manifest`, `permission-core`, `action-core`, `action-wire`,
`permission-policy`, `action-context`, `action-gate`, `action-router`, `action-provider` (the app side:
`IntentProvider`, without its `dbus` feature), `action-client` (the caller side, `Intents` and `InProcess`,
without its `dbus` feature) and `action-fake`: the router, its rules and the confirmation only the person can
answer, with no other process.

**Desktop extras: one router across every app.** `action-dbus` and `action-client`'s `dbus`
feature (the transport), `bardo-actiond` (the cross-app broker and its audit trail), `bardo-actions-mcp`,
`bardo-do` (`action-cli`), `bardo-agent` (`agent-acp-bin`, over `agent-acp-host` and `agent-acp-dbus`) and
`action-settings` (the settings file the shell's pages write). These light up when
`org.bardo.Intents1` answers; a missing one means the in-app path, never an error.

Two kinds of Cargo feature, kept apart. A *platform feature* says what the OS provides (inotify,
PipeWire, `/proc`): named for the thing, off where the OS lacks it. The *app-level desktop switch*
is `desktop`, mapped by implication: a crate with a D-Bus client has
`desktop = ["dbus"]` (default on), and `dbus` stays the transport feature that pulls zbus.
`action-client` is the one such crate here (`action-dbus` is the D-Bus layer itself and has no
switch). A portable build is
`--no-default-features`.

`cargo xtask check features` is the mechanical form: `cargo hack check --no-default-features
--all-targets` on exactly the portable list (the table in `xtask/src/tasks/features.rs`), and with
`--cross` a `cargo check --target` for every cross target rustup already has. `cargo xtask check
layers` holds the rows, including the forbidden crates (the portable rows never list a bus). The seams that have no portable answer yet are the "what is still
missing" list in `FINDINGS.md` (portable-core).

## 2. Modules

| Crate | Modules |
| --- | --- |
| `action-vocab` | `units`, `ids` < `value` < `when`, `request`, `classify`, `workspace`, `clock`, `marks` |
| `action-manifest` | `manifest` < `validate`, `args` |
| `permission-core` | `review` < `mode`, `grant` < `space_access` < `grant_space`, `standing` < `limit` < `rules`, `floor`; `exec_derive`, `exec_reach` < `exec_facts`; `standing_match`, `agent_app`, `standing_offer`, `execute`, `sinks` |
| `action-core` | `checkpoint`, `compact`, `context`, `index`, `preview`, `run_end`, `schema`, `skill`, `trace`, `undo` < `message`, `external` < `call`, `confirm`, `brief`, `budget`, `spend` < `planner`, `reader`, `roster`, `derived`, `handover`, `config` < `audit` < `memory_link` (modules in one group use each other) |
| `action-wire` | `caller`, `bodies` < `request`, `reply` (with `member`) |
| `permission-policy` | `request` < `pdp` |
| `action-context` | `index`, `journal`, `registry`, `session` < `state`, `spacing`, `labels`, `asks` < `who` |
| `action-gate` | `facts`, `standing_facts`, `spans`, `policylog`, `argcheck`, `classify`, `limits`, `terminal` < `gate`, `consent`, `may_make` < `call`, `standing_ctx` < `prepared` < `driven` < `confirm` |
| `action-router` | `auth`, `seams`, `router`, `prepare`, `perform`, `perform_call`, `perform_sheet`, `finish`, `assess`, `limits`, `mode`, `standing`, `taint`, `terminal`, `dryrun`, `related`, `search`, `watch`, `control` |
| `action-dbus` | `names`, `error`, `callers`, one file per interface, `introspect` |
| `action-client` | `provider`, `transport` < `watch` < `awaiting`, `watch_bus`, `watch_in_process` < `bus` < `intents` < `provider_bus` < `serve` |
| `action-fake` | `labels`, `simple`, `mail`, `files`, `menu`, `scripted`, `seams`, `router` |
| `action-settings` | `expose`, `keys` < `read` < `locate`, `agents` (`tests`: the schema against the table) |
| `agent-registry` | `slug`, `platform`, `hash`, `snapshot`, `dirs` < `record` < `offered`, `launch` |
| `bardo-agents` | `fetch`, `run`, `unpack`, `uv`, `store` < `install` |
| `agent-launch` | `config` (reads the agents directory through `registry`), `accounts`, `names`, `lines`, `env`, `procs`, `login`, `child` < `spawn` < `supervise`, `dbus` (feature) |
| `agent-acp-host` | `names`, `taint`, `strikes`, `confine` < `files`, `court` < `tool_req`, `performer`, `link` (the SDK's client role) < `session` < `handlers`, `handshake` < `serve`, `intents_court`, `spawn` |
| `action-cli` | `exit`, `args` < `resolve`, `when` < `params`, `schema`, `outcome` < `render`, `complete`, `help` < `exec` < `lib` (`run`), `program` (the whole program over a `Process`; no globals), `session_bus` (`SessionBus`), `main` (collects the process's arguments and streams) |
| `bardo-actiond` | `config`, `builtin`, `audit`, `defaults`, `grants`, `peer`, `sheet`, `link`, `system`, `settings_watch`, `acp_gate`, `floor`, `policies`, `policies_watch`, `reach`, `space_watch`, `bus`, `serve`, `logout`, `manifests`, `signals`, `daemon` (`main`) |

## 3. One home per concept

| Concept | Home |
| --- | --- |
| who acted, effects, labels, ids of sessions, runs, tasks, messages and entities, the confirmation receipt, `Message`, `AgentRef`, `Address` | the accounts service `prov` (never redefined here) |
| the manifest and `validate`, `ActionDecl`, `ParamDecl`, `ArgSink`, `Value`, `Args` | `action-manifest::{manifest, validate}`, `action-vocab::value` |
| a parameter the router fills (`Filled`) | `action-manifest::manifest`; the filling is `action-router::filled` (section 5a) |
| the person's `agent.*` settings: the file, the key table, the schema, the lenient reader | `action-settings` (one table; the schema `dist/settings/actions.settings.toml` and the table are held to each other by its tests). The values reach the router as an `AgentConfig` (`Router::apply_settings`, read afresh by every decision) |
| the four rulings of policy (`Ruling`), the reasons to ask (`AskReason`), the coarse `DenyCode`, `Stage`, `Impact`, `ReasonCode`, `BreakerTrip`, `Strictness` (what a reviewer is told), and in `permission-core::mode` `Mode` (`Auto` or `Manual`: how a conversation's changes are handled, set per conversation; the setting `agent.start_mode` says how a new one starts, and the old `agent.strictness` and `agent.permissions` words still read into it: `ask_more` is Manual, `default` and `trust_more` are Auto) and `ModeRows` (the five rows of a mode: `agent.auto.*`, `agent.manual.*`) | `permission-core::review`: the refusals and the audit name them, so they sit below the crates that decide |
| the Cedar schema, the core policies (safety invariants that hold in every preset), the preset grid, `Pdp` and the layer rules | `permission-policy`, files in `policy/` (`core.cedar`, `presets/default/*.cedar`) |
| the policy files on disk and their reload: preset `<data dir>/bardo/actions/permissions/default/`, person `/bardo/actions/permissions/`, assistant `.../permissions/assistant/` (forbids only), administrator `/etc/bardo/permissions/` (forbids only, never skipped) | `bardo-actiond::{policies, policies_watch}`; one set is built from the core, the preset and the person, assistant and administrator layers; the router holds it behind `Router::presets()` / `set_presets`, and the rows in each call's context pick the rules that apply. A preset folder under `$XDG_DATA_HOME` wins over the system one and is logged as "edited by you" (the Settings page has no read-only row, so bardo-actiond says it in its log); an edited `auto/` or `manual/` folder from before the modes shared a grid is not read and is logged as unused |
| the terminal's rows of the grid (`principal.kind == "cli"`) and its standing grant | `policy/presets/default/grid.cedar` (`cli-asks`, `cli-destructive-asks`, `cli-granted-final`); the grant itself is `action-router::terminal` (the pure half, `held` and `grant_policy`, is `action-gate::terminal`): a task policy of the terminal's session naming the action, given only by `ConfirmAnswer::AllowedFromTerminal` |
| the `Execute` rules (S8), now the router's own (the policy point and `may_offer`, no separate function): confirm by default; a terminal-scoped standing grant stands in only for a sandboxed command; a command that cannot be sandboxed, one that can send data out (`net_reach`: a network tool, or any network in the command's sandbox or the agent process's own, R12: `Performer::with_agent_network`, either sandbox's network open), one whose arguments derive from what the agent read (`Served::derivation`; any command, if the host could not see what the agent took in), a tripped breaker and an exhausted budget ask with no "always", while the session having merely read something does not (R11; the host sends `derives` and `network` as parameters of `acpagent.terminal.run`); a reviewer can only tighten. prov's `Effect` has no `Execute` (the accounts service's frozen enum), so `EXECUTE_AS` gates it as `Outbound`. The router rules an agent's command (`acpagent.terminal.run`, with `command` and `cwd` parameters); `exec_reach` (`NetReach`, `NetAccess`, and `NetPrograms`, the list of network programs shipped as `dist/network-programs.toml` and read by `action-router`), `exec_derive` (`Served`, `Derivation`) and `exec_facts` (`ExecFacts`) are the pure R11 rules; `EXECUTE_AS`, `SandboxState` and `CannotSandbox` are what is left in `execute` (`rule_execute` and its facts were deleted once nothing called them) | `permission-core::execute` (pure); the commands run by `bardo-agent-acp::Terminals` after the router allowed them |
| limits ("always ask", "never": `Level`, `LimitLevel` (no allow), `Limit`, `limited`, `Tighten`), the sheet's `SheetLimits`, and the administrator's floor shapes (`Floor`, `FloorFile`) | `permission-core::{limit, floor}` and `action-core::confirm` (pure; the floor's TOML and path are `bardo-actiond::floor`). New limits are forbid rules (`permission-core::rules`): the assistant's in `assistant/assistant.cedar`, the person's "never" from a sheet in `never.cedar`, each named by the limit's id (`GrantStore::{add_rule, rebuilt}`; removed by `revoke_standing`, which also reloads the policy). Entries already in `limits.json` beside the grants (`GrantStore::{limits, add_limit}`) are still read: before the policy in `action-router::limits` and handed to Cedar as the `limit` fact, with the administrator's floor (core rules `limit-never`, `limit-ask`); the assistant's one action is `companion.limit.add` in `manifests/org.bardo.Companion.toml` |
| standing grants ("allow always" for an editor or an ACP agent): the key (`StandingScope`: files = action + path prefix, terminal = command prefix + cwd, outbound = action + recipient or domain; `GrantCaller::{Editor, AcpAgent}`), the match, the never-grantable rule and the offer (`may_offer`, `blocker`), the list codec | `permission-core::{standing, standing_match, standing_offer}` (pure). Held in the consent store (`GrantStore::standing`, `add_standing`, `revoke_standing`: `FileGrants` in `standing.json` beside `grants.json`, `FileGrantStore` in `<file>.standing`), read afresh on every call. `Who::grant_caller` names an editor's calls `GrantCaller::Editor(ClientName)` from the app behind the editor's connection (`Who::editor`: the app of the session's latest `Caller::editor` turn, or the connection itself for the `Editor` role); a later launcher turn in the session ends it. An editor's typed turn derives the task policy as a launcher's does (only a prompt field's turn is capped to its app plus reads) The router reads the facts (`standing_facts`), lifts the ask (`standing::StandingCtx::lifted`), audits (`StandingGranted`, `StandingUsed`, `StandingRevoked`) and serves `.Control.StandingGrants` / `.RevokeStandingGrant` (Control role) |
| `bardo-do`: the command grammar, the parameter mapping, the exit codes | `action-cli` (`args`, `params`, `exit`); a terminal's arguments are labelled `Untrusted, Source::Cli` by the router, never by the client |
| who is calling a daemon: `Identity` (the accounts service's `ProcCallers` on the daemon's connection and callers table), `Standing` (the app and role a method asks of its caller), `require`, the callers files (`/etc/bardo/<daemon>-callers.toml` under the person's own; only the system's gives a fixed role) | `action-dbus::callers`; the shipped files are `dist/<daemon>-callers.toml`, read by each daemon's `callers` module; no daemon decides standing from a bus name it owns, `GetNameOwner` or a uid |
| the planner's view and its builders: the view type | `action-core::planner`; the one builder, `planner_view`, and the `HandleTable`, `action-context::handles` |
| the handles of the planner's view: a thing's own handle (`EntityLine::handle`, minted by `action-context::handles::line` from `mint_entity` under the app's label), the stable numbering of texts and things within a task (`HandleTable::reveal` / `try_mint_text` dedupe by words, label and source; `begin_view` and `MAX_VIEW_TEXTS` bound the context's texts by evicting the oldest one the current view does not use), the compact context line and the handle section of the prompt (`agent-planner::context_text`, `render`), the target schema constrained to the held handles of its kind (`Catalogue::declaration_for`), and the typed `wrong_type` hint for a target (`step_text::target_hint`) | `action-context::handles`, `agent-planner` (conventions item 13) |
| the roster and episode lines the planner reads | `action-core::roster` (the view holds them) |
| episodes and their skeleton | the memory service `Episode`; the actions service builds the skeleton (`action-wire::skeleton_of`) and the router records it |
| the one message model | the accounts service `prov::Message`; the actions service's `MessageDraft`, `Delivery`, `InboundLine` are input and views |
| the task policy, `compare`, `covers`, `PolicyWriter`; `paths` bound the files a call targets (whole components, the standing-grant path semantics; an empty list leaves files unbounded; a target outside is `OutsideTask`; dropping every path is a widening; the writer's relative paths are anchored to the session's directory by the router) | `permission-core::task_policy` (`PolicyWriter` in `action-core::derived`), `action-router::policy` |
| the session budget, ledger, kill switch | `action-core::budget` |
| the `Intents1` wire and who may call which member | `action-wire` (`IntentsRequest`, `IntentsReply`, `CallerId`; the roles are `action_vocab::CallerRole`); the table `action-router::auth` |
| the interfaces as D-Bus | `action-dbus` and `dbus/*.xml` |
| settings values | `action-core::config` (`AgentConfig`, `SETTING_ROWS`); the keys are the shell's |
| turns and who may record one | `action-core::planner` (`TurnIn`, `UserTurn`, `TurnVia`; a turn's `from` is a `action_vocab::Caller`); the role table in `auth` |

## 4. Traits

| Trait | Home | Implemented by |
| --- | --- | --- |
| `Seams` | `action-router` | `SystemSeams` (bardo-actiond), `FakeSeams` (action-fake) |
| `AppLink`, `GrantStore` | `action-router` | `HostedLink` (over `DbusLink`), `FileGrants`; the fakes |
| `Confirmer` | `action-core` | `SheetConfirmer`, `ScriptedConfirmer` |
| `IntentProvider`, `ContextSource`, `SummonTarget` | `action-provider` | apps; `DsContextSource`, `DsSummonTarget`; the built-in providers; `FakeMail`, `FakeFiles` |
| `Transport` | `action-client` | `InProcess`, `DbusTransport` |
| `Clock` (the one clock: `now` and `after`) | `action-vocab` | `SystemClock` (action-store), `FixedClock` (action-fake) |
| `Spawn`, `AgentChild` | `agent-acp-host` | `AgentSpawn` (agent-launch) |
| `Court`, `Files` | `agent-acp-core`, `agent-acp-host` | `IntentsCourt` (over any `action-client` transport), `OsFiles`; the sheet is the router's confirmer's (the shell's) |
| `Accounts`, `Procs`, `LoginRunner` | `agent-launch` | `DbusAccounts`, `BwrapProcs`, `VisibleLogin` |

Closed sets stay enums: requests, replies, rulings, refusals, records, every machine's states,
inputs and effects.

## 5. The gate for one call, in one picture

```
caller (role from the connection) -- permits(role, member) ----------------------- refuse the request
  -> Run.Perform(call)
       arguments checked against the manifest ---------------------------------- BadArgs
       handles resolved, labels kept; SessionSaw and per-sink integrity computed by the router
       facts gathered by the router (`facts`): halt, budget, exact repeat, limit (the person's,
         the assistant's and the floor's: the strongest), taint, the grant; Rust never overrides
         what Cedar rules on them
       gate(): a mapping from the Ruling, nothing more
         Ruling from Cedar (rule-of-two, untrusted-sink, halted, over-budget, repeated, limit-never,
         limit-ask and grant-denied are core forbids no layer can lift; `tainted-always-asks` is a core forbid too; the preset's first-use asks):
           Deny ................. Refuse(code)              (worded from the rule that denied and
                                    the facts: Halted(scope), OverBudget(kind), Denied(Repeated |
                                    Never | NotAllowed); the planner sees only the code)
           Ask .................. Previewing -> Confirming  (the app's dry run; the person answers)
                                    unless a standing grant covers the call and `blocker` finds nothing
                                    never-grantable (untrusted into a sink, outside the task, breaker,
                                    budget, destructive): then the reviewer cascade below runs in its
                                    place, the grant skips only the ask, and its use is audited
           AllowJudged .......... reviewer cascade (Quick, Deliberate, SecondOpinion), tighten():
                                    every planned stage allows -> Run; any Ask or failure -> Confirm;
                                    any Deny -> Refuse
           AllowFinal ........... Run
       Confirming: a receipt only a hardware or shell input can make; voice never answers
       Dispatched -> app Outcome -> journal the undo, audit one record, breaker notes the decision
  breaker: 3 in a row, 10 of the last 50, or one goal with different arguments -> session Paused
           until the person says something
```

**Modes.** A conversation is in Auto or Manual (`Mode`), and the mode is the conversation's own:
`agent.start_mode` says how a new one starts, the shell switches it from the input box
(`Intents1.Session.SetMode`, or the `mode` a turn carries; only the shell and the control centre may,
every other role is refused `NotAllowed`, and a floor that holds Manual answers `Locked`), and
`Session.ModeChanged` says every change. The router reads the mode afresh whenever it prepares a
call, so a switch applies from the next step: a call already waiting on a sheet keeps its sheet.
A session that works for a conversation (a worker, a helper's job, a screen run whose opener named
the task that started it) resolves its mode through its parent at prepare time.

The grid is one preset, `policy/presets/default/grid.cedar`, and the rows select its rules. Settings
holds five rows per mode (`agent.auto.*`, `agent.manual.*`: `inside`, `other`, `send`, `delete`,
`screen`); the router resolves the rows of the call's mode, with the floor's locked rows set to
"asks", and hands them to Cedar as `context.rows` beside `context.mode`. A row that asks is the
absence of a permit; "check" permits `perform_unasked` only, so the call is judged; "runs" permits
both. The defaults equal the old Auto and Manual grids. Auto runs reads without a question, runs an
undoable change inside the task (`inside = runs`), sends other undoable changes to the reviewers
(`other = check`), and asks for anything that sends or deletes (`send`, `delete`); first use asks
only for a change, never for a read, and never for the assistant's own bookkeeping (the Companion
and Memory apps). A screen run asks once at its start (`.Gate.Grant`, "Let it use this app": the one
sheet; `computeruse.run.start` itself is a read and does not ask) when `screen = once`; the router remembers
the answer on the run's session (`screen_apps`) and a standing grant for the app counts the same, and
each step carries it as the context fact `run` (`allowed` or `not_asked`). The yes also lasts for the
conversation the run works for (`conversation_apps` on the end of its chain of parents): a later run
of that conversation in the same app is not asked again, unless a limit or the floor asks every time;
a new conversation asks again. An undoable step of an
allowed run runs; a step that sends or deletes asks; `screen = each` asks at every change of the run.
Manual's rows all ask, and it reviews nothing silently. The core rules (Never, limits, taint, Rule
of Two, untrusted sinks, halt, budget, mass, the administrator's floor) hold whatever the rows say.
A floor `strictness = "ask_more"` holds every conversation in Manual, and its `rows` lock rows to
"asks". A person's own rule may name `context.mode`. A rule's `@why("...")` is the plain sentence
its sheet shows (`AskReason::Said`).

A message never skips this: a `Request` in a `prov::Message` is evaluated under the receiver's
own task policy and the same pipeline. The label travels with the message and joins into the
receiver's taint; a message across Spaces is delivered and never grants a memory read.

## 5a. Router-filled arguments

A parameter may declare `filled` in its manifest (`action_manifest::Filled`); the router then fills it
and the caller never gives it. It must be optional text (`validate` refuses anything else), it is
left out of `tool_schema` (so the planner is not shown it), and `check_call` refuses a call that
sends it (`BadArgs` with `ArgFault::WrongType`). Two sources:

- `person_words`: the newest turn the person typed in the conversation the call works for
  (`RouterState::conversation_of` of the caller's session, so a screen run's session reads its
  parent's turn), labelled as the person's own words.
- `own_history`, `kinds = "<pattern>"`: the app's own records about that conversation, read
  through `MemoryLink` as `Entries` in the call's Space (`about` = the conversation thing,
  `agent_session::session_thing`, the one home the session log shares; limit 200, the newest
  200 when there are more). The value is a JSON array of the stored bodies, oldest first, labelled
  with the join of the records' labels, so an untrusted screen label stays untrusted. Memory audits
  its own reads (`Memory.Read`), as it does the recall reads.

Filling happens in `perform_once` (`filled.rs`, after `prepare`, before the app is called),
into `Prepared::filled`, and `Router::invocation` merges it over `request.args`. The sheet, the
digest, the policy and the review therefore see what the caller sent and nothing more. A value that
cannot be had (no turns, memory refuses or fails, no records) is left out; the call still runs.

## 6. Recipes

**Add an action to a built-in provider.** Edit `manifests/org.bardo.<App>.toml` (every field
written; names carry the app's prefix; an outbound action declares a recipient or destination
sink; a write without undo is destructive). `action_manifest::validate` and the router's
`Registry::unresolved` check it in `tests/it/manifests.rs`; add its behaviour to the provider:


**Add a member to `Intents1`.** (1) A variant of `IntentsRequest` and its reply in
`action-wire`; (2) its row in the `members!` list (`Member`, `IntentsRequest::member`); (3) its row in `action-router::auth`
(who may call it, and a test that names the guarantee); (4) the method in `action-dbus`'s table
for its interface; run `cargo test -p action-dbus`, which prints the new XML; replace
`dbus/org.bardo.Intents1.xml` with it in the same commit; (5) a method on `action_client::Intents`.

**Add a Cedar rule.** Write it in `policy/presets/default/grid.cedar`, keyed on `context.rows` where a mode's row should decide it (or `policy/core.cedar` for a safety invariant that must hold in every mode) with a unique `@id`; `Pdp::load` validates it
strictly against `policy/bardo.cedarschema`; add the row to `permission-policy/tests/it/grid.rs`. A rule
that tightens only is a forbid; the assistant and administrator directories may only forbid (the loader refuses a permit there).

**Add an action to every face.** Declare it in the app's manifest (recipe above) and implement it in the app's `IntentProvider`. That is all: `bardo-do <app> <action>` (`action-cli`), the MCP tool (`bardo-actions-mcp`) and the D-Bus `Run.Perform` are generated from the declaration.

**Declare a relation.** A planner never reads untrusted content, so when an action needs a thing of
another kind than the one it holds (the sender of a thread, the owner of a file) the app declares it
on the kind: `[[entities.relations]]` with `name`, `label`, `to` (a kind), `many` (`one` or `many`)
and `trust` (`third_party` when somebody else's words decide the answer, else `app_authored`). That
is all the manifest says: `validate` derives the read action `<kind>.related` (one thing of the kind,
a required `relation` choice, classes of both kinds, result the things named), the app implements it
in `Perform` like any action, and the planner reaches it as `bardo_related {"of": ..., "relation":
...}`, offered only while some action in its view resolves a relation. The router checks the answer
names things of the relation's kind (no more than `many` allows) and joins the relation's `trust`
and the labels of the handles it was asked from into the label, so an app cannot make a sender
trusted. A recipient taken from the answer meets the same sink rules as any untrusted recipient.
Tests: `tests/it/related.rs` in action-router (over `action-fake`'s mail and files).

**Add a setting.** A field of `AgentConfig` with its default, a row in `SETTING_ROWS` and an arm
of `AgentConfig::value`; the test that pins the rows to the defaults fails until all three agree.
The design/22 row and the shell key are the other repos' agents'.

## 7. Repo rules

- Licence `MIT OR Apache-2.0`; edition 2024; `unsafe_code = "deny"`; `rust-toolchain.toml` pins
  1.98.1 and the root `deny.toml` is the licence gate.
- Cross-repo dependencies are git dependencies at pinned revs (the accounts service, Bardo), so a plain
  clone builds with no sibling checkout. The pins use the same URL and rev as the other repos' pins of the
  same crates, or cargo links two copies. Local cross-repo work overrides a pin with a `[patch]` (FINDINGS.md).
  External versions are copied from Bardo's `docs/workspace-deps.toml`, never chosen here.
- Behaviour is `todo!()` behind frozen signatures, each listed in `FINDINGS.md`; shape tests
  (round trips, pinned JSON, introspection, tables) pass.
- Tests never touch the real system: no real bus, no real apps, no GPU, no real engine, no network.
  bardo-actiond serves and has a binary test on a private bus.
- The gate is `cargo xtask gate` (fmt, clippy, tests, layers, lints, deny, ...); `cargo xtask check features` checks the feature combinations.

  No crate is excluded: every crate builds and tests without hardware or network.

## 8. Install

`scripts/install.sh` installs the daemons, the units with their `<unit>.service.d/sandbox.conf`
drop-ins, the D-Bus activation files and interface XML, the settings schema, skills, the policy presets (`policy/presets` to `share/bardo/actions/permissions`), default
configuration and the caller tables (`dist/*-callers.toml` go to `/etc/bardo`). Flags:
`--prefix DIR` (default `/usr/local`), `--destdir DIR` (for packages), `--user` (under `~/.local`,
no root), `--no-build`, `--bin-dir DIR` (programs built elsewhere), `--dry-run` (print every
action), `--sandbox auto|on|off`, `--distro debian|fedora|arch`. Root steps use
`$SUDO`, else sudo, doas or pkexec, else they are printed. The sandbox keys that need a mount
namespace live only in the drop-ins; `auto` tests whether `systemd --user` can use them and leaves
them out where it cannot (Ubuntu 24.04+ by default). `dist/install-dev.sh` is still the way to
install the actions service with the accounts service for one user. The build runs from `/` with `--manifest-path` and the pinned toolchain, so it is linked by the system's own linker; clang and mold (the repo's `.cargo/config.toml`) are for working on the code, and an install never needs them.
