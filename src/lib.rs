//! Structured diagnostics for applications using `tracing`.
//!
//! Applications supply destinations, paths and retention policies. Libraries
//! can emit events with tracing without initializing a collector.
//!
//! ```
//! use rats_logging::{Config, Destination, Format, LevelFilter, Logger, tracing};
//!
//! let config = Config::new("example", LevelFilter::INFO, vec![Destination::stderr(Format::Text)]);
//! let logger = Logger::new(config)?;
//! logger.in_scope(|| tracing::info!(event = "app.started", "Ready"));
//! logger.shutdown()?;
//! # Ok::<(), rats_logging::Error>(())
//! ```

mod config;
mod event;
mod pipeline;
mod storage;

use std::{io, sync::Arc};

use tracing::{Dispatch, dispatcher};
use tracing_subscriber::{Layer, filter::filter_fn, layer::SubscriberExt};

pub use config::{Backpressure, Config, Delivery, Destination, Format};
pub use event::{ErrorChain, Sensitive};
pub use pipeline::{Failure, FailureStage, Stats};
pub use storage::FilePolicy;
pub use tracing;
pub use tracing_subscriber::filter::{LevelFilter, Targets};

use event::EventLayer;
use pipeline::Pipeline;

/// Configuration, initialization, or delivery failure.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// A configuration field failed validation.
    #[error("invalid logging configuration: {0}")]
    Config(&'static str),
    /// The process already has a global tracing dispatcher.
    #[error("a global tracing dispatcher is already installed")]
    GlobalDispatcher,
    /// The process already has a global `log` logger.
    #[cfg(feature = "log-compat")]
    #[error("a global log logger is already installed")]
    LogBridge,
    /// A destination failed to open, before collection started.
    #[error("cannot initialize logging destination #{index}: {source}")]
    Destination {
        /// Zero-based position in `Config::destinations`.
        index: usize,
        /// The underlying I/O error.
        #[source]
        source: io::Error,
    },
    /// The worker could not start.
    #[error("cannot start logging worker: {0}")]
    Worker(#[source] io::Error),
    /// A worker or a custom writer panicked.
    #[error("logging worker stopped unexpectedly")]
    WorkerStopped,
    /// The pipeline has stopped accepting operations.
    #[error("logging is closed")]
    Closed,
    /// A callback attempted to use logging lifecycle controls recursively.
    #[error("recursive logging control call")]
    Reentrant,
    /// A destination encountered an I/O error. Statistics report all failures.
    #[error("logging destination failed: {0:?}")]
    Sink(Failure),
    /// Panic-hook installation failed because queued delivery is required.
    #[cfg(feature = "panic-hook")]
    #[error("panic hook requires queued delivery")]
    PanicHookRequiresQueue,
    /// The library panic hook was already installed in this process.
    #[cfg(feature = "panic-hook")]
    #[error("rats-logging panic hook is already installed")]
    PanicHookInstalled,
}

/// Opt-in diagnostics emitted by the library panic hook.
#[cfg(feature = "panic-hook")]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PanicOptions {
    /// Include a bounded backtrace. Symbol names and source paths can be private.
    pub backtrace: bool,
}

/// Application-owned dispatcher and delivery lifecycle.
///
/// Drop stops the pipeline and attempts to drain it. Call `shutdown` explicitly
/// to observe errors and inspect `stats` before discarding the handle.
pub struct Logger {
    dispatch: Dispatch,
    pipeline: Arc<Pipeline>,
    #[cfg(feature = "panic-hook")]
    panic_event: Option<event::RecordTemplate>,
}

impl Logger {
    /// Validate the configuration, open outputs and start a scoped collector.
    pub fn new(config: Config) -> Result<Self, Error> {
        config.validate()?;
        let filter = config.filter;
        let template = event::RecordTemplate::new(config.application, config.session_id);
        #[cfg(feature = "panic-hook")]
        let panic_event = (!config.destinations.is_empty()
            && filter.would_enable("rats_logging::panic", &tracing::Level::ERROR))
        .then(|| template.clone());

        let layer_filter = if config.destinations.is_empty() {
            Targets::new()
        } else {
            filter
        };
        let pipeline = Arc::new(Pipeline::new(config.destinations, config.delivery)?);
        let layer = EventLayer::new(
            template,
            config.redact_fields,
            layer_filter.clone(),
            Arc::clone(&pipeline),
        )
        .with_filter(filter_fn(move |meta| {
            // Keep context from spans whose own level would suppress an event.
            if meta.is_span() {
                return layer_filter.default_level().is_some()
                    || layer_filter.iter().next().is_some();
            }
            #[cfg(feature = "log-compat")]
            if meta.target() == "log" {
                return true;
            }
            layer_filter.would_enable(meta.target(), meta.level())
        }));
        let dispatch = Dispatch::new(tracing_subscriber::registry().with(layer));
        Ok(Self {
            dispatch,
            pipeline,
            #[cfg(feature = "panic-hook")]
            panic_event,
        })
    }

    /// Borrow the dispatcher for this application instance.
    ///
    /// Use tracing's `WithSubscriber` for futures that may move between threads.
    pub fn dispatch(&self) -> &Dispatch {
        &self.dispatch
    }

    /// Set this collector as the default for the current thread within `operation`.
    pub fn in_scope<T>(&self, operation: impl FnOnce() -> T) -> T {
        dispatcher::with_default(&self.dispatch, operation)
    }

    /// Install this dispatcher once for the process. The caller retains this handle.
    ///
    /// The global slot belongs to tracing for the lifetime of the process.
    pub fn install_global(&self) -> Result<(), Error> {
        dispatcher::set_global_default(self.dispatch.clone()).map_err(|_| Error::GlobalDispatcher)
    }

    /// Drain records accepted before this call and flush destinations.
    ///
    /// Reports the latest destination failure observed so far, including earlier
    /// failures from asynchronous delivery. A file flush requests OS persistence.
    pub fn flush(&self) -> Result<(), Error> {
        self.pipeline.flush()
    }

    /// Stop accepting records, drain the queue, flush destinations and join the worker.
    ///
    /// Repeated calls report the same status from the first shutdown.
    pub fn shutdown(&self) -> Result<(), Error> {
        self.pipeline.shutdown()
    }

    /// Read delivery, loss and I/O counters. Quiesce producers for a final snapshot.
    pub fn stats(&self) -> Stats {
        self.pipeline.stats()
    }

    /// Chain a process-wide panic hook for queued delivery.
    ///
    /// The hook omits the payload, never waits for capacity and invokes the
    /// previous hook afterwards. That previous hook controls its own output.
    #[cfg(feature = "panic-hook")]
    pub fn install_panic_hook(&self, options: PanicOptions) -> Result<(), Error> {
        use std::sync::{Mutex, OnceLock};

        static HOOK: OnceLock<Mutex<bool>> = OnceLock::new();
        let mut installed = HOOK.get_or_init(|| Mutex::new(false)).lock().unwrap();
        if *installed {
            return Err(Error::PanicHookInstalled);
        }
        if !self.pipeline.is_queued() {
            return Err(Error::PanicHookRequiresQueue);
        }
        let previous = std::panic::take_hook();
        let pipeline = Arc::downgrade(&self.pipeline);
        let template = self.panic_event.clone();
        std::panic::set_hook(Box::new(move |info| {
            if let (Some(pipeline), Some(template)) = (pipeline.upgrade(), &template) {
                pipeline.try_panic(|| template.panic_record(options.backtrace));
            }
            previous(info);
        }));
        *installed = true;
        Ok(())
    }
}

impl Drop for Logger {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

/// Install the optional bridge from the global `log` facade to tracing.
///
/// Install it once, separately from the tracing dispatcher. The bridge
/// preserves the original target and severity for filtering.
#[cfg(feature = "log-compat")]
pub fn install_log_bridge() -> Result<(), Error> {
    tracing_log::LogTracer::init().map_err(|_| Error::LogBridge)
}
