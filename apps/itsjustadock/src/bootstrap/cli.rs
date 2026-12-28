//! Zero-dependency deterministic CLI parser for `itsjustadock.exe` (`P0-09`).

use std::path::PathBuf;

use thiserror::Error;
use tracing::level_filters::LevelFilter;

/// Typed command-line parsing error.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CliError {
    /// Recognized flag expects a following argument value.
    #[error("option `{flag}` requires a value")]
    MissingValue {
        /// Offending flag name.
        flag: String,
    },
    /// Option value failed validation.
    #[error("invalid value `{value}` for `{flag}`: {reason}")]
    InvalidValue {
        /// Offending flag name.
        flag: String,
        /// Supplied value.
        value: String,
        /// Validation reason.
        reason: String,
    },
    /// Unrecognized flag or positional argument.
    #[error("unrecognized argument `{arg}` (run with `--help` for usage)")]
    UnknownArgument {
        /// Unrecognized argument token.
        arg: String,
    },
}

/// Action decided by CLI parsing before starting the Core Runner STA loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    /// Print `--help` usage text and exit with status `0`.
    PrintHelp,
    /// Print `--version` identifier and exit with status `0`.
    PrintVersion,
    /// Launch the Core Runner with validated [`CliOptions`].
    Run(CliOptions),
}

/// Parsed runtime options for `itsjustadock.exe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    /// Launch with the live `--debug-overlay` Taffy/metrics diagnostic HUD active.
    pub debug_overlay: bool,
    /// Optional explicit root directory overriding default local/config paths.
    pub config_dir: Option<PathBuf>,
    /// Optional locale override (`"auto"`, `"en-US"`, or `"id-ID"`).
    pub locale: Option<String>,
    /// Optional custom Named Pipe endpoint path (for isolated tests).
    pub pipe_name: Option<String>,
    /// Maximum `tracing` verbosity written to local rolling logs.
    pub log_level: LevelFilter,
    /// Disables System Tray icon registration (useful for headless CI runs).
    pub no_tray: bool,
    /// Optional bounded smoke-test duration in milliseconds before automatic clean exit.
    pub smoke_exit_ms: Option<u32>,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            debug_overlay: false,
            config_dir: None,
            locale: None,
            pipe_name: None,
            log_level: LevelFilter::INFO,
            no_tray: false,
            smoke_exit_ms: None,
        }
    }
}

impl CliOptions {
    /// Parses CLI arguments (excluding `argv[0]`).
    pub fn parse<I, S>(args: I) -> Result<CliAction, CliError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut iter = args.into_iter().map(|s| s.as_ref().to_owned());
        let mut opts = Self::default();

        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "-h" | "--help" => return Ok(CliAction::PrintHelp),
                "-V" | "--version" => return Ok(CliAction::PrintVersion),
                "--debug-overlay" => opts.debug_overlay = true,
                "--no-tray" => opts.no_tray = true,
                "--config-dir" => {
                    let value = next_value(&mut iter, "--config-dir")?;
                    if value.trim().is_empty() {
                        return Err(CliError::InvalidValue {
                            flag: "--config-dir".to_owned(),
                            value,
                            reason: "directory path must not be empty".to_owned(),
                        });
                    }
                    opts.config_dir = Some(PathBuf::from(value));
                }
                "--locale" => {
                    let value = next_value(&mut iter, "--locale")?;
                    let trimmed = value.trim();
                    if trimmed.is_empty() || trimmed.len() > 35 {
                        return Err(CliError::InvalidValue {
                            flag: "--locale".to_owned(),
                            value,
                            reason: "expected `auto`, `en-US`, or `id-ID`".to_owned(),
                        });
                    }
                    opts.locale = Some(trimmed.to_owned());
                }
                "--pipe" => {
                    let value = next_value(&mut iter, "--pipe")?;
                    if value.trim().is_empty() || value.contains('\0') {
                        return Err(CliError::InvalidValue {
                            flag: "--pipe".to_owned(),
                            value,
                            reason: "pipe endpoint must be non-empty without NUL bytes".to_owned(),
                        });
                    }
                    opts.pipe_name = Some(value);
                }
                "--log-level" => {
                    let value = next_value(&mut iter, "--log-level")?;
                    opts.log_level =
                        parse_log_level(&value).ok_or_else(|| CliError::InvalidValue {
                            flag: "--log-level".to_owned(),
                            value,
                            reason: "expected one of: off, error, warn, info, debug, trace"
                                .to_owned(),
                        })?;
                }
                "--smoke-exit-ms" => {
                    let value = next_value(&mut iter, "--smoke-exit-ms")?;
                    let ms = value.parse::<u32>().map_err(|_| CliError::InvalidValue {
                        flag: "--smoke-exit-ms".to_owned(),
                        value: value.clone(),
                        reason: "expected unsigned integer milliseconds (1..=60000)".to_owned(),
                    })?;
                    if ms == 0 || ms > 60_000 {
                        return Err(CliError::InvalidValue {
                            flag: "--smoke-exit-ms".to_owned(),
                            value,
                            reason: "duration must be between 1 and 60000 ms".to_owned(),
                        });
                    }
                    opts.smoke_exit_ms = Some(ms);
                }
                other => {
                    if let Some((flag, val)) = other.split_once('=') {
                        match flag {
                            "--config-dir" => {
                                if val.trim().is_empty() {
                                    return Err(CliError::InvalidValue {
                                        flag: flag.to_owned(),
                                        value: val.to_owned(),
                                        reason: "directory path must not be empty".to_owned(),
                                    });
                                }
                                opts.config_dir = Some(PathBuf::from(val));
                            }
                            "--locale" => {
                                let trimmed = val.trim();
                                if trimmed.is_empty() || trimmed.len() > 35 {
                                    return Err(CliError::InvalidValue {
                                        flag: flag.to_owned(),
                                        value: val.to_owned(),
                                        reason: "expected `auto`, `en-US`, or `id-ID`".to_owned(),
                                    });
                                }
                                opts.locale = Some(trimmed.to_owned());
                            }
                            "--pipe" => {
                                if val.trim().is_empty() || val.contains('\0') {
                                    return Err(CliError::InvalidValue {
                                        flag: flag.to_owned(),
                                        value: val.to_owned(),
                                        reason: "pipe endpoint must be non-empty without NUL bytes"
                                            .to_owned(),
                                    });
                                }
                                opts.pipe_name = Some(val.to_owned());
                            }
                            "--log-level" => {
                                opts.log_level =
                                    parse_log_level(val).ok_or_else(|| CliError::InvalidValue {
                                        flag: flag.to_owned(),
                                        value: val.to_owned(),
                                        reason:
                                            "expected one of: off, error, warn, info, debug, trace"
                                                .to_owned(),
                                    })?;
                            }
                            "--smoke-exit-ms" => {
                                let ms =
                                    val.parse::<u32>().map_err(|_| CliError::InvalidValue {
                                        flag: flag.to_owned(),
                                        value: val.to_owned(),
                                        reason:
                                            "expected unsigned integer milliseconds (1..=60000)"
                                                .to_owned(),
                                    })?;
                                if ms == 0 || ms > 60_000 {
                                    return Err(CliError::InvalidValue {
                                        flag: flag.to_owned(),
                                        value: val.to_owned(),
                                        reason: "duration must be between 1 and 60000 ms"
                                            .to_owned(),
                                    });
                                }
                                opts.smoke_exit_ms = Some(ms);
                            }
                            _ => {
                                return Err(CliError::UnknownArgument {
                                    arg: other.to_owned(),
                                });
                            }
                        }
                    } else {
                        return Err(CliError::UnknownArgument {
                            arg: other.to_owned(),
                        });
                    }
                }
            }
        }

        Ok(CliAction::Run(opts))
    }
}

/// Returns concise `--help` usage text for `itsjustadock.exe`.
#[must_use]
pub fn usage_text() -> String {
    format!(
        "ItsJustADock Core Runner v{}\n\
         Usage: itsjustadock [OPTIONS]\n\
         \n\
         Options:\n\
           --debug-overlay          Enable live Taffy wireframe & runtime telemetry HUD\n\
           --config-dir <PATH>      Override local & portable configuration root directory\n\
           --locale <TAG>           Override UI locale (auto, en-US, id-ID)\n\
           --pipe <NAME>            Override local SDDL Named Pipe endpoint\n\
           --log-level <LEVEL>      Log verbosity (off, error, warn, info, debug, trace)\n\
           --no-tray                Run without registering a System Tray icon\n\
           --smoke-exit-ms <MS>     Exit cleanly after <MS> milliseconds (1..=60000)\n\
           -V, --version            Print version and exit\n\
           -h, --help               Print this help text and exit\n",
        env!("CARGO_PKG_VERSION")
    )
}

/// Returns concise `--version` output for `itsjustadock.exe`.
#[must_use]
pub fn version_text() -> String {
    let channel = if cfg!(feature = "store-build") {
        "store"
    } else {
        "win32"
    };
    format!("itsjustadock {} ({channel})", env!("CARGO_PKG_VERSION"))
}

fn next_value(iter: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, CliError> {
    iter.next().ok_or_else(|| CliError::MissingValue {
        flag: flag.to_owned(),
    })
}

fn parse_log_level(raw: &str) -> Option<LevelFilter> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" => Some(LevelFilter::OFF),
        "error" => Some(LevelFilter::ERROR),
        "warn" | "warning" => Some(LevelFilter::WARN),
        "info" => Some(LevelFilter::INFO),
        "debug" => Some(LevelFilter::DEBUG),
        "trace" => Some(LevelFilter::TRACE),
        _ => None,
    }
}
