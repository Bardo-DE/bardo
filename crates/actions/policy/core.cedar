// The core policy set: the safety invariants that hold in every mode and that no later layer
// (preset, person, administrator) may lift. It is compiled in. Cedar is default-deny
// and forbid overrides permit, so a rule here cannot be undone by a permit written anywhere else.
// Two queries run per call (see bardo.cedarschema); the grid that says how far each cell gets
// is the preset's (`presets/default/grid.cedar`, keyed on `context.rows`).

// ---- Forbids that refuse (Deny) ----------------------------------------------------------

// An action the app keeps for the person is not for an agent.
@id("hidden-from-agents")
forbid (principal, action, resource)
when { resource.reach == "hidden" && principal.kind != "user" };

// A denied consent stays denied.
@id("grant-denied")
forbid (principal, action, resource)
when { context.grant == "denied" && principal.kind != "user" };

// An external MCP client never reaches into another Space.
@id("mcp-other-space")
forbid (principal, action, resource)
when { principal.kind == "mcp" && context.target_space == "other" };

// The facts below are gathered by the router (the kill switch, the breaker, the limits) and ruled
// on here, so a refusal is always a Cedar ruling. The router only words it: `halted` as
// "stopped", `repeated` as "the same call was already refused", `limit-never` as "you said
// never".

// The Space is stopped by the kill switch.
@id("halted")
forbid (principal, action == Bardo::Action::"perform", resource)
when { context.halt == "halted" };

// The exact call was denied before.
@id("repeated")
forbid (principal, action == Bardo::Action::"perform", resource)
when { context.repeat == "repeated" };

// A limit says never (the person's or the administrator's floor): refused
// without asking, whatever is granted.
@id("limit-never")
forbid (principal, action == Bardo::Action::"perform", resource)
when { context.limit == "never" };

// ---- Forbids that ask --------------------------------------------------------------------

// Rule of Two: private data, untrusted input and an outbound channel never meet in one
// session without the person.
@id("rule-of-two")
forbid (principal, action == Bardo::Action::"perform_unasked", resource)
when {
  resource.effect == "outbound" &&
  context.saw_private == "seen" &&
  context.saw_untrusted == "seen"
};

// Arguments are gated by the integrity of the sink they feed, never by string matching: an
// untrusted value in a recipient, destination, path or body of an outbound or destructive act
// asks.
@id("untrusted-sink")
forbid (
  principal,
  action == Bardo::Action::"perform_unasked",
  resource
)
when {
  (resource.effect == "outbound" || resource.effect == "destructive") &&
  (context.sinks.recipient == "untrusted" ||
   context.sinks.destination == "untrusted" ||
   context.sinks.path == "untrusted" ||
   context.sinks.body == "untrusted")
};

// A limit says always ask: no grant, standing grant or approval stands in for the question.
@id("limit-ask")
forbid (
  principal,
  action == Bardo::Action::"perform_unasked",
  resource
)
when { context.limit == "ask" };

// A caller that read untrusted content cannot lean on an "always" grant for anything that
// changes something: it asks once more. Reading stays free, or one mail read would put a
// question on every read after. (The terminal is held to the same: a recorded always-grant for
// it is no more standing than an agent's.) It lives here so an edited preset cannot drop it.
@id("tainted-always-asks")
@why("It read something you did not write, so it asks again before changing anything.")
forbid (
  principal,
  action == Bardo::Action::"perform_unasked",
  resource
)
when {
  context.grant == "always" &&
  context.taint == "tainted" &&
  resource.effect != "read" &&
  principal.kind != "user"
};
