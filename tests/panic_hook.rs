//! Chaining and redaction of process-wide panic diagnostics.

#![cfg(feature = "panic-hook")]

use rats_logging::{
    Backpressure, Config, Delivery, Destination, Error, FilePolicy, Format, LevelFilter, Logger,
    PanicOptions,
};
mod support;

use std::{
    fs,
    num::NonZeroUsize,
    panic,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[test]
fn queues_an_event_without_payload_and_calls_existing_hook() {
    let dir = support::private_dir();
    let path = dir.path().join("panic.log");
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = Arc::clone(&calls);
    panic::set_hook(Box::new(move |_| {
        observed.fetch_add(1, Ordering::Relaxed);
    }));
    let mut config = Config::new(
        "panic-test",
        LevelFilter::INFO,
        vec![Destination::file(
            Format::Json,
            &path,
            FilePolicy::default(),
        )],
    );
    config.delivery = Delivery::Queued {
        capacity: NonZeroUsize::new(4).unwrap(),
        backpressure: Backpressure::Block,
    };
    let logger = Logger::new(config).unwrap();
    logger
        .install_panic_hook(PanicOptions { backtrace: true })
        .unwrap();
    assert!(matches!(
        logger.install_panic_hook(PanicOptions::default()),
        Err(Error::PanicHookInstalled)
    ));
    assert!(panic::catch_unwind(|| panic!("private panic payload")).is_err());
    logger.shutdown().unwrap();
    let logs = fs::read_to_string(path).unwrap();
    assert!(logs.contains("thread.panicked"));
    assert!(logs.contains("backtrace"));
    assert!(!logs.contains("private panic payload"));
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}
