//! Questions and notices: the dialogs that dim everything behind them, and
//! the notice strip the player can dismiss.

use egui::{Align2, CornerRadius, FontId, Id, Pos2, Rect, Stroke, Ui, UiBuilder, Vec2};

use super::base::metrics;
use super::buttons::{Look, button};
use super::prose::{Tone, panel_title, paragraph, verdict};
use super::surfaces::{paper_frame, paper_sense};
use crate::ui::registry::{self, TestId};
use crate::ui::theme::{self, Metrics};

/// A card in the middle of the window with a title, any content and one
/// button that closes it, such as the About panel. Everything behind it is
/// dimmed and takes no input. Escape and a click beside the card close it
/// too. Returns true in the frame the player closes it. Test names: the
/// button `<name>-close`, the place beside the card `<name>-beside`.
pub fn info_dialog(ui: &mut Ui, name: &'static str, title: &str, close: &str, contents: impl FnOnce(&mut Ui)) -> bool {
    let metrics = metrics(ui);
    let screen = ui.ctx().content_rect();
    let width = dialog_width(screen);
    let id = Id::unique(name);
    let area = egui::Modal::default_area(id).fade_in(false);
    let modal = egui::Modal::new(id).area(area).backdrop_color(theme::BACKDROP_DIM).frame(paper_frame());
    let shown = modal.show(ui.ctx(), |ui| {
        ui.set_width(width);
        // Leave room for the title, the button and the margins.
        let body = (screen.height() - 6.0 * theme::SPACE_6 - 2.0 * metrics.control_height).max(metrics.control_height);
        panel_title(ui, title);
        egui::ScrollArea::vertical().id_salt(name).max_height(body).auto_shrink([false, false]).show(ui, contents);
        ui.add_space(theme::SPACE_2);
        let size = Vec2::new(ui.available_width(), metrics.control_height);
        button(ui, TestId::prefixed(name, "close"), close, Look::Primary, true, size).clicked()
    });
    registry::record_surface(ui.ctx(), shown.response.rect);
    registry::record_backdrop(ui.ctx(), name, &shown.response);
    registry::record_dialog(ui.ctx());
    shown.inner || shown.should_close()
}

/// What a [`notice`] says and offers: its text, a button that does
/// something about it if any (such as "Show the folder"), and the button
/// that dismisses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoticeText<'a> {
    pub text: &'a str,
    pub action: Option<&'a str>,
    pub dismiss: &'a str,
}

/// The button of a [`notice`] the player pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeAnswer {
    Action,
    Dismiss,
}

/// A calm notice the player can dismiss, such as the warning that the
/// browser draws without the graphics card: its text with its buttons at
/// the right. It fills `bar`, a strip of the layout that is its own
/// ([`Layout::notice_bar`](crate::ui::layout::Layout)), with the text and
/// the buttons in `content`, which is [`notice_height`] high. Returns the
/// button the player pressed in this frame. Test names: `<name>` for the
/// strip, `<name>-action` and `<name>-dismiss` for its buttons.
pub fn notice(ui: &mut Ui, name: &'static str, bar: Rect, content: Rect, says: NoticeText<'_>) -> Option<NoticeAnswer> {
    let metrics = metrics(ui);
    let painter = ui.painter();
    painter.rect_filled(bar, CornerRadius::ZERO, theme::PAPER);
    painter.hline(bar.x_range(), bar.bottom() - theme::HAIRLINE / 2.0, Stroke::new(theme::HAIRLINE, theme::GRID));
    registry::record_surface(ui.ctx(), bar);
    ui.interact(bar, Id::unique(name).with("background"), paper_sense());
    let parts = notice_parts(ui.ctx(), metrics, content.width(), says);
    let text_top = content.center().y - parts.text.size().y / 2.0;
    painter.galley(Pos2::new(content.left(), text_top), parts.text, theme::PENCIL);
    let place =
        Rect::from_center_size(Pos2::new(content.right() - parts.buttons.x / 2.0, content.center().y), parts.buttons);
    let mut child = ui.new_child(
        UiBuilder::new().id_salt(name).max_rect(place).layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = theme::SPACE_2;
    let look = Look::Tool { selected: false };
    let height = Vec2::new(0.0, metrics.control_height);
    // Right to left: the button that dismisses stands at the right end.
    let dismissed = button(&mut child, TestId::prefixed(name, "dismiss"), says.dismiss, look, true, height).clicked();
    let acted = says.action.is_some_and(|action| {
        button(&mut child, TestId::prefixed(name, "action"), action, look, true, height).clicked()
    });
    registry::record_rect(ui, TestId::new(name), bar);
    match (acted, dismissed) {
        (true, _) => Some(NoticeAnswer::Action),
        (false, true) => Some(NoticeAnswer::Dismiss),
        (false, false) => None,
    }
}

/// How high the text and buttons of a [`notice`] are in a place `width`
/// points wide: the text wraps beside the buttons.
pub fn notice_height(ctx: &egui::Context, metrics: Metrics, width: f32, says: NoticeText<'_>) -> f32 {
    let parts = notice_parts(ctx, metrics, width, says);
    parts.text.size().y.max(parts.buttons.y).ceil()
}

/// The wrapped text of a [`notice`] and the size of its row of buttons.
struct NoticeParts {
    text: std::sync::Arc<egui::Galley>,
    buttons: Vec2,
}

fn notice_parts(ctx: &egui::Context, metrics: Metrics, width: f32, says: NoticeText<'_>) -> NoticeParts {
    let font = FontId::proportional(theme::TEXT_BODY);
    ctx.fonts_mut(|fonts| {
        let mut button = |label: &str| fonts.layout_no_wrap(label.to_owned(), font.clone(), theme::INK).size().x;
        let dismiss = button(says.dismiss) + 2.0 * metrics.button_padding;
        let action = says.action.map_or(0.0, |action| button(action) + 2.0 * metrics.button_padding + theme::SPACE_2);
        let buttons = Vec2::new(dismiss + action, metrics.control_height);
        let text_width = (width - buttons.x - theme::SPACE_3).max(0.0);
        NoticeParts { text: fonts.layout(says.text.to_owned(), font, theme::PENCIL, text_width), buttons }
    })
}

/// The width of a dialog's content in a window of `screen`: a card's, or
/// less in a narrow window, and never below nothing.
fn dialog_width(screen: Rect) -> f32 {
    theme::CARD_WIDTH.min(screen.width() - 4.0 * theme::SPACE_4).max(0.0)
}

/// The player's answer to a [`confirm_dialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Confirm,
    Cancel,
}

/// A question the player must answer before going on, such as whether to
/// discard the later steps (D18 "Undo"). Everything behind it is dimmed and
/// takes no input. Call it every frame while the question is open; it
/// returns the answer in the frame it is given, and call it before the
/// screen reads the keyboard: Enter confirms, and the dialog takes Enter
/// and Escape out of the frame's input, so that the screen behind it does
/// not act on them too. Escape and a click beside
/// the dialog cancel. Test names: `<name>-confirm` and `<name>-cancel`, and
/// `<name>-beside` for the place beside the dialog.
pub fn confirm_dialog(ui: &mut Ui, name: &'static str, question: &str, confirm: &str, cancel: &str) -> Option<Answer> {
    let metrics = metrics(ui);
    let width = dialog_width(ui.ctx().content_rect());
    let id = Id::unique(name);
    let area = egui::Modal::default_area(id).fade_in(false);
    let modal = egui::Modal::new(id).area(area).backdrop_color(theme::BACKDROP_DIM).frame(paper_frame());
    let shown = modal.show(ui.ctx(), |ui| {
        ui.set_width(width);
        paragraph(ui, question);
        ui.add_space(theme::SPACE_2);
        ui.horizontal(|ui| {
            let size = Vec2::new((ui.available_width() - ui.spacing().item_spacing.x) / 2.0, metrics.control_height);
            let look = Look::Tool { selected: false };
            let cancelled = button(ui, TestId::prefixed(name, "cancel"), cancel, look, true, size).clicked();
            let confirmed = button(ui, TestId::prefixed(name, "confirm"), confirm, Look::Primary, true, size).clicked();
            match (confirmed, cancelled) {
                (true, _) => Some(Answer::Confirm),
                (false, true) => Some(Answer::Cancel),
                (false, false) => None,
            }
        })
        .inner
    });
    registry::record_surface(ui.ctx(), shown.response.rect);
    registry::record_backdrop(ui.ctx(), name, &shown.response);
    registry::record_dialog(ui.ctx());
    // The question owns Enter and Escape: Enter confirms, Escape cancels,
    // and whatever reads the keys after this call in the frame does not
    // see them. A button that has the focus has taken its Enter already.
    let (enter, escape) = ui.input_mut(|input| {
        let none = egui::Modifiers::NONE;
        (input.consume_key(none, egui::Key::Enter), input.consume_key(none, egui::Key::Escape))
    });
    shown
        .inner
        .or_else(|| (shown.should_close() || escape).then_some(Answer::Cancel))
        .or_else(|| enter.then_some(Answer::Confirm))
}

/// What a [`name_dialog`] asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameQuestion<'a> {
    pub title: &'a str,
    /// What is wrong with the name in the field, shown under it.
    pub problem: Option<&'a str>,
    /// The most characters the field takes.
    pub max_chars: usize,
    pub confirm: &'a str,
    pub cancel: &'a str,
}

/// A question that asks for a name, such as "Rename the plane": a title, a
/// field with `value`, which has the keyboard focus while nothing else in
/// the dialog has it, the problem with the name if any, and two buttons.
/// Everything behind it is dimmed and takes no input. Call it every frame
/// while it is open, before the screen reads the keyboard: Enter confirms,
/// also in the field; Escape and a click beside the dialog cancel. Returns
/// the answer in the frame it is given; whether a confirmed name is good is
/// the caller's to decide. Test names: `<name>-field`, `<name>-confirm`,
/// `<name>-cancel` and `<name>-beside`.
pub fn name_dialog(ui: &mut Ui, name: &'static str, value: &mut String, question: NameQuestion<'_>) -> Option<Answer> {
    let metrics = metrics(ui);
    let width = dialog_width(ui.ctx().content_rect());
    let id = Id::unique(name);
    let area = egui::Modal::default_area(id).fade_in(false);
    let modal = egui::Modal::new(id).area(area).backdrop_color(theme::BACKDROP_DIM).frame(paper_frame());
    let shown = modal.show(ui.ctx(), |ui| {
        ui.set_width(width);
        panel_title(ui, question.title);
        let field = egui::TextEdit::singleline(value)
            .id(id.with("field"))
            .font(FontId::proportional(theme::TEXT_BODY))
            .text_color(theme::INK)
            .char_limit(question.max_chars)
            .min_size(Vec2::new(0.0, metrics.control_height))
            .align(Align2::LEFT_CENTER)
            // A box with an ink line, as a tool button is. The blinking
            // cursor shows that it has the keyboard.
            .frame(
                egui::Frame::NONE
                    .stroke(Stroke::new(theme::HAIRLINE, theme::INK))
                    .corner_radius(CornerRadius::same(theme::CORNER))
                    .inner_margin(egui::Margin::symmetric(theme::SPACE_2 as i8, 0)),
            )
            .desired_width(f32::INFINITY);
        let response = ui.add(field);
        if ui.memory(|memory| memory.focused().is_none()) {
            response.request_focus();
        }
        registry::record(ui, TestId::prefixed(name, "field"), &response, true);
        if let Some(problem) = question.problem {
            verdict(ui, problem, Tone::Problem);
        }
        ui.add_space(theme::SPACE_2);
        ui.horizontal(|ui| {
            let size = Vec2::new((ui.available_width() - ui.spacing().item_spacing.x) / 2.0, metrics.control_height);
            let look = Look::Tool { selected: false };
            let cancelled = button(ui, TestId::prefixed(name, "cancel"), question.cancel, look, true, size).clicked();
            let confirmed =
                button(ui, TestId::prefixed(name, "confirm"), question.confirm, Look::Primary, true, size).clicked();
            match (confirmed, cancelled) {
                (true, _) => Some(Answer::Confirm),
                (false, true) => Some(Answer::Cancel),
                (false, false) => None,
            }
        })
        .inner
    });
    registry::record_surface(ui.ctx(), shown.response.rect);
    registry::record_backdrop(ui.ctx(), name, &shown.response);
    registry::record_dialog(ui.ctx());
    // As in `confirm_dialog`. The field leaves Enter in the input.
    let (enter, escape) = ui.input_mut(|input| {
        let none = egui::Modifiers::NONE;
        (input.consume_key(none, egui::Key::Enter), input.consume_key(none, egui::Key::Escape))
    });
    shown
        .inner
        .or_else(|| (shown.should_close() || escape).then_some(Answer::Cancel))
        .or_else(|| enter.then_some(Answer::Confirm))
}
