//! Cycling physics for ORQWA (R13–R15): how fast the virtual rider moves for a given power,
//! and which gradient the trainer should simulate.
//!
//! Forces on the rider (Martin et al. 1998, without air density's change with altitude):
//! `P·η / v = m·g·sin θ + m·g·Crr·cos θ + ½·ρ·CdA·v_air² + F_bearings(v) + (m + I/r²)·a`,
//! `I` the wheels' moment of inertia and `r` their radius.

use std::time::Duration;

use orqwa_domain::profile::RidingPosition;
use orqwa_domain::telemetry::SimulationParameters;
use orqwa_domain::units::{
    GradePercent, KilogramSquareMeters, Kilograms, KilogramsPerCubicMeter, KilogramsPerMeter,
    Meters, MetersPerSecond, Percent, SquareMeters, Watts,
};

const GRAVITY: f64 = 9.81;
/// Longest integration step; larger time steps are split for stability.
const MAX_STEP: Duration = Duration::from_millis(50);
/// Below this speed the drive force is computed as if moving at it, so `P / v` stays finite
/// when starting from standstill. Kept low so any pedalling still climbs very steep ramps
/// (or terrain-model artefacts) slowly instead of stalling.
const MIN_DRIVE_SPEED: f64 = 0.1;

/// Local group assistance, applied to virtual motion and slope simulation, never measured power.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupEffect {
    drag_share: f64,
    grade_offset: GradePercent,
}

impl Default for GroupEffect {
    fn default() -> Self {
        Self {
            drag_share: 1.0,
            grade_offset: GradePercent(0.0),
        }
    }
}

impl GroupEffect {
    /// Keep-together spring: 2 gradient percentage points at a 50 m gap. Relative speed
    /// can reduce the restoring force to zero, never reverse it or increase its magnitude.
    /// The caller removes its position dead zone and fades stale sources.
    #[must_use]
    pub fn band(gap: Meters, relative_speed: MetersPerSecond) -> GradePercent {
        const STIFFNESS: f64 = 2.0 / 50.0;
        if !gap.0.is_finite() || !relative_speed.0.is_finite() {
            return GradePercent(0.0);
        }
        let frequency = (GRAVITY * STIFFNESS / 100.0).sqrt();
        let damping = 2.0 * frequency * 100.0 / GRAVITY;
        let restoring = -STIFFNESS * gap.0;
        let offset =
            (restoring + damping * relative_speed.0).clamp(restoring.min(0.0), restoring.max(0.0));
        GradePercent(offset.clamp(-2.0, 2.0))
    }

    /// Limits aerodynamic shelter to 30% and the keep-together gradient to ±2 percentage points.
    /// Non-finite inputs disable assistance rather than entering the integrator or trainer.
    #[must_use]
    pub fn new(drag_share: f64, grade_offset: GradePercent) -> Self {
        if !drag_share.is_finite() || !grade_offset.0.is_finite() {
            return Self::default();
        }
        Self {
            drag_share: drag_share.clamp(0.7, 1.0),
            grade_offset: GradePercent(grade_offset.0.clamp(-2.0, 2.0)),
        }
    }

    /// The rider's setup with aerodynamic shelter, retaining mass and all other parameters.
    #[must_use]
    pub fn setup(self, setup: RiderSetup) -> RiderSetup {
        RiderSetup {
            cda: SquareMeters(setup.cda.0 * self.drag_share),
            ..setup
        }
    }

    /// The effective gradient for virtual motion, before personal trainer difficulty.
    #[must_use]
    pub fn grade(self, grade: GradePercent) -> GradePercent {
        GradePercent(grade.0 + self.grade_offset.0)
    }

    /// Share of aerodynamic drag remaining after shelter.
    #[must_use]
    pub fn drag_share(self) -> f64 {
        self.drag_share
    }

    /// Keep-together gradient offset, in percentage points.
    #[must_use]
    pub fn grade_offset(self) -> GradePercent {
        self.grade_offset
    }
}

/// Rider, bike and environment parameters (R13).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiderSetup {
    /// Rider plus bike.
    pub mass: Kilograms,
    /// Drag area.
    pub cda: SquareMeters,
    /// Coefficient of rolling resistance.
    pub crr: f64,
    /// Share of pedal power reaching the wheel (0–1).
    pub drivetrain_efficiency: f64,
    /// Air density.
    pub air_density: KilogramsPerCubicMeter,
    /// The wheels' rolling circumference.
    pub wheel_circumference: Meters,
    /// Both wheels' moment of inertia about their axles: speeding up spins them up too, as if
    /// the rider weighed `I / r²` more.
    pub wheel_inertia: KilogramSquareMeters,
}

impl Default for RiderSetup {
    /// A 75 kg rider on an 8 kg road bike on the hoods, good tarmac, sea level at 15 °C.
    fn default() -> Self {
        Self {
            mass: Kilograms(83.0),
            cda: SquareMeters(0.32),
            crr: 0.004,
            drivetrain_efficiency: 0.975,
            air_density: KilogramsPerCubicMeter(1.225),
            wheel_circumference: WHEEL_CIRCUMFERENCE,
            // A pair of road wheels, as Martin et al. (1998) measured.
            wheel_inertia: KilogramSquareMeters(0.14),
        }
    }
}

impl RiderSetup {
    /// The default setup with the drag of a riding position (R373).
    #[must_use]
    pub fn in_position(mass: Kilograms, position: RidingPosition) -> Self {
        Self {
            mass,
            cda: drag_area(position),
            ..Self::default()
        }
    }

    /// What accelerating takes: the mass, and the wheels' inertia as mass at their rim.
    #[must_use]
    pub fn inertial_mass(&self) -> Kilograms {
        let radius = self.wheel_circumference.0 / std::f64::consts::TAU;
        Kilograms(self.mass.0 + self.wheel_inertia.0 / (radius * radius).max(1e-6))
    }

    /// The pedal power that holds `speed` steady on `grade`, without wind.
    #[must_use]
    pub fn power_to_hold(&self, speed: MetersPerSecond, grade: GradePercent) -> Watts {
        let theta = (grade.0 / 100.0).atan();
        let v = speed.0.max(0.0);
        let force = self.mass.0 * GRAVITY * (theta.sin() + self.crr * theta.cos())
            + 0.5 * self.air_density.0 * self.cda.0 * v * v
            + bearing_friction(v);
        Watts((force * v / self.drivetrain_efficiency).max(0.0))
    }

    /// Parameters for the trainer's slope simulation at a gradient.
    #[must_use]
    pub fn simulation_parameters(&self, grade: GradePercent) -> SimulationParameters {
        SimulationParameters {
            grade,
            wind_speed: MetersPerSecond(0.0),
            crr: self.crr,
            cw: KilogramsPerMeter(0.5 * self.air_density.0 * self.cda.0),
        }
    }
}

/// A rider's drag area in a riding position (R373). The hoods keep the 0.32 m² always
/// used, so speeds stay as they were for riders who choose nothing; the others follow the
/// ratios published field and wind-tunnel figures show between the positions (tops about 15 %
/// more than the hoods, drops about 7 % and aero bars about 19 % less). Real riders vary more
/// than that between each other, so these are typical, not exact.
#[must_use]
pub fn drag_area(position: RidingPosition) -> SquareMeters {
    SquareMeters(match position {
        RidingPosition::Tops => 0.37,
        RidingPosition::Hoods => 0.32,
        RidingPosition::Drops => 0.30,
        RidingPosition::Aero => 0.26,
    })
}

/// The wheel bearings' friction at speed `v` in newtons, as Martin et al. (1998) measured:
/// `(91 + 8.7·v)·10⁻³`, a watt or two at riding speeds.
fn bearing_friction(v: f64) -> f64 {
    (91.0 + 8.7 * v) * 1e-3
}

/// How descents are handled (R15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DescentMode {
    /// Gravity accelerates the rider and the trainer goes light.
    #[default]
    Coast,
    /// Descents are treated as flat: no free speed, the rider keeps pedalling.
    Flat,
}

impl DescentMode {
    /// The gradient to use for both physics and trainer under this mode.
    #[must_use]
    pub fn apply(self, grade: GradePercent) -> GradePercent {
        match self {
            Self::Coast => grade,
            Self::Flat => GradePercent(grade.0.max(0.0)),
        }
    }
}

/// The gradient the trainer should simulate: the road gradient scaled by the trainer
/// difficulty (R14). Virtual speed always uses the unscaled road gradient.
#[must_use]
pub fn trainer_grade(road: GradePercent, difficulty: Percent) -> GradePercent {
    GradePercent(road.0 * difficulty.0.clamp(0.0, 100.0) / 100.0)
}

/// Number of virtual gears (R9, ADR 0003).
pub const GEARS: usize = 24;
/// The easiest and hardest virtual gear, as chainring over cog: a mountain-bike low to a road
/// sprint gear. The gears between step by the same factor (about 9 %).
const LOWEST_RATIO: f64 = 0.75;
const HIGHEST_RATIO: f64 = 5.5;
/// The largest rolling resistance and wind coefficient FTMS slope simulation can carry.
const MAX_CRR: f64 = 0.0255;
const MAX_CW: f64 = 2.55;

/// The wheel virtual speed rolls on (700×25c), until a bike sets its own.
pub const WHEEL_CIRCUMFERENCE: Meters = Meters(2.105);

/// Road parameters as a trainer must get them to brake `ratio` times the road's force at
/// `1 / ratio` of the road's speed, for a rider `mass_scale` times as heavy as the rider the
/// trainer brakes for.
///
/// FTMS trainers brake `m·g·(grade + Crr) + Cw·(v + wind)²` at their own speed `v`, `m` being a
/// mass of their own; the road takes `m·g·(sin θ + Crr·cos θ) + Cw·(v + wind)²`. Matching the two
/// term by term makes them equal at every speed: grade `ratio·s·sin θ`, Crr `ratio·s·Crr·cos θ`,
/// Cw `ratio³·Cw` and wind `wind / ratio`, where `s` is `mass_scale`. FTMS caps Crr and Cw; past
/// those caps the trainer brakes less than the road would.
#[must_use]
pub fn trainer_parameters(
    road: SimulationParameters,
    ratio: f64,
    mass_scale: f64,
) -> SimulationParameters {
    let theta = (road.grade.0 / 100.0).atan();
    let force = ratio * mass_scale;
    SimulationParameters {
        grade: GradePercent(100.0 * force * theta.sin()),
        wind_speed: MetersPerSecond(road.wind_speed.0 / ratio),
        crr: (road.crr * force * theta.cos()).min(MAX_CRR),
        cw: KilogramsPerMeter((road.cw.0 * ratio.powi(3)).min(MAX_CW)),
    }
}

/// Virtual gears on a single cog (R9, ADR 0003). In slope simulation the trainer brakes its
/// flywheel, turning at the speed of the real gear, as the road would at that speed. In a
/// virtual gear `r` times as long, the same cadence means `r` times the speed, so the trainer
/// must brake the road's force at that speed, times `r` for the leverage
/// ([`trainer_parameters`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualGears {
    real_ratio: f64,
}

impl VirtualGears {
    /// Gears for a bike with a `chainring` on a trainer with a `cog`.
    #[must_use]
    pub fn new(chainring: u8, cog: u8) -> Self {
        Self {
            real_ratio: f64::from(chainring.max(1)) / f64::from(cog.max(1)),
        }
    }

    /// Gears on a trainer that rolls `rollout` per crank turn, as calibrating it measured
    /// (R374). That rollout is the real gear times the wheel the trainer assumes, so neither
    /// needs to be known.
    #[must_use]
    pub fn calibrated(rollout: Meters) -> Self {
        Self {
            real_ratio: rollout.0.max(0.1) / WHEEL_CIRCUMFERENCE.0,
        }
    }

    /// The real gear, as chainring over cog on the virtual wheel.
    #[must_use]
    pub fn real_ratio(&self) -> f64 {
        self.real_ratio
    }

    /// The gear (index from 0) closest to the real one: where a ride starts, as it feels on the
    /// bike.
    #[must_use]
    pub fn neutral(&self) -> usize {
        (0..GEARS)
            .min_by(|&a, &b| {
                let off = |gear: usize| (self.ratio(gear) / self.real_ratio).ln().abs();
                off(a).total_cmp(&off(b))
            })
            .unwrap_or(0)
    }

    /// The ratio of `gear` (index from 0, clamped), as chainring over cog.
    #[must_use]
    pub fn ratio(&self, gear: usize) -> f64 {
        let steps = u32::try_from(GEARS - 1).map_or(1.0, f64::from);
        let index = u32::try_from(gear.min(GEARS - 1)).map_or(0.0, f64::from);
        LOWEST_RATIO * (HIGHEST_RATIO / LOWEST_RATIO).powf(index / steps)
    }

    /// The road as the trainer must simulate it in `gear`, for a rider `mass_scale` times as
    /// heavy as the trainer assumes, for the rider to feel that gear.
    #[must_use]
    pub fn in_gear(
        &self,
        road: SimulationParameters,
        gear: usize,
        mass_scale: f64,
    ) -> SimulationParameters {
        trainer_parameters(road, self.ratio(gear) / self.real_ratio, mass_scale)
    }
}

/// Riders lean no further than this, however tight the bend (radians, 45°).
const MAX_LEAN: f64 = std::f64::consts::FRAC_PI_4;

/// How far a rider leans into a bend (R46): in a steady turn gravity and the centripetal force
/// balance when `tan φ = v²·κ / g`. `curvature` is 1 / radius, positive in bends to the right,
/// as is the result (radians, at most 45° either way).
#[must_use]
pub fn lean_angle(speed: MetersPerSecond, curvature: f64) -> f64 {
    (speed.0 * speed.0 * curvature / GRAVITY)
        .atan()
        .clamp(-MAX_LEAN, MAX_LEAN)
}

/// The virtual rider's motion along the road.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Motion {
    speed: MetersPerSecond,
}

impl Motion {
    /// A rider already rolling at `speed`, e.g. to simulate the rest of a ride from where it is.
    #[must_use]
    pub fn moving_at(speed: MetersPerSecond) -> Self {
        Self {
            speed: MetersPerSecond(speed.0.max(0.0)),
        }
    }

    /// Current speed.
    #[must_use]
    pub fn speed(&self) -> MetersPerSecond {
        self.speed
    }

    /// Advances by `dt` with constant `power`, `grade` and head `wind`; returns the distance
    /// covered.
    pub fn step(
        &mut self,
        setup: &RiderSetup,
        power: Watts,
        grade: GradePercent,
        wind: MetersPerSecond,
        dt: Duration,
    ) -> Meters {
        let theta = (grade.0 / 100.0).atan();
        let mass = setup.mass.0;
        let inertial = setup.inertial_mass().0;
        let gravity = mass * GRAVITY * theta.sin();
        let rolling = mass * GRAVITY * setup.crr * theta.cos();
        let drag_factor = 0.5 * setup.air_density.0 * setup.cda.0;
        let wheel_power = power.0.max(0.0) * setup.drivetrain_efficiency;

        let mut remaining = dt;
        let mut distance = 0.0;
        let mut v = self.speed.0;
        while !remaining.is_zero() {
            let step = remaining.min(MAX_STEP);
            remaining -= step;
            let h = step.as_secs_f64();

            let drive = wheel_power / v.max(MIN_DRIVE_SPEED);
            let air_speed = v + wind.0;
            let drag = drag_factor * air_speed * air_speed.abs();
            // Rolling resistance and the bearings only oppose motion; they cannot push a
            // stopped rider backwards.
            let friction = rolling + bearing_friction(v);
            let friction = if v > 0.0 || drive > friction + gravity {
                friction
            } else {
                0.0
            };
            let acceleration = (drive - gravity - friction - drag) / inertial;

            let next = (v + acceleration * h).max(0.0);
            distance += f64::midpoint(v, next) * h;
            v = next;
        }
        self.speed = MetersPerSecond(v);
        Meters(distance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_effect_is_bounded_and_neutral_is_identical_to_solo() {
        let setup = RiderSetup::default();
        assert_eq!(GroupEffect::default().setup(setup), setup);
        assert_eq!(
            GroupEffect::default().grade(GradePercent(8.0)),
            GradePercent(8.0)
        );
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                GroupEffect::new(invalid, GradePercent(0.0)),
                GroupEffect::default()
            );
            assert_eq!(
                GroupEffect::new(0.7, GradePercent(invalid)),
                GroupEffect::default()
            );
        }
        let limited = GroupEffect::new(-100.0, GradePercent(1000.0));
        assert_eq!(limited.drag_share(), 0.7);
        assert_eq!(limited.grade_offset(), GradePercent(2.0));
        assert_eq!(limited.setup(setup).mass, setup.mass);
    }

    #[test]
    fn group_band_settles_toward_the_reference_without_reversing_the_restoring_force() {
        let setup = RiderSetup::default();
        let speed = 10.0;
        let power = setup.power_to_hold(MetersPerSecond(speed), GradePercent(0.0));
        for step in [
            Duration::from_secs_f64(1.0 / 60.0),
            Duration::from_millis(200),
        ] {
            let mut motion = Motion::moving_at(MetersPerSecond(speed));
            let mut gap = 10.0;
            let mut seconds = 0.0;
            while seconds < 300.0 {
                let grade =
                    GroupEffect::band(Meters(gap), MetersPerSecond(motion.speed().0 - speed));
                assert!(
                    grade.0 * gap <= 0.0,
                    "the band only pulls toward the reference"
                );
                let covered = motion.step(&setup, power, grade, MetersPerSecond(0.0), step);
                let next = gap + speed * step.as_secs_f64() - covered.0;
                gap = next;
                seconds += step.as_secs_f64();
            }
            assert!(gap.abs() < 0.1, "band should settle: {gap}");
        }
        assert_eq!(GroupEffect::band(Meters(10.0), MetersPerSecond(2.0)).0, 0.0);
        assert_eq!(
            GroupEffect::band(Meters(f64::NAN), MetersPerSecond(0.0)),
            GradePercent(0.0)
        );
    }

    #[test]
    fn relative_speed_can_only_reduce_the_position_effect_to_zero() {
        for gap in [-1000.0, -100.0, -10.0, 0.0, 10.0, 100.0, 1000.0] {
            let stationary = GroupEffect::band(Meters(gap), MetersPerSecond(0.0)).0;
            for relative_speed in [-100.0, -10.0, -1.0, 0.0, 1.0, 10.0, 100.0] {
                let effect = GroupEffect::band(Meters(gap), MetersPerSecond(relative_speed)).0;
                assert!(
                    effect * gap <= 0.0,
                    "gap {gap}, relative speed {relative_speed}"
                );
                assert!(effect.abs() <= stationary.abs());
            }
        }
    }

    #[test]
    fn virtual_gears_step_evenly_from_low_to_high() {
        let gears = VirtualGears::new(50, 14);

        assert!((gears.ratio(0) - 0.75).abs() < 1e-9);
        assert!((gears.ratio(GEARS - 1) - 5.5).abs() < 1e-9);
        let step = gears.ratio(1) / gears.ratio(0);
        for gear in 1..GEARS {
            assert!((gears.ratio(gear) / gears.ratio(gear - 1) - step).abs() < 1e-9);
        }
        // 50/14 = 3.57: the gear nearest to it.
        let neutral = gears.neutral();
        assert!((gears.ratio(neutral) / (50.0 / 14.0)).ln().abs() < step.ln() / 2.0);
    }

    /// What an FTMS trainer brakes in slope simulation at flywheel speed `v`, braking for a
    /// rider of `mass`.
    fn trainer_force(p: SimulationParameters, mass: f64, v: f64) -> f64 {
        let air = v + p.wind_speed.0;
        mass * GRAVITY * (p.grade.0 / 100.0 + p.crr) + p.cw.0 * air * air.abs()
    }

    /// What the road takes from a rider of `mass` at speed `v`.
    fn road_force(p: SimulationParameters, mass: f64, v: f64) -> f64 {
        let theta = (p.grade.0 / 100.0).atan();
        let air = v + p.wind_speed.0;
        mass * GRAVITY * (theta.sin() + p.crr * theta.cos()) + p.cw.0 * air * air.abs()
    }

    #[test]
    fn a_virtual_gear_brakes_the_flywheel_as_the_road_would_in_that_gear() {
        let gears = VirtualGears::new(50, 14);
        let mut road = RiderSetup::default().simulation_parameters(GradePercent(12.0));
        road.wind_speed = MetersPerSecond(3.0);
        let mass = 83.0;
        for v in [2.0, 8.0] {
            for gear in [3, gears.neutral(), 16] {
                let r = gears.ratio(gear) / (50.0 / 14.0);

                let trainer = trainer_force(gears.in_gear(road, gear, 1.0), mass, v);

                // The road's force at the gear's speed, times its leverage.
                let expected = r * road_force(road, mass, r * v);
                assert!(
                    (trainer - expected).abs() < 1e-9,
                    "gear {gear} at {v} m/s: {trainer} vs {expected}"
                );
            }
        }
    }

    #[test]
    fn a_trainer_braking_for_another_weight_brakes_for_the_rider() {
        let road = RiderSetup {
            mass: Kilograms(98.0),
            ..RiderSetup::default()
        }
        .simulation_parameters(GradePercent(7.0));
        // The trainer brakes as if for 75 kg.
        let sent = trainer_parameters(road, 1.0, 98.0 / 75.0);

        let trainer = trainer_force(sent, 75.0, 5.0);

        let expected = road_force(road, 98.0, 5.0);
        assert!((trainer - expected).abs() < 1e-9, "{trainer} vs {expected}");
    }

    #[test]
    fn a_calibrated_trainer_rolls_its_measured_gear() {
        // 42 × 18 on the virtual wheel rolls 4.91 m a crank turn.
        let rollout = Meters(42.0 / 18.0 * WHEEL_CIRCUMFERENCE.0);

        let gears = VirtualGears::calibrated(rollout);

        assert!((gears.real_ratio() - 42.0 / 18.0).abs() < 1e-12);
        let neutral = gears.ratio(gears.neutral());
        assert!((neutral / (42.0 / 18.0)).ln().abs() < 0.05, "{neutral}");
    }

    #[test]
    fn the_hardest_gears_stay_within_what_ftms_can_send() {
        let gears = VirtualGears::new(34, 14);
        let road = RiderSetup::default().simulation_parameters(GradePercent(8.0));

        let hardest = gears.in_gear(road, GEARS - 1, 1.0);

        assert!(
            hardest.crr <= MAX_CRR && hardest.cw.0 <= MAX_CW,
            "{hardest:?}"
        );
        assert!(
            hardest.grade.0 > 8.0,
            "the grade itself is the trainer's to limit"
        );
    }

    /// Rides for two minutes at constant conditions and returns the settled speed in km/h.
    fn settled_kmh(power: f64, grade: f64) -> f64 {
        settled_kmh_in(&RiderSetup::default(), power, grade)
    }

    fn settled_kmh_in(setup: &RiderSetup, power: f64, grade: f64) -> f64 {
        let mut motion = Motion::default();
        for _ in 0..1200 {
            motion.step(
                setup,
                Watts(power),
                GradePercent(grade),
                MetersPerSecond(0.0),
                Duration::from_millis(100),
            );
        }
        motion.speed().as_kilometers_per_hour()
    }

    #[test]
    fn flat_road_speed_matches_power_calculators() {
        // 250 W, 83 kg, CdA 0.32: about 37 km/h.
        let speed = settled_kmh(250.0, 0.0);
        assert!((36.5..37.5).contains(&speed), "{speed} km/h");
    }

    #[test]
    fn the_hoods_ride_as_before_positions_existed() {
        let hoods = RiderSetup::in_position(Kilograms(83.0), RidingPosition::Hoods);
        assert_eq!(hoods, RiderSetup::default());
    }

    #[test]
    fn a_lower_position_is_faster_on_the_flat() {
        let kmh = |position| {
            settled_kmh_in(
                &RiderSetup::in_position(Kilograms(98.0), position),
                200.0,
                0.0,
            )
        };
        let [tops, hoods, drops, aero] = [
            RidingPosition::Tops,
            RidingPosition::Hoods,
            RidingPosition::Drops,
            RidingPosition::Aero,
        ]
        .map(kmh);
        assert!(tops < hoods && hoods < drops && drops < aero);
        // At 200 W and 98 kg the aero bars gain about 2.2 km/h over the hoods (33.6 → 35.8).
        assert!(
            (2.0..2.5).contains(&(aero - hoods)),
            "{hoods} → {aero} km/h"
        );
    }

    #[test]
    fn position_matters_little_on_a_steep_climb() {
        let kmh = |position| {
            settled_kmh_in(
                &RiderSetup::in_position(Kilograms(98.0), position),
                200.0,
                8.0,
            )
        };
        let gain = kmh(RidingPosition::Aero) - kmh(RidingPosition::Hoods);
        assert!((0.0..0.3).contains(&gain), "{gain} km/h");
    }

    #[test]
    fn holding_a_speed_takes_the_power_that_settles_at_it() {
        let setup = RiderSetup::default();
        for grade in [0.0, 5.0] {
            let speed = settled_kmh(250.0, grade) / 3.6;

            let power = setup.power_to_hold(MetersPerSecond(speed), GradePercent(grade));

            assert!((power.0 - 250.0).abs() < 0.5, "{grade} %: {power:?}");
        }
    }

    #[test]
    fn the_wheels_spin_up_as_if_the_rider_weighed_more() {
        let setup = RiderSetup::default();
        // 0.14 kg·m² at a 0.335 m radius: about 1.25 kg.
        let extra = setup.inertial_mass().0 - setup.mass.0;
        assert!((1.2..1.3).contains(&extra), "{extra} kg");
        let light = RiderSetup {
            wheel_inertia: KilogramSquareMeters(0.0),
            ..setup
        };
        let speed_after = |setup: &RiderSetup| {
            let mut motion = Motion::default();
            motion.step(
                setup,
                Watts(400.0),
                GradePercent(0.0),
                MetersPerSecond(0.0),
                Duration::from_secs(5),
            );
            motion.speed().0
        };
        assert!(speed_after(&setup) < speed_after(&light));
    }

    #[test]
    fn the_bearings_cost_a_watt_or_two() {
        let setup = RiderSetup::default();
        let v = 10.0;
        let without = (setup.mass.0 * GRAVITY * setup.crr + 0.5 * 1.225 * setup.cda.0 * v * v) * v
            / setup.drivetrain_efficiency;

        let with = setup.power_to_hold(MetersPerSecond(v), GradePercent(0.0)).0;

        // (91 + 87) mW·s/m at 10 m/s: 1.78 W at the wheel.
        assert!(((with - without) * setup.drivetrain_efficiency - 1.78).abs() < 1e-9);
    }

    #[test]
    fn climbing_is_slow() {
        // 250 W up 8 %: about 12.6 km/h.
        let speed = settled_kmh(250.0, 8.0);
        assert!((12.0..13.2).contains(&speed), "{speed} km/h");
    }

    #[test]
    fn coasting_downhill_builds_speed() {
        // No pedalling at −6 %: terminal speed about 55 km/h.
        let speed = settled_kmh(0.0, -6.0);
        assert!((53.0..57.0).contains(&speed), "{speed} km/h");
    }

    #[test]
    fn steep_ramps_are_slow_but_never_stall() {
        // 100 W up 40 %: a crawl, but still moving.
        let speed = settled_kmh(100.0, 40.0);
        assert!((0.5..3.0).contains(&speed), "{speed} km/h");
    }

    #[test]
    fn stopped_rider_without_power_stays_put() {
        let mut motion = Motion::default();
        let distance = motion.step(
            &RiderSetup::default(),
            Watts(0.0),
            GradePercent(0.0),
            MetersPerSecond(0.0),
            Duration::from_secs(5),
        );

        assert_eq!(distance, Meters(0.0));
        assert_eq!(motion.speed(), MetersPerSecond(0.0));
    }

    #[test]
    fn head_wind_slows_the_rider() {
        let still = settled_kmh(250.0, 0.0);
        let mut motion = Motion::default();
        for _ in 0..1200 {
            motion.step(
                &RiderSetup::default(),
                Watts(250.0),
                GradePercent(0.0),
                MetersPerSecond(5.0),
                Duration::from_millis(100),
            );
        }
        assert!(motion.speed().as_kilometers_per_hour() < still - 5.0);
    }

    #[test]
    fn flat_descent_mode_removes_negative_grades() {
        assert_eq!(
            DescentMode::Flat.apply(GradePercent(-7.0)),
            GradePercent(0.0)
        );
        assert_eq!(
            DescentMode::Flat.apply(GradePercent(4.0)),
            GradePercent(4.0)
        );
        assert_eq!(
            DescentMode::Coast.apply(GradePercent(-7.0)),
            GradePercent(-7.0)
        );
    }

    #[test]
    fn difficulty_scales_trainer_grade() {
        assert_eq!(
            trainer_grade(GradePercent(10.0), Percent(50.0)),
            GradePercent(5.0)
        );
        assert_eq!(
            trainer_grade(GradePercent(-4.0), Percent(100.0)),
            GradePercent(-4.0)
        );
        assert_eq!(
            trainer_grade(GradePercent(10.0), Percent(150.0)),
            GradePercent(10.0)
        );
    }

    #[test]
    fn simulation_parameters_use_the_rider_drag() {
        let parameters = RiderSetup::default().simulation_parameters(GradePercent(3.0));

        assert!((parameters.cw.0 - 0.196).abs() < 1e-9);
        assert_eq!(parameters.grade, GradePercent(3.0));
    }

    #[test]
    fn riders_lean_into_bends_as_balance_demands() {
        // 36 km/h through a bend of 50 m radius: tan φ = 100 / (9.81 · 50), about 11.5°.
        let fast = MetersPerSecond::from_kilometers_per_hour(36.0);
        let lean = lean_angle(fast, 1.0 / 50.0).to_degrees();
        assert!((lean - 11.5).abs() < 0.1, "{lean}°");
        // To the left the other way; on the straight or standing still upright.
        assert!((lean_angle(fast, -1.0 / 50.0).to_degrees() + lean).abs() < 1e-9);
        assert!(lean_angle(fast, 0.0).abs() < 1e-12);
        assert!(lean_angle(MetersPerSecond(0.0), 1.0 / 10.0).abs() < 1e-12);
        // Twice as fast leans much further, but never past 45°.
        assert!(lean_angle(MetersPerSecond(20.0), 1.0 / 50.0) > 2.0 * lean.to_radians());
        let hairpin = lean_angle(MetersPerSecond(20.0), 1.0 / 5.0).to_degrees();
        assert!((hairpin - 45.0).abs() < 1e-9, "{hairpin}°");
    }
}
