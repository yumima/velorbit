//! Copying a rider between devices (R423) as the page shows it.

use godot::prelude::*;
use orqwa_app::App;
use orqwa_app::copying::{
    Change, CopyView, Difference, Ending, Fingerprint, Part, Problem, Stage, Target, Value,
};

/// The page: `stage` ("searching", "connecting", "comparing" or "paired"), the names of the
/// `devices` found and their `ids` for [`device`], the `code` to compare and whether it is `confirmed` here, the `other`
/// device's name, whose setup it sent (`rider`, "" before it did), `received` to compare again,
/// `offered`, `taken_there`, `can_undo` and `ending` and `problem`, "" for none.
pub(crate) fn view(view: &CopyView) -> VarDictionary {
    let (stage, code, confirmed) = match view.stage {
        Stage::Searching => ("searching", 0, false),
        Stage::Connecting => ("connecting", 0, false),
        Stage::Comparing { code, confirmed } => ("comparing", code, confirmed),
        Stage::Paired => ("paired", 0, false),
    };
    let devices: PackedStringArray = view
        .devices
        .iter()
        .map(|d| GString::from(&d.name))
        .collect();
    let ids: PackedStringArray = view.devices.iter().map(|d| id(d.pin)).collect();
    vdict! {
        "stage" => stage,
        "code" => i64::from(code),
        "confirmed" => confirmed,
        "devices" => &devices,
        "ids" => &ids,
        "other" => view.other.as_str(),
        "rider" => view.rider.as_deref().unwrap_or_default(),
        "received" => i64::from(view.received),
        "offered" => view.offered,
        "taken_there" => view.taken_there,
        "can_undo" => view.can_undo,
        "ending" => match view.ending {
            None | Some(Ending::Here) => "",
            Some(Ending::There) => "there",
            Some(Ending::Unreachable) => "unreachable",
            Some(Ending::Lost) => "lost",
        },
        "problem" => match view.problem {
            None => "",
            Some(Problem::Newer) => "newer",
            Some(Problem::Damaged) => "damaged",
        },
    }
}

fn id(pin: Fingerprint) -> GString {
    let hex: Vec<String> = pin.0.iter().map(|byte| format!("{byte:02x}")).collect();
    GString::from(&hex.concat())
}

/// The device [`view`] gives the `id`.
pub(crate) fn device(view: &CopyView, wanted: &GString) -> Option<Fingerprint> {
    view.devices
        .iter()
        .map(|d| d.pin)
        .find(|pin| id(*pin) == *wanted)
}

/// A change: its `part` for [`part`], its `kind` ("rider", "preferences", "bike", "hud" or
/// "buttons"), a bike's `name`, whether it is `new`, and its `differences`, each a `field` with
/// its values `here` and `there` (null where they have no short form); weights in kg are told by
/// `mass`.
pub(crate) fn change(app: &App, change: &Change) -> VarDictionary {
    let (part, kind, name) = match change.part {
        Part::Rider => ("rider".to_owned(), "rider", None),
        Part::Preferences => ("preferences".to_owned(), "preferences", None),
        Part::Bike(i) => (format!("bike:{i}"), "bike", app.copied_bike_name(i)),
        Part::Hud => ("hud".to_owned(), "hud", None),
        Part::Buttons => ("buttons".to_owned(), "buttons", None),
    };
    let differences: VarArray = change
        .differences
        .iter()
        .map(|d| difference(d).to_variant())
        .collect();
    vdict! {
        "part" => part.as_str(),
        "kind" => kind,
        "name" => name.unwrap_or_default(),
        "new" => change.new,
        "differences" => &differences,
    }
}

fn difference(difference: &Difference) -> VarDictionary {
    let value = |value: &Value| match value {
        Value::Mass(mass) => mass.0.to_variant(),
        Value::Number(number) => number.to_variant(),
        Value::Name(name) => name.to_variant(),
        Value::Unshown => Variant::nil(),
    };
    vdict! {
        "field" => difference.field,
        "mass" => matches!(difference.here, Value::Mass(_)),
        "here" => &value(&difference.here),
        "there" => &value(&difference.there),
    }
}

/// The part [`change`] names `part`.
pub(crate) fn part(part: &str) -> Option<Part> {
    match part {
        "rider" => Some(Part::Rider),
        "preferences" => Some(Part::Preferences),
        "hud" => Some(Part::Hud),
        "buttons" => Some(Part::Buttons),
        _ => part.strip_prefix("bike:")?.parse().ok().map(Part::Bike),
    }
}

/// The rider with the id `target`, "" for a new one.
pub(crate) fn target(target: &GString) -> Target {
    if target.is_empty() {
        Target::New
    } else {
        Target::Rider(target.to_string())
    }
}
