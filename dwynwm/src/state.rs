//! Centralized compositor state.
//!
//! Calloop passes a single mutable reference to this state through the event
//! loop. Keeping it centralized avoids shared pointers and synchronization
//! between event sources.

use std::error::Error;
use std::ffi::OsString;
use std::sync::Arc;
use std::time::{Duration, Instant};

use calloop::LoopSignal;
use smithay::{
    desktop::{PopupManager, Space, Window, WindowSurfaceType},
    input::{Seat, SeatState},
    output::Output,
    reexports::wayland_server::{
        DisplayHandle,
        backend::{ClientData, ClientId, DisconnectReason},
        protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        output::OutputManagerState,
        shell::xdg::XdgShellState,
        shm::ShmState,
    },
};

/// Top-level compositor state.
pub struct Dwynwm {
    start_time: Instant,
    loop_signal: LoopSignal,
    exit_requested: bool,

    /// Handle for creating clients and flushing protocol events.
    pub display_handle: DisplayHandle,
    /// Name of the Wayland socket clients connect to.
    pub socket_name: OsString,
    /// The nested output created by the active backend.
    pub output: Option<Output>,

    /// Window and popup bookkeeping.
    pub space: Space<Window>,
    pub popups: PopupManager,

    /// Smithay protocol state.
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Self>,
    pub seat: Seat<Self>,
}

impl Dwynwm {
    /// Creates the compositor state and registers the initial Wayland globals.
    pub fn new(
        display_handle: DisplayHandle,
        loop_signal: LoopSignal,
        socket_name: OsString,
    ) -> Result<Self, Box<dyn Error>> {
        let compositor_state = CompositorState::new::<Self>(&display_handle);
        let xdg_shell_state = XdgShellState::new::<Self>(&display_handle);
        let shm_state = ShmState::new::<Self>(&display_handle, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&display_handle);

        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&display_handle, "dwynwm");
        seat.add_keyboard(Default::default(), 200, 25)?;
        seat.add_pointer();

        Ok(Self {
            start_time: Instant::now(),
            loop_signal,
            exit_requested: false,
            display_handle,
            socket_name,
            output: None,
            space: Space::default(),
            popups: PopupManager::default(),
            compositor_state,
            xdg_shell_state,
            shm_state,
            output_manager_state,
            seat_state,
            seat,
        })
    }

    /// Returns how long the compositor has been running.
    pub fn uptime(&self) -> Duration {
        self.start_time.elapsed()
    }

    /// Requests a clean shutdown of the event loop.
    pub fn request_exit(&mut self) {
        self.exit_requested = true;
        self.loop_signal.stop();
    }

    /// Returns whether a shutdown has been requested.
    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    /// Returns the surface and local coordinates under a position in the space.
    pub fn surface_under(
        &self,
        position: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        self.space
            .element_under(position)
            .and_then(|(window, location)| {
                window
                    .surface_under(position - location.to_f64(), WindowSurfaceType::ALL)
                    .map(|(surface, local)| (surface, (local + location).to_f64()))
            })
    }

    /// Raises a window and gives it keyboard focus.
    pub fn focus_window(&mut self, window: &Window) {
        self.space.raise_element(window, true);

        for other in self.space.elements() {
            if let Some(toplevel) = other.toplevel() {
                toplevel.send_pending_configure();
            }
        }

        let Some(toplevel) = window.toplevel() else {
            return;
        };
        let surface = toplevel.wl_surface().clone();
        let keyboard = self
            .seat
            .get_keyboard()
            .expect("the seat always has a keyboard");
        keyboard.set_focus(self, Some(surface), SERIAL_COUNTER.next_serial());
    }

    /// Removes keyboard focus from every window.
    pub fn clear_focus(&mut self) {
        let keyboard = self
            .seat
            .get_keyboard()
            .expect("the seat always has a keyboard");
        keyboard.set_focus(
            self,
            Option::<WlSurface>::None,
            SERIAL_COUNTER.next_serial(),
        );
    }
}

/// Per-client data required by Smithay's compositor protocol implementation.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}

    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

/// Creates the per-client data container.
pub fn new_client_state() -> Arc<ClientState> {
    Arc::new(ClientState::default())
}
