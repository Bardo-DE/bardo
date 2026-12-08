//! `org.bardo.Compositor1.Connect` in the event loop (P2-Z).
//!
//! The D-Bus object proves each caller on the bus thread and forwards the call down a calloop
//! channel, and [`answer`] decides it with the `State` in hand: the role the caller proved against
//! the role it asked for (`compositor_connect::hand_out`), and the server end of the new socket
//! inserted into the display as a client of that role.
//!
//! `compositor-connect` makes the socket pair and the decision; only this crate can build a
//! client's data (its key, its gone queue), so the insertion is here. Frozen at P2-Z; filled
//! by P2-Q2.

use crate::State;
use crate::clients::{Vetting, insert_client};
use crate::core_loop::{feed, tty::desktop_extent};
use account_core::PeerIdentity;
use compositor_connect::{
    KeymapText, RefuseWhy, RemoteEvent, RemoteHandle, RemoteKinds, Standing, hand_out,
    open_remote_eis, portal_may_connect,
};
use compositor_core::Event;
use compositor_core::input::{InputEvent, PortalSessionId};
use compositor_ipc::dbus::{
    ConnectAsk, ConnectCall, ConnectRefusal, ConnectReply, EndAsk, GoneAsk, RemoteAsk,
};
use compositor_wayland::ClientState;
use compositor_wayland::seat_keymap::keymap_text;
use smithay::reexports::calloop::channel::{Channel, Event as ChannelEvent};
use smithay::reexports::calloop::{Error as LoopError, LoopHandle, RegistrationToken};

/// Starts answering `calls` on `handle`'s loop.
///
/// # Errors
///
/// Returns [`LoopError`] when the calls channel cannot be inserted into the event loop.
pub fn attach(
    handle: &LoopHandle<'static, State>,
    calls: Channel<ConnectCall>,
) -> Result<(), LoopError> {
    handle
        .insert_source(calls, |event, (), state: &mut State| {
            if let ChannelEvent::Msg(call) = event {
                let reply = answer(state, call.ask);
                // A caller that gave up has dropped the receiver; nothing to tell it.
                let _ = call.reply.send(reply);
            }
        })
        .map_err(LoopError::from)?;
    Ok(())
}

/// Decides one `Connect`: the standing `ask.caller` proved against `ask.role`.
///
/// On a grant the server end of a new socket pair is inserted as a client with that role (the model
/// hears `ClientConnected`), and the client end is the reply.
pub fn answer(state: &mut State, ask: ConnectAsk) -> ConnectReply {
    if let Some(gone) = ask.gone {
        return answer_gone(state, &gone);
    }
    let caller = ask.caller.standing();
    if let Some(remote) = ask.remote {
        return answer_remote(state, remote, ask.owner, &caller);
    }
    if let Some(end) = ask.end {
        return answer_end(state, end, &caller);
    }
    let handed = match hand_out(&ask.role, &caller) {
        Ok(handed) => handed,
        Err(why) => return ConnectReply::Refused(refusal_of(why)),
    };
    // A handed-out connection is the shell's or the portal's, trusted by how it
    // was obtained (the portal's only for the screen and the windows: `Class::of`); its peer stays
    // unproven (the app it belongs to is `ask.caller.app`, kept below).
    let client = match insert_client(
        state,
        handed.server,
        handed.role,
        PeerIdentity::Unproven,
        Vetting::Unjudged,
    ) {
        Ok(client) => client,
        Err(error) => {
            tracing::warn!(%error, "a handed-out connection could not be inserted");
            return ConnectReply::Refused(ConnectRefusal::Unavailable);
        }
    };
    if let Some(data) = ClientState::of(&client) {
        state
            .connections
            .handed
            .insert(data.key, ask.caller.app.clone());
    }
    ConnectReply::Granted(handed.client)
}

/// What the caller is told for a hand-out `hand_out` refused. A socket pair that could not be
/// made is logged here (`compositor-connect` has no logger).
fn refusal_of(why: RefuseWhy) -> ConnectRefusal {
    match why {
        RefuseWhy::UnknownUnit => ConnectRefusal::UnknownUnit,
        RefuseWhy::RoleNotAllowed => ConnectRefusal::RoleNotAllowed,
        RefuseWhy::NoSocket => {
            tracing::warn!("a socket pair for a handed-out connection could not be made");
            ConnectRefusal::Unavailable
        }
    }
}

/// Whether the caller holds the portal's role: the one caller that may open or end a remote EIS
/// socket (the bus thread proved the role; this is the second line).
fn portal_only(caller: &Standing) -> Result<(), ConnectRefusal> {
    if portal_may_connect(caller) {
        Ok(())
    } else {
        Err(ConnectRefusal::RoleNotAllowed)
    }
}

/// Decides one `ConnectEis`: only the portal may have a remote EIS socket.
///
/// On a grant the server end becomes an event-loop source whose input is fed to the model tagged as
/// the remote origin of portal session `remote.session`, with a device slot of its own (minted
/// here, one per connection: CASW-19); the client end is the reply.
pub fn answer_remote(
    state: &mut State,
    remote: RemoteAsk,
    owner: Option<String>,
    caller: &Standing,
) -> ConnectReply {
    if let Err(why) = portal_only(caller) {
        return ConnectReply::Refused(why);
    }
    let session = PortalSessionId(remote.session);
    match open_socket(state, session, remote.devices, owner) {
        Ok(client) => ConnectReply::Granted(client),
        Err(why) => ConnectReply::Refused(why),
    }
}

/// Opens a remote input socket for portal session `session` offering the `devices` bit set: its
/// server end becomes an event-loop source feeding the model input tagged as that session's
/// remote origin, with a device slot of its own (CASW-19), asked for by the bus connection
/// `owner`. The client end is returned.
fn open_socket(
    state: &mut State,
    session: PortalSessionId,
    devices: u32,
    owner: Option<String>,
) -> Result<std::os::fd::OwnedFd, ConnectRefusal> {
    let Some(slot) = state.connections.remote.mint() else {
        tracing::warn!("every remote input slot has been used");
        return Err(ConnectRefusal::Unavailable);
    };
    let extent = desktop_extent(state);
    // The seat's keymap now, the one `wl_keyboard` clients have: the keyboard device is told it.
    let Some(keymap) = keymap_text(state.wl.seat.keymap.running()).map(KeymapText::new) else {
        tracing::warn!("the seat's keymap could not be compiled for a remote keyboard");
        return Err(ConnectRefusal::Unavailable);
    };
    let kinds = RemoteKinds::from_wire(devices);
    let grant = open_remote_eis(session, slot, kinds, extent, keymap).map_err(|error| {
        tracing::warn!(%error, "a remote input socket could not be made");
        ConnectRefusal::Unavailable
    })?;
    let inserted = state.event_loop.insert_source(
        grant.source,
        move |event, (), state: &mut State| match event {
            RemoteEvent::Input(input) => {
                let at = state.clock.now();
                deliver_remote(state, input.at(at));
            }
            RemoteEvent::Ended => state.connections.remote.closed(slot),
        },
    );
    match inserted {
        Ok(token) => {
            state.connections.remote.opened(grant.handle, token, owner);
            Ok(grant.client)
        }
        Err(error) => {
            tracing::warn!(%error, "a remote input source could not be inserted");
            Err(ConnectRefusal::Unavailable)
        }
    }
}

/// Decides one `EndEis`: only the portal may end a session.
///
/// Every socket handed out for `end.session` is taken out of the loop (its server end closes, so
/// the app is disconnected and sends nothing more), and the keys and buttons it still held are
/// released. A session with no open socket is not an error: the portal may end one that already
/// hung up.
pub fn answer_end(state: &mut State, end: EndAsk, caller: &Standing) -> ConnectReply {
    if let Err(why) = portal_only(caller) {
        return ConnectReply::Refused(why);
    }
    let ended = state
        .connections
        .remote
        .end_for(PortalSessionId(end.session));
    close(state, ended);
    ConnectReply::Ended
}

/// The portal's bus connection `gone.owner` left the bus (a restart, a crash).
///
/// Every remote socket it asked for is closed and the keys and buttons held are let go,
/// so an app does not keep injecting input into a session nobody is accounting for any more
/// (NEW-PI-8).
pub fn answer_gone(state: &mut State, gone: &GoneAsk) -> ConnectReply {
    let ended = state.connections.remote.end_owner(&gone.owner);
    close(state, ended);
    ConnectReply::Ended
}

/// Takes `ended` out of the loop and lets go of what each held.
fn close(state: &mut State, ended: Vec<(RemoteHandle, RegistrationToken)>) {
    for (handle, token) in ended {
        state.event_loop.remove(token);
        for release in handle.release() {
            let at = state.clock.now();
            deliver_remote(state, release.at(at));
        }
    }
}

/// One input event from a remote session into the model, by the path every input takes. Its
/// origin was set where it entered (`compositor-connect`'s EIS) and is not changed here.
pub fn deliver_remote(state: &mut State, event: InputEvent) {
    feed(state, vec![Event::Input(event)]);
}
