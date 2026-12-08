//! Toplevel dispatch: the list and its handles.
//!
//! The list gives a window its identity, title and app id; the Bardo window objects (see
//! `bardo`) add state and place, matched by identifier.

use wayland_client::{Connection, Dispatch, QueueHandle, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self, ExtForeignToplevelListV1},
};

use super::wire::{Wire, number_of};
use crate::event::DesktopEvent;
use crate::keys::ToplevelKey;
use crate::names::ToplevelIdentifier;
use crate::toplevel::{ToplevelChange, ToplevelEvent};

fn toplevel_event(wire: &mut Wire, event: ToplevelEvent) {
    wire.emit(DesktopEvent::Toplevel(event));
}

fn change(wire: &mut Wire, key: ToplevelKey, change: ToplevelChange) {
    toplevel_event(wire, ToplevelEvent::Changed { key, change });
}

/// A list handle's event.
pub(super) fn on_listed(
    wire: &mut Wire,
    key: ToplevelKey,
    event: ext_foreign_toplevel_handle_v1::Event,
) {
    use ext_foreign_toplevel_handle_v1::Event;
    match event {
        Event::Title { title } => change(wire, key, ToplevelChange::Title(title)),
        Event::AppId { app_id } => change(wire, key, ToplevelChange::AppId(app_id)),
        Event::Identifier { identifier } => {
            let identifier = ToplevelIdentifier::new(identifier);
            change(wire, key, ToplevelChange::Identifier(identifier.clone()));
            // On Bardo arm the window object of the same identifier may be waiting.
            for event in wire.linker.listed(key, &identifier) {
                wire.emit(event);
            }
        }
        Event::Done => toplevel_event(wire, ToplevelEvent::Done(key)),
        Event::Closed => {
            wire.linker.unlisted(key);
            toplevel_event(wire, ToplevelEvent::Closed(key));
            if let Some(handle) = wire.handles.listed.remove(&key) {
                handle.destroy();
            }
        }
        _ => {}
    }
}

/// The list's event: a new handle, or `finished`.
pub(super) fn on_list(wire: &mut Wire, event: ext_foreign_toplevel_list_v1::Event) {
    if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
        let key = ToplevelKey::new(number_of(&toplevel));
        wire.handles.listed.insert(key, toplevel);
        toplevel_event(wire, ToplevelEvent::Opened(key));
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for Wire {
    fn event(
        state: &mut Self,
        _proxy: &ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        on_list(state, event);
    }

    event_created_child!(Wire, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for Wire {
    fn event(
        state: &mut Self,
        proxy: &ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        on_listed(state, ToplevelKey::new(number_of(proxy)), event);
    }
}
