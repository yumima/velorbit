//! Codes for a group ride planned ahead (R425): the organizer's plan and a friend's answer.
//!
//! Neither holds an address, certificate or credential, and neither proves who sent it: they
//! fill a list and admit nobody. Joining still takes the invitation and reply of [`crate::code`].

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::activity::CourseKey;
use crate::code::{CodeError, MAX_PASTE_BYTES, Reader, put_name};
use crate::state::MAX_RIDERS;

/// What a plan's code starts with. Unlike [`crate::code::CODE_PREFIX`], so that neither is
/// ever read as an invitation.
pub const PLAN_PREFIX: &str = "velorbit-plan:";
/// What an answer's code starts with.
pub const ANSWER_PREFIX: &str = "velorbit-answer:";
/// The most friends a plan names: everyone in a full group but the organizer.
pub const MAX_FRIENDS: usize = MAX_RIDERS - 1;
/// Maximum binary size: eight names of 64 bytes and the activity's, and the fixed fields.
pub const MAX_PLAN_BYTES: usize = 768;
/// Apart from the group protocol's version: riders may update between the plan and the ride.
const VERSION: u8 = 1;

const PLAN: u8 = 1;
const ANSWER: u8 = 2;

/// A planned ride, as the organizer sends it to friends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RidePlan {
    /// Random, the same through every change to the plan.
    pub id: [u8; 16],
    /// Raised with every change: the highest one counts.
    pub revision: u32,
    /// When the ride starts, in seconds since the Unix epoch.
    pub start: u64,
    /// The organizer's name.
    pub organizer: String,
    /// The course's or workout's name.
    pub activity: String,
    /// The course's key, to tell whether a friend has it already.
    pub course: Option<CourseKey>,
    /// The organizer called the ride off.
    pub cancelled: bool,
    /// The names of the friends who said they join, as far as the organizer knows.
    pub riders: Vec<String>,
}

/// A friend's answer to a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The plan's [`RidePlan::id`].
    pub plan: [u8; 16],
    /// The start the friend answered for: another one asks anew.
    pub start: u64,
    /// Random, the same through every answer of this friend to this plan.
    pub rider: [u8; 16],
    /// The friend's name.
    pub name: String,
    /// Whether they join.
    pub going: bool,
}

impl RidePlan {
    /// Validates and encodes the binary payload.
    ///
    /// # Errors
    /// Returns [`CodeError`] for unset identifiers, invalid names or too many riders.
    pub fn encode(&self) -> Result<Vec<u8>, CodeError> {
        if self.revision == 0 || self.riders.len() > MAX_FRIENDS {
            return Err(CodeError::Invalid);
        }
        let mut out = header(PLAN, self.id, self.start)?;
        out.extend(self.revision.to_be_bytes());
        put_name(&mut out, &self.organizer)?;
        put_name(&mut out, &self.activity)?;
        out.push(u8::from(self.cancelled));
        out.push(u8::from(self.course.is_some()));
        if let Some(key) = self.course {
            out.extend(key.0);
        }
        out.push(u8::try_from(self.riders.len()).map_err(|_| CodeError::Invalid)?);
        for name in &self.riders {
            put_name(&mut out, name)?;
        }
        Ok(out)
    }

    /// Decodes a complete, bounded payload.
    ///
    /// # Errors
    /// Returns [`CodeError`] for any unsupported or malformed input.
    pub fn decode(bytes: &[u8]) -> Result<Self, CodeError> {
        let (mut reader, id, start) = open(bytes, PLAN)?;
        let revision = u32::from_be_bytes(reader.array()?);
        if revision == 0 {
            return Err(CodeError::Invalid);
        }
        let organizer = reader.name()?;
        let activity = reader.name()?;
        let cancelled = flag(&mut reader)?;
        let course = if flag(&mut reader)? {
            Some(CourseKey(reader.array()?))
        } else {
            None
        };
        let count = usize::from(reader.byte()?);
        if count > MAX_FRIENDS {
            return Err(CodeError::Invalid);
        }
        let riders = (0..count)
            .map(|_| reader.name())
            .collect::<Result<_, _>>()?;
        reader.end()?;
        Ok(Self {
            id,
            revision,
            start,
            organizer,
            activity,
            course,
            cancelled,
            riders,
        })
    }

    /// The plan as text to send to friends.
    ///
    /// # Errors
    /// As [`Self::encode`].
    pub fn to_code(&self) -> Result<String, CodeError> {
        Ok(to_text(PLAN_PREFIX, &self.encode()?))
    }

    /// Reads a pasted plan; whitespace inserted by messengers is ignored.
    ///
    /// # Errors
    /// Returns [`CodeError`] for invalid or oversized input.
    pub fn from_code(text: &str) -> Result<Self, CodeError> {
        Self::decode(&from_text(PLAN_PREFIX, text)?)
    }
}

impl Answer {
    /// Validates and encodes the binary payload.
    ///
    /// # Errors
    /// Returns [`CodeError`] for unset identifiers or an invalid name.
    pub fn encode(&self) -> Result<Vec<u8>, CodeError> {
        if self.rider == [0; 16] {
            return Err(CodeError::Invalid);
        }
        let mut out = header(ANSWER, self.plan, self.start)?;
        out.extend(self.rider);
        put_name(&mut out, &self.name)?;
        out.push(u8::from(self.going));
        Ok(out)
    }

    /// Decodes a complete, bounded payload.
    ///
    /// # Errors
    /// Returns [`CodeError`] for any unsupported or malformed input.
    pub fn decode(bytes: &[u8]) -> Result<Self, CodeError> {
        let (mut reader, plan, start) = open(bytes, ANSWER)?;
        let rider = reader.array()?;
        if rider == [0; 16] {
            return Err(CodeError::Invalid);
        }
        let name = reader.name()?;
        let going = flag(&mut reader)?;
        reader.end()?;
        Ok(Self {
            plan,
            start,
            rider,
            name,
            going,
        })
    }

    /// The answer as text to send to the organizer.
    ///
    /// # Errors
    /// As [`Self::encode`].
    pub fn to_code(&self) -> Result<String, CodeError> {
        Ok(to_text(ANSWER_PREFIX, &self.encode()?))
    }

    /// Reads a pasted answer; whitespace inserted by messengers is ignored.
    ///
    /// # Errors
    /// Returns [`CodeError`] for invalid or oversized input.
    pub fn from_code(text: &str) -> Result<Self, CodeError> {
        Self::decode(&from_text(ANSWER_PREFIX, text)?)
    }
}

fn header(kind: u8, id: [u8; 16], start: u64) -> Result<Vec<u8>, CodeError> {
    if id == [0; 16] {
        return Err(CodeError::Invalid);
    }
    let mut out = vec![VERSION, kind];
    out.extend(id);
    out.extend(start.to_be_bytes());
    Ok(out)
}

fn open(bytes: &[u8], kind: u8) -> Result<(Reader<'_>, [u8; 16], u64), CodeError> {
    if bytes.len() > MAX_PLAN_BYTES {
        return Err(CodeError::TooLong);
    }
    let mut reader = Reader(bytes);
    match reader.byte()? {
        VERSION => {}
        0 => return Err(CodeError::Invalid),
        _ => return Err(CodeError::Newer),
    }
    if reader.byte()? != kind {
        return Err(CodeError::WrongKind);
    }
    let id = reader.array()?;
    if id == [0; 16] {
        return Err(CodeError::Invalid);
    }
    let start = u64::from_be_bytes(reader.array()?);
    Ok((reader, id, start))
}

fn flag(reader: &mut Reader<'_>) -> Result<bool, CodeError> {
    match reader.byte()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(CodeError::Invalid),
    }
}

fn to_text(prefix: &str, bytes: &[u8]) -> String {
    format!("{prefix}{}", URL_SAFE_NO_PAD.encode(bytes))
}

fn from_text(prefix: &str, text: &str) -> Result<Vec<u8>, CodeError> {
    if text.len() > MAX_PASTE_BYTES {
        return Err(CodeError::TooLong);
    }
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let body = text.strip_prefix(prefix).ok_or(CodeError::Invalid)?;
    URL_SAFE_NO_PAD.decode(body).map_err(|_| CodeError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::Invite;
    use crate::policy::AddressPolicy;

    fn plan() -> RidePlan {
        RidePlan {
            id: [1; 16],
            revision: 3,
            start: 1_798_800_000,
            organizer: "Chloé".into(),
            activity: "Col du Galibier".into(),
            course: Some(CourseKey([2; 32])),
            cancelled: false,
            riders: vec!["Alex".into(), "Anna".into()],
        }
    }

    fn answer() -> Answer {
        Answer {
            plan: [1; 16],
            start: 1_798_800_000,
            rider: [4; 16],
            name: "Alex".into(),
            going: true,
        }
    }

    #[test]
    fn plans_and_answers_survive_messenger_whitespace() {
        let wrap = |code: String| code.chars().flat_map(|c| [c, '\n']).collect::<String>();
        let workout = RidePlan {
            course: None,
            cancelled: true,
            riders: vec![],
            ..plan()
        };
        for plan in [plan(), workout] {
            let code = plan.to_code().unwrap();
            assert_eq!(RidePlan::from_code(&code), Ok(plan.clone()));
            let short = RidePlan {
                organizer: "C".into(),
                activity: "G".into(),
                riders: vec![],
                ..plan
            };
            assert_eq!(
                RidePlan::from_code(&wrap(short.to_code().unwrap())),
                Ok(short)
            );
        }
        for going in [true, false] {
            let answer = Answer { going, ..answer() };
            assert_eq!(
                Answer::from_code(&wrap(answer.to_code().unwrap())),
                Ok(answer)
            );
        }
    }

    #[test]
    fn a_full_group_with_the_longest_names_fits_a_paste() {
        let long = "é".repeat(32);
        let plan = RidePlan {
            organizer: long.clone(),
            activity: long.clone(),
            riders: vec![long; MAX_FRIENDS],
            ..plan()
        };
        let code = plan.to_code().unwrap();
        assert!(code.len() < MAX_PASTE_BYTES);
        assert_eq!(RidePlan::from_code(&code), Ok(plan));
    }

    #[test]
    fn a_plan_is_never_taken_for_an_invitation_or_an_answer() {
        let code = plan().to_code().unwrap();
        assert!(Invite::from_code(&code, AddressPolicy::default()).is_err());
        assert!(Answer::from_code(&code).is_err());
        assert_eq!(
            Answer::decode(&plan().encode().unwrap()),
            Err(CodeError::WrongKind)
        );
    }

    #[test]
    fn malformed_payloads_are_refused_without_panics() {
        let bytes = plan().encode().unwrap();
        for len in 0..bytes.len() {
            assert!(RidePlan::decode(&bytes[..len]).is_err(), "length {len}");
        }
        let mut padded = bytes.clone();
        padded.push(0);
        assert_eq!(RidePlan::decode(&padded), Err(CodeError::Invalid));
        let mut newer = bytes;
        newer[0] = VERSION + 1;
        assert_eq!(RidePlan::decode(&newer), Err(CodeError::Newer));
        assert_eq!(
            RidePlan::decode(&[VERSION; MAX_PLAN_BYTES + 1]),
            Err(CodeError::TooLong)
        );
        let bytes = answer().encode().unwrap();
        for len in 0..bytes.len() {
            assert!(Answer::decode(&bytes[..len]).is_err(), "length {len}");
        }
    }

    #[test]
    fn names_that_could_mislead_and_too_many_riders_are_refused() {
        let mut bad = plan();
        bad.riders = vec!["A\u{202e}B".into()];
        assert_eq!(bad.encode(), Err(CodeError::Invalid));
        bad.riders = vec!["Alex".into(); MAX_FRIENDS + 1];
        assert_eq!(bad.encode(), Err(CodeError::Invalid));
    }
}
