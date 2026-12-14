//! Numbers for the physics paper, from the real model. Prints JSON.
#![allow(clippy::all, clippy::pedantic, missing_docs)]
use std::fmt::Write as _;
use std::time::Duration;

use orqwa_domain::bike::{Bike, BikeKind, RidingPosition};
use orqwa_domain::telemetry::{SimulationParameters, Telemetry, TrainerControl};
use orqwa_domain::units::*;
use orqwa_physics::*;
use orqwa_session::calibration::{Calibration, CalibrationStep};

const G: f64 = 9.81;

fn steady_speed(setup: &RiderSetup, power: f64, grade: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 40.0);
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if setup.power_to_hold(MetersPerSecond(mid), GradePercent(grade)).0 < power { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

fn bike(kind: BikeKind, mass: f64, position: RidingPosition) -> Bike {
    Bike { kind, mass: Kilograms(mass), position, ..Bike::default() }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 }
    fn normal(&mut self) -> f64 { let (a, b) = (self.next().max(1e-12), self.next()); (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos() }
}

/// FTMS trainer brake model: force at flywheel speed v for parameters p and trainer mass m_t.
fn ftms_force(p: &SimulationParameters, m_t: f64, v: f64) -> f64 {
    m_t * G * (p.grade.0 / 100.0 + p.crr) + p.cw.0 * (v + p.wind_speed.0).powi(2)
}

/// The parameters as FTMS carries them to the trainer: grade in steps of 0.01 %, Crr of 0.0001 and
/// Cw of 0.01 kg/m, wind of 0.001 m/s (`orqwa_devices::ftms::encode_control`).
fn ftms_carried(p: &SimulationParameters) -> SimulationParameters {
    let step = |x: f64, s: f64| (x / s).round() * s;
    SimulationParameters {
        grade: GradePercent(step(p.grade.0, 0.01)),
        wind_speed: MetersPerSecond(step(p.wind_speed.0, 0.001)),
        crr: step(p.crr, 0.0001),
        cw: KilogramsPerMeter(step(p.cw.0, 0.01)),
    }
}

fn main() {
    let rider = Kilograms(75.0);
    let mut out = String::from("{\n");

    // A. speed vs power by position (road bike, flat)
    out += "\"speed_power\": {\"power\": [";
    let powers: Vec<f64> = (5..=60).map(|p| p as f64 * 10.0).collect();
    out += &powers.iter().map(|p| format!("{p}")).collect::<Vec<_>>().join(",");
    out += "]";
    for (name, pos) in [("tops", RidingPosition::Tops), ("hoods", RidingPosition::Hoods), ("drops", RidingPosition::Drops), ("aero", RidingPosition::Aero)] {
        let s = RiderSetup::on_bike(rider, &bike(BikeKind::Road, 8.0, pos));
        let v: Vec<String> = powers.iter().map(|&p| format!("{:.3}", steady_speed(&s, p, 0.0) * 3.6)).collect();
        write!(out, ",\"{name}\": [{}]", v.join(",")).unwrap();
    }
    out += "},\n";

    // B. speed vs grade at 250 W, modes
    let modes: Vec<(&str, RiderSetup)> = vec![
        ("default", RiderSetup::default()),
        ("drops", RiderSetup::on_bike(rider, &bike(BikeKind::Road, 8.0, RidingPosition::Drops))),
        ("tt_aero", RiderSetup::on_bike(rider, &bike(BikeKind::TimeTrial, 9.0, RidingPosition::Aero))),
        ("gravel", RiderSetup::on_bike(rider, &bike(BikeKind::Gravel, 9.5, RidingPosition::Hoods))),
        ("mtb", RiderSetup::on_bike(rider, &bike(BikeKind::Mountain, 12.5, RidingPosition::Tops))),
    ];
    let grades: Vec<f64> = (-12..=30).map(|g| g as f64 * 0.5).collect();
    out += "\"speed_grade\": {\"grade\": [";
    out += &grades.iter().map(|g| format!("{g}")).collect::<Vec<_>>().join(",");
    out += "]";
    for (name, s) in &modes {
        let v: Vec<String> = grades.iter().map(|&g| format!("{:.3}", steady_speed(s, 250.0, g) * 3.6)).collect();
        write!(out, ",\"{name}\": [{}]", v.join(",")).unwrap();
    }
    out += "},\n";
    // mode parameters
    out += "\"modes\": [";
    out += &modes.iter().map(|(n, s)| format!("{{\"name\":\"{n}\",\"mass\":{},\"cda\":{},\"crr\":{},\"inertial\":{:.3},\"flat250\":{:.2},\"climb250\":{:.2},\"flat200\":{:.2},\"desc\":{:.2}}}", s.mass.0, s.cda.0, s.crr, s.inertial_mass().0, steady_speed(s,250.0,0.0)*3.6, steady_speed(s,250.0,8.0)*3.6, steady_speed(s,200.0,0.0)*3.6, steady_speed(s,100.0,-6.0)*3.6)).collect::<Vec<_>>().join(",");
    out += "],\n";

    // C. power breakdown
    let d = RiderSetup::default();
    out += "\"breakdown\": [";
    let mut rows = vec![];
    for (label, kmh, grade) in [("flat 36 km/h", 36.0, 0.0), ("2% at 28 km/h", 28.0, 2.0), ("6% at 15 km/h", 15.0, 6.0), ("10% at 10 km/h", 10.0, 10.0)] {
        let v = kmh / 3.6; let th = (grade / 100.0f64).atan();
        let grav = d.mass.0 * G * th.sin() * v;
        let roll = d.mass.0 * G * d.crr * th.cos() * v;
        let air = 0.5 * d.air_density.0 * d.cda.0 * v * v * v;
        let bear = (91.0 + 8.7 * v) * 1e-3 * v;
        let total = d.power_to_hold(MetersPerSecond(v), GradePercent(grade)).0;
        rows.push(format!("{{\"label\":\"{label}\",\"gravity\":{grav:.2},\"rolling\":{roll:.2},\"air\":{air:.2},\"bearings\":{bear:.3},\"drivetrain\":{:.2},\"total\":{total:.2}}}", total - grav - roll - air - bear));
    }
    out += &rows.join(","); out += "],\n";

    // D. gear table on a calibrated Zwift Cog trainer (42 x 18)
    let gb = Bike::default();
    let rollout = trainer_rollout(42, 18);
    let gears = VirtualGears::new(&gb, rollout);
    let road_setup = RiderSetup::on_bike(rider, &gb);
    let mut grows = vec![];
    for n in 0..gears.count() {
        let t = gears.teeth(n);
        let dev = gears.development(n).0;
        let r = dev / rollout.0;
        // smallest grade (0.5% steps) where the trainer is limited
        let lim = (0..=60).map(|g| g as f64 * 0.5).find(|&g| gears.limited_in(road_setup.simulation_parameters(GradePercent(g)), n, 1.0));
        let flat = gears.limited_in(road_setup.simulation_parameters(GradePercent(0.0)), n, 1.0);
        grows.push(format!("{{\"n\":{},\"ring\":{},\"cog\":{},\"ratio\":{:.4},\"dev\":{dev:.3},\"kmh90\":{:.2},\"r\":{r:.4},\"limit_grade\":{},\"flat_limited\":{flat}}}", n + 1, t.chainring, t.cog, gears.ratio(n), dev * 90.0 / 60.0 * 3.6, lim.map_or("null".into(), |g| format!("{g}"))));
    }
    write!(out, "\"rollout\": {:.4},\n\"gears\": [{}],\n", rollout.0, grows.join(",")).unwrap();

    // E. force vs flywheel speed: road-equivalent vs trainer (exact mapping, capped) vs naive grade×r
    let grade = 4.0;
    let road = road_setup.simulation_parameters(GradePercent(grade));
    let th = (grade / 100.0f64).atan();
    let m = road_setup.mass.0;
    out += "\"force\": {\"v\": [";
    let vs: Vec<f64> = (1..=60).map(|i| i as f64 * 0.25).collect();
    out += &vs.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(",");
    out += "]";
    for n in [0usize, 11, 17, 23] {
        let r = gears.development(n).0 / rollout.0;
        let mapped = gears.in_gear(road, n, 1.0);
        let road_eq: Vec<String> = vs.iter().map(|&v| { let u = r * v; format!("{:.3}", r * (m * G * (th.sin() + road.crr * th.cos()) + road.cw.0 * u * u)) }).collect();
        let trainer: Vec<String> = vs.iter().map(|&v| format!("{:.3}", ftms_force(&mapped, m, v))).collect();
        let naive_p = SimulationParameters { grade: GradePercent(grade * r), ..road };
        let naive: Vec<String> = vs.iter().map(|&v| format!("{:.3}", ftms_force(&naive_p, m, v))).collect();
        write!(out, ",\"g{}\": {{\"r\":{r:.4},\"road\":[{}],\"trainer\":[{}],\"naive\":[{}],\"limited\":{}}}", n + 1, road_eq.join(","), trainer.join(","), naive.join(","), gears.limited_in(road, n, 1.0)).unwrap();
    }
    out += "},\n";
    // max relative error of the exact mapping across gears/grades/speeds (uncapped region)
    let mut max_err: f64 = 0.0; let mut checked = 0;
    for n in 0..gears.count() { for gi in -10..=20 { let g = gi as f64; let rd = road_setup.simulation_parameters(GradePercent(g)); if gears.limited_in(rd, n, 1.0) { continue; } let r = gears.development(n).0/rollout.0; let p = gears.in_gear(rd, n, 1.0); let t=(g/100.0f64).atan(); for &v in &vs { let u=r*v; let want = r*(m*G*(t.sin()+rd.crr*t.cos()) + rd.cw.0*u*u); let got = ftms_force(&p, m, v); if want.abs()>1.0 { max_err = max_err.max(((got-want)/want).abs()); checked+=1; } } } }
    write!(out, "\"mapping_check\": {{\"max_rel_err\": {max_err:e}, \"points\": {checked}}},\n").unwrap();

    // F. limit map
    let lgrades: Vec<f64> = (-4..=20).map(|g| g as f64).collect();
    out += "\"limit_map\": {\"grades\": [";
    out += &lgrades.iter().map(|g| format!("{g}")).collect::<Vec<_>>().join(",");
    out += "], \"rows\": [";
    out += &(0..gears.count()).map(|n| format!("[{}]", lgrades.iter().map(|&g| if gears.limited_in(road_setup.simulation_parameters(GradePercent(g)), n, 1.0) {"1"} else {"0"}).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(",");
    out += "]},\n";

    // G. rollout mismatch
    out += "\"mismatch\": [";
    let truth = trainer_rollout(42, 18).0;
    out += &[(50u8, 14u8), (50, 15), (53, 14), (50, 17), (42, 18), (42, 21), (34, 28)].iter().map(|&(a, b)| { let ra = trainer_rollout(a, b).0; format!("{{\"assumed\":\"{a} × {b}\",\"rollout\":{ra:.3},\"climb\":{:.3},\"wind\":{:.3}}}", truth / ra, (truth / ra).powi(3)) }).collect::<Vec<_>>().join(",");
    out += "],\n";

    // H. acceleration with/without wheel inertia
    let mut no_inertia = RiderSetup::default(); no_inertia.wheel_inertia = KilogramSquareMeters(0.0);
    let mut acc = vec![];
    for (name, s) in [("with", RiderSetup::default()), ("without", no_inertia)] {
        let mut mo = Motion::moving_at(MetersPerSecond(20.0 / 3.6));
        let mut t = 0.0; let mut trace = vec![];
        while mo.speed().0 < 45.0 / 3.6 && t < 60.0 { mo.step(&s, Watts(600.0), GradePercent(0.0), MetersPerSecond(0.0), Duration::from_millis(50)); t += 0.05; if (t*20.0f64).round() as i64 % 10 == 0 { trace.push(format!("[{t:.2},{:.3}]", mo.speed().0*3.6)); } }
        acc.push(format!("\"{name}\":{{\"t\":{t:.2},\"trace\":[{}]}}", trace.join(",")));
    }
    write!(out, "\"accel\": {{{}, \"inertial_extra\": {:.3}}},\n", acc.join(","), RiderSetup::default().inertial_mass().0 - 83.0).unwrap();

    // I. calibration Monte Carlo through the real Calibration
    let setup = RiderSetup::default();
    let true_mass = 75.0;
    let mut mc = vec![];
    for &(sig_s, sig_p) in &[(0.002, 0.01), (0.005, 0.02), (0.01, 0.03), (0.02, 0.05), (0.03, 0.08)] {
        let mut rollouts = vec![]; let mut masses = vec![]; let mut fails = 0;
        for trial in 0..200u64 {
            let mut rng = Rng(0x9E3779B97F4A7C15 ^ (trial * 7919 + (sig_s * 1e5) as u64));
            let mut cal = Calibration::new(setup);
            let mut cad = 85.0;
            for _tick in 0..2000 {
                let Some(TrainerControl::Simulation(p)) = cal.control() else { break };
                cad += 0.5 * rng.normal() - 0.05 * (cad - 85.0);
                let v = truth * cad / 60.0;
                let speed = (v * (1.0 + sig_s * rng.normal()) * 360.0).round() / 360.0; // 0.01 km/h
                // The trainer brakes by the parameters as FTMS carried them.
                let power = ftms_force(&ftms_carried(&p), true_mass, v) * v * (1.0 + sig_p * rng.normal());
                cal.on_telemetry(&Telemetry { power: Some(Watts(power)), cadence: Some(Rpm(cad.round())), speed: Some(MetersPerSecond(speed)), heart_rate: None });
                cal.advance(Duration::from_millis(250));
            }
            match cal.step() { CalibrationStep::Done(c) => { rollouts.push(c.rollout.0); if let Some(m) = c.mass { masses.push(m.0) } } _ => fails += 1 }
        }
        let err = |xs: &[f64], t: f64| { let mut e: Vec<f64> = xs.iter().map(|x| (x - t).abs() / t * 100.0).collect(); e.sort_by(f64::total_cmp); if e.is_empty() { (0.0, 0.0) } else { (e.iter().sum::<f64>() / e.len() as f64, e[(e.len() as f64 * 0.95) as usize - 1]) } };
        let (rm, r95) = err(&rollouts, truth); let (mm, m95) = err(&masses, true_mass);
        mc.push(format!("{{\"speed_noise\":{sig_s},\"power_noise\":{sig_p},\"done\":{},\"failed\":{fails},\"rollout_mean_err\":{rm:.3},\"rollout_p95\":{r95:.3},\"mass_mean_err\":{mm:.3},\"mass_p95\":{m95:.3}}}", rollouts.len()));
    }
    write!(out, "\"calibration\": [{}],\n", mc.join(",")).unwrap();
    // The mass worked out from the parameters before FTMS rounded them, as before R400, at 85 rpm:
    // what a trainer braking for 75 kg by the rounded ones would have been taken for.
    {
        let climb = setup.simulation_parameters(GradePercent(2.0));
        let carried = ftms_carried(&climb);
        let v = truth * 85.0 / 60.0;
        let power = ftms_force(&carried, true_mass, v) * v;
        let unrounded = (power / v - climb.cw.0 * v * v) / (G * (climb.grade.0 / 100.0 + climb.crr));
        let rounded = (power / v - carried.cw.0 * v * v) / (G * (carried.grade.0 / 100.0 + carried.crr));
        write!(out, "\"mass_rounding\": {{\"cw\":{:.4},\"cw_carried\":{:.2},\"crr\":{:.5},\"crr_carried\":{:.4},\"speed\":{v:.3},\"unrounded\":{unrounded:.3},\"rounded\":{rounded:.3}}},\n", climb.cw.0, carried.cw.0, climb.crr, carried.crr).unwrap();
    }
    // J. power mode vs gear mode in steady riding, with the trainer reporting hub or crank power
    let mut cons = vec![];
    for &n in &[0usize, 5, 9, 13, 17, 21, 23] {
        for &g in &[0.0f64, 6.0] {
            let u = gears.development(n).0 * 90.0 / 60.0;
            let th = (g / 100.0f64).atan();
            let force = road_setup.mass.0 * G * (th.sin() + road_setup.crr * th.cos()) + 0.5 * 1.225 * road_setup.cda.0 * u * u + (91.0 + 8.7 * u) * 1e-3;
            let hub = force * u;
            let v_hub = steady_speed(&road_setup, hub, g);
            let v_crank = steady_speed(&road_setup, hub / road_setup.drivetrain_efficiency, g);
            let t = gears.teeth(n);
            cons.push(format!("{{\"gear\":{},\"teeth\":\"{} × {}\",\"grade\":{g},\"gear_kmh\":{:.3},\"hub_w\":{hub:.1},\"power_kmh_hub\":{:.3},\"power_kmh_crank\":{:.3}}}", n + 1, t.chainring, t.cog, u * 3.6, v_hub * 3.6, v_crank * 3.6));
        }
    }
    write!(out, "\"consistency\": [{}],\n", cons.join(",")).unwrap();

    // K. a shift from 34 × 15 to 50 × 15 at 90 rpm on the flat, both modes
    let from = 11usize; // 34 x 15 is gear 12
    let to = (0..gears.count()).find(|&n| gears.teeth(n).chainring == 50 && gears.teeth(n).cog == 15).unwrap();
    let flywheel = rollout.0 * 90.0 / 60.0;
    let start_u = gears.development(from).0 * 90.0 / 60.0;
    let mut pm = Motion::moving_at(MetersPerSecond(start_u));
    let mut gv = start_u;
    let mut tr = vec![];
    for i in 0..=400 {
        let t = i as f64 * 0.05;
        let n = if t < 2.0 { from } else { to };
        let p = ftms_force(&gears.in_gear(road_setup.simulation_parameters(GradePercent(0.0)), n, 1.0), road_setup.mass.0, flywheel) * flywheel / road_setup.drivetrain_efficiency;
        let target = gears.development(n).0 * 90.0 / 60.0;
        if i % 4 == 0 { tr.push(format!("[{t:.2},{:.3},{:.3},{:.3},{p:.1}]", pm.speed().0 * 3.6, gv * 3.6, target * 3.6)); }
        pm.step(&road_setup, Watts(p), GradePercent(0.0), MetersPerSecond(0.0), Duration::from_millis(50));
        let mut coast = Motion::moving_at(MetersPerSecond(gv));
        coast.step(&road_setup, Watts(0.0), GradePercent(0.0), MetersPerSecond(0.0), Duration::from_millis(50));
        gv = target.min(gv + 2.0 * 0.05).max(coast.speed().0);
    }
    write!(out, "\"shift\": {{\"from\":\"34 × 15\",\"to\":\"50 × 15\",\"trace\":[{}]}},\n", tr.join(",")).unwrap();
    write!(out, "\"bearing_w_36\": {:.3}, \"cw\": {:.4}\n}}\n", (91.0 + 8.7 * 10.0) * 1e-3 * 10.0, 0.5 * 1.225 * 0.32).unwrap();
    print!("{out}");
}
