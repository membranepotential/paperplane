//! The shell's chrome around a screen: the top bar with its menu, the
//! panels the menu opens, the question before the gallery replaces a plane,
//! and the sheet's grip and tabs on a phone.

use egui::{Rect, Ui};

use super::Core;
use super::cover::{Covered, Withheld, chrome_free};
use super::saving;
use crate::fold_stage;
use crate::screen::Request;
use crate::state::{App, Stage};
use crate::throw_stage;
use crate::ui::layout::{Form, Layout, Pull, Sheet};
use crate::ui::registry::{self, TestId};
use crate::ui::text;
use crate::ui::theme;
use crate::ui::widgets::{self, Answer, Icon, Tab};

impl Core {
    /// The question before the gallery replaces a plane with unsaved
    /// changes.
    pub(super) fn ask_to_replace(&mut self, ui: &mut Ui) {
        if self.app.replacing().is_none() {
            return;
        }
        let answer = widgets::confirm_dialog(
            ui,
            "replace-plane",
            &text::replace_plane(self.app.unsaved_changes()),
            text::REPLACE,
            text::KEEP_MINE,
        );
        if let Some(answer) = answer {
            crate::journal::note::answered(ui.ctx(), "replace-plane", answer);
            if let Some(replacement) = self.app.take_replacing()
                && answer == Answer::Confirm
            {
                self.replace(replacement);
            }
            ui.ctx().request_repaint();
        }
    }

    /// The About panel: name and version, what the program draws with, and
    /// the credits with the font's notice and licence.
    pub(super) fn about(&mut self, ui: &mut Ui) {
        if !self.shell.about_open {
            return;
        }
        let graphics = self.graphics.as_ref();
        let log = &self.log.log;
        let closed = widgets::info_dialog(ui, "about", text::ABOUT, text::CLOSE, |ui| {
            widgets::paragraph(ui, &text::name_and_version());
            widgets::paragraph(ui, &text::draws_with(graphics));
            if let Some(line) = crate::journal::text::about_line(log) {
                widgets::paragraph(ui, &line);
            }
            widgets::separator(ui);
            widgets::panel_title(ui, text::CREDITS);
            widgets::paragraph(ui, text::FONT_CREDIT);
            widgets::note(ui, text::FONT_LICENCE_WHERE);
            for paragraph in text::font_licence() {
                widgets::note(ui, &paragraph);
            }
        });
        if closed {
            self.shell.about_open = false;
            ui.ctx().request_repaint();
        }
    }

    /// Draws the top bar: the title, the steps and the menu button. Behind
    /// a dialog it takes no input, and the player chooses nothing in it.
    pub(super) fn top_bar(&mut self, ui: &mut Ui, layout: &Layout, covered: Covered) -> TopBar {
        let withheld = covered.chrome.then(|| Withheld::take(ui.ctx()));
        widgets::bar(ui, "top-bar", layout.top_bar);
        if layout.form == Form::Wide {
            let title = Rect::from_x_y_ranges(
                (layout.top_bar.left() + theme::SPACE_4)..=(layout.steps.left() - theme::SPACE_2),
                layout.steps.y_range(),
            );
            widgets::row(ui, "title", title, |ui| widgets::panel_title(ui, text::APP_NAME));
        }
        let plane = &self.app.plane;
        // The step control names a step as the fold screen's list does.
        let fold = &self.app.fold;
        let blocked = plane.flight_ready().err().map(|error| text::throw_blocked(error, |step| fold.row_of_step(step)));
        let step = widgets::step_control(ui, layout.steps, self.app.step(), blocked.as_deref());
        let in_gallery = matches!(self.app.stage(), Stage::Gallery { .. });
        // On a desktop the menu button names the plane being built; in the
        // gallery, where planes are chosen, it shows the bare menu icon.
        let name = (layout.form == Form::Wide && !in_gallery).then(|| self.app.plane_name());
        let button = widgets::row(ui, "menu", layout.menu, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let id = TestId::new("app-menu");
                match &name {
                    Some(name) => widgets::menu_button(ui, id, Some(name), Icon::ChevronDown, text::MENU),
                    None => widgets::menu_button(ui, id, None, Icon::Menu, text::MENU),
                }
            })
            .inner
        });
        // While the menu is open the button lies behind it: a press on it
        // closes the menu as a press anywhere beside the menu does.
        Withheld::give_back(withheld, ui.ctx());
        TopBar {
            request: step.map(Request::GoTo).filter(|_| !covered.chrome),
            opens_menu: button.clicked() && !covered.chrome,
            menu: button.rect,
        }
    }

    /// The menu, while it is open, below its button at `under`.
    pub(super) fn menu(&mut self, ui: &mut Ui, under: Rect) {
        if !self.shell.menu_open {
            return;
        }
        let in_gallery = matches!(self.app.stage(), Stage::Gallery { .. });
        let (picked, dismissed) = widgets::dropdown(ui, "app-menu-list", under, |ui| {
            // The gallery needs no way to itself, and its planes are saved
            // from their steps.
            if in_gallery {
                let log = self.session_log_item(ui);
                let about = widgets::menu_item(ui, TestId::new("menu-about"), text::ABOUT, false, true).clicked();
                return log.then_some(MenuChoice::SessionLog).or(about.then_some(MenuChoice::About));
            }
            let gallery = widgets::menu_item(ui, TestId::new("menu-gallery"), text::GALLERY, false, true).clicked();
            let saving = self.saving_items(ui);
            let log = self.session_log_item(ui);
            let about = widgets::menu_item(ui, TestId::new("menu-about"), text::ABOUT, false, true).clicked();
            gallery
                .then_some(MenuChoice::Gallery)
                .or(saving.map(MenuChoice::Saving))
                .or(log.then_some(MenuChoice::SessionLog))
                .or(about.then_some(MenuChoice::About))
        });
        match picked {
            Some(MenuChoice::Gallery) => self.change_screen(ui.ctx(), Request::OpenGallery),
            Some(MenuChoice::Saving(saving)) => self.save(saving),
            Some(MenuChoice::About) => self.shell.about_open = true,
            Some(MenuChoice::SessionLog) => self.log.open = true,
            None => {}
        }
        if dismissed || picked.is_some() {
            self.shell.menu_open = false;
            ui.ctx().request_repaint();
        }
    }
}
/// An entry of the menu in the top bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuChoice {
    Gallery,
    Saving(saving::Saving),
    SessionLog,
    About,
}

/// What the player chose in the top bar, and where its menu button is.
pub(super) struct TopBar {
    pub(super) request: Option<Request>,
    /// The menu button was clicked.
    pub(super) opens_menu: bool,
    pub(super) menu: Rect,
}

/// What the player did to the sheet's grip and tabs in one frame: the tab
/// to show, and whether the sheet is open.
#[derive(Debug, Clone, Copy)]
pub(super) struct SheetChoice<T> {
    tab: T,
    open: bool,
}

/// Takes the player's choice on the sheet, made before the screen ran,
/// where the chrome takes input ([`chrome_free`]). The next frame shows it.
pub(super) fn take_sheet_choice<T>(
    ui: &Ui,
    covered: Covered,
    chosen: Option<SheetChoice<T>>,
    tab: &mut T,
    open: &mut bool,
) {
    if let Some(chosen) = chosen.filter(|_| chrome_free(ui, covered)) {
        *tab = chosen.tab;
        *open = chosen.open;
        ui.ctx().request_repaint();
    }
}

/// How many buttons the open screen puts into the top bar.
pub(super) fn slot_buttons(app: &App) -> usize {
    match app.stage() {
        Stage::Gallery { .. } => 0,
        Stage::Fold(_) => fold_stage::TOP_BAR_BUTTONS,
        Stage::Throw(_) => throw_stage::TOP_BAR_BUTTONS,
        #[cfg(test)]
        Stage::Probe(_) => crate::probe::TOP_BAR_BUTTONS,
    }
}

/// The sheet's paper, grip and tabs. A tap on the grip or a tab opens it; a
/// drag on the grip opens or closes it; a tap on the open tab closes it.
/// Returns what the player chose, which [`take_sheet_choice`] takes after
/// the screen ran.
pub(super) fn sheet_chrome<T: Tab>(
    ui: &mut Ui,
    sheet: &Sheet,
    tab: T,
    open: bool,
    label: impl Fn(T) -> &'static str,
) -> Option<SheetChoice<T>> {
    widgets::bar(ui, "sheet", sheet.rect);
    let grip = widgets::grip(ui, TestId::new("sheet-grip"), sheet.grip, sheet.grip_target, text::SHEET_GRIP);
    let mut chosen = None;
    if grip.clicked() {
        chosen = Some(SheetChoice { tab, open: !open });
    }
    // Decided while the finger moves: after the release egui forgets the drag.
    if grip.dragged() {
        let moved = ui.input(|input| Some(input.pointer.latest_pos()? - input.pointer.press_origin()?));
        // Toward the side the sheet grows to opens it.
        let toward_open = moved.map(|moved| match sheet.pull {
            Pull::Up => -moved.y,
            Pull::Down => moved.y,
        });
        match toward_open {
            Some(moved) if moved > theme::SHEET_DRAG_THRESHOLD => chosen = Some(SheetChoice { tab, open: true }),
            Some(moved) if moved < -theme::SHEET_DRAG_THRESHOLD => chosen = Some(SheetChoice { tab, open: false }),
            _ => {}
        }
    }
    if let Some(clicked) = widgets::tabs_with(ui, sheet.tabs, tab, label) {
        chosen = Some(SheetChoice { tab: clicked, open: !(open && clicked == tab) });
    }
    if sheet.body.is_some() {
        registry::record_rect(ui, TestId::new("sheet-body"), sheet.rect);
    }
    chosen
}
