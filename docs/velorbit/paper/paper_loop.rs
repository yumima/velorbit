//! The Bédoin climb in a closed loop, as the app rides it.
//! Grade: from the route, through velo^orbit's Ride. Power: from a simulated FTMS trainer that
//! brakes by the parameters Ride sends it. Gears: through Ride's shifts, by a rider who keeps
//! their cadence between 75 and 95 rpm. Usage: paper_loop <route.gpx>
#![allow(clippy::all, clippy::pedantic, missing_docs)]
use std::time::Duration;

use orqwa_domain::bike::{Bike, BikeKind, RidingPosition};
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

fn road_bike_36_52() -> Bike {
    Bike {
        name: "Road 52/36 × 10–36".into(),
        kind: BikeKind::Road,
        mass: Kilograms(7.5),
        wheel_circumference: Meters(2.136),
        position: RidingPosition::Hoods,
        chainrings: vec![36, 52],
        cassette: vec![10, 11, 12, 13, 15, 17, 19, 21, 24, 28, 32, 36],
        ..Bike::default()
    }
}

/// The FTMS brake law at flywheel speed `v`.
fn brake(p: &SimulationParameters, v: f64) -> f64 {
    TRAINER_MASS * G * (p.grade.0 / 100.0 + p.crr) + p.cw.0 * (v + p.wind_speed.0).powi(2)
}

/// The flywheel speed at which the trainer absorbs `power`.
fn flywheel_speed(p: &SimulationParameters, power: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 60.0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if brake(p, mid) * mid < power { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

struct Result {
    time: f64,
    cadence_mean: f64,
    cadence_min: f64,
    shifts: u32,
    limited_s: f64,
    below_75_s: f64,
    splits: Vec<f64>,
}

/// Where the power the ride gets comes from.
#[derive(Clone, Copy)]
enum Source {
    /// The trainer tells what it absorbs at its hub, past the chain: what trainers measure.
    Hub,
    /// A trainer that told the rider's power at the cranks (hub power / η): none is known to.
    Crank,
    /// A power meter at the pedals tells the rider's power; the trainer tells its hub power.
    Meter,
}

fn ride(route: &Route, bike: &Bike, gear_mode: bool, power: f64, source: Source, difficulty: f64) -> Result {
    let rollout = trainer_rollout(42, 18);
    let gears = VirtualGears::new(bike, rollout);
    let config = RideConfig {
        setup: RiderSetup::on_bike(Kilograms(RIDER), bike),
        gears: Some(gears),
        trainer_mass: Some(Kilograms(TRAINER_MASS)),
        speed_from_gears: gear_mode,
        difficulty: Percent(difficulty),
        // A real trainer's brake is trimmed (R405), from where a trainer braking right keeps it.
        trim: Some(1.0),
        ..RideConfig::default()
    };
    let mut ride = Ride::new(route.clone(), config);
    let dt = 0.25;
    let mut params: Option<SimulationParameters> = None;
    let (mut t, mut cad_sum, mut cad_n, mut cad_min, mut shifts, mut limited, mut below) = (0.0, 0.0, 0.0, 999.0_f64, 0u32, 0.0, 0.0);
    let mut since_shift = 10.0;
    let mut cadence = 85.0;
    let mut splits = Vec::new();
    let mut next_km = 1000.0;
    loop {
        let state = ride.state();
        let gear = state.gear.clone().unwrap();
        let development = gears.development(gear.number - 1).0;
        // The trainer: the parameters it was last sent, braking the rider's chain-side power.
        let (v_f, absorbed) = match params {
            Some(p) => {
                let v = flywheel_speed(&p, power * ETA);
                (v, power * ETA)
            }
            None => (rollout.0 * cadence / 60.0, power * ETA),
        };
        cadence = v_f / rollout.0 * 60.0;
        let reported = match source {
            Source::Crank => absorbed / ETA,
            Source::Hub | Source::Meter => absorbed,
        };
        if let Source::Meter = source {
            ride.on_power_meter(&Telemetry { power: Some(Watts(power)), cadence: Some(Rpm(cadence)), ..Telemetry::default() });
        }
        ride.on_telemetry(&Telemetry {
            power: Some(Watts(reported)),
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
        cad_min = cad_min.min(cadence);
        if gear.trainer_limited { limited += dt; }
        if cadence < 75.0 { below += dt; }
        // The rider: the inner ring on climbs, then the cassette to keep 75–95 rpm; a shift
        // every 2 s at most, as a rider waits for the last to take.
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
                shifts += 1;
                since_shift = 0.0;
            }
        }
        let _ = development;
        let s = ride.state();
        while s.distance.0 >= next_km {
            splits.push(t);
            next_km += 1000.0;
        }
        if s.remaining.map_or(false, |r| r.0 <= 0.0) || t > 6.0 * 3600.0 {
            return Result { time: t, cadence_mean: cad_sum / cad_n, cadence_min: cad_min, shifts, limited_s: limited, below_75_s: below, splits };
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let path = std::env::args().nth(1).expect("route.gpx");
    let xml = std::fs::read_to_string(path).unwrap();
    let route = Route::from_gpx(&xml, None).await.unwrap();
    let length = route.length().0;
    let default_bike = Bike::default();
    let real = road_bike_36_52();
    let mut rows = Vec::new();
    for difficulty in [100.0, 50.0] {
    for power in [200.0, 250.0] {
        for (key, bike) in [("default", &default_bike), ("real", &real)] {
            for (mode, gear_mode, source) in [
                ("power_hub", false, Source::Hub),
                ("power_meter", false, Source::Meter),
                ("power_crank", false, Source::Crank),
                ("gear_hub", true, Source::Hub),
                ("gear_crank", true, Source::Crank),
            ] {
                let r = ride(&route, bike, gear_mode, power, source, difficulty);
                rows.push(format!(
                    "{{\"difficulty\":{difficulty},\"bike\":\"{key}\",\"mode\":\"{mode}\",\"power\":{power},\"time_s\":{:.1},\"avg_kmh\":{:.3},\"cadence_mean\":{:.1},\"cadence_min\":{:.1},\"shifts\":{},\"limited_s\":{:.0},\"below75_s\":{:.0},\"splits\":[{}]}}",
                    r.time, length / r.time * 3.6, r.cadence_mean, r.cadence_min, r.shifts, r.limited_s, r.below_75_s,
                    r.splits.iter().map(|s| format!("{s:.1}")).collect::<Vec<_>>().join(",")
                ));
            }
        }
    }
    }
    println!("{{\"loop\": [\n{}\n]}}", rows.join(",\n"));
}
