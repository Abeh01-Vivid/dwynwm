//! Wayland protocol handlers.

pub mod compositor;
pub mod xdg_shell;

use smithay::{
    delegate_output, delegate_seat,
    input::pointer::CursorImageStatus,
    input::{Seat, SeatHandler, SeatState},
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::output::OutputHandler,
};

use crate::state::Dwynwm;

impl SeatHandler for Dwynwm {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, _image: CursorImageStatus) {}

    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&WlSurface>) {
        // Data-device focus will be wired up when clipboard support arrives.
    }
}

delegate_seat!(Dwynwm);

impl OutputHandler for Dwynwm {}

delegate_output!(Dwynwm);
