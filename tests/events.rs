//! Structured events, span propagation, filtering and privacy.

use std::{
    future::{Future, poll_fn},
    io::{self, Write},
    sync::{Arc, Mutex},
    task::{Context, Poll, Waker},
    thread,
};

use rats_logging::{
    Config, Destination, Error, ErrorChain, Format, LevelFilter, Logger, Sensitive,
    tracing::{self, Instrument, instrument::WithSubscriber},
};
use serde_json::Value;

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<Vec<u8>>>);

impl Write for Memory {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(data)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Memory {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }

    fn records(&self) -> Vec<Value> {
        self.text()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

#[test]
fn application_instances_and_target_filters_are_independent() {
    let first = Memory::default();
    let second = Memory::default();
    let mut config = Config::new(
        "first",
        LevelFilter::WARN,
        vec![Destination::writer(Format::Json, first.clone())],
    );
    config
        .set_filter("rats_core=debug,rats_core::noisy=off")
        .unwrap();
    assert!(matches!(
        config.set_filter("first=not-a-level"),
        Err(Error::Config(_))
    ));
    assert!(matches!(
        config.apply_env_filter("bad=name"),
        Err(Error::Config(_))
    ));
    config
        .apply_env_filter("RATS_LOGGING_TEST_ABSENT_7647")
        .unwrap();

    let first_logger = Logger::new(config).unwrap();
    let second_logger = Logger::new(Config::new(
        "second",
        LevelFilter::INFO,
        vec![Destination::writer(Format::Json, second.clone())],
    ))
    .unwrap();
    first_logger.in_scope(|| {
        tracing::info!(target: "third_party", "excluded");
        tracing::debug!(target: "rats_core", "accepted");
        tracing::error!(target: "rats_core::noisy", "excluded");
        tracing::warn!(target: "third_party", "accepted");
    });
    second_logger.in_scope(|| tracing::info!("accepted"));
    assert_eq!(first.records().len(), 2);
    assert_eq!(first.records()[0]["application"], "first");
    assert_eq!(first.records()[0]["level"], "DEBUG");
    assert_eq!(second.records()[0]["application"], "second");
}

#[test]
fn propagates_updated_parent_span_to_another_thread_and_across_pending() {
    let out = Memory::default();
    let logger = Logger::new(Config::new(
        "async",
        LevelFilter::INFO,
        vec![Destination::writer(Format::Json, out.clone())],
    ))
    .unwrap();

    let parent = logger.in_scope(|| {
        tracing::debug_span!(
            "request",
            session_id = "test-session",
            operation_id = tracing::field::Empty,
        )
    });
    parent.record("operation_id", "test-operation");
    let child = logger.in_scope(|| tracing::info_span!(parent: &parent, "child", retry = 2_u64));
    let dispatch = logger.dispatch().clone();
    thread::spawn(move || {
        let mut resumed = false;
        let run = poll_fn(|_| {
            if resumed {
                tracing::info!(event = "request.finished", success = true, "completed");
                Poll::Ready(())
            } else {
                resumed = true;
                Poll::Pending
            }
        })
        .instrument(child)
        .with_subscriber(dispatch);
        let mut run = std::pin::pin!(run);
        let mut context = Context::from_waker(Waker::noop());
        assert_eq!(run.as_mut().poll(&mut context), Poll::Pending);
        assert_eq!(run.as_mut().poll(&mut context), Poll::Ready(()));
    })
    .join()
    .unwrap();
    let records = out.records();
    assert_eq!(records[0]["message"], "completed");
    assert_eq!(records[0]["session_id"], "test-session");
    assert_eq!(records[0]["operation_id"], "test-operation");
    assert_eq!(records[0]["spans"][0]["name"], "request");
    assert_eq!(records[0]["spans"][1]["fields"]["retry"], 2);
    assert!(records[0]["spans"][1]["elapsed_ms"].is_u64());
    assert!(records[0]["fields"]["success"].is_boolean());
    assert!(records[0]["timestamp"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn redacts_fields_before_formatting_and_keeps_one_line_per_event() {
    struct Secret;
    impl std::fmt::Debug for Secret {
        fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            panic!("secret must never be formatted")
        }
    }
    let json = Memory::default();
    let text = Memory::default();
    let mut config = Config::new(
        "privacy",
        LevelFilter::TRACE,
        vec![
            Destination::writer(Format::Json, json.clone()),
            Destination::writer(Format::Text, text.clone()),
        ],
    );
    config.redact_fields.push("customer_id".to_owned());
    let logger = Logger::new(config).unwrap();
    logger.in_scope(|| {
        let span =
            tracing::info_span!("operation", password = ?Secret, note = tracing::field::Empty);
        span.record("note", "\n\u{202e}\x1b[2J");
        let _entered = span.enter();
        tracing::trace!(
            auth.token = ?Secret,
            customer_id = "123456789",
            private_value = %Sensitive,
            preview = "a".repeat(2000),
            "message\r\n\x1b[2J"
        );
    });
    logger.flush().unwrap();
    for output in [json.text(), text.text()] {
        assert_eq!(output.lines().count(), 1);
        assert!(!output.contains("123456789"));
        assert!(!output.contains(['\r', '\x1b', '\u{202e}']));
    }
    let records = json.records();
    let record = &records[0];
    assert_eq!(record["spans"][0]["fields"]["password"], "[REDACTED]");
    assert_eq!(record["fields"]["auth.token"], "[REDACTED]");
    assert_eq!(record["fields"]["private_value"], "[REDACTED]");
    assert_eq!(record["fields"]["customer_id"], "[REDACTED]");
    assert!(record["fields"]["preview"].as_str().unwrap().ends_with('…'));
}

#[test]
fn captures_known_safe_error_causes() {
    #[derive(Debug, thiserror::Error)]
    #[error("request failed")]
    struct Failed(#[source] io::Error);

    let out = Memory::default();
    let logger = Logger::new(Config::new(
        "errors",
        LevelFilter::INFO,
        vec![Destination::writer(Format::Json, out.clone())],
    ))
    .unwrap();
    let error = Failed(io::Error::new(io::ErrorKind::TimedOut, "deadline exceeded"));
    logger.in_scope(|| tracing::error!(operation = "read", error = %ErrorChain(&error), "failed"));
    assert_eq!(
        out.records()[0]["fields"]["error"],
        "request failed: deadline exceeded"
    );
}

#[test]
fn validates_identifiers_and_allows_all_destinations_to_be_disabled() {
    assert!(matches!(
        Logger::new(Config::new("x\n", LevelFilter::INFO, vec![])),
        Err(Error::Config(_))
    ));
    let logger = Logger::new(Config::new("quiet", LevelFilter::TRACE, vec![])).unwrap();
    logger.in_scope(|| tracing::error!("disabled"));
    assert_eq!(logger.stats().accepted, 0);
}
