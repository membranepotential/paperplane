/// The arrow at the plane (D118): its start and its tip, the shaft drawn
/// in the scene last before its two barbs.
fn arrow_line(player: &Player) -> (DVec3, DVec3) {
    let scene = player.app.scene().expect("a frame was drawn");
    let shaft = &scene.lines[scene.lines.len() - 3];
    (shaft.from, shaft.to)
}

/// The arrow at the plane (D118): a drag of its shaft turns it, in whole
/// degrees, and keeps its strength; a drag of its head makes the throw
/// stronger and keeps its angle. The plane, the arrow and the panel show
/// the same values, the view stays put, and a short press on the plane
/// throws exactly them. A pointer that only passes over the hall sets
/// nothing.
#[test]
fn a_drag_of_the_arrow_sets_the_throw_the_panel_shows_and_the_plane_throws() {
    for mode in [ThrowMode::AimAndHold, ThrowMode::Exact] {
        let mut player = Player::desktop();
        player.state().mode = mode;
        player.app.advance(FRAME);
        let gauge = player.session().gauge();
        let resting = player.state().arrow(gauge);
        player.app.mouse_move(player.in_view(0.85, 0.8));
        assert_eq!(player.state().arrow(gauge), resting, "{mode:?}: a pointer over the hall sets nothing");
        let camera = player.app.camera();

        let shaft = player.handle("throw-arrow-shaft");
        player.drag_by_mouse(shaft, shaft + egui::vec2(60.0, -60.0));
        let turned = player.state().arrow(gauge);
        assert!(turned.elevation.degrees() > resting.elevation.degrees() + 3.0, "{mode:?}: higher: {turned:?}");
        assert!(turned.heading.degrees() > resting.heading.degrees() + 3.0, "{mode:?}: to the right: {turned:?}");
        for degrees in [turned.elevation.degrees(), turned.heading.degrees()] {
            assert!((degrees - degrees.round()).abs() < 1e-9, "{mode:?}: whole degrees: {degrees}");
        }
        assert_eq!(turned.speed, resting.speed, "{mode:?}: the shaft keeps the strength");

        let (head, plane) = (player.handle("throw-arrow-head"), player.plane_at());
        player.drag_by_mouse(head, head + (head - plane) * 0.8);
        let set = player.state().arrow(gauge);
        assert!(set.speed > turned.speed + 0.5, "{mode:?}: stronger: {} after {}", set.speed, turned.speed);
        assert_eq!((set.elevation, set.heading), (turned.elevation, turned.heading), "{mode:?}: the head keeps the angle");
        assert_eq!(player.app.camera(), camera, "{mode:?}: a drag of the arrow turns no view");

        // The arrow points along the throw and is as long as it is fast.
        let throw = player.state().arrow_throw(set);
        let (from, tip) = arrow_line(&player);
        let along = throw.params().release().velocity.normalize();
        assert!((tip - from).normalize().dot(along) > 0.9999, "{mode:?}: the arrow points along the throw");
        assert!(((tip - from).length() - set.speed * LENGTH_PER_SPEED).abs() < 1e-9, "{mode:?}: as long as it is fast");
        // The panel says the same.
        if mode == ThrowMode::AimAndHold {
            let angle = Unit::Degrees.format(set.elevation.degrees());
            assert!(player.app.shows_text(&angle), "the panel shows the angle {angle}");
        }
        let speed = match mode {
            ThrowMode::AimAndHold => Unit::MetresPerSecond.format(set.speed),
            ThrowMode::Exact => format!("{:.1}", set.speed),
        };
        assert!(player.app.shows_text(&speed), "{mode:?}: the panel shows {speed}");

        let plane = player.plane_at();
        player.press(plane);
        player.release(plane);
        let thrown = player.flying().flight.thrown();
        match mode {
            ThrowMode::Exact => assert_eq!(thrown, throw, "exactly the arrow's throw"),
            ThrowMode::AimAndHold => {
                assert_eq!(thrown.speed, set.speed, "a short press throws with the arrow's strength");
                let aim = Aim { elevation: set.elevation, heading: set.heading };
                let bound = release_error::bound(release_error::DIRECTION, gauge.charge(set.speed).fraction());
                assert!(off_the_aim(&thrown, aim) <= bound + 1e-9, "and the arrow's angle, with the arm's error");
            }
        }
    }
}

/// A press on the plane throws, and a press beside it turns the view and
/// throws nothing (D117), with the mouse and with a finger. In flight a
/// click on the plane skips to the landing; after it a click on the plane
/// puts it back into the hand; a click beside it does neither.
#[test]
fn a_press_on_the_plane_throws_and_a_press_beside_it_turns_the_view() {
    for finger in [false, true] {
        let mut player = if finger { Player::phone() } else { Player::desktop() };
        player.app.advance(FRAME);
        let click = |player: &mut Player, at: egui::Pos2| {
            if finger {
                player.finger_down(at);
                player.finger_up(at);
            } else {
                player.press(at);
                player.release(at);
            }
        };
        let beside = player.in_view(0.85, 0.7);
        let camera = player.app.camera();
        if finger {
            player.app.touch_drag(beside, beside + egui::vec2(-80.0, -20.0));
        } else {
            player.app.drag(beside, beside + egui::vec2(-80.0, -20.0));
        }
        player.settle();
        assert_ne!(player.app.camera(), camera, "finger {finger}: a drag beside the plane turns the view");
        click(&mut player, beside);
        player.app.advance(0.4);
        assert!(matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })), "finger {finger}");
        assert_eq!(player.state().throws, 0, "finger {finger}: a press beside the plane throws nothing");

        let plane = player.plane_at();
        click(&mut player, plane);
        assert!(matches!(player.phase(), Phase::Flying(_)), "finger {finger}: a press on the plane throws");
        player.app.advance(FRAME);
        click(&mut player, beside);
        let Phase::Flying(flying) = player.phase() else { panic!("finger {finger}: still in the air") };
        assert_eq!(flying.pace, Pace::Normal, "finger {finger}: a click beside the plane skips nothing");
        let plane = player.plane_at();
        click(&mut player, plane);
        let Phase::Flying(flying) = player.phase() else { panic!("finger {finger}: still in the air") };
        assert_eq!(flying.pace, Pace::Fast, "finger {finger}: a click on the plane skips to the landing");

        player.until_done(20.0);
        player.settle();
        click(&mut player, beside);
        assert!(matches!(player.phase(), Phase::Landed(_)), "finger {finger}: a click beside it keeps the result");
        let plane = player.plane_at();
        click(&mut player, plane);
        assert!(
            matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })),
            "finger {finger}: a click on the plane puts it back into the hand"
        );
    }
}

/// The end of a drag of the arrow is written to the session log, with the
/// part dragged and the throw the arrow then shows (D118). A press on the
/// arrow that does not move writes nothing.
#[test]
fn a_drag_of_the_arrow_is_written_to_the_session_log() {
    let (mut player, log) = super::bending::journaled();
    player.app.advance(FRAME);
    player.settle();
    let head = player.handle("throw-arrow-head");
    player.press(head);
    player.release(head);
    let plane = player.plane_at();
    player.drag_by_mouse(head, head + (head - plane) * 0.5);
    let gauge = player.session().gauge();
    let set = player.state().arrow(gauge);
    let logged: Vec<_> = log
        .entries()
        .iter()
        .filter_map(|entry| match entry.event() {
            Event::ArrowSet { part, speed, elevation, heading } => Some((*part, *speed, *elevation, *heading)),
            _ => None,
        })
        .collect();
    assert_eq!(logged, vec![(ArrowPart::Head, set.speed, set.elevation.degrees(), set.heading.degrees())]);
}

/// Shift and a drag sideways anywhere in the view move the moment of the
/// flight shown (D119): the width of the view is the whole flight, and the
/// view does not turn. A drag without Shift turns the view and moves no
/// moment.
#[test]
fn shift_and_a_drag_sideways_scrub_the_flight() {
    let mut player = Player::desktop();
    player.throw_exact();
    player.land();
    player.settle();
    let duration = player.landed().flown.duration();
    let view = player.view();
    let from = player.in_view(0.8, 0.8);
    let shift = |player: &mut Player, modifiers: Modifiers| player.app.send([Event::ModifiersChanged(modifiers)]);
    shift(&mut player, Modifiers::SHIFT);
    player.app.drag(from, from - egui::vec2(view.width() / 2.0, 0.0));
    shift(&mut player, Modifiers::NONE);
    let Phase::Replay(replay) = player.phase() else { panic!("the scrub opens the replay: {:?}", player.phase()) };
    let time = replay.time;
    assert!((time - duration / 2.0).abs() < 1e-6 * duration.max(1.0), "half the view is half the flight: {time} of {duration}");
    assert!(matches!(player.session().look, Look::Staged), "the view did not turn");

    player.app.drag(from, from - egui::vec2(view.width() / 4.0, 0.0));
    let Phase::Replay(replay) = player.phase() else { panic!("still the replay") };
    assert_eq!(replay.time, time, "without Shift a drag moves no moment");
    assert!(matches!(player.session().look, Look::Own { .. }), "and turns the view");
}
