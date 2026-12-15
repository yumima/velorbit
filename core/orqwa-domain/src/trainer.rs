//! How a smart trainer is set up (R403): what is mounted on it, where the ride's speed comes
//! from, how much of a climb it brakes, and what measuring it found. It is the trainer's, not a
//! rider's: every rider on it shares it.

use crate::units::{Kilograms, Meters, Percent};

/// What the rider shifts with on the trainer (R9, ADR 0003).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drivetrain {
    /// A cassette: the rider shifts on the bike and the trainer follows the road.
    Cassette,
    /// A single cog (e.g. the Zwift Cog): velo^orbit shifts virtual gears.
    SingleCog {
        /// Teeth of the chainring ridden, until the trainer's rollout is measured.
        chainring: u8,
        /// Teeth of the cog on the trainer, until the trainer's rollout is measured.
        cog: u8,
    },
}

impl Default for Drivetrain {
    /// Virtual gears on a 50-tooth chainring over a 14-tooth cog (R98): a shifter such as
    /// the Zwift Click then shifts from the first ride, where a cassette left it doing nothing.
    fn default() -> Self {
        Self::SingleCog {
            chainring: 50,
            cog: 14,
        }
    }
}

/// Where the ride's speed comes from (R380, R403).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpeedSource {
    /// The rider's legs drive the bike through its gear and a freewheel: cadence times what
    /// the gear rolls per pedal turn, as on a bike.
    #[default]
    CadenceAndGear,
    /// What the rider's power makes of the road.
    Power,
}

/// What calibrating the trainer measured (R374).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calibration {
    /// How far its simulated wheel rolls per crank turn.
    pub rollout: Meters,
    /// The rider-plus-bike mass it brakes climbs for, if the calibration could tell.
    pub mass: Option<Kilograms>,
}

/// The least and the most the brake trim scales the trainer's resistance by (R405): beyond
/// these, the trainer is set up wrongly enough that the rider should calibrate it.
pub const TRIM_RANGE: (f64, f64) = (0.67, 1.5);

/// How a trainer is set up (R403). The defaults are what a single-cog trainer needs, so a new
/// trainer rides right from the start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrainerSetup {
    /// What is mounted on it.
    pub drivetrain: Drivetrain,
    /// Where the speed comes from.
    pub speed: SpeedSource,
    /// How much of the road gradient it brakes (R14), when the speed comes from power: with
    /// speed from cadence and gear it brakes the whole road (R382).
    pub difficulty: Percent,
    /// What calibrating it measured (R374), if it was.
    pub calibration: Option<Calibration>,
    /// How far it rolls per crank turn, as riding it measured (R402), if it did.
    pub learned_rollout: Option<Meters>,
    /// The factor the brake trim found its resistance needs (R405), 1 until it found one;
    /// within [`TRIM_RANGE`].
    pub trim: f64,
}

impl Default for TrainerSetup {
    fn default() -> Self {
        Self {
            drivetrain: Drivetrain::default(),
            speed: SpeedSource::default(),
            difficulty: Percent(100.0),
            calibration: None,
            learned_rollout: None,
            trim: 1.0,
        }
    }
}

/// The fake trainer's name (R403): it has no Bluetooth identifier, so it goes by name.
pub const FAKE_TRAINER: &str = "Fake trainer";

impl TrainerSetup {
    /// How the trainer named `name` starts out before anyone sets it up (R403): virtual gears
    /// with speed from cadence and gear, the whole road braked. The fake trainer tells the
    /// rider's set power whatever it is asked to brake, so gears would roll a big gear up a
    /// climb on it at the same power: its speed comes from power.
    #[must_use]
    pub fn new_for(name: &str) -> Self {
        Self {
            speed: if name == FAKE_TRAINER {
                SpeedSource::Power
            } else {
                SpeedSource::CadenceAndGear
            },
            ..Self::default()
        }
    }

    /// The setup with every figure in its range: difficulty 0–100 %, a trim within
    /// [`TRIM_RANGE`], rollouts and masses positive, teeth at least one.
    #[must_use]
    pub fn sane(self) -> Self {
        let positive = |meters: Meters| meters.0.is_finite() && meters.0 > 0.0;
        Self {
            drivetrain: match self.drivetrain {
                Drivetrain::Cassette => Drivetrain::Cassette,
                Drivetrain::SingleCog { chainring, cog } => Drivetrain::SingleCog {
                    chainring: chainring.max(1),
                    cog: cog.max(1),
                },
            },
            difficulty: Percent(if self.difficulty.0.is_finite() {
                self.difficulty.0.clamp(0.0, 100.0)
            } else {
                100.0
            }),
            calibration: self
                .calibration
                .filter(|c| positive(c.rollout))
                .map(|c| Calibration {
                    mass: c.mass.filter(|m| m.0.is_finite() && m.0 > 0.0),
                    ..c
                }),
            learned_rollout: self.learned_rollout.filter(|r| positive(*r)),
            trim: if self.trim.is_finite() {
                self.trim.clamp(TRIM_RANGE.0, TRIM_RANGE.1)
            } else {
                1.0
            },
            ..self
        }
    }

    /// The trainer's rollout as measured, calibrated first, else learned while riding
    /// (R402); `None` until either measured it.
    #[must_use]
    pub fn measured_rollout(&self) -> Option<Meters> {
        self.calibration.map(|c| c.rollout).or(self.learned_rollout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_trainer_rides_virtual_gears_with_speed_from_cadence_and_the_whole_road() {
        let setup = TrainerSetup::default();
        assert!(matches!(setup.drivetrain, Drivetrain::SingleCog { .. }));
        assert_eq!(setup.speed, SpeedSource::CadenceAndGear);
        assert_eq!(setup.difficulty, Percent(100.0));
        assert_eq!(setup.trim, 1.0);
        assert_eq!(setup.measured_rollout(), None);
    }

    #[test]
    fn a_calibration_wins_over_a_learned_rollout() {
        let setup = TrainerSetup {
            calibration: Some(Calibration {
                rollout: Meters(4.9),
                mass: None,
            }),
            learned_rollout: Some(Meters(5.2)),
            ..TrainerSetup::default()
        };
        assert_eq!(setup.measured_rollout(), Some(Meters(4.9)));
    }

    #[test]
    fn figures_out_of_range_are_brought_into_it() {
        let setup = TrainerSetup {
            difficulty: Percent(250.0),
            trim: 7.0,
            learned_rollout: Some(Meters(-1.0)),
            drivetrain: Drivetrain::SingleCog {
                chainring: 0,
                cog: 0,
            },
            ..TrainerSetup::default()
        }
        .sane();
        assert_eq!(setup.difficulty, Percent(100.0));
        assert_eq!(setup.trim, TRIM_RANGE.1);
        assert_eq!(setup.learned_rollout, None);
        assert_eq!(
            setup.drivetrain,
            Drivetrain::SingleCog {
                chainring: 1,
                cog: 1
            }
        );
    }
}
