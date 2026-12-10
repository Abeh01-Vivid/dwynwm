use std::error::Error;
use std::process::ExitCode;

use calloop::EventLoop;
use calloop::signals::{Signal, Signals};
use clap::Parser;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

use dwynwm::cli::{Backend, Cli};
use dwynwm::state::Dwynwm;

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

    let mut event_loop: EventLoop<Dwynwm> = EventLoop::try_new()?;
    let loop_signal = event_loop.get_signal();

    // signalfd-based source: no polling timer or background thread is needed.
    let signals = Signals::new(&[Signal::SIGINT, Signal::SIGTERM])?;
    event_loop
        .handle()
        .insert_source(signals, |event, _, state: &mut Dwynwm| {
            info!(signal = ?event.signal(), "received shutdown signal");
            state.request_exit();
        })?;

    let mut state = Dwynwm::new(loop_signal);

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
