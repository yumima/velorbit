//! The rider's bikes (R376): `profiles/<id>/bikes.toml`, next to their profile. A rider always
//! has a bike to ride: before they define one, a road bike that weighs what their profile said
//! their bike weighs.

use std::path::{Path, PathBuf};

use orqwa_domain::bike::{Bike, BikeKind, FrontShifting, RidingPosition};
use orqwa_domain::units::{Kilograms, Meters};
use serde::{Deserialize, Serialize};

use crate::profiles::{ProfileError, ProfileFile, profile_dir, write_atomically};

const BIKES_FILE: &str = "bikes.toml";
const PROFILE_FILE: &str = "profile.toml";

/// A bike and the identifier it is kept under.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredBike {
    /// Stable when the bike is renamed.
    pub id: String,
    /// The bike.
    pub bike: Bike,
}

/// A rider's bikes, at least one, and which they ride.
#[derive(Debug, Clone, PartialEq)]
pub struct Bikes {
    /// In the order the rider added them.
    pub bikes: Vec<StoredBike>,
    /// The identifier of the one ridden; always one of `bikes`.
    pub active: String,
    /// Whether the rider has saved a bike of their own, rather than riding the one made for
    /// them: until then, Velorbit asks for their bike when they connect a trainer (R379).
    pub set_up: bool,
}

impl Bikes {
    /// The bike ridden.
    #[must_use]
    pub fn active(&self) -> &StoredBike {
        self.bikes
            .iter()
            .find(|stored| stored.id == self.active)
            .unwrap_or(&self.bikes[0])
    }
}

/// The file format. Unknown kinds and positions read as the default bike's, so a later
/// release's bikes still ride.
#[derive(Debug, Default, Serialize)]
struct BikesFile {
    active: String,
    set_up: bool,
    bikes: Vec<BikeFile>,
}

/// The file as read: each bike on its own, so one this release cannot read loses no other.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ReadBikesFile {
    active: String,
    /// Absent in files from before it was kept.
    set_up: Option<bool>,
    bikes: Vec<toml::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BikeFile {
    id: String,
    name: String,
    brand: String,
    kind: String,
    /// As `#rrggbb`.
    colour: String,
    mass_kg: f64,
    wheel_circumference_m: f64,
    position: String,
    chainrings: Vec<u8>,
    cassette: Vec<u8>,
    /// Absent in files from before it was kept: the default bike's.
    crank_length_m: f64,
    /// Absent in files from before it was kept, or a mode of a later release: synchronized.
    shifting: String,
}

impl Default for BikeFile {
    fn default() -> Self {
        Self::from(&StoredBike {
            id: String::new(),
            bike: Bike::default(),
        })
    }
}

impl From<&StoredBike> for BikeFile {
    fn from(stored: &StoredBike) -> Self {
        let bike = &stored.bike;
        let [r, g, b] = bike.colour;
        Self {
            id: stored.id.clone(),
            name: bike.name.clone(),
            brand: bike.brand.clone(),
            kind: bike.kind.name().to_owned(),
            colour: format!("#{r:02x}{g:02x}{b:02x}"),
            mass_kg: bike.mass.0,
            wheel_circumference_m: bike.wheel_circumference.0,
            position: position_name(bike.position).to_owned(),
            chainrings: bike.chainrings.clone(),
            cassette: bike.cassette.clone(),
            crank_length_m: bike.crank_length.0,
            shifting: bike.shifting.name().to_owned(),
        }
    }
}

impl BikeFile {
    pub(crate) fn into_stored(self) -> StoredBike {
        let defaults = Bike::default();
        let kind = BikeKind::from_name(&self.kind).unwrap_or_default();
        StoredBike {
            id: self.id,
            bike: Bike {
                name: self.name,
                brand: self.brand,
                kind,
                colour: colour(&self.colour).unwrap_or(defaults.colour),
                mass: Kilograms(self.mass_kg),
                wheel_circumference: Meters(self.wheel_circumference_m),
                position: position(&self.position).unwrap_or_else(|| kind.usual_position()),
                chainrings: self.chainrings,
                cassette: self.cassette,
                crank_length: Meters(self.crank_length_m),
                shifting: FrontShifting::from_name(&self.shifting).unwrap_or_default(),
            }
            .sane(),
        }
    }
}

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
    .find(|position| position_name(*position) == name)
}

fn colour(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

fn bikes_path(data_dir: &Path, id: &str) -> PathBuf {
    profile_dir(data_dir, id).join(BIKES_FILE)
}

/// The rider's bikes. Before they have any, one road bike: as heavy as the bike their profile
/// gave a weight for, or the default bike.
#[must_use]
pub fn bikes(data_dir: &Path, id: &str) -> Bikes {
    let file: ReadBikesFile = std::fs::read_to_string(bikes_path(data_dir, id))
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default();
    let mut bikes: Vec<StoredBike> = Vec::new();
    let readable = file
        .bikes
        .into_iter()
        .filter_map(|bike| bike.try_into::<BikeFile>().ok());
    for stored in readable.map(BikeFile::into_stored) {
        if !stored.id.is_empty() && bikes.iter().all(|kept| kept.id != stored.id) {
            bikes.push(stored);
        }
    }
    if bikes.is_empty() {
        return first_bike(data_dir, id);
    }
    let active = if bikes.iter().any(|stored| stored.id == file.active) {
        file.active
    } else {
        bikes[0].id.clone()
    };
    // A file from before `set_up`: a rider who added or changed a bike has set one up.
    let set_up = file.set_up.unwrap_or_else(|| {
        bikes.len() > 1 || bikes[0].bike != first_bike(data_dir, id).bikes[0].bike
    });
    Bikes {
        bikes,
        active,
        set_up,
    }
}

/// The bike a rider rides before defining one.
fn first_bike(data_dir: &Path, id: &str) -> Bikes {
    let profile = std::fs::read_to_string(profile_dir(data_dir, id).join(PROFILE_FILE))
        .ok()
        .and_then(|text| toml::from_str::<ProfileFile>(&text).ok());
    let mass = profile.as_ref().and_then(|file| file.bike_mass_kg);
    let chosen = profile
        .as_ref()
        .and_then(|file| file.position.as_deref())
        .and_then(position);
    let bike = Bike {
        mass: mass.map_or(Bike::default().mass, Kilograms),
        position: chosen.unwrap_or_default(),
        ..Bike::default()
    }
    .sane();
    let id = "bike-1".to_owned();
    Bikes {
        bikes: vec![StoredBike {
            id: id.clone(),
            bike,
        }],
        active: id,
        set_up: false,
    }
}

/// Writes the rider's first bike unless they have bikes already, before their profile stops
/// keeping its weight.
///
/// # Errors
/// On file system errors.
pub(crate) fn keep_first_bike(data_dir: &Path, id: &str) -> Result<(), ProfileError> {
    if bikes_path(data_dir, id).exists() {
        return Ok(());
    }
    save_bikes(data_dir, id, &bikes(data_dir, id))
}

pub(crate) fn save_bikes(data_dir: &Path, id: &str, bikes: &Bikes) -> Result<(), ProfileError> {
    let path = bikes_path(data_dir, id);
    // Bikes `bikes` could not read, or a file that is not TOML at all, would be lost: keep the
    // file aside rather than overwrite them.
    let unreadable = |text: &str| {
        toml::from_str::<ReadBikesFile>(text).map_or(true, |file| {
            file.bikes
                .into_iter()
                .any(|bike| bike.try_into::<BikeFile>().is_err())
        })
    };
    if let Ok(text) = std::fs::read_to_string(&path)
        && unreadable(&text)
    {
        std::fs::write(path.with_extension("toml.unreadable"), text)?;
    }
    let file = BikesFile {
        active: bikes.active.clone(),
        set_up: bikes.set_up,
        bikes: bikes.bikes.iter().map(BikeFile::from).collect(),
    };
    write_atomically(&path, &toml::to_string_pretty(&file)?)
}

/// Keeps `bike` for the rider: as the bike `bike_id` if they have it, otherwise as a new one,
/// which they then ride. Returns its identifier.
///
/// # Errors
/// On file system errors.
pub fn save_bike(
    data_dir: &Path,
    id: &str,
    bike_id: Option<&str>,
    bike: Bike,
) -> Result<String, ProfileError> {
    let mut bikes = bikes(data_dir, id);
    let bike = bike.sane();
    let existing = bike_id.and_then(|wanted| bikes.bikes.iter_mut().find(|b| b.id == wanted));
    let kept = if let Some(stored) = existing {
        stored.bike = bike;
        stored.id.clone()
    } else {
        // A free number: there are fewer bikes than numbers up to one past their count.
        let new_id = (1..=bikes.bikes.len() + 1)
            .map(|n| format!("bike-{n}"))
            .find(|candidate| bikes.bikes.iter().all(|b| &b.id != candidate))
            .unwrap_or_default();
        bikes.bikes.push(StoredBike {
            id: new_id.clone(),
            bike,
        });
        bikes.active.clone_from(&new_id);
        new_id
    };
    save_bikes(data_dir, id, &bikes)?;
    Ok(kept)
}

/// Notes that the rider has confirmed their bike in its form (R379), so they are not asked for
/// it again. Saving a bike alone does not: changing the riding position during a ride saves the
/// bike made for them without their setting it up.
///
/// # Errors
/// On file system errors.
pub fn set_up_bikes(data_dir: &Path, id: &str) -> Result<(), ProfileError> {
    let mut bikes = bikes(data_dir, id);
    if bikes.set_up {
        return Ok(());
    }
    bikes.set_up = true;
    save_bikes(data_dir, id, &bikes)
}

/// Rides the bike `bike_id` from now on; nothing changes if the rider has no such bike.
///
/// # Errors
/// On file system errors.
pub fn use_bike(data_dir: &Path, id: &str, bike_id: &str) -> Result<(), ProfileError> {
    let mut bikes = bikes(data_dir, id);
    if bikes.bikes.iter().any(|b| b.id == bike_id) {
        bike_id.clone_into(&mut bikes.active);
        save_bikes(data_dir, id, &bikes)?;
    }
    Ok(())
}

/// Forgets the bike `bike_id`. The last bike stays: a rider always has one to ride. Deleting
/// the bike ridden rides the first of the others.
///
/// # Errors
/// On file system errors.
pub fn delete_bike(data_dir: &Path, id: &str, bike_id: &str) -> Result<(), ProfileError> {
    let mut bikes = bikes(data_dir, id);
    if bikes.bikes.len() < 2 || bikes.bikes.iter().all(|b| b.id != bike_id) {
        return Ok(());
    }
    bikes.bikes.retain(|b| b.id != bike_id);
    if bikes.active == bike_id {
        bikes.active.clone_from(&bikes.bikes[0].id);
    }
    save_bikes(data_dir, id, &bikes)
}

#[cfg(test)]
mod tests {
    use orqwa_domain::profile::Profile;

    use super::*;
    use crate::profiles;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("orqwa-bikes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn gravel() -> Bike {
        Bike {
            name: "Gravel".to_owned(),
            brand: "Open".to_owned(),
            kind: BikeKind::Gravel,
            colour: [0xc0, 0x40, 0x20],
            mass: Kilograms(9.2),
            wheel_circumference: Meters(2.2),
            position: RidingPosition::Drops,
            chainrings: vec![42],
            cassette: vec![10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 50],
            crank_length: Meters(0.170),
            shifting: FrontShifting::Synchronized,
        }
    }

    #[test]
    fn a_rider_from_before_bikes_rides_a_bike_as_heavy_as_their_profile_said() {
        let data = temp_dir("legacy");
        let dir = profile_dir(&data, "rider");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(PROFILE_FILE),
            "name = \"Rider\"\nbike_mass_kg = 10.5\n",
        )
        .unwrap();

        let first = bikes(&data, "rider");
        assert_eq!(first.bikes.len(), 1);
        assert_eq!(first.active().bike.mass, Kilograms(10.5));

        // Saving the profile, which forgets the weight, keeps the bike first.
        profiles::save(&data, "rider", &Profile::default()).unwrap();
        assert!(
            !std::fs::read_to_string(dir.join(PROFILE_FILE))
                .unwrap()
                .contains("bike_mass_kg")
        );
        assert_eq!(bikes(&data, "rider").active().bike.mass, Kilograms(10.5));
        assert!(
            !bikes(&data, "rider").set_up,
            "a bike kept for them is not one they set up"
        );
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_rider_has_set_up_a_bike_once_they_confirmed_one() {
        let data = temp_dir("set-up");
        assert!(!bikes(&data, "rider").set_up);
        let first = bikes(&data, "rider").active;
        let drops = Bike {
            position: RidingPosition::Drops,
            ..Bike::default()
        };
        save_bike(&data, "rider", Some(&first), drops).unwrap();
        assert!(
            !bikes(&data, "rider").set_up,
            "a position changed during a ride sets nothing up"
        );
        set_up_bikes(&data, "rider").unwrap();
        assert!(bikes(&data, "rider").set_up);
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn bikes_kept_before_set_up_was_count_as_set_up_once_changed() {
        let data = temp_dir("before-set-up");
        let dir = profile_dir(&data, "rider");
        std::fs::create_dir_all(&dir).unwrap();
        let first = bikes(&data, "rider");
        let mut file = toml::to_string_pretty(&BikesFile {
            active: first.active.clone(),
            set_up: false,
            bikes: first.bikes.iter().map(BikeFile::from).collect(),
        })
        .unwrap();
        file = file.replace("set_up = false\n", "");
        std::fs::write(dir.join(BIKES_FILE), &file).unwrap();
        assert!(!bikes(&data, "rider").set_up, "the bike made for them");
        save_bike(&data, "rider", None, gravel()).unwrap();
        let mut two = std::fs::read_to_string(dir.join(BIKES_FILE)).unwrap();
        two = two.replace("set_up = false\n", "");
        std::fs::write(dir.join(BIKES_FILE), two).unwrap();
        assert!(bikes(&data, "rider").set_up, "a bike they added");
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_new_bike_is_kept_whole_and_ridden() {
        let data = temp_dir("new");

        let id = save_bike(&data, "rider", None, gravel()).unwrap();

        let kept = bikes(&data, "rider");
        assert_eq!(kept.bikes.len(), 2, "the first bike and the new one");
        assert_eq!(kept.active, id);
        assert_eq!(kept.active().bike, gravel());
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn editing_a_bike_keeps_its_place_and_which_is_ridden() {
        let data = temp_dir("edit");
        let first = bikes(&data, "rider").active.clone();
        let gravel_id = save_bike(&data, "rider", None, gravel()).unwrap();
        use_bike(&data, "rider", &first).unwrap();

        let renamed = Bike {
            name: "Monstercross".to_owned(),
            ..gravel()
        };
        assert_eq!(
            save_bike(&data, "rider", Some(&gravel_id), renamed).unwrap(),
            gravel_id
        );

        let kept = bikes(&data, "rider");
        assert_eq!(kept.active, first);
        assert_eq!(kept.bikes[1].bike.name, "Monstercross");
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn the_last_bike_stays_and_deleting_the_ridden_one_rides_another() {
        let data = temp_dir("delete");
        let first = bikes(&data, "rider").active.clone();
        let gravel_id = save_bike(&data, "rider", None, gravel()).unwrap();

        delete_bike(&data, "rider", &gravel_id).unwrap();
        assert_eq!(bikes(&data, "rider").active, first);

        delete_bike(&data, "rider", &first).unwrap();
        assert_eq!(bikes(&data, "rider").bikes.len(), 1, "a rider keeps a bike");
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_riding_position_chosen_before_bikes_goes_onto_the_first_bike() {
        let data = temp_dir("position");
        let dir = profile_dir(&data, "rider");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(PROFILE_FILE), "position = \"drops\"\n").unwrap();

        profiles::save(&data, "rider", &Profile::default()).unwrap();

        assert_eq!(
            bikes(&data, "rider").active().bike.position,
            RidingPosition::Drops
        );
        assert!(
            !std::fs::read_to_string(dir.join(PROFILE_FILE))
                .unwrap()
                .contains("position")
        );
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_bike_that_cannot_be_read_loses_no_other() {
        let data = temp_dir("unreadable");
        let gravel_id = save_bike(&data, "rider", None, gravel()).unwrap();
        let path = bikes_path(&data, "rider");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(
            &path,
            format!("{text}\n[[bikes]]\nid = \"bad\"\nmass_kg = \"nine\"\n"),
        )
        .unwrap();

        let kept = bikes(&data, "rider");

        assert_eq!(kept.bikes.len(), 2, "both readable bikes: {kept:?}");
        assert_eq!(kept.active, gravel_id);
        use_bike(&data, "rider", &gravel_id).unwrap();
        let aside = std::fs::read_to_string(path.with_extension("toml.unreadable")).unwrap();
        assert!(aside.contains("nine"), "kept aside before writing over it");
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_bikes_file_that_is_not_toml_is_kept_aside_before_it_is_written() {
        let data = temp_dir("garbled");
        let path = bikes_path(&data, "rider");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "[[bikes]\nid = ").unwrap();

        save_bike(&data, "rider", None, gravel()).unwrap();

        let aside = std::fs::read_to_string(path.with_extension("toml.unreadable")).unwrap();
        assert_eq!(aside, "[[bikes]\nid = ");
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_bike_from_before_crank_lengths_keeps_its_gears_on_the_usual_cranks() {
        let data = temp_dir("cranks");
        let dir = profile_dir(&data, "rider");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(BIKES_FILE),
            "active = \"b\"\n[[bikes]]\nid = \"b\"\nkind = \"gravel\"\nchainrings = [40]\n\
             cassette = [11, 13, 15, 17, 19, 21, 24, 28, 33, 39, 45, 51]\n",
        )
        .unwrap();

        let bike = bikes(&data, "rider").active().bike.clone();

        assert_eq!(bike.chainrings, vec![40]);
        assert_eq!(bike.cassette.last(), Some(&51));
        assert_eq!(bike.crank_length, Bike::default().crank_length);
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_bike_from_a_later_release_still_rides() {
        let data = temp_dir("later");
        let dir = profile_dir(&data, "rider");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(BIKES_FILE),
            "active = \"b\"\n[[bikes]]\nid = \"b\"\nkind = \"tandem\"\nposition = \"no_hands\"\n\
             colour = \"teal\"\ncassette = [11, 13, 15]\nwings = true\n",
        )
        .unwrap();

        let bike = bikes(&data, "rider").active().bike.clone();

        assert_eq!(bike.kind, BikeKind::Road);
        assert_eq!(bike.position, RidingPosition::Hoods);
        assert_eq!(bike.colour, Bike::default().colour);
        assert_eq!(bike.cassette, vec![11, 13, 15]);
        std::fs::remove_dir_all(data).unwrap();
    }
}
