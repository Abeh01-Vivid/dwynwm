use std::error::Error;
use std::process::{Command, ExitCode};

use calloop::signals::{Signal, Signals};
use calloop::{EventLoop, Interest, Mode, PostAction, generic::Generic};
use clap::Parser;
use smithay::backend::{egl::Error as EglError, winit::Error as WinitError};
use smithay::reexports::wayland_server::Display;
use smithay::wayland::socket::ListeningSocketSource;
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;

use dwynwm::backend;
use dwynwm::backend::winit::SOFTWARE_FALLBACK_ENV;
use dwynwm::cli::{Backend, Cli};
use dwynwm::state::{Dwynwm, new_client_state};

fn main() -> ExitCode {
    let cli = Cli::parse();
    init_logging(&cli.log_level);

    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            error!(%error, "dwynwm exited with an error");
            ExitCode::FAILURE
        }
    }
}

fn init_logging(default_filter: &str) {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();
}

fn run(cli: Cli) -> Result<(), Box<dyn Error>> {
    if cli.backend == Backend::Native {
        return Err(
            "the native DRM/KMS backend is not implemented yet; use --backend nested".into(),
        );
    }

    if let Some(path) = &cli.config {
        info!(
            path = %path.display(),
            "configuration loading is not implemented yet; ignoring --config"
        );
    }

    // Create the nested backend before the compositor socket exists. If the
    // host only exposes software EGL configs, restart once with Mesa's software
    // renderer. This must happen before any other startup resources are
    // allocated so the replacement process starts from a clean slate.
    let nested = match backend::winit::create() {
        Ok(nested) => nested,
        Err(WinitError::Egl(EglError::NoAvailablePixelFormat))
            if std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_none()
                && std::env::var_os(SOFTWARE_FALLBACK_ENV).is_none() =>
        {
            warn!(
                "no compatible hardware EGL configuration found; restarting with Mesa software rendering"
            );
            use std::os::unix::process::CommandExt;

            let mut command = std::process::Command::new(std::env::current_exe()?);
            command
                .args(std::env::args_os().skip(1))
                .env("LIBGL_ALWAYS_SOFTWARE", "1")
                .env(SOFTWARE_FALLBACK_ENV, "1");
            let exec_error = command.exec();
            return Err(
                format!("failed to restart with Mesa software rendering: {exec_error}").into(),
            );
        }
        Err(error) => return Err(error.into()),
    };

    let mut event_loop: EventLoop<Dwynwm> = EventLoop::try_new()?;
    let display: Display<Dwynwm> = Display::new()?;
    let display_handle = display.handle();
    let loop_signal = event_loop.get_signal();

    let signals = Signals::new(&[Signal::SIGINT, Signal::SIGTERM])?;
    event_loop
        .handle()
        .insert_source(signals, |event, _, state: &mut Dwynwm| {
            info!(signal = ?event.signal(), "received shutdown signal");
            state.request_exit();
        })?;

    let listening_socket = ListeningSocketSource::new_auto()?;
    let socket_name = listening_socket.socket_name().to_os_string();

    event_loop.handle().insert_source(
        listening_socket,
        |client_stream, _, state: &mut Dwynwm| match state
            .display_handle
            .insert_client(client_stream, new_client_state())
        {
            Ok(_client) => {
                tracing::debug!("accepted Wayland client");
            }
            Err(error) => {
                error!(%error, "failed to accept Wayland client");
            }
        },
    )?;

    event_loop.handle().insert_source(
        Generic::new(display, Interest::READ, Mode::Level),
        |_, display, state: &mut Dwynwm| {
            // SAFETY: the display is owned by this event source and is not
            // dropped while the event loop is running.
            if let Err(error) = unsafe { display.get_mut().dispatch_clients(state) } {
                error!(%error, "failed to dispatch Wayland clients");
                state.request_exit();
            }
            Ok(PostAction::Continue)
        },
    )?;

    let mut state = Dwynwm::new(display_handle, loop_signal, socket_name.clone())?;

    backend::winit::register(&mut event_loop, &mut state, nested)?;

    info!(
        socket = %socket_name.to_string_lossy(),
        "Wayland compositor ready; set WAYLAND_DISPLAY to this socket"
    );

    if let Some(program) = &cli.command {
        let mut command = Command::new(program);
        command.env("WAYLAND_DISPLAY", &socket_name);
        // Never leak the restart marker to clients, and do not force software
        // rendering on clients when only the compositor needed the fallback.
        command.env_remove(SOFTWARE_FALLBACK_ENV);
        if std::env::var_os(SOFTWARE_FALLBACK_ENV).is_some() {
            command.env_remove("LIBGL_ALWAYS_SOFTWARE");
        }

        match command.spawn() {
            Ok(child) => {
                info!(program = %program.display(), pid = child.id(), "launched client");
            }
            Err(error) => {
                warn!(program = %program.display(), %error, "failed to launch client");
            }
        }
    }

    info!(
        version = env!("CARGO_PKG_VERSION"),
        backend = ?cli.backend,
        "starting dwynwm"
    );

    event_loop.run(None, &mut state, |_| {})?;

    info!(
        uptime_ms = state.uptime().as_millis(),
        exit_requested = state.exit_requested(),
        "dwynwm stopped"
    );

    Ok(())
}
