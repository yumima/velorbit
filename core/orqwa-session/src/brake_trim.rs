//! The brake trim (R405): checks, while the rider pedals steadily, that the trainer brakes what
//! it was asked to, and scales what it is asked until it does.
//!
//! In slope simulation the trainer is asked to brake the road's force at the bike's speed `u`,
//! times the gear's leverage, at its own speed `v = u / r` (ADR 0105). Whatever the gear, the
//! power it then takes at its hub is the road's at the bike's speed: `F_road(u)·u`. The trainer
//! measures that power. When it measures less, it brakes less than asked: its rollout or the mass
//! it brakes for were taken wrongly, or its brake follows FTMS's law only roughly. Less brake
//! lets the legs turn a gear faster than the road would, and with the speed from cadence and gear
//! the bike goes faster than the rider's power takes it.
//!
//! The trim multiplies what the trainer is asked by a factor that slowly follows the expected
//! power over the measured one. It settles in about half a minute of steady riding, so the
//! trainer's own lag and the rider's surges pass. Within [`TRIM_RANGE`] it puts small errors
//! right; one beyond it is a trainer set up wrongly, and the rider is told to calibrate it.

use std::time::Duration;

use orqwa_domain::trainer::TRIM_RANGE;
use orqwa_domain::units::{GradePercent, Rpm, Watts};

/// How long the trim takes to follow a lasting error, as a time constant.
const SETTLE: Duration = Duration::from_secs(30);
/// How long pedalling must have been steady before the trainer's power is trusted: its brake
/// lags a change of resistance by a second or two, and its power reading the flywheel's.
const STEADY_AFTER: Duration = Duration::from_secs(5);
/// A cadence change beyond this ends steady pedalling.
const STEADY_CADENCE: f64 = 5.0;
/// A change of the gradient asked beyond this, in percentage points, ends steady pedalling:
/// absolute, as a relative change of a flat road's would be any change at all.
const STEADY_GRADE: f64 = 0.5;
/// A change of the gear's ratio beyond this share ends steady pedalling.
const STEADY_RATIO: f64 = 0.01;
/// Below this cadence the rider is not pedalling steadily enough to tell.
const MIN_CADENCE: f64 = 50.0;
/// Below this expected power the brake's error is lost in the trainer's own friction, and on a
/// descent the trainer cannot push.
const MIN_POWER: f64 = 30.0;
/// One reading moves the trim at most this factor, so a stray one does little.
const MAX_STEP_RATIO: f64 = 2.0;
/// How long the trim must want to go past its range before the trainer counts as unable to
/// brake: a short surge is not a trainer set up wrongly.
const SHORT_AFTER: Duration = Duration::from_secs(30);
/// How far past its range the trim must want to go: a little beyond is within the trainer's
/// own accuracy.
const SHORT_MARGIN: f64 = 0.05;

/// The brake trim's state over a ride (R405).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrakeTrim {
    factor: f64,
    /// Steady pedalling so far, with the cadence, the gradient and the gear's ratio it began at.
    steady: Duration,
    cadence: f64,
    grade: f64,
    ratio: f64,
    /// How long the trim has wanted to go past its range, in steady riding.
    beyond: Duration,
}

impl BrakeTrim {
    /// A trim starting at `factor` (1 for a trainer never trimmed), as the trainer kept it.
    #[must_use]
    pub fn new(factor: f64) -> Self {
        Self {
            factor: if factor.is_finite() {
                factor.clamp(TRIM_RANGE.0, TRIM_RANGE.1)
            } else {
                1.0
            },
            steady: Duration::ZERO,
            cadence: 0.0,
            grade: 0.0,
            ratio: 1.0,
            beyond: Duration::ZERO,
        }
    }

    /// The factor what the trainer is asked to brake is scaled by.
    #[must_use]
    pub fn factor(&self) -> f64 {
        self.factor
    }

    /// Whether the trainer has for a while braked too far from what it was asked for the trim
    /// to put right (R405).
    #[must_use]
    pub fn out_of_range(&self) -> bool {
        self.beyond >= SHORT_AFTER
    }

    /// Ends steady pedalling, e.g. on a shift: the trainer's resistance changes.
    pub fn unsettle(&mut self) {
        self.steady = Duration::ZERO;
    }

    /// Steps the trim by `dt`. `expected` is the power the trainer should take at its hub for
    /// what it was asked (`None` when it was asked for nothing to compare: a workout holding the
    /// power, a trainer at its limits), `grade` the gradient it was asked for and `ratio` the
    /// gear's (1 without virtual gears), and `measured` the power it measured.
    pub fn update(
        &mut self,
        dt: Duration,
        cadence: Option<Rpm>,
        (grade, ratio): (GradePercent, f64),
        expected: Option<Watts>,
        measured: Option<Watts>,
    ) {
        let (Some(cadence), Some(expected), Some(measured)) = (cadence, expected, measured) else {
            self.steady = Duration::ZERO;
            return;
        };
        let changed = (cadence.0 - self.cadence).abs() > STEADY_CADENCE
            || (grade.0 - self.grade).abs() > STEADY_GRADE
            || (ratio - self.ratio).abs() > STEADY_RATIO * self.ratio.abs().max(1e-6);
        if changed || cadence.0 < MIN_CADENCE || expected.0 < MIN_POWER || measured.0 <= 0.0 {
            self.steady = Duration::ZERO;
            self.cadence = cadence.0;
            self.grade = grade.0;
            self.ratio = ratio;
            return;
        }
        self.steady += dt;
        if self.steady < STEADY_AFTER {
            return;
        }
        let ratio = (expected.0 / measured.0).clamp(1.0 / MAX_STEP_RATIO, MAX_STEP_RATIO);
        let wanted = self.factor * ratio.powf(dt.as_secs_f64() / SETTLE.as_secs_f64());
        self.factor = wanted.clamp(TRIM_RANGE.0, TRIM_RANGE.1);
        // At its bound, the trim can do no more: the trainer braking still this far off is
        // set up wrongly.
        let at_bound = (self.factor - TRIM_RANGE.0).abs() < 1e-9 && ratio < 1.0 - SHORT_MARGIN
            || (self.factor - TRIM_RANGE.1).abs() < 1e-9 && ratio > 1.0 + SHORT_MARGIN;
        self.beyond = if at_bound {
            self.beyond + dt
        } else {
            Duration::ZERO
        };
    }
}

impl Default for BrakeTrim {
    fn default() -> Self {
        Self::new(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rides `seconds` at 90 rpm on a trainer that brakes `brakes` times what it is asked, the
    /// trim scaling what is asked; the rider holds the cadence, so the power follows the brake.
    fn ride(trim: &mut BrakeTrim, brakes: f64, seconds: u32) {
        let step = Duration::from_millis(250);
        for _ in 0..seconds * 4 {
            let expected = 300.0;
            let measured = expected * brakes * trim.factor();
            trim.update(
                step,
                Some(Rpm(90.0)),
                (GradePercent(2.0), 1.0),
                Some(Watts(expected)),
                Some(Watts(measured)),
            );
        }
    }

    #[test]
    fn a_trainer_braking_too_little_is_asked_for_more_until_it_brakes_right() {
        let mut trim = BrakeTrim::default();
        ride(&mut trim, 0.8, 180);
        assert!(
            (trim.factor() * 0.8 - 1.0).abs() < 0.01,
            "{}",
            trim.factor()
        );
        assert!(!trim.out_of_range());
    }

    #[test]
    fn a_trainer_braking_far_too_little_is_out_of_range() {
        let mut trim = BrakeTrim::default();
        ride(&mut trim, 0.4, 180);
        assert_eq!(trim.factor(), TRIM_RANGE.1);
        assert!(trim.out_of_range());
        // Set up right again, it is soon in range.
        ride(&mut trim, 1.0, 5);
        assert!(!trim.out_of_range());
    }

    #[test]
    fn unsteady_pedalling_teaches_nothing() {
        let mut trim = BrakeTrim::default();
        let step = Duration::from_millis(250);
        for i in 0..2000 {
            // A cadence swinging by 10 rpm every second.
            let cadence = if (i / 4) % 2 == 0 { 80.0 } else { 90.0 };
            trim.update(
                step,
                Some(Rpm(cadence)),
                (GradePercent(2.0), 1.0),
                Some(Watts(300.0)),
                Some(Watts(200.0)),
            );
        }
        assert_eq!(trim.factor(), 1.0);
        // Nor does a descent, where the trainer cannot push.
        let mut trim = BrakeTrim::default();
        for _ in 0..2000 {
            trim.update(
                step,
                Some(Rpm(90.0)),
                (GradePercent(0.1), 1.0),
                Some(Watts(10.0)),
                Some(Watts(40.0)),
            );
        }
        assert_eq!(trim.factor(), 1.0);
    }

    #[test]
    fn a_road_wandering_about_the_flat_is_steady_and_a_climb_starting_is_not() {
        let step = Duration::from_millis(250);
        // A near-flat road, its gradient wandering between 0.2 and 0.6 %: steady.
        let mut trim = BrakeTrim::default();
        for i in 0..2000 {
            let grade = if (i / 8) % 2 == 0 { 0.2 } else { 0.6 };
            let measured = 300.0 * 0.8 * trim.factor();
            trim.update(
                step,
                Some(Rpm(90.0)),
                (GradePercent(grade), 1.0),
                Some(Watts(300.0)),
                Some(Watts(measured)),
            );
        }
        assert!(
            (trim.factor() * 0.8 - 1.0).abs() < 0.02,
            "{}",
            trim.factor()
        );
        // A climb starting in a big gear: the trainer's lag after it teaches nothing.
        let mut trim = BrakeTrim::default();
        for i in 0..60 {
            let grade = if i < 30 { 1.0 } else { 8.0 };
            trim.update(
                step,
                Some(Rpm(90.0)),
                (GradePercent(grade), 1.0),
                Some(Watts(300.0)),
                Some(Watts(150.0)),
            );
        }
        assert_eq!(trim.steady, Duration::from_millis(250 * 29));
    }

    #[test]
    fn a_kept_trim_starts_where_it_was_within_its_range() {
        assert_eq!(BrakeTrim::new(1.2).factor(), 1.2);
        assert_eq!(BrakeTrim::new(9.0).factor(), TRIM_RANGE.1);
        assert_eq!(BrakeTrim::new(f64::NAN).factor(), 1.0);
    }
}
