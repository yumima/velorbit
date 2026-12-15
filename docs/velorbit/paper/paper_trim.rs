//! The brake trim (R405) in the closed loop of `paper_loop`: the Bédoin climb at 200 W on a
//! simulated FTMS trainer whose brake takes `k` times the force FTMS's law gives, with speed
//! from cadence and gear, the trim on (as velo^orbit 0.10.3 rides a real trainer) and off (as
//! before). Also the worked case of a rider's report: 180 W, 80 rpm in 52 × 32 on 12 %.
//! Usage: paper_trim <route.gpx>
#![allow(clippy::all, clippy::pedantic, missing_docs)]
use std::time::Duration;

use orqwa_domain::bike::Bike;
use orqwa_domain::shifting::Shift;
use orqwa_domain::telemetry::{SimulationParameters, Telemetry, TrainerControl};
use orqwa_domain::units::*;
use orqwa_physics::*;
use orqwa_routes::Route;
use orqwa_session::{Ride, RideConfig};

const G: f64 = 9.81;
const RIDER: f64 = 75.0;
const TRAINER_MASS: f64 = 75.0;
const ETA: f64 = 0.975;
const POWER: f64 = 200.0;

/// The FTMS brake law at flywheel speed `v`, as a trainer braking `k` times it applies it.
fn brake(p: &SimulationParameters, v: f64, k: f64) -> f64 {
    k * (TRAINER_MASS * G * (p.grade.0 / 100.0 + p.crr) + p.cw.0 * (v + p.wind_speed.0).powi(2))
}

/// The flywheel speed at which the trainer absorbs `power`.
fn flywheel_speed(p: &SimulationParameters, power: f64, k: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 80.0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if brake(p, mid, k) * mid < power { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

fn steady_speed(setup: &RiderSetup, power: f64, grade: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 40.0);
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if setup.power_to_hold(MetersPerSecond(mid), GradePercent(grade)).0 < power { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

struct Result {
    time: f64,
    trim: Option<f64>,
    short_s: f64,
    cadence_mean: f64,
    /// (time s, trim) every 10 s over the first 20 minutes.
    trace: Vec<(f64, f64)>,
}

fn ride(route: &Route, gear_mode: bool, k: f64, trim: Option<f64>) -> Result {
    let bike = Bike::default();
    let rollout = trainer_rollout(42, 18);
    let gears = VirtualGears::new(&bike, rollout);
    let config = RideConfig {
        setup: RiderSetup::on_bike(Kilograms(RIDER), &bike),
        gears: Some(gears),
        trainer_mass: Some(Kilograms(TRAINER_MASS)),
        speed_from_gears: gear_mode,
        difficulty: Percent(100.0),
        trim,
        ..RideConfig::default()
    };
    let mut ride = Ride::new(route.clone(), config);
    let dt = 0.25;
    let mut params: Option<SimulationParameters> = None;
    let (mut t, mut cad_sum, mut cad_n, mut short) = (0.0, 0.0, 0.0, 0.0);
    let mut since_shift = 10.0;
    let mut cadence = 85.0;
    let mut trace = Vec::new();
    let mut next_trace = 0.0;
    loop {
        let state = ride.state();
        let gear = state.gear.clone().unwrap();
        // The trainer: it absorbs the rider's chain-side power where its brake takes it, and
        // measures that power at its hub.
        let v_f = match params {
            Some(p) => flywheel_speed(&p, POWER * ETA, k),
            None => rollout.0 * cadence / 60.0,
        };
        cadence = v_f / rollout.0 * 60.0;
        ride.on_telemetry(&Telemetry {
            power: Some(Watts(POWER * ETA)),
            cadence: Some(Rpm(cadence)),
            speed: Some(MetersPerSecond(v_f)),
            ..Telemetry::default()
        });
        if let Some(TrainerControl::Simulation(p)) = ride.tick(Duration::from_secs_f64(dt)) {
            params = Some(p);
        }
        t += dt;
        since_shift += dt;
        cad_sum += cadence;
        cad_n += 1.0;
        if ride.state().trainer_short { short += dt; }
        if t >= next_trace && t <= 1200.0 {
            trace.push((t, ride.trim().unwrap_or(1.0)));
            next_trace += 10.0;
        }
        // The rider of paper_loop: the inner ring on climbs, then the cassette to keep
        // 75–95 rpm, a shift every 2 s at most.
        if since_shift >= 2.0 && params.is_some() {
            let grade = route.grade_at(state.distance).0;
            let before = gear.number;
            if grade > 3.0 && gear.chainring_index > 0 {
                ride.shift(Shift::InnerChainring);
            } else if cadence < 75.0 {
                ride.shift(Shift::LargerCog);
            } else if cadence > 95.0 {
                ride.shift(Shift::SmallerCog);
                if ride.state().gear.unwrap().number == before && grade <= 3.0 {
                    ride.shift(Shift::OuterChainring);
                }
            }
            if ride.state().gear.unwrap().number != before {
                since_shift = 0.0;
            }
        }
        let s = ride.state();
        if s.remaining.map_or(false, |r| r.0 <= 0.0) || t > 6.0 * 3600.0 {
            return Result { time: t, trim: ride.trim(), short_s: short, cadence_mean: cad_sum / cad_n, trace };
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let path = std::env::args().nth(1).expect("route.gpx");
    let xml = std::fs::read_to_string(path).unwrap();
    let route = Route::from_gpx(&xml, None).await.unwrap();
    let length = route.length().0;

    // The rider's report: 180 W, 80 rpm in 52 × 32 on a 12 % climb, default rider and bike.
    let setup = RiderSetup::on_bike(Kilograms(RIDER), &Bike::default());
    let gear_speed = 52.0 / 32.0 * setup.wheel_circumference.0 * 80.0 / 60.0;
    let case = format!(
        "{{\"power\":180,\"cadence\":80,\"grade\":12,\"gear_kmh\":{:.2},\"power_kmh\":{:.2},\"needed_w\":{:.0}}}",
        gear_speed * 3.6,
        steady_speed(&setup, 180.0, 12.0) * 3.6,
        setup.power_to_hold(MetersPerSecond(gear_speed), GradePercent(12.0)).0,
    );

    let reference = ride(&route, false, 1.0, Some(1.0));
    let mut rows = vec![format!(
        "{{\"k\":1.0,\"mode\":\"power\",\"trim_on\":true,\"time_s\":{:.1},\"avg_kmh\":{:.3},\"trim\":{:.3},\"short_s\":{:.0},\"cadence_mean\":{:.1}}}",
        reference.time, length / reference.time * 3.6, reference.trim.unwrap_or(1.0), reference.short_s, reference.cadence_mean
    )];
    let mut traces = Vec::new();
    for k in [0.5, 0.75, 0.85, 1.0, 1.15, 1.3] {
        for trim_on in [false, true] {
            let r = ride(&route, true, k, trim_on.then_some(1.0));
            rows.push(format!(
                "{{\"k\":{k},\"mode\":\"gear\",\"trim_on\":{trim_on},\"time_s\":{:.1},\"avg_kmh\":{:.3},\"trim\":{:.3},\"short_s\":{:.0},\"cadence_mean\":{:.1}}}",
                r.time, length / r.time * 3.6, r.trim.unwrap_or(1.0), r.short_s, r.cadence_mean
            ));
            if trim_on && (k == 0.75 || k == 0.85 || k == 1.15 || k == 1.3) {
                traces.push(format!(
                    "{{\"k\":{k},\"points\":[{}]}}",
                    r.trace.iter().map(|(t, f)| format!("[{t:.0},{f:.4}]")).collect::<Vec<_>>().join(",")
                ));
            }
        }
    }
    println!(
        "{{\"case\": {case},\n\"rides\": [\n{}\n],\n\"traces\": [\n{}\n]}}",
        rows.join(",\n"),
        traces.join(",\n")
    );
}
