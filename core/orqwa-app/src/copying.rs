//! Copying a rider's setup between their devices (R423, ADR 0110): the page finds the other
//! device on the same network, the rider compares six digits, and each device then has the
//! other's setup to compare with its own. A device only ever changes its own files, and only
//! when the rider chooses to on that device.

pub use orqwa_net::code::Fingerprint;
use orqwa_net::nearby::{Command, Event, Nearby};
pub use orqwa_net::nearby::{Device, Ending, Options};
use orqwa_storage::rider_copy::{self, Before, CopyError, RiderCopy};
pub use orqwa_storage::rider_copy::{Change, Difference, Part, Value};
use orqwa_storage::{bikes, profiles};
use tracing::warn;

use crate::failure::{Failure, Kind};
use crate::{App, AppError};

/// What the first byte of a message says it is.
const SETUP: u8 = b'S';
const OFFER: u8 = b'O';
const TAKEN: u8 = b'T';
const UNDONE: u8 = b'U';

/// How far the two devices have come.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Stage {
    /// Looking for the other device.
    #[default]
    Searching,
    /// Connecting to the one chosen.
    Connecting,
    /// The rider compares the digits.
    Comparing {
        /// Six digits.
        code: u32,
        /// Whether the rider confirmed them here, and the other device is waited for.
        confirmed: bool,
    },
    /// Each device can take the other's setup.
    Paired,
}

/// Whom a copy goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A rider of this device, by id.
    Rider(String),
    /// A new rider.
    New,
}

/// The page while it is open.
#[derive(Debug)]
pub(crate) struct Copying {
    nearby: Nearby,
    view: CopyView,
    theirs: Option<RiderCopy>,
    /// What each take replaced, the latest last.
    before: Vec<Before>,
}

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyView {
    /// How far the devices have come.
    pub stage: Stage,
    /// The devices found.
    pub devices: Vec<Device>,
    /// The other device's name, once connected.
    pub other: String,
    /// Whose setup the other device sent, once it did; kept when the connection ends, until the
    /// next one.
    pub rider: Option<String>,
    /// Counts what the other device sent: the page compares again when it goes up.
    pub received: u32,
    /// Whether the other device asked this one to look at its setup.
    pub offered: bool,
    /// Whether the other device has taken this one's setup since it was last offered.
    pub taken_there: bool,
    /// Whether what was taken here can be put back.
    pub can_undo: bool,
    /// Why the last connection ended, until the next one.
    pub ending: Option<Ending>,
    /// Why the other device's setup cannot be used.
    pub problem: Option<Problem>,
}

/// Why a setup received cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The other device has a newer release: update this one.
    Newer,
    /// It could not be read.
    Damaged,
}

impl Copying {
    fn receive(&mut self, message: &[u8]) {
        let Some((kind, body)) = message.split_first() else {
            return;
        };
        match *kind {
            SETUP => {
                match RiderCopy::decode(body) {
                    Ok(copy) => {
                        self.view.rider = Some(copy.profile.name.clone());
                        self.view.problem = None;
                        self.theirs = Some(copy);
                    }
                    Err(error) => {
                        warn!(%error, "cannot use the other device's setup");
                        self.view.problem = Some(match error {
                            CopyError::Newer(_) => Problem::Newer,
                            CopyError::Invalid(_) => Problem::Damaged,
                        });
                        self.view.rider = None;
                        self.theirs = None;
                    }
                }
                self.view.received += 1;
            }
            OFFER => self.view.offered = true,
            TAKEN => self.view.taken_there = true,
            UNDONE => self.view.taken_there = false,
            // A later release may say more.
            _ => {}
        }
    }

    /// Follows `event`; whether this device's setup is to be sent now.
    fn follow(&mut self, event: Event) -> bool {
        match event {
            Event::Devices(devices) => self.view.devices = devices,
            Event::Compare { name, code } => {
                // Another connection: what the one before sent is over.
                self.theirs = None;
                self.view = CopyView {
                    devices: std::mem::take(&mut self.view.devices),
                    other: name,
                    received: self.view.received,
                    can_undo: self.view.can_undo,
                    ..CopyView::default()
                };
                self.view.stage = Stage::Comparing {
                    code,
                    confirmed: false,
                };
            }
            Event::Paired => {
                self.view.stage = Stage::Paired;
                return true;
            }
            Event::Message(message) => self.receive(&message),
            Event::Ended(ending) => {
                // The setup received stays to choose from: the rider may have closed the other
                // device's page once it was sent.
                self.view.stage = Stage::Searching;
                self.view.ending = Some(ending).filter(|e| *e != Ending::Here);
            }
        }
        false
    }

    fn send(&self, kind: u8, body: &[u8]) {
        let mut message = vec![kind];
        message.extend(body);
        self.nearby.command(Command::Send(message));
    }
}

impl App {
    /// Opens the page: looks for the rider's other devices and lets them find this one, shown
    /// there as the rider's name and `device`.
    ///
    /// # Errors
    /// [`AppError::Reported`] if the network cannot be used.
    pub fn start_copying(&mut self, device: &str) -> Result<(), AppError> {
        self.start_copying_with(device, Options::default())
    }

    fn start_copying_with(&mut self, device: &str, options: Options) -> Result<(), AppError> {
        let name = format!("{} · {device}", self.profile.profile.name);
        // The page opened before lets its port go first.
        self.copying = None;
        let _runtime = self.runtime.enter();
        let nearby = Nearby::open(&name, options)
            .map_err(|e| AppError::Reported(Failure::new(Kind::FindDevices, e)))?;
        self.copying = Some(Copying {
            nearby,
            view: CopyView::default(),
            theirs: None,
            before: Vec::new(),
        });
        Ok(())
    }

    /// Closes the page: nothing listens any more, and what was taken stays.
    pub fn stop_copying(&mut self) {
        let _runtime = self.runtime.enter();
        self.copying = None;
    }

    /// What the page shows now; `None` while it is closed.
    pub fn copying(&mut self) -> Option<&CopyView> {
        let mut paired = false;
        let copying = self.copying.as_mut()?;
        while let Some(event) = copying.nearby.try_event() {
            paired |= copying.follow(event);
        }
        if paired {
            self.send_setup();
        }
        self.copying.as_ref().map(|c| &c.view)
    }

    /// Connects to a device found.
    pub fn copy_with(&mut self, device: Fingerprint) {
        if let Some(copying) = &mut self.copying
            && copying.view.stage == Stage::Searching
        {
            copying.view.stage = Stage::Connecting;
            copying.view.ending = None;
            copying.nearby.command(Command::Connect(device));
        }
    }

    /// The digits are the same on both devices.
    pub fn confirm_copy_code(&mut self) {
        if let Some(copying) = &mut self.copying
            && let Stage::Comparing { code, confirmed } = &mut copying.view.stage
        {
            *confirmed = true;
            copying.nearby.command(Command::Confirm(*code));
        }
    }

    /// Ends the connection and looks for devices again.
    pub fn disconnect_copy(&mut self) {
        if let Some(copying) = &self.copying {
            copying.nearby.command(Command::Disconnect);
        }
    }

    fn send_setup(&self) {
        let Some(copying) = &self.copying else {
            return;
        };
        let encoded = RiderCopy::read(&self.data_dir, &self.profile.id)
            .map_err(|e| e.to_string())
            .and_then(|copy| copy.encode().map_err(|e| e.to_string()));
        match encoded {
            Ok(body) => copying.send(SETUP, &body),
            Err(error) => warn!(%error, "cannot send the rider's setup"),
        }
    }

    /// Asks the rider to look at this device's setup on the other one.
    pub fn offer_copy(&mut self) {
        self.send_setup();
        if let Some(copying) = &mut self.copying {
            copying.view.taken_there = false;
            copying.send(OFFER, &[]);
        }
    }

    /// Whom the setup received most likely belongs to: the rider of that name, or the one rider
    /// of a device nobody has set up; otherwise a new rider, so no one is overwritten by
    /// somebody else.
    #[must_use]
    pub fn copy_target(&self) -> Option<Target> {
        let theirs = self.copying.as_ref()?.theirs.as_ref()?;
        let riders = self.profiles();
        let name = theirs.profile.name.to_lowercase();
        let named = |id: &str| {
            riders
                .iter()
                .any(|r| r.id == id && r.profile.name.trim().to_lowercase() == name)
        };
        if named(&self.profile.id) {
            return Some(Target::Rider(self.profile.id.clone()));
        }
        if let Some(rider) = riders.iter().find(|r| named(&r.id)) {
            return Some(Target::Rider(rider.id.clone()));
        }
        let untouched = |r: &profiles::StoredProfile| {
            r.profile.name == orqwa_domain::profile::Profile::default().name
                && !bikes::bikes(&self.data_dir, &r.id).set_up
        };
        match riders.as_slice() {
            [only] if untouched(only) => Some(Target::Rider(only.id.clone())),
            _ => Some(Target::New),
        }
    }

    /// What taking the setup received would change for `target`; empty where nothing differs or
    /// nothing was received.
    #[must_use]
    pub fn copy_changes(&self, target: &Target) -> Vec<Change> {
        let Some(theirs) = self.copying.as_ref().and_then(|c| c.theirs.as_ref()) else {
            return Vec::new();
        };
        let here = match target {
            Target::New => Some(RiderCopy::blank()),
            Target::Rider(id) => RiderCopy::read(&self.data_dir, id).ok(),
        };
        here.unwrap_or_else(RiderCopy::blank).changes(theirs)
    }

    /// The name of the bike at position `bike` of the setup received.
    #[must_use]
    pub fn copied_bike_name(&self, bike: usize) -> Option<&str> {
        let theirs = self.copying.as_ref()?.theirs.as_ref()?;
        theirs.bikes.get(bike).map(|b| b.name.as_str())
    }

    /// Takes `parts` of the setup received for `target`, a new rider getting the name and
    /// figures in any case. The rider riding now stays the same one.
    ///
    /// # Errors
    /// [`AppError::Reported`] if it cannot be written; nothing changes then.
    pub fn take_copy(&mut self, target: &Target, parts: &[Part]) -> Result<(), AppError> {
        let Some(copying) = &mut self.copying else {
            return Ok(());
        };
        let Some(theirs) = &copying.theirs else {
            return Ok(());
        };
        let id = match target {
            Target::Rider(id) => Some(id.as_str()),
            Target::New => None,
        };
        let before = rider_copy::take(&self.data_dir, id, theirs, parts)
            .map_err(|e| AppError::Reported(Failure::new(Kind::SaveProfile, e)))?;
        copying.before.push(before);
        copying.view.can_undo = true;
        copying.view.offered = false;
        copying.view.taken_there = false;
        copying.send(TAKEN, &[]);
        self.after_copy();
        Ok(())
    }

    /// Puts back what the last [`Self::take_copy`] not yet undone replaced.
    ///
    /// # Errors
    /// [`AppError::Reported`] if it cannot be written.
    pub fn undo_copy(&mut self) -> Result<(), AppError> {
        let Some(copying) = &mut self.copying else {
            return Ok(());
        };
        let Some(before) = copying.before.last() else {
            return Ok(());
        };
        if before.was_new() && before.id() == self.profile.id {
            // Chosen since: the rider in use is not deleted.
            return Ok(());
        }
        rider_copy::put_back(&self.data_dir, before)
            .map_err(|e| AppError::Reported(Failure::new(Kind::SaveProfile, e)))?;
        copying.before.pop();
        copying.view.can_undo = !copying.before.is_empty();
        copying.view.taken_there = false;
        copying.send(UNDONE, &[]);
        self.after_copy();
        Ok(())
    }

    /// The files changed under the riders: read the one in use again, and show the other device
    /// what is here now.
    fn after_copy(&mut self) {
        if let Ok(profile) = profiles::load(&self.data_dir, &self.profile.id) {
            self.profile.profile = profile;
        }
        self.forget_bikes();
        let (dir, id) = (&self.data_dir, &self.profile.id);
        self.buttons
            .set_all(|model| profiles::button_map(dir, id, model));
        self.ride_changed_rider();
        self.send_setup();
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
    use std::time::{Duration, Instant};

    use orqwa_domain::bike::Bike;
    use orqwa_domain::profile::Profile;
    use orqwa_domain::units::{Kilograms, Watts};

    use super::*;
    use crate::tests::temp_dir;

    fn app(name: &str) -> App {
        let dir = temp_dir(name);
        App::new(dir.join("data"), dir.join("cache")).unwrap()
    }

    /// Steps both until `done`.
    fn until(a: &mut App, b: &mut App, what: &str, done: impl Fn(&CopyView, &CopyView) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let (left, right) = (a.copying().unwrap().clone(), b.copying().unwrap().clone());
            if done(&left, &right) {
                return;
            }
            assert!(Instant::now() < deadline, "{what}: {left:?} {right:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A laptop with its rider set up and a tablet as installed, paired.
    fn paired(name: &str) -> (App, App) {
        let (mut laptop, mut tablet) = (
            app(&format!("{name}-laptop")),
            app(&format!("{name}-tablet")),
        );
        let rider = laptop.profile().id.clone();
        let profile = Profile {
            name: "Yuki".to_owned(),
            ftp: Watts(260.0),
            ..Profile::default()
        };
        laptop.save_profile(Some(&rider), profile).unwrap();
        let bike = Bike {
            name: "Aethos".to_owned(),
            mass: Kilograms(6.8),
            ..Bike::default()
        };
        laptop.save_bike(None, bike).unwrap();
        laptop.set_up_bikes().unwrap();

        let port = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|s| s.local_addr())
            .unwrap()
            .port();
        let at = |port| SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
        let options = |listen| Options {
            listen: at(listen),
            ask: vec![at(port)],
            loopback: true,
        };
        laptop.start_copying_with("Linux", options(port)).unwrap();
        tablet.start_copying_with("Android", options(0)).unwrap();
        until(&mut laptop, &mut tablet, "found", |_, t| {
            !t.devices.is_empty()
        });
        let found = tablet.copying().unwrap().devices[0].clone();
        assert_eq!(found.name, "Yuki · Linux");
        tablet.copy_with(found.pin);
        until(&mut laptop, &mut tablet, "digits", |l, t| {
            matches!(
                (&l.stage, &t.stage),
                (Stage::Comparing { code: a, .. }, Stage::Comparing { code: b, .. }) if a == b
            )
        });
        assert!(
            laptop.copying().unwrap().rider.is_none(),
            "nothing sent yet"
        );
        laptop.confirm_copy_code();
        tablet.confirm_copy_code();
        until(&mut laptop, &mut tablet, "setups", |l, t| {
            l.rider.is_some() && t.rider.is_some()
        });
        (laptop, tablet)
    }

    fn all(changes: &[Change]) -> Vec<Part> {
        changes.iter().map(|c| c.part).collect()
    }

    #[test]
    fn a_new_tablet_gets_the_laptops_rider_and_can_undo_it() {
        let (mut laptop, mut tablet) = paired("copy-get");
        let before = tablet.profile().clone();
        let bikes_before = tablet.bikes();
        // Nobody has set the tablet up: its one rider becomes the laptop's.
        let target = tablet.copy_target().unwrap();
        assert_eq!(target, Target::Rider(before.id.clone()));
        let changes = tablet.copy_changes(&target);
        assert!(all(&changes).contains(&Part::Rider));
        // In two steps, which are undone one by one.
        tablet.take_copy(&target, &[Part::Rider]).unwrap();
        tablet.take_copy(&target, &all(&changes)).unwrap();
        assert_eq!(tablet.profile().profile.ftp, Watts(260.0));
        let names = |app: &App| -> Vec<String> {
            let bikes = app.bikes().bikes;
            bikes.into_iter().map(|b| b.bike.name).collect()
        };
        assert_eq!(names(&tablet), names(&laptop));
        assert_eq!(tablet.copy_changes(&target), []);
        until(&mut laptop, &mut tablet, "told", |l, _| l.taken_there);
        // The laptop itself changed nothing.
        assert_eq!(laptop.profile().profile.name, "Yuki");

        tablet.undo_copy().unwrap();
        assert_eq!(tablet.profile().profile.ftp, Watts(260.0));
        assert!(tablet.copying().unwrap().can_undo);
        tablet.undo_copy().unwrap();
        until(&mut laptop, &mut tablet, "told", |l, _| !l.taken_there);
        assert_eq!(*tablet.profile(), before);
        assert_eq!(tablet.bikes(), bikes_before);
        assert!(!tablet.copying().unwrap().can_undo);
        laptop.shutdown();
        tablet.shutdown();
    }

    #[test]
    fn a_setup_sent_waits_for_the_rider_on_the_other_device_and_overwrites_nobody_else() {
        let (mut laptop, mut tablet) = paired("copy-send");
        // The laptop's rider is Yuki; the tablet's is asked to be copied there.
        let target = laptop.copy_target().unwrap();
        assert_eq!(target, Target::New, "Yuki is not the tablet's rider");
        tablet.offer_copy();
        until(&mut laptop, &mut tablet, "offered", |l, _| l.offered);
        assert_eq!(laptop.profiles().len(), 1, "an offer alone changes nothing");

        // The rider closes the page there, and chooses here: it is all still here, as is undo.
        tablet.stop_copying();
        let deadline = Instant::now() + Duration::from_secs(20);
        while laptop.copying().unwrap().stage != Stage::Searching {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        let view = laptop.copying().unwrap();
        assert!(view.offered && view.ending == Some(Ending::There));
        laptop.take_copy(&target, &[]).unwrap();
        assert_eq!(laptop.profiles().len(), 2);
        assert_eq!(laptop.profile().profile.name, "Yuki", "still riding");
        assert!(laptop.copying().unwrap().can_undo);
        laptop.undo_copy().unwrap();
        assert_eq!(laptop.profiles().len(), 1);
        laptop.shutdown();
        tablet.shutdown();
    }
}
