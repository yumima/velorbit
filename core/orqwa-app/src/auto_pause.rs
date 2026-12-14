//! Pausing a ride when the rider stops pedalling, and going on when they pedal again (R398).

use std::time::Duration;

use orqwa_domain::telemetry::Telemetry;
use orqwa_domain::units::GradePercent;

/// Without pedalling this long, the ride pauses: long enough for a stretch out of the saddle
/// or a sip, short enough that the clock does not run on while the rider is off the bike.
pub(crate) const STOP_AFTER: Duration = Duration::from_secs(4);
/// Pedalling this long goes on with a ride the rule paused: not one turn of the cranks.
pub(crate) const GO_AFTER: Duration = Duration::from_secs(1);
/// Cadence or power at or above these is pedalling; a flywheel running down tells less.
const PEDALLING_RPM: f64 = 15.0;
const PEDALLING_W: f64 = 25.0;
/// Coasting down a slope steeper than this is riding, not a stop.
const DOWNHILL: GradePercent = GradePercent(-2.0);

/// What the rule does to the ride.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turn {
    Pause,
    Resume,
}

/// The rule's state across the ride's updates.
#[derive(Debug, Default)]
pub(crate) struct AutoPause {
    /// How long the rider has not pedalled, while riding.
    idle: Duration,
    /// How long the rider has pedalled, while paused.
    pedalling: Duration,
    /// Whether the pause under way is the rule's: only its own pause ends with pedalling,
    /// not the rider's, nor one for a dialog or a world still loading.
    paused_it: bool,
}

impl AutoPause {
    /// One update of `dt`: whether the rider pedals now, how steep the road is, and whether
    /// the ride is paused. Returns what to do, if anything.
    pub(crate) fn step(
        &mut self,
        dt: Duration,
        telemetry: &Telemetry,
        grade: Option<GradePercent>,
        paused: bool,
    ) -> Option<Turn> {
        let pedalling = pedals(telemetry);
        if paused {
            self.idle = Duration::ZERO;
            if !self.paused_it {
                return None;
            }
            self.pedalling = if pedalling {
                self.pedalling + dt
            } else {
                Duration::ZERO
            };
            if self.pedalling < GO_AFTER {
                return None;
            }
            *self = Self::default();
            return Some(Turn::Resume);
        }
        self.paused_it = false;
        self.pedalling = Duration::ZERO;
        let coasting_down = grade.is_some_and(|grade| grade.0 < DOWNHILL.0);
        self.idle = if pedalling || coasting_down {
            Duration::ZERO
        } else {
            self.idle + dt
        };
        if self.idle < STOP_AFTER {
            return None;
        }
        self.idle = Duration::ZERO;
        self.paused_it = true;
        Some(Turn::Pause)
    }
}

/// Whether the rider turns the cranks, as the cadence or the power tells.
fn pedals(telemetry: &Telemetry) -> bool {
    telemetry.cadence.is_some_and(|rpm| rpm.0 >= PEDALLING_RPM)
        || telemetry.power.is_some_and(|w| w.0 >= PEDALLING_W)
}

#[cfg(test)]
mod tests {
    use orqwa_domain::units::{Rpm, Watts};

    use super::*;

    const TICK: Duration = Duration::from_millis(250);

    fn riding(rpm: f64, watts: f64) -> Telemetry {
        Telemetry {
            power: Some(Watts(watts)),
            cadence: Some(Rpm(rpm)),
            ..Telemetry::default()
        }
    }

    /// Runs the rule for `time` and returns the first turn, keeping the ride's pause in step.
    fn run(
        rule: &mut AutoPause,
        time: Duration,
        t: &Telemetry,
        grade: f64,
        paused: &mut bool,
    ) -> Option<Turn> {
        let mut left = time;
        while !left.is_zero() {
            left = left.saturating_sub(TICK);
            if let Some(turn) = rule.step(TICK, t, Some(GradePercent(grade)), *paused) {
                *paused = turn == Turn::Pause;
                return Some(turn);
            }
        }
        None
    }

    #[test]
    fn stopping_pedalling_pauses_and_pedalling_again_goes_on() {
        let mut rule = AutoPause::default();
        let mut paused = false;
        let stopped = riding(0.0, 0.0);
        assert_eq!(
            run(
                &mut rule,
                Duration::from_secs(60),
                &riding(85.0, 180.0),
                0.0,
                &mut paused
            ),
            None
        );
        assert_eq!(
            run(
                &mut rule,
                STOP_AFTER.saturating_sub(TICK),
                &stopped,
                0.0,
                &mut paused
            ),
            None,
            "a short stop is riding"
        );
        assert_eq!(
            run(&mut rule, TICK * 2, &stopped, 0.0, &mut paused),
            Some(Turn::Pause)
        );
        assert_eq!(
            run(
                &mut rule,
                Duration::from_secs(120),
                &stopped,
                0.0,
                &mut paused
            ),
            None,
            "stays paused"
        );
        assert_eq!(
            run(
                &mut rule,
                GO_AFTER + TICK,
                &riding(70.0, 120.0),
                0.0,
                &mut paused
            ),
            Some(Turn::Resume)
        );
        assert!(!paused);
    }

    #[test]
    fn coasting_downhill_and_a_flywheel_running_down_do_not_pause_or_resume() {
        let mut rule = AutoPause::default();
        let mut paused = false;
        assert_eq!(
            run(
                &mut rule,
                Duration::from_secs(60),
                &riding(0.0, 0.0),
                -5.0,
                &mut paused
            ),
            None,
            "a descent is ridden coasting"
        );
        assert_eq!(
            run(
                &mut rule,
                Duration::from_secs(5),
                &riding(0.0, 0.0),
                0.0,
                &mut paused
            ),
            Some(Turn::Pause)
        );
        assert_eq!(
            run(
                &mut rule,
                Duration::from_secs(10),
                &riding(8.0, 12.0),
                0.0,
                &mut paused
            ),
            None,
            "the trainer's flywheel running down is not pedalling"
        );
        assert_eq!(
            run(
                &mut rule,
                Duration::from_secs(10),
                &riding(0.0, 30.0),
                0.0,
                &mut paused
            ),
            Some(Turn::Resume),
            "power alone, without a cadence, is pedalling too"
        );
    }

    #[test]
    fn only_its_own_pause_ends_with_pedalling() {
        let mut rule = AutoPause::default();
        // The rider paused, or a dialog or a loading world did.
        let mut paused = true;
        assert_eq!(
            run(
                &mut rule,
                Duration::from_secs(30),
                &riding(90.0, 200.0),
                0.0,
                &mut paused
            ),
            None
        );
        assert!(paused);
    }

    #[test]
    fn a_ride_the_rider_resumed_by_hand_is_paused_again_only_after_a_new_stop() {
        let mut rule = AutoPause::default();
        let mut paused = false;
        let stopped = riding(0.0, 0.0);
        assert_eq!(
            run(
                &mut rule,
                Duration::from_secs(5),
                &stopped,
                0.0,
                &mut paused
            ),
            Some(Turn::Pause)
        );
        // The rider resumes by hand without pedalling yet.
        paused = false;
        assert_eq!(
            run(
                &mut rule,
                STOP_AFTER.saturating_sub(TICK),
                &stopped,
                0.0,
                &mut paused
            ),
            None,
            "a fresh stop is timed from the resume"
        );
    }
}
