//! Calibrating a trainer (R374): a minute of steady pedalling measures what virtual gears and
//! slope simulation depend on but no trainer tells.
//!
//! - **Rollout**: how far the trainer's simulated wheel rolls per crank turn, from its speed
//!   and the cadence on the flat. It is the real gear (the Zwift Ride's chainring over the cog
//!   on the trainer) times the wheel the trainer assumes, so neither needs counting.
//! - **Mass**: FTMS sends no rider weight, so a trainer brakes climbs for a rider of its own.
//!   On a gentle climb, the power it measures at its speed tells which.
//!
//! Each is the median of its samples, taken only while the rider pedals; the time to settle
//! after each change of resistance is left out.

use std::time::Duration;

use orqwa_domain::telemetry::{SimulationParameters, Telemetry, TrainerControl};
use orqwa_domain::units::{GradePercent, Kilograms, Meters, MetersPerSecond};
use orqwa_physics::RiderSetup;

const GRAVITY: f64 = 9.81;
/// Below this cadence the rider is starting, stopping or coasting: the samples say nothing.
const MIN_CADENCE: f64 = 50.0;
/// Below this speed a trainer's speed reading is too coarse to divide by.
const MIN_SPEED: f64 = 1.5;
/// How long a trainer takes to settle after its resistance changes, and the rider with it.
const SETTLE: Duration = Duration::from_secs(10);
/// How long each measurement takes, counting only time pedalled.
const MEASURE: Duration = Duration::from_secs(20);
/// The climb that tells the trainer's mass: steep enough that gravity is most of the force,
/// gentle enough for a steady minute (about 190 W at 85 rpm on a 42 × 18 for 75 kg; a bigger gear
/// at a lower cadence takes as much).
const CLIMB: GradePercent = GradePercent(2.0);
/// Rollouts of real trainer gears lie well inside this (a 34 × 28 on a small wheel to a 53 × 11).
const ROLLOUTS: std::ops::RangeInclusive<f64> = 1.0..=12.0;
/// Masses a trainer may brake for; outside, it does not brake for a mass at all.
const MASSES: std::ops::RangeInclusive<f64> = 30.0..=250.0;
/// How long the trainer may roll without a cadence before the calibration gives up.
const CADENCE_PATIENCE: Duration = Duration::from_secs(20);
/// The most the middle 80 % of the rollout samples may spread, as a share of their median: more,
/// and the trainer's speed does not follow its flywheel (or the rider changed gear).
const MAX_SPREAD: f64 = 0.06;

/// What calibrating a trainer measured (R374).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrainerCalibration {
    /// How far the trainer's simulated wheel rolls per crank turn.
    pub rollout: Meters,
    /// The rider-plus-bike mass the trainer brakes climbs for; `None` if it brakes for none
    /// that the climb could tell.
    pub mass: Option<Kilograms>,
}

/// Where a calibration is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CalibrationStep {
    /// On the flat, measuring the rollout; `progress` from 0 to 1.
    Flat {
        /// How far through the step.
        progress: f64,
    },
    /// On a gentle climb, measuring the mass; `progress` from 0 to 1.
    Climb {
        /// How far through the step.
        progress: f64,
    },
    /// Finished.
    Done(TrainerCalibration),
    /// Finished without a result.
    Failed(CalibrationProblem),
}

/// Why a calibration gave no result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationProblem {
    /// The trainer reports no speed, so its rollout cannot be measured.
    NoSpeed,
    /// The rollout samples spread too far: the cadence or gear changed, or the trainer's speed
    /// does not follow its flywheel.
    Unsteady,
    /// The rollout came out beyond any real trainer gear.
    Implausible,
    /// The trainer rolls, but no cadence comes: neither from it nor from the rider's cadence
    /// source.
    NoCadence,
}

/// A calibration under way.
#[derive(Debug, Clone)]
pub struct Calibration {
    setup: RiderSetup,
    step: CalibrationStep,
    /// Time pedalled in the current step.
    pedalled: Duration,
    /// Whether the latest telemetry showed pedalling.
    pedalling: bool,
    /// Whether the telemetry carried a speed at all.
    speed_seen: bool,
    /// The latest of each measurement: trainers may split them across packets.
    latest: Telemetry,
    /// How long the trainer has rolled with no cadence at all.
    rolling_without_cadence: Duration,
    rollouts: Vec<f64>,
    masses: Vec<f64>,
    rollout: Option<Meters>,
}

impl Calibration {
    /// Starts calibrating for a rider and bike `setup`, whose drag the flat and the climb use.
    #[must_use]
    pub fn new(setup: RiderSetup) -> Self {
        Self {
            setup,
            step: CalibrationStep::Flat { progress: 0.0 },
            pedalled: Duration::ZERO,
            pedalling: false,
            speed_seen: false,
            latest: Telemetry::default(),
            rolling_without_cadence: Duration::ZERO,
            rollouts: Vec::new(),
            masses: Vec::new(),
            rollout: None,
        }
    }

    /// Where it is.
    #[must_use]
    pub fn step(&self) -> CalibrationStep {
        self.step
    }

    /// Whether the rider was pedalling at the latest telemetry; the steps wait while not.
    #[must_use]
    pub fn pedalling(&self) -> bool {
        self.pedalling
    }

    /// What the trainer should do now; `None` once finished.
    #[must_use]
    pub fn control(&self) -> Option<TrainerControl> {
        match self.step {
            CalibrationStep::Flat { .. } => {
                Some(TrainerControl::Simulation(self.road(GradePercent(0.0))))
            }
            CalibrationStep::Climb { .. } => Some(TrainerControl::Simulation(self.road(CLIMB))),
            CalibrationStep::Done(_) | CalibrationStep::Failed(_) => None,
        }
    }

    /// Takes the trainer's latest measurements.
    pub fn on_telemetry(&mut self, packet: &Telemetry) {
        self.latest.merge(packet);
        let telemetry = self.latest;
        self.speed_seen |= telemetry.speed.is_some();
        let sample = telemetry
            .cadence
            .zip(telemetry.speed)
            .filter(|(cadence, speed)| cadence.0 >= MIN_CADENCE && speed.0 >= MIN_SPEED);
        self.pedalling = sample.is_some()
            || (!self.speed_seen && telemetry.cadence.is_some_and(|c| c.0 >= MIN_CADENCE));
        let Some((cadence, speed)) = sample else {
            return;
        };
        if self.pedalled < SETTLE {
            return;
        }
        match self.step {
            CalibrationStep::Flat { .. } => self.rollouts.push(speed.0 / (cadence.0 / 60.0)),
            CalibrationStep::Climb { .. } => {
                if let Some(mass) = telemetry.power.and_then(|power| self.mass(power.0, speed)) {
                    self.masses.push(mass);
                }
            }
            CalibrationStep::Done(_) | CalibrationStep::Failed(_) => {}
        }
    }

    /// The trainer dropped out and came back, or is about to: it forgot the road it was
    /// sent, and what it measured meanwhile is not to be trusted. The current step starts over,
    /// its settling time included.
    pub fn restart_step(&mut self) {
        self.latest = Telemetry::default();
        self.pedalling = false;
        self.pedalled = Duration::ZERO;
        match self.step {
            CalibrationStep::Flat { .. } => {
                self.rollouts.clear();
                self.step = CalibrationStep::Flat { progress: 0.0 };
            }
            CalibrationStep::Climb { .. } => {
                self.masses.clear();
                self.step = CalibrationStep::Climb { progress: 0.0 };
            }
            CalibrationStep::Done(_) | CalibrationStep::Failed(_) => {}
        }
    }

    /// Moves on by `dt`, counting it only while the rider pedals.
    pub fn advance(&mut self, dt: Duration) {
        let rolling = self.latest.speed.is_some_and(|v| v.0 >= MIN_SPEED);
        if rolling && self.latest.cadence.is_none() {
            self.rolling_without_cadence += dt;
            if self.rolling_without_cadence >= CADENCE_PATIENCE
                && matches!(self.step, CalibrationStep::Flat { .. })
            {
                self.step = CalibrationStep::Failed(CalibrationProblem::NoCadence);
            }
        } else {
            self.rolling_without_cadence = Duration::ZERO;
        }
        if !self.pedalling {
            return;
        }
        self.pedalled += dt;
        let progress = (self.pedalled.as_secs_f64() / (SETTLE + MEASURE).as_secs_f64()).min(1.0);
        match self.step {
            CalibrationStep::Flat { .. } if progress < 1.0 => {
                self.step = CalibrationStep::Flat { progress };
            }
            CalibrationStep::Flat { .. } => self.finish_flat(),
            CalibrationStep::Climb { .. } if progress < 1.0 => {
                self.step = CalibrationStep::Climb { progress };
            }
            CalibrationStep::Climb { .. } => self.finish_climb(),
            CalibrationStep::Done(_) | CalibrationStep::Failed(_) => {}
        }
    }

    fn finish_flat(&mut self) {
        if !self.speed_seen {
            self.step = CalibrationStep::Failed(CalibrationProblem::NoSpeed);
            return;
        }
        let Some((rollout, spread)) = median_and_spread(&mut self.rollouts) else {
            self.step = CalibrationStep::Failed(CalibrationProblem::Unsteady);
            return;
        };
        self.step = if spread > MAX_SPREAD {
            CalibrationStep::Failed(CalibrationProblem::Unsteady)
        } else if !ROLLOUTS.contains(&rollout) {
            CalibrationStep::Failed(CalibrationProblem::Implausible)
        } else {
            self.rollout = Some(Meters(rollout));
            self.pedalled = Duration::ZERO;
            CalibrationStep::Climb { progress: 0.0 }
        };
    }

    fn finish_climb(&mut self) {
        let Some(rollout) = self.rollout else {
            self.step = CalibrationStep::Failed(CalibrationProblem::Unsteady);
            return;
        };
        let mass = median_and_spread(&mut self.masses)
            .map(|(mass, _)| mass)
            .filter(|mass| MASSES.contains(mass))
            .map(Kilograms);
        self.step = CalibrationStep::Done(TrainerCalibration { rollout, mass });
    }

    /// The road at `grade` for this rider, without wind.
    fn road(&self, grade: GradePercent) -> SimulationParameters {
        self.setup.simulation_parameters(grade)
    }

    /// The mass a trainer braking `power` at `speed` on the climb brakes for, by the model FTMS
    /// trainers brake by (`orqwa_physics::trainer_parameters`).
    fn mass(&self, power: f64, speed: MetersPerSecond) -> Option<f64> {
        let climb = self.road(CLIMB);
        let v = speed.0;
        // As the trainer gets them: FTMS carries Crr in steps of 0.0001 and Cw of 0.01 kg/m.
        let crr = (climb.crr * 10_000.0).round() / 10_000.0;
        let cw = (climb.cw.0 * 100.0).round() / 100.0;
        let weight_share = GRAVITY * (climb.grade.0 / 100.0 + crr);
        let mass = (power / v - cw * v * v) / weight_share;
        mass.is_finite().then_some(mass)
    }
}

/// Learns how far an uncalibrated trainer rolls per crank turn from its own speed and cadence
/// while the rider pedals (R402), as calibrating measures it on the flat: virtual gears are
/// felt against that rollout, and the gear the rider's profile names may not be the one the
/// trainer turns, or the trainer may count its speed on another wheel.
#[derive(Debug, Default)]
pub struct RolloutLearner {
    /// The trainer's readings merged: some send the speed and the cadence in turns.
    latest: Telemetry,
    /// Per reading with a speed: the rollout it tells, and the cadence it was ridden at.
    samples: Vec<(f64, f64)>,
    learned: bool,
}

/// Readings a learned rollout rests on.
const LEARN_FROM: usize = 40;
/// How much the cadence must wander over the readings for the rollout to tell the speed
/// follows it, as a share of the median.
const LEARN_CADENCE_SPREAD: f64 = 0.04;
/// Cadences steady pedalling lies within; below, a trainer's cadence is mostly a guess.
const LEARN_CADENCES: std::ops::RangeInclusive<f64> = 50.0..=130.0;

impl RolloutLearner {
    /// One reading of the trainer's own: its rollout once learned, once only; `None` before,
    /// after, and for a trainer whose speed does not follow its flywheel (spread too wide).
    pub fn learn(&mut self, telemetry: &Telemetry) -> Option<Meters> {
        if self.learned {
            return None;
        }
        self.latest.merge(telemetry);
        // One sample a speed told, so a reading split in two counts once.
        let (Some(speed), Some(cadence)) = (telemetry.speed, self.latest.cadence) else {
            return None;
        };
        if !LEARN_CADENCES.contains(&cadence.0) || speed.0 <= 0.0 {
            return None;
        }
        self.samples.push((speed.0 / (cadence.0 / 60.0), cadence.0));
        if self.samples.len() < LEARN_FROM {
            return None;
        }
        let mut rollouts: Vec<f64> = self.samples.iter().map(|s| s.0).collect();
        let mut cadences: Vec<f64> = self.samples.iter().map(|s| s.1).collect();
        let rollout = median_and_spread(&mut rollouts)
            .zip(median_and_spread(&mut cadences))
            // The speed must follow the cadence: as the cadence wanders, the rollout holds
            // where a speed of the trainer's own physics would wander with it.
            .filter(|&((median, spread), (_, cadence_spread))| {
                spread <= MAX_SPREAD
                    && cadence_spread >= LEARN_CADENCE_SPREAD
                    && cadence_spread >= 2.0 * spread
                    && ROLLOUTS.contains(&median)
            })
            .map(|((median, _), _)| Meters(median));
        // Not told yet (the rider shifted the bike, sprinted, or held the cadence too still):
        // the oldest reading goes.
        self.samples.remove(0);
        self.learned = rollout.is_some();
        rollout
    }
}

/// The median of `values` and how far their middle 80 % spreads, as a share of it; `None` with
/// too few to tell (under 10).
fn median_and_spread(values: &mut [f64]) -> Option<(f64, f64)> {
    if values.len() < 10 {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let at = |share: f64| {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )] // an index within the slice
        let index = ((values.len() - 1) as f64 * share).round() as usize;
        values[index]
    };
    let median = at(0.5);
    (median > 0.0).then(|| (median, (at(0.9) - at(0.1)) / median))
}

#[cfg(test)]
mod tests {
    use orqwa_domain::units::{Rpm, Watts};

    use super::*;

    const TICK: Duration = Duration::from_millis(250);

    /// A trainer rolling `rollout` per crank turn and braking for `mass`, ridden at `cadence`,
    /// fed to `calibration` until it finishes or `limit` passes.
    fn ride(
        calibration: &mut Calibration,
        rollout: f64,
        mass: Option<f64>,
        cadence: impl Fn(usize) -> f64,
        limit: Duration,
    ) -> CalibrationStep {
        let mut elapsed = Duration::ZERO;
        let mut tick = 0;
        while elapsed < limit {
            let rpm = cadence(tick);
            let speed = rpm / 60.0 * rollout;
            let power = match calibration.control() {
                Some(TrainerControl::Simulation(p)) => mass.map(|m| {
                    // As FTMS carries them, in steps of 0.0001 and 0.01 kg/m.
                    let crr = (p.crr * 10_000.0).round() / 10_000.0;
                    let cw = (p.cw.0 * 100.0).round() / 100.0;
                    (m * GRAVITY * (p.grade.0 / 100.0 + crr) + cw * speed * speed) * speed
                }),
                _ => break,
            };
            calibration.on_telemetry(&Telemetry {
                power: power.map(Watts),
                cadence: Some(Rpm(rpm)),
                speed: Some(MetersPerSecond(speed)),
                ..Telemetry::default()
            });
            calibration.advance(TICK);
            elapsed += TICK;
            tick += 1;
        }
        calibration.step()
    }

    fn steady(rpm: f64) -> impl Fn(usize) -> f64 {
        // A real rider's cadence wobbles a little.
        move |tick| rpm + if tick % 2 == 0 { 1.0 } else { -1.0 }
    }

    fn rolling(speed: f64, cadence: f64) -> Telemetry {
        Telemetry {
            speed: Some(MetersPerSecond(speed)),
            cadence: Some(Rpm(cadence)),
            ..Telemetry::default()
        }
    }

    #[test]
    fn a_trainer_s_rollout_is_learned_once_from_steady_pedalling() {
        let mut learner = RolloutLearner::default();
        // 4.9 m a crank turn, at cadences that wander as a rider's do: a 34 × 15 on the
        // rider's 50 × 14. Some trainers tell the cadence and the speed in turns.
        let rollout = (0..120)
            .find_map(|i| {
                let cadence = 85.0 + f64::from(i % 9);
                learner.learn(&rolling_cadence(cadence));
                learner.learn(&rolling_speed(4.9 * cadence / 60.0))
            })
            .expect("learned");
        assert!((rollout.0 - 4.9).abs() < 0.01, "{rollout:?}");
        assert_eq!(learner.learn(&rolling(7.0, 90.0)), None, "once only");
    }

    #[test]
    fn coasting_and_a_speed_that_does_not_follow_the_flywheel_teach_nothing() {
        let mut learner = RolloutLearner::default();
        for i in 0..400 {
            // Speed from the trainer's own physics, steady as the rider's power: it does not
            // follow the cadence, held at 88 to 92 rpm.
            let cadence = 88.0 + f64::from(i % 5);
            assert_eq!(learner.learn(&rolling(8.0, cadence)), None);
            assert_eq!(learner.learn(&rolling(8.0, 0.0)), None, "coasting");
        }
    }

    fn rolling_speed(speed: f64) -> Telemetry {
        Telemetry {
            speed: Some(MetersPerSecond(speed)),
            ..Telemetry::default()
        }
    }

    fn rolling_cadence(cadence: f64) -> Telemetry {
        Telemetry {
            cadence: Some(Rpm(cadence)),
            ..Telemetry::default()
        }
    }

    #[test]
    fn a_steady_minute_measures_the_rollout_and_the_trainers_mass() {
        let rollout = 42.0 / 18.0 * 2.105;
        let mut calibration = Calibration::new(RiderSetup::default());

        let step = ride(
            &mut calibration,
            rollout,
            Some(75.0),
            steady(85.0),
            Duration::from_secs(120),
        );

        let CalibrationStep::Done(result) = step else {
            panic!("{step:?}");
        };
        assert!((result.rollout.0 - rollout).abs() < 0.01, "{result:?}");
        let mass = result.mass.expect("a mass").0;
        assert!((mass - 75.0).abs() < 0.5, "{mass} kg");
    }

    #[test]
    fn it_waits_while_the_rider_stops_pedalling() {
        let mut calibration = Calibration::new(RiderSetup::default());
        // Stops for a minute in the middle of the flat.
        let cadence = |tick: usize| if (60..300).contains(&tick) { 0.0 } else { 88.0 };

        let step = ride(
            &mut calibration,
            5.0,
            Some(80.0),
            cadence,
            Duration::from_secs(70),
        );

        assert!(
            matches!(step, CalibrationStep::Flat { progress } if progress < 1.0),
            "{step:?}"
        );
    }

    #[test]
    fn a_trainer_without_speed_cannot_be_calibrated() {
        let mut calibration = Calibration::new(RiderSetup::default());
        for _ in 0..200 {
            calibration.on_telemetry(&Telemetry {
                power: Some(Watts(150.0)),
                cadence: Some(Rpm(85.0)),
                ..Telemetry::default()
            });
            calibration.advance(TICK);
        }

        assert_eq!(
            calibration.step(),
            CalibrationStep::Failed(CalibrationProblem::NoSpeed)
        );
    }

    #[test]
    fn a_wandering_cadence_is_unsteady() {
        let mut calibration = Calibration::new(RiderSetup::default());
        // The trainer's speed follows a cadence that wanders by ±20 %, but the reported cadence
        // lags it by a few seconds, as when the rider surges and eases.
        let rpm = |tick: usize| 85.0 + 17.0 * (f64::from(u32::try_from(tick).unwrap()) / 6.0).sin();
        let mut elapsed = Duration::ZERO;
        let mut tick = 0;
        while elapsed < Duration::from_secs(60) && calibration.control().is_some() {
            calibration.on_telemetry(&Telemetry {
                power: Some(Watts(150.0)),
                cadence: Some(Rpm(rpm(tick.max(12) - 12))),
                speed: Some(MetersPerSecond(rpm(tick) / 60.0 * 5.0)),
                ..Telemetry::default()
            });
            calibration.advance(TICK);
            elapsed += TICK;
            tick += 1;
        }

        assert_eq!(
            calibration.step(),
            CalibrationStep::Failed(CalibrationProblem::Unsteady)
        );
    }

    #[test]
    fn a_trainer_that_brakes_for_no_mass_still_gives_its_rollout() {
        let mut calibration = Calibration::new(RiderSetup::default());

        let step = ride(
            &mut calibration,
            5.0,
            None,
            steady(85.0),
            Duration::from_secs(120),
        );

        let CalibrationStep::Done(result) = step else {
            panic!("{step:?}");
        };
        assert!((result.rollout.0 - 5.0).abs() < 0.01);
        assert_eq!(result.mass, None);
    }

    #[test]
    fn rolling_without_any_cadence_gives_up() {
        let mut calibration = Calibration::new(RiderSetup::default());
        for _ in 0..100 {
            calibration.on_telemetry(&Telemetry {
                power: Some(Watts(150.0)),
                speed: Some(MetersPerSecond(7.0)),
                ..Telemetry::default()
            });
            calibration.advance(TICK);
        }

        assert_eq!(
            calibration.step(),
            CalibrationStep::Failed(CalibrationProblem::NoCadence)
        );
    }

    #[test]
    fn a_dropout_on_the_climb_measures_it_again_from_the_start() {
        let mut calibration = Calibration::new(RiderSetup::default());
        ride(
            &mut calibration,
            5.0,
            Some(80.0),
            steady(85.0),
            Duration::from_secs(50),
        );
        assert!(
            matches!(calibration.step(), CalibrationStep::Climb { progress } if progress > 0.5)
        );

        calibration.restart_step();

        assert_eq!(calibration.step(), CalibrationStep::Climb { progress: 0.0 });
        // What the trainer measures unloaded meanwhile would read as a far lighter rider.
        let step = ride(
            &mut calibration,
            5.0,
            Some(80.0),
            steady(85.0),
            Duration::from_secs(60),
        );
        let CalibrationStep::Done(result) = step else {
            panic!("{step:?}");
        };
        assert!((result.mass.unwrap().0 - 80.0).abs() < 0.5);
    }

    #[test]
    fn the_climb_asks_the_trainer_for_a_gentle_grade() {
        let mut calibration = Calibration::new(RiderSetup::default());
        ride(
            &mut calibration,
            5.0,
            Some(80.0),
            steady(85.0),
            Duration::from_secs(35),
        );

        let Some(TrainerControl::Simulation(climb)) = calibration.control() else {
            panic!("{:?}", calibration.step());
        };
        assert!((climb.grade.0 - CLIMB.0).abs() < 1e-9);
    }
}
