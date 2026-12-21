//! A rider's setup as one device sends it to another (R423, ADR 0110): their profile, bikes, HUD
//! layouts and shifter buttons. Not their account sign-ins, which are secrets, nor their paired
//! devices and trainers, whose identifiers can differ on another computer.
//!
//! A copy received is untrusted: every value is brought into range before it is compared or
//! kept. It changes nothing by itself: the rider chooses which [`Change`]s to take.

use std::collections::BTreeMap;
use std::path::Path;

use orqwa_domain::bike::Bike;
use orqwa_domain::profile::Profile;
use orqwa_domain::shifting::{ButtonMap, ControllerModel};
use orqwa_domain::units::{BeatsPerMinute, Kilograms, Watts};
use serde::{Deserialize, Serialize};

use crate::bikes::{self, BikeFile, Bikes, StoredBike};
use crate::profiles::{self, ButtonsFile, HudFile, ProfileError, ProfileFile};

/// The version of [`RiderCopy::encode`]'s format; raised when an earlier release would
/// misunderstand it.
pub const FORMAT: u32 = 1;
/// More bikes than any rider has, and few enough to list.
const MAX_BIKES: usize = 50;
const MAX_NAME_CHARS: usize = 64;
const MAX_METRICS: usize = 100;

/// Why a copy received cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum CopyError {
    /// A later release wrote it.
    #[error("the other device's velo^orbit is newer: format {0}")]
    Newer(u32),
    /// It is damaged, or not a rider's copy.
    #[error("not a rider's setup: {0}")]
    Invalid(#[from] serde_json::Error),
}

/// A rider's setup.
#[derive(Debug, Clone, PartialEq)]
pub struct RiderCopy {
    /// Who they are and how they like the app.
    pub profile: Profile,
    /// Their bikes; none before they set one up.
    pub bikes: Vec<Bike>,
    /// The position in `bikes` of the one they ride.
    pub active_bike: usize,
    hud: Option<HudFile>,
    buttons: Vec<(ControllerModel, ButtonMap)>,
}

#[derive(Serialize, Deserialize)]
struct CopyFile {
    format: u32,
    profile: ProfileFile,
    #[serde(default)]
    bikes: Vec<BikeFile>,
    #[serde(default)]
    active_bike: usize,
    #[serde(default)]
    hud: Option<HudFile>,
    #[serde(default)]
    buttons: BTreeMap<String, ButtonsFile>,
}

/// One thing the rider can take from a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// Name, weight, FTP, heart rate, zones and the like.
    Rider,
    /// Units, language and how the app looks and speaks.
    Preferences,
    /// The copy's bike at this position.
    Bike(usize),
    /// The figures shown while riding.
    Hud,
    /// What the shifters' buttons do.
    Buttons,
}

/// A value of a [`Difference`], for the front end to show.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A weight.
    Mass(Kilograms),
    /// Another number, in the field's own unit.
    Number(f64),
    /// A name, never translated.
    Name(String),
    /// Something with no short form, such as zones.
    Unshown,
}

/// A field that is not the same on both devices.
#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    /// The field's name for the front end, e.g. `ftp`.
    pub field: &'static str,
    /// Its value here.
    pub here: Value,
    /// Its value in the copy.
    pub there: Value,
}

/// A part of a copy that differs from what the rider has here.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// What to take.
    pub part: Part,
    /// Whether there is nothing here it replaces: a bike this device does not have.
    pub new: bool,
    /// The fields that differ; empty for a new bike and for parts told as a whole.
    pub differences: Vec<Difference>,
}

/// Whether `bikes` are the rider's own, rather than the one made for a rider who has set none
/// up: that one is not theirs to hand on, and gives way to a bike that is.
fn theirs(bikes: &Bikes) -> bool {
    bikes.set_up || bikes.bikes.len() > 1
}

/// Text from another device, fit to show and keep.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(MAX_NAME_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn sane_profile(mut profile: Profile) -> Profile {
    let defaults = Profile::default();
    // The ranges of the rider settings' form.
    let within = |value: f64, low: f64, high: f64, fallback: f64| {
        if value.is_finite() {
            value.clamp(low, high)
        } else {
            fallback
        }
    };
    profile.name = clean(&profile.name);
    if profile.name.is_empty() {
        profile.name = defaults.name;
    }
    profile.rider_mass = Kilograms(within(
        profile.rider_mass.0,
        30.0,
        200.0,
        defaults.rider_mass.0,
    ));
    profile.ftp = Watts(within(profile.ftp.0, 50.0, 600.0, defaults.ftp.0));
    profile.max_heart_rate = BeatsPerMinute(within(
        profile.max_heart_rate.0,
        100.0,
        230.0,
        defaults.max_heart_rate.0,
    ));
    let code = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    if profile.language.len() > 16 || !profile.language.chars().all(code) {
        profile.language = String::new();
    }
    profile.rides_per_week = profile.rides_per_week.map(|n| n.min(14));
    profile
}

fn sane_metrics(metrics: Vec<String>) -> Vec<String> {
    metrics
        .into_iter()
        .filter(|m| m.len() <= MAX_NAME_CHARS && m.is_ascii())
        .take(MAX_METRICS)
        .collect()
}

impl RiderCopy {
    /// The setup of the rider `id` on this device.
    ///
    /// # Errors
    /// If the rider's profile cannot be read.
    pub fn read(data_dir: &Path, id: &str) -> Result<Self, ProfileError> {
        let stored = bikes::bikes(data_dir, id);
        let active_bike = stored
            .bikes
            .iter()
            .position(|b| b.id == stored.active)
            .unwrap_or(0);
        Ok(Self {
            profile: profiles::load(data_dir, id)?,
            bikes: if theirs(&stored) {
                stored.bikes.into_iter().map(|b| b.bike).collect()
            } else {
                Vec::new()
            },
            active_bike,
            hud: profiles::hud_file(data_dir, id),
            buttons: ControllerModel::ALL
                .map(|model| (model, profiles::button_map(data_dir, id, model)))
                .to_vec(),
        })
    }

    /// What a rider new to a device starts from, to compare a copy with.
    #[must_use]
    pub fn blank() -> Self {
        Self {
            profile: Profile::default(),
            bikes: Vec::new(),
            active_bike: 0,
            hud: None,
            buttons: ControllerModel::ALL
                .map(|model| (model, model.default_buttons()))
                .to_vec(),
        }
    }

    /// The copy as bytes to send.
    ///
    /// # Errors
    /// Never for a rider's setup, but the encoder is fallible.
    pub fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        let bike = |bike: &Bike| {
            BikeFile::from(&StoredBike {
                id: String::new(),
                bike: bike.clone(),
            })
        };
        serde_json::to_vec(&CopyFile {
            format: FORMAT,
            profile: ProfileFile::from(&self.profile),
            bikes: self.bikes.iter().map(bike).collect(),
            active_bike: self.active_bike,
            hud: self.hud.clone(),
            buttons: self
                .buttons
                .iter()
                .map(|(model, map)| (model.name().to_owned(), ButtonsFile::from(map)))
                .collect(),
        })
    }

    /// Reads a copy another device sent, every value brought into range.
    ///
    /// # Errors
    /// [`CopyError`] if it is not one this release understands.
    pub fn decode(bytes: &[u8]) -> Result<Self, CopyError> {
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        // Asked first: a later format may not read as this one.
        let Format { format } = serde_json::from_slice(bytes)?;
        if format > FORMAT {
            return Err(CopyError::Newer(format));
        }
        let file: CopyFile = serde_json::from_slice(bytes)?;
        let bikes: Vec<Bike> = file
            .bikes
            .into_iter()
            .take(MAX_BIKES)
            .map(|bike| {
                let mut bike = bike.into_stored().bike;
                bike.name = clean(&bike.name);
                bike.brand = clean(&bike.brand);
                bike.sane()
            })
            .collect();
        Ok(Self {
            profile: sane_profile(file.profile.into_profile(0)),
            active_bike: file.active_bike.min(bikes.len().saturating_sub(1)),
            bikes,
            hud: file.hud.map(|hud| HudFile {
                metrics: sane_metrics(hud.metrics),
                workout_metrics: hud.workout_metrics.map(sane_metrics),
            }),
            buttons: ControllerModel::ALL
                .into_iter()
                .filter_map(|model| Some((model, file.buttons.get(model.name())?.map())))
                .collect(),
        })
    }

    /// What would change here, were `there` taken, in the order to show.
    #[must_use]
    pub fn changes(&self, there: &Self) -> Vec<Change> {
        let mut changes = Vec::new();
        let mut whole = |part, new, differences: Vec<Difference>| {
            changes.push(Change {
                part,
                new,
                differences,
            });
        };
        let rider = rider_differences(&self.profile, &there.profile);
        if !rider.is_empty() {
            whole(Part::Rider, false, rider);
        }
        let preferences = preference_differences(&self.profile, &there.profile);
        if !preferences.is_empty() {
            whole(Part::Preferences, false, preferences);
        }
        for (i, (bike, own)) in there.bikes.iter().zip(self.matches(there)).enumerate() {
            match own.map(|own| bike_differences(&self.bikes[own], bike)) {
                None => whole(Part::Bike(i), true, Vec::new()),
                Some(differences) if !differences.is_empty() => {
                    whole(Part::Bike(i), false, differences);
                }
                Some(_) => {}
            }
        }
        if there.hud.is_some() && self.hud != there.hud {
            whole(Part::Hud, false, Vec::new());
        }
        let own = |model| self.buttons.iter().find(|(m, _)| *m == model);
        if there
            .buttons
            .iter()
            .any(|(model, map)| own(*model).is_none_or(|(_, mine)| mine != map))
        {
            whole(Part::Buttons, false, Vec::new());
        }
        changes
    }

    /// For each bike of `there`, the position of the one here it is: the next with its name.
    /// Identifiers do not tell, as every device numbers its own.
    fn matches(&self, there: &Self) -> Vec<Option<usize>> {
        let mut taken = vec![false; self.bikes.len()];
        there
            .bikes
            .iter()
            .map(|bike| {
                let same = |own: &Bike| own.name.to_lowercase() == bike.name.to_lowercase();
                let found = (0..self.bikes.len()).find(|&i| !taken[i] && same(&self.bikes[i]))?;
                taken[found] = true;
                Some(found)
            })
            .collect()
    }
}

/// Whether two shares are the same as riders set them: files keep percentages, so the same zone
/// can differ in its last digits.
fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.0005)
}

struct Differences(Vec<Difference>);

impl Differences {
    fn add(&mut self, field: &'static str, differs: bool, here: Value, there: Value) {
        if differs {
            self.0.push(Difference { field, here, there });
        }
    }

    fn number(&mut self, field: &'static str, here: f64, there: f64) {
        let differs = (here - there).abs() >= 0.05;
        self.add(field, differs, Value::Number(here), Value::Number(there));
    }

    fn mass(&mut self, field: &'static str, here: Kilograms, there: Kilograms) {
        let differs = (here.0 - there.0).abs() >= 0.05;
        self.add(field, differs, Value::Mass(here), Value::Mass(there));
    }

    fn name(&mut self, field: &'static str, here: &str, there: &str) {
        let value = |text: &str| Value::Name(text.to_owned());
        self.add(field, here != there, value(here), value(there));
    }

    fn unshown(&mut self, field: &'static str, differs: bool) {
        self.add(field, differs, Value::Unshown, Value::Unshown);
    }
}

fn rider_differences(here: &Profile, there: &Profile) -> Vec<Difference> {
    let mut found = Differences(Vec::new());
    found.name("name", &here.name, &there.name);
    found.mass("weight", here.rider_mass, there.rider_mass);
    found.number("ftp", here.ftp.0, there.ftp.0);
    found.number(
        "max_heart_rate",
        here.max_heart_rate.0,
        there.max_heart_rate.0,
    );
    found.unshown("power_zones", !same(&here.power_zones, &there.power_zones));
    found.unshown(
        "heart_rate_zones",
        !same(&here.heart_rate_zones, &there.heart_rate_zones),
    );
    found.unshown("calories", here.calories != there.calories);
    found.number(
        "rides_per_week",
        f64::from(here.rides_per_week.unwrap_or(0)),
        f64::from(there.rides_per_week.unwrap_or(0)),
    );
    found.unshown("avatar", here.avatar != there.avatar);
    found.0
}

fn preference_differences(here: &Profile, there: &Profile) -> Vec<Difference> {
    let mut found = Differences(Vec::new());
    found.unshown("units", here.units != there.units);
    found.unshown("language", here.language != there.language);
    found.unshown("map_style", here.map_style != there.map_style);
    found.unshown("voice", here.voice != there.voice);
    found.unshown(
        "elevation_colours",
        here.gradient_colours != there.gradient_colours,
    );
    found.unshown("auto_pause", here.auto_pause != there.auto_pause);
    found.0
}

fn bike_differences(here: &Bike, there: &Bike) -> Vec<Difference> {
    let mut found = Differences(Vec::new());
    found.name("name", &here.name, &there.name);
    found.name("brand", &here.brand, &there.brand);
    found.mass("weight", here.mass, there.mass);
    found.unshown("kind", here.kind != there.kind);
    found.unshown("colour", here.colour != there.colour);
    found.unshown("position", here.position != there.position);
    found.unshown(
        "gears",
        here.chainrings != there.chainrings
            || here.cassette != there.cassette
            || here.shifting != there.shifting,
    );
    let wheel = here.wheel_circumference.0 - there.wheel_circumference.0;
    found.unshown("wheel", wheel.abs() >= 0.0005);
    let crank = here.crank_length.0 - there.crank_length.0;
    found.unshown("crank_length", crank.abs() >= 0.0001);
    found.0
}

/// `there`'s rider fields or preferences, or both, over `here`'s.
fn merged(here: &Profile, there: &Profile, rider: bool, preferences: bool) -> Profile {
    let mut profile = here.clone();
    if rider {
        profile = Profile {
            units: profile.units,
            language: profile.language,
            map_style: profile.map_style,
            voice: profile.voice,
            gradient_colours: profile.gradient_colours,
            auto_pause: profile.auto_pause,
            ..there.clone()
        };
    }
    if preferences {
        profile.units = there.units;
        profile.language.clone_from(&there.language);
        profile.map_style = there.map_style;
        profile.voice = there.voice;
        profile.gradient_colours = there.gradient_colours;
        profile.auto_pause = there.auto_pause;
    }
    profile
}

/// What taking a copy replaced, to put back.
#[derive(Debug, Clone)]
pub struct Before {
    id: String,
    /// `None` where the rider was new.
    setup: Option<(Profile, Bikes, Option<HudFile>)>,
    buttons: Vec<(ControllerModel, ButtonMap)>,
}

impl Before {
    /// The rider the copy went to.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether the copy made this rider.
    #[must_use]
    pub fn was_new(&self) -> bool {
        self.setup.is_none()
    }
}

/// Takes `parts` of `there` for the rider `id`, or for a new rider if `None`, who then gets the
/// name and figures whatever `parts` says. Bikes only here stay. Returns what
/// [`put_back`] needs.
///
/// # Errors
/// On file system errors; what was written until then is put back.
pub fn take(
    data_dir: &Path,
    id: Option<&str>,
    there: &RiderCopy,
    parts: &[Part],
) -> Result<Before, ProfileError> {
    let before = if let Some(id) = id {
        Before {
            id: id.to_owned(),
            setup: Some((
                profiles::load(data_dir, id)?,
                bikes::bikes(data_dir, id),
                profiles::hud_file(data_dir, id),
            )),
            buttons: ControllerModel::ALL
                .map(|model| (model, profiles::button_map(data_dir, id, model)))
                .to_vec(),
        }
    } else {
        Before {
            id: profiles::new_id(data_dir, &there.profile.name),
            setup: None,
            buttons: Vec::new(),
        }
    };
    if let Err(error) = write(data_dir, &before, there, parts) {
        // The first error is the one to tell.
        let _ = put_back(data_dir, &before);
        return Err(error);
    }
    Ok(before)
}

fn write(
    data_dir: &Path,
    before: &Before,
    there: &RiderCopy,
    parts: &[Part],
) -> Result<(), ProfileError> {
    let id = &before.id;
    let blank = Profile::default();
    let profile = before.setup.as_ref().map_or(&blank, |(p, ..)| p);
    let rider = before.was_new() || parts.contains(&Part::Rider);
    let preferences = parts.contains(&Part::Preferences);
    if rider || preferences {
        let profile = merged(profile, &there.profile, rider, preferences);
        profiles::save(data_dir, id, &profile)?;
    }
    if parts.iter().any(|part| matches!(part, Part::Bike(_))) {
        take_bikes(data_dir, id, there, parts)?;
    }
    if parts.contains(&Part::Hud) {
        profiles::set_hud_file(data_dir, id, there.hud.as_ref())?;
    }
    if parts.contains(&Part::Buttons) {
        for (model, map) in &there.buttons {
            profiles::set_button_map(data_dir, id, *model, map)?;
        }
    }
    Ok(())
}

fn take_bikes(
    data_dir: &Path,
    id: &str,
    there: &RiderCopy,
    parts: &[Part],
) -> Result<(), ProfileError> {
    let mut kept = bikes::bikes(data_dir, id);
    let here = RiderCopy {
        bikes: if theirs(&kept) {
            kept.bikes.iter().map(|b| b.bike.clone()).collect()
        } else {
            Vec::new()
        },
        ..RiderCopy::blank()
    };
    let own = here.matches(there);
    let first = !theirs(&kept);
    if first {
        // The bike made for the rider gives way to their own.
        kept.bikes.clear();
    }
    let mut ridden = None;
    for (i, bike) in there.bikes.iter().enumerate() {
        if !parts.contains(&Part::Bike(i)) {
            continue;
        }
        if let Some(own) = own[i] {
            kept.bikes[own].bike = bike.clone();
            continue;
        }
        let free = (1..=kept.bikes.len() + 1)
            .map(|n| format!("bike-{n}"))
            .find(|new| kept.bikes.iter().all(|b| &b.id != new))
            .unwrap_or_default();
        if first && (ridden.is_none() || i == there.active_bike) {
            ridden = Some(free.clone());
        }
        kept.bikes.push(StoredBike {
            id: free,
            bike: bike.clone(),
        });
    }
    if kept.bikes.is_empty() {
        return Ok(());
    }
    if let Some(ridden) = ridden {
        kept.active = ridden;
    }
    kept.set_up = true;
    bikes::save_bikes(data_dir, id, &kept)
}

/// Puts back what [`take`] replaced; a rider it made is deleted.
///
/// # Errors
/// On file system errors.
pub fn put_back(data_dir: &Path, before: &Before) -> Result<(), ProfileError> {
    let id = &before.id;
    let Some((profile, bikes, hud)) = &before.setup else {
        return profiles::delete(data_dir, id);
    };
    profiles::save(data_dir, id, profile)?;
    bikes::save_bikes(data_dir, id, bikes)?;
    profiles::set_hud_file(data_dir, id, hud.as_ref())?;
    for (model, map) in &before.buttons {
        if profiles::button_map(data_dir, id, *model) != *map {
            profiles::set_button_map(data_dir, id, *model, map)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use orqwa_domain::profile::{UnitSystem, Voice};
    use orqwa_domain::shifting::{ButtonAction, Press};

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("orqwa-rider-copy-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn bike(name: &str, mass: f64) -> Bike {
        Bike {
            name: name.to_owned(),
            mass: Kilograms(mass),
            ..Bike::default()
        }
    }

    /// A laptop with a rider set up in full.
    fn laptop(name: &str) -> (PathBuf, RiderCopy) {
        let dir = temp_dir(name);
        let profile = Profile {
            name: "Yuki".to_owned(),
            rider_mass: Kilograms(68.0),
            ftp: Watts(255.0),
            units: UnitSystem::Imperial,
            voice: Voice::Plain,
            ..Profile::default()
        };
        profiles::save(&dir, "yuki", &profile).unwrap();
        bikes::save_bike(&dir, "yuki", Some("bike-1"), bike("Aethos", 6.8)).unwrap();
        bikes::save_bike(&dir, "yuki", None, bike("Crux", 8.1)).unwrap();
        profiles::save_hud(&dir, "yuki", &["power".to_owned()], false).unwrap();
        let mut map = ControllerModel::ZwiftRide.default_buttons();
        map.assign(1, Press::Long, Some(ButtonAction::ShiftDown));
        profiles::set_button_map(&dir, "yuki", ControllerModel::ZwiftRide, &map).unwrap();
        let copy = RiderCopy::read(&dir, "yuki").unwrap();
        (dir, copy)
    }

    fn sent(copy: &RiderCopy) -> RiderCopy {
        RiderCopy::decode(&copy.encode().unwrap()).unwrap()
    }

    fn parts(changes: &[Change]) -> Vec<Part> {
        changes.iter().map(|c| c.part).collect()
    }

    #[test]
    fn a_new_device_takes_everything_and_then_nothing_differs() {
        let (_, there) = laptop("everything");
        let there = sent(&there);
        let dir = temp_dir("everything-tablet");
        profiles::save(&dir, "rider", &Profile::default()).unwrap();
        let here = RiderCopy::read(&dir, "rider").unwrap();
        let changes = here.changes(&there);
        assert_eq!(
            parts(&changes),
            [
                Part::Rider,
                Part::Preferences,
                Part::Bike(0),
                Part::Bike(1),
                Part::Hud,
                Part::Buttons
            ]
        );
        assert!(changes[2].new && changes[3].new);

        take(&dir, Some("rider"), &there, &parts(&changes)).unwrap();
        let taken = RiderCopy::read(&dir, "rider").unwrap();
        assert_eq!(taken.changes(&there), []);
        let bikes = bikes::bikes(&dir, "rider");
        let names: Vec<&str> = bikes.bikes.iter().map(|b| b.bike.name.as_str()).collect();
        assert_eq!(names, ["Aethos", "Crux"], "the made-up first bike gave way");
        assert_eq!(bikes.active().bike.name, "Crux");
        // Accounts and paired devices are not part of a copy.
        let text = String::from_utf8(there.encode().unwrap()).unwrap();
        assert!(!text.contains("account") && !text.contains("trainer"));
    }

    #[test]
    fn only_what_the_rider_chose_changes_and_bikes_only_here_stay() {
        let (_, there) = laptop("chosen");
        let there = sent(&there);
        let dir = temp_dir("chosen-tablet");
        let mine = Profile {
            name: "Yuki".to_owned(),
            rider_mass: Kilograms(70.0),
            ..Profile::default()
        };
        profiles::save(&dir, "yuki", &mine).unwrap();
        // Numbered the other way round than on the laptop, and one the laptop lacks.
        bikes::save_bike(&dir, "yuki", Some("bike-1"), bike("Turbo", 18.0)).unwrap();
        bikes::save_bike(&dir, "yuki", None, bike("aethos", 7.5)).unwrap();
        let here = RiderCopy::read(&dir, "yuki").unwrap();
        let changes = here.changes(&there);
        let aethos = changes.iter().find(|c| c.part == Part::Bike(0)).unwrap();
        assert!(!aethos.new);
        assert!(aethos.differences.contains(&Difference {
            field: "weight",
            here: Value::Mass(Kilograms(7.5)),
            there: Value::Mass(Kilograms(6.8)),
        }));

        let before = take(&dir, Some("yuki"), &there, &[Part::Rider, Part::Bike(0)]).unwrap();
        let profile = profiles::load(&dir, "yuki").unwrap();
        assert_eq!((profile.rider_mass.0, profile.ftp.0), (68.0, 255.0));
        assert_eq!(profile.units, UnitSystem::Metric, "preferences were left");
        let kept = bikes::bikes(&dir, "yuki");
        let masses: Vec<(&str, f64)> = kept
            .bikes
            .iter()
            .map(|b| (b.bike.name.as_str(), b.bike.mass.0))
            .collect();
        assert_eq!(masses, [("Turbo", 18.0), ("Aethos", 6.8)]);
        assert_eq!(kept.active, "bike-2", "still the bike they ride");

        put_back(&dir, &before).unwrap();
        assert_eq!(RiderCopy::read(&dir, "yuki").unwrap(), here);
    }

    #[test]
    fn taking_all_of_it_can_be_undone() {
        let (_, there) = laptop("undo");
        let dir = temp_dir("undo-tablet");
        profiles::save(&dir, "rider", &Profile::default()).unwrap();
        let bikes_before = bikes::bikes(&dir, "rider");
        let here = RiderCopy::read(&dir, "rider").unwrap();
        let all = parts(&here.changes(&there));
        let before = take(&dir, Some("rider"), &there, &all).unwrap();
        put_back(&dir, &before).unwrap();
        assert_eq!(RiderCopy::read(&dir, "rider").unwrap(), here);
        assert_eq!(bikes::bikes(&dir, "rider"), bikes_before);

        // A rider the copy made goes again.
        let before = take(&dir, None, &there, &[]).unwrap();
        assert_eq!((before.id(), before.was_new()), ("yuki", true));
        assert_eq!(profiles::load(&dir, "yuki").unwrap().ftp, Watts(255.0));
        put_back(&dir, &before).unwrap();
        assert!(profiles::load(&dir, "yuki").is_err());
        assert_eq!(profiles::list(&dir).len(), 1);
    }

    #[test]
    fn a_copy_that_is_damaged_or_out_of_range_does_no_harm() {
        let (_, there) = laptop("range");
        let mut json: serde_json::Value = serde_json::from_slice(&there.encode().unwrap()).unwrap();
        json["profile"]["name"] = "\u{202e}\n".into();
        json["profile"]["rider_mass_kg"] = (-5.0).into();
        json["profile"]["ftp_w"] = 1e9.into();
        json["profile"]["language"] = "../../etc".into();
        json["bikes"][0]["name"] = "a\u{0}b".into();
        json["bikes"][0]["mass_kg"] = 1e6.into();
        json["active_bike"] = 99.into();
        json["later"] = true.into();
        let copy = RiderCopy::decode(&serde_json::to_vec(&json).unwrap()).unwrap();
        let profile = &copy.profile;
        assert_eq!(
            (profile.name.as_str(), profile.rider_mass.0, profile.ftp.0),
            ("Rider", 30.0, 600.0)
        );
        assert_eq!(profile.language, "");
        assert_eq!(copy.bikes[0].name, "ab");
        assert_eq!(copy.bikes[0].mass, Bike::default().mass);
        assert_eq!(copy.active_bike, 1);

        json["format"] = 2.into();
        json["profile"] = "something else".into();
        assert!(matches!(
            RiderCopy::decode(&serde_json::to_vec(&json).unwrap()),
            Err(CopyError::Newer(2))
        ));
        assert!(matches!(
            RiderCopy::decode(b"GET / HTTP/1.1"),
            Err(CopyError::Invalid(_))
        ));
    }
}
