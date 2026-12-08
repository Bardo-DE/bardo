//! One file per protocol where the compositor adds policy of its own (smithay-provided protocols
//! are covered by the wlcs suite): bind every version, happy paths, every protocol error,
//! destruction order. Every test drives the real `State` through the `Fixture`. `sandbox` is
//! the one table that is not a protocol: the globals a sandboxed client never sees (I7).

use compositor_core::geometry::PhysicalSize;
use compositor_testclient::surface::layer::{
    Anchor, KeyboardInteractivity, Layer, LayerAsk, LayerSurface,
};
use compositor_testclient::{Pattern, shm_buffer};

mod bardo_desktop;
mod bardo_shell;
mod bardo_shell_divider;
mod bardo_shell_drop;
mod bardo_shell_overview;
mod bardo_shell_reveal;
mod bardo_shell_spaces;
mod bardo_shell_trial;
mod bardo_window;
mod capture_cursor;
mod capture_dma;
mod capture_source;
mod color_management;
mod consent;
mod consent_store;
mod dead_focus;
mod foreign_toplevel_list;
mod fractional_scale;
mod gamma;
mod geometry;
mod idle_notify;
mod image_capture;
mod input_method;
mod layer_keyboard;
mod layer_shell;
mod output_management;
mod output_power;
mod popup_grab;
mod popup_input;
mod sandbox;
mod screencopy;
mod seat;
mod session_lock;
mod shm;
mod shoot;
mod text_input;
mod viewporter;
mod virtual_keyboard;
mod wlr_toplevel;
mod workspace;
mod xdg_foreign;
mod xdg_grab;
mod xdg_shell;
mod xdg_toplevel_icon;

/// A layer at the centre of the output, at `level`, taking the keyboard exclusively.
pub(crate) fn focused(level: Layer, namespace: &'static str) -> LayerAsk {
    LayerAsk {
        level,
        namespace,
        anchor: Anchor::empty(),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::Exclusive,
        size: (400, 300),
    }
}

/// Maps `ask` the way a shell does: create, wait for the configure, acknowledge it and attach
/// a buffer of the configured size.
pub(crate) fn map(
    fixture: &mut compositor_testkit::Fixture,
    id: compositor_testkit::ClientId,
    ask: &LayerAsk,
) -> LayerSurface {
    let layer = LayerSurface::create(fixture.client(id), ask).expect("a layer surface");
    fixture.pump();
    let configure = layer.configure().expect("the initial configure");
    assert!(layer.ack(fixture.client(id)));
    let size = PhysicalSize {
        w: configure.width.max(ask.size.0),
        h: configure.height.max(ask.size.1),
    };
    let buffer = shm_buffer(fixture.client(id), size, Pattern::Solid(0xff20_2020));
    layer.show(fixture.client(id), &buffer);
    fixture.pump();
    layer
}

/// The one shape of every "is cut" cap test: `ask` runs `cap` times and the client is still
/// connected after a pump, then once more and the compositor has cut it (the system backend
/// sends no error first, so the connection is simply closed).
pub(crate) fn cut_past_cap(
    fixture: &mut compositor_testkit::Fixture,
    client: compositor_testkit::ClientId,
    cap: usize,
    mut ask: impl FnMut(&mut compositor_testkit::Fixture),
) {
    for _ in 0..cap {
        ask(fixture);
    }
    fixture.pump();
    assert!(
        fixture.client(client).is_connected(),
        "up to the cap is allowed"
    );
    ask(fixture);
    fixture.pump();
    assert!(
        !fixture.client(client).is_connected(),
        "the client past the cap is cut"
    );
}
