//! Command-line interface for the compositor binary.

use std::path::PathBuf;

use clap::{Parser, ValueEnum};

/// Backend used to run the compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Backend {
    /// Run nested inside an existing Wayland session using Smithay's Winit backend.
    Nested,
    /// Run directly on DRM/KMS from a Linux TTY.
    ///
    /// Planned for Phase 5; selecting it currently exits with an error.
    Native,
}

/// DwynWM command-line arguments.
#[derive(Debug, Parser)]
#[command(name = "dwynwm", version, about)]
pub struct Cli {
    /// Backend to use.
    #[arg(long, value_enum, default_value_t = Backend::Nested)]
    pub backend: Backend,

    /// Path to the Lua configuration file.
    ///
    /// Defaults to `$XDG_CONFIG_HOME/dwynwm/init.lua` once configuration
    /// loading is implemented.
    #[arg(long, short = 'c', value_name = "PATH")]
    pub config: Option<PathBuf>,

    /// Client to launch after the compositor socket is ready.
    ///
    /// The child inherits `WAYLAND_DISPLAY` pointing at DwynWM.
    #[arg(long, value_name = "PROGRAM")]
    pub command: Option<PathBuf>,

    /// Logging filter directive, for example `info` or `dwynwm=debug`.
    ///
    /// `RUST_LOG` takes precedence when it is set.
    #[arg(long, default_value = "info", value_name = "FILTER")]
    pub log_level: String,
}

#[cfg(test)]
mod tests {
    use super::{Backend, Cli};
    use clap::Parser;

    #[test]
    fn defaults_to_nested_backend() {
        let cli = Cli::try_parse_from(["dwynwm"]).unwrap();

        assert_eq!(cli.backend, Backend::Nested);
        assert_eq!(cli.config, None);
        assert_eq!(cli.command, None);
        assert_eq!(cli.log_level, "info");
    }

    #[test]
    fn parses_native_backend_and_config_path() {
        let cli =
            Cli::try_parse_from(["dwynwm", "--backend", "native", "--config", "/tmp/init.lua"])
                .unwrap();

        assert_eq!(cli.backend, Backend::Native);
        assert_eq!(cli.config.unwrap().to_str(), Some("/tmp/init.lua"));
    }

    #[test]
    fn parses_launch_command() {
        let cli = Cli::try_parse_from(["dwynwm", "--command", "/usr/bin/alacritty"]).unwrap();

        assert_eq!(cli.command.unwrap().to_str(), Some("/usr/bin/alacritty"));
    }
}
