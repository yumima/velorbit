//! Core domain types and plugin interfaces of ORQWA.

pub mod battery;
pub mod bike;
pub mod calendar;
pub mod files;
pub mod profile;
pub mod recording;
pub mod route_source;
pub mod season;
pub mod shifting;
pub mod telemetry;
pub mod trainer;
pub mod units;
pub mod upload;
pub mod voice;
pub mod workout;

/// Human-readable application name.
pub const APP_NAME: &str = "Velorbit";

/// Version of the ORQWA core.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
