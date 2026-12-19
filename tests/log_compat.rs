//! Interoperability with the process-wide log facade.

#![cfg(feature = "log-compat")]

use rats_logging::{
    Config, Destination, Error, FilePolicy, Format, LevelFilter, Logger, install_log_bridge,
};
mod support;

use std::fs;

#[test]
fn preserves_target_and_filters_log_records() {
    let dir = support::private_dir();
    let file = dir.path().join("legacy.log");
    let mut config = Config::new(
        "legacy",
        LevelFilter::OFF,
        vec![Destination::file(
            Format::Json,
            &file,
            FilePolicy::default(),
        )],
    );
    config.set_filter("example::legacy=warn").unwrap();
    let logger = Logger::new(config).unwrap();
    install_log_bridge().unwrap();
    assert!(matches!(install_log_bridge(), Err(Error::LogBridge)));
    logger.in_scope(|| {
        log::warn!(target: "example::legacy", "accepted");
        log::info!(target: "example::legacy", "excluded");
        log::error!(target: "example::other", "excluded");
    });
    logger.shutdown().unwrap();
    let text = fs::read_to_string(file).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["message"], "accepted");
    assert_eq!(value["target"], "example::legacy");
    assert_eq!(value["level"], "WARN");
}
