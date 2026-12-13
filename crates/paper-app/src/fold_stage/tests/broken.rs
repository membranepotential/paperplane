//! A plane whose steps do not fold says so in every state of the hint line
//! (D40): at rest, while a line is chosen, waits, is refused or asks about
//! later steps, while a list is open and while the paper turns, and in the
//! Shape step, on a desktop and on the smallest phone.

use egui::{Key, Rect};
use paper_fold::{Preset, ShapeError};
use paper_geom::DVec2;

use super::folding::{H, HALF};
use super::{Device, Player};
use crate::fold_stage::bench;
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::{Draft, Move, Pick};
use crate::fold_stage::{Action, Bending, FoldTool, Kind, Menu, ShapeControl, ShapeRefusal, Waiting, text};
use crate::plane::Origin;
use crate::ui::room::FOR_A_FINGER;

/// The windows of the test: a desktop with a mouse, and the smallest screen
/// with the sheet pulled up (D111), with a finger.
fn players() -> [Player; 2] {
    let dart = Origin::Preset(Preset::ClassicDart);
    [Player::desktop(dart), Player::phone_of(dart, FOR_A_FINGER.narrowest().x, FOR_A_FINGER.narrowest().y)]
}

/// The classic dart with its slanted edges deleted, as "Delete this step"
/// leaves it: its first wing fold no longer folds.
pub(super) fn break_the_dart(player: &mut Player) {
    let mut dart = Preset::ClassicDart.program();
    for slanted in [4, 3] {
        dart.remove_step(slanted).expect("the dart has its slanted edges");
    }
    player.open(dart);
    assert!(player.plane().fold_failure().is_some(), "the wing fold has no edge to fold along");
}

impl Player {
    /// Where the hint stands: in the place of the note under the top row,
    /// or at the bottom of the view (D116). Nothing where it is not drawn.
    pub(super) fn hint_place(&self) -> Rect {
        self.app.control("fold-hint").map_or(Rect::NOTHING, |hint| hint.whole)
    }

    /// The texts of the hint.
    pub(super) fn hint_line(&self) -> Vec<String> {
        let line = self.hint_place();
        let texts = self.app.texts().iter().filter(|shown| line.contains(shown.pos));
        texts.map(|shown| shown.text.clone()).collect()
    }

    /// Whether the hint says `said`: whole, or, where the note of a phone
    /// is too short for it, as much of it as fits before an ellipsis (D116).
    pub(super) fn hint_says(&self, said: &str) -> bool {
        // A text of several lines is kept with a line break where it wraps.
        let lines = self.hint_line().into_iter().map(|line| line.replace('\n', ""));
        lines.into_iter().any(|line| {
            line.contains(said)
                || line.strip_suffix('…').is_some_and(|cut| {
                    let shown_of_it = |at: usize| cut.is_char_boundary(at) && said.starts_with(&cut[at..]);
                    (0..cut.len()).any(|at| shown_of_it(at) && cut.len() - at >= said.len().min(40))
                })
        })
    }

    /// The hint line says that a step cannot be folded, also where it cuts
    /// the reason short with an ellipsis.
    fn says_it_does_not_fold(&self, what: &str) {
        let says =
            |text: &String| text.contains(text::CANNOT_FOLD) || (text.starts_with("Step ") && text.ends_with('…'));
        let device = self.device;
        assert!(self.hint_line().iter().any(says), "{device:?}, {what}: the hint line says {:?}", self.hint_line());
    }

    /// Gives the screen a line in the player's hand, as the gesture would.
    fn take(&mut self, action: Action) {
        self.app.core_mut().app_mut().fold.action = action;
        self.app.advance(0.0);
    }

    /// A line drawn freely across the middle of the packet shown, square to
    /// its long side: a crease there folds.
    fn crease_across(&self) -> Draft {
        let (min, max) = bench::extent(self.packet());
        let middle = (min + max) / 2.0;
        Draft::Free { from: DVec2::new(min.x - 0.01, middle.y), to: DVec2::new(max.x + 0.01, middle.y) }
    }
}

#[test]
fn a_plane_that_does_not_fold_says_so_in_every_state_of_the_hint_line() {
    for mut player in players() {
        break_the_dart(&mut player);
        player.says_it_does_not_fold("at rest");

        // A first point chosen.
        player.tool(FoldTool::TwoPoints);
        player.click_at(player.at(HALF, 0.0));
        assert!(matches!(player.action(), Action::Line(Gesture::Chosen(_))), "{:?}", player.action());
        player.says_it_does_not_fold("a first point chosen");
        player.take(Action::default());

        // A drag from a point, before and over the second.
        player.tool(FoldTool::PointToPoint);
        let (from, to) = (player.at(HALF, 0.0), player.at(HALF, H));
        player.down(from);
        player.to(from + (to - from) * 0.3);
        assert!(matches!(player.action(), Action::Line(Gesture::Dragging { .. })), "{:?}", player.action());
        player.says_it_does_not_fold("a drag");
        player.to(to);
        player.says_it_does_not_fold("a drag over a second point");
        player.up(to);
        player.take(Action::default());

        // A line that waits, behind an open list, and behind the question
        // about later steps.
        player.kind(Kind::Crease);
        let pick = Pick::default();
        let draft = player.crease_across();
        player.take(Action::Line(Gesture::Proposed { draft, pick }));
        assert!(player.can_press("fold-commit"), "the crease folds: {:?}", player.hint_line());
        player.says_it_does_not_fold("a line that waits");
        if player.device == Device::Mouse {
            let after =
                player.hint_line().iter().any(|text| text.ends_with(text::waiting(Kind::Crease, Move::Fold, false)));
            assert!(after, "a wide hint line has room for the line as well: {:?}", player.hint_line());
        }
        player.take(Action::Choosing(Menu::Flaps(Waiting { draft, pick })));
        player.says_it_does_not_fold("the list of flaps");
        player.take(Action::Line(Gesture::Proposed { draft, pick }));
        player.push("fold-commit");
        assert!(matches!(player.action(), Action::Confirming { .. }), "{:?}", player.action());
        player.says_it_does_not_fold("the question about later steps");
        player.push("fold-discard-cancel");

        // A refused line.
        let off = Draft::Free { from: DVec2::new(5.0, 5.0), to: DVec2::new(5.1, 5.0) };
        player.take(Action::Line(Gesture::Proposed { draft: off, pick }));
        assert!(!player.can_press("fold-commit"), "a line off the paper is refused");
        player.says_it_does_not_fold("a refused line");
        player.take(Action::default());

        // The list of tools on a phone, and the paper turning to a step.
        player.take(Action::Choosing(Menu::Tool));
        player.says_it_does_not_fold("the list of tools");
        player.take(Action::default());
        player.key(Key::ArrowLeft);
        assert!(player.state().turning.is_some(), "the paper turns to the step before");
        player.says_it_does_not_fold("the walk through the steps");

        // The Shape step at rest, with a refused change, and while a bend
        // line is drawn.
        player.push("step-shape");
        player.app.advance(0.5);
        player.says_it_does_not_fold("the Shape step");
        let refusal = ShapeRefusal { control: ShapeControl::Hinge(3), error: ShapeError::LaidFlat { step: 3 } };
        player.app.core_mut().app_mut().fold.refused = Some(refusal);
        player.app.advance(0.0);
        player.says_it_does_not_fold("a refused change of the shape");
        player.take(Action::Bending(Bending::default()));
        player.says_it_does_not_fold("a bend line");
        player.click_at(player.at(0.02, 0.0));
        player.says_it_does_not_fold("the first point of a bend line");
    }
}
