//! Concurrent producers, ordered shutdown, saturation and destination failures.

use rats_logging::{
    Backpressure, Config, Delivery, Destination, Error, FailureStage, Format, LevelFilter, Logger,
    tracing,
};
use std::{
    io::{self, Write},
    num::NonZeroUsize,
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
    time::Duration,
};

fn queued(backpressure: Backpressure, capacity: usize) -> Delivery {
    Delivery::Queued {
        capacity: NonZeroUsize::new(capacity).unwrap(),
        backpressure,
    }
}

fn logger(writer: impl Write + Send + 'static, delivery: Delivery) -> Logger {
    let mut config = Config::new(
        "service",
        LevelFilter::INFO,
        vec![Destination::writer(Format::Json, writer)],
    );
    config.delivery = delivery;
    Logger::new(config).unwrap()
}

struct Gated {
    inside: mpsc::SyncSender<()>,
    gate: Arc<(Mutex<bool>, Condvar)>,
    pending: usize,
    flushed: Arc<Mutex<usize>>,
}

impl Write for Gated {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.pending == 0 {
            self.inside.send(()).unwrap();
            let (lock, changed) = &*self.gate;
            drop(
                changed
                    .wait_while(lock.lock().unwrap(), |released| !*released)
                    .unwrap(),
            );
        }
        self.pending += 1;
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        *self.flushed.lock().unwrap() = self.pending;
        Ok(())
    }
}

#[test]
fn saturation_drops_newest_and_flush_drains_accepted_records() {
    let (inside, wait) = mpsc::sync_channel(1);
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let flushed = Arc::new(Mutex::new(0));
    let logger = logger(
        Gated {
            inside,
            gate: Arc::clone(&gate),
            pending: 0,
            flushed: Arc::clone(&flushed),
        },
        queued(Backpressure::DropNewest, 1),
    );
    logger.in_scope(|| tracing::info!("first"));
    let started = wait.recv_timeout(Duration::from_secs(3));
    logger.in_scope(|| {
        tracing::info!("second");
        tracing::info!("third dropped");
    });
    let counts = logger.stats();
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
    started.unwrap();
    assert_eq!(counts.accepted, 2);
    assert_eq!(counts.dropped_full, 1);
    logger.flush().unwrap();
    assert_eq!(*flushed.lock().unwrap(), 2);
    logger.shutdown().unwrap();
    logger.shutdown().unwrap();
    assert!(matches!(logger.flush(), Err(Error::Closed)));
    logger.in_scope(|| tracing::warn!("too late"));
    assert_eq!(logger.stats().dropped_closed, 1);
}

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(data)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn blocking_backpressure_preserves_all_producers_with_a_small_queue() {
    let lines = Lines::default();
    let logger = logger(lines.clone(), queued(Backpressure::Block, 2));
    thread::scope(|scope| {
        for producer in 0..8_u64 {
            let logger = &logger;
            scope.spawn(move || {
                logger.in_scope(|| {
                    for index in 0..64_u64 {
                        tracing::info!(producer, index, "produced");
                    }
                })
            });
        }
    });
    logger.shutdown().unwrap();
    let lines = lines.0.lock().unwrap();
    let ids = lines
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| {
            let record: serde_json::Value = serde_json::from_slice(line).unwrap();
            (
                record["fields"]["producer"].as_u64().unwrap(),
                record["fields"]["index"].as_u64().unwrap(),
            )
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids.len(), 512);
    assert_eq!(logger.stats().accepted, 512);
    assert_eq!(logger.stats().dropped_full, 0);
}

struct Broken;

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "private detail"))
    }
    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "private detail",
        ))
    }
}

#[test]
fn failed_destinations_do_not_stop_healthy_destinations_and_report_errors() {
    let good = Lines::default();
    let logger = Logger::new(Config::new(
        "multi",
        LevelFilter::INFO,
        vec![
            Destination::writer(Format::Json, Broken),
            Destination::writer(Format::Text, good.clone()),
        ],
    ))
    .unwrap();
    logger.in_scope(|| tracing::info!("delivered"));
    assert!(matches!(logger.flush(), Err(Error::Sink(failure))
        if failure.stage == FailureStage::Flush && failure.destination == 0));
    let stats = logger.stats();
    assert_eq!(stats.write_failures, 1);
    assert_eq!(stats.flush_failures, 1);
    assert!(!good.0.lock().unwrap().is_empty());
}

#[test]
fn contains_panics_from_a_destination() {
    struct Panics;
    impl Write for Panics {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            panic!("writer callback panic")
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let logger = logger(Panics, queued(Backpressure::Block, 3));
    logger.in_scope(|| tracing::warn!("written"));
    assert!(matches!(logger.shutdown(), Err(Error::Sink(failure))
        if failure.stage == FailureStage::Write));
    assert_eq!(logger.stats().write_failures, 1);
}
