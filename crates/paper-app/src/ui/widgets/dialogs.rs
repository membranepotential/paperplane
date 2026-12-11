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
        // The body is `body` high from the first frame on. An anchored
        // area lays its content out in last frame's size, so a scroll area
        // that fills what is available grew frame by frame, re-centred
        // each time, until it reached `body`.
        ui.allocate_ui(Vec2::new(ui.available_width(), body), |ui| {
            egui::ScrollArea::vertical().id_salt(name).max_height(body).auto_shrink([false, false]).show(ui, contents);
        });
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
    let replies = Replies { confirm, cancel, other: None };
    // Without another button no reply is the other.
    question_dialog(ui, name, question, replies).map(|reply| match reply {
        Reply::Confirm => Answer::Confirm,
        Reply::Cancel | Reply::Other => Answer::Cancel,
    })
}

/// The buttons of a [`question_dialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replies<'a> {
    pub confirm: &'a str,
    pub cancel: &'a str,
    /// A third way, such as "Save mine first" before another plane replaces
    /// one with unsaved changes: its test name's end and its label. It
    /// stands as wide as the dialog above the other two.
    pub other: Option<(&'static str, &'a str)>,
}

/// The player's answer to a [`question_dialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Confirm,
    /// The third button of [`Replies::other`].
    Other,
    Cancel,
}

/// A [`confirm_dialog`] that may offer a third way besides confirming and
/// cancelling ([`Replies::other`]). Enter confirms, Escape and a click
/// beside it cancel, as there. Test names: `<name>-confirm`,
/// `<name>-cancel`, `<name>-<other>` and `<name>-beside`.
pub fn question_dialog(ui: &mut Ui, name: &'static str, question: &str, replies: Replies<'_>) -> Option<Reply> {
    let metrics = metrics(ui);
    let width = dialog_width(ui.ctx().content_rect());
    let id = Id::unique(name);
    let area = egui::Modal::default_area(id).fade_in(false);
    let modal = egui::Modal::new(id).area(area).backdrop_color(theme::BACKDROP_DIM).frame(paper_frame());
    let shown = modal.show(ui.ctx(), |ui| {
        ui.set_width(width);
        paragraph(ui, question);
        ui.add_space(theme::SPACE_2);
        let look = Look::Tool { selected: false };
        let other = replies.other.is_some_and(|(end, label)| {
            let size = Vec2::new(ui.available_width(), metrics.control_height);
            button(ui, TestId::prefixed(name, end), label, look, true, size).clicked()
        });
        let (confirmed, cancelled) = ui
            .horizontal(|ui| {
                let size =
                    Vec2::new((ui.available_width() - ui.spacing().item_spacing.x) / 2.0, metrics.control_height);
                let cancelled =
                    button(ui, TestId::prefixed(name, "cancel"), replies.cancel, look, true, size).clicked();
                let confirmed =
                    button(ui, TestId::prefixed(name, "confirm"), replies.confirm, Look::Primary, true, size).clicked();
                (confirmed, cancelled)
            })
            .inner;
        match (confirmed, other, cancelled) {
            (true, _, _) => Some(Reply::Confirm),
            (false, true, _) => Some(Reply::Other),
            (false, false, true) => Some(Reply::Cancel),
            (false, false, false) => None,
        }
    });
    registry::record_surface(ui.ctx(), shown.response.rect);
    registry::record_backdrop(ui.ctx(), name, &shown.response);
    registry::record_dialog(ui.ctx());
    let Keys { enter, escape } = answer_keys(ui);
    shown
        .inner
        .or_else(|| (shown.should_close() || escape).then_some(Reply::Cancel))
        .or_else(|| enter.then_some(Reply::Confirm))
}

/// What a [`name_dialog`] asks. `T` is the name as the caller takes it.
pub struct NameQuestion<'a, T> {
    pub title: &'a str,
    /// The name in the field as the caller takes it, or what is wrong with
    /// it, shown under the field. A name with a problem cannot be confirmed.
    pub check: &'a dyn Fn(&str) -> Result<T, &'a str>,
    /// Every problem the dialog can show: the line under the field keeps
    /// the height of the tallest, so that nothing in the dialog moves when
    /// one comes or goes.
    pub problems: &'a [&'a str],
    /// The most characters the field takes.
    pub max_chars: usize,
    pub confirm: &'a str,
    pub cancel: &'a str,
}

impl<T> std::fmt::Debug for NameQuestion<'_, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NameQuestion").field("title", &self.title).finish_non_exhaustive()
    }
}

/// The player's answer to a [`name_dialog`]: a name confirmed is one the
/// check took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named<T> {
    Confirm(T),
    Cancel,
}

impl<T> Named<T> {
    /// The answer without the name, as the log keeps it.
    pub fn answer(&self) -> Answer {
        match self {
            Named::Confirm(_) => Answer::Confirm,
            Named::Cancel => Answer::Cancel,
        }
    }
}

/// A question that asks for a name, such as "Rename the plane": a title, a
/// field with `value`, the problem with the name if any, and two buttons.
/// Everything behind it is dimmed and takes no input.
///
/// In the dialog's first frame the field takes the keyboard focus with all
/// of `value` selected, so that typing replaces a suggested name and Enter
/// takes it; it has the focus again whenever nothing else in the dialog
/// has it. The line under the field keeps the height of the tallest of
/// `question.problems`, whether one shows or none.
///
/// Call it every frame while it is open, before the screen reads the
/// keyboard: Enter confirms, also in the field; Escape and a click beside
/// the dialog cancel. Returns the answer in the frame it is given, and the
/// caller closes the dialog then. The name is checked as the field holds it
/// after the frame's typing: a confirm of a name with a problem, also of
/// one that a key in the frame of Enter made, is no answer, and the dialog
/// stays as it is, with the problem shown. Test names: `<name>-field`,
/// `<name>-confirm`, `<name>-cancel` and `<name>-beside`.
pub fn name_dialog<T>(
    ui: &mut Ui,
    name: &'static str,
    value: &mut String,
    question: NameQuestion<'_, T>,
) -> Option<Named<T>> {
    let metrics = metrics(ui);
    let width = dialog_width(ui.ctx().content_rect());
    let id = Id::unique(name);
    let field_id = id.with("field");
    // Until the field shows with the keyboard, its whole value is selected,
    // so that typing replaces it. It is focused before it is laid out: a
    // field without the focus keeps only the end of a selection. The first
    // frame of a dialog is egui's unseen sizing pass, which may not keep
    // the focus.
    let selected_id = id.with("selected");
    let fresh = ui.data(|data| data.get_temp::<bool>(selected_id)).is_none();
    if fresh {
        let mut state = egui::text_edit::TextEditState::default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(value)));
        state.store(ui.ctx(), field_id);
        ui.memory_mut(|memory| memory.request_focus(field_id));
    }
    let area = egui::Modal::default_area(id).fade_in(false);
    let modal = egui::Modal::new(id).area(area).backdrop_color(theme::BACKDROP_DIM).frame(paper_frame());
    let shown = modal.show(ui.ctx(), |ui| {
        ui.set_width(width);
        panel_title(ui, question.title);
        let field = egui::TextEdit::singleline(value)
            .id(field_id)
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
        if fresh && response.has_focus() && !ui.is_sizing_pass() {
            ui.data_mut(|data| data.insert_temp(selected_id, true));
        }
        registry::record(ui, TestId::prefixed(name, "field"), &response, true);
        // The name as the field holds it now, after this frame's typing.
        let checked = (question.check)(value);
        verdict_in_place(ui, checked.as_ref().err().copied(), question.problems);
        ui.add_space(theme::SPACE_2);
        let good = checked.is_ok();
        let (confirmed, cancelled) = ui
            .horizontal(|ui| {
                let size =
                    Vec2::new((ui.available_width() - ui.spacing().item_spacing.x) / 2.0, metrics.control_height);
                let look = Look::Tool { selected: false };
                let cancelled =
                    button(ui, TestId::prefixed(name, "cancel"), question.cancel, look, true, size).clicked();
                let confirmed =
                    button(ui, TestId::prefixed(name, "confirm"), question.confirm, Look::Primary, good, size)
                        .clicked();
                (confirmed, cancelled)
            })
            .inner;
        (checked, confirmed, cancelled)
    });
    registry::record_surface(ui.ctx(), shown.response.rect);
    registry::record_backdrop(ui.ctx(), name, &shown.response);
    registry::record_dialog(ui.ctx());
    // As in `confirm_dialog`. The field leaves Enter in the input.
    let Keys { enter, escape } = answer_keys(ui);
    let beside = shown.should_close();
    let (checked, confirmed, cancelled) = shown.inner;
    let answer = if cancelled || beside || escape {
        Some(Named::Cancel)
    } else if confirmed || enter {
        checked.ok().map(Named::Confirm)
    } else {
        None
    };
    if answer.is_some() {
        // The dialog closes: the next one starts with its name selected.
        ui.ctx().data_mut(|data| {
            data.remove::<egui::text_edit::TextEditState>(field_id);
            data.remove::<bool>(selected_id);
        });
    }
    answer
}

/// The keys that answer a dialog, taken out of the frame's input.
struct Keys {
    enter: bool,
    escape: bool,
}

/// The dialog owns Enter and Escape: Enter confirms, Escape cancels, and
/// whatever reads the keys after the dialog in the frame does not see them.
/// A button that has the focus has taken its Enter already. A key held
/// down answers once: its repeats are taken but answer nothing, so that an
/// Enter held through one question does not answer the next.
fn answer_keys(ui: &Ui) -> Keys {
    ui.input_mut(|input| {
        let mut keys = Keys { enter: false, escape: false };
        input.events.retain(|event| {
            let egui::Event::Key { key, pressed: true, repeat, modifiers, .. } = event else { return true };
            if !modifiers.matches_logically(egui::Modifiers::NONE) {
                return true;
            }
            let answer = match key {
                egui::Key::Enter => &mut keys.enter,
                egui::Key::Escape => &mut keys.escape,
                _ => return true,
            };
            *answer |= !repeat;
            false
        });
        keys
    })
}

/// A problem in a place under a field that keeps the height of the tallest
/// of `texts` at this width, whether `shown` is one of them or `None`.
fn verdict_in_place(ui: &mut Ui, shown: Option<&str>, texts: &[&str]) {
    let width = ui.available_width();
    let height = texts
        .iter()
        .map(|text| {
            let text = egui::WidgetText::from(egui::RichText::new(*text).family(theme::bold()));
            text.into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::FontSelection::Default).size().y
        })
        .fold(0.0, f32::max);
    ui.allocate_ui(Vec2::new(width, height), |ui| {
        ui.set_min_height(height);
        if let Some(shown) = shown {
            verdict(ui, shown, Tone::Problem);
        }
    });
}
