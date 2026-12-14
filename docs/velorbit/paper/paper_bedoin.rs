//! The Bédoin climb ridden by velo^orbit's own Ride at a constant power at the pedals, as a power
//! meter measures it (R400), per setup. Usage: paper_bedoin <route.gpx>
#![allow(clippy::all, clippy::pedantic, missing_docs)]
use std::time::Duration;

use orqwa_domain::bike::{Bike, BikeKind, RidingPosition};
use orqwa_domain::telemetry::Telemetry;
use orqwa_domain::units::*;
use orqwa_physics::*;
use orqwa_routes::Route;
use orqwa_session::{Ride, RideConfig};

const RIDER: f64 = 75.0;

fn road_bike_36_52() -> Bike {
    Bike {
        name: "Road 52/36 × 10–36".into(),
        kind: BikeKind::Road,
        mass: Kilograms(7.5),
        wheel_circumference: Meters(2.136), // 700×28c
        position: RidingPosition::Hoods,
        chainrings: vec![36, 52],
        cassette: vec![10, 11, 12, 13, 15, 17, 19, 21, 24, 28, 32, 36],
        ..Bike::default()
    }
}

/// Rides the whole route at `power`; returns (seconds, [(km, s) splits each km], speeds by km).
fn ride(route: &Route, setup: RiderSetup, gears: Option<VirtualGears>, power: f64) -> (f64, Vec<f64>) {
    let config = RideConfig { setup, gears, ..RideConfig::default() };
    let mut ride = Ride::new(route.clone(), config);
    let mut splits = Vec::new();
    let mut next_km = 1000.0;
    loop {
        // A power meter's power is the rider's at the pedals; the chain then takes its share.
        ride.on_power_meter(&Telemetry { power: Some(Watts(power)), cadence: Some(Rpm(85.0)), ..Telemetry::default() });
        ride.tick(Duration::from_millis(250));
        let s = ride.state();
        while s.distance.0 >= next_km {
            splits.push(s.elapsed.as_secs_f64());
            next_km += 1000.0;
        }
        if s.remaining.map_or(false, |r| r.0 <= 0.0) || s.elapsed.as_secs() > 6 * 3600 {
            return (s.elapsed.as_secs_f64(), splits);
        }
    }
}

fn steady(setup: &RiderSetup, power: f64, grade: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 40.0);
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if setup.power_to_hold(MetersPerSecond(mid), GradePercent(grade)).0 < power { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let path = std::env::args().nth(1).expect("route.gpx");
    let xml = std::fs::read_to_string(path).unwrap();
    let route = Route::from_gpx(&xml, None).await.unwrap();
    let length = route.length().0;
    let rider = Kilograms(RIDER);
    let rollout = trainer_rollout(42, 18);

    let default_bike = Bike::default();
    let real = road_bike_36_52();
    let at = |bike: &Bike, position: RidingPosition| Bike { position, ..bike.clone() };
    let setups: Vec<(&str, &str, Bike)> = vec![
        ("default", "Default (8 kg road bike, hoods, 25c)", default_bike.clone()),
        ("tops", "Position: tops", at(&default_bike, RidingPosition::Tops)),
        ("drops", "Position: drops", at(&default_bike, RidingPosition::Drops)),
        ("real", "Real bike: 7.5 kg, 52/36 × 10–36, 28c, hoods", real.clone()),
        ("real_tops", "Real bike, tops", at(&real, RidingPosition::Tops)),
    ];

    let mut out = String::from("{\n");
    out += &format!("\"length_m\": {length:.1},\n");
    // The profile as the ride sees it, every 100 m.
    let mut prof = Vec::new();
    let mut d = 0.0;
    while d <= length {
        prof.push(format!("[{:.0},{:.1}]", d, route.position(Meters(d)).elevation.0));
        d += 100.0;
    }
    out += &format!("\"profile\": [{}],\n", prof.join(","));
    out += "\"rides\": [\n";
    let mut rows = Vec::new();
    for power in [200.0, 250.0] {
        for (key, name, bike) in &setups {
            let setup = RiderSetup::on_bike(rider, bike);
            let gears = Some(VirtualGears::new(bike, rollout));
            let (t, splits) = ride(&route, setup, gears, power);
            rows.push(format!(
                "{{\"key\":\"{key}\",\"name\":\"{name}\",\"power\":{power},\"mass\":{:.1},\"cda\":{},\"crr\":{},\"wheel\":{},\"time_s\":{t:.1},\"avg_kmh\":{:.3},\"flat_kmh\":{:.2},\"splits\":[{}]}}",
                setup.mass.0, setup.cda.0, setup.crr, setup.wheel_circumference.0,
                length / t * 3.6, steady(&setup, power, 0.0) * 3.6,
                splits.iter().map(|s| format!("{s:.1}")).collect::<Vec<_>>().join(",")
            ));
        }
    }
    out += &rows.join(",\n");
    out += "\n],\n";

    // Sensitivity on the climb at 200 W around the real bike: what each error costs.
    let base = RiderSetup::on_bike(rider, &real);
    let g = Some(VirtualGears::new(&real, rollout));
    let (t0, _) = ride(&route, base, g, 200.0);
    let mut sens = Vec::new();
    for (name, setup, power) in [
        ("Rider and bike +1 kg", RiderSetup { mass: Kilograms(base.mass.0 + 1.0), ..base }, 200.0),
        ("Drag area +10 %", RiderSetup { cda: SquareMeters(base.cda.0 * 1.1), ..base }, 200.0),
        ("Rolling resistance +10 %", RiderSetup { crr: base.crr * 1.1, ..base }, 200.0),
        ("Measured power −2 %", base, 196.0),
    ] {
        let (t, _) = ride(&route, setup, g, power);
        let flat0 = steady(&base, 200.0, 0.0);
        let flat = steady(&setup, power, 0.0);
        sens.push(format!("{{\"name\":\"{name}\",\"climb_s\":{:.1},\"climb_pct\":{:.2},\"flat_pct\":{:.2}}}", t - t0, (t / t0 - 1.0) * 100.0, (flat / flat0 - 1.0) * 100.0));
    }
    out += &format!("\"base_time_s\": {t0:.1},\n\"sensitivity\": [{}],\n", sens.join(","));

    // Gears: both bikes' ranges, and the cadence the climb needs in the easiest gear.
    let gear_info = |bike: &Bike| {
        let gears = VirtualGears::new(bike, rollout);
        let n = gears.count();
        let devs: Vec<f64> = (0..n).map(|i| gears.development(i).0).collect();
        let steps: Vec<f64> = devs.windows(2).map(|w| (w[1] / w[0] - 1.0) * 100.0).collect();
        let mut sorted = steps.clone();
        sorted.sort_by(f64::total_cmp);
        let limited_flat = (0..n).filter(|&i| gears.limited_in(RiderSetup::on_bike(rider, bike).simulation_parameters(GradePercent(0.0)), i, 1.0)).count();
        format!(
            "{{\"gears\":{n},\"dev_min\":{:.3},\"dev_max\":{:.3},\"r_min\":{:.3},\"r_max\":{:.3},\"kmh90_min\":{:.1},\"kmh90_max\":{:.1},\"step_median\":{:.1},\"step_max\":{:.1},\"limited_flat\":{limited_flat},\"devs\":[{}]}}",
            devs[0], devs[n - 1], devs[0] / rollout.0, devs[n - 1] / rollout.0, devs[0] * 90.0 / 60.0 * 3.6, devs[n - 1] * 90.0 / 60.0 * 3.6,
            sorted[sorted.len() / 2], sorted[sorted.len() - 1],
            devs.iter().map(|d| format!("{d:.3}")).collect::<Vec<_>>().join(",")
        )
    };
    out += &format!("\"gear_default\": {},\n\"gear_real\": {},\n", gear_info(&default_bike), gear_info(&real));
    // Cadence needed in the easiest gear on steady grades at 200 W.
    let mut cad = Vec::new();
    for grade in [5.0, 7.5, 9.0, 10.5] {
        let vd = steady(&RiderSetup::on_bike(rider, &default_bike), 200.0, grade);
        let vr = steady(&base, 200.0, grade);
        let dd = VirtualGears::new(&default_bike, rollout).development(0).0;
        let dr = VirtualGears::new(&real, rollout).development(0).0;
        cad.push(format!("{{\"grade\":{grade},\"kmh_default\":{:.2},\"rpm_default\":{:.1},\"kmh_real\":{:.2},\"rpm_real\":{:.1}}}", vd * 3.6, vd / dd * 60.0, vr * 3.6, vr / dr * 60.0));
    }
    out += &format!("\"cadence\": [{}]\n}}\n", cad.join(","));
    print!("{out}");
}
