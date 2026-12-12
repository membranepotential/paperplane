//! The gallery driven through the headless runner: the grid, the page of a
//! plane, its two actions, the keyboard, a plane that does not fold, the
//! snapshots, and the contact sheets for checking presets by eye.

use std::path::{Path, PathBuf};

use egui::{Key, Rect};
use paper_fold::Preset;
use paper_render::RgbaImage;

use super::*;
use crate::core::Core;
use crate::golden;
use crate::headless::Headless;
use crate::plane::tests::broken_program;
use crate::state::{App, Step};
use crate::ui::room::{FOR_A_FINGER, FOR_A_MOUSE};
use crate::ui::{text as shell_text, theme};

const DESKTOP: [f32; 2] = [1280.0, 800.0];
const PHONE: [f32; 2] = [390.0, 844.0];
const DART: Origin = Origin::Preset(Preset::ClassicDart);
const SUZANNE: Origin = Origin::Preset(Preset::Suzanne);
const SNAPSHOTS: &str = "src/gallery/snapshots";

fn desktop() -> Headless {
    Headless::start(DESKTOP[0], DESKTOP[1])
}

fn phone() -> Headless {
    Headless::start(PHONE[0], PHONE[1]).scale(2.0).touch(true)
}

fn state(app: &Headless) -> &GalleryState {
    &app.core().app().gallery
}

fn detail(app: &Headless) -> Detail {
    match &state(app).page {
        Page::Detail(detail) => *detail,
        Page::Grid { .. } => panic!("the page of a plane is open, not the grid"),
    }
}

/// The gallery plane whose page is open.
fn opened(app: &Headless) -> Origin {
    match detail(app).item {
        Item::Gallery(origin) => origin,
        Item::Shelf(id) => panic!("the page of the saved plane {id} is open"),
    }
}

fn focus(app: &Headless) -> Option<Origin> {
    match &state(app).page {
        Page::Grid { focus } => focus.card().map(|item| match item {
            Item::Gallery(origin) => origin,
            Item::Shelf(id) => panic!("the saved plane {id} has the focus"),
        }),
        Page::Detail(_) => panic!("the grid is open, not the page of a plane"),
    }
}

fn card(origin: Origin) -> String {
    format!("plane-{}", origin.id())
}

/// The cards of the grid in the order they are drawn.
fn cards_in_order(app: &Headless) -> Vec<Origin> {
    let controls = app.core().controls();
    controls.iter().filter_map(|(id, _)| Origin::all().find(|origin| card(*origin) == id.as_str())).collect()
}

/// The gallery with the presets, but the dart's program broken at step 2.
fn gallery_with_a_broken_dart() -> Headless {
    let planes = Origin::all()
        .map(|origin| {
            let mut plane = Plane::new(origin);
            if origin == DART {
                plane.set_program(broken_program());
            }
            Entry::new(Item::Gallery(origin), shell_text::origin_name(origin).to_owned(), plane)
        })
        .collect();
    let mut app = App::start();
    app.gallery = GalleryState::with_planes(planes);
    Headless::with_core(Core::new(app), DESKTOP[0], DESKTOP[1])
}

/// Tucks and reverse folds fold paper, as in the step list: a saved Zip
/// Dart has six folds, two tucks, two reverse folds and two creases
/// (review R8).
#[test]
fn a_tuck_and_a_reverse_fold_count_as_folds() {
    let program = paper_fold::parse_program(include_str!("../../../paper-fold/tests/corpus/zip_dart.ron"))
        .expect("the Zip Dart reads");
    let mut plane = Plane::new(Origin::BlankSheet);
    plane.set_program(program);
    let entry = Entry::new(Item::Gallery(Origin::BlankSheet), "Zip Dart".to_owned(), plane);
    assert_eq!(entry.step_counts(), (10, 2));
}

#[test]
fn every_plane_has_a_card_with_its_name_kind_and_facts_in_its_group() {
    let mut app = desktop();
    let grid = app.core().layout().expect("a frame ran").content;
    for origin in Origin::all() {
        // A group may hold more cards than the window shows at once.
        if !app.is_visible(&card(origin)) {
            app.scroll(grid.center(), -4000.0);
        }
        assert!(app.is_visible(&card(origin)), "{} has a card", origin.id());
        assert!(app.shows_text(shell_text::origin_name(origin)), "{} shows its name", origin.id());
        app.scroll(grid.center(), 4000.0);
    }
    let entry = Entry::of_origin(SUZANNE);
    let (folds, _) = entry.step_counts();
    let facts = text::card_facts(Some("Glider"), folds, entry.plane.program().paper.mass());
    assert!(app.shows_text(&facts), "the kind and two facts: {facts}");
    for heading in [text::kind_heading(paper_fold::PlaneKind::Dart), text::kind_heading(paper_fold::PlaneKind::Glider)]
    {
        assert!(app.shows_text(heading), "the quiet heading {heading}");
    }
    let darts = app.control(&card(DART)).expect("listed").rect;
    let suzanne = app.control(&card(SUZANNE)).expect("listed").rect;
    assert!(suzanne.top() > darts.bottom(), "gliders follow the darts");
    assert_eq!(cards_in_order(&app).first(), Some(&Origin::BlankSheet), "a player's own plane starts first");
    assert!(app.shows_text(text::START_FRESH));

    let mut app = phone();
    assert!(app.is_visible(&card(Origin::BlankSheet)), "the blank sheet shows on a phone without scrolling");
    let first = app.control(&card(DART)).expect("listed").rect;
    let second = app.control(&card(Origin::Preset(Preset::HeavyNosed))).expect("listed").rect;
    assert!((first.top() - second.top()).abs() < 1.0, "two cards to a row on a phone");
    assert!(first.height() >= 44.0 && first.width() > 150.0, "cards are touch targets: {first:?}");
    let last = card(*cards_in_order(&app).last().expect("cards show"));
    let unseen = Origin::all().find(|origin| !app.is_visible(&card(*origin))).expect("the phone's page scrolls");
    app.scroll(first.center(), -4000.0);
    assert!(app.is_visible(&card(unseen)) && app.is_visible(&last), "and the last card comes into view");
}

/// A group once had to fit the window: with six gliders the blank sheet,
/// then the last card, lay below a desktop window.
#[test]
fn a_group_with_more_cards_than_a_row_holds_goes_on_in_the_next_row() {
    const BLANK: Item = Item::Gallery(Origin::BlankSheet);
    let planes: Vec<Entry> = Origin::all().map(Entry::of_origin).collect();
    let gliders: Vec<&Entry> = planes.iter().filter(|entry| entry.item != BLANK).collect();
    let blank: Vec<&Entry> = planes.iter().filter(|entry| entry.item == BLANK).collect();
    assert!(gliders.len() >= 7, "enough planes to wrap twice");
    let rows = grid::rows(&[("Start", blank), ("Many", gliders.clone())], 3);
    let lengths: Vec<usize> = rows.iter().map(Vec::len).collect();
    let mut expected = vec![1];
    expected.extend(gliders.chunks(3).map(<[&Entry]>::len));
    assert_eq!(lengths, expected, "the long group does not fit beside the first and wraps by itself");
    let headings: Vec<&str> = rows.iter().flatten().filter_map(|(heading, _)| *heading).collect();
    assert_eq!(headings, ["Start", "Many"], "one heading per group, on its first card");
    let drawn: Vec<Item> = rows.iter().flatten().map(|(_, entry)| entry.item).collect();
    assert_eq!(drawn.len(), planes.len(), "every plane has its card");

    // Short groups share a row; the grid of the presets begins with the blank sheet.
    let groups = grid::groups(&planes.iter().collect::<Vec<_>>());
    assert_eq!(groups[0].1.iter().map(|entry| entry.item).collect::<Vec<_>>(), [BLANK]);
    let rows = grid::rows(&groups, 6);
    assert_eq!(rows[0].first().map(|(_, entry)| entry.item), Some(BLANK));
    assert!(rows[0].len() > 1, "the darts stand beside the blank sheet where a row holds both");
}

#[test]
fn a_card_opens_the_page_of_its_plane_and_back_returns_to_the_grid() {
    let mut app = desktop();
    app.click(&card(SUZANNE)).expect("listed");
    assert_eq!(app.step(), None, "the page of a plane is part of the gallery");
    assert_eq!(opened(&app), SUZANNE);
    for control in ["gallery-view", "gallery-fold", "gallery-throw", "gallery-view-front"] {
        assert!(app.is_visible(control), "{control} on the page");
    }
    assert!(app.shows_text("John Collins"), "the designer, from the research notes");
    assert!(app.shows_text("https://makezine.com/projects/worlds-best-paper-airplane/"), "the source's address");
    assert!(app.shows_text(text::UNCERTAIN));
    app.click("gallery-back").expect("the page has a way back");
    assert_eq!(focus(&app), Some(SUZANNE), "back on the grid, at the plane just seen");
}

#[test]
fn a_drag_turns_the_large_picture_and_a_fixed_view_sets_it() {
    let mut app = desktop();
    app.click(&card(DART)).expect("listed");
    let view = app.control("gallery-view").expect("on the page").rect;
    app.drag(view.center(), view.center() + egui::vec2(120.0, 40.0));
    assert_ne!(detail(&app).turn, ViewOffset::default(), "a drag turns the picture");

    for look in Look::FIXED {
        app.click(&format!("gallery-view-{}", look.test_name())).expect("a button per fixed view");
        assert_eq!((detail(&app).look, detail(&app).turn), (look, ViewOffset::default()), "{look:?}");
    }

    let mut app = phone();
    app.tap(&card(DART)).expect("listed");
    let view = app.control("gallery-view").expect("on the page").rect;
    app.touch_drag(view.center(), view.center() + egui::vec2(0.0, -150.0));
    assert_ne!(detail(&app).turn, ViewOffset::default(), "a finger turns the picture");
    assert_eq!(app.control("gallery-view").expect("still there").rect, view, "and does not scroll the page");
}

/// The page of the dart in a window of `size` points.
fn page_at(size: [f32; 2], touch: bool) -> Headless {
    let mut app = Headless::start(size[0], size[1]).touch(touch);
    // In a low window the dart's card lies below the first row.
    let middle = egui::pos2(size[0] / 2.0, size[1] / 2.0);
    for _ in 0..8 {
        if app.is_visible(&card(DART)) {
            break;
        }
        app.scroll(middle, -120.0);
    }
    if touch {
        app.tap(&card(DART)).expect("listed");
    } else {
        app.click(&card(DART)).expect("listed");
    }
    app.advance(0.2);
    app
}

/// Phones, windows, and each smallest size of D111 with its pointer.
fn page_sizes() -> Vec<([f32; 2], bool)> {
    let phones_and_windows =
        [([844.0, 390.0], true), ([390.0, 844.0], true), ([1280.0, 800.0], false), ([1000.0, 600.0], false)];
    let smallest = |sizes: &'static [egui::Vec2], touch| sizes.iter().map(move |size| ([size.x, size.y], touch));
    phones_and_windows
        .into_iter()
        .chain(smallest(FOR_A_FINGER.sizes, true))
        .chain(smallest(FOR_A_MOUSE.sizes, false))
        .collect()
}

/// On a phone held sideways the turnable picture once filled the page's
/// left part, and the fixed views lay below it where no finger got to.
#[test]
fn the_picture_and_its_fixed_views_show_without_scrolling_at_every_size() {
    for (size, touch) in page_sizes() {
        page_shows_whole(size, touch);
    }
}

/// The picture of a plane's page and its fixed views show whole at `size`.
fn page_shows_whole(size: [f32; 2], touch: bool) {
    let app = page_at(size, touch);
    let page = app.core().layout().expect("a frame ran").content;
    let view = app.control("gallery-view").unwrap_or_else(|| panic!("{size:?}: the picture shows")).rect;
    assert!(page.contains_rect(view), "{size:?}: the picture {view:?} is on the page {page:?}");
    assert!(view.height() >= 120.0 && view.width() >= 160.0, "{size:?}: a picture to look at: {view:?}");
    // A picture as wide as the page leaves paper below it to scroll the
    // page by; beside a picture, the column of the page scrolls.
    let as_wide = view.width() > 0.9 * page.width();
    assert!(!as_wide || view.height() <= 0.72 * page.height(), "{size:?}: paper to scroll by is left: {view:?}");
    assert!(app.is_visible("gallery-back"), "{size:?}: the way back shows");
    let mut cells = Vec::new();
    for look in Look::FIXED {
        let name = format!("gallery-view-{}", look.test_name());
        let cell = app.control(&name).unwrap_or_else(|| panic!("{size:?}: {name} shows without scrolling")).rect;
        assert!(page.expand(0.5).contains_rect(cell), "{size:?}: {name} at {cell:?} is on the page");
        assert!(!cell.intersects(view.shrink(0.5)), "{size:?}: {name} lies beside the picture");
        assert!(cell.top() >= view.bottom() - 0.5, "{size:?}: {name} stands below the picture");
        // A finger's target is 44 points each way (D18); a mouse's is a
        // control's height, and as wide.
        let least = if touch { 44.0 } else { 24.0 };
        assert!(cell.height() >= least && cell.width() >= least, "{size:?}: {name} is a target: {cell:?}");
        cells.push(cell);
    }
    for pair in cells.windows(2) {
        assert!(pair[0].right() <= pair[1].left() + 0.5, "{size:?}: the views stand side by side");
    }
}

/// One owner per place: a finger on the picture turns it and never scrolls
/// the page; a finger beside it scrolls the page and never turns it.
#[test]
fn a_finger_on_the_picture_turns_it_and_a_finger_beside_it_scrolls_the_page() {
    for (size, touch) in page_sizes().into_iter().filter(|(_, touch)| *touch) {
        let mut app = page_at(size, touch);
        let view = app.control("gallery-view").expect("on the page").rect;
        let above = app.control("gallery-view-above").expect("on the page").rect;
        app.touch_drag(view.center() + egui::vec2(0.0, 40.0), view.center() - egui::vec2(0.0, 40.0));
        app.advance(0.2);
        assert_ne!(detail(&app).turn, ViewOffset::default(), "{size:?}: a finger turns the picture");
        assert_eq!(app.control("gallery-view").expect("still there").rect, view, "{size:?}: and scrolls nothing");
        assert_eq!(app.control("gallery-view-above").expect("still there").rect, above, "{size:?}");

        // A finger that moves on a button does not press it: it scrolls
        // the column the button is in. On a low page the actions lie below
        // the views, and a view's button is the one in sight.
        let turn = detail(&app).turn;
        let button = if app.is_visible("gallery-fold") { "gallery-fold" } else { "gallery-view-above" };
        let fold = app.control(button).unwrap_or_else(|| panic!("{size:?}: {button} shows")).rect;
        app.touch_drag(fold.center(), fold.center() - egui::vec2(0.0, 60.0));
        app.advance(0.2);
        assert_eq!(detail(&app).turn, turn, "{size:?}: a finger beside the picture does not turn it");
        let moved = app.control(button).map(|control| control.rect);
        assert_ne!(moved, Some(fold), "{size:?}: it scrolls the page");
    }
}

/// The wheel over the picture once zoomed it and, in a low window, scrolled
/// the page as well; in a narrow window it only scrolled.
#[test]
fn the_wheel_over_the_picture_zooms_it_and_scrolls_nothing() {
    for size in [[1280.0, 800.0], [1000.0, 600.0], [FOR_A_FINGER.lowest().x, FOR_A_FINGER.lowest().y], [600.0, 700.0]] {
        let mut app = page_at(size, false);
        let view = app.control("gallery-view").expect("on the page").rect;
        let fold = app.control("gallery-fold").unwrap_or_else(|| panic!("{size:?}: the actions show")).rect;
        app.scroll(view.center(), -120.0);
        assert_ne!(detail(&app).turn, ViewOffset::default(), "{size:?}: the wheel zooms the picture");
        assert_eq!(app.control("gallery-view").expect("still there").rect, view, "{size:?}: and scrolls nothing");
        assert_eq!(app.control("gallery-fold").map(|control| control.rect), Some(fold), "{size:?}");

        let turn = detail(&app).turn;
        app.scroll(fold.center(), -120.0);
        assert_eq!(detail(&app).turn, turn, "{size:?}: beside the picture the wheel zooms nothing");
        assert_ne!(app.control("gallery-fold").map(|control| control.rect), Some(fold), "{size:?}: it scrolls");
    }
}

/// Each fixed view looks from where its name says, at the plane, and
/// frames it whole.
#[test]
fn the_fixed_views_look_from_where_they_say() {
    let entry = Entry::of_origin(DART);
    let eye = |look| {
        let camera = look_scene(&entry, look, 1.2).camera;
        (camera.eye - camera.target).normalize()
    };
    assert!(eye(Look::Shaped(Viewpoint::Above)).y > 0.99);
    assert!(eye(Look::Shaped(Viewpoint::Side)).z > 0.99, "from the right wing's side");
    assert!(eye(Look::Shaped(Viewpoint::Front)).x > 0.99, "facing the nose, which points along +x");
    assert!(eye(Look::Shaped(Viewpoint::Behind)).x < -0.99);
    for look in Look::FIXED {
        let scene = look_scene(&entry, look, 1.2);
        let paper = scene.paper.as_ref().expect("the dart shows");
        for corner in corners(paper) {
            let ndc = scene.camera.to_ndc_in(corner, paper_render::ViewRect::FULL, 1.2).expect("in front");
            assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0, "{look:?} cuts off a corner at {ndc}");
        }
    }
}

/// With the keyboard focus on another control of the page, the arrow keys
/// move the focus, as egui does, and leave the step alone. With the focus
/// on a step button they walk the steps and the focus stays.
#[test]
fn the_arrow_keys_walk_the_steps_only_where_the_focus_allows() {
    let mut app = desktop();
    app.click(&card(SUZANNE)).expect("listed");
    let focused = |app: &Headless| app.core().egui_ctx().memory(|memory| memory.focused());
    app.key(Key::Tab);
    let first = focused(&app).expect("Tab focuses a control of the page");
    app.key(Key::ArrowRight);
    assert_eq!(detail(&app).step, 0, "the arrow key moved the focus, not the step");
    assert_ne!(focused(&app), Some(first), "egui moved the focus");

    let side = app.control("gallery-fold").expect("on the page").rect;
    app.scroll(side.center(), -2000.0);
    app.click("gallery-step-next").expect("enabled");
    app.key(Key::ArrowRight);
    assert_eq!(detail(&app).step, 2, "after a step button, the right arrow walks on");
}

#[test]
fn the_fold_steps_walk_forward_and_back_one_at_a_time() {
    let mut app = desktop();
    app.click(&card(SUZANNE)).expect("listed");
    // The walk sits low in the right column.
    let side = app.control("gallery-fold").expect("on the page").rect;
    app.scroll(side.center(), -2000.0);
    let plane = Plane::new(SUZANNE);
    let total = plane.program().steps.len();
    assert!(app.shows_text(&text::step_caption(0, total, None)), "the walk starts at the unfolded sheet");
    let mut shown = vec![detail(&app).step];
    while app.control("gallery-step-next").expect("on the page").enabled {
        app.click("gallery-step-next").expect("enabled");
        let step = detail(&app).step;
        shown.push(step);
        let caption = text::step_caption(step, total, plane.program().steps.get(step - 1));
        assert!(app.shows_text(&caption), "the step's kind in words: {caption}");
    }
    assert_eq!(shown, (0..=total).collect::<Vec<_>>(), "every step once, in order");
    app.click("gallery-step-previous").expect("enabled at the end");
    app.click("gallery-step-previous").expect("enabled");
    assert_eq!(detail(&app).step, total - 2);
    app.key(Key::ArrowRight);
    assert_eq!(detail(&app).step, total - 1, "the right arrow key walks forward");
    app.key(Key::ArrowLeft);
    assert_eq!(detail(&app).step, total - 2, "the left one back");
}

#[test]
fn fold_it_opens_the_fold_step_and_throw_it_the_throw_step_with_this_plane() {
    let mut app = desktop();
    app.click(&card(SUZANNE)).expect("listed");
    app.click("gallery-throw").expect("Suzanne flies");
    assert_eq!(app.step(), Some(Step::Throw));
    let thrown = app.core().app().thrown_plane().expect("the throw stage is open");
    let suzanne = Plane::new(SUZANNE);
    let expected = suzanne.flight_ready().expect("flies").geometry();
    assert_eq!(thrown.geometry(), expected, "the plane of the page is thrown");
    assert_eq!(app.core().app().plane.source().unchanged_origin(), Some(SUZANNE));

    let nakamura = Origin::Preset(Preset::NakamuraLock);
    let mut app = desktop();
    app.click(&card(nakamura)).expect("listed");
    app.click("gallery-fold").expect("on the page");
    assert_eq!(app.step(), Some(Step::Fold));
    assert_eq!(app.core().app().plane.source().unchanged_origin(), Some(nakamura));
}

#[test]
fn the_keyboard_moves_between_cards_and_opens_one() {
    let mut app = desktop();
    app.key(Key::ArrowRight);
    let first = cards_in_order(&app).first().copied();
    assert_eq!(focus(&app), first, "the first arrow key stands on the first card");
    app.key(Key::ArrowRight);
    let second = focus(&app).expect("on a card");
    assert_ne!(Some(second), first);
    app.key(Key::ArrowDown);
    let below = focus(&app).expect("on a card");
    let rect = |origin: Origin| app.control(&card(origin)).expect("listed").rect;
    assert!(rect(below).top() > rect(second).bottom(), "down goes to the row below");
    assert!((rect(below).center().x - rect(second).center().x).abs() < rect(second).width(), "the nearest card");
    app.key(Key::ArrowUp);
    assert_eq!(focus(&app), Some(second), "and up comes back");
    app.key(Key::Enter);
    assert_eq!(opened(&app), second, "Enter opens the card");
    app.key(Key::Escape);
    assert_eq!(focus(&app), Some(second), "Escape goes back to it");
}

/// What has the keyboard focus.
fn focused(app: &Headless) -> Option<egui::Id> {
    app.core().egui_ctx().memory(|memory| memory.focused())
}

/// The card the arrow keys stood on once took the keyboard focus back in
/// every frame, so after an arrow key or Back the tab key was stuck there.
#[test]
fn the_tab_key_leaves_the_card_the_arrow_keys_stand_on_and_reaches_every_control() {
    let mut app = desktop();
    app.click(&card(SUZANNE)).expect("listed");
    app.click("gallery-back").expect("the page has a way back");
    app.advance(0.1);
    let on_card = focused(&app);
    assert!(on_card.is_some(), "back in the grid, the card just seen has the keyboard focus");

    app.key(Key::Tab);
    let next = focused(&app);
    assert!(next.is_some() && next != on_card, "the tab key moves the focus on");
    app.advance(0.3);
    assert_eq!(focused(&app), next, "and the card does not take it back");
    let after = focus(&app).expect("on a card");
    assert_ne!(after, SUZANNE, "the arrow keys go on from the card the tab key reached");
    app.key(Key::ArrowLeft);
    assert_eq!(focus(&app), Some(SUZANNE), "one card back");

    // Round the whole window: every card, the three steps, the menu, "Open a file",
    // and nothing that shows no focus ring, such as the paper behind them.
    let mut reached = std::collections::HashSet::new();
    for _ in 0..3 * Origin::all().count() {
        app.key(Key::Tab);
        reached.extend(focused(&app));
    }
    assert_eq!(reached.len(), Origin::all().count() + 5, "the tab key stops on every control and nowhere else");

    // The same after an arrow key.
    let mut app = desktop();
    app.key(Key::ArrowRight);
    let on_card = focused(&app);
    assert!(on_card.is_some(), "an arrow key puts the focus on a card");
    app.key(Key::Tab);
    app.advance(0.3);
    assert!(focused(&app).is_some() && focused(&app) != on_card, "the tab key moves on from it");
}

/// With the focus on a control of the top bar, Enter is that control's:
/// Enter on the menu's button once opened the page of a card as well.
#[test]
fn enter_belongs_to_the_control_that_has_the_focus() {
    let mut app = desktop();
    app.key(Key::ArrowRight);
    let first = focus(&app).expect("the first arrow key stands on the first card");
    let last = cards_in_order(&app).last().copied();
    // The tab key walks the top bar first: the three steps, then the menu.
    for _ in 0..3 * Origin::all().count() {
        app.key(Key::Tab);
        if focus(&app) == last {
            break;
        }
    }
    assert_eq!(focus(&app), last, "the tab key reached the last card");
    for _ in 0..4 {
        app.key(Key::Tab);
    }
    assert!(focused(&app).is_some(), "the focus is on the menu's button");
    app.key(Key::Enter);
    assert!(app.is_visible("menu-about"), "Enter opens the menu");
    assert!(matches!(state(&app).page, Page::Grid { .. }), "and no page behind it");
    assert_ne!(last, Some(first));
}

fn open_about(app: &mut Headless) {
    app.click("app-menu").expect("the top bar has the menu");
    app.click("menu-about").expect("the menu offers About");
    assert!(app.is_visible("about-close"), "the About panel is open");
}

/// On a plane's page Escape once closed About and went back to the grid as
/// well, and with the menu open it left the page and the menu stayed.
#[test]
fn escape_closes_a_panel_of_the_shell_before_it_leaves_the_page() {
    let mut app = desktop();
    app.click(&card(SUZANNE)).expect("listed");
    open_about(&mut app);
    app.key(Key::ArrowRight);
    assert_eq!(detail(&app).step, 0, "the arrow keys do not walk the steps behind the panel");
    app.key(Key::Escape);
    assert!(!app.is_visible("about-close"), "Escape closes the About panel");
    assert_eq!(opened(&app), SUZANNE, "and the page stays");

    app.click("app-menu").expect("the top bar has the menu");
    assert!(app.is_visible("menu-about"));
    app.key(Key::Escape);
    assert!(!app.is_visible("menu-about"), "Escape closes the menu");
    assert_eq!(opened(&app), SUZANNE, "and the page stays");

    app.key(Key::Escape);
    assert_eq!(focus(&app), Some(SUZANNE), "with nothing above the page, Escape goes back to the grid");
}

/// In the grid with About or the menu open, the arrow keys and Enter once
/// opened a page behind it.
#[test]
fn the_grid_behind_a_panel_of_the_shell_takes_no_keys_and_no_click() {
    let mut app = desktop();
    open_about(&mut app);
    app.key(Key::ArrowRight);
    app.key(Key::Enter);
    app.advance(0.1);
    assert_eq!(focus(&app), None, "no card took the focus behind the panel");
    assert!(app.is_visible("about-close"), "the panel is still open");
    app.key(Key::Escape);

    app.click("app-menu").expect("the top bar has the menu");
    app.key(Key::ArrowRight);
    assert_eq!(focus(&app), None, "nor behind the menu");
    app.click(&card(DART)).expect("listed");
    assert!(!app.is_visible("menu-about"), "a click on a card behind the menu closes the menu");
    assert_eq!(focus(&app), None, "and opens no page");
    app.click(&card(DART)).expect("listed");
    assert_eq!(opened(&app), DART, "the next click is the grid's");
}

#[test]
fn a_plane_that_does_not_fold_has_a_card_that_says_why() {
    let mut app = gallery_with_a_broken_dart();
    let broken = Plane::new(DART);
    let mut broken = broken;
    broken.set_program(broken_program());
    let error = broken.flight_ready().expect_err("broken");
    assert!(app.is_visible(&card(DART)), "the card stays in the grid");
    assert!(app.shows_text(&text::card_problem(Some("Dart"), text::Problem::Fold)));
    assert!(app.shows_text(&shell_text::throw_blocked(error, shell_text::position_number)), "the reason in words");

    app.click(&card(DART)).expect("a broken plane opens too");
    let throw = app.control("gallery-throw").expect("on the page");
    assert!(!throw.enabled, "a plane that does not fold cannot be thrown");
    assert!(app.shows_text(text::SHOWS_FLAT));
    app.click("gallery-fold").expect("it can be folded, to repair it");
    assert_eq!(app.step(), Some(Step::Fold));
}

/// The notes on each preset come from its file's head comment and the
/// research notes. If the fold side changes a source, this fails and
/// points at the text to update.
#[test]
fn every_preset_has_notes_whose_addresses_stand_in_its_file() {
    let presets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../paper-fold/presets");
    for preset in Preset::ALL {
        let about = text::about(preset).unwrap_or_else(|| panic!("{} has no notes in gallery/text.rs", preset.id()));
        let file = std::fs::read_to_string(presets.join(format!("{}.ron", preset.id()))).expect("the preset's file");
        for source in about.sources {
            assert!(file.contains(source.address), "{}: {} is not in the file", preset.id(), source.address);
        }
    }
}

#[test]
fn snapshots_of_the_grid_and_a_plane() {
    golden::check(SNAPSHOTS, "grid-desktop", &mut desktop());
    let mut app = phone();
    golden::check(SNAPSHOTS, "grid-phone", &mut app);
    app.tap(&card(DART)).expect("listed");
    golden::check(SNAPSHOTS, "plane-phone", &mut app);
    let mut app = desktop();
    app.click(&card(SUZANNE)).expect("listed");
    golden::check(SNAPSHOTS, "plane-desktop", &mut app);
    app.click("gallery-view-front").expect("a fixed view");
    golden::check(SNAPSHOTS, "plane-front-desktop", &mut app);
    let mut app = gallery_with_a_broken_dart();
    golden::check(SNAPSHOTS, "grid-broken-dart", &mut app);
}

/// Pictures for a person to look at, if `PAPERPLANE_GALLERY_PICTURES`
/// names a folder: the grid and a plane's page on a desktop and a phone,
/// the walk at two steps, and the four fixed views.
#[test]
fn pictures_to_look_at() {
    let Some(folder) = std::env::var_os("PAPERPLANE_GALLERY_PICTURES").map(PathBuf::from) else { return };
    let save = |app: &mut Headless, name: &str| {
        let picture = app.snapshot().expect("a graphics adapter");
        picture.save_png(&folder.join(format!("{name}.png"))).expect("the folder is writable");
    };
    let mut app = desktop();
    save(&mut app, "grid-desktop");
    app.click(&card(SUZANNE)).expect("listed");
    save(&mut app, "plane-desktop");
    for look in Look::FIXED {
        app.click(&format!("gallery-view-{}", look.test_name())).expect("a fixed view");
        save(&mut app, &format!("plane-desktop-{}", look.test_name()));
    }
    let side = app.control("gallery-fold").expect("on the page").rect;
    app.scroll(side.center(), -2000.0);
    for steps in [3, 6] {
        while detail(&app).step < steps {
            app.click("gallery-step-next").expect("more steps");
        }
        save(&mut app, &format!("plane-desktop-step-{steps}"));
    }
    let mut app = phone();
    save(&mut app, "grid-phone");
    app.tap(&card(DART)).expect("listed");
    save(&mut app, "plane-phone");
    let fold = app.control("gallery-fold").expect("on the page").rect;
    app.touch_drag(fold.center(), fold.center() - egui::vec2(0.0, 600.0));
    save(&mut app, "plane-phone-scrolled");
    for (size, touch) in page_sizes() {
        let mut app = page_at(size, touch);
        app.set_scale(if touch { 2.0 } else { 1.0 });
        save(&mut app, &format!("plane-page-{}x{}", size[0], size[1]));
    }
}

/// The contact sheets: for each preset one PNG with the four fixed views of
/// the shaped plane and the flat packet side by side, each labelled with
/// the name of its view button, under the plane's name. Run it with
///
/// ```text
/// PAPERPLANE_CONTACT_SHEETS=<folder> cargo test -p paper-app --lib contact_sheets -- --ignored
/// ```
#[test]
#[ignore = "writes pictures for a person; needs a graphics adapter and PAPERPLANE_CONTACT_SHEETS"]
fn contact_sheets() {
    let folder =
        PathBuf::from(std::env::var_os("PAPERPLANE_CONTACT_SHEETS").expect("PAPERPLANE_CONTACT_SHEETS names a folder"));
    for preset in Preset::ALL {
        let origin = Origin::Preset(preset);
        let mut app = Headless::start(1100.0, 800.0).scale(1.5);
        app.click(&card(origin)).expect("listed");
        let header = app.control("gallery-back").expect("on the page").rect;
        let header = Rect::from_min_max(egui::pos2(0.0, header.top() - 4.0), egui::pos2(1100.0, header.bottom() + 4.0));
        let mut tiles = Vec::new();
        for look in Look::FIXED {
            let button = format!("gallery-view-{}", look.test_name());
            app.click(&button).expect("a fixed view");
            let picture = app.snapshot().expect("a graphics adapter");
            let view = app.control("gallery-view").expect("on the page").rect;
            let label = app.control(&button).expect("on the page").rect;
            let label =
                Rect::from_min_max(egui::pos2(label.left(), label.top() + theme::PLANE_CARD_PICTURE), label.max);
            tiles.push((crop(&picture, view, 1.5), crop(&picture, label, 1.5)));
        }
        let picture = app.snapshot().expect("a graphics adapter");
        let sheet = compose(&crop(&picture, header, 1.5), &tiles);
        sheet.save_png(&folder.join(format!("{}.png", preset.id()))).expect("the folder is writable");
    }
}

/// The part of `picture` inside `rect`, given in points.
fn crop(picture: &RgbaImage, rect: Rect, scale: f32) -> RgbaImage {
    let left = (rect.left() * scale).round().max(0.0) as u32;
    let top = (rect.top() * scale).round().max(0.0) as u32;
    let width = ((rect.width() * scale).round() as u32).min(picture.width() - left);
    let height = ((rect.height() * scale).round() as u32).min(picture.height() - top);
    let pixels = (0..height).flat_map(|y| (0..width).flat_map(move |x| picture.pixel(left + x, top + y))).collect();
    RgbaImage::new(width, height, pixels).expect("four bytes per pixel")
}

/// The header across the top, then each view with its label below it, side by side.
fn compose(header: &RgbaImage, tiles: &[(RgbaImage, RgbaImage)]) -> RgbaImage {
    const GAP: u32 = 12;
    const PAPER: [u8; 4] = [0xED, 0xF1, 0xE7, 0xFF];
    let tiles_width = tiles.iter().map(|(view, _)| view.width() + GAP).sum::<u32>() + GAP;
    let width = tiles_width.max(header.width());
    let tile_height = tiles.iter().map(|(view, label)| view.height() + label.height()).max().unwrap_or(0);
    let height = header.height() + tile_height + GAP;
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel.copy_from_slice(&PAPER));
    let mut blit = |image: &RgbaImage, at_x: u32, at_y: u32| {
        for y in 0..image.height() {
            for x in 0..image.width() {
                let index = (((at_y + y) * width + at_x + x) * 4) as usize;
                pixels[index..index + 4].copy_from_slice(&image.pixel(x, y));
            }
        }
    };
    blit(header, 0, 0);
    let mut x = GAP;
    for (view, label) in tiles {
        blit(view, x, header.height());
        blit(label, x, header.height() + view.height());
        x += view.width() + GAP;
    }
    RgbaImage::new(width, height, pixels).expect("four bytes per pixel")
}

/// Request 159: the classic dart opened from its page with "Fold it step by
/// step" walks one row of the step list per press of an arrow key, so the
/// two folds of a mirrored pair come with one press, and go back with one.
#[test]
fn folded_step_by_step_a_mirrored_pair_is_one_press() {
    let mut app = desktop();
    app.click(&card(DART)).expect("listed");
    app.click("gallery-fold").expect("on the page");
    let fold = |app: &Headless| {
        let core = app.core().app();
        (core.fold.progress.steps(core.plane.folded_steps()), core.fold.list_rows(&core.plane, true))
    };
    let (shown, rows) = fold(&app);
    assert_eq!(shown, 0, "it opens at the bare sheet");
    assert!(rows.iter().any(|row| row.steps.len() == 2), "the dart has mirrored pairs: {rows:?}");
    for row in &rows {
        app.key(Key::ArrowRight);
        app.advance(1.0);
        assert_eq!(fold(&app).0, row.steps.end, "one press shows the whole of row {}", row.number);
    }
    for row in rows.iter().rev() {
        app.key(Key::ArrowLeft);
        app.advance(1.0);
        assert_eq!(fold(&app).0, row.steps.start, "one press takes back the whole of row {}", row.number);
    }
}
