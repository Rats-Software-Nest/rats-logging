use std::{
    cell::Cell,
    io::{self, Write},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{self, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
};

use crate::{
    Backpressure, Delivery, Destination, Error, Format, config::DestinationKind, event::Record,
    storage::LogFile,
};

/// Operation in which a destination reported an error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailureStage {
    /// Serializing, rotating or writing a record.
    Write,
    /// Flushing an output.
    Flush,
}

/// Last observed destination failure, without potentially sensitive paths or messages.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Failure {
    /// Zero-based index in the configured destination list.
    pub destination: usize,
    /// Operation that failed.
    pub stage: FailureStage,
    /// Portable I/O error category.
    pub kind: io::ErrorKind,
    /// OS error code, when available.
    pub raw_os_error: Option<i32>,
}

/// Monotonic counters for this instance.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Stats {
    /// Records accepted by the pipeline, before writing to individual sinks.
    pub accepted: u64,
    /// Records rejected for capacity or because a nonblocking panic could not lock ingress.
    pub dropped_full: u64,
    /// Records emitted after shutdown or after loss of the worker.
    pub dropped_closed: u64,
    /// Records suppressed during recursive capture or delivery.
    pub dropped_reentrant: u64,
    /// Destination errors while encoding or writing.
    pub write_failures: u64,
    /// Destination errors while flushing.
    pub flush_failures: u64,
    /// Most recent error seen by the delivery loop.
    pub last_failure: Option<Failure>,
}

#[derive(Default)]
struct Counters {
    accepted: AtomicU64,
    dropped_full: AtomicU64,
    dropped_closed: AtomicU64,
    dropped_reentrant: AtomicU64,
    write_failures: AtomicU64,
    flush_failures: AtomicU64,
    last_failure: Mutex<Option<Failure>>,
}

impl Counters {
    fn failure(&self, destination: usize, stage: FailureStage, error: &io::Error) {
        match stage {
            FailureStage::Write => self.write_failures.fetch_add(1, Relaxed),
            FailureStage::Flush => self.flush_failures.fetch_add(1, Relaxed),
        };
        *self.last_failure.lock().unwrap() = Some(Failure {
            destination,
            stage,
            kind: error.kind(),
            raw_os_error: error.raw_os_error(),
        });
    }

    fn status(&self) -> Result<(), Error> {
        self.last_failure
            .lock()
            .unwrap()
            .map_or(Ok(()), |failure| Err(Error::Sink(failure)))
    }
}

struct Sink {
    format: Format,
    writer: Box<dyn Write + Send>,
}

impl Sink {
    fn open(destination: Destination) -> io::Result<Self> {
        let writer: Box<dyn Write + Send> = match destination.kind {
            DestinationKind::Stderr => Box::new(io::stderr()),
            DestinationKind::Writer(writer) => writer,
            DestinationKind::File(path, policy) => Box::new(LogFile::open(path, policy)?),
        };
        Ok(Self {
            format: destination.format,
            writer,
        })
    }
}

fn protect_writer(operation: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    catch_unwind(AssertUnwindSafe(operation))
        .unwrap_or_else(|_| Err(io::Error::other("logging writer panicked")))
}

fn write_record(record: &Record, sinks: &mut [Sink], counts: &Counters) {
    let mut text = None;
    let mut json = None;
    for (index, sink) in sinks.iter_mut().enumerate() {
        let cached = match sink.format {
            Format::Text => &mut text,
            Format::Json => &mut json,
        };
        match cached.get_or_insert_with(|| record.encode(sink.format)) {
            Ok(line) => {
                if let Err(error) = protect_writer(|| sink.writer.write_all(line)) {
                    counts.failure(index, FailureStage::Write, &error);
                }
            }
            Err(error) => counts.failure(index, FailureStage::Write, error),
        }
    }
}

fn flush_sinks(sinks: &mut [Sink], counts: &Counters) {
    for (index, sink) in sinks.iter_mut().enumerate() {
        if let Err(error) = protect_writer(|| sink.writer.flush()) {
            counts.failure(index, FailureStage::Flush, &error);
        }
    }
}

enum Message {
    Event(Box<Record>),
    Flush(SyncSender<Result<(), Error>>),
}

enum Ingress {
    Inline(Vec<Sink>),
    Queued {
        send: SyncSender<Message>,
        worker: JoinHandle<()>,
        backpressure: Backpressure,
    },
}

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

struct LoggingOperation;

impl LoggingOperation {
    fn start() -> Option<Self> {
        if ACTIVE.with(|active| active.replace(true)) {
            None
        } else {
            Some(Self)
        }
    }
}

impl Drop for LoggingOperation {
    fn drop(&mut self) {
        ACTIVE.with(|active| active.set(false));
    }
}

pub(crate) struct Pipeline {
    ingress: Mutex<Option<Ingress>>,
    // Serializes control calls without keeping ingress locked while waiting for an acknowledgement.
    control: Mutex<bool>,
    counts: Arc<Counters>,
    #[cfg(feature = "panic-hook")]
    queued: bool,
}

impl Pipeline {
    pub(crate) fn new(destinations: Vec<Destination>, delivery: Delivery) -> Result<Self, Error> {
        let mut sinks = destinations
            .into_iter()
            .enumerate()
            .map(|(index, destination)| {
                Sink::open(destination).map_err(|source| Error::Destination { index, source })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let counts = Arc::new(Counters::default());
        let ingress = match delivery {
            Delivery::Inline => Ingress::Inline(sinks),
            Delivery::Queued {
                capacity,
                backpressure,
            } => {
                let (send, receive) = mpsc::sync_channel(capacity.get());
                let worker_counts = Arc::clone(&counts);
                let worker = thread::Builder::new()
                    .name("rats-logging".to_owned())
                    .spawn(move || {
                        let _active = LoggingOperation::start();
                        while let Ok(message) = receive.recv() {
                            match message {
                                Message::Event(record) => {
                                    write_record(&record, &mut sinks, &worker_counts)
                                }
                                Message::Flush(reply) => {
                                    flush_sinks(&mut sinks, &worker_counts);
                                    let _ = reply.send(worker_counts.status());
                                }
                            }
                        }
                        flush_sinks(&mut sinks, &worker_counts);
                    })
                    .map_err(Error::Worker)?;
                Ingress::Queued {
                    send,
                    worker,
                    backpressure,
                }
            }
        };
        Ok(Self {
            ingress: Mutex::new(Some(ingress)),
            control: Mutex::new(false),
            counts,
            #[cfg(feature = "panic-hook")]
            queued: matches!(delivery, Delivery::Queued { .. }),
        })
    }

    pub(crate) fn record(&self, capture: impl FnOnce() -> Record) {
        let Some(_active) = LoggingOperation::start() else {
            self.counts.dropped_reentrant.fetch_add(1, Relaxed);
            return;
        };
        // Capture outside the ingress mutex. Field formatters are application code.
        let record = capture();
        match self.ingress.lock().unwrap().as_mut() {
            Some(Ingress::Inline(sinks)) => {
                self.counts.accepted.fetch_add(1, Relaxed);
                write_record(&record, sinks, &self.counts);
            }
            Some(Ingress::Queued {
                send, backpressure, ..
            }) => {
                if *backpressure == Backpressure::DropNewest {
                    self.try_send(send, record);
                } else if send.send(Message::Event(Box::new(record))).is_ok() {
                    self.counts.accepted.fetch_add(1, Relaxed);
                } else {
                    self.counts.dropped_closed.fetch_add(1, Relaxed);
                }
            }
            None => {
                self.counts.dropped_closed.fetch_add(1, Relaxed);
            }
        }
    }

    fn try_send(&self, send: &SyncSender<Message>, record: Record) {
        match send.try_send(Message::Event(Box::new(record))) {
            Ok(()) => self.counts.accepted.fetch_add(1, Relaxed),
            Err(TrySendError::Full(_)) => self.counts.dropped_full.fetch_add(1, Relaxed),
            Err(TrySendError::Disconnected(_)) => self.counts.dropped_closed.fetch_add(1, Relaxed),
        };
    }

    #[cfg(feature = "panic-hook")]
    pub(crate) fn is_queued(&self) -> bool {
        self.queued
    }

    #[cfg(feature = "panic-hook")]
    pub(crate) fn try_panic(&self, capture: impl FnOnce() -> Record) {
        let Some(_active) = LoggingOperation::start() else {
            self.counts.dropped_reentrant.fetch_add(1, Relaxed);
            return;
        };
        let Ok(ingress) = self.ingress.try_lock() else {
            self.counts.dropped_full.fetch_add(1, Relaxed);
            return;
        };
        if let Some(Ingress::Queued { send, .. }) = ingress.as_ref() {
            self.try_send(send, capture());
        } else {
            self.counts.dropped_closed.fetch_add(1, Relaxed);
        }
    }

    pub(crate) fn flush(&self) -> Result<(), Error> {
        let _active = LoggingOperation::start().ok_or(Error::Reentrant)?;
        let _control = self.control.lock().unwrap();
        let send = {
            let mut ingress = self.ingress.lock().unwrap();
            match ingress.as_mut().ok_or(Error::Closed)? {
                Ingress::Inline(sinks) => {
                    flush_sinks(sinks, &self.counts);
                    return self.counts.status();
                }
                Ingress::Queued { send, .. } => send.clone(),
            }
        };
        let (reply, receive) = mpsc::sync_channel(1);
        send.send(Message::Flush(reply))
            .map_err(|_| Error::WorkerStopped)?;
        receive.recv().map_err(|_| Error::WorkerStopped)?
    }

    pub(crate) fn shutdown(&self) -> Result<(), Error> {
        let _active = LoggingOperation::start().ok_or(Error::Reentrant)?;
        let mut worker_failed = self.control.lock().unwrap();
        let ingress = self.ingress.lock().unwrap().take();
        match ingress {
            Some(Ingress::Inline(mut sinks)) => flush_sinks(&mut sinks, &self.counts),
            Some(Ingress::Queued { send, worker, .. }) => {
                drop(send);
                *worker_failed = worker.join().is_err();
            }
            None => {}
        }
        if *worker_failed {
            Err(Error::WorkerStopped)
        } else {
            self.counts.status()
        }
    }

    pub(crate) fn stats(&self) -> Stats {
        Stats {
            accepted: self.counts.accepted.load(Relaxed),
            dropped_full: self.counts.dropped_full.load(Relaxed),
            dropped_closed: self.counts.dropped_closed.load(Relaxed),
            dropped_reentrant: self.counts.dropped_reentrant.load(Relaxed),
            write_failures: self.counts.write_failures.load(Relaxed),
            flush_failures: self.counts.flush_failures.load(Relaxed),
            last_failure: *self.counts.last_failure.lock().unwrap(),
        }
    }
}
