use std::backtrace::Backtrace;
use std::error::Error;

use tracing_subscriber::EnvFilter;

/// Initializes structured console logging and panic reporting.
pub fn initialize_diagnostics() -> Result<(), Box<dyn Error + Send + Sync>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .try_init()?;

    std::panic::set_hook(Box::new(|panic_info| {
        let message = if let Some(message) = panic_info.payload().downcast_ref::<&str>() {
            *message
        } else if let Some(message) = panic_info.payload().downcast_ref::<String>() {
            message.as_str()
        } else {
            "non-string panic payload"
        };

        let (file, line) = match panic_info.location() {
            Some(location) => (location.file(), location.line()),
            None => ("unknown", 0),
        };

        tracing::error!(panic = message, file, line, "Application panicked");

        let backtrace_enabled = std::env::var("RUST_BACKTRACE").is_ok_and(|value| value != "0");

        if backtrace_enabled {
            tracing::error!(
                backtrace = %Backtrace::force_capture(),
                "Panic backtrace"
            );
        }
    }));

    tracing::info!("Diagnostics initialized");

    Ok(())
}
