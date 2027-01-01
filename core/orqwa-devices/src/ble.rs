//! Bluetooth LE discovery and drivers for FTMS and Tacx trainers, power meters, cadence sensors,
//! heart-rate sensors, Shimano Di2 shifters and the Zwift Click, original and v2.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use std::collections::{BTreeSet, HashMap, HashSet};

use btleplug::api::bleuuid::uuid_from_u16;
use btleplug::api::{
    Central, CentralEvent, CharPropFlags, Characteristic, Manager as _, Peripheral as _,
    PeripheralProperties, RetrievePeripheralsOptions, ValueNotification, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral, PeripheralId};
use futures::StreamExt;
use orqwa_domain::battery::Battery;
pub use orqwa_domain::shifting::ControllerModel;
use orqwa_domain::shifting::SideState;
use orqwa_domain::telemetry::{Telemetry, TrainerControl};
use orqwa_domain::units::Rpm;
use tokio::time::{sleep, timeout};
use tracing::{debug, info, trace, warn};

use crate::battery;
use crate::cycling_power;
use crate::di2;
use crate::ftms::{self, ControlResult, ResistanceRange};
use crate::handle::{DeviceError, DeviceEvent, DeviceHandle, DriverChannels, Identity};
use crate::heart_rate;
use crate::scans::{Scan, Scans};
use crate::speed_cadence;
use crate::tacx;
use crate::trainer::TrainerDriver;
use crate::zwift_click;
use crate::zwift_click_v2::{self, Answer, Side};

const RECONNECT_DELAY: Duration = Duration::from_secs(2);
/// The longest wait between attempts at a device that keeps failing (asleep, out of reach):
/// often enough to find it soon after it wakes, rarely enough not to keep the adapter busy for
/// the devices that are there.
const RECONNECT_DELAY_MAX: Duration = Duration::from_secs(30);
/// How long a left half that advertised may take to join (R397): the right half's buttons
/// wait meanwhile, and its keepalive; a pod sleeps only after about a minute without one.
const HALF_JOIN_TIMEOUT: Duration = Duration::from_secs(6);
/// After a left half did not join, the next try waits at least this long.
const HALF_RETRY: Duration = Duration::from_secs(30);
/// The weakest signal an unknown left half may join with: it sits on the rider's own
/// handlebar, a neighbour's a few metres away is weaker (R397).
const HALF_NEAR_DBM: i16 = -70;
/// How long after a device is lost, or a pair connects without its left half, velo^orbit
/// listens for it (R397): a device gone for good, such as a strap taken off or a pod not used,
/// does not keep the adapter scanning, and is tried at the usual pace from then on.
const WATCH_FOR: Duration = Duration::from_secs(600);
/// The least wait before a device that advertises is tried again: one that is there but fails
/// is not tried at every advertisement.
const ADVERT_FLOOR: Duration = Duration::from_secs(5);
/// How often one nearby device is asked whether it is the missing left half: a crowd of
/// advertisements does not hold up the controller's messages.
const ASK_AGAIN: Duration = Duration::from_secs(5);
/// How often the log tells what a trainer was asked to brake and what it measured, so a ride's
/// resistance can be checked against the road afterwards.
const TRAINER_REPORT: Duration = Duration::from_secs(10);
/// How often a connection is checked: an adapter's events can be lost in a crowd of
/// advertisements, a disconnection among them, and a device must not seem connected and stay
/// silent.
const CONNECTED_CHECK: Duration = Duration::from_secs(5);

/// The wait before the next attempt after `failures` failed in a row: doubling from
/// [`RECONNECT_DELAY`] up to [`RECONNECT_DELAY_MAX`].
fn reconnect_delay(failures: u32) -> Duration {
    let doublings = failures.saturating_sub(1).min(8);
    (RECONNECT_DELAY * 2u32.pow(doublings)).min(RECONNECT_DELAY_MAX)
}
/// The longest a device's link in the role it leaves may take to end (R422).
const HANDOVER_TIMEOUT: Duration = Duration::from_secs(5);
/// A cadence the cadence service told longer ago than this is no longer the rider's.
const SERVICE_CADENCE_FRESH: Duration = Duration::from_secs(3);
/// How long a reconnect scans for a device the system no longer knows.
const RECONNECT_SCAN: Duration = Duration::from_secs(5);
/// How long connecting and setting up may take before the attempt starts over.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// The longest a trainer may take to tell its maker and model, both together (R364).
const IDENTITY_TIMEOUT: Duration = Duration::from_secs(2);
/// Device Information's manufacturer name and model number characteristics.
const MANUFACTURER_NAME: u16 = 0x2A29;
const MODEL_NUMBER: u16 = 0x2A24;
/// Device Information's firmware revision characteristic.
const FIRMWARE_REVISION: u16 = 0x2A26;
/// A battery that does not answer in this time stays unknown rather than holding up the
/// connection (R97).
const BATTERY_TIMEOUT: Duration = Duration::from_secs(3);

/// What a discovered device can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    /// A controllable trainer (FTMS or Tacx FE-C over Bluetooth).
    Trainer,
    /// A heart-rate sensor.
    HeartRateSensor,
    /// A power meter (Cycling Power Service), e.g. power pedals.
    PowerMeter,
    /// A cadence sensor (Cycling Speed and Cadence Service).
    CadenceSensor,
    /// A shifter whose buttons can shift the virtual gears (R7): a [`ControllerModel`].
    Controller,
}

/// A device found by [`Bluetooth::scan`].
#[derive(Debug, Clone)]
pub struct DiscoveredDevice {
    /// Advertised name.
    pub name: String,
    /// Device capability.
    pub kind: DeviceKind,
    /// Which shifter it is, for a controller.
    pub model: Option<ControllerModel>,
    /// Signal strength in dBm at discovery, if known.
    pub rssi: Option<i16>,
    /// What else the same device is, when that measures this too: a trainer or stationary bike
    /// listed as a power meter as well, a power meter listed as a cadence sensor (R422).
    /// `None` for a device of its own.
    pub part_of: Option<DeviceKind>,
    peripheral: Peripheral,
    /// Which of a Click v2's pods it is.
    side: Option<Side>,
    /// A Click v2's other pod, found in the same scan: driven over the same handle.
    partner: Option<Pod>,
}

/// A Click v2's other pod.
#[derive(Debug, Clone)]
struct Pod {
    side: Side,
    peripheral: Peripheral,
}

impl DiscoveredDevice {
    /// The system's identifier for the device, stable on this computer (address or UUID).
    #[must_use]
    pub fn id(&self) -> String {
        format!("{:?}", self.peripheral.id())
    }
}

/// Access to the system's Bluetooth adapter.
#[derive(Clone)]
pub struct Bluetooth {
    adapter: Adapter,
    scans: Scans,
}

impl Bluetooth {
    /// Opens the first Bluetooth adapter.
    ///
    /// # Errors
    /// [`DeviceError::NoAdapter`] if there is none, or the Bluetooth stack's error.
    pub async fn new() -> Result<Self, DeviceError> {
        let manager = Manager::new().await?;
        let adapter = manager
            .adapters()
            .await?
            .into_iter()
            .next()
            .ok_or(DeviceError::NoAdapter)?;
        Ok(Self {
            adapter,
            scans: Scans::default(),
        })
    }

    /// Scans for trainers, power meters, cadence and heart-rate sensors and controllers for
    /// `duration`.
    ///
    /// # Errors
    /// Returns the Bluetooth stack's error.
    pub async fn scan(&self, duration: Duration) -> Result<Vec<DiscoveredDevice>, DeviceError> {
        // Unfiltered: Di2 units do not always advertise their service (see `kind_of`).
        let scan = self.scans.start(&self.adapter).await?;
        sleep(duration).await;
        drop(scan);

        let mut devices = Vec::new();
        for peripheral in self.adapter.peripherals().await? {
            // A device gone while the list is read (the scan may run on for a driver) is
            // skipped: one of them must not fail the whole search.
            let Ok(Some(properties)) = peripheral.properties().await else {
                continue;
            };
            let name = properties
                .local_name
                .clone()
                .or(properties.advertisement_name.clone())
                .unwrap_or_else(|| "Unnamed device".to_owned());
            let capabilities = capabilities(&properties, &name);
            // In the log, so a device the rider misses can be told from one never heard.
            if !(capabilities.is_empty() && properties.local_name.is_none()) {
                info!(
                    device = %name,
                    services = ?properties.services,
                    kinds = ?capabilities.iter().map(|c| c.kind).collect::<Vec<_>>(),
                    "heard"
                );
            }
            devices.extend(capabilities.into_iter().map(|c| DiscoveredDevice {
                name: name.clone(),
                kind: c.kind,
                model: c.model,
                rssi: properties.rssi,
                part_of: c.part_of,
                peripheral: peripheral.clone(),
                side: c.side,
                partner: None,
            }));
        }
        devices.sort_by_key(listing_order);
        Ok(pair_halves(devices))
    }

    /// Connects to a discovered device and keeps it connected until the handle is dropped.
    ///
    /// Must be called within a Tokio runtime.
    #[must_use]
    pub fn connect(&self, device: DiscoveredDevice) -> DeviceHandle {
        self.connect_after(None, device)
    }

    /// Connects `device` as [`Self::connect`] does, once `before`, the same device in the role it
    /// leaves (R422), has let go of it: its late disconnect would drop the new link.
    #[must_use]
    pub fn connect_after(
        &self,
        before: Option<DeviceHandle>,
        device: DiscoveredDevice,
    ) -> DeviceHandle {
        let controllable = device.kind == DeviceKind::Trainer;
        let adapter = self.adapter.clone();
        let scans = self.scans.clone();
        let half_known = device.partner.as_ref().map(|pod| pod.peripheral.id());
        DeviceHandle::spawn(device.name.clone(), controllable, move |channels| {
            let driver = Driver {
                connected: false,
                adapter,
                scans,
                device,
                channels,
                last_control: None,
                measured: Telemetry::default(),
                resistance_range: ResistanceRange::default(),
                trainer: Box::new(ResistanceRange::default()),
                tacx_controls: tacx::Controls::default(),
                tacx_readings: tacx::Readings::default(),
                buttons: di2::Buttons::default(),
                click: zwift_click::Buttons::default(),
                click_v2: zwift_click_v2::Buttons::default(),
                keepalive: Vec::new(),
                half_scan: None,
                half_known,
                half_tried: None,
                asked: HashMap::new(),
                lost_scan: None,
                not_halves: HashSet::new(),
                heard: Vec::new(),
                lock: None,
                sides_told: None,
                answered: Vec::new(),
                battery: Battery::default(),
                cadence: cycling_power::Cadence::default(),
                service_cadence: None,
                service_counter: cycling_power::Cadence::default(),
            };
            async move {
                if let Some(before) = before {
                    before.close(HANDOVER_TIMEOUT).await;
                }
                driver.run().await;
            }
        })
    }
}

/// One thing a device can be used as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Capability {
    kind: DeviceKind,
    model: Option<ControllerModel>,
    side: Option<Side>,
    part_of: Option<DeviceKind>,
}

impl Capability {
    fn sensor(kind: DeviceKind, part_of: Option<DeviceKind>) -> Self {
        Self {
            kind,
            model: None,
            side: None,
            part_of,
        }
    }

    fn controller(model: ControllerModel, side: Option<Side>) -> Self {
        Self {
            kind: DeviceKind::Controller,
            model: Some(model),
            side,
            part_of: None,
        }
    }
}

/// Everything an advertising device can be used as, the fullest first (R422): a stationary
/// bike with a power meter offers both the trainer's service and the meter's, and the rider
/// may want either. Empty for a device of no use on a ride.
fn capabilities(properties: &PeripheralProperties, name: &str) -> Vec<Capability> {
    // Some sensors name their service only beside its data.
    let offers = |service: u16| {
        let service = uuid_from_u16(service);
        properties.services.contains(&service) || properties.service_data.contains_key(&service)
    };
    let trainer = is_trainer(properties);
    let meter = offers(cycling_power::SERVICE);
    let mut found = Vec::new();
    if trainer {
        found.push(Capability::sensor(DeviceKind::Trainer, None));
    }
    if meter {
        let part_of = trainer.then_some(DeviceKind::Trainer);
        found.push(Capability::sensor(DeviceKind::PowerMeter, part_of));
    }
    if found.is_empty() && offers(heart_rate::SERVICE) {
        found.push(Capability::sensor(DeviceKind::HeartRateSensor, None));
    } else if offers(speed_cadence::SERVICE) {
        let part_of = found.first().map(|fullest| fullest.kind);
        found.push(Capability::sensor(DeviceKind::CadenceSensor, part_of));
    }
    if !found.is_empty() {
        return found;
    }
    if let Some((model, side)) = zwift_model(properties, name) {
        found.push(Capability::controller(model, side));
    } else if properties.services.iter().any(|s| s.to_string() == di2::SERVICE)
        || properties.manufacturer_data.contains_key(&di2::MANUFACTURER)
        // Rear derailleurs advertise as their model, e.g. "RDR9250".
        || name.starts_with("RDR")
    {
        found.push(Capability::controller(ControllerModel::Di2, None));
    }
    found
}

/// The order devices are listed in: those of their own before what is part of another, so a
/// search takes the pedals before the trainer's own power; then the nearest first.
fn listing_order(device: &DiscoveredDevice) -> (bool, std::cmp::Reverse<Option<i16>>) {
    (device.part_of.is_some(), std::cmp::Reverse(device.rssi))
}

/// Which Zwift shifter an advertisement is, and which of a Click v2's pods. Zwift's advertising
/// data names the model; without it (some stacks pass it on, some not) the unit's service or
/// its name tells, which the Play, the Ride and the Click v2's pods share, so those are only
/// kept out, or told apart, where the data is there.
fn zwift_model(
    properties: &PeripheralProperties,
    name: &str,
) -> Option<(ControllerModel, Option<Side>)> {
    match properties
        .manufacturer_data
        .get(&zwift_click::MANUFACTURER)
        .and_then(|data| data.first())
    {
        Some(&zwift_click::DEVICE_TYPE) => Some((ControllerModel::ZwiftClick, None)),
        Some(&device_type) => {
            Side::from_device_type(device_type).map(|(model, side)| (model, Some(side)))
        }
        None => (properties
            .services
            .iter()
            .any(|s| is_zwift_service(&s.to_string()))
            || name == zwift_click::NAME)
            .then_some((ControllerModel::ZwiftClick, None)),
    }
}

/// A timer whose ticks missed while the session was busy come once, not as a burst.
fn steady(period: Duration) -> tokio::time::Interval {
    let mut interval = tokio::time::interval(period);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    interval
}

/// The buttons' event for `presses`, if any, logged: a press that changed nothing on screen
/// can be told from one that never came.
fn pressed(name: &str, presses: Vec<orqwa_domain::shifting::ButtonPress>) -> Option<DeviceEvent> {
    if presses.is_empty() {
        return None;
    }
    info!(device = %name, ?presses, "buttons");
    Some(DeviceEvent::Buttons(presses))
}

/// Whether an advertisement's manufacturer data is the `side` half of `model`'s pair (R397).
fn is_half(model: ControllerModel, side: Side, manufacturer_data: &HashMap<u16, Vec<u8>>) -> bool {
    manufacturer_data
        .get(&zwift_click::MANUFACTURER)
        .and_then(|data| data.first())
        .and_then(|&device_type| Side::from_device_type(device_type))
        == Some((model, side))
}

/// Joins the two halves of a Click v2, and of a Zwift Ride's controllers (R337), each found as
/// devices of their own, into one device driven over one handle (R77): the right half first,
/// as it is never locked, the left as its partner. A half alone is the device by itself; a
/// second pair of the same kind in reach is left out.
fn pair_halves(devices: Vec<DiscoveredDevice>) -> Vec<DiscoveredDevice> {
    let paired = [
        (ControllerModel::ZwiftClickV2, zwift_click_v2::NAME),
        (ControllerModel::ZwiftRide, zwift_click_v2::RIDE_NAME),
    ];
    let (halves, mut others): (Vec<_>, Vec<_>) = devices
        .into_iter()
        .partition(|d| paired.iter().any(|(model, _)| d.model == Some(*model)));
    for (model, name) in paired {
        let mut right = None;
        let mut left = None;
        for device in halves.iter().filter(|d| d.model == Some(model)) {
            match device.side {
                Some(Side::Right) if right.is_none() => right = Some(device.clone()),
                Some(Side::Left) if left.is_none() => left = Some(device.clone()),
                _ => {}
            }
        }
        let pair = match (right, left) {
            (Some(mut right), Some(left)) => {
                right.rssi = right.rssi.max(left.rssi);
                right.partner = Some(Pod {
                    side: Side::Left,
                    peripheral: left.peripheral,
                });
                Some(right)
            }
            (Some(half), None) | (None, Some(half)) => Some(half),
            (None, None) => None,
        };
        if let Some(mut pair) = pair {
            name.clone_into(&mut pair.name);
            others.push(pair);
        }
    }
    others.sort_by_key(listing_order);
    others
}

/// A device's notifications, each with the Click v2 pod it came from.
type Notifications =
    std::pin::Pin<Box<dyn futures::Stream<Item = (Option<Side>, ValueNotification)> + Send>>;

/// What one of the adapter's events means to a session.
enum Heard {
    /// The session ends: the device or its partner disconnected.
    End,
    /// The pair's missing half advertised, ready to join (R397, R407).
    Half(PeripheralId),
    Nothing,
}

/// Whether the device and its partner, if any, are still connected; a stack that cannot tell
/// is believed connected, its events tell otherwise.
async fn still_connected(peripheral: &Peripheral, partner: Option<&Pod>) -> bool {
    peripheral.is_connected().await.unwrap_or(true)
        && match partner {
            Some(pod) => pod.peripheral.is_connected().await.unwrap_or(true),
            None => true,
        }
}

enum SessionEnd {
    HandleDropped,
    Disconnected,
}

struct Driver {
    /// The session under way got as far as connected: a failure after it is a drop, retried
    /// at once, not one more failed attempt (R365).
    connected: bool,
    adapter: Adapter,
    scans: Scans,
    device: DiscoveredDevice,
    channels: DriverChannels,
    last_control: Option<TrainerControl>,
    /// The trainer's latest measurements, for its report to the log.
    measured: Telemetry,
    resistance_range: ResistanceRange,
    trainer: Box<dyn TrainerDriver>,
    tacx_controls: tacx::Controls,
    /// A Tacx trainer's readings, sent on separate pages in turn.
    tacx_readings: tacx::Readings,
    /// Decodes a Di2 shifter's button indications.
    buttons: di2::Buttons,
    /// Decodes a Zwift Click's button states.
    click: zwift_click::Buttons,
    /// Decodes a Zwift Click v2's pods' button states.
    click_v2: zwift_click_v2::Buttons,
    /// Where a Click v2's handshake is written again every [`zwift_click_v2::KEEPALIVE`].
    keepalive: Vec<(Peripheral, Characteristic)>,
    /// The Click v2's pods that answered the handshake since connecting: later answers are to
    /// the keepalive, every few seconds, so they go to the trace log only.
    answered: Vec<Side>,
    /// What the device told of its batteries since connecting (R97).
    battery: Battery,
    /// The kinds of message each pod sent since connecting, each logged once.
    heard: Vec<(Side, u8)>,
    /// What a pair's left half says of Zwift's lock, while it is connected (R407).
    lock: Option<zwift_click_v2::Lock>,
    /// How the halves were last told to be doing, so that only a change is told.
    sides_told: Option<(SideState, SideState)>,
    /// The scan held while a pair's left half is missing (R397), so that it is heard as it
    /// wakes: let go when it joins or the session ends.
    half_scan: Option<Scan>,
    /// The other half this half was found or joined with: once known, no other joins.
    half_known: Option<PeripheralId>,
    /// Devices already found not to be a left half of the pair: each is asked of once.
    not_halves: HashSet<PeripheralId>,
    /// When a left half last tried to join.
    half_tried: Option<Instant>,
    /// When each nearby device was last asked whether it is the left half.
    asked: HashMap<PeripheralId, Instant>,
    /// The scan held while the device is missing (R397), let go once it connects.
    lost_scan: Option<Scan>,
    /// A power meter's or cadence sensor's cadence, from its crank counter.
    cadence: cycling_power::Cadence,
    /// What a power meter's cadence service told last, and when: told with its power, for a
    /// meter whose power carries no crank counter (R422).
    service_cadence: Option<(Rpm, Instant)>,
    /// Works that cadence out.
    service_counter: cycling_power::Cadence,
}

impl Driver {
    async fn run(mut self) {
        let closed = self.channels.events.clone();
        let mut first = true;
        let mut failures = 0;
        let mut lost_at: Option<Instant> = None;
        loop {
            let attempt = async {
                // The device found by the scan is fresh; after a drop it must be found again.
                if !std::mem::take(&mut first) {
                    self.find_again().await?;
                }
                let end = self.session().await;
                self.half_scan = None;
                end
            };
            let end = tokio::select! {
                end = attempt => end,
                () = closed.closed() => break,
            };
            if std::mem::take(&mut self.connected) {
                failures = 0;
                lost_at = Some(Instant::now());
            }
            let since = *lost_at.get_or_insert_with(Instant::now);
            let failure = match end {
                Ok(SessionEnd::HandleDropped) => break,
                Ok(SessionEnd::Disconnected) => {
                    info!(device = %self.device.name, "disconnected");
                    failures = 0;
                    None
                }
                Err(error) => {
                    warn!(device = %self.device.name, %error, "connection failed");
                    failures += 1;
                    // BlueZ goes on connecting after its own reply times out, and refuses
                    // every later attempt as already in progress until that one is cancelled.
                    let _ = timeout(RECONNECT_DELAY, self.device.peripheral.disconnect()).await;
                    Some(error.to_string())
                }
            };
            self.disconnect_partner().await;
            if self
                .channels
                .events
                .send(DeviceEvent::Disconnected)
                .await
                .is_err()
            {
                break;
            }
            // The rider sees why, beside the device, while the driver tries again (R80).
            if let Some(reason) = failure
                && self
                    .channels
                    .events
                    .send(DeviceEvent::Failed(reason))
                    .await
                    .is_err()
            {
                break;
            }
            let delay = reconnect_delay(failures);
            let watching = since.elapsed() < WATCH_FOR;
            if !watching {
                self.lost_scan = None;
            } else if self.lost_scan.is_none() {
                self.lost_scan = self.scans.start(&self.adapter).await.ok();
            }
            tokio::select! {
                () = sleep(delay) => {}
                () = async {
                    sleep(delay.min(ADVERT_FLOOR)).await;
                    self.until_advertised().await;
                }, if watching => {}
                () = self.channels.events.closed() => break,
            }
        }
        // The session may have been dropped mid-look, its scan still on.
        self.half_scan = None;
        self.lost_scan = None;
        let (disconnected, ()) = futures::join!(
            self.device.peripheral.disconnect(),
            self.disconnect_partner()
        );
        if let Err(error) = disconnected {
            debug!(device = %self.device.name, %error, "disconnect failed");
        }
    }

    /// Waits until the device, missing after a drop, advertises again, as a shifter woken by a
    /// press does: it is tried then, not after the wait between attempts (R397). The scan held
    /// meanwhile lets it be heard.
    async fn until_advertised(&self) {
        let id = self.device.peripheral.id();
        if let Ok(mut events) = self.adapter.events().await {
            while let Some(event) = events.next().await {
                if let CentralEvent::DeviceDiscovered(seen)
                | CentralEvent::DeviceUpdated(seen)
                | CentralEvent::RssiUpdate { id: seen, .. }
                | CentralEvent::ManufacturerDataAdvertisement { id: seen, .. } = event
                    && seen == id
                {
                    info!(device = %self.device.name, "advertising again");
                    return;
                }
            }
        }
        std::future::pending::<()>().await;
    }

    /// Whether the device is a half of a pair (a Click v2's pods, a Zwift Ride's controllers),
    /// whose other half may join it (R397, R407). A Ride's left half alone relays the right's
    /// buttons, but not once Zwift's lock silences it: the right half joins it too, and each
    /// half's own buttons count from then on ([`Self::decode_halves`]).
    fn pairs(&self) -> bool {
        self.device.side.is_some()
            && matches!(
                self.device.model,
                Some(ControllerModel::ZwiftClickV2 | ControllerModel::ZwiftRide)
            )
    }

    /// Clears what the last connection learnt: a new one tells it again.
    fn forget_last_connection(&mut self) {
        self.keepalive.clear();
        self.answered.clear();
        self.heard.clear();
        self.lock = None;
        self.sides_told = None;
        self.battery = Battery::default();
        self.measured = Telemetry::default();
        self.tacx_controls = tacx::Controls::default();
        self.tacx_readings = tacx::Readings::default();
    }

    /// What a notification tells, its measurements kept for the trainer's report.
    fn read(
        &mut self,
        side: Option<Side>,
        notification: &ValueNotification,
    ) -> Option<DeviceEvent> {
        let event = self.decode(side, notification);
        if let Some(DeviceEvent::Telemetry(telemetry)) = &event {
            self.measured.merge(telemetry);
        }
        event
    }

    /// Passes on what a notification tells, and how the halves are doing if it changed that;
    /// false once no one listens.
    async fn pass_on(
        &mut self,
        side: Option<Side>,
        notification: &ValueNotification,
        with_partner: bool,
    ) -> bool {
        if let Some(event) = self.read(side, notification)
            && self.channels.events.send(event).await.is_err()
        {
            return false;
        }
        self.tell_sides(with_partner).await
    }

    /// Lets the look for the left half go once [`WATCH_FOR`] has passed since connecting.
    fn stop_looking_after(&mut self, connected_at: Instant) {
        if self.half_scan.is_some() && connected_at.elapsed() >= WATCH_FOR {
            info!(device = %self.device.name, "other half not heard: looked for at the next connection");
            self.half_scan = None;
        }
    }

    /// Logs what the trainer was last asked to brake and what it measures now.
    fn report_trainer(&self) {
        let Some(control) = &self.last_control else {
            return;
        };
        let measured = self.measured;
        info!(
            device = %self.device.name,
            asked = ?control,
            power_w = measured.power.map(|p| p.0.round()),
            cadence_rpm = measured.cadence.map(|c| c.0.round()),
            speed_kmh = measured.speed.map(|v| (v.0 * 36.0).round() / 10.0),
            "trainer"
        );
    }

    /// How the halves' buttons are doing (R399, R407). A connected right half works: it is
    /// never locked. A connected left half is as its [`zwift_click_v2::Lock`] has it. A Ride's
    /// left half alone relays the right's buttons, which are then as the left's own. A device
    /// in one piece works whole.
    fn sides(&self, with_partner: bool) -> (SideState, SideState) {
        let Some(side) = self.device.side else {
            return (SideState::Working, SideState::Working);
        };
        let left = if with_partner || side == Side::Left {
            self.lock
                .as_ref()
                .map_or(SideState::Working, zwift_click_v2::Lock::state)
        } else {
            SideState::Off
        };
        let right = if with_partner || side == Side::Right {
            SideState::Working
        } else if self.device.model == Some(ControllerModel::ZwiftRide) {
            left
        } else {
            SideState::Off
        };
        (left, right)
    }

    /// Tells how the halves are doing if that changed since it was last told; false once no
    /// one listens.
    async fn tell_sides(&mut self, with_partner: bool) -> bool {
        let sides = self.sides(with_partner);
        if self.sides_told == Some(sides) {
            return true;
        }
        self.sides_told = Some(sides);
        let (left, right) = sides;
        self.channels
            .events
            .send(DeviceEvent::Sides { left, right })
            .await
            .is_ok()
    }

    /// Counts each half's own buttons once both are connected; a Ride's left half alone
    /// relays the right half's, which then count from it.
    fn decode_halves(&mut self, with_partner: bool) {
        let ride = self.device.model == Some(ControllerModel::ZwiftRide);
        self.click_v2 = if ride && self.device.side == Some(Side::Left) && !with_partner {
            zwift_click_v2::Buttons::left_alone()
        } else {
            zwift_click_v2::Buttons::default()
        };
    }

    /// Connects the missing half that advertised as `id` to the one connected, without dropping
    /// it (R397). Returns the half that joined.
    async fn join_half(
        &mut self,
        id: &PeripheralId,
        notifications: Notifications,
    ) -> (Notifications, Option<Pod>) {
        self.half_tried = Some(Instant::now());
        let Ok(peripheral) = self.adapter.peripheral(id).await else {
            return (notifications, None);
        };
        let pod = Pod {
            side: self.device.side.map_or(Side::Left, Side::other),
            peripheral,
        };
        info!(device = %self.device.name, pod = pod.side.name(), "other half in reach");
        // Known before connecting, so that letting the device go mid-join disconnects it too.
        let before = self.device.partner.replace(pod.clone());
        let (notifications, joined) = self
            .set_up_partner(&pod, notifications, HALF_JOIN_TIMEOUT)
            .await;
        if !joined {
            // The half found with this one stays its partner, tried again at each reconnect.
            self.device.partner = before;
            return (notifications, None);
        }
        self.half_known = Some(pod.peripheral.id());
        self.half_scan = None;
        info!(device = %self.device.name, halves = 2, "connected");
        self.decode_halves(true);
        // A closed channel ends the session at its next turn.
        let _ = self.tell_sides(true).await;
        if self.battery.is_known() {
            let _ = self
                .channels
                .events
                .send(DeviceEvent::Battery(self.battery))
                .await;
        }
        (notifications, Some(pod))
    }

    /// What one of the adapter's events means to the session: its end, as this device's or
    /// its partner's disconnection, or the end of the events, does; or the left half that a
    /// pair running on its right half misses, advertising (R397).
    async fn hear(&mut self, event: Option<CentralEvent>, partner: Option<&Pod>) -> Heard {
        let (id, data) = match event {
            Some(CentralEvent::DeviceDisconnected(id)) => {
                let ours = id == self.device.peripheral.id()
                    || partner.is_some_and(|p| p.peripheral.id() == id);
                return if ours { Heard::End } else { Heard::Nothing };
            }
            None => return Heard::End,
            Some(CentralEvent::ManufacturerDataAdvertisement {
                id,
                manufacturer_data,
            }) => (id, Some(manufacturer_data)),
            Some(
                CentralEvent::DeviceDiscovered(id)
                | CentralEvent::DeviceUpdated(id)
                | CentralEvent::RssiUpdate { id, .. },
            ) => (id, None),
            Some(_) => return Heard::Nothing,
        };
        if partner.is_none() && self.half_scan.is_some() && self.joins(&id, data).await {
            Heard::Half(id)
        } else {
            Heard::Nothing
        }
    }

    /// Whether the device that advertised as `id` is this pair's missing half, ready to join:
    /// the one known, or, before one is, any near one; not within [`HALF_RETRY`] of a try.
    /// `BlueZ` tells a device seen anew without its data: it is read then, once per device.
    async fn joins(&mut self, id: &PeripheralId, data: Option<HashMap<u16, Vec<u8>>>) -> bool {
        let (Some(model), Some(side)) = (self.device.model, self.device.side) else {
            return false;
        };
        let missing = side.other();
        if *id == self.device.peripheral.id()
            || self.not_halves.contains(id)
            || self.half_known.as_ref().is_some_and(|known| known != id)
            || self
                .half_tried
                .is_some_and(|tried| tried.elapsed() < HALF_RETRY)
            || self
                .asked
                .get(id)
                .is_some_and(|asked| asked.elapsed() < ASK_AGAIN)
        {
            return false;
        }
        self.asked.insert(id.clone(), Instant::now());
        if let Some(data) = &data
            && !data.is_empty()
            && !is_half(model, missing, data)
        {
            self.not_halves.insert(id.clone());
            return false;
        }
        let Ok(peripheral) = self.adapter.peripheral(id).await else {
            return false;
        };
        let Ok(Some(properties)) = peripheral.properties().await else {
            return false;
        };
        if !is_half(model, missing, &properties.manufacturer_data) {
            // A device seen anew may not have told its data yet: only data that says
            // otherwise rules it out.
            if !properties.manufacturer_data.is_empty() {
                self.not_halves.insert(id.clone());
            }
            return false;
        }
        self.half_known.is_some() || properties.rssi.is_some_and(|rssi| rssi >= HALF_NEAR_DBM)
    }

    /// Drops a Click v2's other pod with the first: the two are connected again together.
    async fn disconnect_partner(&self) {
        if let Some(partner) = &self.device.partner
            && let Err(error) = partner.peripheral.disconnect().await
        {
            let pod = partner.side.name();
            debug!(device = %self.device.name, pod, %error, "disconnect failed");
        }
    }

    /// Looks the device up again after it dropped, and a Click v2's other pod with it. A pod
    /// not found (asleep, out of reach) leaves the other to go on alone; it is looked for again
    /// the next time.
    async fn find_again(&mut self) -> Result<(), DeviceError> {
        let name = self.device.name.clone();
        self.device.peripheral = find_peripheral(
            &self.adapter,
            &self.scans,
            self.device.peripheral.id(),
            &name,
        )
        .await?;
        if let Some(partner) = &mut self.device.partner {
            match find_peripheral(&self.adapter, &self.scans, partner.peripheral.id(), &name).await
            {
                Ok(peripheral) => partner.peripheral = peripheral,
                Err(error) => {
                    warn!(device = %name, pod = partner.side.name(), %error, "pod not found");
                }
            }
        }
        Ok(())
    }

    /// Connects the device and a pair's other half, if it has one; returns their notifications,
    /// a trainer's control point and the other half if it joined.
    async fn connect_halves(
        &mut self,
        peripheral: &Peripheral,
    ) -> Result<(Notifications, Option<Characteristic>, Option<Pod>), DeviceError> {
        let set_up = timeout(CONNECT_TIMEOUT, self.set_up(peripheral)).await;
        let (notifications, control_point) = match set_up {
            Ok(Ok(set_up)) => set_up,
            Ok(Err(error)) => return Err(error),
            Err(_) => {
                // Otherwise the pending connection may complete later, with no one listening.
                // Bounded: not every stack confirms cancelling a connection never made.
                let _ = timeout(RECONNECT_DELAY, peripheral.disconnect()).await;
                return Err(DeviceError::Timeout);
            }
        };
        let Some(pod) = self.device.partner.clone() else {
            return Ok((notifications, control_point, None));
        };
        let (notifications, joined) = self
            .set_up_partner(&pod, notifications, CONNECT_TIMEOUT)
            .await;
        Ok((notifications, control_point, joined.then_some(pod)))
    }

    /// One connection, from connecting until it drops or the handle goes away; a Click v2's
    /// two pods are one connection here, dropped and made again together.
    async fn session(&mut self) -> Result<SessionEnd, DeviceError> {
        let peripheral = self.device.peripheral.clone();
        let mut central_events = self.adapter.events().await?;
        // A separate sender, so waiting for closure does not borrow `channels` during `next_control`.
        let events = self.channels.events.clone();

        info!(device = %self.device.name, "connecting");
        self.forget_last_connection();
        let (mut notifications, control_point, mut partner) =
            self.connect_halves(&peripheral).await?;
        let mut check = steady(CONNECTED_CHECK);
        let mut report = steady(TRAINER_REPORT);
        if partner.is_none() && self.pairs() {
            self.half_scan = self.scans.start(&self.adapter).await.ok();
        }
        if self.device.kind == DeviceKind::Trainer {
            self.read_identity(&peripheral).await;
        }
        let halves = if partner.is_some() { 2 } else { 1 };
        info!(device = %self.device.name, halves, "connected");
        self.connected = true;
        self.lost_scan = None;
        let connected_at = Instant::now();
        self.decode_halves(partner.is_some());
        if events.send(DeviceEvent::Connected).await.is_err()
            || !self.tell_sides(partner.is_some()).await
            || (self.battery.is_known()
                && events
                    .send(DeviceEvent::Battery(self.battery))
                    .await
                    .is_err())
        {
            return Ok(SessionEnd::HandleDropped);
        }

        let mut keepalive = steady(zwift_click_v2::KEEPALIVE);
        // The first tick is at once, and the handshake was just written.
        keepalive.tick().await;
        let mut trainer_tick = steady(tacx::CONTROL_INTERVAL);
        loop {
            tokio::select! {
                notification = notifications.next() => {
                    let Some((side, notification)) = notification else {
                        return Ok(SessionEnd::Disconnected);
                    };
                    if !self.pass_on(side, &notification, partner.is_some()).await {
                        return Ok(SessionEnd::HandleDropped);
                    }
                }
                event = central_events.next() => match self.hear(event, partner.as_ref()).await {
                    Heard::End => return Ok(SessionEnd::Disconnected),
                    Heard::Half(id) => {
                        let joined;
                        (notifications, joined) = self.join_half(&id, notifications).await;
                        partner = partner.or(joined);
                    }
                    Heard::Nothing => {}
                },
                control = self.channels.next_control() => {
                    let Some(control) = control else {
                        return Ok(SessionEnd::HandleDropped);
                    };
                    self.last_control = Some(control);
                    if let Some(control_point) = &control_point {
                        let commands = self.trainer.encode_control(&control);
                        if self.tacx_controls.is_active() {
                            self.tacx_controls.replace(commands);
                        } else {
                            for command in commands {
                                peripheral.write(control_point, &command, WriteType::WithResponse).await?;
                            }
                        }
                    }
                }
                _ = trainer_tick.tick(), if self.tacx_controls.is_active() => {
                    if let Some(control_point) = &control_point {
                        let command = self.tacx_controls.next();
                        let write_type = if control_point.properties.contains(CharPropFlags::WRITE_WITHOUT_RESPONSE) {
                            WriteType::WithoutResponse
                        } else {
                            WriteType::WithResponse
                        };
                        peripheral.write(control_point, command, write_type).await?;
                    }
                }
                _ = report.tick(), if control_point.is_some() => self.report_trainer(),
                _ = check.tick() => {
                    if !still_connected(&peripheral, partner.as_ref()).await {
                        return Ok(SessionEnd::Disconnected);
                    }
                    self.stop_looking_after(connected_at);
                }
                _ = keepalive.tick(), if !self.keepalive.is_empty() => {
                    for (pod, control) in &self.keepalive {
                        pod.write(control, zwift_click::HANDSHAKE, WriteType::WithoutResponse).await?;
                    }
                }
                () = events.closed() => return Ok(SessionEnd::HandleDropped),
            }
        }
    }

    /// Connects a Click v2's other pod and joins its notifications to the first's. Without it
    /// (asleep, out of reach, or not answering in time) the first pod goes on alone: the pods
    /// are tried again together when either drops.
    async fn set_up_partner(
        &mut self,
        partner: &Pod,
        notifications: Notifications,
        limit: Duration,
    ) -> (Notifications, bool) {
        let name = self.device.name.clone();
        let pod = partner.side.name();
        let keepalive = self.keepalive.len();
        let set_up = timeout(limit, async {
            partner.peripheral.connect().await?;
            partner.peripheral.discover_services().await?;
            let notifications = partner.peripheral.notifications().await?;
            self.set_up_zwift_click_v2(&partner.peripheral, partner.side)
                .await?;
            self.set_up_battery(&partner.peripheral, Some(partner.side))
                .await;
            Ok::<_, DeviceError>(notifications)
        })
        .await;
        match set_up {
            Ok(Ok(more)) => {
                let side = Some(partner.side);
                let joined: Notifications = Box::pin(futures::stream::select(
                    notifications,
                    more.map(move |notification| (side, notification)),
                ));
                (joined, true)
            }
            Ok(Err(error)) => {
                warn!(device = %name, pod, %error, "pod not connected");
                self.drop_pod(partner, keepalive).await;
                (notifications, false)
            }
            Err(_) => {
                warn!(device = %name, pod, "connecting the pod timed out");
                self.drop_pod(partner, keepalive).await;
                (notifications, false)
            }
        }
    }

    /// Lets go of a pod that did not join: its keepalive would fail and end the session of the
    /// pod that works.
    async fn drop_pod(&mut self, partner: &Pod, keepalive: usize) {
        self.keepalive.truncate(keepalive);
        let _ = timeout(RECONNECT_DELAY, partner.peripheral.disconnect()).await;
    }

    /// Connects, finds the services and subscribes to what the device reports; returns its
    /// notifications and, for a trainer, its control point.
    async fn set_up(
        &mut self,
        peripheral: &Peripheral,
    ) -> Result<(Notifications, Option<Characteristic>), DeviceError> {
        peripheral.connect().await?;
        peripheral.discover_services().await?;
        let side = self.device.side;
        let notifications = peripheral
            .notifications()
            .await?
            .map(move |notification| (side, notification));

        let control_point = match self.device.kind {
            DeviceKind::Trainer => self.set_up_trainer(peripheral).await?,
            DeviceKind::HeartRateSensor => {
                let measurement = characteristic(peripheral, heart_rate::MEASUREMENT)?;
                peripheral.subscribe(&measurement).await?;
                None
            }
            DeviceKind::PowerMeter | DeviceKind::CadenceSensor => {
                // The counter from before a drop may be minutes old.
                self.cadence = cycling_power::Cadence::default();
                self.service_cadence = None;
                self.service_counter = cycling_power::Cadence::default();
                let uuid = if self.device.kind == DeviceKind::PowerMeter {
                    cycling_power::MEASUREMENT
                } else {
                    speed_cadence::MEASUREMENT
                };
                peripheral
                    .subscribe(&characteristic(peripheral, uuid)?)
                    .await?;
                // Some meters tell their cadence only through the cadence service (R422).
                if self.device.kind == DeviceKind::PowerMeter
                    && let Ok(cadence) = characteristic(peripheral, speed_cadence::MEASUREMENT)
                    && let Err(error) = peripheral.subscribe(&cadence).await
                {
                    debug!(device = %self.device.name, %error, "cadence not followed");
                }
                None
            }
            DeviceKind::Controller if self.device.model == Some(ControllerModel::ZwiftClick) => {
                // A button down when the link dropped is let go of as far as ORQWA knows.
                self.click = zwift_click::Buttons::default();
                self.start_zwift_click(peripheral).await?;
                None
            }
            DeviceKind::Controller
                if matches!(
                    self.device.model,
                    Some(ControllerModel::ZwiftClickV2 | ControllerModel::ZwiftRide)
                ) =>
            {
                // A button down when the link dropped is let go of as far as ORQWA knows.
                self.decode_halves(false);
                // Told from the original Click by the advertising data, which names the pod.
                let side = self.device.side.unwrap_or(Side::Right);
                self.set_up_zwift_click_v2(peripheral, side).await?;
                None
            }
            DeviceKind::Controller => {
                // Indications; the system asks to pair the unit first if it is not yet.
                let buttons = peripheral
                    .characteristics()
                    .into_iter()
                    .find(|c| {
                        c.service_uuid.to_string() == di2::SERVICE
                            && c.uuid.to_string().starts_with(di2::BUTTONS_PREFIX)
                    })
                    .ok_or(DeviceError::MissingService(di2::SERVICE))?;
                self.buttons = di2::Buttons::default();
                // Otherwise the first press after connecting only shows where the channels stand.
                if buttons.properties.contains(CharPropFlags::READ) {
                    let name = &self.device.name;
                    match peripheral.read(&buttons).await {
                        Ok(value) => {
                            if let Err(error) = self.buttons.start_from(&value) {
                                debug!(device = %name, %error, "unreadable D-Fly buttons");
                            }
                        }
                        Err(error) => debug!(device = %name, %error, "cannot read D-Fly buttons"),
                    }
                }
                peripheral.subscribe(&buttons).await?;
                None
            }
        };
        self.set_up_battery(peripheral, side).await;
        Ok((Box::pin(notifications), control_point))
    }

    /// Reads how full the battery is where the device has the Battery Service, and follows
    /// its changes where the device notifies them (R97). Many devices have none, and none of
    /// this keeps a device from connecting.
    async fn set_up_battery(&mut self, peripheral: &Peripheral, side: Option<Side>) {
        let Ok(level) = characteristic(peripheral, battery::LEVEL) else {
            return;
        };
        let name = &self.device.name;
        let read = timeout(BATTERY_TIMEOUT, async {
            if level.properties.contains(CharPropFlags::NOTIFY)
                && let Err(error) = peripheral.subscribe(&level).await
            {
                debug!(device = %name, %error, "battery level not followed");
            }
            peripheral.read(&level).await
        })
        .await;
        match read {
            Ok(Ok(value)) => {
                if let Some(level) = battery::parse_level(&value) {
                    // In the log, so a device that drops can be told from a flat battery.
                    info!(device = %name, pod = ?side, level, "battery level");
                    battery::note(&mut self.battery, side, level);
                }
            }
            Ok(Err(error)) => debug!(device = %name, %error, "battery level not read"),
            Err(_) => debug!(device = %name, "reading the battery level timed out"),
        }
    }

    /// Logs the first message of each kind a pod sends in a connection: what a controller says
    /// before it falls silent.
    fn note_kind(&mut self, side: Side, value: &[u8]) {
        self.note_lock(side, value);
        if let Some(&kind) = value.first()
            && !self.heard.contains(&(side, kind))
        {
            self.heard.push((side, kind));
            let name = &self.device.name;
            info!(device = %name, pod = side.name(), kind, ?value, "controller message");
        }
    }

    /// The batteries' event, if a `level` told by the device, or by its `side` of a pair,
    /// changed them (R97).
    fn battery_told(&mut self, side: Option<Side>, level: u8) -> Option<DeviceEvent> {
        let battery = battery::note(&mut self.battery, side, level)?;
        info!(device = %self.device.name, pod = ?side, level, "battery level");
        Some(DeviceEvent::Battery(battery))
    }

    /// Reads who made the trainer and which model it is from its Device Information service
    /// (R364), for the rides it records. Bounded and quiet: a trainer that tells nothing, or
    /// slowly, is ridden all the same under its advertised name.
    async fn read_identity(&mut self, peripheral: &Peripheral) {
        // Asked once per device: a reconnection mid-ride waits for nothing it knows already.
        if self
            .channels
            .identity
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
        {
            return;
        }
        let characteristics = peripheral.characteristics();
        // One deadline for both reads: the connection waits at most that long in all.
        let deadline = tokio::time::Instant::now() + IDENTITY_TIMEOUT;
        let read = |uuid: u16| {
            let wanted = uuid_from_u16(uuid);
            let found = characteristics.iter().find(|c| c.uuid == wanted).cloned();
            async move {
                let characteristic = found?;
                let value = tokio::time::timeout_at(deadline, peripheral.read(&characteristic))
                    .await
                    .ok()?
                    .ok()?;
                let text = String::from_utf8_lossy(&value)
                    .trim_matches(|c: char| c == '\0' || c.is_whitespace())
                    .to_owned();
                (!text.is_empty()).then_some(text)
            }
        };
        let identity = Identity {
            manufacturer: read(MANUFACTURER_NAME).await,
            model: read(MODEL_NUMBER).await,
            firmware: None,
        };
        info!(
            device = %self.device.name,
            manufacturer = identity.manufacturer.as_deref().unwrap_or("-"),
            model = identity.model.as_deref().unwrap_or("-"),
            "device information"
        );
        *self
            .channels
            .identity
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(identity);
    }

    /// Subscribes to a Zwift Click's (or a Click v2 pod's) buttons and starts its session
    /// (R75): it only tells of its buttons after the handshake, which it answers on the
    /// response characteristic. Returns the control characteristic the handshake went to.
    async fn start_zwift_click(
        &mut self,
        peripheral: &Peripheral,
    ) -> Result<Characteristic, DeviceError> {
        // The Click v2's pods keep the characteristics under the Ride's service (#271).
        let expected = if matches!(
            self.device.model,
            Some(ControllerModel::ZwiftClickV2 | ControllerModel::ZwiftRide)
        ) {
            zwift_click::RIDE_SERVICE
        } else {
            zwift_click::SERVICE
        };
        let characteristics = peripheral.characteristics();
        let characteristic = |uuid: &'static str| {
            zwift_characteristic(&characteristics, uuid)
                .ok_or(DeviceError::MissingService(expected))
        };
        let buttons = characteristic(zwift_click::BUTTONS)?;
        let response = characteristic(zwift_click::RESPONSE)?;
        let control = characteristic(zwift_click::CONTROL)?;
        peripheral.subscribe(&response).await?;
        peripheral.subscribe(&buttons).await?;
        peripheral
            .write(&control, zwift_click::HANDSHAKE, WriteType::WithoutResponse)
            .await?;
        Ok(control)
    }

    /// Starts a Click v2 pod's session (R77) as a Click's, then keeps it: a left pod gets the
    /// acknowledgement that keeps it unlocked, and every pod the handshake again every
    /// [`zwift_click_v2::KEEPALIVE`], so it does not fall asleep.
    async fn set_up_zwift_click_v2(
        &mut self,
        peripheral: &Peripheral,
        side: Side,
    ) -> Result<(), DeviceError> {
        let firmware = self.read_firmware(peripheral, side).await;
        let control = self.start_zwift_click(peripheral).await?;
        if side == Side::Left {
            peripheral
                .write(
                    &control,
                    zwift_click_v2::UNLOCK_ACK,
                    WriteType::WithoutResponse,
                )
                .await?;
            let locks = self
                .device
                .model
                .is_some_and(|model| zwift_click_v2::locks(model, firmware.as_deref()));
            self.lock = Some(zwift_click_v2::Lock::new(locks, Instant::now()));
        }
        self.keepalive.push((peripheral.clone(), control));
        Ok(())
    }

    /// Reads a half's firmware version from its Device Information service (R407): a Ride's
    /// decides whether Zwift locks its left half. Kept for the Devices page, the left half's
    /// before the right's. Bounded and quiet: a half that tells none connects all the same.
    async fn read_firmware(&mut self, peripheral: &Peripheral, side: Side) -> Option<String> {
        let revision = characteristic(peripheral, FIRMWARE_REVISION).ok()?;
        let value = timeout(IDENTITY_TIMEOUT, peripheral.read(&revision))
            .await
            .ok()?
            .ok()?;
        let firmware = String::from_utf8_lossy(&value)
            .trim_matches(|c: char| c == '\0' || c.is_whitespace())
            .to_owned();
        if firmware.is_empty() {
            return None;
        }
        info!(device = %self.device.name, pod = side.name(), %firmware, "firmware");
        let mut identity = self
            .channels
            .identity
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let identity = identity.get_or_insert_with(Identity::default);
        if side == Side::Left || identity.firmware.is_none() {
            identity.firmware = Some(firmware.clone());
        }
        Some(firmware)
    }

    /// Takes in what a half sent for what it says of Zwift's lock (R407), the left half's
    /// only: the right is never locked.
    fn note_lock(&mut self, side: Side, value: &[u8]) {
        if side != Side::Left {
            return;
        }
        let Some(lock) = &mut self.lock else {
            return;
        };
        if lock.heard(value, Instant::now()) {
            let name = &self.device.name;
            match lock.state() {
                SideState::Locked => warn!(
                    device = %name,
                    "left half locked by Zwift: it tells of its buttons only shortly after it is switched on"
                ),
                state => info!(device = %name, ?state, "left half"),
            }
        }
    }

    /// Subscribes to trainer data, takes control and restores the last control after a reconnect.
    /// Returns the control point, `None` for a bike that only measures.
    async fn set_up_trainer(
        &mut self,
        peripheral: &Peripheral,
    ) -> Result<Option<Characteristic>, DeviceError> {
        // Not kept from the link before: a list of characteristics may have come incomplete.
        self.channels.measures_only.store(false, Ordering::Relaxed);
        // Prefer FTMS on firmware offering both, just as discovery does.
        if !peripheral
            .characteristics()
            .iter()
            .any(|c| c.service_uuid == uuid_from_u16(ftms::SERVICE))
        {
            let characteristics = peripheral.characteristics();
            let find = |uuid: &str| {
                characteristics
                    .iter()
                    .find(|c| {
                        c.service_uuid.to_string() == tacx::SERVICE && c.uuid.to_string() == uuid
                    })
                    .cloned()
                    .ok_or(DeviceError::MissingService(tacx::SERVICE))
            };
            let data = find(tacx::DATA)?;
            let control_point = find(tacx::CONTROL)?;
            peripheral.subscribe(&data).await?;
            self.trainer = Box::new(tacx::Tacx);
            // No FTMS Request Control or Start command exists on the Tacx tunnel.
            let control = self.last_control.unwrap_or(TrainerControl::Resistance(
                orqwa_domain::units::Percent(0.0),
            ));
            self.tacx_controls
                .replace(self.trainer.encode_control(&control));
            return Ok(Some(control_point));
        }
        self.resistance_range = ResistanceRange::default();
        let data = characteristic(peripheral, ftms::INDOOR_BIKE_DATA)?;
        let Ok(control_point) = characteristic(peripheral, ftms::CONTROL_POINT) else {
            // A stationary bike whose brake is set by hand still tells its power (R422).
            info!(device = %self.device.name, "no control point: it measures only");
            self.channels.measures_only.store(true, Ordering::Relaxed);
            peripheral.subscribe(&data).await?;
            return Ok(None);
        };

        if let Ok(range) = characteristic(peripheral, ftms::SUPPORTED_RESISTANCE_LEVEL_RANGE) {
            match ftms::ResistanceRange::parse(&peripheral.read(&range).await?) {
                Ok(parsed) => self.resistance_range = parsed,
                Err(error) => warn!(device = %self.device.name, %error, "invalid resistance range"),
            }
        }
        debug!(device = %self.device.name, range = ?self.resistance_range, "resistance range");
        self.trainer = Box::new(self.resistance_range);

        peripheral.subscribe(&data).await?;
        peripheral.subscribe(&control_point).await?;
        peripheral
            .write(
                &control_point,
                &ftms::request_control(),
                WriteType::WithResponse,
            )
            .await?;
        peripheral
            .write(
                &control_point,
                &ftms::start_or_resume(),
                WriteType::WithResponse,
            )
            .await?;
        if let Some(control) = &self.last_control {
            let command = ftms::encode_control(control, self.resistance_range);
            peripheral
                .write(&control_point, &command, WriteType::WithResponse)
                .await?;
        }
        Ok(Some(control_point))
    }

    /// What a notification, from a Click v2's `side` if from one, reports.
    fn decode(
        &mut self,
        side: Option<Side>,
        notification: &ValueNotification,
    ) -> Option<DeviceEvent> {
        let name = &self.device.name.clone();
        let (uuid, value) = (notification.uuid, notification.value.as_slice());
        if uuid == uuid_from_u16(ftms::INDOOR_BIKE_DATA) {
            ftms::parse_indoor_bike_data(value)
                .inspect_err(|error| warn!(device = %name, %error, "invalid indoor bike data"))
                .ok()
                .map(DeviceEvent::Telemetry)
        } else if uuid.to_string() == tacx::DATA {
            let page = tacx::parse_page(value)
                .inspect_err(|error| warn!(device = %name, %error, "invalid Tacx data"))
                .ok()?;
            if page[0] == 0x47 && matches!(page[3], 1..=3) {
                warn!(device = %name, command = page[1], status = page[3], "Tacx control rejected");
            }
            self.tacx_readings
                .update(value)
                .ok()
                .flatten()
                .map(DeviceEvent::Telemetry)
        } else if uuid == uuid_from_u16(heart_rate::MEASUREMENT) {
            let heart_rate = heart_rate::parse_measurement(value)
                .inspect_err(|error| warn!(device = %name, %error, "invalid heart rate"))
                .ok()?;
            Some(DeviceEvent::Telemetry(Telemetry {
                heart_rate,
                ..Telemetry::default()
            }))
        } else if uuid == uuid_from_u16(cycling_power::MEASUREMENT) {
            self.decode_power(value)
        } else if uuid == uuid_from_u16(speed_cadence::MEASUREMENT) {
            self.decode_cadence(value)
        } else if uuid.to_string().starts_with(di2::BUTTONS_PREFIX) {
            debug!(device = %name, ?value, "D-Fly buttons");
            let presses = self
                .buttons
                .presses(value)
                .inspect_err(|error| warn!(device = %name, %error, "invalid D-Fly buttons"))
                .ok()?;
            pressed(name, presses)
        } else if uuid == uuid_from_u16(battery::LEVEL) {
            let level = battery::parse_level(value)?;
            self.battery_told(side, level)
        } else if uuid.to_string() == zwift_click::BUTTONS {
            if let Some(level) = zwift_click::battery_level(value) {
                return self.battery_told(side, level);
            }
            let presses = if matches!(
                self.device.model,
                Some(ControllerModel::ZwiftClickV2 | ControllerModel::ZwiftRide)
            ) {
                let side = side?;
                debug!(device = %name, pod = side.name(), ?value, "Click v2 buttons");
                self.note_kind(side, value);
                self.click_v2
                    .presses(side, value, Instant::now())
                    .inspect_err(|error| warn!(device = %name, %error, "invalid Click v2 buttons"))
                    .ok()?
            } else {
                debug!(device = %name, ?value, "Click buttons");
                self.click
                    .presses(value, Instant::now())
                    .inspect_err(|error| warn!(device = %name, %error, "invalid Click buttons"))
                    .ok()?
            };
            pressed(name, presses)
        } else {
            if uuid.to_string() == zwift_click::RESPONSE {
                self.log_zwift_answer(side, value);
            } else if uuid == uuid_from_u16(ftms::CONTROL_POINT) {
                match ftms::parse_control_response(value) {
                    Some(r) if r.result == ControlResult::Success => {
                        debug!(device = %name, request = r.request, "control accepted");
                    }
                    Some(r) => {
                        warn!(device = %name, request = r.request, result = ?r.result, "control rejected");
                    }
                    None => {}
                }
            }
            None
        }
    }

    /// What the cadence service reports. A power meter's is told with its next power instead: the
    /// power's own crank counter is another one, and comes first.
    fn decode_cadence(&mut self, value: &[u8]) -> Option<DeviceEvent> {
        let crank = speed_cadence::parse_measurement(value)
            .inspect_err(
                |error| warn!(device = %self.device.name, %error, "invalid cadence measurement"),
            )
            .ok()??;
        if self.device.kind == DeviceKind::PowerMeter {
            let now = Instant::now();
            if let Some(cadence) = self.service_counter.update(crank, now) {
                self.service_cadence = Some((cadence, now));
            }
            return None;
        }
        let cadence = self.cadence.update(crank, Instant::now())?;
        Some(DeviceEvent::Telemetry(Telemetry {
            cadence: Some(cadence),
            ..Telemetry::default()
        }))
    }

    /// What a power meter's measurement reports: its power, and the cadence if it counts the
    /// crank's turns.
    fn decode_power(&mut self, value: &[u8]) -> Option<DeviceEvent> {
        let measurement = cycling_power::parse_measurement(value)
            .inspect_err(
                |error| warn!(device = %self.device.name, %error, "invalid power measurement"),
            )
            .ok()?;
        let cadence = match measurement.crank {
            Some(crank) => self.cadence.update(crank, Instant::now()),
            None => self
                .service_cadence
                .filter(|(_, at)| at.elapsed() < SERVICE_CADENCE_FRESH)
                .map(|(cadence, _)| cadence),
        };
        Some(DeviceEvent::Telemetry(Telemetry {
            power: Some(measurement.power),
            cadence,
            ..Telemetry::default()
        }))
    }

    /// Tells in the log what a Zwift Click's or a Click v2 pod's answer to the handshake says.
    fn log_zwift_answer(&mut self, side: Option<Side>, value: &[u8]) {
        let name = &self.device.name;
        if matches!(
            self.device.model,
            Some(ControllerModel::ZwiftClickV2 | ControllerModel::ZwiftRide)
        ) {
            let pod = side.map_or("pod", Side::name);
            match zwift_click_v2::answer(value) {
                Answer::Started => match side {
                    Some(side) if !self.answered.contains(&side) => {
                        self.answered.push(side);
                        debug!(device = %name, pod, "Click v2 session started");
                    }
                    _ => trace!(device = %name, pod, "Click v2 keepalive answered"),
                },
                Answer::Locked => {
                    if let Some(side) = side {
                        self.note_lock(side, value);
                    }
                }
                Answer::Stopped => warn!(device = %name, pod, "stopped telling of its buttons"),
                Answer::Unknown => {
                    warn!(device = %name, pod, ?value, "unexpected Click v2 answer");
                }
            }
        } else if value == zwift_click::HANDSHAKE {
            debug!(device = %name, "Click session started");
        } else {
            // An old firmware answers the handshake with its key for an encrypted session,
            // which ORQWA does not speak (ADR 0003).
            warn!(device = %name, ?value, "unexpected Click handshake answer");
        }
    }
}

fn is_trainer(properties: &PeripheralProperties) -> bool {
    properties.services.iter().any(|service| {
        *service == uuid_from_u16(ftms::SERVICE) || service.to_string() == tacx::SERVICE
    })
}

/// Looks a device up again by its identifier after it dropped. The Bluetooth stack may have
/// forgotten the old peripheral (macOS does at once), so connecting it again would fail
/// forever: ask the system for it by identifier, else scan for it.
async fn find_peripheral(
    adapter: &Adapter,
    scans: &Scans,
    id: btleplug::platform::PeripheralId,
    name: &str,
) -> Result<Peripheral, DeviceError> {
    let options = RetrievePeripheralsOptions {
        identifiers: Some(vec![id.clone()]),
        services: None,
    };
    // Not every platform can retrieve; scanning finds the device there.
    let retrieved = adapter
        .retrieve_peripherals(options)
        .await
        .inspect_err(|error| debug!(device = %name, %error, "cannot retrieve"))
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.id() == id);
    if let Some(peripheral) = retrieved {
        return Ok(peripheral);
    }
    if let Ok(peripheral) = adapter.peripheral(&id).await {
        return Ok(peripheral);
    }
    debug!(device = %name, "scanning for the device");
    let scan = scans.start(adapter).await?;
    sleep(RECONNECT_SCAN).await;
    drop(scan);
    adapter
        .peripheral(&id)
        .await
        .map_err(|_| DeviceError::NotFound)
}

/// Whether `service` is one Zwift's shifters put their characteristics under: the original
/// Click's own, or the Ride's that the Click v2's pods and the Play share.
fn is_zwift_service(service: &str) -> bool {
    service == zwift_click::SERVICE || service == zwift_click::RIDE_SERVICE
}

/// The Zwift characteristic `uuid` among `characteristics`, under either Zwift service.
fn zwift_characteristic(
    characteristics: &BTreeSet<Characteristic>,
    uuid: &str,
) -> Option<Characteristic> {
    characteristics
        .iter()
        .find(|c| is_zwift_service(&c.service_uuid.to_string()) && c.uuid.to_string() == uuid)
        .cloned()
}

fn characteristic(peripheral: &Peripheral, uuid: u16) -> Result<Characteristic, DeviceError> {
    let wanted = uuid_from_u16(uuid);
    peripheral
        .characteristics()
        .into_iter()
        .find(|c| c.uuid == wanted)
        .ok_or(DeviceError::MissingCharacteristic(uuid))
}

#[cfg(test)]
mod tests {
    use btleplug::api::CharPropFlags;

    use super::*;

    #[test]
    fn only_a_left_half_of_the_same_pair_joins_a_right_half_alone() {
        use ControllerModel::{ZwiftClickV2, ZwiftRide};
        let advertising = |device_type: u8| {
            HashMap::from([(zwift_click::MANUFACTURER, vec![device_type, 0x7b, 0x3f])])
        };
        // The Ride's left controller, asleep at the start, wakes (R397).
        assert!(is_half(
            ZwiftRide,
            Side::Left,
            &advertising(zwift_click_v2::RIDE_LEFT)
        ));
        assert!(is_half(
            ZwiftClickV2,
            Side::Left,
            &advertising(zwift_click_v2::LEFT_POD)
        ));
        assert!(
            is_half(
                ZwiftRide,
                Side::Right,
                &advertising(zwift_click_v2::RIDE_RIGHT)
            ),
            "the right half a left one misses"
        );
        assert!(
            !is_half(
                ZwiftRide,
                Side::Left,
                &advertising(zwift_click_v2::RIDE_RIGHT)
            ),
            "a right half: another rider's"
        );
        assert!(
            !is_half(
                ZwiftRide,
                Side::Left,
                &advertising(zwift_click_v2::LEFT_POD)
            ),
            "a Click v2 pod does not complete a Ride"
        );
        assert!(!is_half(ZwiftRide, Side::Left, &HashMap::new()));
    }

    #[test]
    fn a_device_that_keeps_failing_is_tried_less_often_up_to_every_half_minute() {
        let waits: Vec<u64> = (1..=7).map(|n| reconnect_delay(n).as_secs()).collect();
        assert_eq!(waits, [2, 4, 8, 16, 30, 30, 30]);
        assert_eq!(
            reconnect_delay(0),
            RECONNECT_DELAY,
            "after a drop, at once again"
        );
        assert_eq!(reconnect_delay(u32::MAX), RECONNECT_DELAY_MAX);
    }

    #[test]
    fn tacx_is_a_trainer_even_when_it_also_advertises_cycling_power() {
        let mut properties = PeripheralProperties {
            services: vec![
                uuid_from_u16(cycling_power::SERVICE),
                tacx::SERVICE.parse().unwrap(),
            ],
            ..PeripheralProperties::default()
        };
        assert!(is_trainer(&properties));
        properties.services = vec![uuid_from_u16(ftms::SERVICE)];
        assert!(is_trainer(&properties));
        properties.services = vec![uuid_from_u16(cycling_power::SERVICE)];
        assert!(!is_trainer(&properties));
    }

    /// What a device advertising `services` is listed as, and what each is part of.
    fn listed(services: &[u16]) -> Vec<(DeviceKind, Option<DeviceKind>)> {
        let properties = PeripheralProperties {
            services: services.iter().copied().map(uuid_from_u16).collect(),
            ..PeripheralProperties::default()
        };
        capabilities(&properties, "Stages Bike")
            .into_iter()
            .map(|c| (c.kind, c.part_of))
            .collect()
    }

    #[test]
    fn a_bike_with_a_power_meter_is_found_as_both() {
        use DeviceKind::{CadenceSensor, PowerMeter, Trainer};
        assert_eq!(
            listed(&[
                ftms::SERVICE,
                cycling_power::SERVICE,
                speed_cadence::SERVICE
            ]),
            [
                (Trainer, None),
                (PowerMeter, Some(Trainer)),
                (CadenceSensor, Some(Trainer))
            ]
        );
    }

    #[test]
    fn sensors_of_their_own_are_found_without_a_trainer() {
        use DeviceKind::{CadenceSensor, HeartRateSensor, PowerMeter};
        assert_eq!(listed(&[cycling_power::SERVICE]), [(PowerMeter, None)]);
        assert_eq!(listed(&[speed_cadence::SERVICE]), [(CadenceSensor, None)]);
        assert_eq!(
            listed(&[cycling_power::SERVICE, speed_cadence::SERVICE]),
            [(PowerMeter, None), (CadenceSensor, Some(PowerMeter))]
        );
        assert_eq!(listed(&[heart_rate::SERVICE]), [(HeartRateSensor, None)]);
        assert_eq!(listed(&[battery::SERVICE]), []);
    }

    #[test]
    fn a_meter_naming_its_service_only_beside_its_data_is_found() {
        let properties = PeripheralProperties {
            service_data: HashMap::from([(uuid_from_u16(cycling_power::SERVICE), vec![0])]),
            ..PeripheralProperties::default()
        };
        let found = capabilities(&properties, "Stages 12345");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, DeviceKind::PowerMeter);
    }

    fn characteristic(service: &str, uuid: &str) -> Characteristic {
        Characteristic {
            uuid: uuid.parse().unwrap(),
            service_uuid: service.parse().unwrap(),
            properties: CharPropFlags::NOTIFY,
            descriptors: BTreeSet::new(),
        }
    }

    /// A Click v2 pod offers the Click's characteristics under the Ride's service (#271):
    /// both services serve, a stranger's characteristic of the same UUID does not.
    #[test]
    fn the_zwift_characteristics_are_found_under_either_zwift_service() {
        let pod = BTreeSet::from([
            characteristic(zwift_click::RIDE_SERVICE, zwift_click::BUTTONS),
            characteristic(zwift_click::RIDE_SERVICE, zwift_click::CONTROL),
        ]);
        let click = BTreeSet::from([characteristic(zwift_click::SERVICE, zwift_click::BUTTONS)]);
        let stranger = BTreeSet::from([characteristic(
            "0000180f-0000-1000-8000-00805f9b34fb",
            zwift_click::BUTTONS,
        )]);
        assert!(zwift_characteristic(&pod, zwift_click::BUTTONS).is_some());
        assert!(zwift_characteristic(&pod, zwift_click::CONTROL).is_some());
        assert!(zwift_characteristic(&pod, zwift_click::RESPONSE).is_none());
        assert!(zwift_characteristic(&click, zwift_click::BUTTONS).is_some());
        assert!(zwift_characteristic(&stranger, zwift_click::BUTTONS).is_none());
    }
}
