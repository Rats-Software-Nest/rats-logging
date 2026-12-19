//! Send logs to stderr and leave stdout available to callers.

use rats_logging::{Config, Destination, Format, LevelFilter, Logger, tracing};

fn main() -> Result<(), rats_logging::Error> {
    let mut config = Config::new(
        "rats-cli-example",
        LevelFilter::INFO,
        vec![Destination::stderr(Format::Text)],
    );
    config.apply_env_filter("RATS_CLI_LOG")?;
    let logging = Logger::new(config)?;
    logging.in_scope(|| {
        tracing::info!(event = "app.started", mode = "cli", "Started");
        println!("example result");
        tracing::info!(event = "app.stopped", "Finished");
    });
    logging.shutdown()
}
