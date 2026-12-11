//! The shelf "My planes" in a bare egui context with the theme, without
//! the shell: these tests call [`show`] themselves with a library of their
//! own.

use egui::epaint::ClippedShape;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use paper_fold::Preset;

use super::*;
use crate::pictures::Pictures;
use crate::storage::format::{PlaneFile, PlaneName};
use crate::storage::{Library, PlaneId};
use crate::ui::dump;
use crate::ui::registry::{self, Registry};
use crate::ui::theme;

const SIZE: Vec2 = Vec2::new(1280.0, 800.0);

/// The gallery in a window of [`SIZE`], with a library of saved planes.
struct Shelf {
    ctx: egui::Context,
    time: f64,
    events: Vec<Event>,
    state: GalleryState,
    library: Library,
    pictures: Pictures,
    registry: Registry,
    shapes: Vec<ClippedShape>,
    choices: Vec<Choice>,
}

impl Shelf {
    fn new(saved: &[(&str, Preset)]) -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut library = Library::in_memory();
        for (name, preset) in saved {
            library.add(PlaneFile { name: PlaneName::new(name).unwrap(), program: preset.program() }).unwrap();
        }
        let mut shelf = Shelf {
            ctx,
            time: 0.0,
            events: Vec::new(),
            state: GalleryState::default(),
            library,
            pictures: Pictures::default(),
            registry: Registry::default(),
            shapes: Vec::new(),
            choices: Vec::new(),
        };
        shelf.frame();
        shelf.frame();
        shelf
    }

    fn frame(&mut self) {
        self.time += 1.0 / 60.0;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.time),
            events: std::mem::take(&mut self.events),
            focused: true,
            ..Default::default()
        };
        let Shelf { state, library, pictures, choices, .. } = self;
        let mut output = self.ctx.run_pass(raw, |ctx| {
            registry::begin(ctx);
            ctx.root_ui(|ui| {
                let frame =
                    GalleryFrame { area: Rect::from_min_size(Pos2::ZERO, SIZE), pictures, dt: 1.0 / 60.0, quit: false };
                let shown = show(ui, &frame, state, library.planes(), None);
                choices.extend(shown.choice);
            });
        });
        output.textures_delta.clear();
        self.registry = registry::take(&self.ctx);
        self.shapes = output.shapes;
    }

    fn shows(&self, name: &str) -> bool {
        self.registry.get(name).is_some()
    }

    fn shows_text(&self, text: &str) -> bool {
        dump::texts(&self.shapes).iter().any(|shown| shown.text == text)
    }

    /// Whether the question before deleting `name` shows. It may wrap.
    fn asks_to_delete(&self, name: &str) -> bool {
        let question = text::delete_question(name);
        let first_words = question.split_once('?').expect("a question").0;
        self.registry.dialog_shown() && dump::texts(&self.shapes).iter().any(|shown| shown.text.contains(first_words))
    }

    /// Clicks the control `name`; returns what the gallery chose.
    fn click(&mut self, name: &str) -> Option<Choice> {
        let at = self.registry.get(name).unwrap_or_else(|| panic!("{name} shows")).rect.center();
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for event in [Event::PointerMoved(at), button(true), button(false)] {
            self.events.push(event);
            self.frame();
        }
        self.frame();
        self.choices.pop()
    }

    fn id_of(&self, name: &str) -> PlaneId {
        self.library.planes().iter().find(|saved| saved.plane.name.as_str() == name).expect("on the shelf").id
    }
}

#[test]
fn saved_planes_have_cards_under_my_planes_after_the_blank_sheet() {
    let shelf = Shelf::new(&[("Zephyr", Preset::Suzanne), ("Arrow", Preset::ClassicDart)]);
    assert!(shelf.shows_text(text::MY_PLANES));
    let (arrow, zephyr) = (shelf.id_of("Arrow"), shelf.id_of("Zephyr"));
    let card = |id| shelf.registry.get(Item::Shelf(id).test_id().as_str()).expect("a card").rect;
    assert!(card(arrow).left() < card(zephyr).left(), "by name");
    let blank = shelf.registry.get("plane-blank_sheet").expect("the blank sheet").rect;
    let dart = shelf.registry.get("plane-classic_dart").expect("the dart").rect;
    assert!(blank.left() < card(arrow).left(), "the blank sheet first");
    assert!(card(zephyr).top() <= dart.top(), "before the presets");
    assert!(shelf.shows_text("Arrow") && shelf.shows_text("Zephyr"));
    assert!(!shelf.shows_text(text::SHELF_EMPTY));
    assert!(shelf.shows("gallery-open-file"));
}

#[test]
fn an_empty_shelf_says_where_saved_planes_appear() {
    let mut shelf = Shelf::new(&[]);
    assert!(shelf.shows_text(text::SHELF_EMPTY));
    assert!(!shelf.shows_text(text::MY_PLANES), "a group without planes is left out");
    assert_eq!(shelf.click("gallery-open-file"), Some(Choice::OpenFile));
}

#[test]
fn the_page_of_a_saved_plane_opens_it_shares_it_and_duplicates_it() {
    use crate::screen::{Destination, OpenPlane};
    use crate::state::Step;

    let mut shelf = Shelf::new(&[("Arrow", Preset::ClassicDart)]);
    let id = shelf.id_of("Arrow");
    assert_eq!(shelf.click(Item::Shelf(id).test_id().as_str()), None, "a card opens the page");
    assert!(shelf.shows_text(text::SAVED_DESCRIPTION));
    assert!(!shelf.shows_text(text::ABOUT), "a saved plane has no design notes");
    let open = |at| Some(Choice::Open(OpenPlane { item: Item::Shelf(id), at }));
    assert_eq!(shelf.click("gallery-open"), open(Destination::Step(Step::Fold)));
    assert_eq!(shelf.click("gallery-fold"), open(Destination::FoldFromStart));
    assert_eq!(shelf.click("gallery-throw"), open(Destination::Step(Step::Throw)));
    assert_eq!(shelf.click("gallery-rename"), Some(Choice::Rename(id)), "the shell asks for the name");
    assert_eq!(shelf.click("gallery-save-to-file"), Some(Choice::SaveToFile(id)));
    assert_eq!(shelf.click("gallery-duplicate"), Some(Choice::Duplicate(id)));
}

/// D86: the page has one main action, larger than the others and above
/// them.
#[test]
fn the_page_has_one_main_action_above_the_others() {
    let mut shelf = Shelf::new(&[]);
    shelf.click("plane-classic_dart");
    let rect = |name: &str| shelf.registry.get(name).unwrap_or_else(|| panic!("no {name}")).rect;
    let (open, fold, throw) = (rect("gallery-open"), rect("gallery-fold"), rect("gallery-throw"));
    assert!(open.height() > fold.height() && open.height() > throw.height(), "{open:?} {fold:?}");
    assert!(open.bottom() <= fold.top() && fold.bottom() <= throw.top(), "the main action first");
    assert!(shelf.shows_text(text::OPEN_PLANE));
}

#[test]
fn delete_asks_first_and_keep_it_changes_nothing() {
    let mut shelf = Shelf::new(&[("Arrow", Preset::ClassicDart)]);
    let id = shelf.id_of("Arrow");
    shelf.click(Item::Shelf(id).test_id().as_str());
    assert_eq!(shelf.click("gallery-delete"), None, "the question first");
    // Egui measures a dialog unseen in its first frame.
    shelf.frame();
    assert!(shelf.asks_to_delete("Arrow"));
    assert!(shelf.shows_text(text::KEEP_IT));
    assert_eq!(shelf.click("delete-plane-cancel"), None);
    assert!(!shelf.asks_to_delete("Arrow"));
    assert!(shelf.shows("gallery-delete"), "the page stays");

    shelf.click("gallery-delete");
    shelf.frame();
    assert_eq!(shelf.click("delete-plane-confirm"), Some(Choice::Delete(id)));
    assert!(shelf.shows("plane-blank_sheet"), "back to the grid");
    // The shell deletes it; the next frame has no card for it.
    shelf.library.delete(id).unwrap();
    shelf.frame();
    assert!(!shelf.shows(Item::Shelf(id).test_id().as_str()));
}

/// Another tab deleted the saved plane whose page is open.
#[test]
fn the_page_of_a_plane_deleted_elsewhere_closes() {
    let mut shelf = Shelf::new(&[("Arrow", Preset::ClassicDart)]);
    let id = shelf.id_of("Arrow");
    shelf.click(Item::Shelf(id).test_id().as_str());
    assert!(shelf.shows("gallery-delete"));
    shelf.library.delete(id).unwrap();
    shelf.frame();
    shelf.frame();
    assert!(shelf.shows("plane-blank_sheet") && !shelf.shows("gallery-delete"));
}
