use std::{
    collections::BTreeMap,
    error::Error,
    fmt::{self, Write as _},
    sync::Arc,
    time::Instant,
};

use serde::Serialize;
use serde_json::Value;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tracing::{
    Event, Id, Subscriber,
    field::{Field, Visit},
    span::{Attributes, Record as SpanUpdate},
};
#[cfg(feature = "log-compat")]
use tracing_log::NormalizeEvent;
use tracing_subscriber::{Layer, layer::Context, registry::LookupSpan};

use crate::{Targets, pipeline::Pipeline};

const MAX_TEXT: usize = 1024;
const MAX_FIELDS: usize = 16;
const MAX_SPANS: usize = 8;
const REDACTED: &str = "[REDACTED]";

/// Explicit marker for values omitted from logs, even in arbitrary fields or messages.
///
/// Pass the marker in place of the sensitive value: `tracing::info!(subject = %Sensitive)`.
pub struct Sensitive;

impl fmt::Display for Sensitive {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTED)
    }
}

impl fmt::Debug for Sensitive {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

/// Display at most eight causes of an error whose messages are safe to log.
///
/// Review the root error and its sources first, or use `Sensitive` and record
/// a safe category instead. Filesystem paths and remote responses may appear
/// in error displays.
pub struct ErrorChain<'a>(pub &'a (dyn Error + 'static));

impl fmt::Display for ErrorChain<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut error = self.0;
        write!(formatter, "{error}")?;
        for _ in 0..8 {
            let Some(source) = error.source() else {
                return Ok(());
            };
            write!(formatter, ": {source}")?;
            error = source;
        }
        if error.source().is_some() {
            formatter.write_str(": …")?;
        }
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) struct RecordTemplate {
    application: Arc<str>,
    session_id: Option<Arc<str>>,
}

impl RecordTemplate {
    pub(crate) fn new(application: String, session_id: Option<String>) -> Self {
        Self {
            application: application.into(),
            session_id: session_id.map(Arc::from),
        }
    }

    fn record(
        &self,
        level: &tracing::Level,
        target: &str,
        fields: Fields,
        spans: Vec<Span>,
    ) -> Record {
        let context = |key: &str| {
            fields
                .values
                .get(key)
                .or_else(|| spans.iter().rev().find_map(|span| span.fields.get(key)))
                .cloned()
        };
        Record {
            timestamp: OffsetDateTime::now_utc()
                .format(&Rfc3339)
                .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned()),
            level: level.as_str(),
            application: Arc::clone(&self.application),
            target: bounded(format_args!("{target}")),
            session_id: context("session_id")
                .or_else(|| self.session_id.as_ref().map(|id| Value::from(id.as_ref()))),
            operation_id: context("operation_id"),
            message: fields.message.unwrap_or_default(),
            fields: fields.values,
            spans,
        }
    }

    #[cfg(feature = "panic-hook")]
    pub(crate) fn panic_record(&self, include_backtrace: bool) -> Record {
        let mut fields = Fields {
            message: Some("Thread panicked".to_owned()),
            values: BTreeMap::from([("event".to_owned(), Value::from("thread.panicked"))]),
        };
        if include_backtrace {
            let trace = std::backtrace::Backtrace::force_capture();
            fields.values.insert(
                "backtrace".to_owned(),
                Value::from(bounded(format_args!("{trace}"))),
            );
        }

        self.record(
            &tracing::Level::ERROR,
            "rats_logging::panic",
            fields,
            Vec::new(),
        )
    }
}

#[derive(Serialize)]
pub(crate) struct Record {
    timestamp: String,
    level: &'static str,
    #[serde(serialize_with = "serialize_application")]
    application: Arc<str>,
    target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    session_id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    operation_id: Option<Value>,
    message: String,
    fields: BTreeMap<String, Value>,
    spans: Vec<Span>,
}

fn serialize_application<S: serde::Serializer>(
    value: &str,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(value)
}

impl Record {
    pub(crate) fn encode(&self, format: crate::Format) -> std::io::Result<Vec<u8>> {
        let mut line = Vec::new();
        match format {
            crate::Format::Json => serde_json::to_writer(&mut line, self)?,
            crate::Format::Text => {
                use std::io::Write;
                write!(
                    line,
                    "{} {:5} [{} {:?}] {:?}",
                    self.timestamp, self.level, self.application, self.target, self.message,
                )?;
                if let Some(session) = &self.session_id {
                    write!(line, " session_id={session}")?;
                }
                if let Some(operation) = &self.operation_id {
                    write!(line, " operation_id={operation}")?;
                }
                if !self.fields.is_empty() {
                    line.extend_from_slice(b" fields=");
                    serde_json::to_writer(&mut line, &self.fields)?;
                }
                if !self.spans.is_empty() {
                    line.extend_from_slice(b" spans=");
                    serde_json::to_writer(&mut line, &self.spans)?;
                }
            }
        }
        line.push(b'\n');
        Ok(line)
    }
}

#[derive(Serialize)]
struct Span {
    name: String,
    fields: BTreeMap<String, Value>,
    elapsed_ms: u64,
}

struct SpanState {
    started: Instant,
    fields: Fields,
}

#[derive(Default)]
struct Fields {
    message: Option<String>,
    values: BTreeMap<String, Value>,
}

struct FieldVisitor<'a> {
    fields: &'a mut Fields,
    redacted: &'a [String],
}

impl FieldVisitor<'_> {
    fn sensitive(&self, key: &str) -> bool {
        const BUILT_INS: &[&str] = &[
            "password",
            "passwd",
            "passphrase",
            "token",
            "access_token",
            "id_token",
            "refresh_token",
            "auth_token",
            "api_key",
            "authorization",
            "proxy_authorization",
            "credential",
            "credentials",
            "secret",
            "client_secret",
            "private_key",
            "cookie",
            "set_cookie",
        ];
        let name = key.rsplit(['.', ':']).next().unwrap_or(key);
        BUILT_INS.iter().any(|secret| {
            name.len() == secret.len()
                && name
                    .bytes()
                    .map(|byte| {
                        if byte == b'-' {
                            b'_'
                        } else {
                            byte.to_ascii_lowercase()
                        }
                    })
                    .eq(secret.bytes())
        }) || self
            .redacted
            .iter()
            .any(|field| field.eq_ignore_ascii_case(key))
    }

    fn record(&mut self, field: &Field, value: impl FnOnce() -> Value) {
        let key = field.name();
        // The log bridge exposes provider metadata separately from application fields.
        if key.len() > 128 || key.starts_with("log.") {
            return;
        }
        if key == "message" {
            self.fields.message = Some(if self.sensitive(key) {
                REDACTED.to_owned()
            } else {
                match value() {
                    Value::String(text) => text,
                    other => other.to_string(),
                }
            });
            return;
        }
        if self.fields.values.len() >= MAX_FIELDS
            && !self.fields.values.contains_key(key)
            && !matches!(key, "session_id" | "operation_id")
        {
            return;
        }
        let value = if self.sensitive(key) {
            Value::from(REDACTED)
        } else {
            value()
        };
        self.fields
            .values
            .insert(bounded(format_args!("{key}")), value);
    }
}

impl Visit for FieldVisitor<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.record(field, || Value::from(bounded(format_args!("{value}"))));
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.record(field, || Value::from(value));
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.record(field, || Value::from(value));
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.record(field, || Value::from(value));
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        self.record(field, || Value::from(value));
    }

    fn record_error(&mut self, field: &Field, value: &(dyn Error + 'static)) {
        self.record(field, || {
            Value::from(bounded(format_args!("{}", ErrorChain(value))))
        });
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.record(field, || Value::from(bounded(format_args!("{value:?}"))));
    }
}

fn bounded(value: fmt::Arguments<'_>) -> String {
    struct Sanitized {
        output: String,
        truncated: bool,
    }
    impl fmt::Write for Sanitized {
        fn write_str(&mut self, value: &str) -> fmt::Result {
            if self.truncated {
                return Err(fmt::Error);
            }
            for c in value.chars() {
                let clean = !c.is_control()
                    && !matches!(c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                        | '\u{2066}'..='\u{2069}');
                let size = if clean {
                    c.len_utf8()
                } else {
                    c.escape_unicode().len()
                };
                if self.output.len() + size > MAX_TEXT - '…'.len_utf8() {
                    self.output.push('…');
                    self.truncated = true;
                    return Err(fmt::Error);
                }
                if clean {
                    self.output.push(c);
                } else {
                    self.output.extend(c.escape_unicode());
                }
            }
            Ok(())
        }
    }
    let mut output = Sanitized {
        output: String::new(),
        truncated: false,
    };
    let _ = output.write_fmt(value);
    output.output
}

pub(crate) struct EventLayer {
    template: RecordTemplate,
    redacted: Vec<String>,
    filter: Targets,
    pipeline: Arc<Pipeline>,
}

impl EventLayer {
    pub(crate) fn new(
        template: RecordTemplate,
        redacted: Vec<String>,
        filter: Targets,
        pipeline: Arc<Pipeline>,
    ) -> Self {
        Self {
            template,
            redacted,
            filter,
            pipeline,
        }
    }

    fn visitor<'a>(&'a self, fields: &'a mut Fields) -> FieldVisitor<'a> {
        FieldVisitor {
            fields,
            redacted: &self.redacted,
        }
    }
}

impl<S: Subscriber + for<'lookup> LookupSpan<'lookup>> Layer<S> for EventLayer {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        if let Some(span) = ctx.span(id) {
            let started = Instant::now();
            let mut fields = Fields::default();
            attrs.record(&mut self.visitor(&mut fields));
            span.extensions_mut().insert(SpanState { started, fields });
        }
    }

    fn on_record(&self, id: &Id, update: &SpanUpdate<'_>, ctx: Context<'_, S>) {
        let mut fields = Fields::default();
        update.record(&mut self.visitor(&mut fields));
        if let Some(span) = ctx.span(id)
            && let Some(state) = span.extensions_mut().get_mut::<SpanState>()
        {
            for (key, value) in fields.values {
                if state.fields.values.len() < MAX_FIELDS
                    || state.fields.values.contains_key(&key)
                    || matches!(key.as_str(), "session_id" | "operation_id")
                {
                    state.fields.values.insert(key, value);
                }
            }
        }
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        #[cfg(feature = "log-compat")]
        let normalized = event.normalized_metadata();
        #[cfg(feature = "log-compat")]
        let meta = normalized.as_ref().unwrap_or_else(|| event.metadata());
        #[cfg(not(feature = "log-compat"))]
        let meta = event.metadata();

        if !self.filter.would_enable(meta.target(), meta.level()) {
            return;
        }

        self.pipeline.record(|| {
            let mut fields = Fields::default();
            event.record(&mut self.visitor(&mut fields));
            let mut spans = ctx
                .event_scope(event)
                .into_iter()
                .flatten()
                .take(MAX_SPANS)
                .filter_map(|span| {
                    let extensions = span.extensions();
                    let state = extensions.get::<SpanState>()?;
                    Some(Span {
                        name: bounded(format_args!("{}", span.name())),
                        fields: state.fields.values.clone(),
                        elapsed_ms: u64::try_from(state.started.elapsed().as_millis())
                            .unwrap_or(u64::MAX),
                    })
                })
                .collect::<Vec<_>>();
            spans.reverse();
            self.template
                .record(meta.level(), meta.target(), fields, spans)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_line_boundaries_controls_and_bidi_marks() {
        assert_eq!(
            bounded(format_args!("test\n\r\x1b\u{2028}\u{2067}")),
            r"test\u{a}\u{d}\u{1b}\u{2028}\u{2067}",
        );
    }

    #[test]
    fn remains_bounded_even_if_a_formatter_ignores_errors() {
        struct IgnoresErrors;
        impl fmt::Display for IgnoresErrors {
            fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
                let _ = output.write_str(&"a".repeat(MAX_TEXT - 4));
                let _ = output.write_str("\n");
                let _ = output.write_str("tail");
                Ok(())
            }
        }
        let text = bounded(format_args!("{IgnoresErrors}"));
        assert!(text.len() <= MAX_TEXT);
        assert!(text.ends_with('…'));
        assert!(!text.contains("tail"));
    }
}
