//! Optimized smoke benchmark of filtering, serialization and queued delivery.

use std::{hint::black_box, io, num::NonZeroUsize, time::Instant};

use rats_logging::{
    Backpressure, Config, Delivery, Destination, Format, LevelFilter, Logger, tracing,
};

fn main() {
    let events = std::env::var("RATS_BENCH_EVENTS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(50_000_u64)
        .max(1);
    for (name, level, format, delivery) in [
        (
            "filtered",
            LevelFilter::WARN,
            Format::Text,
            Delivery::Inline,
        ),
        (
            "text-inline",
            LevelFilter::INFO,
            Format::Text,
            Delivery::Inline,
        ),
        (
            "json-inline",
            LevelFilter::INFO,
            Format::Json,
            Delivery::Inline,
        ),
        (
            "json-queued",
            LevelFilter::INFO,
            Format::Json,
            Delivery::Queued {
                capacity: NonZeroUsize::new(1024).unwrap(),
                backpressure: Backpressure::Block,
            },
        ),
    ] {
        let mut config = Config::new(
            "bench",
            level,
            vec![Destination::writer(format, io::sink())],
        );
        config.delivery = delivery;
        let logger = Logger::new(config).unwrap();
        let start = Instant::now();
        logger.in_scope(|| {
            let request = tracing::info_span!("request", operation_id = "bench");
            let _entered = request.enter();
            for index in 0..events {
                tracing::info!(
                    index = black_box(index),
                    event = "bench.sample",
                    "operation finished"
                );
            }
        });
        let submitted = start.elapsed();
        logger.shutdown().unwrap();
        let total = start.elapsed();
        let counts = logger.stats();
        assert_eq!(
            counts.accepted,
            if level == LevelFilter::INFO {
                events
            } else {
                0
            }
        );
        println!(
            "{name}: {events} attempts, {:.0} ns/attempt producer, {:.0} ns/attempt drained, {} accepted, {} dropped",
            submitted.as_secs_f64() * 1e9 / events as f64,
            total.as_secs_f64() * 1e9 / events as f64,
            counts.accepted,
            counts.dropped_full + counts.dropped_closed + counts.dropped_reentrant,
        );
    }
}
