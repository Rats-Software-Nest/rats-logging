use std::{env, io::Write, num::NonZeroUsize, path::PathBuf};

use crate::{Error, LevelFilter, Targets};

/// A one-line encoding for a destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    /// Human-readable severity, message and structured fields.
    Text,
    /// One JSON object per line, with typed fields.
    Json,
}

/// Behavior when a bounded queue fills.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Backpressure {
    /// Wait for the worker to accept the record. This may block an executor thread.
    Block,
    /// Drop the new record and increment the saturation counter.
    DropNewest,
}

/// How records reach their destinations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Delivery {
    /// Perform I/O on the caller thread.
    Inline,
    /// Use a dedicated worker and a bounded FIFO queue.
    Queued {
        /// Maximum number of queued records or control messages.
        capacity: NonZeroUsize,
        /// Producer behavior when the queue is full.
        backpressure: Backpressure,
    },
}

/// An explicit destination and its encoding.
pub struct Destination {
    pub(crate) format: Format,
    pub(crate) kind: DestinationKind,
}

pub(crate) enum DestinationKind {
    Stderr,
    Writer(Box<dyn Write + Send>),
    File(PathBuf, crate::FilePolicy),
}

impl Destination {
    /// Write to standard error, including when stderr is redirected.
    pub fn stderr(format: Format) -> Self {
        Self {
            format,
            kind: DestinationKind::Stderr,
        }
    }

    /// Write to an application-controlled sink. Return I/O errors through `Write`.
    pub fn writer(format: Format, writer: impl Write + Send + 'static) -> Self {
        Self {
            format,
            kind: DestinationKind::Writer(Box::new(writer)),
        }
    }

    /// Append to a file chosen by the application, with an explicit storage policy.
    pub fn file(format: Format, path: impl Into<PathBuf>, policy: crate::FilePolicy) -> Self {
        Self {
            format,
            kind: DestinationKind::File(path.into(), policy),
        }
    }
}

/// Instance configuration owned by the application.
pub struct Config {
    /// Stable application identifier.
    pub application: String,
    /// Optional default session, overridable per span or event.
    pub session_id: Option<String>,
    /// Target prefixes and default severity for this application.
    pub filter: Targets,
    /// Configured outputs. Omit a destination to disable it.
    pub destinations: Vec<Destination>,
    /// Execution and backpressure policy.
    pub delivery: Delivery,
    /// Additional field names to redact, matched case-insensitively.
    pub redact_fields: Vec<String>,
}

impl Config {
    /// Construct a config with explicit severity and outputs, using inline delivery.
    ///
    /// An empty destination list intentionally disables delivery.
    pub fn new(
        application: impl Into<String>,
        level: LevelFilter,
        destinations: Vec<Destination>,
    ) -> Self {
        Self {
            application: application.into(),
            session_id: None,
            filter: Targets::new().with_default(level),
            destinations,
            delivery: Delivery::Inline,
            redact_fields: Vec::new(),
        }
    }

    /// Replace the filter using a directive list such as `info,rats_core=debug,other=off`.
    ///
    /// If the variable is unset, the programmatic filter stays in effect. When
    /// directives omit a default level, they inherit the current default level.
    /// The caller chooses the variable name, so applications can use separate profiles.
    pub fn apply_env_filter(&mut self, variable: &str) -> Result<(), Error> {
        if variable.is_empty() || variable.contains(['=', '\0']) {
            return Err(Error::Config("invalid environment variable name"));
        }
        match env::var(variable) {
            Ok(value) => self.set_filter(&value),
            Err(env::VarError::NotPresent) => Ok(()),
            Err(env::VarError::NotUnicode(_)) => Err(Error::Config("filter is not valid Unicode")),
        }
    }

    /// Replace the filter with typed target directives parsed from application configuration.
    pub fn set_filter(&mut self, directives: &str) -> Result<(), Error> {
        if directives.trim().is_empty() {
            return Err(Error::Config("empty filter"));
        }
        let mut filter = directives
            .parse::<Targets>()
            .map_err(|_| Error::Config("invalid target filter"))?;
        if filter.default_level().is_none() {
            filter = filter.with_default(self.filter.default_level().unwrap_or(LevelFilter::OFF));
        }
        self.filter = filter;
        Ok(())
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        if !valid_id(&self.application)
            || self
                .session_id
                .as_ref()
                .is_some_and(|session| !valid_id(session))
        {
            return Err(Error::Config("invalid application or session identifier"));
        }
        if !self
            .redact_fields
            .iter()
            .all(|field| !field.is_empty() && field.len() <= 128)
        {
            return Err(Error::Config("invalid redaction field name"));
        }
        for destination in &self.destinations {
            if let DestinationKind::File(path, policy) = &destination.kind {
                policy.validate(path)?;
            }
        }
        Ok(())
    }
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}
