//! Shift inputs (R7) behind [`ShiftInput`]: the keyboard, whose keys the front end passes on,
//! and the buttons of a shifter — a Shimano Di2's D-Fly channels or a Zwift Click's + and − —
//! which do what the rider gave them (#139).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};

use orqwa_domain::battery::Battery;
use orqwa_domain::shifting::{
    ButtonAction, ButtonMap, Control, ControllerModel, Shift, ShiftInput, SideState,
};

use crate::{DeviceEvent, DeviceHandle};

/// How long letting go of a shifter waits for it to disconnect.
const CLOSE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// What each shifter model's buttons do (R84), shared with the settings, so a change applies
/// at once. A model not given any shifts with its first two buttons.
#[derive(Debug, Default)]
pub struct Assignments(Mutex<HashMap<ControllerModel, ButtonMap>>);

impl Assignments {
    /// Each model's buttons doing what `map` gives them for it.
    #[must_use]
    pub fn new(map: impl Fn(ControllerModel) -> ButtonMap) -> Self {
        let assignments = Self::default();
        assignments.set_all(map);
        assignments
    }

    /// Gives the buttons of a `model` what `map` says.
    pub fn set(&self, model: ControllerModel, map: ButtonMap) {
        self.maps().insert(model, map);
    }

    /// Gives each model's buttons what `map` says for it, e.g. another rider's.
    pub fn set_all(&self, map: impl Fn(ControllerModel) -> ButtonMap) {
        *self.maps() = ControllerModel::ALL
            .into_iter()
            .map(|model| (model, map(model)))
            .collect();
    }

    /// What the buttons of a `model` do.
    #[must_use]
    pub fn get(&self, model: ControllerModel) -> ButtonMap {
        self.maps().get(&model).copied().unwrap_or_default()
    }

    fn maps(&self) -> MutexGuard<'_, HashMap<ControllerModel, ButtonMap>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Shifts, and the other controls its buttons were given, from a shifter connected with
/// [`crate::ble::Bluetooth::connect`].
#[derive(Debug)]
pub struct Controller {
    handle: DeviceHandle,
    /// Which shifter it is, whose assignments its buttons follow.
    model: ControllerModel,
    assignments: Arc<Assignments>,
    connected: bool,
    /// Why the last attempt to connect failed, while the driver tries again (R80).
    failure: Option<String>,
    /// What it told of its batteries while connected (R97).
    battery: Battery,
    /// How the halves of a pair are doing, as the driver told while connected (R399, R407).
    sides: Option<(SideState, SideState)>,
    /// Controls pressed for, until [`ShiftInput::controls`] takes them.
    controls: Vec<Control>,
}

impl Controller {
    /// Shifts from the `model` of shifter behind `handle`, its buttons doing what
    /// `assignments` say for that model.
    #[must_use]
    pub fn new(
        handle: DeviceHandle,
        model: ControllerModel,
        assignments: Arc<Assignments>,
    ) -> Self {
        Self {
            handle,
            model,
            assignments,
            connected: false,
            failure: None,
            battery: Battery::default(),
            sides: None,
            controls: Vec::new(),
        }
    }
}

/// Which shifter a device listed as `name` is, where the name tells: ORQWA lists a Click v2's
/// pods and a Ride's controllers under names of its own, and an original Click advertises
/// its product. A Di2 advertises its derailleur, which does not tell.
#[must_use]
pub fn model_named(name: &str) -> Option<ControllerModel> {
    match name {
        crate::zwift_click_v2::RIDE_NAME => Some(ControllerModel::ZwiftRide),
        crate::zwift_click_v2::NAME => Some(ControllerModel::ZwiftClickV2),
        crate::zwift_click::NAME => Some(ControllerModel::ZwiftClick),
        _ => None,
    }
}

impl ShiftInput for Controller {
    fn name(&self) -> &str {
        self.handle.name()
    }

    fn equipment(&self) -> Option<String> {
        // A Di2 advertises its derailleur ("RDR8150"); the Zwift ones their product.
        let name = match self.model {
            ControllerModel::Di2 => "Shimano Di2",
            ControllerModel::ZwiftClick => "Zwift Click",
            ControllerModel::ZwiftClickV2 => "Zwift Click v2",
            ControllerModel::ZwiftRide => "Zwift Ride",
            ControllerModel::PhoneRemote => return None,
        };
        Some(name.to_owned())
    }

    fn poll(&mut self) -> Vec<Shift> {
        let mut shifts = Vec::new();
        while let Ok(Some(event)) = self.handle.try_next_event() {
            match event {
                DeviceEvent::Connected => {
                    self.connected = true;
                    self.failure = None;
                }
                DeviceEvent::Disconnected => {
                    self.connected = false;
                    self.battery = Battery::default();
                    self.sides = None;
                }
                DeviceEvent::Sides { left, right } => self.sides = Some((left, right)),
                DeviceEvent::Failed(reason) => self.failure = Some(reason),
                DeviceEvent::Battery(battery) => self.battery = battery,
                DeviceEvent::Buttons(presses) => {
                    let rear_alone = self.rear_alone();
                    let map = self.assignments.get(self.model);
                    let actions = presses.iter().filter_map(|press| {
                        map.action(press.channel, press.press).or_else(|| {
                            rear_alone
                                .then(|| self.model.stand_in(press.channel, press.press))
                                .flatten()
                        })
                    });
                    for action in actions.collect::<Vec<_>>() {
                        shifts.extend(action.shifts().iter().map(|&shift| {
                            if rear_alone {
                                through_every_gear(shift)
                            } else {
                                shift
                            }
                        }));
                        if let ButtonAction::Control(control) = action {
                            self.controls.push(control);
                        }
                    }
                }
                DeviceEvent::Telemetry(_) => {}
            }
        }
        shifts
    }

    fn controls(&mut self) -> Vec<Control> {
        std::mem::take(&mut self.controls)
    }

    fn connected(&self) -> bool {
        self.connected
    }

    fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    fn battery(&self) -> Battery {
        self.battery
    }

    fn sides(&self) -> (SideState, SideState) {
        let whole = if self.connected {
            SideState::Working
        } else {
            SideState::Off
        };
        match self.sides {
            Some(sides) if self.connected => sides,
            _ => (whole, whole),
        }
    }

    fn firmware(&self) -> Option<String> {
        self.handle
            .identity()
            .and_then(|identity| identity.firmware)
    }

    fn locks(&self) -> bool {
        crate::zwift_click_v2::locks(self.model, self.firmware().as_deref())
    }

    fn close(self: Box<Self>) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        Box::pin(self.handle.close(CLOSE_TIMEOUT))
    }
}

impl Controller {
    /// Whether the right side's buttons are the only ones that work (R407): the left half of a
    /// pair missing, or locked by Zwift, whichever shifter it is. The rider then shifts with
    /// the right side alone: its rear shifts run through every gear
    /// ([`through_every_gear`]), and buttons given nothing stand in for the left side's
    /// ([`ControllerModel::stand_in`]).
    fn rear_alone(&self) -> bool {
        self.connected
            && self
                .sides
                .is_some_and(|(left, right)| right.works() && !left.works())
    }
}

/// A rear shift as a shifter without a front one makes it (R386, R407): one gear easier or
/// harder as a synchronized shift, which changes chainring where the cassette runs out,
/// whatever the bike's front shifting. Other shifts stay as they are.
fn through_every_gear(shift: Shift) -> Shift {
    match shift {
        Shift::LargerCog => Shift::Down,
        Shift::SmallerCog => Shift::Up,
        other => other,
    }
}

/// Shifts from the keyboard, as passed on through its [`KeyboardKeys`].
#[derive(Debug)]
pub struct Keyboard {
    shifts: mpsc::Receiver<Shift>,
}

/// Passes key presses on to a [`Keyboard`].
#[derive(Debug, Clone)]
pub struct KeyboardKeys {
    shifts: mpsc::Sender<Shift>,
}

/// A keyboard shift input and the handle the front end presses its keys through.
#[must_use]
pub fn keyboard() -> (KeyboardKeys, Keyboard) {
    let (shifts, received) = mpsc::channel();
    (KeyboardKeys { shifts }, Keyboard { shifts: received })
}

impl KeyboardKeys {
    /// A shift key was pressed.
    pub fn press(&self, shift: Shift) {
        // Only fails once the keyboard input is gone, when no one shifts any more.
        let _ = self.shifts.send(shift);
    }
}

impl ShiftInput for Keyboard {
    fn name(&self) -> &'static str {
        "Keyboard"
    }

    fn poll(&mut self) -> Vec<Shift> {
        self.shifts.try_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use orqwa_domain::shifting::{ButtonPress, Press};

    use super::*;

    /// A shifter called `name` that connects and sends `presses`.
    fn shifter(name: &str, presses: Vec<ButtonPress>) -> DeviceHandle {
        DeviceHandle::spawn(name.to_owned(), false, |channels| async move {
            let _ = channels.events.send(DeviceEvent::Connected).await;
            let _ = channels.events.send(DeviceEvent::Buttons(presses)).await;
        })
    }

    fn press(channel: u8, press: Press) -> ButtonPress {
        ButtonPress { channel, press }
    }

    #[tokio::test]
    async fn a_shifter_that_cannot_be_connected_says_why_until_it_is() {
        let handle =
            crate::fake::spawn_failing("Zwift Click", "device not found", Duration::from_millis(5));
        let mut controller = Controller::new(
            handle,
            ControllerModel::ZwiftClick,
            Arc::new(Assignments::default()),
        );
        assert_eq!(controller.failure(), None);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while controller.failure().is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "the failure was never told"
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
            assert_eq!(controller.poll(), []);
        }
        assert!(!controller.connected());
        assert_eq!(controller.failure(), Some("device not found"));
    }

    #[tokio::test]
    async fn presses_shift_or_ask_for_the_controls_their_buttons_were_given() {
        let mut map = ButtonMap::shifting(2, 1);
        map.assign(
            3,
            Press::Short,
            Some(ButtonAction::Control(Control::NextCamera)),
        );
        let presses = vec![
            press(2, Press::Short),
            press(3, Press::Short),
            press(1, Press::Double),
            press(4, Press::Short),
        ];
        let assignments = Arc::new(Assignments::new(|_| map));
        let mut controller = Controller::new(
            shifter("RDR8150", presses),
            ControllerModel::Di2,
            assignments,
        );
        tokio::task::yield_now().await;

        let shifts = controller.poll();

        assert_eq!(shifts, [Shift::Up, Shift::Down, Shift::Down]);
        assert_eq!(controller.controls(), [Control::NextCamera]);
        assert_eq!(controller.controls(), [], "taken once");
        assert!(controller.connected());
    }

    #[tokio::test]
    async fn a_shifters_buttons_do_what_they_were_given_for_its_model_alone() {
        let assignments = Arc::new(Assignments::default());
        let mut di2 = ButtonMap::NONE;
        di2.assign(1, Press::Short, Some(ButtonAction::Control(Control::Pause)));
        assignments.set(ControllerModel::Di2, di2);
        let mut click = Controller::new(
            shifter("Zwift Click", vec![press(1, Press::Short)]),
            ControllerModel::ZwiftClick,
            Arc::clone(&assignments),
        );
        tokio::task::yield_now().await;

        assert_eq!(click.poll(), [Shift::Up], "the Click's + shifts as it did");
        assert_eq!(click.controls(), []);
        assert_eq!(assignments.get(ControllerModel::Di2), di2);
        assert_eq!(
            assignments.get(ControllerModel::ZwiftClickV2),
            ButtonMap::default()
        );
    }

    /// A Zwift Ride that connects, tells how its halves are doing and sends `presses`.
    fn ride(left: SideState, right: SideState, presses: Vec<ButtonPress>) -> Controller {
        let handle = DeviceHandle::spawn("Zwift Ride".to_owned(), false, |channels| async move {
            let _ = channels.events.send(DeviceEvent::Connected).await;
            let _ = channels
                .events
                .send(DeviceEvent::Sides { left, right })
                .await;
            let _ = channels.events.send(DeviceEvent::Buttons(presses)).await;
        });
        let assignments = Arc::new(Assignments::new(ControllerModel::default_buttons));
        Controller::new(handle, ControllerModel::ZwiftRide, assignments)
    }

    #[tokio::test]
    async fn the_right_paddles_shift_through_every_gear_while_the_left_half_is_locked() {
        // R407: buttons 1 and 11 are the right shift up and down, a larger and a smaller cog.
        let presses = vec![press(1, Press::Short), press(11, Press::Short)];
        for left in [SideState::Locked, SideState::Checking, SideState::Off] {
            let mut ride = ride(left, SideState::Working, presses.clone());
            tokio::task::yield_now().await;

            assert_eq!(ride.poll(), [Shift::Down, Shift::Up], "{left:?}");
            assert_eq!(ride.sides(), (left, SideState::Working));
        }
    }

    /// A Click v2 with the default buttons that tells how its pods are doing and sends
    /// `presses`.
    fn click_v2(left: SideState, map: ButtonMap, presses: Vec<ButtonPress>) -> Controller {
        let handle =
            DeviceHandle::spawn("Zwift Click v2".to_owned(), false, |channels| async move {
                let _ = channels.events.send(DeviceEvent::Connected).await;
                let right = SideState::Working;
                let _ = channels
                    .events
                    .send(DeviceEvent::Sides { left, right })
                    .await;
                let _ = channels.events.send(DeviceEvent::Buttons(presses)).await;
            });
        let assignments = Arc::new(Assignments::new(|_| map));
        Controller::new(handle, ControllerModel::ZwiftClickV2, assignments)
    }

    #[tokio::test]
    async fn a_click_v2s_b_shifts_down_while_its_left_pod_is_locked() {
        // R407: + is button 1 and B button 6, both on the right pod; − is on the left.
        let presses = vec![press(1, Press::Short), press(6, Press::Short)];
        let mut locked = click_v2(SideState::Locked, ButtonMap::default(), presses.clone());
        tokio::task::yield_now().await;
        assert_eq!(locked.poll(), [Shift::Up, Shift::Down]);

        let mut whole = click_v2(SideState::Working, ButtonMap::default(), presses.clone());
        tokio::task::yield_now().await;
        assert_eq!(whole.poll(), [Shift::Up], "B does nothing while − works");

        // What the rider gave B stays theirs.
        let mut map = ButtonMap::default();
        map.assign(6, Press::Short, Some(ButtonAction::Control(Control::Pause)));
        let mut given = click_v2(SideState::Locked, map, presses);
        tokio::task::yield_now().await;
        assert_eq!(given.poll(), [Shift::Up]);
        assert_eq!(given.controls(), [Control::Pause]);
    }

    #[tokio::test]
    async fn the_paddles_shift_as_the_bikes_levers_while_both_halves_work() {
        let presses = vec![
            press(1, Press::Short),
            press(11, Press::Short),
            press(2, Press::Short),
            press(12, Press::Short),
        ];
        let mut ride = ride(SideState::Working, SideState::Working, presses);
        tokio::task::yield_now().await;

        assert_eq!(
            ride.poll(),
            [
                Shift::LargerCog,
                Shift::SmallerCog,
                Shift::OuterChainring,
                Shift::InnerChainring
            ]
        );
    }

    #[tokio::test]
    async fn a_shifter_not_connected_has_both_sides_off() {
        let handle =
            crate::fake::spawn_failing("Zwift Ride", "device not found", Duration::from_millis(5));
        let controller = Controller::new(
            handle,
            ControllerModel::ZwiftRide,
            Arc::new(Assignments::default()),
        );
        assert_eq!(controller.sides(), (SideState::Off, SideState::Off));
    }

    #[test]
    fn a_shifter_not_found_yet_is_known_by_the_name_it_is_listed_under() {
        // R407: a Ride used last and still asleep shows as a Ride, not as a Di2.
        assert_eq!(model_named("Zwift Ride"), Some(ControllerModel::ZwiftRide));
        assert_eq!(
            model_named("Zwift Click v2"),
            Some(ControllerModel::ZwiftClickV2)
        );
        assert_eq!(
            model_named("Zwift Click"),
            Some(ControllerModel::ZwiftClick)
        );
        assert_eq!(model_named("RDR8150 A1B"), None);
    }

    #[test]
    fn keys_pressed_come_out_in_order_once() {
        let (keys, mut keyboard) = keyboard();

        keys.press(Shift::Up);
        keys.press(Shift::Up);
        keys.press(Shift::Down);

        assert_eq!(keyboard.poll(), [Shift::Up, Shift::Up, Shift::Down]);
        assert_eq!(keyboard.poll(), []);
    }
}
