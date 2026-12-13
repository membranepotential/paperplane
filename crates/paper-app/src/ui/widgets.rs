//! The shared parts of every screen (D18). Screens build from these and do
//! not style egui widgets themselves. Every control records a test name in
//! the registry.
//!
//! | Kind | Widgets |
//! |---|---|
//! | Surfaces | [`panel`], [`panel_with_foot`], [`panel_body`], [`bar`], [`row`], [`bottom_strip`], [`overlay`], [`overlay_of_width`] |
//! | Text | [`panel_title`], [`paragraph`], [`note`], [`verdict`], [`number_readout`], [`live_readout`], [`result_card`] |
//! | Buttons | [`main_button`], [`primary_button`], [`secondary_button`], [`tool_button`], [`icon_button`], [`menu_button`], [`toggle`]; over the 3D view [`free_button`] with [`free_button_size`], and the line of text [`free_note`] |
//! | Values | [`labelled_slider`], [`number_slider`], [`gauge`], [`scale_gauge`], [`time_slider`]; a [`Scale`] gives the last two a band and named marks, which stand as [`Names`] says |
//! | Lists | [`list_row`], [`menu_item`], [`choice_list`], [`choice_list_with`], [`segmented`], [`tabs`], [`tabs_with`], [`step_control`], [`plane_card`], [`plane_card_with`] |
//! | Pictures | [`picture`], and the picture of a [`plane_card`] |
//! | Menus | [`dropdown`] with [`menu_item`] |
//! | Dialogs | [`confirm_dialog`], [`info_dialog`], [`notice`], [`busy_note`] |
//! | Drawings | [`graph_paper`] with [`Canvas`], [`axis_labels`], [`paint_mark`], [`paint_ghost`], [`magnifier`] with [`Lens`], and the pens of `ui::pen` |
//!
//! The widgets live in modules by kind: `surfaces`, `prose` (the text),
//! `buttons`, `values`, `lists`, `menus`, `dialogs`, `pictures`, `drawings`,
//! `magnifier` and `free` (the free buttons over the view); what they
//! share, such as the sizes of the frame and the focus ring, is in `base`. This module re-exports every widget, so a
//! screen names each as `widgets::name`.

mod base;
mod buttons;
mod dialogs;
mod drawings;
mod free;
mod lists;
mod magnifier;
mod menus;
mod pictures;
mod prose;
mod surfaces;
mod values;

pub use base::{metrics, set_metrics};
pub use buttons::{
    Icon, icon_button, main_button, menu_button, primary_button, secondary_button, toggle, toggle_width, tool_button,
};
pub use dialogs::{
    Answer, NameQuestion, Named, NoticeAnswer, NoticeText, Replies, Reply, confirm_dialog, info_dialog, name_dialog,
    notice, notice_height, question_dialog,
};
pub use drawings::{Canvas, axis_labels, graph_paper, paint_ghost, paint_mark, paint_tag};
pub use free::{
    FreeLook, Labels, free_button, free_button_size, free_icon_side, free_note, free_note_fits, free_note_height,
    free_note_rows,
};
pub use lists::{Tab, list_row, segmented, step_control, tabs, tabs_with};
pub use magnifier::{Lens, magnifier};
pub use menus::{Choice, choice_list, choice_list_with, dropdown, menu_item};
pub use pictures::{PlaneCard, picture, plane_card, plane_card_with};
pub use prose::{Tone, live_readout, note, number_readout, panel_title, paragraph, result_card, separator, verdict};
pub use surfaces::{
    bar, bottom_strip, busy_note, grip, message_page, need_view_height, overlay, overlay_of_width, panel, panel_body,
    panel_with_foot, row, take_card_height, tool_gap,
};
pub use values::{
    GaugeShape, Names, Scale, TimeSlider, Unit, gauge, labelled_slider, number_slider, scale_gauge,
    slider_handle_inset, time_slider,
};

#[cfg(test)]
mod tests;
