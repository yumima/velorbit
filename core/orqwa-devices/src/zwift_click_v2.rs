//! The Zwift Click v2 over Bluetooth (R77): the two pods sold with the Zwift Cog since
//! September 2025, a right one with **+**, **Y**, **Z**, **A** and **B**, a left one with
//! **−** and four arrows. Each pod is a Bluetooth device of its own, with the original Click's
//! characteristics ([`crate::zwift_click`]) under the Zwift Ride's service and the Ride's plain
//! messages: the app writes `RideOn`, the pod answers `RideOn` and a version, and from then on
//! notifies the state of the buttons as one bit map whenever it changes. The left pod's map
//! holds the right pod's buttons too: it relays them, as it does for Zwift's own app.
//!
//! Two things set the pods apart from the original Click, as the community found out
//! (ADR 0003):
//!
//! - Zwift **locks the left pod** to its own apps: unless Zwift's servers answered its
//!   challenge within about a day, it tells of its buttons only for a short while after it is
//!   switched on, then falls silent with the link still up. It asks for that answer with a
//!   [`is_challenge`] message among its button reports, which ORQWA cannot answer; [`Lock`]
//!   follows what the pod says of it (R407). The right pod is never locked.
//! - A pod **falls asleep** after about a minute without a message, dropping the link, so the
//!   handshake is written again every [`KEEPALIVE`].
//!
//! The **Zwift Ride**'s controllers (R337), sold with the Ride smart frame, speak the same: two
//! halves with device types [`RIDE_RIGHT`] and [`RIDE_LEFT`], the left relaying the right's
//! buttons, on the same bits of the same map, and four buttons more: a shift-down paddle and a
//! side button on each half (`BikeControl`'s and `RideBridge`'s maps, Makinolo's notes). Their
//! left half is locked as the left pod is from firmware [`RIDE_LOCK_FIRMWARE`] on, as a
//! maintainer's Ride on 1.3.0 showed (R407): no button report at all when connected a while
//! after it was switched on, reports for some 25 s when connected right after, a challenge
//! within seconds either way, and the right half's own buttons working throughout. Their power
//! buttons are left alone.
//!
//! The protocol is not published by Zwift; it is as the community documented it and as
//! `BikeControl`, QZ and `MaximumTrainer` drive the pods, and as maintainers' pairs answered
//! it (R96, R407, ADR 0003): the handshake, the buttons' bits and the keepalive hold.

use std::time::{Duration, Instant};

use orqwa_domain::shifting::{ButtonPress, ControllerModel, SideState};

use crate::bytes::ParseError;
use crate::zwift_click::{Button, HANDSHAKE, varint, varint_fields};

/// The right pod's device type, the first byte of Zwift's advertising data.
pub const RIGHT_POD: u8 = 0x0A;
/// The left pod's device type.
pub const LEFT_POD: u8 = 0x0B;
/// What ORQWA calls the pair: the pods advertise the original Click's name.
pub const NAME: &str = "Zwift Click v2";
/// The Zwift Ride's right controller's device type.
pub const RIDE_RIGHT: u8 = 0x07;
/// The Zwift Ride's left controller's device type.
pub const RIDE_LEFT: u8 = 0x08;
/// What ORQWA calls the Ride's controllers: they advertise as "Zwift SF2".
pub const RIDE_NAME: &str = "Zwift Ride";
/// Written to the left pod's control characteristic after the handshake, as QZ does: said to
/// keep an unlocked pod unlocked across connections. It does not unlock a locked one, which
/// behaved the same with and without it (R407).
pub const UNLOCK_ACK: &[u8] = &[0xFF, 0x04, 0x00];
/// The Zwift Ride firmware from which its left controller is locked to Zwift's apps, as
/// `BikeControl` has it and a Ride on it showed (R407).
pub const RIDE_LOCK_FIRMWARE: [u32; 3] = [1, 3, 0];
/// How long after connecting a locked half may still tell of its buttons: it does for a short
/// while after it is switched on (some 25 s on a Ride, "about a minute" by the community's
/// account). A report later than this rules the lock out.
pub const LOCK_GRACE: Duration = Duration::from_secs(90);
/// How often the handshake is written again, so a pod does not fall asleep.
pub const KEEPALIVE: Duration = Duration::from_secs(3);

/// A notification of the buttons' states.
const BUTTON_STATES: u8 = 0x23;
/// Its field: the map of all buttons, a bit clear while its button is down. Other fields
/// (the Ride's analog paddles) are nested messages and follow it.
const MAP_FIELD: u64 = 1;
/// Its field for a Ride's analog levers, one nested message each: which lever, and how far it
/// is pushed.
const ANALOG_FIELD: u64 = 3;
const ANALOG_LOCATION: u64 = 1;
const ANALOG_VALUE: u64 = 2;
/// The levers' locations: the left controller's and the right one's. A half tells of further
/// locations too; only its own lever's counts.
const LEFT_LEVER: u64 = 0;
const RIGHT_LEVER: u64 = 1;
/// How far a lever is pushed, of about 100 either way, to count as down, and how far it must
/// come back to count as let go: apart, so a lever held near one of them is one press. A
/// lever at rest read up to 4 on a Ride.
const LEVER_DOWN: u64 = 30;
const LEVER_UP: u64 = 15;
/// The first byte of an answer that is no `RideOn`: a locked pod's challenge or a stop.
const VENDOR: u8 = 0xFF;
const CHALLENGE: u8 = 0x03;
const STOPPED: u8 = 0x05;

/// Which pod of the pair a device is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The pod with + and the lettered buttons; never locked.
    Right,
    /// The pod with − and the arrows; locked unless unlocked in Zwift lately.
    Left,
}

impl Side {
    /// The half a device type names, and whose: a Click v2's pod or a Zwift Ride's
    /// controller.
    #[must_use]
    pub fn from_device_type(device_type: u8) -> Option<(ControllerModel, Self)> {
        match device_type {
            RIGHT_POD => Some((ControllerModel::ZwiftClickV2, Self::Right)),
            LEFT_POD => Some((ControllerModel::ZwiftClickV2, Self::Left)),
            RIDE_RIGHT => Some((ControllerModel::ZwiftRide, Self::Right)),
            RIDE_LEFT => Some((ControllerModel::ZwiftRide, Self::Left)),
            _ => None,
        }
    }

    /// The pair's other half.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::Right => Self::Left,
            Self::Left => Self::Right,
        }
    }

    /// The pod's name for the log.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Right => "right pod",
            Self::Left => "left pod",
        }
    }
}

/// The buttons as the shifter's assignments number them (#139), each with its pod and its bit
/// in the map: + and − first, so the default map (1 shifts up, 2 down) fits as it fits a Di2
/// and the original Click; then the right pod's Y, Z, A and B and the left pod's ↑, ↓, ← and →.
/// The bits are those of `BikeControl`'s code, as a pair confirmed (R96). On a Zwift Ride + and −
/// are the right and left shift-up paddles; its four more follow: the right and left shift-down
/// paddles, then the right and left drop buttons at the levers' tips, RB and LB (R337's side buttons,
/// `RideBridge`'s map). A Click v2 never
/// clears their bits. A Ride's two levers follow as buttons 15 (right) and 16 (left), told
/// apart from the map ([`LEVERS`]).
const BUTTONS: [(Side, u32); 14] = [
    (Side::Right, 0x1000),
    (Side::Left, 0x0100),
    (Side::Right, 0x0040),
    (Side::Right, 0x0080),
    (Side::Right, 0x0010),
    (Side::Right, 0x0020),
    (Side::Left, 0x0002),
    (Side::Left, 0x0008),
    (Side::Left, 0x0001),
    (Side::Left, 0x0004),
    (Side::Right, 0x2000),
    (Side::Left, 0x0200),
    (Side::Right, 0x4000),
    (Side::Left, 0x0400),
];

/// A Ride's levers, which Zwift steers and brakes with (R407): each one's side, its location
/// in the notification and its button number. A lever pushed either way past [`LEVER_DOWN`]
/// is that button down: the two ways are not told apart, as which sign is which was never
/// seen on a Ride.
const LEVERS: [(Side, u64, u8); 2] = [(Side::Right, RIGHT_LEVER, 15), (Side::Left, LEFT_LEVER, 16)];

/// How far each lever a button-state notification tells of is pushed, as `(location, push)`
/// with the push from 0 to about 100 whichever way: the nested messages after the map, each a
/// location and a signed (zigzag) value. A field it cannot read ends the reading.
fn levers(mut fields: &[u8]) -> Vec<(u64, u64)> {
    let mut pushed = Vec::new();
    while !fields.is_empty() {
        let Ok((tag, rest)) = varint(fields) else {
            break;
        };
        let Ok((value, rest)) = varint(rest) else {
            break;
        };
        fields = match tag & 0b111 {
            0 => rest,
            2 => {
                let Some((inner, rest)) = usize::try_from(value)
                    .ok()
                    .and_then(|length| rest.split_at_checked(length))
                else {
                    break;
                };
                if tag >> 3 == ANALOG_FIELD
                    && let Ok(inner) = varint_fields(inner)
                {
                    let field = |number| {
                        inner
                            .iter()
                            .find(|&&(field, _)| field == number)
                            .map(|&(_, value)| value)
                    };
                    // A value left out is the default: the first lever, or one at rest.
                    let value = field(ANALOG_VALUE).unwrap_or(0);
                    // Zigzag: the size of a signed value.
                    pushed.push((
                        field(ANALOG_LOCATION).unwrap_or(0),
                        (value >> 1) + (value & 1),
                    ));
                }
                rest
            }
            _ => break,
        };
    }
    pushed
}

/// What a pod answers on the response characteristic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The session is up: the pod tells of its buttons from now on.
    Started,
    /// The pod is locked to Zwift and tells nothing of its buttons until unlocked there.
    Locked,
    /// The pod stops telling of its buttons.
    Stopped,
    /// Something the community has not documented.
    Unknown,
}

/// What an answer on the response characteristic says.
#[must_use]
pub fn answer(value: &[u8]) -> Answer {
    match value {
        _ if value.starts_with(HANDSHAKE) => Answer::Started,
        [VENDOR, CHALLENGE, ..] => Answer::Locked,
        [VENDOR, STOPPED, ..] => Answer::Stopped,
        _ => Answer::Unknown,
    }
}

/// Whether a message among a half's button reports is Zwift's challenge: the half asking for
/// the answer only Zwift's servers give, which unlocks it for about a day. A half that asks is
/// locked, or will be once the short while after switching on is over.
#[must_use]
pub fn is_challenge(value: &[u8]) -> bool {
    matches!(value, [VENDOR, CHALLENGE, ..])
}

/// Whether Zwift locks the left half of a `model` on `firmware`, a version as the Device
/// Information service tells it ("1.3.0"): a Click v2's always, a Ride's from
/// [`RIDE_LOCK_FIRMWARE`] on. A Ride that tells no version is not taken for locked; its
/// challenge still shows the lock.
#[must_use]
pub fn locks(model: ControllerModel, firmware: Option<&str>) -> bool {
    match model {
        ControllerModel::ZwiftClickV2 => true,
        ControllerModel::ZwiftRide => firmware.is_some_and(|firmware| {
            let mut parts = firmware
                .split(|c: char| !c.is_ascii_digit())
                .filter(|part| !part.is_empty())
                .map(|part| part.parse::<u32>().unwrap_or(u32::MAX));
            let version: [u32; 3] = std::array::from_fn(|_| parts.next().unwrap_or(0));
            version >= RIDE_LOCK_FIRMWARE
        }),
        _ => false,
    }
}

/// What a left half's messages say of Zwift's lock since it connected (R407): whether presses
/// on it arrive. A half Zwift may lock is not taken to work until it reports its buttons; one
/// that sends the challenge is locked, also while it still reports them for the short while
/// after switching on; a report later than [`LOCK_GRACE`] after connecting rules the lock out,
/// as a locked half is silent by then.
#[derive(Debug, Clone, Copy)]
pub struct Lock {
    connected: Instant,
    state: SideState,
}

impl Lock {
    /// A left half connected at `now`; `locks` as [`locks`] says of it.
    #[must_use]
    pub fn new(locks: bool, now: Instant) -> Self {
        Self {
            connected: now,
            state: if locks {
                SideState::Checking
            } else {
                SideState::Working
            },
        }
    }

    /// Takes in a message the half sent among its button reports at `now`; whether that
    /// changed how the half is doing.
    pub fn heard(&mut self, value: &[u8], now: Instant) -> bool {
        let before = self.state;
        if is_challenge(value) {
            self.state = SideState::Locked;
        } else if value.first() == Some(&BUTTON_STATES)
            && (self.state != SideState::Locked || now.duration_since(self.connected) >= LOCK_GRACE)
        {
            self.state = SideState::Working;
        }
        self.state != before
    }

    /// How the half's buttons are doing.
    #[must_use]
    pub fn state(&self) -> SideState {
        self.state
    }
}

/// Turns the pods' button-state notifications into presses, each once, as
/// [`crate::zwift_click::Buttons`] does for the original Click: a hold once a button has been
/// down for [`crate::zwift_click::HOLD`], a press when it comes up before that.
#[derive(Debug, Clone, Default)]
pub struct Buttons {
    switches: [Button; BUTTONS.len()],
    /// A Ride's levers as buttons, and whether each is pushed far enough to be down.
    levers: [(Button, bool); LEVERS.len()],
    /// The left half is the only one connected: its map tells of both halves' buttons.
    left_alone: bool,
}

impl Buttons {
    /// Decodes a pair whose left half is the only one connected: the right half's buttons,
    /// which the left relays, count from the left's map.
    #[must_use]
    pub fn left_alone() -> Self {
        Self {
            left_alone: true,
            ..Self::default()
        }
    }

    /// The presses one notification from `side`, received at `now`, tells of. Only that pod's
    /// own buttons count: the left pod reports the right pod's too, which would otherwise count
    /// each of them twice (R96).
    ///
    /// # Errors
    /// [`ParseError`] if the notification is empty or cut short.
    pub fn presses(
        &mut self,
        side: Side,
        data: &[u8],
        now: Instant,
    ) -> Result<Vec<ButtonPress>, ParseError> {
        let (&kind, fields) = data.split_first().ok_or(ParseError::TooShort {
            needed: 1,
            actual: 0,
        })?;
        if kind != BUTTON_STATES {
            return Ok(Vec::new());
        }
        let map = varint_fields(fields)?
            .into_iter()
            .find(|&(field, _)| field == MAP_FIELD)
            .map(|(_, value)| value);
        let mut presses = Vec::new();
        let pushed = levers(fields);
        for ((button, down), &(half, location, number)) in self.levers.iter_mut().zip(&LEVERS) {
            if half != side && !(self.left_alone && side == Side::Left) {
                continue;
            }
            let Some(&(_, push)) = pushed.iter().find(|&&(at, _)| at == location) else {
                continue;
            };
            *down = push >= LEVER_DOWN || (*down && push > LEVER_UP);
            if let Some(press) = button.update(*down, now) {
                presses.push(ButtonPress {
                    channel: number,
                    press,
                });
            }
        }
        let Some(map) = map else {
            return Ok(presses);
        };
        for ((button, &(pod, bit)), number) in self.switches.iter_mut().zip(&BUTTONS).zip(1..) {
            if pod != side && !(self.left_alone && side == Side::Left) {
                continue;
            }
            let down = map & u64::from(bit) == 0;
            if let Some(press) = button.update(down, now) {
                presses.push(ButtonPress {
                    channel: number,
                    press,
                });
            }
        }
        Ok(presses)
    }
}

#[cfg(test)]
mod tests {
    use orqwa_domain::shifting::Press;

    use super::*;
    use crate::zwift_click::HOLD;

    const ALL_UP: u32 = 0xFFFF_FFFF;
    const PLUS: u32 = 0x1000;
    const MINUS: u32 = 0x0100;
    const Y: u32 = 0x0040;
    const B: u32 = 0x0020;
    const UP: u32 = 0x0002;

    /// A button-state notification with the buttons of `down` down.
    fn frame(down: u32) -> Vec<u8> {
        let mut map = ALL_UP & !down;
        let mut frame = vec![BUTTON_STATES, 0x08];
        while map >= 0x80 {
            frame.push((map & 0x7F) as u8 | 0x80);
            map >>= 7;
        }
        frame.push(u8::try_from(map).expect("below 0x80"));
        frame
    }

    fn press(channel: u8, press: Press) -> ButtonPress {
        ButtonPress { channel, press }
    }

    #[test]
    fn the_released_state_is_the_frame_the_community_documented() {
        assert_eq!(frame(0), [0x23, 0x08, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
    }

    #[test]
    fn a_tap_of_plus_is_a_press_of_button_1_when_it_comes_up() {
        let mut buttons = Buttons::default();
        let start = Instant::now();

        let down = buttons.presses(Side::Right, &frame(PLUS), start).unwrap();
        let up = buttons
            .presses(Side::Right, &frame(0), start + Duration::from_millis(150))
            .unwrap();
        let again = buttons
            .presses(Side::Right, &frame(0), start + Duration::from_millis(250))
            .unwrap();

        assert_eq!(down, []);
        assert_eq!(up, [press(1, Press::Short)]);
        assert_eq!(again, [], "the state repeated is no new press");
    }

    #[test]
    fn minus_held_on_the_left_pod_is_a_hold_of_button_2_once() {
        let mut buttons = Buttons::default();
        let start = Instant::now();

        buttons.presses(Side::Left, &frame(MINUS), start).unwrap();
        let held = buttons
            .presses(Side::Left, &frame(MINUS), start + HOLD)
            .unwrap();
        let longer = buttons
            .presses(Side::Left, &frame(MINUS), start + HOLD * 2)
            .unwrap();
        let up = buttons
            .presses(Side::Left, &frame(0), start + HOLD * 3)
            .unwrap();

        assert_eq!(held, [press(2, Press::Long)]);
        assert_eq!(longer, []);
        assert_eq!(up, [], "a hold is not also a press when let go");
    }

    #[test]
    fn each_pod_tells_of_its_own_buttons_only() {
        let mut buttons = Buttons::default();
        let start = Instant::now();

        // A frame from the left pod shows + up: that is not + let go on the right pod.
        buttons.presses(Side::Right, &frame(PLUS), start).unwrap();
        let left = buttons
            .presses(Side::Left, &frame(UP), start + Duration::from_millis(100))
            .unwrap();
        let left_up = buttons
            .presses(Side::Left, &frame(0), start + Duration::from_millis(200))
            .unwrap();
        let right_up = buttons
            .presses(Side::Right, &frame(0), start + Duration::from_millis(300))
            .unwrap();

        assert_eq!(left, []);
        assert_eq!(left_up, [press(7, Press::Short)], "↑ is button 7");
        assert_eq!(right_up, [press(1, Press::Short)], "+ was down all along");
    }

    #[test]
    fn the_lettered_buttons_are_3_to_6_and_two_at_once_both_count() {
        let mut buttons = Buttons::default();
        let start = Instant::now();

        buttons.presses(Side::Right, &frame(Y | B), start).unwrap();
        let b_up = buttons
            .presses(Side::Right, &frame(Y), start + Duration::from_millis(100))
            .unwrap();
        let y_up = buttons
            .presses(Side::Right, &frame(0), start + Duration::from_millis(200))
            .unwrap();

        assert_eq!(b_up, [press(6, Press::Short)]);
        assert_eq!(y_up, [press(3, Press::Short)]);
    }

    /// The released frame and + down, as a maintainer's pair sent them (R96).
    const PAIR_UP: [u8; 7] = [0x23, 0x08, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F];
    const PAIR_PLUS: [u8; 7] = [0x23, 0x08, 0xFF, 0xDF, 0xFF, 0xFF, 0x0F];

    #[test]
    fn each_button_of_a_real_pair_is_its_number() {
        // The map's first two bytes in the pair's frames, one button down at a time; the
        // rest of each frame is as in `PAIR_UP`.
        let pressed = [
            ("+", Side::Right, [0xFF, 0xDF], 1),
            ("−", Side::Left, [0xFF, 0xFD], 2),
            ("Y", Side::Right, [0xBF, 0xFF], 3),
            ("Z", Side::Right, [0xFF, 0xFE], 4),
            ("A", Side::Right, [0xEF, 0xFF], 5),
            ("B", Side::Right, [0xDF, 0xFF], 6),
            ("↑", Side::Left, [0xFD, 0xFF], 7),
            ("↓", Side::Left, [0xF7, 0xFF], 8),
            ("←", Side::Left, [0xFE, 0xFF], 9),
            ("→", Side::Left, [0xFB, 0xFF], 10),
        ];
        for (name, side, [low, high], number) in pressed {
            let mut buttons = Buttons::default();
            let start = Instant::now();

            let frame = [0x23, 0x08, low, high, 0xFF, 0xFF, 0x0F];
            buttons.presses(side, &frame, start).unwrap();
            let up = buttons
                .presses(side, &PAIR_UP, start + Duration::from_millis(100))
                .unwrap();

            assert_eq!(up, [press(number, Press::Short)], "{name}");
        }
    }

    #[test]
    fn a_right_pod_press_the_left_pod_relays_counts_once() {
        let mut buttons = Buttons::default();
        let start = Instant::now();

        // A tap of + as the pair sent it: both pods report it down, then both up.
        let frames = [
            (Side::Left, PAIR_PLUS, 0),
            (Side::Right, PAIR_PLUS, 28),
            (Side::Left, PAIR_PLUS, 90),
            (Side::Right, PAIR_PLUS, 118),
            (Side::Right, PAIR_UP, 208),
            (Side::Left, PAIR_UP, 241),
        ];
        let presses: Vec<_> = frames
            .into_iter()
            .flat_map(|(side, frame, ms)| {
                buttons
                    .presses(side, &frame, start + Duration::from_millis(ms))
                    .unwrap()
            })
            .collect();

        assert_eq!(presses, [press(1, Press::Short)]);
    }

    #[test]
    fn other_messages_and_frames_without_the_map_press_nothing() {
        let mut buttons = Buttons::default();
        let now = Instant::now();

        assert_eq!(buttons.presses(Side::Right, &[0x15], now).unwrap(), []);
        assert_eq!(
            buttons
                .presses(Side::Right, &[0x19, 0x10, 0x5D], now)
                .unwrap(),
            []
        );
        // The left pod's status and vendor messages, between its button frames (R96).
        let status = [
            0x2A, 0x08, 0x03, 0x12, 0x12, 0x12, 0x10, 0x08, 0x18, 0x10, 0x00, 0x18, 0x48, 0x22,
            0x05, 0xFF, 0xFF, 0xFF, 0xFF, 0x1F, 0x28, 0xFB, 0x01,
        ];
        assert_eq!(buttons.presses(Side::Left, &status, now).unwrap(), []);
        let vendor = [0xFF, 0x05, 0x00, 0xFA, 0x05, 0x18, 0x0A, 0x0C];
        assert_eq!(buttons.presses(Side::Left, &vendor, now).unwrap(), []);
        assert_eq!(buttons.presses(Side::Right, &[0x23], now).unwrap(), []);
        assert!(buttons.presses(Side::Right, &[], now).is_err());
        assert!(
            buttons
                .presses(Side::Right, &[0x23, 0x08, 0xFF], now)
                .is_err()
        );
    }

    #[test]
    fn the_rides_shift_down_paddles_and_side_buttons_are_11_to_14_on_their_halves() {
        // R337: the right and left shift-down paddles, the right and left side buttons.
        let now = Instant::now();
        for (side, bit, number) in [
            (Side::Right, 0x2000, 11),
            (Side::Left, 0x0200, 12),
            (Side::Right, 0x4000, 13),
            (Side::Left, 0x0400, 14),
        ] {
            let mut buttons = Buttons::default();
            buttons.presses(side, &frame(bit), now).unwrap();
            let up = buttons.presses(side, &frame(0), now).unwrap();
            assert_eq!(up, [press(number, Press::Short)], "{bit:#06x}");
            let other = match side {
                Side::Right => Side::Left,
                Side::Left => Side::Right,
            };
            let mut buttons = Buttons::default();
            buttons.presses(other, &frame(bit), now).unwrap();
            assert_eq!(buttons.presses(other, &frame(0), now).unwrap(), []);
        }
    }

    /// A Ride's button-state notification with nothing down and its levers pushed `left` and
    /// `right`, signed: the frame a Ride's left half on firmware 1.3.0 sent, its values set.
    fn lever_frame(left: i32, right: i32) -> Vec<u8> {
        let mut frame = vec![0x23, 0x08, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F];
        for (location, value) in [(0, left), (1, right), (2, 0), (3, 0)] {
            let zigzag = u8::try_from((value << 1) ^ (value >> 31)).expect("within ±127");
            // A varint: seven bits a byte, the high bit on all but the last.
            let value = if zigzag < 0x80 {
                vec![zigzag]
            } else {
                vec![zigzag | 0x80, 1]
            };
            frame.extend([0x1A, 3 + u8::try_from(value.len()).expect("short"), 0x08]);
            frame.extend([location, 0x10]);
            frame.extend(value);
        }
        frame
    }

    #[test]
    fn the_lever_frame_at_rest_is_the_one_a_ride_sent() {
        let sent = [
            35, 8, 255, 255, 255, 255, 15, 26, 4, 8, 0, 16, 0, 26, 4, 8, 1, 16, 0, 26, 4, 8, 2, 16,
            0, 26, 4, 8, 3, 16, 0,
        ];
        assert_eq!(lever_frame(0, 0), sent);
        // The right half's, its lever resting a little off centre.
        let right = [
            35, 8, 255, 255, 255, 255, 15, 26, 4, 8, 0, 16, 0, 26, 4, 8, 1, 16, 7,
        ];
        assert_eq!(levers(&right[1..]), [(0, 0), (1, 4)]);
    }

    #[test]
    fn a_rides_lever_pushed_either_way_is_button_15_or_16_on_its_half() {
        // R407: the right lever is button 15, the left one 16.
        for (side, left, right, number) in [
            (Side::Right, 0, 80, 15),
            (Side::Right, 0, -80, 15),
            (Side::Left, 80, 0, 16),
            (Side::Left, -80, 0, 16),
        ] {
            let mut buttons = Buttons::default();
            let now = Instant::now();
            let down = lever_frame(left, right);
            assert_eq!(buttons.presses(side, &down, now).unwrap(), []);
            let up = buttons.presses(side, &lever_frame(0, 0), now).unwrap();
            assert_eq!(up, [press(number, Press::Short)], "{side:?} {left} {right}");

            // The other half's frame tells nothing of this half's lever.
            let mut buttons = Buttons::default();
            let other = side.other();
            buttons.presses(other, &down, now).unwrap();
            assert_eq!(buttons.presses(other, &lever_frame(0, 0), now).unwrap(), []);
        }
    }

    #[test]
    fn a_lever_resting_off_centre_or_wavering_while_held_is_no_press_or_one() {
        let mut buttons = Buttons::default();
        let now = Instant::now();
        for value in [-4, 10, 29, -29, 0] {
            let frame = lever_frame(0, value);
            assert_eq!(buttons.presses(Side::Right, &frame, now).unwrap(), []);
        }
        // Down, wavering above where it lets go, then let go: one press.
        let mut presses = Vec::new();
        for value in [70, 25, 40, 20, 16, 10] {
            let frame = lever_frame(0, value);
            presses.extend(buttons.presses(Side::Right, &frame, now).unwrap());
        }
        assert_eq!(presses, [press(15, Press::Short)]);
    }

    #[test]
    fn a_left_half_alone_tells_of_both_levers() {
        let mut buttons = Buttons::left_alone();
        let now = Instant::now();
        let down = lever_frame(90, 90);
        buttons.presses(Side::Left, &down, now).unwrap();
        let up = buttons
            .presses(Side::Left, &lever_frame(0, 0), now)
            .unwrap();
        assert_eq!(up, [press(15, Press::Short), press(16, Press::Short)]);
    }

    #[test]
    fn a_left_half_connected_alone_tells_of_the_right_halfs_buttons_it_relays() {
        let now = Instant::now();
        let mut buttons = Buttons::left_alone();

        buttons.presses(Side::Left, &frame(PLUS), now).unwrap();
        let up = buttons.presses(Side::Left, &frame(0), now).unwrap();

        assert_eq!(up, [press(1, Press::Short)]);
    }

    #[test]
    fn the_answers_tell_a_session_from_a_lock() {
        assert_eq!(answer(b"RideOn\x02\x03"), Answer::Started);
        assert_eq!(answer(b"RideOn"), Answer::Started);
        assert_eq!(answer(&[0xFF, 0x03, 0x12, 0x34]), Answer::Locked);
        assert_eq!(answer(&[0xFF, 0x05, 0x00, 0xEA, 0x05]), Answer::Stopped);
        assert_eq!(answer(&[0x00]), Answer::Unknown);
        assert_eq!(answer(&[]), Answer::Unknown);
    }

    /// The start of the challenge a Ride's left half on firmware 1.3.0 sent (R407).
    const CHALLENGE_SENT: [u8; 8] = [0xFF, 0x03, 0x00, 0x0A, 0x21, 0x03, 0x6E, 0xD6];
    /// The status message the same half sends every few seconds, locked or not.
    const STATUS_SENT: [u8; 8] = [0xFF, 0x05, 0x00, 0xEA, 0x06, 0x22, 0x0A, 0x12];

    #[test]
    fn zwift_locks_a_click_v2_and_a_ride_from_firmware_1_3_0() {
        let ride = ControllerModel::ZwiftRide;
        assert!(locks(ControllerModel::ZwiftClickV2, None));
        assert!(locks(ride, Some("1.3.0")));
        assert!(locks(ride, Some("1.10.2")));
        assert!(locks(ride, Some("2.0")));
        assert!(!locks(ride, Some("1.2.9")));
        assert!(!locks(ride, Some("1.2")));
        assert!(!locks(ride, None), "its challenge still tells");
        assert!(!locks(ControllerModel::ZwiftClick, Some("1.3.0")));
    }

    #[test]
    fn a_half_zwift_may_lock_is_not_taken_to_work_until_it_reports_its_buttons() {
        let start = Instant::now();
        let mut lock = Lock::new(true, start);
        assert_eq!(lock.state(), SideState::Checking);

        assert!(!lock.heard(&STATUS_SENT, start), "a status tells nothing");
        assert_eq!(lock.state(), SideState::Checking);
        assert!(lock.heard(&frame(0), start + Duration::from_secs(1)));
        assert_eq!(lock.state(), SideState::Working);
    }

    #[test]
    fn a_half_zwift_does_not_lock_works_from_the_start() {
        let lock = Lock::new(false, Instant::now());
        assert_eq!(lock.state(), SideState::Working);
    }

    #[test]
    fn a_half_that_sends_the_challenge_is_locked_though_it_reports_for_a_while() {
        // As a Ride switched on just before connecting did (R407): reports from the start, the
        // challenge after 3 s, presses until some 25 s, then silence.
        let start = Instant::now();
        let mut lock = Lock::new(true, start);
        lock.heard(&frame(0), start);

        assert!(lock.heard(&CHALLENGE_SENT, start + Duration::from_secs(3)));
        assert_eq!(lock.state(), SideState::Locked);
        assert!(!lock.heard(&frame(MINUS), start + Duration::from_secs(24)));
        assert_eq!(lock.state(), SideState::Locked);
    }

    #[test]
    fn a_challenge_shows_the_lock_of_a_half_not_known_to_be_locked() {
        let start = Instant::now();
        let mut lock = Lock::new(false, start);

        assert!(lock.heard(&CHALLENGE_SENT, start + Duration::from_secs(16)));
        assert_eq!(lock.state(), SideState::Locked);
    }

    #[test]
    fn a_report_long_after_connecting_rules_the_lock_out() {
        // A half unlocked in Zwift within the day goes on telling of its buttons.
        let start = Instant::now();
        let mut lock = Lock::new(true, start);
        lock.heard(&CHALLENGE_SENT, start + Duration::from_secs(3));

        assert!(lock.heard(&frame(MINUS), start + LOCK_GRACE));
        assert_eq!(lock.state(), SideState::Working);
    }

    #[test]
    fn the_sides_come_from_the_device_types() {
        let click_v2 = ControllerModel::ZwiftClickV2;
        let ride = ControllerModel::ZwiftRide;
        assert_eq!(
            Side::from_device_type(RIGHT_POD),
            Some((click_v2, Side::Right))
        );
        assert_eq!(
            Side::from_device_type(LEFT_POD),
            Some((click_v2, Side::Left))
        );
        assert_eq!(Side::from_device_type(0x07), Some((ride, Side::Right)));
        assert_eq!(Side::from_device_type(0x08), Some((ride, Side::Left)));
        assert_eq!(Side::from_device_type(9), None, "the original Click");
        assert_eq!(Side::from_device_type(2), None, "a Play's pad");
    }
}
