//! Bikes as the front end sees them (R376): dictionaries in, dictionaries out.

use godot::prelude::*;
use orqwa_app::StoredBike;
use orqwa_domain::bike::{
    BIKE_MASSES, BRANDS, Bike, BikeKind, CASSETTES, CHAINRING_TEETH, CHAINRINGS, COG_TEETH,
    CRANK_LENGTHS, CRANK_PRESETS, FrontShifting, RidingPosition, TYRES, WHEEL_CIRCUMFERENCES,
};
use orqwa_domain::units::{Kilograms, Meters};

/// The name a riding position goes by in dictionaries.
fn position_name(position: RidingPosition) -> &'static str {
    match position {
        RidingPosition::Tops => "tops",
        RidingPosition::Hoods => "hoods",
        RidingPosition::Drops => "drops",
        RidingPosition::Aero => "aero",
    }
}

fn position(name: &str) -> Option<RidingPosition> {
    [
        RidingPosition::Tops,
        RidingPosition::Hoods,
        RidingPosition::Drops,
        RidingPosition::Aero,
    ]
    .into_iter()
    .find(|p| position_name(*p) == name)
}

fn teeth_array(teeth: &[u8]) -> PackedInt32Array {
    teeth.iter().map(|t| i32::from(*t)).collect()
}

/// A bike as `bikes()` lists it: `id`, `name`, `brand`, `kind`, `colour`, `mass_kg`,
/// `wheel_circumference_m`, `position`, `chainrings` and `cassette` (teeth, smallest first),
/// `crank_length_m`, `shifting` (`manual`, `compensating` or `synchronized`), `gears` (how
/// many) and `active`.
pub(crate) fn bike_dict(stored: &StoredBike, active: bool) -> VarDictionary {
    let bike = &stored.bike;
    let [r, g, b] = bike.colour;
    vdict! {
        "id" => stored.id.as_str(),
        "name" => bike.name.as_str(),
        "brand" => bike.brand.as_str(),
        "kind" => bike.kind.name(),
        "colour" => Color::from_rgba8(r, g, b, 255),
        "mass_kg" => bike.mass.0,
        "wheel_circumference_m" => bike.wheel_circumference.0,
        "position" => position_name(bike.position),
        "chainrings" => &teeth_array(&bike.chainrings),
        "cassette" => &teeth_array(&bike.cassette),
        "crank_length_m" => bike.crank_length.0,
        "shifting" => bike.shifting.name(),
        "gears" => i64::try_from(bike.chainrings.len() * bike.cassette.len()).unwrap_or(0),
        "active" => active,
    }
}

fn teeth_of(data: &VarDictionary, key: &str) -> Vec<u8> {
    data.get(key)
        .and_then(|v| v.try_to::<PackedInt32Array>().ok())
        .map(|teeth| {
            teeth
                .as_slice()
                .iter()
                .filter_map(|t| u8::try_from(*t).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// A bike from a dictionary shaped like `bike_dict`'s, made whole ([`Bike::sane`]).
pub(crate) fn bike_from(data: &VarDictionary) -> Bike {
    let defaults = Bike::default();
    let text = |key: &str| {
        data.get(key)
            .and_then(|v| v.try_to::<GString>().ok())
            .map(|v| v.to_string())
    };
    let number = |key: &str, default: f64| {
        data.get(key)
            .and_then(|v| v.try_to::<f64>().ok())
            .unwrap_or(default)
    };
    let kind = text("kind")
        .as_deref()
        .and_then(BikeKind::from_name)
        .unwrap_or_default();
    let colour = data
        .get("colour")
        .and_then(|v| v.try_to::<Color>().ok())
        .map_or(defaults.colour, |c| [c.r8(), c.g8(), c.b8()]);
    Bike {
        name: text("name").map_or(defaults.name, |n| n.trim().to_owned()),
        brand: text("brand")
            .map(|b| b.trim().to_owned())
            .unwrap_or_default(),
        kind,
        colour,
        mass: Kilograms(number("mass_kg", defaults.mass.0)),
        wheel_circumference: Meters(number(
            "wheel_circumference_m",
            defaults.wheel_circumference.0,
        )),
        position: text("position")
            .as_deref()
            .and_then(position)
            .unwrap_or_else(|| kind.usual_position()),
        chainrings: teeth_of(data, "chainrings"),
        cassette: teeth_of(data, "cassette"),
        crank_length: Meters(number("crank_length_m", defaults.crank_length.0)),
        shifting: text("shifting")
            .as_deref()
            .and_then(FrontShifting::from_name)
            .unwrap_or(defaults.shifting),
    }
    .sane()
}

/// What a bike can be made of, for the bike form: `brands`; `kinds`, each with `name`,
/// `positions` and `usual_position`; `chainrings` and `cassettes`, each with `name` and
/// `teeth`; `tyres` with `name` and `circumference_m`; `crank_lengths_m` as cranks are sold;
/// and the bounds `chainring_teeth`, `cog_teeth`, `mass_kg`, `wheel_circumference_m` and
/// `crank_length_m` as `[least, most]`.
pub(crate) fn choices() -> VarDictionary {
    let kinds: VarArray = BikeKind::ALL
        .iter()
        .map(|kind| {
            let positions: PackedStringArray = kind
                .positions()
                .iter()
                .map(|p| GString::from(position_name(*p)))
                .collect();
            vdict! {
                "name" => kind.name(),
                "positions" => &positions,
                "usual_position" => position_name(kind.usual_position()),
            }
            .to_variant()
        })
        .collect();
    let presets = |presets: &[orqwa_domain::bike::Preset]| -> VarArray {
        presets
            .iter()
            .map(|preset| {
                vdict! {
                    "name" => preset.name,
                    "teeth" => &teeth_array(preset.teeth),
                }
                .to_variant()
            })
            .collect()
    };
    let tyres: VarArray = TYRES
        .iter()
        .map(|tyre| {
            vdict! {
                "name" => tyre.name,
                "circumference_m" => tyre.circumference.0,
            }
            .to_variant()
        })
        .collect();
    let brands: PackedStringArray = BRANDS.iter().map(|b| GString::from(*b)).collect();
    let bounds = |least: f64, most: f64| PackedFloat64Array::from(&[least, most]);
    vdict! {
        "brands" => &brands,
        "kinds" => &kinds,
        "chainrings" => &presets(&CHAINRINGS),
        "cassettes" => &presets(&CASSETTES),
        "tyres" => &tyres,
        "chainring_teeth" => &bounds(
            f64::from(*CHAINRING_TEETH.start()),
            f64::from(*CHAINRING_TEETH.end()),
        ),
        "cog_teeth" => &bounds(f64::from(*COG_TEETH.start()), f64::from(*COG_TEETH.end())),
        "mass_kg" => &bounds(*BIKE_MASSES.start(), *BIKE_MASSES.end()),
        "wheel_circumference_m" => &bounds(
            *WHEEL_CIRCUMFERENCES.start(),
            *WHEEL_CIRCUMFERENCES.end(),
        ),
        "crank_lengths_m" => &PackedFloat64Array::from(&CRANK_PRESETS),
        "crank_length_m" => &bounds(*CRANK_LENGTHS.start(), *CRANK_LENGTHS.end()),
    }
}
