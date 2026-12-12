//! The smallest sizes of D111 rest on the Fold and Shape steps: at each
//! every control of theirs shows, and a size 4 points smaller leaves one
//! out, with the limit off. Behind the message their state waits as it
//! was, and a press that went on there ends when the screens come back.

use paper_fold::Preset;

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use egui::Vec2;

use super::aligning::several_lines;
use super::folding::{H, HALF, W, aim_the_corner_fold, crease_the_centre};
use super::squash::{boomerang_hinge, sky_king_hinge};
use super::{Device, Player};
use crate::core::Core;
use crate::core::too_small_tests::comes_back_as_it_was;
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::Move;
use crate::fold_stage::{Action, FoldTool, Kind};
use crate::headless::Headless;
use crate::plane::Origin;
use crate::state::App;
use crate::ui::layout::Panels;
use crate::ui::room::{FOR_A_FINGER, FOR_A_MOUSE, Smallest};
use crate::ui::theme;

const TOP_ROW_MENUS: [&str; 4] = ["tool-menu", "kind-menu", "fold-move", "fold-mirror"];
const TOP_ROW_TOOLS: [&str; 9] = [
    "tool-point-to-point",
    "tool-edge-to-edge",
    "tool-two-points",
    "tool-advanced",
    "direction-valley",
    "direction-mountain",
    "direction-crease",
    "fold-move",
    "fold-mirror",
];
const LINE_ROW: [&str; 5] = ["fold-commit", "fold-cancel", "fold-flip", "fold-flaps", "fold-nearest"];
const BEND_ROW: [&str; 4] = ["bend-commit", "fold-cancel", "fold-flip", "fold-flaps"];

/// Adds to `missing` each control of `names` that does not show, or shows
/// cut by a panel or the edge of the window.
fn lacking(player: &Player, state: &str, names: &[&str], missing: &mut Vec<String>) {
    for name in names {
        match player.app.control(name) {
            None => missing.push(format!("{state}: {name}")),
            Some(control) if control.is_cut() => missing.push(format!("{state}: {name} is cut")),
            Some(_) => {}
        }
    }
}

/// Whether the control called `name` shows whole.
fn whole(player: &Player, name: &str) -> bool {
    player.app.control(name).is_some_and(|control| !control.is_cut())
}

/// Scrolls the list that scrolls until the entry `name` shows whole, by a
/// third of the list at a time with the wheel; a finger drags it as far. A
/// list too low for its entries scrolls (`Registry::scrolls`) and shows
/// its bar (`move_list`).
fn scroll_to(player: &mut Player, name: &str) {
    for _ in 0..24 {
        let Some(&list) = player.app.core().controls().scrolls().first() else { return };
        if whole(player, name) {
            return;
        }
        let index = |name: &str| name.rsplit('-').next().and_then(|at| at.parse::<usize>().ok());
        let shown = Move::ALL.len().min(16);
        let first_shown = (0..shown).find(|&at| player.app.control(&format!("move-choice-{at}")).is_some());
        let down = first_shown.zip(index(name)).is_some_and(|(first, wanted)| wanted >= first);
        let step = list.height() / 3.0 * if down { -1.0 } else { 1.0 };
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, step),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Wheel,
        };
        player.send([egui::Event::PointerMoved(list.center()), wheel]);
        player.app.advance(0.5);
    }
}

/// [`lacking`] for the entries of the list "What the line does": each
/// shows whole, at once or once the list is scrolled to it.
fn lacking_in_the_list(player: &mut Player, state: &str, names: &[&str], missing: &mut Vec<String>) {
    for name in names {
        scroll_to(player, name);
        lacking(player, state, &[name], missing);
    }
}

/// The squash taken from the list "What the line does", scrolled to.
fn squash_from_the_list(player: &mut Player) -> Result<(), String> {
    if player.app.control("move-choice-0").is_none() && player.app.core().controls().scrolls().is_empty() {
        player.push("fold-move");
        player.app.advance(0.0);
    }
    let index = Move::ALL.iter().position(|&how| how == Move::Squash).expect("every move is listed");
    let name = format!("move-choice-{index}");
    scroll_to(player, &name);
    match player.app.control(&name) {
        Some(control) if control.enabled && !control.is_cut() => player.push(&name),
        other => return Err(format!("the list does not offer the squash whole: {other:?}")),
    }
    match player.action() {
        Action::Line(Gesture::Proposed { pick, .. }) if pick.how == Move::Squash => Ok(()),
        other => Err(format!("the line does not make the squash: {other:?}")),
    }
}

/// `names` with the numbers `0..count`, such as `move-choice-0` and on.
fn numbered(name: &str, count: usize) -> Vec<String> {
    (0..count).map(|at| format!("{name}-{at}")).collect()
}

/// The names of `owned` as the survey takes them.
fn names(owned: &[String]) -> Vec<&str> {
    owned.iter().map(String::as_str).collect()
}

/// The top row as it shows: with the lists of tools and kinds where the
/// buttons do not fit in one line.
fn top_row(player: &Player) -> &'static [&'static str] {
    if player.app.control("tool-menu").is_some() || player.app.control("tool-advanced").is_none() {
        &TOP_ROW_MENUS
    } else {
        &TOP_ROW_TOOLS
    }
}

/// Adds to `missing` the controls of the rows and of `names` that do not
/// show in `state`, with the sheet closed and, where it is pulled up over
/// the view, open: then its body must also keep a control's height.
fn both_ways(player: &mut Player, state: &str, names: &[&str], missing: &mut Vec<String>) {
    let row = top_row(player);
    lacking(player, state, row, missing);
    lacking(player, state, names, missing);
    let upright = player.app.control("tab-steps").is_some_and(|tab| tab.rect.top() > player.view().top() + 50.0);
    if upright {
        player.push("tab-steps");
        player.app.advance(0.5);
        let open = format!("{state}, sheet open");
        lacking(player, &open, row, missing);
        lacking(player, &open, names, missing);
        let layout = player.app.core().layout().expect("the screens show");
        let body = match layout.panels {
            Panels::Sheet(sheet) => sheet.body.map_or(0.0, |body| body.height()),
            _ => 0.0,
        };
        if body < layout.metrics.control_height {
            missing.push(format!("{open}: sheet-body is {body:.0} high"));
        }
        player.app.core_mut().set_sheet_open(false);
        player.app.advance(0.5);
    }
}

/// A player at a screen of `size` points with `device`, on a core that
/// shows its screens below the smallest size too: a phone's finger at
/// twice the pixels, or a mouse.
fn surveying(origin: Origin, size: Vec2, device: Device) -> Player {
    let core = Core::new(App::new(origin)).without_the_limit();
    let app = Headless::with_core(core, size.x, size.y);
    let app = match device {
        Device::Finger => app.scale(2.0).touch(true),
        Device::Mouse => app,
    };
    Player::with(app, device)
}

/// The controls of the Fold and Shape steps that a screen of `size` points
/// leaves out or cuts with `device`, in the states that need the most room:
/// a line that waits, the card of a line with two points at a measure, a
/// bend line. A step of the survey that finds no control to press says so.
fn left_out(size: Vec2, device: Device) -> Vec<String> {
    let survey = move || {
        let mut missing = Vec::new();
        let mut player = surveying(Origin::BlankSheet, size, device);
        both_ways(&mut player, "a blank sheet", &[], &mut missing);
        crease_the_centre(&mut player);
        aim_the_corner_fold(&mut player);
        both_ways(&mut player, "a line that waits", &LINE_ROW, &mut missing);
        player.push("fold-cancel");

        player.tool(FoldTool::TwoPoints);
        player.kind(Kind::Crease);
        player.click_at(player.at(0.0, 0.05));
        player.click_at(player.at(W, 0.05));
        player.app.advance(0.0);
        let measured = ["measure-0-number", "measure-1-number"];
        both_ways(&mut player, "a line through two measured points", &measured, &mut missing);
        player.push("fold-cancel");
        player.click_at(player.at(0.0, 0.05));
        player.click_at(player.at(HALF, H));
        player.app.advance(0.0);
        both_ways(&mut player, "a line through one measured point", &measured[..1], &mut missing);

        let mut player = surveying(Origin::Preset(Preset::ClassicDart), size, device);
        player.push("step-shape");
        player.app.advance(0.5);
        lacking(&player, "the Shape step", &["bend-add", "fold-mirror"], &mut missing);
        player.push("bend-add");
        player.app.advance(0.5);
        player.click_at(player.at(0.08, 0.0));
        player.click_at(player.at(0.0, 0.03));
        lacking(&player, "a bend line", &BEND_ROW, &mut missing);
        // Last, so that what the states before found stays when one of these
        // finds no control to press.
        missing.extend(stopped(move || {
            let mut missing = Vec::new();
            new_states(size, device, &mut missing);
            missing
        }));
        missing
    };
    stopped(survey)
}

/// What `survey` finds, or, where it finds no control to press, the one
/// line "the survey stopped" with what it missed.
fn stopped(survey: impl FnOnce() -> Vec<String> + std::panic::UnwindSafe) -> Vec<String> {
    std::panic::catch_unwind(survey).unwrap_or_else(|panic| {
        let said = panic.downcast_ref::<String>().cloned();
        let said = said.or_else(|| panic.downcast_ref::<&str>().map(|said| (*said).to_owned()));
        vec![format!("the survey stopped: {}", said.unwrap_or_default())]
    })
}

/// The states the fold tools added (D112, D113): the list of the advanced
/// tools open, the lines of a pair shown, the list "What the line does" with
/// the squash, the squash waiting, the dots of a tip that opens at several
/// folds.
fn new_states(size: Vec2, device: Device, missing: &mut Vec<String>) {
    let mut player = surveying(Origin::BlankSheet, size, device);
    player.mirror(false);
    if player.app.control("tool-advanced").is_some() {
        player.push("tool-advanced");
        lacking(&player, "the advanced tools open", &["advanced-choice-0", "advanced-choice-1"], missing);
    } else {
        player.push("tool-menu");
        lacking(&player, "the tools open", &names(&numbered("tool-choice", FoldTool::ALL.len())), missing);
    }
    player.key(egui::Key::Escape);

    player.tool(FoldTool::Align);
    let (acts, _) = several_lines(&mut player);
    acts.into_iter().for_each(|act| player.act(act));
    if matches!(player.action(), Action::Aligning(_)) {
        lacking(&player, "the lines of a pair", top_row(&player), missing);
        lacking(&player, "the lines of a pair", &["fold-cancel"], missing);
    } else {
        missing.push(format!("the lines of a pair do not show: {:?}", player.hint_line()));
    }

    let mut player = boomerang_hinge(surveying(Origin::BlankSheet, size, device));
    player.push("fold-move");
    player.app.advance(0.0);
    let moves = numbered("move-choice", Move::ALL.len());
    lacking_in_the_list(&mut player, "the moves of a line", &names(&moves), missing);
    match squash_from_the_list(&mut player) {
        Ok(()) => {
            lacking(&player, "a squash that waits", top_row(&player), missing);
            lacking(&player, "a squash that waits", &LINE_ROW, missing);
        }
        Err(not) => missing.push(format!("the squash: {not}")),
    }

    let mut player = sky_king_hinge(surveying(Origin::BlankSheet, size, device));
    if let Err(not) = squash_from_the_list(&mut player) {
        missing.push(format!("the squash of the Sky King: {not}"));
        return;
    }
    lacking(&player, "the spines", top_row(&player), missing);
    lacking(&player, "the spines", &LINE_ROW, missing);
    let view = player.view();
    for (_, on_packet) in player.state().sight.spines.value().cloned().unwrap_or_default() {
        if !view.contains(player.at_place(on_packet)) {
            missing.push(format!("the spines: a dot lies outside the view at {on_packet:?}"));
        }
    }
}

/// [`left_out`] for each of `screens`, several at a time.
fn left_out_of_each(screens: &[(Vec2, Device)]) -> Vec<Vec<String>> {
    let found = Mutex::new(vec![Vec::new(); screens.len()]);
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |threads| threads.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(size, device)) = screens.get(at) else { break };
                    let missing = left_out(size, device);
                    found.lock().expect("no survey panics while it holds the list")[at] = missing;
                }
            });
        }
    });
    found.into_inner().expect("no survey panics while it holds the list")
}

/// Each smallest size with the device of its controls.
fn smallest_sizes() -> Vec<(Vec2, Device)> {
    let with = |smallest: Smallest, device| smallest.sizes.iter().map(move |&size| (size, device));
    with(FOR_A_FINGER, Device::Finger).chain(with(FOR_A_MOUSE, Device::Mouse)).collect()
}

/// The screens larger than `size` where the layout places the panels
/// another way, so that holding `size` does not say they show everything:
/// wider than high, with the sheet beside the view, and from 720 points
/// wide with the side panels.
fn other_forms(size: Vec2) -> Vec<Vec2> {
    let beside = (size.x <= size.y).then(|| Vec2::new(size.y + 4.0, size.y));
    let panels =
        (size.x < theme::NARROW_BELOW && size.y >= theme::SHORT_BELOW).then(|| Vec2::new(theme::NARROW_BELOW, size.y));
    beside.into_iter().chain(panels).collect()
}

/// At each smallest size, and where a larger screen places the panels
/// another way, the Fold and Shape steps show every control whole; so do
/// phones of today, upright and on their side.
#[test]
fn every_control_shows_at_each_smallest_size() {
    let phones = [(390.0, 844.0), (402.0, 874.0), (844.0, 390.0), (874.0, 402.0)];
    let screens: Vec<(Vec2, Device)> = smallest_sizes()
        .into_iter()
        .flat_map(|(size, device)| std::iter::once(size).chain(other_forms(size)).map(move |size| (size, device)))
        .chain(phones.map(|(width, height)| (Vec2::new(width, height), Device::Finger)))
        .collect();
    let found = left_out_of_each(&screens);
    for ((size, device), missing) in screens.iter().zip(found) {
        assert_eq!(missing, Vec::<String>::new(), "{size:?} with a {device:?}");
    }
}

/// The smallest sizes are no larger than they must be: with the limit
/// off, a screen 4 points lower than each, or 4 points narrower, leaves a
/// control out or cuts it. The narrowest size is 320 points wide by
/// choice, not by the fold screen; only its height is measured.
#[test]
fn a_size_4_points_smaller_leaves_a_control_out() {
    let screens: Vec<(Vec2, Device)> = smallest_sizes()
        .into_iter()
        .flat_map(|(size, device)| {
            let narrower = (size.x > 320.0).then(|| size - Vec2::X * 4.0);
            std::iter::once(size - Vec2::Y * 4.0).chain(narrower).map(move |size| (size, device))
        })
        .collect();
    let found = left_out_of_each(&screens);
    for ((size, device), missing) in screens.iter().zip(found) {
        assert!(!missing.is_empty(), "{size:?} with a {device:?} shows every control");
        assert!(!missing[0].starts_with("the survey stopped"), "{size:?} with a {device:?}: {}", missing[0]);
    }
}

/// The survey the smallest sizes come from: which screens of a grid show
/// every control of the Fold and Shape steps, with a finger and with a
/// mouse, with the limit off. `#` shows every control. Its staircase,
/// refined to 4 points, gives `ui::room`'s sizes (D111).
#[test]
#[ignore = "about 450 screens, minutes; run it with --ignored --nocapture when the screens change"]
fn survey() {
    let sides: Vec<f32> = (8..=22).map(|step| step as f32 * 40.0).collect();
    for device in [Device::Finger, Device::Mouse] {
        let screens: Vec<(Vec2, Device)> = sides
            .iter()
            .flat_map(|&height| sides.iter().map(move |&width| (Vec2::new(width, height), device)))
            .collect();
        let found = left_out_of_each(&screens);
        println!("{device:?}\n{:>5}{}", "", sides.iter().map(|width| format!("{width:>5}")).collect::<String>());
        for (row, height) in found.chunks(sides.len()).zip(&sides) {
            let marks: String = row.iter().map(|missing| if missing.is_empty() { "    #" } else { "    ." }).collect();
            println!("{height:>5}{marks}");
        }
    }
}

#[test]
fn a_line_that_waits_comes_back_as_it_was() {
    let aimed = || {
        let mut player = Player::phone(Origin::BlankSheet);
        player.app.core_mut().record_texts();
        crease_the_centre(&mut player);
        aim_the_corner_fold(&mut player);
        player
    };
    let mut player = aimed();
    assert!(player.app.is_visible("fold-commit"), "the line waits");
    comes_back_as_it_was(&mut player.app, [390.0, 844.0], [320.0, 568.0]);
}

#[test]
fn a_bend_line_in_the_shape_step_comes_back_as_it_was() {
    let bending = || {
        let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
        player.app.core_mut().record_texts();
        player.push("step-shape");
        player.app.advance(0.5);
        player.push("bend-add");
        player.app.advance(0.5);
        player.click_at(player.at(0.08, 0.0));
        player.click_at(player.at(0.0, 0.03));
        player
    };
    let mut player = bending();
    assert!(player.app.is_visible("bend-commit"), "the bend line waits");
    comes_back_as_it_was(&mut player.app, [1280.0, 800.0], [700.0, 360.0]);
}

/// The view turns with a drag beside the paper, as no gesture holds the
/// pointer: at the top left of the view, or under the free rows where
/// they reach that far left.
fn the_view_turns(player: &mut Player) -> bool {
    let before = player.app.camera();
    let corner = player.view().left_top() + egui::vec2(20.0, 20.0);
    let first = ["tool-point-to-point", "tool-menu"].into_iter().find_map(|name| player.app.control(name));
    let empty = match first {
        Some(button) if button.rect.expand(20.0).contains(corner) => egui::pos2(corner.x, button.rect.bottom() + 80.0),
        _ => corner,
    };
    player.drag(empty, empty + egui::vec2(60.0, 0.0));
    player.app.camera() != before
}

/// After the message the screens hold nothing of a press that went on
/// behind it: no drag, no line that waits, and the view turns again.
fn nothing_held(player: &mut Player, what: &str) {
    assert_eq!(*player.action(), Action::default(), "{what}");
    assert!(!player.can_press("fold-commit"), "{what}: no line waits");
    assert!(the_view_turns(player), "{what}: the view turns again");
    assert_eq!(*player.action(), Action::default(), "{what}: and the turn chooses nothing");
}

/// A drag whose button comes up behind the message ends as a lost pointer
/// ends it: it chooses no line (D111).
#[test]
fn a_drag_let_go_behind_the_message_chooses_no_line() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    player.tool(FoldTool::EdgeToEdge);
    let (from, to) = (player.between((HALF, H), (0.0, H)), player.between((HALF, 0.0), (HALF, 0.1)));
    player.down(from);
    player.to(from + (to - from) / 2.0);
    player.to(to);
    assert!(matches!(player.action(), Action::Line(Gesture::Dragging { .. })), "{:?}", player.action());
    player.app.resize(700.0, 360.0);
    player.up(to);
    player.app.resize(1280.0, 800.0);
    nothing_held(&mut player, "let go behind the message");
}

/// A press that begins behind the message reaches no screen, whether it
/// ends there or after the window grew back.
#[test]
fn a_press_behind_the_message_reaches_no_screen() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.tool(FoldTool::PointToPoint);
    let (corner, middle) = (player.at(0.0, H), player.at(HALF, H));
    let program = player.program().clone();
    for ends_behind in [true, false] {
        player.app.resize(700.0, 360.0);
        player.down(corner);
        player.to(middle);
        if ends_behind {
            player.up(middle);
        }
        player.app.resize(1280.0, 800.0);
        player.to(corner);
        player.to(middle);
        player.up(middle);
        assert_eq!(*player.program(), program, "nothing folds");
        nothing_held(&mut player, &format!("a press that ends behind the message: {ends_behind}"));
    }
}

/// A phone turned on its side while a finger drags a point, and back: the
/// system takes the touch away behind the message, or the finger is still
/// down when the screens come back and lifts there.
#[test]
fn a_phone_turned_with_a_finger_down_folds_nothing() {
    for taken_away in [true, false] {
        let mut player = Player::phone(Origin::BlankSheet);
        player.tool(FoldTool::PointToPoint);
        let (corner, middle) = (player.at(0.0, H), player.at(HALF, H));
        player.down(corner);
        player.to(corner + (middle - corner) / 2.0);
        assert!(matches!(player.action(), Action::Line(Gesture::Dragging { .. })), "{:?}", player.action());
        // An iPhone 17 on its side, inside its notch and home bar.
        player.app.resize(756.0, 381.0);
        assert!(player.app.core().too_small().is_some());
        if taken_away {
            player.app.finger_cancelled(0, middle);
        }
        player.app.resize(390.0, 844.0);
        if !taken_away {
            player.to(middle);
            player.up(middle);
        }
        nothing_held(&mut player, &format!("the touch taken away: {taken_away}"));
    }
}

/// The smallest sizes of D111 at which the list "What the line does" still
/// scrolls, with the number of its names that show whole there. Under the
/// two rows of tools, the view is lower than the title and five entries of
/// one line each, which a finger needs 44 points high and a mouse 32: the
/// rest is reached by the scroll, whose bar shows.
const MOVES_SCROLL: [(Device, [f32; 2], usize); 8] = [
    (Device::Finger, [828.0, 388.0], 2),
    (Device::Finger, [788.0, 448.0], 3),
    (Device::Finger, [596.0, 500.0], 4),
    (Device::Finger, [468.0, 572.0], 4),
    (Device::Mouse, [828.0, 300.0], 2),
    (Device::Mouse, [788.0, 348.0], 3),
    (Device::Mouse, [596.0, 388.0], 4),
    (Device::Mouse, [476.0, 436.0], 4),
];

/// The list "What the line does" at every smallest size of D111, for a
/// finger and for a mouse. Where its five names fit under its title, all
/// five show whole without a scroll; where they do not ([`MOVES_SCROLL`]),
/// as many as the height allows, and the rest scroll. Where the view is
/// too low for the entries with their second lines, each is one line, and
/// the hint line under the view says the second line of the move the line
/// makes. No smallest size grows for it.
#[test]
fn the_moves_show_whole_where_they_fit() {
    let note = crate::fold_stage::text::move_note(Move::Fold, Kind::Valley);
    let mut wrong = Vec::new();
    for (smallest, device) in [(FOR_A_FINGER, Device::Finger), (FOR_A_MOUSE, Device::Mouse)] {
        for &size in smallest.sizes {
            let mut player = boomerang_hinge(surveying(Origin::BlankSheet, size, device));
            player.push("fold-move");
            player.app.advance(0.0);
            let whole_names = (0..Move::ALL.len()).filter(|at| whole(&player, &format!("move-choice-{at}"))).count();
            let scrolls = !player.app.core().controls().scrolls().is_empty();
            let expected = MOVES_SCROLL.iter().find(|(its, at, _)| *its == device && Vec2::from(*at) == size);
            let (should_scroll, should_show) =
                expected.map_or((false, Move::ALL.len()), |&(_, _, shown)| (true, shown));
            if (scrolls, whole_names) != (should_scroll, should_show) {
                wrong.push(format!("{device:?} {size:?}: {whole_names} names whole, scrolls {scrolls}"));
            }
            let view = player.view();
            let in_list = player.app.texts().iter().any(|text| text.text == note && view.contains(text.pos));
            let in_hint = player.app.texts().iter().any(|text| text.text == note && text.pos.y > view.bottom());
            if in_list == in_hint {
                wrong
                    .push(format!("{device:?} {size:?}: the second line in the list {in_list}, in the hint {in_hint}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
