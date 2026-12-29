//! What the mod says, in a file beside it. (The host has a log of its own, which a separate library
//! cannot write to.)
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Metadata, Subscriber, span};

struct Log {
    file: Mutex<std::fs::File>,
    start: Instant,
}
struct Line(String, String);
impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        use std::fmt::Write;
        let _ = if field.name() == "message" { write!(self.0, "{value:?}") } else { write!(self.1, " {}={value:?}", field.name()) };
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        use std::fmt::Write;
        let _ = if field.name() == "message" { write!(self.0, "{value}") } else { write!(self.1, " {}={value}", field.name()) };
    }
}
impl Subscriber for Log {
    fn enabled(&self, of: &Metadata<'_>) -> bool {
        *of.level() <= Level::INFO
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
    fn event(&self, event: &Event<'_>) {
        let mut line = Line(String::new(), String::new());
        event.record(&mut line);
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(file, "{:9.3} {:5} {}{}", self.start.elapsed().as_secs_f64(), event.metadata().level(), line.0, line.1);
    }
}
/// From now on what is said goes to that file, which begins anew. Nothing is said where it cannot be written.
pub fn begin(path: &Path) {
    if let Ok(file) = std::fs::File::create(path) {
        let _ = tracing::subscriber::set_global_default(Log { file: Mutex::new(file), start: Instant::now() });
    }
}
