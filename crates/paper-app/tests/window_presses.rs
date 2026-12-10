//! No press outlives the window's focus (`window.rs`, `release_events`):
//! a button that is down when the window loses the focus goes up, whatever
//! button it is. The release happens in another window and never arrives.

use egui::{Key, PointerButton, Pos2};
use paper_app::headless::Headless;
use paper_app::state::Step;

/// Review R5: the menu is open, a button goes down beside it, and the
/// window loses the focus before the release. A press held behind the
/// menu holds back the input of everything behind it until it ends; with
/// the right or the middle button it never ended, and the top bar ignored
/// every click.
#[test]
fn every_button_held_over_a_focus_loss_goes_up_and_holds_back_no_input() {
    let buttons = [
        PointerButton::Primary,
        PointerButton::Secondary,
        PointerButton::Middle,
        PointerButton::Extra1,
        PointerButton::Extra2,
    ];
    for button in buttons {
        let mut app = Headless::new(1280.0, 800.0);
        assert_eq!(app.step(), Some(Step::Fold));
        app.click("app-menu").expect("the menu opens");
        assert!(app.is_visible("menu-about"));
        app.press_button(button, Pos2::new(640.0, 500.0));
        app.set_focused(false);
        app.set_focused(true);
        app.key(Key::Escape);
        app.advance(0.5);
        assert!(!app.is_visible("menu-about"), "{button:?}: the menu closed");
        app.click("step-shape").expect("the step control");
        app.advance(0.5);
        assert_eq!(app.step(), Some(Step::Shape), "{button:?}: the top bar takes the click");
    }
}
