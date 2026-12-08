// The permissions grid, one for both modes. Settings holds three rows for each mode
// (`agent.auto.*`, `agent.manual.*`). The router resolves the rows of the call's mode and hands
// them to Cedar as `context.rows`; this grid permits on them, so there is one set of rules and
// the rows pick the rules that apply. `context.mode` is there for a person's own rule that
// should hold in one mode only.
//
// Cedar is default-deny and forbid overrides permit. Two queries run per call (see
// bardo.cedarschema): `perform` not permitted is Deny, `perform_unasked` not permitted is Ask,
// both permitted is Allow. A row that "asks" is the absence of a permit; "runs" permits.
//
// Layout: the permit rules say how far each cell gets; the forbid rules below ask. The invariants
// that refuse or hold in every mode (untrusted sinks, hidden actions, denied consent, limits) are
// `core.cedar`'s; no row can lift them. "T" below means every sink argument is trusted.
//
//   Effect / condition                       Row                        Result
//   Read                                     (none)                     runs, with no question
//   Undoable write, T                        inside = runs              runs
//   Outbound, T recipient                    send = runs                runs
//   Destructive, T path                      delete = runs              runs
//   Any other cell                           (a row that asks)          ask
//
// First use asks only for a change, never for a read. The terminal (`bardo-do`, principal kind
// "cli") has its own rows: a read runs; an undoable, outbound or destructive act asks, unless
// the person gave a standing grant for that action from the terminal, in which case it runs; a
// destructive act always asks; a hidden action is denied (hidden-from-agents).

// ---- Permits: the grid -------------------------------------------------------------------

// Everything is permitted to be attempted; the forbids below and the absence of the stricter
// permits decide what happens to it. Without this, a call with no stricter permit would be a
// Deny instead of an Ask.
@id("attempt")
permit (
  principal,
  action in [
    Bardo::Action::"perform",
    Bardo::Action::"search",
    Bardo::Action::"preview",
    Bardo::Action::"suggest",
    Bardo::Action::"read_context",
    Bardo::Action::"undo",
    Bardo::Action::"index_push"
  ],
  resource
);

// A read runs; the Space, consent, reach and mass rules below still ask.
@id("read-final")
permit (principal, action == Bardo::Action::"perform_unasked", resource)
when { resource.effect == "read" };

// The person's own act from the launcher skips policy: the app's own alerts apply.
@id("user-launcher")
permit (principal, action == Bardo::Action::"perform_unasked", resource)
when { principal.kind == "user" && context.origin == "launcher" };

// An undoable write with trusted arguments runs when the row says so.
@id("undoable-trusted-final")
permit (principal, action == Bardo::Action::"perform_unasked", resource)
when {
  resource.effect == "undoable_write" &&
  context.rows.inside == "runs" &&
  context.sinks.recipient == "trusted" &&
  context.sinks.destination == "trusted" &&
  context.sinks.body == "trusted" &&
  context.sinks.path == "trusted"
};

// Sending, when the person said it goes ahead: the recipient is trusted. An untrusted sink and
// the first-use question still ask (core and the forbids below).
@id("outbound-final")
permit (principal, action == Bardo::Action::"perform_unasked", resource)
when {
  resource.effect == "outbound" &&
  context.rows.send == "runs" &&
  context.sinks.recipient == "trusted"
};

// Deleting, when the person said it goes ahead: the path is trusted.
@id("destructive-final")
permit (principal, action == Bardo::Action::"perform_unasked", resource)
when {
  resource.effect == "destructive" &&
  context.rows.delete == "runs" &&
  context.sinks.path == "trusted"
};

// The terminal: the person gave a standing grant for this action ("allow from the terminal: this
// action, until logout"), so it runs. The forbids below (untrusted sinks, mass, ask-always) still
// ask.
@id("cli-granted-final")
permit (principal, action == Bardo::Action::"perform_unasked", resource)
when {
  principal.kind == "cli" &&
  resource.effect != "read" &&
  context.terminal == "granted"
};

// ---- Forbids that ask --------------------------------------------------------------------

// The target lives in another Space.
@id("cross-space")
@why("This reaches into a different Space than the one you are working in.")
forbid (principal, action == Bardo::Action::"perform_unasked", resource)
when { context.target_space == "other" && principal.kind != "user" };

// More things than the mass threshold (a read touches nothing).
@id("mass")
@why("This changes a lot of things at once.")
forbid (principal, action == Bardo::Action::"perform_unasked", resource)
when {
  resource.effect != "read" &&
  context.count > context.mass_at &&
  principal.kind != "user"
};

// An action the manifest says asks every time.
@id("ask-always")
@why("This app asks every time before it does this.")
forbid (principal, action == Bardo::Action::"perform_unasked", resource)
when { resource.reach == "ask_always" && principal.kind != "user" };

// A terminal cannot tell the person from an agent typing in it: anything but a read asks unless
// the person gave a standing grant for this action from the terminal.
@id("cli-asks")
@why("A terminal cannot tell you from a program typing in it, so it asks.")
forbid (principal, action == Bardo::Action::"perform_unasked", resource)
when {
  principal.kind == "cli" &&
  resource.effect != "read" &&
  context.terminal == "not_granted"
};

// A standing terminal grant never covers a destructive act.
@id("cli-destructive-asks")
@why("Deleting from a terminal always asks.")
forbid (principal, action == Bardo::Action::"perform_unasked", resource)
when { principal.kind == "cli" && resource.effect == "destructive" };

// First use of this app, class and Space, or a grant that asks once, asks for a change, never for a
// read. The terminal has no class grants: a read from it is allowed and everything else asks by
// the rules above.
@id("first-use")
@why("This is the first time it has been allowed to do this here.")
forbid (principal, action == Bardo::Action::"perform_unasked", resource)
when {
  (context.grant == "none" || context.grant == "once") &&
  resource.effect != "read" &&
  principal.kind != "user" &&
  principal.kind != "cli"
};

// An external MCP client may read; anything else asks. An outside coding agent's host is not an
// MCP client: its calls (the `org.bardo.AcpAgent` pseudo-app, which only that role may call) are
// ruled by the grid above and by taint, so a standing grant of the program can stand in for the
// ask where the named rules allow.
@id("mcp-asks")
@why("Another app asked for this, so it checks with you before changing anything.")
forbid (principal, action == Bardo::Action::"perform_unasked", resource)
when { principal.kind == "mcp" && resource.effect != "read" }
unless { resource in Bardo::App::"org.bardo.AcpAgent" };
