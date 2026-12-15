//! The core's log (`tracing`) on standard error, so that problems show in the terminal ORQWA
//! was started from (or Godot's output when run from the editor) — without it, warnings such
//! as a video that cannot be decoded would go nowhere — and in `velorbit.log` in the cache
//! folder (R359): Velorbit started from its menu entry or dock has no terminal, and a rider
//! reporting a trainer or shifter that does not connect needs what Bluetooth said.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

/// How much one run writes to the log file at most: a device failing over and over during a
/// long ride must not fill the disk.
const FILE_LIMIT: usize = 8 * 1024 * 1024;

/// Writes events at info level and above as `Velorbit WARN target: message key=value`, to
/// standard error (logcat on Android, with debug events too) and the log file.
pub struct CoreLog {
    /// The file and how much went into it.
    file: Option<Mutex<(std::fs::File, usize)>>,
    /// The least severe level written: info, or what `VELORBIT_LOG` asks for (`debug`,
    /// `trace`), so a rider can record what a device says in detail without another build.
    level: Level,
}

impl CoreLog {
    /// Logs to standard error and, given `dir`, to `velorbit.log` in it, the last run's kept as
    /// `velorbit.log.1`; to standard error alone without `dir` or where the file cannot be
    /// written.
    #[must_use]
    pub fn new(dir: Option<&Path>) -> Self {
        let file = dir.and_then(|dir| {
            let path = dir.join("velorbit.log");
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::rename(&path, dir.join("velorbit.log.1"));
            std::fs::File::create(&path).ok()
        });
        let asked = std::env::var("VELORBIT_LOG")
            .ok()
            .and_then(|level| level.parse::<Level>().ok());
        let level = asked.unwrap_or(if cfg!(target_os = "android") {
            Level::DEBUG
        } else {
            Level::INFO
        });
        Self {
            file: file.map(|f| Mutex::new((f, 0))),
            level,
        }
    }
}

impl Subscriber for CoreLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        *metadata.level() <= self.level && metadata.target().starts_with("orqwa")
    }

    fn new_span(&self, _span: &Attributes<'_>) -> Id {
        // Spans are not shown; every one gets the same id.
        Id::from_u64(1)
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        let mut line = format!("Velorbit {} {}:", metadata.level(), metadata.target());
        event.record(&mut Line(&mut line));
        #[cfg(target_os = "android")]
        orqwa_devices::android::log(&line);
        #[cfg(not(target_os = "android"))]
        eprintln!("{line}");
        // Android's debug lines are for logcat; the file keeps to info and above (R359), unless
        // the rider asked for more.
        let file_level = if cfg!(target_os = "android") && self.level == Level::DEBUG {
            Level::INFO
        } else {
            self.level
        };
        if *metadata.level() <= file_level
            && let Some(file) = &self.file
            && let Ok(mut guard) = file.lock()
        {
            let (file, written) = &mut *guard;
            if *written < FILE_LIMIT {
                let text = format!("{} {line}\n", clock());
                *written += text.len();
                let _ = file.write_all(text.as_bytes());
            }
        }
    }

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

struct Line<'a>(&'a mut String);

impl Visit for Line<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.0, " {value:?}");
        } else {
            let _ = write!(self.0, " {}={value:?}", field.name());
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            let _ = write!(self.0, " {value}");
        } else {
            let _ = write!(self.0, " {}={value}", field.name());
        }
    }
}

/// The time of day, UTC, as `12:34:56Z`: enough to line the log up with a ride.
fn clock() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        % 86_400;
    format!(
        "{:02}:{:02}:{:02}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_goes_to_a_file_and_keeps_the_last_runs() {
        let dir = std::env::temp_dir().join(format!("velorbit-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("velorbit.log"), "last run\n").unwrap();

        let log = CoreLog::new(Some(&dir));
        tracing::subscriber::with_default(log, || {
            tracing::warn!(target: "orqwa_devices", device = "Zwift Ride", "pod not found");
        });

        let text = std::fs::read_to_string(dir.join("velorbit.log")).unwrap();
        assert!(
            text.contains("Velorbit WARN orqwa_devices: pod not found device=Zwift Ride"),
            "{text}"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("velorbit.log.1")).unwrap(),
            "last run\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
