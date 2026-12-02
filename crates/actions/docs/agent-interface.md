# The agent interface: what we take from MCP, and what stays ours

Status: design, accepted 2026-12-03. First implementation: Settings (see "Order of work").

## The question

Agents reach the desktop through three edges, all generated from one declaration per action (the
app's intents manifest), and every call goes through the router (`actiond`):

- `bardo-do`, the command line, for people, scripts and agents that live in a shell;
- `bardo-actions-mcp`, an MCP server for outside agents (off by default);
- the built-in assistant's own tools.

D-Bus is the wiring between the router and the apps. It is never an agent's edge: a call on an
app's bus name skips the router, so it carries no proven caller, no provenance label, no policy
and no confirmation sheet.

MCP has grown a set of features out of what people learned agents need. Should the desktop adopt
MCP as its model, or learn from it?

## Answer

Keep the manifest and the router as the core; MCP is the preferred edge for outside agents.
Adopting MCP inside would mean rebuilding on top of it what a desktop needs and MCP leaves to the
host: who is calling (a proven program and session, not a client name), provenance (untrusted
text cannot quietly drive a risky action), undo and dry-run previews, and one policy above every
app (allow, ask once, ask every time, grants scoped to a session). On this desktop the host is us.

But several MCP features answer real needs the manifest does not cover yet. They belong in the
manifest, so every edge gets them, not only MCP.

## What MCP has and where we stand

| MCP feature | The need behind it | Here |
|---|---|---|
| Tool hints (read-only, destructive, idempotent, open-world) | Hosts must know what a call does | Covered and stronger: `effect` and `reach` are enforced by the router; `action-mcp` maps them to the hints (`edge.rs`, `annotations`) |
| Resources and subscriptions | Agents need context, and to hear when it changes | Half: `context` and `search` read; nothing tells an agent that a thing changed |
| Elicitation | Calls lack information the person must give | Half: the confirmation sheet asks yes or no; nothing asks for a missing or ambiguous value |
| Completions | Agents guess identifiers badly | Missing: no per-parameter suggestions |
| Progress and cancellation | Long calls need feedback and a stop | Covered: `latency = "long"` reports progress; runs can be cancelled |
| Prompts | Workflows the person starts | Covered by skills |
| List-changed notices | Tools come and go | Missing: installing or removing an app does not tell a connected agent |
| Sampling | A tool needs a model | Not needed: apps use the inference service |

What MCP does not have and we keep: proven caller identity, provenance labels, undo, dry-run
previews, the policy layer and session-scoped grants.

## What we add to the manifest

1. **Watches.** An action kind `watch` on a thing or a key: the app emits a change, the router
   checks the watcher may still read it, and every edge delivers it (MCP: resource
   subscriptions; `bardo-do`: a streaming `--watch`; the assistant: an event in its turn). A
   watch is a read: the same policy as reading, no confirmation.
2. **Suggestions for a parameter.** A parameter may name a `suggest` source: an action of the
   same app that returns the valid values with a label (`screen_sharing.list` for `--app`). The
   router serves it (MCP: completions; `bardo-do`: shell completion and the error for a wrong
   value; the assistant: the tool schema's examples). An agent never needs to guess an id.
3. **Asking for a missing value.** When a required parameter is missing or matches more than one
   thing, the router may ask the person on the desktop's own sheet, with the suggestions as the
   choices, and fill the answer in as person-given (trusted) instead of failing the call. Only
   the desktop draws this sheet; an app or an MCP server never draws its own (MCP: elicitation,
   but the consent stays with the host).
4. **Telling edges that the action list changed.** The registry emits a change when a manifest
   is installed, removed or its grants change; `action-mcp` sends the list-changed notice.
5. **Finding actions in steps.** Every app's actions as flat tools does not scale (models pick
   worse past a few dozen tools). Edges offer skills and search first, then the specific action;
   `action-mcp` lists a small set (search, describe, call) plus the session's granted actions.

## Order of work

Settings goes first; it is small, it is used by people and agents, and it has a real case for
each feature:

1. `settings.screen_sharing.{list,allow,revoke}` (lane screen-cli): the actions themselves; allow
   asks every time (`reach = "ask_always"`), because it hands out the screen and the keyboard and
   pointer.
2. Suggestions: `--app` of allow and revoke suggests from `screen_sharing.list`; `--key` of
   `key.read` and `key.set` from the settings schema.
3. Asking for a missing value: `screen_sharing.allow` with no `--app` asks the person to pick an
   app on the sheet.
4. Watches: `settings.key.watch --key <key>` and a watch on the screen-sharing list.
5. Then the edges: list-changed and step-wise discovery in `action-mcp`, registering it with
   coding agents, and the other apps.

## Open questions

- Grants for a terminal agent: decided 2026-12-03, the responsible app (macOS's model). A privacy
  question is asked about, and its answer kept for, the app the person launched that is responsible
  for the process (a terminal, for a tool run in one of its tabs), not the process; nothing is
  specific to agents. See the compositor's ARCHITECTURE.md, consent section.
- Watch delivery on `bardo-do`: a long-lived process per watch, or a socket the terminal holds.
