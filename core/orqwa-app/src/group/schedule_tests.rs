use super::*;

const MINUTE: Duration = Duration::from_mins(1);

fn now() -> SystemTime {
    time(1_798_800_000)
}

/// A rider's app with data of its own, removed at the end.
struct Rider(PathBuf, App);

impl Rider {
    fn new(name: &str) -> Self {
        let id = hex(&random::<8>().unwrap());
        let dir = std::env::temp_dir().join(format!("velorbit-schedule-{id}"));
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();
        app.profile.profile.name = name.into();
        Self(dir, app)
    }
    fn restart(&mut self) {
        let name = self.1.profile.profile.name.clone();
        self.1 = App::new(self.0.join("data"), self.0.join("cache")).unwrap();
        self.1.profile.profile.name = name;
    }
    fn only(&mut self) -> PlannedRide {
        let mut rides = self.1.planned_rides(now()).unwrap();
        assert_eq!(rides.len(), 1);
        rides.remove(0)
    }
    fn due(&mut self, at: SystemTime) -> Vec<Stage> {
        let mut events = Vec::new();
        self.1.poll_planned_rides(at, &mut events);
        events
            .into_iter()
            .map(|event| match event {
                AppEvent::PlannedRideDue { stage, .. } => stage,
                other => panic!("unexpected {other:?}"),
            })
            .collect()
    }
}
impl Drop for Rider {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn request(start: SystemTime) -> PlanRequest {
    PlanRequest {
        start,
        activity: "Sweet spot".into(),
        course: None,
        workout: Some("sweet-spot".into()),
        setup: Setup::new(ConnectionMode::Internet, true),
    }
}

fn in_days(days: u64) -> SystemTime {
    now() + Duration::from_hours(24 * days)
}

#[test]
fn the_lobby_is_due_fifteen_minutes_and_the_countdown_one_minute_before() {
    let start = in_days(3);
    for (before, stage) in [
        (16 * MINUTE, Stage::Planned),
        (15 * MINUTE, Stage::Lobby),
        (2 * MINUTE, Stage::Lobby),
        (MINUTE, Stage::Countdown),
        (Duration::from_secs(1), Stage::Countdown),
        (Duration::ZERO, Stage::Past),
    ] {
        assert_eq!(Stage::at(start, start - before), stage, "{before:?}");
    }
    assert_eq!(Stage::at(start, start + MINUTE), Stage::Past);
}

#[test]
fn planned_rides_are_listed_by_date_and_kept_across_restarts() {
    let mut anna = Rider::new("Anna");
    let late = anna.1.plan_group_ride(request(in_days(5)), now()).unwrap();
    let early = anna.1.plan_group_ride(request(in_days(2)), now()).unwrap();
    anna.restart();
    let rides = anna.1.planned_rides(now()).unwrap();
    let ids: Vec<_> = rides.iter().map(|ride| ride.id.as_str()).collect();
    assert_eq!(ids, [early, late]);
    assert_eq!(rides[0].start, in_days(2));
    assert_eq!(rides[0].workout.as_deref(), Some("sweet-spot"));
    assert!(rides[0].organizing && !rides[0].code.is_empty());
}

#[test]
fn each_stage_is_told_once_and_a_computer_waking_late_learns_the_current_one() {
    let mut anna = Rider::new("Anna");
    let start = in_days(2);
    let id = anna.1.plan_group_ride(request(start), now()).unwrap();
    assert_eq!(anna.due(now()), []);
    assert_eq!(anna.due(start - 15 * MINUTE), [Stage::Lobby]);
    assert_eq!(anna.due(start - 14 * MINUTE), []);
    assert_eq!(anna.due(start - MINUTE), [Stage::Countdown]);
    assert_eq!(anna.due(start + MINUTE), [Stage::Past]);
    assert_eq!(anna.due(start + 2 * MINUTE), []);

    let later = start + 60 * MINUTE;
    anna.1
        .change_planned_ride(&id, request(later), start)
        .unwrap();
    assert_eq!(anna.due(later - 10 * MINUTE), [Stage::Lobby]);
    anna.restart();
    assert_eq!(anna.due(later - 5 * MINUTE), [Stage::Lobby]);
}

#[test]
fn the_organizer_sees_who_joins_and_friends_see_it_with_the_next_plan() {
    let (mut anna, mut ben) = (Rider::new("Anna"), Rider::new("Ben"));
    let id = anna.1.plan_group_ride(request(in_days(3)), now()).unwrap();
    let message = format!("Ride with us! {} See you", anna.only().code);
    assert_eq!(ben.1.take_plan(&message, now()).unwrap(), id);
    let ride = ben.only();
    assert!(!ride.organizing);
    assert_eq!(
        (ride.organizer.as_str(), ride.activity.as_str(), ride.start),
        ("Anna", "Sweet spot", in_days(3))
    );
    assert_eq!((ride.going, ride.code.as_str()), (None, ""));

    let answer = ben.1.answer_plan(&id, true, now()).unwrap();
    assert_eq!(ben.only().code, answer);
    assert_eq!(anna.1.take_answer(&answer, now()).unwrap(), id);
    let joining = |going| Invited {
        name: "Ben".into(),
        going,
    };
    assert_eq!(anna.only().riders, [joining(Some(true))]);
    let code = anna.only().code;
    ben.1.take_plan(&code, now()).unwrap();
    assert_eq!(ben.only().riders, [joining(Some(true))]);
    assert_eq!(ben.only().going, Some(true));

    let answer = ben.1.answer_plan(&id, false, now()).unwrap();
    anna.1.take_answer(&answer, now()).unwrap();
    assert_eq!(anna.only().riders, [joining(Some(false))]);
}

#[test]
fn another_start_asks_everyone_again() {
    let (mut anna, mut ben) = (Rider::new("Anna"), Rider::new("Ben"));
    let id = anna.1.plan_group_ride(request(in_days(3)), now()).unwrap();
    let old = anna.only().code;
    ben.1.take_plan(&old, now()).unwrap();
    let answer = ben.1.answer_plan(&id, true, now()).unwrap();
    anna.1.take_answer(&answer, now()).unwrap();

    anna.1
        .change_planned_ride(&id, request(in_days(4)), now())
        .unwrap();
    assert_eq!(anna.only().riders[0].going, None);
    assert!(matches!(
        anna.1.take_answer(&answer, now()),
        Err(PlanError::OtherStart)
    ));
    let code = anna.only().code;
    ben.1.take_plan(&code, now()).unwrap();
    assert_eq!((ben.only().start, ben.only().going), (in_days(4), None));
    assert!(matches!(
        ben.1.take_plan(&old, now()),
        Err(PlanError::Outdated)
    ));
    assert_eq!(ben.only().start, in_days(4));
}

#[test]
fn switching_the_route_keeps_the_answers_and_reaches_friends_with_the_next_plan() {
    let (mut anna, mut ben) = (Rider::new("Anna"), Rider::new("Ben"));
    let start = in_days(3);
    let id = anna.1.plan_group_ride(request(start), now()).unwrap();
    let code = anna.only().code;
    ben.1.take_plan(&code, now()).unwrap();
    let answer = ben.1.answer_plan(&id, true, now()).unwrap();
    anna.1.take_answer(&answer, now()).unwrap();

    let other = PlanRequest {
        activity: "Council Crest".into(),
        ..request(start)
    };
    // Also with the lobby due already.
    let late = start - 5 * MINUTE;
    anna.1.change_planned_ride(&id, other, late).unwrap();
    let ride = anna.only();
    assert_eq!(ride.activity, "Council Crest");
    assert_eq!(ride.riders[0].going, Some(true));
    ben.1.take_plan(&ride.code, late).unwrap();
    assert_eq!(ben.only().activity, "Council Crest");
    assert_eq!(ben.only().going, Some(true));
}

#[test]
fn a_cancelled_ride_is_never_due_and_its_code_tells_friends() {
    let (mut anna, mut ben) = (Rider::new("Anna"), Rider::new("Ben"));
    let start = in_days(3);
    let id = anna.1.plan_group_ride(request(start), now()).unwrap();
    let code = anna.only().code;
    ben.1.take_plan(&code, now()).unwrap();
    assert!(matches!(
        ben.1.cancel_planned_ride(&id, now()),
        Err(PlanError::Unknown)
    ));

    anna.1.cancel_planned_ride(&id, now()).unwrap();
    assert!(anna.only().cancelled);
    assert_eq!(anna.due(start - 10 * MINUTE), []);
    let code = anna.only().code;
    ben.1.take_plan(&code, now()).unwrap();
    assert!(ben.only().cancelled);
    assert_eq!(ben.due(start - 10 * MINUTE), []);
    assert!(matches!(
        ben.1.answer_plan(&id, true, now()),
        Err(PlanError::Cancelled)
    ));
    // Its time is free for another ride.
    anna.1.plan_group_ride(request(start), now()).unwrap();
    ben.1.remove_planned_ride(&id, now()).unwrap();
    assert_eq!(ben.1.planned_rides(now()).unwrap(), []);
}

#[test]
fn unsuitable_plans_are_refused() {
    let mut anna = Rider::new("Anna");
    let start = in_days(3);
    for wrong in [now(), now() - MINUTE, now() + FURTHEST + MINUTE] {
        assert!(matches!(
            anna.1.plan_group_ride(request(wrong), now()),
            Err(PlanError::Start)
        ));
    }
    let nothing = PlanRequest {
        workout: None,
        ..request(start)
    };
    assert!(matches!(
        anna.1.plan_group_ride(nothing, now()),
        Err(PlanError::Nothing)
    ));
    let id = anna.1.plan_group_ride(request(start), now()).unwrap();
    assert!(matches!(
        anna.1.plan_group_ride(request(start + 14 * MINUTE), now()),
        Err(PlanError::Overlap)
    ));
    // A ride does not overlap itself.
    anna.1
        .change_planned_ride(&id, request(start + 5 * MINUTE), now())
        .unwrap();
    let code = anna.only().code;
    assert!(matches!(
        anna.1.take_plan(&code, now()),
        Err(PlanError::Own)
    ));
    assert_eq!(anna.only().start, start + 5 * MINUTE);
}

#[test]
fn a_group_takes_seven_friends() {
    let mut anna = Rider::new("Anna");
    let id = anna.1.plan_group_ride(request(in_days(3)), now()).unwrap();
    let answer = |n: u8, going| {
        Answer {
            plan: unhex(&id).unwrap(),
            start: unix(in_days(3)),
            rider: [n; 16],
            name: format!("Friend {n}"),
            going,
        }
        .to_code()
        .unwrap()
    };
    for n in 1..=7 {
        anna.1.take_answer(&answer(n, true), now()).unwrap();
    }
    assert!(matches!(
        anna.1.take_answer(&answer(8, true), now()),
        Err(PlanError::Full)
    ));
    anna.1.take_answer(&answer(1, false), now()).unwrap();
    anna.1.take_answer(&answer(8, true), now()).unwrap();
    assert_ne!(anna.only().code, "");
}

#[test]
fn a_list_that_cannot_be_read_is_told_and_never_overwritten() {
    let mut anna = Rider::new("Anna");
    let file = anna.1.planned_file();
    std::fs::write(&file, "{broken").unwrap();
    assert_eq!(anna.due(now()), []);
    assert!(matches!(
        anna.1.plan_group_ride(request(in_days(3)), now()),
        Err(PlanError::Storage(_))
    ));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{broken");
}

#[test]
fn a_message_pasted_into_one_line_still_holds_its_code() {
    let (mut anna, mut ben) = (Rider::new("Anna"), Rider::new("Ben"));
    let id = anna.1.plan_group_ride(request(in_days(3)), now()).unwrap();
    // The field drops the line break between the words and the code.
    let plan = format!("Paste this under Planned rides:{}", anna.only().code);
    assert_eq!(plan_code_kind(&plan), Some(PlanCode::Plan));
    assert_eq!(ben.1.take_plan(&plan, now()).unwrap(), id);
    let answer = format!("I'm in:{}", ben.1.answer_plan(&id, true, now()).unwrap());
    assert_eq!(plan_code_kind(&answer), Some(PlanCode::Answer));
    anna.1.take_answer(&answer, now()).unwrap();
    assert_eq!(anna.only().riders[0].going, Some(true));
}

#[test]
fn a_deleted_riders_rides_no_longer_take_up_their_times() {
    let mut anna = Rider::new("Anna");
    let first = anna.1.profile.id.clone();
    anna.1
        .plan_group_ride(request(in_days(3)), SystemTime::now())
        .unwrap();
    let profile = anna.1.profile.profile.clone();
    anna.1.save_profile(None, profile).unwrap();
    assert!(matches!(
        anna.1.plan_group_ride(request(in_days(3)), now()),
        Err(PlanError::Overlap)
    ));
    anna.1.delete_profile(&first).unwrap();
    anna.1.plan_group_ride(request(in_days(3)), now()).unwrap();
}

#[test]
fn planned_rides_outlive_a_cleared_cache_in_a_folder_of_the_computer() {
    let mut anna = Rider::new("Anna");
    let own = anna.0.join("computer");
    anna.1.keep_planned_rides_in(own.clone());
    anna.1.plan_group_ride(request(in_days(3)), now()).unwrap();
    std::fs::remove_dir_all(anna.0.join("cache")).unwrap();
    anna.restart();
    anna.1.keep_planned_rides_in(own);
    anna.only();
}

#[test]
fn nothing_is_told_while_a_solo_ride_is_prepared() {
    let mut anna = Rider::new("Anna");
    anna.1.plan_group_ride(request(in_days(3)), now()).unwrap();
    anna.1.hold_planned_rides(true);
    assert_eq!(anna.due(in_days(3) - 5 * MINUTE), [] as [Stage; 0]);
    anna.1.hold_planned_rides(false);
    assert_eq!(anna.due(in_days(3) - 5 * MINUTE), [Stage::Lobby]);
}
