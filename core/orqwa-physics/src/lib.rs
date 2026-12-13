//! Cycling physics for ORQWA (R13–R15): how fast the virtual rider moves for a given power,
//! and which gradient the trainer should simulate.
//!
//! Forces on the rider (Martin et al. 1998, without air density's change with altitude):
//! `P·η / v = m·g·sin θ + m·g·Crr·cos θ + ½·ρ·CdA·v_air² + F_bearings(v) + (m + I/r²)·a`,
//! `I` the wheels' moment of inertia and `r` their radius.

use std::time::Duration;

use orqwa_domain::bike::{Bike, COMPENSATION, FrontShifting, RidingPosition};
use orqwa_domain::shifting::Shift;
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
    /// A rider of `rider_mass` on `bike` (R376): its weight adds to theirs, its tyres set the
    /// rolling resistance, how the rider sits on it the drag (R373), and its wheels roll.
    #[must_use]
    pub fn on_bike(rider_mass: Kilograms, bike: &Bike) -> Self {
        Self {
            mass: Kilograms(rider_mass.0 + bike.mass.0),
            cda: drag_area(bike.position),
            crr: bike.kind.rolling_resistance(),
            wheel_circumference: bike.wheel_circumference,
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

/// The largest rolling resistance and wind coefficient FTMS slope simulation can carry.
const MAX_CRR: f64 = 0.0255;
const MAX_CW: f64 = 2.55;

/// The wheel trainers assume (700×25c), and the default bike's.
pub const WHEEL_CIRCUMFERENCE: Meters = Meters(2.105);

/// How far a trainer with `chainring` over `cog` rolls per crank turn, on the wheel trainers
/// assume.
#[must_use]
pub fn trainer_rollout(chainring: u8, cog: u8) -> Meters {
    Meters(f64::from(chainring.max(1)) / f64::from(cog.max(1)) * WHEEL_CIRCUMFERENCE.0)
}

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

/// The most chainrings and cogs a bike has, as [`Bike::sane`] keeps them.
const MAX_CHAINRINGS: usize = 3;
const MAX_COGS: usize = 13;

/// A gear's chainring and cog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GearTeeth {
    /// The chainring's teeth.
    pub chainring: u8,
    /// The cog's teeth.
    pub cog: u8,
}

/// Whether FTMS's caps on Crr and Cw keep the trainer from braking as [`trainer_parameters`]
/// asks for `road`, `ratio` and `mass_scale`: the rider then feels less than the road.
#[must_use]
pub fn trainer_limited(road: SimulationParameters, ratio: f64, mass_scale: f64) -> bool {
    let theta = (road.grade.0 / 100.0).atan();
    road.crr * ratio * mass_scale * theta.cos() > MAX_CRR || road.cw.0 * ratio.powi(3) > MAX_CW
}

/// Virtual gears (R9, R376, ADR 0003): the gears of the rider's bike, simulated on a trainer
/// that turns one real gear. In slope simulation the trainer brakes its flywheel, turning at
/// the speed of that real gear, as the road would at that speed. A bike's gear that rolls `r`
/// times as far per crank turn means `r` times the speed at the same cadence, so the trainer
/// must brake the road's force at that speed, times `r` for the leverage
/// ([`trainer_parameters`]).
///
/// Gears are counted from the easiest, the smallest chainring with the largest cog, to the
/// hardest, the largest chainring with the smallest cog: every combination, as a bike has them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualGears {
    chainrings: [u8; MAX_CHAINRINGS],
    cogs: [u8; MAX_COGS],
    /// Each gear as its chainring and cog index, easiest first.
    order: [(u8, u8); MAX_CHAINRINGS * MAX_COGS],
    count: usize,
    chainring_count: usize,
    cog_count: usize,
    wheel: Meters,
    rollout: Meters,
    shifting: FrontShifting,
}

impl VirtualGears {
    /// The gears of `bike` on a trainer that rolls `rollout` per crank turn: its real gear on
    /// the wheel trainers assume ([`trainer_rollout`]), or as calibrating measured it (R374).
    #[must_use]
    pub fn new(bike: &Bike, rollout: Meters) -> Self {
        let bike = bike.clone().sane();
        let mut chainrings = [0; MAX_CHAINRINGS];
        let mut cogs = [0; MAX_COGS];
        for (slot, teeth) in chainrings.iter_mut().zip(&bike.chainrings) {
            *slot = *teeth;
        }
        for (slot, teeth) in cogs.iter_mut().zip(&bike.cassette) {
            *slot = *teeth;
        }
        let mut gears: Vec<(u8, u8)> = (0..bike.chainrings.len())
            .flat_map(|ring| (0..bike.cassette.len()).map(move |cog| (ring, cog)))
            .filter_map(|(ring, cog)| Some((u8::try_from(ring).ok()?, u8::try_from(cog).ok()?)))
            .collect();
        let ratio = |&(ring, cog): &(u8, u8)| {
            f64::from(chainrings[usize::from(ring)]) / f64::from(cogs[usize::from(cog)])
        };
        // Equal ratios on two chainrings: the smaller chainring first, as it comes first
        // shifting up from the easiest gear.
        gears.sort_by(|a, b| ratio(a).total_cmp(&ratio(b)).then(a.0.cmp(&b.0)));
        let mut order = [(0, 0); MAX_CHAINRINGS * MAX_COGS];
        for (slot, gear) in order.iter_mut().zip(&gears) {
            *slot = *gear;
        }
        Self {
            chainrings,
            cogs,
            order,
            count: gears.len(),
            chainring_count: bike.chainrings.len(),
            cog_count: bike.cassette.len(),
            wheel: bike.wheel_circumference,
            rollout: Meters(rollout.0.max(0.1)),
            shifting: bike.shifting,
        }
    }

    /// How many gears the bike has: its chainrings times its cogs.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// The chainrings' teeth, smallest first.
    #[must_use]
    pub fn chainrings(&self) -> &[u8] {
        &self.chainrings[..self.chainring_count]
    }

    /// The cogs' teeth, smallest first.
    #[must_use]
    pub fn cassette(&self) -> &[u8] {
        &self.cogs[..self.cog_count]
    }

    /// Which chainring and which cog `gear` (index from 0, clamped) rides, each counted from
    /// the smallest.
    #[must_use]
    pub fn position(&self, gear: usize) -> (usize, usize) {
        let (ring, cog) = self.order[gear.min(self.count - 1)];
        (usize::from(ring), usize::from(cog))
    }

    /// The gear (index from 0) on `chainring` and `cog`, each counted from the smallest.
    fn gear_on(&self, chainring: usize, cog: usize) -> Option<usize> {
        self.order[..self.count]
            .iter()
            .position(|&(r, c)| usize::from(r) == chainring && usize::from(c) == cog)
    }

    /// The gear after shifting the front derailleur from `gear` onto the next chainring
    /// `outward` (harder) or inward, on the same cog (R377); `None` with no chainring there.
    /// A bike with one chainring has no front derailleur, so its left lever shifts the
    /// cassette instead (R381): outward onto a smaller cog, harder, inward a larger, easier.
    #[must_use]
    pub fn chainring_shift(&self, gear: usize, outward: bool) -> Option<usize> {
        if self.chainring_count < 2 {
            return self.cog_shift(gear, !outward);
        }
        let (ring, cog) = self.position(gear);
        let ring = if outward {
            ring + 1
        } else {
            ring.checked_sub(1)?
        };
        self.gear_on(ring, cog)
    }

    /// The gear after shifting the rear derailleur from `gear` onto the next cog, `larger`
    /// (easier) or smaller, on the same chainring (R377); `None` with no cog there.
    #[must_use]
    pub fn cog_shift(&self, gear: usize, larger: bool) -> Option<usize> {
        let (ring, cog) = self.position(gear);
        let cog = if larger { cog + 1 } else { cog.checked_sub(1)? };
        self.gear_on(ring, cog)
    }

    /// The gear `shift` takes `gear` to, as the bike's levers and its [`FrontShifting`] have it
    /// (R9, R377, R386); `None` with no gear that way. The ride and the gear check both shift
    /// through it, so they cannot disagree.
    #[must_use]
    pub fn shift(&self, gear: usize, shift: Shift) -> Option<usize> {
        match shift {
            Shift::Up => self.synchronized_shift(gear, true),
            Shift::Down => self.synchronized_shift(gear, false),
            Shift::To(number) => Some(number.saturating_sub(1).min(self.count - 1)),
            Shift::OuterChainring => self.front_shift(gear, true),
            Shift::InnerChainring => self.front_shift(gear, false),
            Shift::LargerCog => self.rear_shift(gear, true),
            Shift::SmallerCog => self.rear_shift(gear, false),
        }
    }

    /// The front shifter's shift from `gear`, `outward` (harder) or inward, as the bike's
    /// [`FrontShifting`] has it (R386): by hand only the chainring changes (R377); compensating
    /// or synchronized, the rear moves [`COMPENSATION`] cogs the other way with it.
    #[must_use]
    pub fn front_shift(&self, gear: usize, outward: bool) -> Option<usize> {
        match self.shifting {
            FrontShifting::Manual => self.chainring_shift(gear, outward),
            FrontShifting::Compensating | FrontShifting::Synchronized => {
                if self.chainring_count < 2 {
                    return self.chainring_shift(gear, outward);
                }
                let (ring, _) = self.position(gear);
                let ring = if outward {
                    (ring + 1 < self.chainring_count).then_some(ring + 1)?
                } else {
                    ring.checked_sub(1)?
                };
                self.compensated(gear, ring, outward)
            }
        }
    }

    /// The rear shifter's shift from `gear` onto a `larger` cog (easier) or a smaller one: one
    /// cog on the chainring ridden, or on a synchronized bike (R386) the shift of
    /// [`Self::synchronized_shift`].
    #[must_use]
    pub fn rear_shift(&self, gear: usize, larger: bool) -> Option<usize> {
        if self.shifting == FrontShifting::Synchronized {
            self.synchronized_shift(gear, !larger)
        } else {
            self.cog_shift(gear, larger)
        }
    }

    /// One gear `harder` or easier from `gear` as a synchronized shift makes it (R386), as
    /// Shimano's synchronized shift and SRAM's sequential mode do: one cog on the chainring
    /// ridden, until the shift point. Shifting harder from the smaller chainring's shift point,
    /// the quarter of the cassette's smallest cogs ahead, or easier from the larger
    /// chainring's, the quarter of its largest ahead, the front changes chainring and the rear
    /// moves [`COMPENSATION`] cogs the other way. The two points differ, so a rider shifting to
    /// and fro by one gear does not change chainring each time, and no gear is cross-chained.
    /// `None` past the hardest or the easiest gear.
    #[must_use]
    pub fn synchronized_shift(&self, gear: usize, harder: bool) -> Option<usize> {
        let (ring, cog) = self.position(gear);
        let quarter = self.cog_count / 4;
        if harder
            && ring + 1 < self.chainring_count
            && cog <= quarter
            && let Some(next) = self.compensated(gear, ring + 1, true)
        {
            return Some(next);
        }
        if !harder
            && ring > 0
            && cog + 1 + quarter >= self.cog_count
            && let Some(next) = self.compensated(gear, ring - 1, false)
        {
            return Some(next);
        }
        self.cog_shift(gear, !harder)
    }

    /// `gear` with the front on `ring`, `harder` than it, and the rear moved up to
    /// [`COMPENSATION`] cogs the other way: fewer where the cassette ends or the chainrings
    /// are too close for the gear to change the way asked.
    fn compensated(&self, gear: usize, ring: usize, harder: bool) -> Option<usize> {
        let (_, cog) = self.position(gear);
        let ratio = self.ratio(gear);
        (0..=COMPENSATION).rev().find_map(|cogs| {
            let cog = if harder {
                (cog + cogs).min(self.cog_count - 1)
            } else {
                cog.saturating_sub(cogs)
            };
            let next = self.gear_on(ring, cog)?;
            let r = self.ratio(next);
            (if harder { r > ratio } else { r < ratio }).then_some(next)
        })
    }

    /// The chainring and cog of `gear` (index from 0, clamped).
    #[must_use]
    pub fn teeth(&self, gear: usize) -> GearTeeth {
        let (ring, cog) = self.order[gear.min(self.count - 1)];
        GearTeeth {
            chainring: self.chainrings[usize::from(ring)],
            cog: self.cogs[usize::from(cog)],
        }
    }

    /// The ratio of `gear` (index from 0, clamped), as chainring over cog.
    #[must_use]
    pub fn ratio(&self, gear: usize) -> f64 {
        let teeth = self.teeth(gear);
        f64::from(teeth.chainring) / f64::from(teeth.cog)
    }

    /// How far the bike rolls per crank turn in `gear` (index from 0, clamped).
    #[must_use]
    pub fn development(&self, gear: usize) -> Meters {
        Meters(self.ratio(gear) * self.wheel.0)
    }

    /// How far the trainer rolls per crank turn.
    #[must_use]
    pub fn rollout(&self) -> Meters {
        self.rollout
    }

    /// Where a ride starts (R385): on the outer chainring, as a rider sets off on the bike, in
    /// the cog that rolls nearest to the trainer's real gear, so it feels as the trainer does
    /// on its own. Nearest over every gear could start on the inner ring and a small cog, a
    /// cross-chained gear no rider picks.
    #[must_use]
    pub fn neutral(&self) -> usize {
        let outer = self.chainring_count - 1;
        let off = |gear: usize| (self.development(gear).0 / self.rollout.0).ln().abs();
        (0..self.cog_count)
            .filter_map(|cog| self.gear_on(outer, cog))
            .min_by(|&a, &b| off(a).total_cmp(&off(b)))
            .unwrap_or_else(|| self.nearest(self.rollout))
    }

    /// The gear (index from 0) that rolls nearest to `development` per crank turn.
    #[must_use]
    pub fn nearest(&self, development: Meters) -> usize {
        (0..self.count)
            .min_by(|&a, &b| {
                let off = |gear: usize| (self.development(gear).0 / development.0).ln().abs();
                off(a).total_cmp(&off(b))
            })
            .unwrap_or(0)
    }

    /// Whether `other` has the same gears, if perhaps over another real gear.
    #[must_use]
    pub fn same_gears(&self, other: &Self) -> bool {
        self.count == other.count
            && self.wheel == other.wheel
            && (0..self.count).all(|gear| self.teeth(gear) == other.teeth(gear))
    }

    /// Whether the trainer cannot brake `gear` as the road would ([`trainer_limited`]).
    #[must_use]
    pub fn limited_in(&self, road: SimulationParameters, gear: usize, mass_scale: f64) -> bool {
        trainer_limited(road, self.development(gear).0 / self.rollout.0, mass_scale)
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
        trainer_parameters(road, self.development(gear).0 / self.rollout.0, mass_scale)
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
    use orqwa_domain::bike::BikeKind;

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

    /// The default bike, 50/34 over 11–34, on a trainer's 50 × 14.
    fn road_gears() -> VirtualGears {
        VirtualGears::new(&Bike::default(), trainer_rollout(50, 14))
    }

    #[test]
    fn a_bikes_gears_run_from_inner_ring_on_largest_cog_to_outer_ring_on_smallest() {
        let gears = road_gears();

        assert_eq!(gears.count(), 24, "two chainrings, twelve cogs");
        assert_eq!(
            gears.teeth(0),
            GearTeeth {
                chainring: 34,
                cog: 34
            }
        );
        assert_eq!(
            gears.teeth(23),
            GearTeeth {
                chainring: 50,
                cog: 11
            }
        );
        assert!((1..24).all(|gear| gears.ratio(gear) >= gears.ratio(gear - 1)));
        // 50 × 14 itself.
        assert_eq!(
            gears.teeth(gears.neutral()),
            GearTeeth {
                chainring: 50,
                cog: 14
            }
        );
    }

    #[test]
    fn the_derailleurs_shift_one_chainring_or_one_cog_and_stop_at_the_ends() {
        let gears = road_gears();
        let teeth = |gear: Option<usize>| gear.map(|gear| gears.teeth(gear));
        let on = |chainring, cog| GearTeeth { chainring, cog };
        let start = (0..24)
            .find(|&gear| gears.teeth(gear) == on(34, 17))
            .unwrap();

        assert_eq!(teeth(gears.chainring_shift(start, true)), Some(on(50, 17)));
        assert_eq!(
            gears.chainring_shift(start, false),
            None,
            "no ring inside 34"
        );
        assert_eq!(teeth(gears.cog_shift(start, true)), Some(on(34, 19)));
        assert_eq!(teeth(gears.cog_shift(start, false)), Some(on(34, 15)));
        assert_eq!(gears.cog_shift(0, true), None, "no cog beyond 34");
        assert_eq!(gears.cog_shift(23, false), None, "none smaller than 11");
        assert_eq!(gears.position(23), (1, 0));
        assert_eq!(gears.chainrings(), &[34, 50]);
        assert_eq!(gears.cassette().len(), 12);
    }

    #[test]
    fn on_one_chainring_the_left_lever_shifts_the_cassette() {
        let bike = Bike {
            chainrings: vec![42],
            cassette: vec![10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 50],
            ..Bike::default()
        };
        let gears = VirtualGears::new(&bike, trainer_rollout(42, 18));
        let start = 5;

        assert_eq!(
            gears.chainring_shift(start, true),
            gears.cog_shift(start, false)
        );
        assert_eq!(
            gears.chainring_shift(start, true),
            Some(start + 1),
            "outward: harder"
        );
        assert_eq!(
            gears.chainring_shift(start, false),
            Some(start - 1),
            "inward: easier"
        );
        assert_eq!(
            gears.chainring_shift(11, true),
            None,
            "none smaller than 10"
        );
        assert_eq!(gears.chainring_shift(0, false), None, "none larger than 50");
    }

    #[test]
    fn a_single_chainring_bike_has_a_gear_per_cog() {
        let bike = Bike {
            chainrings: vec![42],
            cassette: vec![10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 50],
            ..Bike::default()
        };

        let gears = VirtualGears::new(&bike, trainer_rollout(42, 18));

        assert_eq!(gears.count(), 12);
        assert_eq!(gears.teeth(0).cog, 50);
        assert_eq!(gears.teeth(gears.neutral()).cog, 18);
    }

    #[test]
    fn a_bigger_wheel_rolls_further_in_the_same_gear() {
        let mountain = Bike {
            wheel_circumference: Meters(2.288),
            ..Bike::default()
        };
        let road = road_gears();

        let gears = VirtualGears::new(&mountain, trainer_rollout(50, 14));

        let longer = gears.development(10).0 / road.development(10).0;
        assert!((longer - 2.288 / 2.105).abs() < 1e-12);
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
        let gears = road_gears();
        let mut road = RiderSetup::default().simulation_parameters(GradePercent(12.0));
        road.wind_speed = MetersPerSecond(3.0);
        let mass = 83.0;
        for v in [2.0, 8.0] {
            for gear in [3, gears.neutral(), 16] {
                let r = gears.ratio(gear) / (50.0 / 14.0);
                assert!((r - gears.development(gear).0 / gears.rollout().0).abs() < 1e-12);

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

    /// A 50/34 over Shimano's 11-34 twelve-speed, its front shifting as `shifting` has it.
    fn compact(shifting: FrontShifting) -> VirtualGears {
        let bike = Bike {
            shifting,
            ..Bike::default()
        };
        VirtualGears::new(&bike, trainer_rollout(42, 18))
    }

    fn gear(gears: &VirtualGears, chainring: u8, cog: u8) -> usize {
        (0..gears.count())
            .find(|&g| gears.teeth(g) == GearTeeth { chainring, cog })
            .unwrap()
    }

    fn teeth(chainring: u8, cog: u8) -> GearTeeth {
        GearTeeth { chainring, cog }
    }

    #[test]
    fn a_synchronized_shift_changes_chainring_at_its_shift_points_and_compensates() {
        // R386, as Di2's synchronized shift: one real cog at a time (50 × 15 easier is 50 × 17,
        // the cassette has no 16); harder from the small ring's shift point, the 14, the front
        // goes up and the rear two cogs larger; easier from the big ring's, the 24, the front
        // goes down and the rear two cogs smaller.
        let gears = compact(FrontShifting::Synchronized);
        let shift = |chainring, cog, harder| {
            gears
                .synchronized_shift(gear(&gears, chainring, cog), harder)
                .map(|g| gears.teeth(g))
        };

        assert_eq!(shift(50, 15, false), Some(teeth(50, 17)));
        assert_eq!(shift(50, 21, false), Some(teeth(50, 24)));
        assert_eq!(shift(50, 24, false), Some(teeth(34, 19)));
        assert_eq!(shift(34, 15, true), Some(teeth(34, 14)));
        assert_eq!(shift(34, 14, true), Some(teeth(50, 17)));
        assert_eq!(shift(50, 11, true), None);
        assert_eq!(shift(34, 34, false), None);
    }

    #[test]
    fn synchronized_shifts_run_every_gear_one_way_without_crossing() {
        let gears = compact(FrontShifting::Synchronized);
        for (from, harder, to) in [((34, 34), true, (50, 11)), ((50, 11), false, (34, 34))] {
            let mut ridden = gear(&gears, from.0, from.1);
            let mut front_changes = 0;
            while let Some(next) = gears.synchronized_shift(ridden, harder) {
                assert_eq!(
                    gears.ratio(next) > gears.ratio(ridden),
                    harder,
                    "each the way asked"
                );
                let (ring, cog) = gears.position(next);
                let crossed = if ring == 0 { cog < 3 } else { cog > 8 };
                assert!(!crossed, "{:?} is cross-chained", gears.teeth(next));
                front_changes += usize::from(gears.position(ridden).0 != ring);
                ridden = next;
            }
            assert_eq!(gears.teeth(ridden), teeth(to.0, to.1));
            assert_eq!(front_changes, 1, "the front changes once each way");
        }
    }

    #[test]
    fn each_mode_shifts_the_front_and_rear_as_its_groupset_does() {
        let front = |mode| {
            let gears = compact(mode);
            gears
                .front_shift(gear(&gears, 50, 17), false)
                .map(|g| gears.teeth(g))
        };
        let rear = |mode| {
            let gears = compact(mode);
            gears
                .rear_shift(gear(&gears, 50, 24), true)
                .map(|g| gears.teeth(g))
        };

        assert_eq!(front(FrontShifting::Manual), Some(teeth(34, 17)));
        assert_eq!(front(FrontShifting::Compensating), Some(teeth(34, 14)));
        assert_eq!(front(FrontShifting::Synchronized), Some(teeth(34, 14)));
        assert_eq!(rear(FrontShifting::Manual), Some(teeth(50, 27)));
        assert_eq!(rear(FrontShifting::Compensating), Some(teeth(50, 27)));
        assert_eq!(rear(FrontShifting::Synchronized), Some(teeth(34, 19)));
    }

    #[test]
    fn a_ride_starts_on_the_outer_chainring_not_cross_chained() {
        // A 46/33 over Shimano's 11-36 behind a Zwift Ride's 42 over a Zwift Cog's 18 (R385):
        // 33 × 14 rolls nearest, but on the inner ring and a small cog. 46 × 19 starts.
        let bike = Bike {
            chainrings: vec![33, 46],
            cassette: vec![11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32, 36],
            ..Bike::default()
        };
        let gears = VirtualGears::new(&bike, trainer_rollout(42, 18));

        assert_eq!(gears.teeth(gears.nearest(gears.rollout())).cog, 14);
        assert_eq!(
            gears.teeth(gears.neutral()),
            GearTeeth {
                chainring: 46,
                cog: 19
            }
        );
    }

    #[test]
    fn a_calibrated_trainer_rolls_its_measured_gear() {
        // 42 × 18 on the virtual wheel rolls 4.91 m a crank turn.
        let rollout = Meters(42.0 / 18.0 * WHEEL_CIRCUMFERENCE.0);

        let gears = VirtualGears::new(&Bike::default(), rollout);

        // 50 × 21 rolls 5.01 m: the nearest on the outer chainring.
        let neutral = gears.development(gears.neutral()).0;
        assert!((neutral / rollout.0).ln().abs() < 0.05, "{neutral}");
        assert_eq!(gears.teeth(gears.neutral()).chainring, 50);
    }

    #[test]
    fn the_hardest_gears_stay_within_what_ftms_can_send() {
        let gears = VirtualGears::new(&Bike::default(), trainer_rollout(34, 14));
        let road = RiderSetup::default().simulation_parameters(GradePercent(8.0));

        let hardest = gears.in_gear(road, gears.count() - 1, 1.0);

        assert!(
            hardest.crr <= MAX_CRR && hardest.cw.0 <= MAX_CW,
            "{hardest:?}"
        );
        assert!(
            !gears.limited_in(road, 0, 1.0),
            "the easiest gear brakes as the road"
        );
        // Over a trainer's 34 × 28 the hardest gear is 3.7 times as long: its wind (r³·Cw)
        // is beyond what FTMS can carry.
        let low = VirtualGears::new(&Bike::default(), trainer_rollout(34, 28));
        assert!(low.limited_in(road, low.count() - 1, 1.0));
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
    fn the_default_bike_rides_as_before_bikes_existed() {
        let setup = RiderSetup::on_bike(Kilograms(75.0), &Bike::default());
        assert_eq!(setup, RiderSetup::default());
    }

    #[test]
    fn knobbly_tyres_cost_speed_on_tarmac() {
        let kmh = |kind| {
            let bike = Bike {
                kind,
                ..Bike::default()
            };
            settled_kmh_in(&RiderSetup::on_bike(Kilograms(75.0), &bike), 200.0, 0.0)
        };

        let (road, gravel, mountain) = (
            kmh(BikeKind::Road),
            kmh(BikeKind::Gravel),
            kmh(BikeKind::Mountain),
        );

        assert!(
            road > gravel && gravel > mountain,
            "{road} {gravel} {mountain}"
        );
    }

    /// A rider of 90 kg on an 8 kg bike, sitting as in `position`.
    fn sitting(position: RidingPosition) -> RiderSetup {
        let bike = Bike {
            position,
            ..Bike::default()
        };
        RiderSetup::on_bike(Kilograms(90.0), &bike)
    }

    #[test]
    fn a_lower_position_is_faster_on_the_flat() {
        let kmh = |position| settled_kmh_in(&sitting(position), 200.0, 0.0);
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
        let kmh = |position| settled_kmh_in(&sitting(position), 200.0, 8.0);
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
