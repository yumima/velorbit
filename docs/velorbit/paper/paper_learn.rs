//! Learning an uncalibrated trainer's rollout while riding (R402), through the application's own
//! `RolloutLearner`: how many readings it takes, how close it comes, and what teaches nothing.
//! Prints JSON.
#![allow(clippy::all, clippy::pedantic, missing_docs)]
use orqwa_domain::telemetry::Telemetry;
use orqwa_domain::units::*;
use orqwa_physics::trainer_rollout;
use orqwa_session::calibration::RolloutLearner;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 }
    fn normal(&mut self) -> f64 { let (a, b) = (self.next().max(1e-12), self.next()); (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos() }
}

/// The trainer's true rollout in the worked case: 4.9 m a crank turn.
const TRUTH: f64 = 4.9;
/// Readings a run may take before it counts as not learned.
const MAX_READINGS: usize = 1200;
const RUNS: u64 = 200;

/// One run: the rider's cadence wanders around 85 rpm by `step` rpm a reading (a random walk
/// pulled back to 85, integer readings, as in the calibration study); the trainer tells its speed
/// at 0.01 km/h with relative noise `noise`. `follows`: the speed is the flywheel's, R·c/60;
/// otherwise the trainer's own physics sets it, steady whatever the cadence.
/// Returns the readings it took and the rollout learned, if it was.
fn run(seed: u64, step: f64, noise: f64, follows: bool) -> Option<(usize, f64)> {
    let mut rng = Rng(0x9E3779B97F4A7C15 ^ seed);
    let mut learner = RolloutLearner::default();
    let mut cadence = 85.0;
    for n in 1..=MAX_READINGS {
        cadence += step * rng.normal() - 0.05 * (cadence - 85.0);
        let flywheel = if follows { TRUTH * cadence / 60.0 } else { TRUTH * 85.0 / 60.0 };
        let speed = (flywheel * (1.0 + noise * rng.normal()) * 360.0).round() / 360.0;
        let reading = Telemetry {
            speed: Some(MetersPerSecond(speed)),
            cadence: Some(Rpm(cadence.round())),
            ..Telemetry::default()
        };
        if let Some(rollout) = learner.learn(&reading) {
            return Some((n, rollout.0));
        }
    }
    None
}

fn main() {
    let mut rows = Vec::new();
    for &(case, step, noise, follows) in &[
        ("wander", 0.5, 0.002, true),
        ("wander", 0.5, 0.005, true),
        ("wander", 0.5, 0.01, true),
        ("wander", 0.5, 0.02, true),
        ("wander", 0.5, 0.03, true),
        ("still", 0.1, 0.005, true),
        ("own_physics", 0.5, 0.005, false),
    ] {
        let mut readings = Vec::new();
        let mut errors = Vec::new();
        for trial in 0..RUNS {
            if let Some((n, rollout)) = run(trial * 7919 + (noise * 1e5) as u64 + (step * 10.0) as u64, step, noise, follows) {
                readings.push(n as f64);
                errors.push((rollout - TRUTH).abs() / TRUTH * 100.0);
            }
        }
        let pct = |xs: &mut Vec<f64>, q: f64| {
            if xs.is_empty() { return 0.0; }
            xs.sort_by(f64::total_cmp);
            xs[((xs.len() as f64 * q).ceil() as usize).max(1) - 1]
        };
        let mean = |xs: &[f64]| if xs.is_empty() { 0.0 } else { xs.iter().sum::<f64>() / xs.len() as f64 };
        let learned = readings.len();
        let (r50, r95) = (pct(&mut readings, 0.5), pct(&mut readings, 0.95));
        let (e_mean, e95) = (mean(&errors), pct(&mut errors, 0.95));
        rows.push(format!(
            "{{\"case\":\"{case}\",\"cadence_step\":{step},\"speed_noise\":{noise},\"runs\":{RUNS},\"learned\":{learned},\"readings_median\":{r50},\"readings_p95\":{r95},\"err_mean\":{e_mean:.3},\"err_p95\":{e95:.3}}}"
        ));
    }
    // The worked case: a profile naming 50 × 14 on a trainer rolling 4.9 m a turn.
    let named = trainer_rollout(50, 14).0;
    println!(
        "{{\"truth\": {TRUTH}, \"max_readings\": {MAX_READINGS}, \"named\": {{\"gear\": \"50 × 14\", \"rollout\": {named:.3}, \"climb\": {:.3}, \"wind\": {:.3}}}, \"runs\": [{}]}}",
        TRUTH / named,
        (TRUTH / named).powi(3),
        rows.join(",")
    );
}
