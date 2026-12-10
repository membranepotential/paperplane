//! The plane gallery: the start screen of D18 "The plane gallery", which the
//! menu in the top bar opens too.
//!
//! # Entry point
//!
//! ```text
//! pub fn show(
//!     ui: &mut egui::Ui,
//!     frame: &GalleryFrame<'_>,
//!     state: &mut GalleryState,
//!     shelf: &[Saved],
//!     current: Option<Item>,
//! ) -> Shown
//! ```
//!
//! The shell calls [`show`] once per frame while the gallery is open, after
//! it has drawn the top bar and covered the rest of the window with paper.
//! The contract is described in the README, section "Screens", and in
//! [`crate::screen`].
//!
//! The gallery has two pages, the states of [`Page`]:
//!
//! - **The grid** (`grid`): a card for every entry of [`Origin::all`],
//!   grouped by kind, with a picture, the name, the kind with two facts,
//!   and one line of description. `current`, the entry the plane being
//!   built still is, is marked. Arrow keys move the keyboard focus between
//!   the cards, the tab key moves it on as everywhere, Enter opens the card
//!   that has it. A plane that does not fold or shape still has its card,
//!   which says why.
//! - **The page of one plane** (`detail`), for checking a preset by eye: a
//!   large picture the player turns, fixed views from above, the side, the
//!   front and behind, the flat packet, the fold steps one by one with the
//!   crease pattern, the facts, and what is known about the design. Its two
//!   actions ask the shell to open the Fold or the Throw step with the plane.
//!   The fixed views stand in a row right below the large picture at every
//!   window size, and each place has one owner of a gesture: on the picture
//!   a drag turns and the wheel zooms, beside it both scroll.
//!
//! Every plane is folded once, when the gallery first shows, and kept in
//! [`GalleryState`]: the cards need facts of the shaped plane, and pictures
//! are rendered again only when their scene is no longer the same shared
//! geometry. The pictures are rendered by the shell through
//! `frame.pictures`; see [`crate::pictures`].
//!
//! # My planes
//!
//! The shelf of the player's saved planes (docs/interface/saving.md, D51)
//! is a group of the grid after the blank sheet, its cards and pages drawn
//! like the presets'. The shell hands the saved planes to [`show`] each
//! frame; the gallery folds a saved plane once and again only when its
//! program changes. A saved plane's page opens it, renames it after asking
//! for the name, duplicates it, writes it to a file, and deletes it after a
//! question; the gallery chooses, the shell does it ([`Choice`]).

mod detail;
mod grid;
pub mod text;

#[cfg(test)]
mod shelf_tests;
#[cfg(test)]
mod tests;

use std::sync::{Arc, OnceLock};

use egui::Ui;
use paper_fold::{FoldFailure, PlaneGeometry, Symmetry};
use paper_geom::{Angle, DVec3};
use paper_render::{Pose, Setting};

use crate::pictures::{PictureScene, PictureState, Slot};
use crate::plane::{FlightReady, Origin, Plane};
use crate::screen::{GalleryFrame, OpenPlane, Placed};
use crate::state::Step;
use crate::storage::format::MAX_NAME_CHARS;
use crate::storage::{PlaneId, PlaneName, Saved};
use crate::ui::registry::TestId;
use crate::ui::widgets::{self, Answer, NameQuestion, Tab};
use crate::view::{Bounds, FIELD_OF_VIEW, Framing, Orbit, ViewOffset};

/// A plane the gallery shows: an entry of the gallery, or a saved plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Gallery(Origin),
    Shelf(PlaneId),
}

impl Item {
    /// The test name of its card: `plane-<id>` for a gallery plane, such as
    /// `plane-classic_dart`, and `saved-<id>` for a saved plane.
    pub fn test_id(self) -> TestId {
        match self {
            Item::Gallery(origin) => TestId::prefixed("plane", origin.id()),
            Item::Shelf(id) => TestId::prefixed("saved", &id.to_string()),
        }
    }
}

/// What the player chose in the gallery in a frame, for the shell to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// A gallery plane, to open as it says.
    Open(OpenPlane),
    /// A saved plane, to open in the Fold step with every step folded or
    /// in the Throw step.
    OpenSaved {
        id: PlaneId,
        to: Step,
    },
    /// After the player gave the name.
    Rename {
        id: PlaneId,
        name: PlaneName,
    },
    Duplicate(PlaneId),
    /// After the player said yes to the question.
    Delete(PlaneId),
    SaveToFile(PlaneId),
    /// "Open a file".
    OpenFile,
}

/// What [`show`] returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub choice: Option<Choice>,
    /// As `ScreenOutput::animating`.
    pub animating: bool,
}

/// What the gallery keeps between visits: the open page, the planes,
/// folded once, and a question about a saved plane while it asks.
#[derive(Debug, Clone, Default)]
pub struct GalleryState {
    page: Page,
    planes: OnceLock<Arc<[Entry]>>,
    /// The saved planes as last handed to the gallery, folded.
    shelf: Arc<[Entry]>,
    asking: Option<Asking>,
}

/// A question the gallery asks about a saved plane before the shell acts.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asking {
    /// Whether to delete it.
    Delete(PlaneId),
    /// Its new name, as the player types it.
    Rename { id: PlaneId, name: String },
}

impl Asking {
    fn about(&self) -> PlaneId {
        match self {
            Asking::Delete(id) | Asking::Rename { id, .. } => *id,
        }
    }
}

impl GalleryState {
    /// The planes of the gallery in the order of [`Origin::all`], folded
    /// when first asked for.
    fn planes(&self) -> Arc<[Entry]> {
        let planes = self.planes.get_or_init(|| Origin::all().map(Entry::of_origin).collect());
        Arc::clone(planes)
    }

    /// Takes the saved planes of this frame. A plane whose name and
    /// program are as before keeps its folded entry, and with it its
    /// pictures.
    fn take_shelf(&mut self, saved: &[Saved]) {
        let same = |entry: &Entry, saved: &Saved| {
            entry.item == Item::Shelf(saved.id)
                && entry.name == saved.plane.name.as_str()
                && entry.plane.program() == &saved.plane.program
        };
        let unchanged = self.shelf.len() == saved.len() && self.shelf.iter().zip(saved).all(|(e, s)| same(e, s));
        if unchanged {
            return;
        }
        let entries = saved.iter().map(|saved| {
            self.shelf.iter().find(|entry| same(entry, saved)).cloned().unwrap_or_else(|| Entry::of_saved(saved))
        });
        self.shelf = entries.collect();
    }

    /// Whether the gallery asks the player something, in a dialog that
    /// covers everything else.
    pub fn asking(&self) -> bool {
        self.asking.is_some()
    }

    /// Shows every plane again, with the card of the page that was open
    /// marked, as "Back" on that page does.
    pub fn show_all(&mut self) {
        if let Page::Detail(detail) = &self.page {
            self.page = Page::Grid { focus: Focus::MoveTo(detail.item) };
        }
    }

    /// The plane of the open page as it would be thrown, if a page is open
    /// and its plane flies.
    pub fn plane_on_the_page(&self) -> Option<&FlightReady> {
        let Page::Detail(detail) = &self.page else { return None };
        let gallery = self.planes.get().into_iter().flat_map(|planes| planes.iter());
        let entry = gallery.chain(self.shelf.iter()).find(|entry| entry.item == detail.item)?;
        entry.plane.flight_ready().ok()
    }

    /// A gallery of other planes than the presets', for tests: such as a
    /// preset whose program no longer folds.
    #[cfg(test)]
    fn with_planes(planes: Vec<Entry>) -> Self {
        GalleryState { planes: OnceLock::from(Arc::from(planes)), ..GalleryState::default() }
    }
}

/// The two pages of the gallery.
#[derive(Debug, Clone, PartialEq)]
enum Page {
    /// Every plane as a card.
    Grid { focus: Focus },
    /// One plane, large.
    Detail(Detail),
}

impl Default for Page {
    fn default() -> Self {
        Page::Grid { focus: Focus::Nowhere }
    }
}

/// The card of the grid the arrow keys stand on. It follows the keyboard
/// focus, which the tab key moves too; it never holds the focus on a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    /// No card had the keyboard focus yet.
    Nowhere,
    /// This card has the keyboard focus, or had it last of all cards.
    At(Item),
    /// This card takes the keyboard focus when it is next drawn, once:
    /// after an arrow key, and coming back from the card's page.
    MoveTo(Item),
}

impl Focus {
    /// The card the arrow keys stand on.
    fn card(self) -> Option<Item> {
        match self {
            Focus::Nowhere => None,
            Focus::At(origin) | Focus::MoveTo(origin) => Some(origin),
        }
    }
}

/// The page of one plane.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Detail {
    item: Item,
    /// What the large picture shows, before the player's turn.
    look: Look,
    /// The player's turn and zoom of the large picture since the look was
    /// chosen.
    turn: ViewOffset,
    /// How many fold steps the walk shows: 0 is the unfolded sheet.
    step: usize,
}

impl Detail {
    fn new(item: Item) -> Self {
        Detail { item, look: Look::Shaped(Viewpoint::ThreeQuarter), turn: ViewOffset::default(), step: 0 }
    }
}

/// What a picture of a plane shows: the shaped plane from a viewpoint, or
/// the flat packet as folded, lying on the workbench.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Shaped(Viewpoint),
    Flat,
}

impl Look {
    /// The fixed views of the page of a plane, in the order of its buttons:
    /// together they show whether a plane is symmetric and in proportion.
    pub const FIXED: [Look; 5] = [
        Look::Shaped(Viewpoint::Above),
        Look::Shaped(Viewpoint::Side),
        Look::Shaped(Viewpoint::Front),
        Look::Shaped(Viewpoint::Behind),
        Look::Flat,
    ];

    /// The test name of its button.
    fn test_name(self) -> &'static str {
        match self {
            Look::Shaped(Viewpoint::ThreeQuarter) => "three-quarter",
            Look::Shaped(Viewpoint::Above) => "above",
            Look::Shaped(Viewpoint::Side) => "side",
            Look::Shaped(Viewpoint::Front) => "front",
            Look::Shaped(Viewpoint::Behind) => "behind",
            Look::Flat => "flat",
        }
    }
}

/// The fixed views as a row of names, where the page has no room for a
/// picture of each.
impl Tab for Look {
    const ALL: &'static [Look] = &Look::FIXED;

    fn label(self) -> &'static str {
        text::look_short(self)
    }

    fn test_id(self) -> TestId {
        TestId::prefixed("gallery-view", self.test_name())
    }
}

/// Where the eye stands around a shaped plane. The plane's nose points down
/// the hall, along `+X`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewpoint {
    /// Above and behind, a little to the left: the picture on every card,
    /// the same for all planes so they compare.
    ThreeQuarter,
    /// Straight from above, the nose at the top.
    Above,
    /// From the right wing's side, the nose to the right.
    Side,
    /// Facing the nose.
    Front,
    /// From the tail, as the thrower sees the plane.
    Behind,
}

impl Viewpoint {
    /// Yaw and pitch of the eye, as `view::Orbit` takes them.
    fn angles(self) -> (f64, f64) {
        match self {
            Viewpoint::ThreeQuarter => (-35.0, 28.0),
            // The orbit camera stops at 85°, short of straight down, so the
            // picture keeps an up direction: the nose.
            Viewpoint::Above => (0.0, 85.0),
            Viewpoint::Side => (90.0, 0.0),
            Viewpoint::Front => (180.0, 0.0),
            Viewpoint::Behind => (0.0, 0.0),
        }
    }
}

/// One plane of the gallery, folded once.
#[derive(Debug, Clone)]
struct Entry {
    item: Item,
    /// The name on its card and its page.
    name: String,
    plane: Plane,
    /// Whether the program is symmetric to its mirror line, worked out once:
    /// it folds the program again.
    symmetry: Result<Symmetry, FoldFailure>,
}

impl Entry {
    fn new(item: Item, name: String, plane: Plane) -> Self {
        let symmetry = paper_fold::symmetry(plane.program());
        Self { item, name, plane, symmetry }
    }

    fn of_origin(origin: Origin) -> Self {
        Entry::new(Item::Gallery(origin), crate::ui::text::origin_name(origin).to_owned(), Plane::new(origin))
    }

    fn of_saved(saved: &Saved) -> Self {
        let mut plane = Plane::new(Origin::BlankSheet);
        plane.set_program(saved.plane.program.clone());
        Entry::new(Item::Shelf(saved.id), saved.plane.name.to_string(), plane)
    }

    /// The kind on its card, such as "Dart"; a plane of the player's own
    /// has none.
    fn kind(&self) -> Option<&'static str> {
        match self.item {
            Item::Gallery(origin) => crate::ui::text::origin_kind(origin),
            Item::Shelf(_) => None,
        }
    }

    /// The line under its name.
    fn description(&self) -> &'static str {
        match self.item {
            Item::Gallery(origin) => crate::ui::text::origin_description(origin),
            Item::Shelf(_) => text::SAVED_DESCRIPTION,
        }
    }

    /// The picture on its card.
    fn card_picture(&self, frame: &GalleryFrame<'_>, size: egui::Vec2, scene: PictureScene) -> PictureState {
        frame.pictures.get(Slot::Card(self.item), size, scene)
    }

    /// The shaped plane, if the plane folds and shapes.
    fn shaped(&self) -> Option<&Arc<PlaneGeometry>> {
        self.plane.flight_ready().ok().map(|ready| ready.geometry())
    }

    /// How many steps fold and how many only crease: a tuck and a reverse
    /// fold fold paper, as in the step list.
    fn step_counts(&self) -> (usize, usize) {
        let steps = &self.plane.program().steps;
        let folds = steps.iter().filter(|step| step.is_fold()).count();
        (folds, steps.len() - folds)
    }

    /// Length (along the nose) and span of the shaped plane, in metres.
    fn length_and_span(&self) -> Option<(f64, f64)> {
        let shaped = self.shaped()?;
        let mut corners = shaped.panels().iter().flat_map(|panel| panel.outline().iter().copied());
        let first = corners.next()?;
        let (min, max) = corners.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
        // The plane frame of paper-fold: `+x` to the nose, `+z` to the right wing.
        Some((max.x - min.x, max.z - min.z))
    }
}

/// Where a shaped plane hangs in the hall for its picture: at hip height,
/// clear of the walls.
const SPOT: DVec3 = DVec3::new(1.2, 0.7, 0.0);
/// How much room a picture leaves around the sphere about its paper: 1
/// fits the sphere exactly. The sphere keeps the paper in the picture
/// however the player turns it.
const ROOM: f64 = 1.0;
/// How much room a still picture leaves around its paper as seen.
const FIT_ROOM: f64 = 1.12;
/// Eye of the flat packet on the bench: from behind, above, as a person
/// standing at the bench looks at it.
const FLAT_ANGLES: (f64, f64) = (0.0, 62.0);
/// Eye of a fold step: almost straight from above, from the right wing's
/// side, so the nose points right in a picture wider than high.
const STEP_ANGLES: (f64, f64) = (90.0, 80.0);

/// The paper of a picture, where it is, and from where the eye sees it.
struct Staged {
    paper: Option<Placed>,
    subject: Bounds,
    angles: (f64, f64),
    setting: Setting,
}

impl Staged {
    /// The camera before the player's turn, for a picture `aspect` times
    /// as wide as high.
    fn framing(&self, aspect: f64) -> Framing {
        let (yaw, pitch) = self.angles;
        let orbit = Orbit {
            subject: self.subject,
            yaw: Angle::from_degrees(yaw),
            pitch: Angle::from_degrees(pitch),
            room: ROOM,
        };
        orbit.framing(aspect)
    }

    fn scene(self, turn: &ViewOffset, aspect: f64) -> PictureScene {
        let camera = turn.camera(&self.framing(aspect));
        PictureScene { paper: self.paper, camera, setting: self.setting }
    }

    /// The scene with the paper framed as tightly as it looks from this
    /// eye: a plane seen from the front is much smaller than the sphere
    /// around it. Only for pictures the player does not turn.
    fn fitted_scene(self, aspect: f64) -> PictureScene {
        let framing = self.framing(aspect);
        let corners: Vec<DVec3> = self.paper.iter().flat_map(corners).collect();
        let framing = fit(&framing, &corners, aspect).unwrap_or(framing);
        let camera = ViewOffset::default().camera(&framing);
        PictureScene { paper: self.paper, camera, setting: self.setting }
    }
}

/// Every corner of the paper's panels, in the world.
fn corners(paper: &Placed) -> Vec<DVec3> {
    let panels = paper.geometry.panels().iter();
    panels.flat_map(|panel| panel.outline().iter().map(|&corner| paper.pose.transform_point(corner))).collect()
}

/// The framing that looks at `points` from the direction of `framing`,
/// from just far enough to show them all in a picture `aspect` times as
/// wide as high. `None` without points.
fn fit(framing: &Framing, points: &[DVec3], aspect: f64) -> Option<Framing> {
    let camera = ViewOffset::default().camera(framing);
    let forward = (camera.target - camera.eye).normalize();
    let right = forward.cross(DVec3::Y).normalize();
    let up = right.cross(forward);
    let along = |p: &DVec3| DVec3::new(p.dot(right), p.dot(up), p.dot(forward));
    let first = along(points.first()?);
    let (min, max) = points.iter().map(along).fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
    let (middle, half) = ((min + max) / 2.0, (max - min) / 2.0);
    let half_y = (FIELD_OF_VIEW.radians() / 2.0).tan();
    let half_x = half_y * aspect;
    // The near side of the paper is closer to the eye than the middle.
    let distance = (half.x / half_x).max(half.y / half_y) + half.z;
    Some(Framing {
        target: right * middle.x + up * middle.y + forward * middle.z,
        distance: distance * FIT_ROOM,
        ..*framing
    })
}

/// How a picture of `entry` in `look` is set up. A plane that does not
/// shape shows its flat packet in every look.
fn stage(entry: &Entry, look: Look) -> Staged {
    match (look, entry.shaped()) {
        (Look::Shaped(viewpoint), Some(shaped)) => {
            let pose = Pose::at(SPOT);
            let subject = Bounds::of(shaped, pose).unwrap_or(Bounds { centre: SPOT, radius: sheet_radius(entry) });
            let paper = Some(Placed { geometry: Arc::clone(shaped), pose });
            Staged { paper, subject, angles: viewpoint.angles(), setting: Setting::Hall }
        }
        _ => stage_flat(entry, entry.plane.folded_steps(), FLAT_ANGLES, None),
    }
}

/// The paper after the first `steps` fold steps, flat on the workbench's
/// mat, seen from `angles`. With `radius` the camera frames a sphere of that
/// size around the paper, so that every step is drawn at one scale;
/// without, it frames the paper.
fn stage_flat(entry: &Entry, steps: usize, angles: (f64, f64), radius: Option<f64>) -> Staged {
    let setting = Setting::Workbench;
    // The exaggerated thickness of the paper stays above the mat.
    let lift = DVec3::new(0.0, 0.002, 0.0);
    let spot = setting.work_surface().unwrap_or(SPOT) + lift;
    let pose = Pose::at(spot);
    let geometry = entry.plane.flat_after(steps);
    let bounds = geometry.and_then(|geometry| Bounds::of(geometry, pose));
    let subject = match (bounds, radius) {
        (Some(bounds), Some(radius)) => Bounds { radius, ..bounds },
        (Some(bounds), None) => bounds,
        (None, _) => Bounds { centre: spot, radius: sheet_radius(entry) },
    };
    let paper = geometry.map(|geometry| Placed { geometry: Arc::clone(geometry), pose });
    Staged { paper, subject, angles, setting }
}

/// The scene of a still picture of `entry` in `look`, such as a card's,
/// for a picture `aspect` times as wide as high.
fn look_scene(entry: &Entry, look: Look, aspect: f64) -> PictureScene {
    stage(entry, look).fitted_scene(aspect)
}

/// The picture of one fold step: the paper after `steps` steps, at the
/// scale of the unfolded sheet.
fn step_scene(entry: &Entry, steps: usize, aspect: f64) -> PictureScene {
    stage_flat(entry, steps, STEP_ANGLES, Some(sheet_radius(entry))).scene(&ViewOffset::default(), aspect)
}

/// Half the diagonal of the plane's sheet: the size of the unfolded paper.
fn sheet_radius(entry: &Entry) -> f64 {
    let size = entry.plane.program().paper.size;
    size.width.hypot(size.height) / 2.0
}
/// Draws the gallery for one frame. See the module documentation.
///
/// `shelf` holds the saved planes in the order of the shelf. `current` is
/// the plane the plane in work still is: a gallery entry nobody changed,
/// or a saved plane without unsaved changes.
pub fn show(
    ui: &mut Ui,
    frame: &GalleryFrame<'_>,
    state: &mut GalleryState,
    shelf: &[Saved],
    current: Option<Item>,
) -> Shown {
    state.take_shelf(shelf);
    // Shared, not cloned: a plane works out its shape once, into the entry
    // the state keeps, and its pictures stay the same scene.
    let (planes, saved) = (state.planes(), Arc::clone(&state.shelf));
    let entries: Vec<&Entry> = planes.iter().chain(saved.iter()).collect();
    let before = (state.page.clone(), state.asking.clone());
    // A saved plane deleted elsewhere, as in another tab, has no page.
    if let Page::Detail(detail) = &state.page
        && !entries.iter().any(|entry| entry.item == detail.item)
    {
        state.page = Page::default();
    }
    // The question comes first: it owns Enter and Escape, and the page
    // behind it takes nothing in a frame it asks.
    let asking = state.asking.is_some();
    let mut choice = ask(ui, state);
    let (page, chosen) = match &mut state.page {
        Page::Grid { focus } => match grid::show(ui, frame, &entries, focus, current) {
            _ if asking => (None, None),
            grid::Action::Stay => (None, None),
            grid::Action::Page(item) => (Some(Page::Detail(Detail::new(item))), None),
            grid::Action::OpenFile => (None, Some(Choice::OpenFile)),
        },
        Page::Detail(detail) => {
            let entry = *entries.iter().find(|entry| entry.item == detail.item).expect("a page shows a listed plane");
            match detail::show(ui, frame, entry, detail) {
                _ if asking => (None, None),
                detail::Action::Stay => (None, None),
                detail::Action::Back => (Some(Page::Grid { focus: Focus::MoveTo(detail.item) }), None),
                detail::Action::AskToDelete(id) => {
                    state.asking = Some(Asking::Delete(id));
                    (None, None)
                }
                detail::Action::AskToRename(id) => {
                    state.asking = Some(Asking::Rename { id, name: entry.name.clone() });
                    (None, None)
                }
                detail::Action::Choose(chosen) => (None, Some(chosen)),
            }
        }
    };
    if let Some(page) = page {
        state.page = page;
    }
    choice = choice.or(chosen);
    // What the player changed in this frame, such as the step shown or the
    // turn of the large picture, is drawn in the next one: the pictures
    // asked for in this frame showed the state before the change.
    Shown { choice, animating: (state.page.clone(), state.asking.clone()) != before }
}

/// The question about a saved plane, while it asks.
///
/// - Delete: "Delete" chooses the deletion and goes back to the grid;
///   "Keep it" changes nothing.
/// - Rename: "Rename" chooses the name in the field, unless it is empty,
///   which the dialog then says; "Cancel" changes nothing.
fn ask(ui: &mut Ui, state: &mut GalleryState) -> Option<Choice> {
    let id = state.asking.as_ref()?.about();
    let Some(name) = state.shelf.iter().find(|entry| entry.item == Item::Shelf(id)).map(|entry| entry.name.clone())
    else {
        // Gone already.
        state.asking = None;
        return None;
    };
    match state.asking.as_mut()? {
        Asking::Delete(_) => {
            let question = text::delete_question(&name);
            let answer = widgets::confirm_dialog(ui, "delete-plane", &question, text::DELETE, text::KEEP_IT)?;
            crate::journal::note::answered(ui.ctx(), "delete-plane", answer);
            state.asking = None;
            (answer == Answer::Confirm).then(|| {
                state.page = Page::default();
                Choice::Delete(id)
            })
        }
        Asking::Rename { name: typed, .. } => {
            let question = NameQuestion {
                title: text::RENAME_TITLE,
                problem: PlaneName::new(typed).is_err().then_some(text::NAME_NEEDED),
                max_chars: MAX_NAME_CHARS,
                confirm: text::RENAME,
                cancel: text::CANCEL,
            };
            let answer = widgets::name_dialog(ui, "rename-plane", typed, question)?;
            crate::journal::note::answered(ui.ctx(), "rename-plane", answer);
            match answer {
                Answer::Cancel => {
                    state.asking = None;
                    None
                }
                // An empty name stays in the dialog, which says so.
                Answer::Confirm => {
                    let name = PlaneName::new(typed).ok()?;
                    state.asking = None;
                    Some(Choice::Rename { id, name })
                }
            }
        }
    }
}
