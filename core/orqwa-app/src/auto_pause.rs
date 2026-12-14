//! Pausing a ride when the rider stops pedalling, and going on when they pedal again (R398).

use std::time::{Duration, Instant};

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
/// Readings older than this tell nothing of now: a power meter may fall silent as the cranks
/// stop, its last watts kept.
const FRESH: Duration = Duration::from_secs(3);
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
            // Asked again at each step until the ride goes on: a resume may be refused while
            // the world is not ready, and the pause stays the rule's.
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

/// The highest power and cadence the devices told in the last few seconds: what the rider
/// does now, whichever device tells it.
pub(crate) fn fresh_effort<'a>(
    readings: impl Iterator<Item = &'a (Telemetry, Instant)>,
) -> Telemetry {
    let mut effort = Telemetry::default();
    for (telemetry, _) in readings.filter(|(_, at)| at.elapsed() < FRESH) {
        effort.power = max_of(effort.power, telemetry.power);
        effort.cadence = max_of(effort.cadence, telemetry.cadence);
    }
    effort
}

/// The larger of two readings, either missing.
fn max_of<T: PartialOrd>(a: Option<T>, b: Option<T>) -> Option<T> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b > a { b } else { a }),
        (a, b) => a.or(b),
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
    fn a_resume_refused_is_asked_again_while_the_rider_pedals() {
        let mut rule = AutoPause::default();
        let mut paused = false;
        run(
            &mut rule,
            STOP_AFTER + TICK,
            &riding(0.0, 0.0),
            0.0,
            &mut paused,
        );
        assert!(paused);
        let pedalling = riding(80.0, 150.0);
        for _ in 0..8 {
            rule.step(TICK, &pedalling, Some(GradePercent(0.0)), true);
        }
        // The world was not ready: the ride stayed paused, and the rule still owns the pause.
        assert_eq!(
            rule.step(TICK, &pedalling, Some(GradePercent(0.0)), true),
            Some(Turn::Resume)
        );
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
    fn readings_gone_stale_tell_no_pedalling() {
        let now = Instant::now();
        let meter = (
            riding(90.0, 180.0),
            now.checked_sub(Duration::from_secs(10)).unwrap(),
        );
        let trainer = (riding(0.0, 0.0), now);
        let effort = fresh_effort([&meter, &trainer].into_iter());
        assert!(
            !pedals(&effort),
            "a power meter fallen silent keeps its last watts"
        );
        let fresh = (riding(70.0, 0.0), now);
        assert!(
            pedals(&fresh_effort([&meter, &fresh].into_iter())),
            "the cadence of now"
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
