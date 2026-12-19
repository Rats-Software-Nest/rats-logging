//! Process-global initialization is deliberately isolated from scoped tests.

use rats_logging::{Config, Error, LevelFilter, Logger, tracing};

#[test]
fn reports_duplicate_global_dispatcher_and_preserves_original() {
    let first = Logger::new(Config::new("first", LevelFilter::INFO, vec![])).unwrap();
    let second = Logger::new(Config::new("second", LevelFilter::INFO, vec![])).unwrap();
    first.install_global().unwrap();
    assert!(matches!(
        second.install_global(),
        Err(Error::GlobalDispatcher)
    ));
    tracing::info!("safe while active");
    first.shutdown().unwrap();
    tracing::info!("safe after shutdown");
}
