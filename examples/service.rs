//! Run scoped async diagnostics using an application-selected private file.

use rats_logging::{
    Backpressure, Config, Delivery, Destination, FilePolicy, Format, LevelFilter, Logger,
    tracing::{self, Instrument, instrument::WithSubscriber},
};
use std::{
    future::Future,
    num::{NonZeroU64, NonZeroUsize},
    task::{Context, Poll, Waker},
};

async fn serve() {
    tracing::info!(event = "service.ready", "Ready");
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(path) = std::env::args_os().nth(1) else {
        return Err("usage: service <path to a log in a private directory>".into());
    };
    let mut config = Config::new(
        "rats-service-example",
        LevelFilter::INFO,
        vec![Destination::file(
            Format::Json,
            path,
            FilePolicy {
                max_bytes: NonZeroU64::new(1024 * 1024),
                retain_count: Some(4),
                ..FilePolicy::default()
            },
        )],
    );
    config.delivery = Delivery::Queued {
        capacity: NonZeroUsize::new(256).unwrap(),
        backpressure: Backpressure::DropNewest,
    };
    let logging = Logger::new(config)?;
    let span = logging.in_scope(|| tracing::info_span!("serve", operation_id = "demo"));
    let future = serve()
        .instrument(span)
        .with_subscriber(logging.dispatch().clone());
    // This example's future is immediately ready. Real services give it to their runtime.
    let mut future = std::pin::pin!(future);
    assert_eq!(
        future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop())),
        Poll::Ready(())
    );
    logging.shutdown()?;
    eprintln!(
        "accepted: {}, dropped: {}",
        logging.stats().accepted,
        logging.stats().dropped_full
    );
    Ok(())
}
