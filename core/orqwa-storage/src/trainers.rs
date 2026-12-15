//! Each trainer's setup (R403), in `trainers.toml` in the data directory: what is mounted on
//! it, where the ride's speed comes from, how much of a climb it brakes and what measuring it
//! found. A trainer is shared by every rider on it, so its setup is no rider's.
//!
//! Riders set these up in their profile and devices before (R9, R14, R374, R380). The first
//! time the file is wanted, [`carry_over`] moves what they set onto the trainers they used, and
//! puts right what was only ever the old default: the speed comes from cadence and gear, and a
//! 50 % difficulty becomes the whole road.

use std::path::Path;

use orqwa_domain::trainer::{Calibration, Drivetrain, SpeedSource, TrainerSetup};
use orqwa_domain::units::{Kilograms, Meters, Percent};
use serde::{Deserialize, Serialize};

use crate::profiles::{
    DrivetrainFile, LegacyTrainer, ProfileError, RememberedDevice, legacy_trainer, write_atomically,
};

const FILE: &str = "trainers.toml";
/// The difficulty every profile started with before R403; never a rider's own choice.
const OLD_DEFAULT_DIFFICULTY: f64 = 50.0;
/// A common road chainring on the Zwift Cog, until the trainer's rollout is measured.
const DEFAULT_CHAINRING: u8 = 50;
const DEFAULT_COG: u8 = 14;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct TrainersFile {
    #[serde(rename = "trainer")]
    trainers: Vec<TrainerFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct TrainerFile {
    /// The system's identifier (stable per computer); empty for the fake trainer.
    id: String,
    /// Its advertised name, for when the identifier differs on another computer.
    name: String,
    drivetrain: DrivetrainFile,
    /// Kept while riding a cassette, for switching back.
    chainring: u8,
    cog: u8,
    speed: SpeedFile,
    difficulty_pct: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    calibrated_rollout_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    calibrated_mass_kg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    learned_rollout_m: Option<f64>,
    trim: f64,
}

impl Default for TrainerFile {
    fn default() -> Self {
        Self::new(RememberedDevice::default(), &TrainerSetup::default())
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SpeedFile {
    #[default]
    CadenceAndGear,
    Power,
}

impl TrainerFile {
    fn new(trainer: RememberedDevice, setup: &TrainerSetup) -> Self {
        let (drivetrain, chainring, cog) = match setup.drivetrain {
            Drivetrain::Cassette => (DrivetrainFile::Cassette, DEFAULT_CHAINRING, DEFAULT_COG),
            Drivetrain::SingleCog { chainring, cog } => (DrivetrainFile::SingleCog, chainring, cog),
        };
        Self {
            id: trainer.id,
            name: trainer.name,
            drivetrain,
            chainring,
            cog,
            speed: match setup.speed {
                SpeedSource::CadenceAndGear => SpeedFile::CadenceAndGear,
                SpeedSource::Power => SpeedFile::Power,
            },
            difficulty_pct: setup.difficulty.0,
            calibrated_rollout_m: setup.calibration.map(|c| c.rollout.0),
            calibrated_mass_kg: setup.calibration.and_then(|c| c.mass).map(|m| m.0),
            learned_rollout_m: setup.learned_rollout.map(|r| r.0),
            trim: setup.trim,
        }
    }

    fn setup(&self) -> TrainerSetup {
        TrainerSetup {
            drivetrain: match self.drivetrain {
                DrivetrainFile::Cassette => Drivetrain::Cassette,
                DrivetrainFile::SingleCog => Drivetrain::SingleCog {
                    chainring: self.chainring,
                    cog: self.cog,
                },
            },
            speed: match self.speed {
                SpeedFile::CadenceAndGear => SpeedSource::CadenceAndGear,
                SpeedFile::Power => SpeedSource::Power,
            },
            difficulty: Percent(self.difficulty_pct),
            calibration: self.calibrated_rollout_m.map(|rollout| Calibration {
                rollout: Meters(rollout),
                mass: self.calibrated_mass_kg.map(Kilograms),
            }),
            learned_rollout: self.learned_rollout_m.map(Meters),
            trim: self.trim,
        }
        .sane()
    }

    fn trainer(&self) -> RememberedDevice {
        RememberedDevice {
            id: self.id.clone(),
            name: self.name.clone(),
        }
    }
}

/// Whether `entry` is the very unit `trainer` is: the same identifier, or for the fake trainer,
/// which has none, the same name.
fn same_unit(entry: &RememberedDevice, trainer: &RememberedDevice) -> bool {
    entry.id == trainer.id && (!trainer.id.is_empty() || entry.name == trainer.name)
}

/// The trainers' file, `None` before there is one. A file that cannot be read is an error, not
/// an empty one: written back with one trainer, it would lose every other's.
fn read(data_dir: &Path) -> Result<Option<TrainersFile>, ProfileError> {
    match std::fs::read_to_string(data_dir.join(FILE)) {
        Ok(text) => Ok(Some(toml::from_str(&text)?)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn write(data_dir: &Path, file: &TrainersFile) -> Result<(), ProfileError> {
    write_atomically(&data_dir.join(FILE), &toml::to_string_pretty(file)?)
}

/// `trainer`'s setup; a new trainer's (the defaults) if it has none yet.
///
/// A trainer known only by its name, as the identifier differs on another computer, or as
/// another unit of its model, takes how it was set up but not what measuring that unit found:
/// its calibration, learned rollout and trim fit that unit alone.
///
/// # Errors
/// When the file there cannot be read; it is left as it is.
pub fn setup(data_dir: &Path, trainer: &RememberedDevice) -> Result<TrainerSetup, ProfileError> {
    let file = read(data_dir)?.unwrap_or_else(|| carried_over(data_dir));
    if let Some(entry) = file
        .trainers
        .iter()
        .find(|e| same_unit(&e.trainer(), trainer))
    {
        return Ok(entry.setup());
    }
    Ok(file
        .trainers
        .iter()
        .rev()
        .find(|entry| !trainer.name.is_empty() && entry.name == trainer.name)
        .map_or_else(
            || TrainerSetup::new_for(&trainer.name),
            |entry| TrainerSetup {
                calibration: None,
                learned_rollout: None,
                trim: 1.0,
                ..entry.setup()
            },
        ))
}

/// Keeps `trainer`'s setup, for every rider on it.
///
/// # Errors
/// On file system errors, and when the file there cannot be read: it is left as it is rather
/// than overwritten with this trainer alone.
pub fn set_setup(
    data_dir: &Path,
    trainer: &RememberedDevice,
    setup: &TrainerSetup,
) -> Result<(), ProfileError> {
    let mut file = read(data_dir)?.unwrap_or_else(|| carried_over(data_dir));
    let entry = TrainerFile::new(trainer.clone(), &setup.sane());
    match file
        .trainers
        .iter_mut()
        .find(|e| same_unit(&e.trainer(), trainer))
    {
        Some(existing) => *existing = entry,
        None => file.trainers.push(entry),
    }
    write(data_dir, &file)
}

/// Sets up the trainers riders used from what their files said before setups were the
/// trainer's (R403), once: nothing when `trainers.toml` exists. Profiles stop keeping these
/// when next saved, so this runs before any profile is saved.
///
/// # Errors
/// On file system errors.
pub fn carry_over(data_dir: &Path) -> Result<(), ProfileError> {
    // Not before the settings from before R82 have reached riders' devices files: the trainer
    // they remembered is among those riders used, and this is done once.
    if data_dir.join(FILE).exists()
        || !data_dir.join("profiles").exists()
        || crate::profiles::settings_keep_devices(data_dir)
    {
        return Ok(());
    }
    write(data_dir, &carried_over(data_dir))
}

/// The trainers' setups as riders' files had them (R403). Riders go in the order they last
/// used their devices, so where two set up one trainer differently, the last one's stands.
fn carried_over(data_dir: &Path) -> TrainersFile {
    let mut riders: Vec<(LegacyTrainer, String)> = std::fs::read_dir(data_dir.join("profiles"))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
                .map(|id| (legacy_trainer(data_dir, &id), id))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    // Riders used at the same time go in name order, whatever order the folder lists them in.
    riders.sort_by(|(a, a_id), (b, b_id)| a.used.cmp(&b.used).then_with(|| a_id.cmp(b_id)));
    let riders: Vec<LegacyTrainer> = riders.into_iter().map(|(rider, _)| rider).collect();
    let mut file = TrainersFile::default();
    for rider in riders {
        let set_up = |file: &mut TrainersFile, trainer: &RememberedDevice| -> usize {
            if let Some(index) = file
                .trainers
                .iter()
                .position(|e| same_unit(&e.trainer(), trainer))
            {
                return index;
            }
            file.trainers.push(TrainerFile::new(
                trainer.clone(),
                &TrainerSetup::new_for(&trainer.name),
            ));
            file.trainers.len() - 1
        };
        if let Some((trainer, rollout, mass)) = &rider.calibration {
            let index = set_up(&mut file, trainer);
            let entry = &mut file.trainers[index];
            entry.calibrated_rollout_m = Some(rollout.0);
            entry.calibrated_mass_kg = mass.map(|m| m.0);
        }
        // The rider's drivetrain and difficulty were for the trainer they rode.
        let Some(trainer) = rider
            .remembered
            .clone()
            .or_else(|| rider.calibration.as_ref().map(|(t, _, _)| t.clone()))
        else {
            continue;
        };
        let index = set_up(&mut file, &trainer);
        let entry = &mut file.trainers[index];
        if let Some((drivetrain, chainring, cog)) = rider.drivetrain {
            entry.drivetrain = drivetrain;
            entry.chainring = chainring.unwrap_or(DEFAULT_CHAINRING).max(1);
            entry.cog = cog.unwrap_or(DEFAULT_COG).max(1);
        }
        // 50 % was every profile's default, not a choice; any other was the rider's.
        entry.difficulty_pct = rider
            .difficulty
            .filter(|d| d.is_finite() && (*d - OLD_DEFAULT_DIFFICULTY).abs() > f64::EPSILON)
            .map_or(100.0, |d| d.clamp(0.0, 100.0));
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("orqwa-trainers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn suito() -> RememberedDevice {
        RememberedDevice {
            id: "AA:BB".to_owned(),
            name: "SUITO-T 1234".to_owned(),
        }
    }

    fn rider(data: &Path, id: &str, profile: &str, devices: &str) {
        let dir = data.join("profiles").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("profile.toml"), profile).unwrap();
        std::fs::write(dir.join("devices.toml"), devices).unwrap();
    }

    #[test]
    fn a_new_trainer_has_the_defaults_and_keeps_what_is_set() {
        let data = temp_dir("new");
        assert_eq!(setup(&data, &suito()).unwrap(), TrainerSetup::default());
        let set = TrainerSetup {
            drivetrain: Drivetrain::Cassette,
            speed: SpeedSource::Power,
            difficulty: Percent(60.0),
            trim: 1.1,
            ..TrainerSetup::default()
        };
        set_setup(&data, &suito(), &set).unwrap();
        assert_eq!(setup(&data, &suito()).unwrap(), set);
        // On another computer the identifier differs: the name finds how it is set up, but
        // what measuring the unit found stays that unit's.
        let elsewhere = RememberedDevice {
            id: "uuid".to_owned(),
            ..suito()
        };
        assert_eq!(
            setup(&data, &elsewhere).unwrap(),
            TrainerSetup { trim: 1.0, ..set }
        );
        let calibrated = TrainerSetup {
            calibration: Some(Calibration {
                rollout: Meters(4.9),
                mass: None,
            }),
            ..set
        };
        set_setup(&data, &suito(), &calibrated).unwrap();
        assert_eq!(setup(&data, &elsewhere).unwrap().calibration, None);
        assert_eq!(setup(&data, &suito()).unwrap(), calibrated);
        // The fake trainer is a trainer of its own, and brakes nothing: its speed is the power's.
        let fake = RememberedDevice {
            id: String::new(),
            name: orqwa_domain::trainer::FAKE_TRAINER.to_owned(),
        };
        assert_eq!(
            setup(&data, &fake).unwrap(),
            TrainerSetup {
                speed: SpeedSource::Power,
                ..TrainerSetup::default()
            }
        );
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn riders_settings_move_onto_the_trainer_they_used_and_old_defaults_are_put_right() {
        let data = temp_dir("carry-over");
        let devices = "[trainer]\nid = \"AA:BB\"\nname = \"SUITO-T 1234\"\n\n\
                       [trainer_calibration]\nid = \"AA:BB\"\nname = \"SUITO-T 1234\"\n\
                       rollout_m = 4.9\nmass_kg = 80.0\n";
        rider(
            &data,
            "ann",
            "name = \"Ann\"\ndrivetrain = \"single_cog\"\nchainring = 50\ncog = 14\n\
             speed_from_gears = false\ndefault_difficulty_pct = 50.0\n",
            devices,
        );
        carry_over(&data).unwrap();
        let set = setup(&data, &suito()).unwrap();
        assert_eq!(
            set.drivetrain,
            Drivetrain::SingleCog {
                chainring: 50,
                cog: 14
            }
        );
        assert_eq!(
            set.speed,
            SpeedSource::CadenceAndGear,
            "the old default put right"
        );
        assert_eq!(
            set.difficulty,
            Percent(100.0),
            "50 % was the default, not a choice"
        );
        assert_eq!(set.measured_rollout(), Some(Meters(4.9)));
        assert_eq!(set.calibration.unwrap().mass, Some(Kilograms(80.0)));
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_cassette_and_a_chosen_difficulty_are_kept_and_the_last_rider_decides() {
        let data = temp_dir("carry-over-choices");
        let devices = "[trainer]\nid = \"AA:BB\"\nname = \"SUITO-T 1234\"\n";
        rider(
            &data,
            "ben",
            "name = \"Ben\"\ndrivetrain = \"single_cog\"\ndefault_difficulty_pct = 50.0\n",
            devices,
        );
        // Cleo used the trainer after Ben.
        std::thread::sleep(std::time::Duration::from_millis(20));
        rider(
            &data,
            "cleo",
            "name = \"Cleo\"\ndrivetrain = \"cassette\"\ndefault_difficulty_pct = 70.0\n",
            devices,
        );
        carry_over(&data).unwrap();
        let set = setup(&data, &suito()).unwrap();
        assert_eq!(set.drivetrain, Drivetrain::Cassette);
        assert_eq!(set.difficulty, Percent(70.0));
        // Once only: the file stands from then on.
        set_setup(&data, &suito(), &TrainerSetup::default()).unwrap();
        carry_over(&data).unwrap();
        assert_eq!(setup(&data, &suito()).unwrap(), TrainerSetup::default());
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn profiles_saved_after_the_carry_over_no_longer_keep_the_trainer() {
        let data = temp_dir("profile-saved");
        rider(
            &data,
            "dan",
            "name = \"Dan\"\ndrivetrain = \"cassette\"\n",
            "[trainer]\nid = \"AA:BB\"\nname = \"SUITO-T 1234\"\n",
        );
        let profile = crate::profiles::load(&data, "dan").unwrap();
        crate::profiles::save(&data, "dan", &profile).unwrap();
        let text = std::fs::read_to_string(data.join("profiles/dan/profile.toml")).unwrap();
        assert!(!text.contains("drivetrain"), "{text}");
        assert_eq!(
            setup(&data, &suito()).unwrap().drivetrain,
            Drivetrain::Cassette
        );
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn devices_saved_before_the_carry_over_keep_the_calibration() {
        let data = temp_dir("devices-saved");
        rider(
            &data,
            "eva",
            "name = \"Eva\"\n",
            "[trainer]\nid = \"AA:BB\"\nname = \"SUITO-T 1234\"\n\n\
             [trainer_calibration]\nid = \"AA:BB\"\nname = \"SUITO-T 1234\"\n\
             rollout_m = 4.9\nmass_kg = 80.0\n",
        );
        // The trainer reconnecting at start is remembered again before any profile is saved.
        crate::profiles::remember_device(
            &data,
            "eva",
            crate::profiles::DeviceRole::Trainer,
            suito(),
        )
        .unwrap();
        let calibration = setup(&data, &suito()).unwrap().calibration.unwrap();
        assert_eq!(calibration.rollout, Meters(4.9));
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_damaged_file_is_an_error_and_is_not_overwritten() {
        let data = temp_dir("damaged");
        std::fs::write(data.join(FILE), "[[trainer]\nid = ").unwrap();
        assert!(setup(&data, &suito()).is_err());
        assert!(set_setup(&data, &suito(), &TrainerSetup::default()).is_err());
        assert_eq!(
            std::fs::read_to_string(data.join(FILE)).unwrap(),
            "[[trainer]\nid = "
        );
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_trainer_remembered_for_every_rider_takes_their_setup_once_they_have_it() {
        let data = temp_dir("settings-trainer");
        let dir = data.join("profiles/fay");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("profile.toml"),
            "name = \"Fay\"\ndrivetrain = \"single_cog\"\nchainring = 50\ncog = 17\n\
             default_difficulty_pct = 70.0\n",
        )
        .unwrap();
        // Zoe set it up otherwise; Fay, whose devices are written first, was riding last.
        let zoe = data.join("profiles/zoe");
        std::fs::create_dir_all(&zoe).unwrap();
        std::fs::write(
            zoe.join("profile.toml"),
            "name = \"Zoe\"\ndrivetrain = \"single_cog\"\nchainring = 34\ncog = 14\n",
        )
        .unwrap();
        // Before R82 the trainer was remembered for every rider, in the settings.
        std::fs::write(
            data.join("settings.toml"),
            "active_profile = \"fay\"\n\n[trainer]\nid = \"AA:BB\"\nname = \"SUITO-T 1234\"\n",
        )
        .unwrap();
        // Not before the settings have reached the riders, as when carrying them failed.
        carry_over(&data).unwrap();
        assert!(!data.join(FILE).exists());
        // As velo^orbit starts: the settings first, then the trainers.
        crate::profiles::carry_over(&data, &data.join("computer.toml")).unwrap();
        carry_over(&data).unwrap();
        let set = setup(&data, &suito()).unwrap();
        assert_eq!(
            set.drivetrain,
            Drivetrain::SingleCog {
                chainring: 50,
                cog: 17
            }
        );
        assert_eq!(set.difficulty, Percent(70.0));
        std::fs::remove_dir_all(data).unwrap();
    }
}
