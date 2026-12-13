//! The rider's bikes (R376): what the ride simulates, as distinct from the trainer it runs on.
//! A bike's type sets how it rolls and how its rider can sit; its chainrings and cassette are
//! the gears it shifts.

use crate::units::{Kilograms, Meters};

/// How the rider sits on the bike (R373, R376): the lower, the less air they push for the same power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RidingPosition {
    /// Upright, hands on the bar's tops.
    Tops,
    /// Hands on the brake hoods: the usual road position, and the speeds from before R373.
    #[default]
    Hoods,
    /// Hands in the drops, back flatter.
    Drops,
    /// Forearms on aero bars, as on a time-trial bike.
    Aero,
}

/// What kind of bike it is: how its tyres roll and what bar its rider holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BikeKind {
    /// A road bike with drop bars.
    #[default]
    Road,
    /// An aero road bike: drop bars, deep wheels.
    Aero,
    /// A time-trial or triathlon bike: base bar and aero bars.
    TimeTrial,
    /// A gravel bike: drop bars, wide tyres.
    Gravel,
    /// A cyclocross bike: drop bars, knobbly tyres.
    Cyclocross,
    /// A mountain bike: flat bar, knobbly tyres.
    Mountain,
    /// A hybrid or city bike: flat bar.
    Hybrid,
}

impl BikeKind {
    /// Every kind, in the order to offer them.
    pub const ALL: [Self; 7] = [
        Self::Road,
        Self::Aero,
        Self::TimeTrial,
        Self::Gravel,
        Self::Cyclocross,
        Self::Mountain,
        Self::Hybrid,
    ];

    /// Its name in files and for the front end.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Road => "road",
            Self::Aero => "aero",
            Self::TimeTrial => "time_trial",
            Self::Gravel => "gravel",
            Self::Cyclocross => "cyclocross",
            Self::Mountain => "mountain",
            Self::Hybrid => "hybrid",
        }
    }

    /// The kind named `name` in files; `None` for an unknown one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// The rolling resistance of its usual tyres on smooth tarmac: narrow slicks roll about
    /// 0.004, wide gravel tyres 0.006, cyclocross knobs 0.007 and mountain-bike knobs 0.009, as
    /// roller tests of current tyres find. Typical, not exact: pressure and casing vary it more.
    #[must_use]
    pub fn rolling_resistance(self) -> f64 {
        match self {
            Self::Road | Self::Aero | Self::TimeTrial => 0.004,
            Self::Gravel | Self::Hybrid => 0.006,
            Self::Cyclocross => 0.007,
            Self::Mountain => 0.009,
        }
    }

    /// How its rider can sit: drop bars offer the tops, the hoods and the drops; a time-trial
    /// bike its base bar (as the hoods) and aero bars; a flat bar only upright (as the tops).
    #[must_use]
    pub fn positions(self) -> &'static [RidingPosition] {
        match self {
            Self::Road | Self::Aero | Self::Gravel | Self::Cyclocross => &[
                RidingPosition::Tops,
                RidingPosition::Hoods,
                RidingPosition::Drops,
            ],
            Self::TimeTrial => &[RidingPosition::Hoods, RidingPosition::Aero],
            Self::Mountain | Self::Hybrid => &[RidingPosition::Tops],
        }
    }

    /// The position its rider takes unless they choose: the hoods, the aero bars on a
    /// time-trial bike, upright on a flat bar.
    #[must_use]
    pub fn usual_position(self) -> RidingPosition {
        match self {
            Self::TimeTrial => RidingPosition::Aero,
            Self::Mountain | Self::Hybrid => RidingPosition::Tops,
            _ => RidingPosition::Hoods,
        }
    }
}

/// One of the rider's bikes.
#[derive(Debug, Clone, PartialEq)]
pub struct Bike {
    /// What the rider calls it.
    pub name: String,
    /// Its make, from [`BRANDS`] or the rider's own.
    pub brand: String,
    /// What kind of bike it is.
    pub kind: BikeKind,
    /// Its frame's colour, as red, green and blue.
    pub colour: [u8; 3],
    /// Its weight.
    pub mass: Kilograms,
    /// Its wheels' rolling circumference.
    pub wheel_circumference: Meters,
    /// How the rider sits on it; one of its kind's [`BikeKind::positions`].
    pub position: RidingPosition,
    /// Its chainrings' teeth, smallest first: one to three.
    pub chainrings: Vec<u8>,
    /// Its cassette's teeth, smallest first: one to thirteen cogs.
    pub cassette: Vec<u8>,
    /// Its cranks' length, from the pedal's axle to the bottom bracket's (R384). Kept with the
    /// bike as the rider set it up; the ride's speed does not depend on it.
    pub crank_length: Meters,
    /// How its front derailleur shifts (R386), as electronic groupsets offer; synchronized
    /// unless the rider chooses otherwise.
    pub shifting: FrontShifting,
}

/// How a bike's front derailleur shifts (R386): synchronized unless the rider chooses
/// otherwise, as electronic groupsets offer, or by hand as on any bike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrontShifting {
    /// The rider shifts front and rear, each on its own (R377).
    Manual,
    /// The rider shifts the front; the rear moves [`COMPENSATION`] cogs the other way at once,
    /// so the gear changes less: Shimano's semi-synchronized shift, SRAM's compensating mode.
    Compensating,
    /// The rider shifts the rear only; the front shifts at set cogs, the rear compensating:
    /// Shimano's synchronized shift, SRAM's sequential mode. The front can still be shifted by
    /// hand.
    #[default]
    Synchronized,
}

impl FrontShifting {
    /// Every mode, in the order to offer them.
    pub const ALL: [Self; 3] = [Self::Manual, Self::Compensating, Self::Synchronized];

    /// Its name in the bikes file and for the front end.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Compensating => "compensating",
            Self::Synchronized => "synchronized",
        }
    }

    /// The mode called `name`, if any.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
    }
}

/// How many cogs the rear moves when the front shifts on its own or with compensation: two, as
/// Shimano sets it unless the rider changes it.
pub const COMPENSATION: usize = 2;

impl Default for Bike {
    /// A road bike of 8 kg on 700×25c, a 50/34 compact over an 11–34 twelve-speed cassette on
    /// 172.5 mm cranks: as many current road bikes come, and close to ORQWA's speeds before
    /// bikes.
    fn default() -> Self {
        Self {
            name: "My bike".to_owned(),
            brand: String::new(),
            kind: BikeKind::Road,
            colour: [0x2b, 0x6c, 0xb0],
            mass: Kilograms(8.0),
            wheel_circumference: Meters(2.105),
            position: RidingPosition::Hoods,
            chainrings: vec![34, 50],
            cassette: vec![11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30, 34],
            crank_length: Meters(0.1725),
            shifting: FrontShifting::Synchronized,
        }
    }
}

/// Teeth a chainring can have.
pub const CHAINRING_TEETH: std::ops::RangeInclusive<u8> = 20..=60;
/// Teeth a cog can have.
pub const COG_TEETH: std::ops::RangeInclusive<u8> = 9..=60;
/// Wheel circumferences, in metres, from a 16-inch folding bike's to a 29er with wide tyres.
pub const WHEEL_CIRCUMFERENCES: std::ops::RangeInclusive<f64> = 1.2..=2.5;
/// Bike weights, in kilograms.
pub const BIKE_MASSES: std::ops::RangeInclusive<f64> = 3.0..=40.0;
/// Crank lengths, in metres, from children's bikes' to the longest made for tall riders.
pub const CRANK_LENGTHS: std::ops::RangeInclusive<f64> = 0.110..=0.200;
/// Crank lengths as cranks are sold, in metres, shortest first.
pub const CRANK_PRESETS: [f64; 8] = [0.160, 0.165, 0.1675, 0.170, 0.1725, 0.175, 0.1775, 0.180];

impl Bike {
    /// The bike made whole: teeth within reach and in order, one to three chainrings and one to
    /// thirteen cogs, a position its kind offers, a wheel, weight and cranks within bounds. What cannot
    /// be mended falls back to the default bike's.
    #[must_use]
    pub fn sane(mut self) -> Self {
        let defaults = Self::default();
        self.chainrings = teeth(&self.chainrings, CHAINRING_TEETH, 3)
            .unwrap_or_else(|| defaults.chainrings.clone());
        self.cassette =
            teeth(&self.cassette, COG_TEETH, 13).unwrap_or_else(|| defaults.cassette.clone());
        if !self.kind.positions().contains(&self.position) {
            self.position = self.kind.usual_position();
        }
        if !WHEEL_CIRCUMFERENCES.contains(&self.wheel_circumference.0) {
            self.wheel_circumference = defaults.wheel_circumference;
        }
        if !BIKE_MASSES.contains(&self.mass.0) {
            self.mass = defaults.mass;
        }
        if !CRANK_LENGTHS.contains(&self.crank_length.0) {
            self.crank_length = defaults.crank_length;
        }
        if self.name.trim().is_empty() {
            self.name = defaults.name;
        }
        self
    }
}

/// `teeth` within `range`, distinct and smallest first, at most `most` of them; `None` if none
/// are left.
fn teeth(teeth: &[u8], range: std::ops::RangeInclusive<u8>, most: usize) -> Option<Vec<u8>> {
    let mut kept: Vec<u8> = teeth
        .iter()
        .copied()
        .filter(|t| range.contains(t))
        .collect();
    kept.sort_unstable();
    kept.dedup();
    // Too many: keep the ends and the ones between evenly, as a shorter cassette would.
    if kept.len() > most {
        let last = kept.len() - 1;
        kept = (0..most)
            .map(|i| kept[(i * last + (most - 1) / 2) / (most - 1).max(1)])
            .collect();
    }
    (!kept.is_empty()).then_some(kept)
}

/// A drivetrain part to choose from: its name as shown and its teeth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    /// As the rider knows it.
    pub name: &'static str,
    /// Smallest first.
    pub teeth: &'static [u8],
}

/// Chainrings as bikes come with them, largest gearing first.
pub const CHAINRINGS: [Preset; 13] = [
    Preset {
        name: "53/39",
        teeth: &[39, 53],
    },
    Preset {
        name: "52/36",
        teeth: &[36, 52],
    },
    Preset {
        name: "50/34",
        teeth: &[34, 50],
    },
    Preset {
        name: "48/35",
        teeth: &[35, 48],
    },
    Preset {
        name: "46/33",
        teeth: &[33, 46],
    },
    Preset {
        name: "48/31",
        teeth: &[31, 48],
    },
    Preset {
        name: "43/30",
        teeth: &[30, 43],
    },
    Preset {
        name: "1× 46",
        teeth: &[46],
    },
    Preset {
        name: "1× 44",
        teeth: &[44],
    },
    Preset {
        name: "1× 42",
        teeth: &[42],
    },
    Preset {
        name: "1× 40",
        teeth: &[40],
    },
    Preset {
        name: "1× 38",
        teeth: &[38],
    },
    Preset {
        name: "1× 36",
        teeth: &[36],
    },
];

/// Cassettes as they are sold, their cogs as the makers list them.
pub const CASSETTES: [Preset; 19] = [
    Preset {
        name: "Shimano 11-28, 11-speed",
        teeth: &[11, 12, 13, 14, 15, 17, 19, 21, 23, 25, 28],
    },
    Preset {
        name: "Shimano 11-30, 11-speed",
        teeth: &[11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30],
    },
    Preset {
        name: "Shimano 11-32, 11-speed",
        teeth: &[11, 12, 13, 14, 16, 18, 20, 22, 25, 28, 32],
    },
    Preset {
        name: "Shimano 11-34, 11-speed",
        teeth: &[11, 13, 15, 17, 19, 21, 23, 25, 27, 30, 34],
    },
    Preset {
        name: "Shimano 11-30, 12-speed",
        teeth: &[11, 12, 13, 14, 15, 16, 17, 19, 21, 24, 27, 30],
    },
    Preset {
        name: "Shimano 11-34, 12-speed",
        teeth: &[11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30, 34],
    },
    Preset {
        name: "Shimano 11-36, 12-speed",
        teeth: &[11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32, 36],
    },
    Preset {
        name: "Shimano MTB/GRX 10-45, 12-speed",
        teeth: &[10, 12, 14, 16, 18, 21, 24, 28, 33, 37, 41, 45],
    },
    Preset {
        name: "Shimano MTB/GRX 10-51, 12-speed",
        teeth: &[10, 12, 14, 16, 18, 21, 24, 28, 33, 39, 45, 51],
    },
    Preset {
        name: "SunRace 11-51, 12-speed",
        teeth: &[11, 13, 15, 17, 19, 21, 24, 28, 33, 39, 45, 51],
    },
    Preset {
        name: "SRAM 10-28, 12-speed",
        teeth: &[10, 11, 12, 13, 14, 15, 16, 17, 19, 21, 24, 28],
    },
    Preset {
        name: "SRAM 10-30, 12-speed",
        teeth: &[10, 11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30],
    },
    Preset {
        name: "SRAM 10-33, 12-speed",
        teeth: &[10, 11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 33],
    },
    Preset {
        name: "SRAM 10-36, 12-speed",
        teeth: &[10, 11, 12, 13, 15, 17, 19, 21, 24, 28, 32, 36],
    },
    Preset {
        name: "SRAM XPLR 10-44, 12-speed",
        teeth: &[10, 11, 13, 15, 17, 19, 21, 24, 28, 32, 38, 44],
    },
    Preset {
        name: "SRAM Eagle 10-50",
        teeth: &[10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 50],
    },
    Preset {
        name: "SRAM Eagle 10-52",
        teeth: &[10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 52],
    },
    Preset {
        name: "Campagnolo 11-29, 12-speed",
        teeth: &[11, 12, 13, 14, 15, 16, 17, 19, 21, 23, 26, 29],
    },
    Preset {
        name: "Campagnolo Ekar 9-42, 13-speed",
        teeth: &[9, 10, 11, 12, 13, 14, 16, 18, 21, 25, 30, 36, 42],
    },
];

/// A tyre size to choose from: its name and its rolling circumference.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tyre {
    /// As printed on its sidewall.
    pub name: &'static str,
    /// Rolling circumference.
    pub circumference: Meters,
}

/// Tyre sizes with the circumferences bike computers use for them.
pub const TYRES: [Tyre; 11] = [
    Tyre {
        name: "700×23c",
        circumference: Meters(2.096),
    },
    Tyre {
        name: "700×25c",
        circumference: Meters(2.105),
    },
    Tyre {
        name: "700×28c",
        circumference: Meters(2.136),
    },
    Tyre {
        name: "700×32c",
        circumference: Meters(2.155),
    },
    Tyre {
        name: "700×35c",
        circumference: Meters(2.168),
    },
    Tyre {
        name: "700×38c",
        circumference: Meters(2.180),
    },
    Tyre {
        name: "700×40c",
        circumference: Meters(2.200),
    },
    Tyre {
        name: "700×45c",
        circumference: Meters(2.242),
    },
    Tyre {
        name: "29×2.1",
        circumference: Meters(2.288),
    },
    Tyre {
        name: "29×2.3",
        circumference: Meters(2.326),
    },
    Tyre {
        name: "27.5×2.25",
        circumference: Meters(2.148),
    },
];

/// Bike makes to choose from; riders may name another.
pub const BRANDS: [&str; 26] = [
    "3T",
    "Argon 18",
    "Bianchi",
    "BMC",
    "Cannondale",
    "Canyon",
    "Cervélo",
    "Colnago",
    "Cube",
    "Factor",
    "Felt",
    "Giant",
    "Lapierre",
    "Liv",
    "Look",
    "Merida",
    "Open",
    "Orbea",
    "Pinarello",
    "Ridley",
    "Santa Cruz",
    "Scott",
    "Specialized",
    "Time",
    "Trek",
    "Wilier",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_presets_are_whole_bikes_parts() {
        for preset in CHAINRINGS.iter().chain(CASSETTES.iter()) {
            let range = if CHAINRINGS.contains(preset) {
                CHAINRING_TEETH
            } else {
                COG_TEETH
            };
            assert!(
                preset.teeth.windows(2).all(|w| w[0] < w[1]),
                "{}",
                preset.name
            );
            assert!(
                preset.teeth.iter().all(|t| range.contains(t)),
                "{}",
                preset.name
            );
        }
        for cassette in CASSETTES {
            // Each names its smallest and largest cog, and how many it has where it says.
            let (first, last) = (cassette.teeth[0], cassette.teeth[cassette.teeth.len() - 1]);
            assert!(
                cassette.name.contains(&format!("{first}-{last}")),
                "{}",
                cassette.name
            );
            if let Some(speeds) = cassette.name.split(", ").nth(1) {
                assert_eq!(
                    speeds,
                    format!("{}-speed", cassette.teeth.len()),
                    "{}",
                    cassette.name
                );
            }
        }
        for tyre in TYRES {
            assert!(WHEEL_CIRCUMFERENCES.contains(&tyre.circumference.0));
        }
    }

    #[test]
    fn a_bike_is_mended_into_one_that_rides() {
        let bike = Bike {
            kind: BikeKind::Mountain,
            position: RidingPosition::Drops,
            chainrings: vec![50, 0, 34, 34, 50, 80],
            cassette: vec![],
            mass: Kilograms(-2.0),
            crank_length: Meters(1.725),
            name: "  ".to_owned(),
            ..Bike::default()
        }
        .sane();

        assert_eq!(bike.chainrings, vec![34, 50]);
        assert_eq!(
            bike.cassette,
            Bike::default().cassette,
            "none left: the default's"
        );
        assert_eq!(
            bike.position,
            RidingPosition::Tops,
            "a flat bar sits upright"
        );
        assert_eq!(bike.mass, Kilograms(8.0));
        assert_eq!(
            bike.crank_length,
            Meters(0.1725),
            "a length in millimetres read as metres"
        );
        assert_eq!(bike.name, "My bike");
    }

    #[test]
    fn too_many_cogs_keep_both_ends() {
        let many: Vec<u8> = (11..=30).collect();

        let kept = teeth(&many, COG_TEETH, 13).unwrap();

        assert_eq!(kept.len(), 13);
        assert_eq!((kept[0], kept[12]), (11, 30));
        assert!(kept.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn every_crank_length_on_the_list_is_one_a_bike_keeps() {
        for length in CRANK_PRESETS {
            assert!(CRANK_LENGTHS.contains(&length));
        }
    }

    #[test]
    fn a_wide_range_gravel_drivetrain_is_on_the_list() {
        // The Canyon Grizl CF 8 that asked for it (R384): a 40 ring over SunRace's 11-51.
        assert!(CHAINRINGS.iter().any(|p| p.teeth == [40]));
        assert!(CASSETTES.iter().any(|p| p.teeth.first() == Some(&11)
            && p.teeth.last() == Some(&51)
            && p.teeth.len() == 12));
    }

    #[test]
    fn every_shifting_mode_has_a_name_that_reads_back() {
        for mode in FrontShifting::ALL {
            assert_eq!(FrontShifting::from_name(mode.name()), Some(mode));
        }
    }

    #[test]
    fn every_kind_has_its_usual_position_and_a_name_that_reads_back() {
        for kind in BikeKind::ALL {
            assert!(kind.positions().contains(&kind.usual_position()));
            assert_eq!(BikeKind::from_name(kind.name()), Some(kind));
        }
    }
}
