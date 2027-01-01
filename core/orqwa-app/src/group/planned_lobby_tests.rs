//! Planned rides opening, telling and starting their lobby, over real local connections.

use super::super::schedule::PlanRequest;
use super::super::tests::{Directory, options, wait};
use super::*;
use crate::TrainerChoice;
use orqwa_devices::fake::FakeRider;
use orqwa_domain::units::{Rpm, Watts};
use orqwa_net::code::Invite;

const MINUTE: Duration = Duration::from_mins(1);

fn rider(directory: &Directory) -> App {
    let mut app = directory.app();
    app.planned.options = Some(options());
    app.connect_trainer(TrainerChoice::Fake(FakeRider {
        power: Watts(180.0),
        cadence: Rpm(85.0),
        heart: None,
    }))
    .unwrap();
    app
}

/// Plans a workout to start in `left`, moving the clock on if that is longer than a ride may
/// wait in a test.
fn plan(app: &mut App, left: Duration) -> String {
    let now = app.planned.now();
    app.plan_group_ride(
        PlanRequest {
            start: now + left,
            activity: "Recovery".into(),
            course: None,
            workout: Some("builtin:recovery-30".into()),
            setup: Setup::new(ConnectionMode::Home, false),
        },
        now,
    )
    .unwrap()
}

fn lobby(app: &App) -> PlannedLobby {
    app.planned_lobby(app.planned.now())
        .expect("a planned ride")
}

/// Moves `app`'s clock to `left` before the start of its open lobby.
fn until(app: &mut App, left: Duration) {
    let start = app.planned.lobby.as_ref().unwrap().start.unwrap();
    let now = app.planned.now();
    app.planned.ahead += start
        .duration_since(now)
        .unwrap()
        .checked_sub(left)
        .unwrap();
}

fn join(host: &mut App, peer: &mut App) {
    let code = host.group().invite;
    let invite = Invite::from_code(&code, options().gather.policy).unwrap();
    peer.group_open(Some(code), options()).unwrap();
    peer.joined_plan(invite.plan);
    wait(host, peer, |_, peer| !peer.group().reply.is_empty());
    host.group_admit(&peer.group().reply).unwrap();
    wait(host, peer, |host, peer| {
        host.group().roster.iter().flatten().count() == 2 && peer.group().prepared
    });
}

#[test]
fn a_planned_ride_opens_shares_and_starts_by_itself_and_friends_not_ready_join_late() {
    let (one, two) = (Directory::new(), Directory::new());
    let (mut host, mut peer) = (rider(&one), rider(&two));
    let id = plan(&mut host, 20 * MINUTE);
    let now = host.planned.now();
    let code = host.planned_rides(now).unwrap().remove(0).code;
    peer.take_plan(&code, now).unwrap();
    for _ in 0..20 {
        host.update(Duration::from_millis(16));
    }
    assert!(host.group.is_none(), "not due yet");

    host.planned.ahead = 10 * MINUTE;
    wait(&mut host, &mut peer, |host, _| {
        !host.group().invite.is_empty() && host.group().prepared && host.can_ride()
    });
    assert_eq!(host.group().workout_id, "builtin:recovery-30");
    join(&mut host, &mut peer);
    wait(&mut host, &mut peer, |_, peer| lobby(peer).left.is_some());
    let seen = lobby(&peer);
    assert_eq!(
        (seen.id.as_str(), seen.activity.as_str()),
        (&*id, "Recovery")
    );
    let left = seen.left.unwrap();
    assert!(left > 9 * MINUTE && left <= 10 * MINUTE, "{left:?}");
    assert!(!seen.can_start && !seen.can_delay, "the organizer decides");

    // Everyone in the lobby sees a delay.
    host.delay_planned_ride(host.planned.now()).unwrap();
    wait(&mut host, &mut peer, |_, peer| {
        lobby(peer).left.is_some_and(|left| left > 14 * MINUTE)
    });

    // Without the organizer nothing starts; once ready, it does, and the friend who is not
    // joins late.
    until(&mut host, Duration::from_secs(2));
    let waited = Instant::now();
    while waited.elapsed() < Duration::from_secs(3) {
        host.update(Duration::from_millis(16));
        peer.update(Duration::from_millis(16));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(host.group().start.is_none(), "never without the organizer");
    assert!(lobby(&host).overdue && lobby(&peer).left.is_none());
    host.group_ready(true).unwrap();
    wait(&mut host, &mut peer, |host, peer| {
        host.group().phase == Phase::Countdown && peer.group().late
    });
    assert!(!peer.group().can_enter(), "nobody rides yet");
    wait(&mut host, &mut peer, |host, peer| {
        host.ride_state().is_some() && peer.group().can_enter()
    });
    assert!(peer.ride_state().is_none());
    wait(&mut host, &mut peer, |host, _| {
        host.group().can_control_workout()
    });
    peer.group_enter().unwrap();
    wait(&mut host, &mut peer, |_, peer| peer.ride_state().is_some());
    for app in [&mut host, &mut peer] {
        app.update(Duration::from_millis(16));
        let now = app.planned.now();
        assert!(app.planned_rides(now).unwrap().is_empty(), "ridden");
        assert_eq!(app.planned_lobby(now), None, "what follows starts as usual");
    }
}

#[test]
fn the_countdown_takes_the_last_minute_and_cancelled_it_does_not_begin_again() {
    let (one, two) = (Directory::new(), Directory::new());
    let (mut host, mut idle) = (rider(&one), rider(&two));
    plan(&mut host, 5 * MINUTE);
    wait(&mut host, &mut idle, |host, _| {
        host.group().prepared && host.can_ride()
    });
    host.group_ready(true).unwrap();
    wait(&mut host, &mut idle, |host, _| lobby(host).can_start);
    assert!(host.group().start.is_none(), "minutes are left");
    until(&mut host, Duration::from_secs(58));
    wait(&mut host, &mut idle, |host, _| {
        host.group().phase == Phase::Countdown
    });
    let left = host.group().start.unwrap() - Instant::now();
    assert!(
        left > Duration::from_secs(50) && left <= Duration::from_secs(58),
        "{left:?}"
    );
    host.group_end_activity().unwrap();
    wait(&mut host, &mut idle, |host, _| {
        host.group().in_lobby() && lobby(host).left.is_none()
    });
    host.group_select(None, Some("builtin:recovery-30"))
        .unwrap();
    wait(&mut host, &mut idle, |host, _| host.group().prepared);
    host.group_ready(true).unwrap();
    wait(&mut host, &mut idle, |host, _| lobby(host).can_start);
    for _ in 0..50 {
        host.update(Duration::from_millis(16));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(host.group().start.is_none(), "the organizer starts it");
    host.start_planned_now().unwrap();
    wait(&mut host, &mut idle, |host, _| {
        host.group().phase == Phase::Countdown
    });
}

#[test]
fn a_countdown_cancelled_before_an_update_saw_it_does_not_begin_again() {
    let (one, two) = (Directory::new(), Directory::new());
    let (mut host, mut idle) = (rider(&one), rider(&two));
    plan(&mut host, 5 * MINUTE);
    wait(&mut host, &mut idle, |host, _| {
        host.group().prepared && host.can_ride()
    });
    host.group_ready(true).unwrap();
    wait(&mut host, &mut idle, |host, _| lobby(host).can_start);
    until(&mut host, Duration::from_secs(58));
    host.update(Duration::from_millis(16));
    let follows = |host: &App, counting: bool| {
        let limit = Instant::now() + Duration::from_secs(20);
        while host.group().start.is_some() != counting {
            assert!(Instant::now() < limit, "the group does not follow");
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    follows(&host, true);
    host.group_end_activity().unwrap();
    follows(&host, false);
    host.update(Duration::from_millis(16));
    assert!(lobby(&host).left.is_none(), "the organizer starts it");
}

#[test]
fn a_lobby_waits_for_a_ride_to_end_and_stays_closed_once_left() {
    let (one, two) = (Directory::new(), Directory::new());
    let (mut host, mut idle) = (rider(&one), rider(&two));
    wait(&mut host, &mut idle, |host, _| host.can_ride());
    host.start_workout(
        crate::Workout::ConstantPower(Watts(150.0)),
        false,
        orqwa_physics::DescentMode::Coast,
        "Warm-up",
    )
    .unwrap();
    let id = plan(&mut host, 10 * MINUTE);
    let mut due = Vec::new();
    for _ in 0..20 {
        due.extend(host.update(Duration::from_millis(16)));
    }
    assert!(host.ride.is_some() && host.group.is_none());
    let told = |events: &[AppEvent]| {
        events
            .iter()
            .filter(|event| matches!(event, AppEvent::PlannedRideDue { .. }))
            .count()
    };
    assert_eq!(told(&due), 1, "the rider hears of it once");
    host.ride = None;
    wait(&mut host, &mut idle, |host, _| host.group.is_some());
    host.group_leave();
    for _ in 0..20 {
        host.update(Duration::from_millis(16));
    }
    assert!(host.group.is_none(), "left on purpose");

    // After the start it is opened only when the organizer asks, without a time.
    host.planned.ahead += 30 * MINUTE;
    let mut past = Vec::new();
    for _ in 0..20 {
        past.extend(host.update(Duration::from_millis(16)));
    }
    assert!(past.iter().any(
        |event| matches!(event, AppEvent::PlannedRideDue { stage: Stage::Past, id: due } if *due == id)
    ));
    assert!(host.group.is_none());
    host.open_planned_lobby(&id, host.planned.now()).unwrap();
    wait(&mut host, &mut idle, |host, _| host.group().prepared);
    assert_eq!(lobby(&host).left, None);
    assert!(!lobby(&host).overdue && !lobby(&host).can_delay);
}

/// Updates `app` often enough for anything due to happen.
fn settle(app: &mut App) {
    for _ in 0..20 {
        app.update(Duration::from_millis(16));
    }
}

#[test]
fn a_lobby_left_after_a_cancelled_countdown_stays_closed() {
    let (one, two) = (Directory::new(), Directory::new());
    let (mut host, mut idle) = (rider(&one), rider(&two));
    plan(&mut host, 10 * MINUTE);
    wait(&mut host, &mut idle, |host, _| {
        host.group().prepared && host.can_ride()
    });
    host.group_ready(true).unwrap();
    wait(&mut host, &mut idle, |host, _| lobby(host).can_start);
    host.start_planned_now().unwrap();
    wait(&mut host, &mut idle, |host, _| {
        host.group().phase == Phase::Countdown
    });
    host.group_end_activity().unwrap();
    wait(&mut host, &mut idle, |host, _| {
        host.group().in_lobby() && lobby(host).left.is_none()
    });
    host.group_leave();
    settle(&mut host);
    assert!(host.group.is_none(), "left on purpose");
}

#[test]
fn an_open_lobbys_ride_is_changed_there_and_cancelling_it_ends_the_group() {
    let one = Directory::new();
    let mut host = rider(&one);
    let id = plan(&mut host, 10 * MINUTE);
    settle(&mut host);
    assert!(host.group.is_some());
    let now = host.planned.now();
    let request = PlanRequest {
        start: now + 90 * MINUTE,
        activity: "Recovery".into(),
        course: None,
        workout: Some("builtin:recovery-30".into()),
        setup: Setup::new(ConnectionMode::Home, false),
    };
    assert!(matches!(
        host.change_planned_ride(&id, request, now),
        Err(PlanError::Open)
    ));
    assert!(matches!(
        host.remove_planned_ride(&id, now),
        Err(PlanError::Open)
    ));
    host.cancel_planned_ride(&id, now).unwrap();
    assert!(host.group.is_none(), "nobody waits for a cancelled ride");
    settle(&mut host);
    assert!(host.group.is_none());
}

#[test]
fn a_ride_being_prepared_and_another_group_hold_the_lobby_back() {
    let (one, two) = (Directory::new(), Directory::new());
    let (mut host, mut idle) = (rider(&one), rider(&two));
    host.hold_planned_rides(true);
    let id = plan(&mut host, 10 * MINUTE);
    settle(&mut host);
    assert!(host.group.is_none(), "a solo ride is being prepared");

    host.group_open(None, options()).unwrap();
    host.hold_planned_rides(false);
    wait(&mut host, &mut idle, |host, _| {
        !host.group().invite.is_empty()
    });
    settle(&mut host);
    assert_eq!(host.planned_lobby(host.planned.now()), None);
    host.group_leave();
    settle(&mut host);
    assert_eq!(lobby(&host).id, id);
}
