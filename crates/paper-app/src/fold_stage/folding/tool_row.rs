//! The tool row of the Fold step: the tools while the player chooses a
//! line, what to do with a line that waits, and the lists its buttons open.

use egui::{Pos2, Ui};

use crate::fold_stage::move_list::{self, FlapsEntry};
use crate::fold_stage::propose::{Choice, Draft, FlapPick, Kind, Offered, Pick, Proposal};
use crate::fold_stage::{Action, Command, FoldState, FoldTab, FoldTool, Menu, Turn, Turning, Waiting, text};
use crate::screen::{PanelAreas, ScreenFrame};
use crate::ui::registry::TestId;
use crate::ui::theme;
use crate::ui::widgets;

/// The length of the free line that stands for the nearest line the engine
/// offers, in metres. Only its direction matters.
const NEAREST_LINE: f64 = 0.1;

/// What the tool row asks for, and the choice of flaps or the move under
/// the pointer.
pub(super) struct Row {
    pub(super) command: Option<Command>,
    pub(super) hovered: Option<Pick>,
}

/// The tool row: the tools while the player chooses a line, and what to do
/// with the line once it waits.
///
/// While a fold turns into place the tools take no press and show it: the
/// button "Fold" has just made way for them, and a second click on its
/// place is not meant for the tool that now lies there.
pub(super) fn tool_row(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    waiting: Option<(Waiting, &Proposal)>,
    offered: &[Choice],
    moves: &[Offered],
    shown: usize,
) -> Row {
    let narrow = matches!(frame.areas.panels, PanelAreas::Sheet { .. });
    let settled = !matches!(state.turning, Some(Turning { turn: Turn::Fold { .. }, .. }));
    let open = match state.action {
        Action::Choosing(menu) => Some(menu),
        _ => None,
    };
    // The button that opened the list, which stands over it.
    let mut opener = None;
    let command = widgets::tool_row(ui, "fold-tools", frame.areas.tool_row, |ui| {
        let mut command = None;
        let button =
            |ui: &mut Ui, id: TestId, label: &str, selected: bool| widgets::tool_button(ui, id, label, selected, true);
        // The button of the list of moves (D56). On a phone it is "More":
        // the list holds the flaps too, which have no room for a button.
        // Returns the press and, while its list is open, where it stands.
        let moves_button = |ui: &mut Ui, line: Waiting| {
            if moves.is_empty() {
                return (None, None);
            }
            let label = if narrow { text::MORE } else { text::move_name(line.pick.how) };
            let is_open = matches!((open, narrow), (Some(Menu::Moves(_)), _) | (Some(Menu::Flaps(_)), true));
            let response = button(ui, TestId::new("fold-move"), label, is_open).on_hover_text(text::MOVES_TIP);
            let pressed = response.clicked().then_some(Command::Menu((!is_open).then_some(Menu::Moves(line))));
            (pressed, is_open.then_some(response.rect))
        };
        match waiting {
            Some((line, Ok(offer))) => {
                let commit =
                    if narrow { text::commit(state.kind, 1) } else { text::commit(state.kind, offer.steps.len()) };
                if button(ui, TestId::new("fold-commit"), commit, true).on_hover_text(text::COMMIT_TIP).clicked() {
                    command = Some(Command::Fold { steps: offer.steps.clone(), keep: shown });
                }
                if button(ui, TestId::new("fold-cancel"), text::CANCEL, false).clicked() {
                    command = Some(Command::Cancel);
                }
                let other_side = if narrow { text::OTHER_SIDE_SHORT } else { text::OTHER_SIDE };
                if state.kind != Kind::Crease
                    && button(ui, TestId::new("fold-flip"), other_side, false)
                        .on_hover_text(text::OTHER_SIDE_TIP)
                        .clicked()
                {
                    command = Some(Command::Flip);
                }
                if offered.len() > 1 && !narrow {
                    let chosen = text::flaps(offer.flaps.chosen, offer.flaps.total, state.side);
                    let is_open = matches!(open, Some(Menu::Flaps(_)));
                    let flaps = button(ui, TestId::new("fold-flaps"), &chosen, is_open).on_hover_text(text::FLAPS_TIP);
                    if flaps.clicked() {
                        command = Some(Command::Menu((!is_open).then_some(Menu::Flaps(line))));
                    }
                    if is_open {
                        opener = Some(flaps.rect);
                    }
                }
                let (pressed, open_at) = moves_button(ui, line);
                (command, opener) = (pressed.or(command), open_at.or(opener));
            }
            Some((line, Err(refusal))) => {
                let nearest = if narrow { text::NEAREST_SHORT } else { text::NEAREST };
                if let Some(line) = refusal.instead
                    && button(ui, TestId::new("fold-nearest"), nearest, true).on_hover_text(text::NEAREST_TIP).clicked()
                {
                    command = Some(Command::Line(Draft::Free { from: line.point(), to: line.at(NEAREST_LINE) }));
                }
                if button(ui, TestId::new("fold-cancel"), text::CANCEL, false).clicked() {
                    command = Some(Command::Cancel);
                }
                let other_side = if narrow { text::OTHER_SIDE_SHORT } else { text::OTHER_SIDE };
                if button(ui, TestId::new("fold-flip"), other_side, false).clicked() {
                    command = Some(Command::Flip);
                }
                let (pressed, open_at) = moves_button(ui, line);
                (command, opener) = (pressed.or(command), open_at.or(opener));
            }
            None if narrow => {
                let is_open = matches!(open, Some(Menu::Tool));
                let tool = widgets::tool_button(ui, TestId::new("tool-menu"), text::tool(state.tool), is_open, settled);
                if tool.clicked() {
                    command = Some(Command::Menu((!is_open).then_some(Menu::Tool)));
                }
                if is_open {
                    opener = Some(tool.rect);
                }
            }
            None => {
                for tool in FoldTool::ALL {
                    let response =
                        widgets::tool_button(ui, tool.test_id(), text::tool(tool), state.tool == tool, settled);
                    if response.on_hover_text(text::tool_tip(tool)).clicked() {
                        command = Some(Command::Tool(tool));
                    }
                }
            }
        }
        // On a phone a line that waits has the row to itself: its buttons
        // fill it. The kind and "Mirror" are set before the line is chosen.
        if narrow && waiting.is_some() {
            return command;
        }
        widgets::tool_gap(ui);
        if narrow {
            let is_open = matches!(open, Some(Menu::Kind(_)));
            let kind = button(ui, TestId::new("kind-menu"), text::kind(state.kind), is_open);
            if kind.clicked() {
                let line = waiting.map(|(line, _)| line);
                command = Some(Command::Menu((!is_open).then_some(Menu::Kind(line))));
            }
            if is_open {
                opener = Some(kind.rect);
            }
        } else {
            for kind in Kind::ALL {
                let response = button(ui, kind_id(kind), text::kind(kind), state.kind == kind);
                if response.on_hover_text(text::kind_tip(kind)).clicked() {
                    command = Some(Command::Kind(kind));
                }
            }
            widgets::tool_gap(ui);
        }
        let mut mirror = state.mirror;
        if widgets::toggle(ui, TestId::new("fold-mirror"), text::MIRROR, &mut mirror)
            .on_hover_text(text::MIRROR_TIP)
            .changed()
        {
            command = Some(Command::Mirror(mirror));
        }
        command
    });
    let from_list = open.map(|menu| match (menu, waiting) {
        (Menu::Moves(line), Some((_, proposal))) => {
            let chosen = match proposal {
                Ok(offer) if narrow && offered.len() > 1 => {
                    Some(text::flaps(offer.flaps.chosen, offer.flaps.total, state.side))
                }
                _ => None,
            };
            let flaps = chosen.as_deref().map(|chosen| FlapsEntry { chosen });
            let picked = move_list::show(ui, frame, state, line, opener, moves, flaps);
            Row { command: picked.command, hovered: picked.hovered }
        }
        _ => menu_list(ui, frame, state, menu, opener, offered),
    });
    let (chosen, hovered) = from_list.map_or((None, None), |list| (list.command, list.hovered));
    Row { command: command.or(chosen), hovered }
}

fn kind_id(kind: Kind) -> TestId {
    TestId::new(match kind {
        Kind::Valley => "direction-valley",
        Kind::Mountain => "direction-mountain",
        Kind::Crease => "direction-crease",
    })
}

/// The list a button of the tool row opens, above the row. Test names:
/// `tool-choice-N`, `kind-choice-N`, `flap-choice-N`.
fn menu_list(
    ui: &mut Ui,
    frame: &ScreenFrame<'_, FoldTab>,
    state: &FoldState,
    menu: Menu,
    opener: Option<egui::Rect>,
    offered: &[Choice],
) -> Row {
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
        Menu::Tool => (
            "tool-choice",
            text::TOOL,
            FoldTool::ALL.iter().map(|&tool| text::tool(tool)).collect(),
            FoldTool::ALL.iter().position(|&tool| tool == state.tool),
        ),
        Menu::Kind(_) => (
            "kind-choice",
            text::KIND,
            Kind::ALL.iter().map(|&kind| text::kind(kind)).collect(),
            Kind::ALL.iter().position(|&kind| kind == state.kind),
        ),
        Menu::Flaps(_) => {
            ("flap-choice", text::FLAPS_TITLE, flap_labels.iter().map(String::as_str).collect(), chosen_flaps)
        }
        // The list of moves is drawn by `move_list`.
        Menu::Moves(_) => return Row { command: None, hovered: None },
    };
    // The list stands on the hint line, over the button that opened it,
    // and inside the window.
    let height = labels.len() as f32 * widgets::metrics(ui).control_height + theme::TEXT_SMALL + 4.0 * theme::SPACE_1;
    let width = theme::MENU_WIDTH + 2.0 * theme::SPACE_1;
    let row = frame.areas.tool_row;
    let button = opener.unwrap_or(row);
    let left = button.left().min(row.right() - width).max(row.left());
    let at = Pos2::new(left, (frame.areas.hint.top() - height).max(frame.view.rect.top()));
    let list = egui::Rect::from_min_size(at, egui::vec2(width, height));
    let choice = widgets::choice_list_with(ui, name, at, title, &labels, selected);
    let beside = ui.input(|input| {
        input.pointer.any_pressed()
            && input.pointer.press_origin().is_some_and(|at| !list.contains(at) && !button.contains(at))
    });
    let command = match (choice.chosen, menu) {
        (Some(index), Menu::Tool) => FoldTool::ALL.get(index).map(|&tool| Command::Tool(tool)),
        (Some(index), Menu::Kind(_)) => Kind::ALL.get(index).map(|&kind| Command::Kind(kind)),
        (Some(index), Menu::Flaps(_)) => offered.get(index).map(|choice| Command::Flaps(choice.run)),
        (Some(_), Menu::Moves(_)) => None,
        (None, _) => beside.then_some(Command::Menu(None)),
    };
    let hovered = match menu {
        Menu::Flaps(line) => {
            let run = choice.hovered.and_then(|index| offered.get(index)).map(|choice| choice.run);
            run.map(|run| line.pick.with_flaps(FlapPick::Run(run)))
        }
        Menu::Tool | Menu::Kind(_) | Menu::Moves(_) => None,
    };
    Row { command, hovered }
}
