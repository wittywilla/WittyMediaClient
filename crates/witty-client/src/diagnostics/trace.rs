//! Starts the app's logging: every `log` and `tracing` line goes to the app's own log file (written away from the window's
//! thread, secrets out, no more than a set number a minute), to the terminal where there is one, to Android's log, and
//! the errors among them also wait to be sent to the server when the person agreed to that.

use std::io::Write;
use std::path::Path;
use std::str::FromStr;
use std::sync::Mutex;
use std::time::Instant;

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, fmt};

use super::logfile::{self, LINES_A_MINUTE, Let, Pace, Rotating};
use super::reports;

/// What is logged when nobody says otherwise: warnings from everything, and what this app says of itself.
#[cfg(not(target_os = "android"))]
const USUAL: &str = "warn,witty_client=info,witty_shell=info";
#[cfg(target_os = "android")]
const USUAL: &str = "warn,witty_client=debug,witty_shell=debug";

/// Keeps the writer's thread alive, and is let go at the end to write what is left.
static GUARD: Mutex<Option<WorkerGuard>> = Mutex::new(None);

/// What is logged: `RUST_LOG` when it is set and makes sense.
fn filter() -> Targets {
    std::env::var("RUST_LOG").ok().and_then(|said| Targets::from_str(&said).ok()).unwrap_or_else(|| {
        Targets::from_str(USUAL).unwrap_or_else(|_| Targets::new().with_default(LevelFilter::WARN))
    })
}

/// Writes each line of the log once it is whole: without its secrets, and only so many a minute.
struct Lines {
    out: NonBlocking,
    pace: Pace,
}

struct Line<'a> {
    lines: &'a Lines,
    bytes: Vec<u8>,
}

impl<'a> MakeWriter<'a> for Lines {
    type Writer = Line<'a>;

    fn make_writer(&'a self) -> Line<'a> {
        Line { lines: self, bytes: Vec::new() }
    }
}

impl Write for Line<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Line<'_> {
    fn drop(&mut self) {
        if self.bytes.is_empty() {
            return;
        }
        let mut out = self.lines.out.clone();
        match self.lines.pace.ask(Instant::now()) {
            Let::Skip => return,
            Let::WriteAfter(left_out) => {
                let _ = writeln!(out, "{left_out} lines were left out of the minute before: there were too many");
            }
            Let::Write => {}
        }
        let _ = out.write_all(logfile::tidy(&self.bytes).as_bytes());
    }
}

/// Lets what went wrong be sent to the server, when that is allowed.
struct Errors;

#[derive(Default)]
struct Said(String);

impl Visit for Said {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.0 = value.to_owned();
        }
    }
}

impl<S: Subscriber> Layer<S> for Errors {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        if *event.metadata().level() != Level::ERROR {
            return;
        }
        let mut said = Said::default();
        event.record(&mut said);
        reports::note_error(event.metadata().target(), &said.0);
    }
}

/// Starts logging, once. `folder` is the app's own data folder: with none, there is no file and the log is only for the
/// terminal. A second start does nothing.
pub fn init(folder: Option<&Path>) {
    let file = folder.map(|folder| {
        let (out, guard) = tracing_appender::non_blocking(Rotating::new(logfile::folder_of(folder), logfile::MOST));
        *GUARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(guard);
        fmt::layer()
            .with_writer(Lines { out, pace: Pace::new(LINES_A_MINUTE) })
            .with_ansi(false)
            .with_filter(filter())
    });
    let errors = Errors.with_filter(Targets::new().with_default(LevelFilter::ERROR));
    let registry = tracing_subscriber::registry().with(file).with(errors);
    #[cfg(target_os = "android")]
    let registry = registry.with(tracing_android::layer("WittyMediaClient").ok().map(|layer| layer.with_filter(filter())));
    #[cfg(not(target_os = "android"))]
    let registry = registry.with(fmt::layer().with_writer(std::io::stderr).with_filter(filter()));
    // `log`'s lines come in through the same subscriber. A second start finds one is already there, which is all right.
    let _ = registry.try_init();
}

/// Writes what is waiting, as the app ends.
pub fn flush() {
    drop(GUARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take());
}
