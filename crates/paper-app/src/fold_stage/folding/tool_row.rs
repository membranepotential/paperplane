//! The free rows of the Fold step (D88): the tools, the kinds of line,
//! "Other folds" and "Mirror" at the top of the view; under them a note
//! that says what the tool does; under the note what to do with a line that
//! waits. And the lists their buttons open, under them.

use egui::{Rect, Ui};
use paper_fold::LandmarkKind;

use crate::fold_stage::align::Aligning;
use crate::fold_stage::move_list;
use crate::fold_stage::propose::{self, Choice, Draft, FlapPick, Kind, Move, Offered, Pick, Proposal};
use crate::fold_stage::tools::{self, Glyph, Pressed, Rows, Tool};
use crate::fold_stage::{Action, Behind, Command, FoldState, FoldTab, FoldTool, Menu, Waiting, text};
use crate::screen::ScreenFrame;
use crate::ui::registry::TestId;
use crate::ui::widgets::FreeLook;

use super::input::Keys;
use super::measure_card::room_below;

/// The length of the free line that stands for the nearest line the engine
/// offers, in metres. Only its direction matters.
const NEAREST_LINE: f64 = 0.1;

/// What the rows ask for, the choice of flaps or the move under the
/// pointer, and the part of the view below the rows.
pub(in crate::fold_stage) struct Row {
    pub(super) command: Option<Command>,
    pub(super) hovered: Option<Pick>,
    /// The second line of an entry of the list of moves, for the hint
    /// line, where the entries are one line each.
    pub(super) detail: Option<&'static str>,
    /// Why the off button pressed last is off, while it is.
    pub(super) told: Option<String>,
    pub(super) free: Rect,
    /// The place of the note under the top row, where the hint stands.
    pub(super) note: Option<Rect>,
}

/// What a button of the rows does when pressed.
// A press lives for one frame: its size costs nothing.
#[expect(clippy::large_enum_variant, reason = "a menu carries the line that waits, for one frame")]
#[derive(Debug, Clone, Copy)]
enum Does {
    Act(Act),
    /// Opens or closes a list.
    Toggle(Menu),
}

/// A command a button gives, without the steps of a fold, which the press
/// takes from the offer.
#[derive(Debug, Clone, Copy)]
enum Act {
    Tool(FoldTool),
    Kind(Kind),
    Mirror(bool),
    Fold,
    Cancel,
    Flip,
    Nearest,
}

/// Whether the top row shows every tool and kind, or a button that opens a
/// list of them: the second where the first does not fit in one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    Full,
    Compact,
}

/// The button of the moves (D89): always there, and always on (request
/// 160). With a line that waits its list says what the line makes; without
/// one, or for a crease, what each move needs.
fn moves_button(action: &Action, waiting: Option<Waiting>, open: Option<Menu>) -> (Tool<'static>, Menu) {
    let look = if matches!(open, Some(Menu::Moves(_))) { FreeLook::Chosen } else { FreeLook::Plain };
    let how = match waiting {
        Some(line) if line.pick.how != Move::Fold => line.pick.how,
        _ => Move::Tuck,
    };
    let tool = Tool {
        id: TestId::new("fold-move"),
        label: text::MOVES_BUTTON,
        other_labels: &[],
        key: Some(tools::MOVES_KEY_NAME),
        glyph: Glyph::Move(how),
        look,
        opens: true,
        tip: text::MOVES_TIP,
        group: 2,
    };
    (tool, Menu::Moves(Behind::of(action, waiting)))
}

fn mirror_button(state: &FoldState, group: usize) -> (Tool<'static>, Does) {
    let look = if state.mirror { FreeLook::Chosen } else { FreeLook::Plain };
    let tool = Tool {
        id: TestId::new("fold-mirror"),
        label: text::MIRROR,
        other_labels: &[],
        key: None,
        glyph: Glyph::Mirror,
        look,
        opens: false,
        tip: text::MIRROR_TIP,
        group,
    };
    (tool, Does::Act(Act::Mirror(!state.mirror)))
}

/// The top row in `form`, and what each button does.
fn top_row(
    state: &FoldState,
    form: Form,
    waiting: Option<Waiting>,
    open: Option<Menu>,
) -> Vec<(Tool<'static>, Option<Does>)> {
    let look = |on: bool| if on { FreeLook::Chosen } else { FreeLook::Plain };
    let mut row: Vec<(Tool<'static>, Option<Does>)> = match form {
        Form::Full => {
            let basic = FoldTool::ALL.into_iter().filter(|tool| !tool.is_advanced());
            let tools = basic.map(|tool| {
                let button = Tool {
                    id: tool.test_id(),
                    label: text::tool(tool),
                    other_labels: &[],
                    key: Some(tools::tool_key_name(tool)),
                    glyph: Glyph::Tool(tool),
                    look: look(state.tool == tool),
                    opens: false,
                    tip: text::tool_tip(tool),
                    group: 0,
                };
                (button, Some(Does::Act(Act::Tool(tool))))
            });
            // "Align" and "Free" behind one button, which shows the one in
            // force (D112).
            let advanced = Some(state.tool).filter(|tool| tool.is_advanced());
            let more = Tool {
                id: TestId::new("tool-advanced"),
                label: advanced.map_or(text::ADVANCED, text::tool),
                other_labels: &text::ADVANCED_LABELS,
                key: advanced.map(tools::tool_key_name),
                glyph: advanced.map_or(Glyph::Advanced, Glyph::Tool),
                look: look(advanced.is_some() || matches!(open, Some(Menu::Advanced))),
                opens: true,
                tip: text::ADVANCED_TIP,
                group: 0,
            };
            let tools = tools.chain(std::iter::once((more, Some(Does::Toggle(Menu::Advanced)))));
            let kinds = Kind::ALL.into_iter().map(|kind| {
                let button = Tool {
                    id: kind_id(kind),
                    label: text::kind(kind),
                    other_labels: &[],
                    key: Some(tools::kind_key_name(kind)),
                    glyph: Glyph::Kind(kind),
                    look: look(state.kind == kind),
                    opens: false,
                    tip: text::kind_tip(kind),
                    group: 1,
                };
                (button, Some(Does::Act(Act::Kind(kind))))
            });
            tools.chain(kinds).collect()
        }
        // Each shows the name of the tool or kind in force, and is as wide
        // as the longest name: choosing another moves nothing (D88).
        Form::Compact => {
            let tool = Tool {
                id: TestId::new("tool-menu"),
                label: text::tool(state.tool),
                other_labels: &text::TOOLS,
                key: Some(tools::tool_key_name(state.tool)),
                glyph: Glyph::Tool(state.tool),
                look: look(matches!(open, Some(Menu::Tool))),
                opens: true,
                tip: text::TOOL_MENU_TIP,
                group: 0,
            };
            let kind = Tool {
                id: TestId::new("kind-menu"),
                label: text::kind(state.kind),
                other_labels: &text::KINDS,
                key: Some(tools::kind_key_name(state.kind)),
                glyph: Glyph::Kind(state.kind),
                look: look(matches!(open, Some(Menu::Kind(_)))),
                opens: true,
                tip: text::KIND_MENU_TIP,
                group: 1,
            };
            vec![(tool, Some(Does::Toggle(Menu::Tool))), (kind, Some(Does::Toggle(Menu::Kind(waiting))))]
        }
    };
    let (moves, opens) = moves_button(&state.action, waiting, open);
    row.push((moves, Some(Does::Toggle(opens))));
    let (mirror, does) = mirror_button(state, 3);
    row.push((mirror, Some(does)));
    // The four buttons of the compact row stand as one group: closer, so
    // that they fit in one line on a phone 390 points wide. On one 320
    // points wide they take two lines.
    if form == Form::Compact {
        for (tool, _) in &mut row {
            tool.group = 0;
        }
    }
    row
}

/// The line's row: what to do with the line that waits. The same five
/// buttons in the same places for every line, the ones that do not apply
/// off with their reason; "Use the nearest line that works" is on for a
/// refused line the engine offers one for. While no line waits the row does
/// not show, and its buttons, all off, only keep their places.
fn line_row(
    state: &FoldState,
    waiting: Option<(Waiting, &Proposal)>,
    offered: &[Choice],
    open: Option<Menu>,
) -> Vec<(Tool<'static>, Option<Does>)> {
    let on = |on: bool, look: FreeLook| if on { look } else { FreeLook::Off };
    let proposal = waiting.map(|(_, proposal)| proposal);
    let both = proposal.and_then(|proposal| proposal.as_ref().ok()).is_some_and(|offer| offer.both_sides);
    let (commit_look, commit_tip) = match proposal {
        Some(Ok(_)) => (FreeLook::Chosen, text::COMMIT_TIP),
        Some(Err(_)) | None => (FreeLook::Off, text::NO_FOLD),
    };
    let crease = state.kind == Kind::Crease;
    let flip_look = on(waiting.is_some() && !crease, FreeLook::Plain);
    let flip_tip = if crease { text::CREASE_NO_SIDE } else { text::OTHER_SIDE_TIP };
    let several = proposal.is_some_and(Result::is_ok) && offered.len() > 1;
    let flaps_open = matches!(open, Some(Menu::Flaps(_)));
    let flaps_look = on(several, if flaps_open { FreeLook::Chosen } else { FreeLook::Plain });
    let flaps_tip = if several { text::FLAPS_TIP } else { text::ONE_FLAP };
    let nearest = proposal.and_then(|proposal| proposal.as_ref().err()).and_then(|refusal| refusal.instead);
    let nearest_tip = match proposal {
        Some(Err(_)) if nearest.is_some() => text::NEAREST_TIP,
        Some(Err(_)) => text::NEAREST_NONE,
        Some(Ok(_)) | None => text::NEAREST_NOT_NEEDED,
    };
    let button = |id: &'static str, label: &'static str, glyph, look, tip, opens| Tool {
        id: TestId::new(id),
        label,
        other_labels: &[],
        key: None,
        glyph,
        look,
        opens,
        tip,
        group: 0,
    };
    let line = waiting.map(|(line, _)| line);
    vec![
        (
            Tool {
                other_labels: &text::COMMITS,
                ..button("fold-commit", text::commit(state.kind, both), Glyph::Commit, commit_look, commit_tip, false)
            },
            Some(Does::Act(Act::Fold)),
        ),
        (
            button(
                "fold-cancel",
                text::CANCEL,
                Glyph::Cancel,
                on(line.is_some() || choosing_a_line(state), FreeLook::Plain),
                text::CANCEL_TIP,
                false,
            ),
            Some(Does::Act(Act::Cancel)),
        ),
        (
            button("fold-flip", text::OTHER_SIDE, Glyph::OtherSide, flip_look, flip_tip, false),
            Some(Does::Act(Act::Flip)),
        ),
        (
            button("fold-flaps", text::FLAPS, Glyph::Flaps, flaps_look, flaps_tip, true),
            line.map(|line| Does::Toggle(Menu::Flaps(line))),
        ),
        (
            Tool {
                group: 1,
                ..button(
                    "fold-nearest",
                    text::NEAREST,
                    Glyph::Nearest,
                    on(nearest.is_some(), FreeLook::Plain),
                    nearest_tip,
                    false,
                )
            },
            Some(Does::Act(Act::Nearest)),
        ),
    ]
}

/// The lines of a pair of "Align" show for the player to take one (D112):
/// the line's row shows, with "Cancel" alone on, where it will stay when a
/// line is taken.
fn choosing_a_line(state: &FoldState) -> bool {
    matches!(state.action, Action::Aligning(Aligning::Choosing(_)))
}

/// The form of the top row in the view of `frame`: every tool if they fit.
pub(super) fn form(ui: &Ui, frame: &ScreenFrame<'_, FoldTab>, state: &FoldState) -> Form {
    let full = top_row(state, Form::Full, None, None);
    let tools: Vec<Tool<'_>> = full.into_iter().map(|(tool, _)| tool).collect();
    if tools::fit_in_one_line(ui, frame.view.rect, &tools) { Form::Full } else { Form::Compact }
}

/// Every text the note of the Fold step says, for the height it keeps,
/// and `carried`, the help line of a held point, which stands in the
/// note's place while the point is held (D116, D121).
fn notes(carried: &str) -> Vec<&str> {
    let actions = FoldTool::ALL.into_iter().flat_map(|tool| Kind::ALL.map(|kind| text::tool_action(tool, kind)));
    actions.chain([carried]).collect()
}

/// The rows of the Fold step, and the lists their buttons open.
#[allow(clippy::too_many_arguments)]
pub(super) fn tool_row(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    waiting: Option<(Waiting, &Proposal)>,
    offered: &[Choice],
    moves: &[Offered],
    shown: usize,
    keys: Keys,
) -> Row {
    let open = match state.action {
        Action::Choosing(menu) => Some(menu),
        _ => None,
    };
    let form = form(ui, frame, state);
    let line = waiting.map(|(line, _)| line);
    let top = top_row(state, form, line, open);
    let below = line_row(state, waiting, offered, open);
    // The longest help line of a held point: a corner that would land on
    // a crease, through a crossing of creases, with "Crease" chosen.
    let button = text::commit(Kind::Crease, true);
    let carried = text::carry_lands(true, true, Some(LandmarkKind::CreaseCrossing), Kind::Crease, button);
    let notes = notes(&carried);
    let rows = Rows {
        top: top.iter().map(|(tool, _)| tool.clone()).collect(),
        note: text::tool_action(state.tool, state.kind),
        notes: &notes,
        line: below.iter().map(|(tool, _)| tool.clone()).collect(),
        waits: waiting.is_some() || choosing_a_line(state),
        open: open.map(|menu| menu.opener()),
        below: line.map_or(0.0, |line| room_below(ui, line.draft, frame.view.rect.width())),
    };
    let drawn = tools::draw(ui, frame, &rows);
    let pressed = match drawn.pressed {
        Some(Pressed::Top(at)) => top.get(at).and_then(|(_, does)| *does),
        Some(Pressed::Line(at)) => below.get(at).and_then(|(_, does)| *does),
        None => None,
    };
    let mut command = pressed.and_then(|does| match does {
        Does::Toggle(menu) => {
            let is_open = open.is_some_and(|open| std::mem::discriminant(&open) == std::mem::discriminant(&menu));
            Some(Command::Menu((!is_open).then_some(menu)))
        }
        Does::Act(Act::Tool(tool)) => Some(Command::Tool(tool)),
        Does::Act(Act::Kind(kind)) => Some(Command::Kind(kind)),
        Does::Act(Act::Mirror(on)) => Some(Command::Mirror(on)),
        Does::Act(Act::Cancel) => Some(Command::Cancel),
        Does::Act(Act::Flip) => Some(Command::Flip),
        Does::Act(Act::Fold) => match waiting {
            Some((_, Ok(offer))) => Some(Command::Fold { steps: offer.steps.clone(), keep: shown }),
            _ => None,
        },
        Does::Act(Act::Nearest) => match waiting {
            Some((_, Err(refusal))) => {
                refusal.instead.map(|line| Command::Line(Draft::Free { from: line.point(), to: line.at(NEAREST_LINE) }))
            }
            _ => None,
        },
    });
    // The keys of the tools, the kinds and the moves (row 96).
    command = command.or(keys.tool.map(Command::Tool)).or(keys.kind.map(Command::Kind)).or_else(|| {
        let (_, opens) = moves_button(&state.action, line, open);
        keys.moves.then_some(Command::Menu(Some(opens)))
    });
    // A list stays open only under its button, on: one whose choices went
    // away closes, and so do the lists of the compact row in a view made
    // wide, which shows the tools side by side.
    if open.is_some() && drawn.opener.is_none() {
        command = command.or(Some(Command::Menu(None)));
    }
    let from_list = open.zip(drawn.opener).map(|(menu, opener)| {
        // A list opens right under its button, over the note and the line's
        // row if need be, whose buttons are off while it is open (D88, request
        // 161). It never covers its button or the row above it.
        let free = drawn.places.free;
        let lists = Rect::from_min_max(egui::pos2(free.left(), opener.bottom()), free.max);
        list_of(ui, state, menu, opener, lists, moves, offered, keys)
    });
    let (chosen, hovered, detail) = from_list.unwrap_or((None, None, None));
    let note = Some(drawn.places.note);
    Row { command: command.or(chosen), hovered, detail, told: drawn.told, free: drawn.places.free, note }
}

/// The open list `menu` under its button at `opener`, inside `lists`: what
/// it chose, the pick under the pointer and the second line for the hint.
#[allow(clippy::too_many_arguments)]
fn list_of(
    ui: &mut Ui,
    state: &FoldState,
    menu: Menu,
    opener: Rect,
    lists: Rect,
    moves: &[Offered],
    offered: &[Choice],
    keys: Keys,
) -> (Option<Command>, Option<Pick>, Option<&'static str>) {
    match menu {
        Menu::Moves(behind) => {
            let line = behind.waiting();
            // The engine answers for a fold line; without one, or for a
            // crease, each move says what it needs (request 160).
            let not_yet;
            let moves = match line {
                Some(_) if state.kind != Kind::Crease => moves,
                _ => {
                    not_yet = propose::not_yet(state.kind);
                    &not_yet
                }
            };
            let picked = move_list::show(ui, lists, state, line, opener, moves, keys.arrow);
            (picked.command, picked.hovered, picked.detail)
        }
        _ => {
            let (command, hovered) = menu_list(ui, lists, state, menu, opener, offered);
            (command, hovered, None)
        }
    }
}

fn kind_id(kind: Kind) -> TestId {
    TestId::new(match kind {
        Kind::Valley => "direction-valley",
        Kind::Mountain => "direction-mountain",
        Kind::Crease => "direction-crease",
    })
}

/// The list a button of the rows opens, under it. Test names:
/// `tool-choice-N`, `advanced-choice-N`, `kind-choice-N`, `flap-choice-N`.
fn menu_list(
    ui: &mut Ui,
    within: Rect,
    state: &FoldState,
    menu: Menu,
    opener: Rect,
    offered: &[Choice],
) -> (Option<Command>, Option<Pick>) {
    let total = offered.iter().map(|choice| choice.run.first + choice.run.count).max().unwrap_or(0);
    let flap_labels: Vec<String> =
        offered.iter().map(|choice| text::flap_choice(choice.run, total, state.side, choice.area)).collect();
    let chosen_flaps = match menu {
        Menu::Flaps(Waiting { pick: Pick { flaps: FlapPick::Run(run), .. }, .. }) => {
            offered.iter().position(|choice| choice.run == run)
        }
        _ => None,
    };
    let (name, title, labels, selected): (&'static str, &str, Vec<&str>, Option<usize>) = match menu {
        Menu::Tool => {
            ("tool-choice", text::TOOL, text::TOOLS.to_vec(), FoldTool::ALL.iter().position(|&tool| tool == state.tool))
        }
        Menu::Advanced => (
            "advanced-choice",
            text::ADVANCED_TITLE,
            text::ADVANCED_TOOLS.to_vec(),
            FoldTool::ADVANCED.iter().position(|&tool| tool == state.tool),
        ),
        Menu::Kind(_) => {
            ("kind-choice", text::KIND, text::KINDS.to_vec(), Kind::ALL.iter().position(|&kind| kind == state.kind))
        }
        Menu::Flaps(_) => {
            ("flap-choice", text::FLAPS_TITLE, flap_labels.iter().map(String::as_str).collect(), chosen_flaps)
        }
        // The list of moves is drawn by `move_list`, that of a bend's flaps
        // by the Shape step.
        Menu::Moves(_) | Menu::BendFlaps { .. } => return (None, None),
    };
    let choice = tools::list(ui, name, within, opener, title, &labels, selected);
    let command = match (choice.chosen, menu) {
        (Some(index), Menu::Tool) => FoldTool::ALL.get(index).map(|&tool| Command::Tool(tool)),
        (Some(index), Menu::Advanced) => FoldTool::ADVANCED.get(index).map(|&tool| Command::Tool(tool)),
        (Some(index), Menu::Kind(_)) => Kind::ALL.get(index).map(|&kind| Command::Kind(kind)),
        (Some(index), Menu::Flaps(_)) => offered.get(index).map(|choice| Command::Flaps(choice.run)),
        (Some(_), Menu::Moves(_) | Menu::BendFlaps { .. }) => None,
        (None, _) => choice.beside.then_some(Command::Menu(None)),
    };
    let hovered = match menu {
        Menu::Flaps(line) => {
            let run = choice.hovered.and_then(|index| offered.get(index)).map(|choice| choice.run);
            run.map(|run| line.pick.with_flaps(FlapPick::Run(run)))
        }
        Menu::Tool | Menu::Advanced | Menu::Kind(_) | Menu::Moves(_) | Menu::BendFlaps { .. } => None,
    };
    (command, hovered)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind of fold is in sight (rows 97, 98): the button of the
    /// moves is in the top row whatever the state, off with its reason
    /// while no line waits.
    #[test]
    fn the_moves_are_always_in_the_top_row() {
        let state = FoldState::default();
        for form in [Form::Full, Form::Compact] {
            let row = top_row(&state, form, None, None);
            let (moves, does) = row.iter().find(|(tool, _)| tool.id.as_str() == "fold-move").expect("in the row");
            assert_eq!((moves.look, does.is_some()), (FreeLook::Plain, true), "on without a line (request 160)");
        }
    }
}
