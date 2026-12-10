//! `xdg-shell` toplevel and popup handling.

use smithay::{
    delegate_xdg_shell,
    desktop::{PopupKind, PopupManager, Space, Window},
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::protocol::{wl_seat, wl_surface::WlSurface},
    },
    utils::Serial,
    wayland::{
        compositor::with_states,
        shell::xdg::{
            PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
            XdgToplevelSurfaceData,
        },
    },
};

use crate::state::Dwynwm;

impl XdgShellHandler for Dwynwm {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let window = Window::new_wayland_window(surface.clone());
        let output_size = self
            .output
            .as_ref()
            .and_then(|output| self.space.output_geometry(output))
            .map(|geometry| geometry.size);

        surface.with_pending_state(|state| {
            state.states.set(xdg_toplevel::State::Activated);
            if let Some(size) = output_size {
                state.size = Some(size);
                state.bounds = Some(size);
            }
        });

        self.space.map_element(window.clone(), (0, 0), true);
        self.focus_window(&window);
        tracing::debug!("mapped new xdg toplevel");
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        if let Err(error) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            tracing::warn!(?error, "failed to track popup");
        }
    }

    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        surface.send_repositioned(token);
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {
        // Popup grabs are handled in a later compatibility phase.
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        let window = self
            .space
            .elements()
            .find(|window| {
                window
                    .toplevel()
                    .is_some_and(|toplevel| toplevel.wl_surface() == surface.wl_surface())
            })
            .cloned();

        if let Some(window) = window {
            self.space.unmap_elem(&window);
            tracing::debug!("unmapped destroyed xdg toplevel");
        }
        self.popups.cleanup();

        if let Some(next) = self.space.elements().last().cloned() {
            self.focus_window(&next);
        } else {
            self.clear_focus();
        }
    }
}

delegate_xdg_shell!(Dwynwm);

/// Handles initial configure delivery when a toplevel or popup is committed.
pub fn handle_commit(popups: &mut PopupManager, space: &Space<Window>, surface: &WlSurface) {
    if let Some(window) = space
        .elements()
        .find(|window| {
            window
                .toplevel()
                .is_some_and(|toplevel| toplevel.wl_surface() == surface)
        })
        .cloned()
    {
        let initial_configure_sent = with_states(surface, |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .expect("toplevel surfaces have xdg surface data")
                .lock()
                .expect("xdg surface data is not poisoned")
                .initial_configure_sent
        });

        if !initial_configure_sent {
            window
                .toplevel()
                .expect("the window is a toplevel")
                .send_configure();
        }
    }

    popups.commit(surface);

    if let Some(PopupKind::Xdg(popup)) = popups.find_popup(surface)
        && !popup.is_initial_configure_sent()
        && let Err(error) = popup.send_configure()
    {
        tracing::warn!(?error, "failed to send initial popup configure");
    }
}
