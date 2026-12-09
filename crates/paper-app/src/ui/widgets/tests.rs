//! The widgets alone, in a bare egui context with the theme: what each
//! draws and what it answers to a click. The probe screen's tests show
//! them inside the program and as pictures.

use std::cell::Cell;

use egui::epaint::{ClippedShape, RectShape};
use egui::{Event, FontFamily, Modifiers, PointerButton, RawInput};

use super::*;
use crate::pictures::Picture;
use crate::ui::dump::{self, ShownText};
use crate::ui::registry::Registry;

/// A window of 400 by 600 points that shows one piece of interface.
struct Bench {
    ctx: egui::Context,
    touch: bool,
    time: f64,
    events: Vec<Event>,
    registry: Registry,
    shapes: Vec<ClippedShape>,
}

impl Bench {
    fn new(touch: bool) -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        Bench { ctx, touch, time: 0.0, events: Vec::new(), registry: Registry::default(), shapes: Vec::new() }
    }

    /// The part of the window the interface is built in.
    fn area() -> Rect {
        Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(360.0, 560.0))
    }

    fn frame(&mut self, build: &mut dyn FnMut(&mut Ui)) {
        self.time += 1.0 / 60.0;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 600.0))),
            time: Some(self.time),
            events: std::mem::take(&mut self.events),
            focused: true,
            ..Default::default()
        };
        let touch = self.touch;
        let output = self.ctx.run_pass(raw, |ctx| {
            registry::begin(ctx);
            set_metrics(ctx, Metrics::new(touch));
            ctx.root_ui(|ui| {
                let mut child = ui.new_child(UiBuilder::new().max_rect(Bench::area()));
                build(&mut child);
            });
        });
        let mut output = output;
        // No renderer takes the font texture here.
        output.textures_delta.clear();
        self.registry = registry::take(&self.ctx);
        self.shapes = output.shapes;
    }

    /// Two frames: the second knows where everything is.
    fn show(&mut self, mut build: impl FnMut(&mut Ui)) {
        self.frame(&mut build);
        self.frame(&mut build);
    }

    fn rect(&self, name: &str) -> Rect {
        self.registry.get(name).unwrap_or_else(|| panic!("{name} shows")).rect
    }

    fn click_at(&mut self, at: Pos2, mut build: impl FnMut(&mut Ui)) {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for event in [Event::PointerMoved(at), button(true), button(false)] {
            self.events.push(event);
            self.frame(&mut build);
        }
        self.frame(&mut build);
    }

    fn click(&mut self, name: &str, mut build: impl FnMut(&mut Ui)) {
        self.show(&mut build);
        let at = self.rect(name).center();
        self.click_at(at, build);
    }

    fn texts(&self) -> Vec<ShownText> {
        dump::texts(&self.shapes)
    }

    fn text(&self, text: &str) -> ShownText {
        let texts = self.texts();
        texts.iter().find(|shown| shown.text == text).cloned().unwrap_or_else(|| panic!("{text:?} shows in {texts:#?}"))
    }

    /// Every filled rectangle of the frame.
    fn fills(&self) -> Vec<RectShape> {
        fn collect(shape: &Shape, found: &mut Vec<RectShape>) {
            match shape {
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, found)),
                Shape::Rect(rect) if rect.fill != Color32::TRANSPARENT => found.push(rect.clone()),
                _ => {}
            }
        }
        let mut found = Vec::new();
        self.shapes.iter().for_each(|clipped| collect(&clipped.shape, &mut found));
        found
    }
}

#[test]
fn a_toggle_flips_on_a_click_and_says_so() {
    let mut bench = Bench::new(false);
    let mut on = false;
    let mut changes = 0;
    let mut build = |ui: &mut Ui| {
        if toggle(ui, TestId::new("arrows"), "Force arrows", &mut on).changed() {
            changes += 1;
        }
    };
    bench.click("arrows", &mut build);
    bench.click("arrows", &mut build);
    bench.click("arrows", &mut build);
    assert_eq!((on, changes), (true, 3));
    assert_eq!(bench.text("Force arrows").colour, theme::INK);
    assert!(bench.rect("arrows").height() >= Metrics::new(false).control_height);
    let rail = bench.fills().into_iter().find(|fill| fill.rect.size() == theme::SWITCH).expect("the switch is drawn");
    assert_eq!(rail.fill, theme::VALLEY, "an on switch is filled");
}

#[test]
fn an_icon_button_clicks_only_while_enabled() {
    for enabled in [true, false] {
        let mut bench = Bench::new(true);
        let mut clicks = 0;
        bench.show(|ui| drop(icon_button(ui, TestId::new("undo"), Icon::Undo, "Undo fold", enabled)));
        let control = bench.registry.get("undo").expect("the button shows");
        assert_eq!(control.enabled, enabled);
        assert_eq!(control.rect.size(), Vec2::splat(Metrics::new(true).control_height), "a square touch target");
        bench.click_at(control.rect.center(), |ui| {
            clicks += usize::from(icon_button(ui, TestId::new("undo"), Icon::Undo, "Undo fold", enabled).clicked());
        });
        assert_eq!(clicks, usize::from(enabled));
    }
}

#[test]
fn every_icon_draws_something() {
    for icon in [Icon::Menu, Icon::ChevronDown, Icon::Undo, Icon::Redo, Icon::Play, Icon::Pause] {
        let mut bench = Bench::new(false);
        bench.show(|_| {});
        let empty = bench.shapes.len();
        bench.show(|ui| drop(icon_button(ui, TestId::new("icon"), icon, "An icon", true)));
        // The button's background, and at least one shape of the icon.
        assert!(bench.shapes.len() >= empty + 2, "{icon:?} draws {} shapes", bench.shapes.len() - empty);
    }
}

#[test]
fn static_numbers_are_set_in_the_text_face_and_live_numbers_in_mono() {
    let mut bench = Bench::new(false);
    bench.show(|ui| {
        number_readout(ui, "Mass", "4.9 g");
        live_readout(ui, "Distance", "12.4 m");
        let mut speed = 6.0;
        labelled_slider(ui, TestId::new("speed"), "Speed", &mut speed, 1.0..=15.0, Unit::MetresPerSecond);
        list_row(ui, TestId::new("row"), 3, "Valley fold", false);
    });
    assert_eq!(bench.text("4.9 g").family, FontFamily::Proportional);
    assert_eq!(bench.text("6.0 m/s").family, FontFamily::Proportional, "a slider's value stands still");
    assert_eq!(bench.text("3").family, FontFamily::Proportional, "a list number stands still");
    assert_eq!(bench.text("12.4 m").family, FontFamily::Monospace);
    assert_eq!(bench.text("Mass").colour, theme::PENCIL);
    // The value ends at the right edge of the panel.
    let value = bench.text("12.4 m");
    assert!(value.pos.x > Bench::area().center().x, "{value:?}");
}

#[test]
fn a_gauge_shows_its_value_its_limit_and_turns_red_beyond_it() {
    let rail = |value: f64| {
        let mut bench = Bench::new(false);
        bench.show(|ui| gauge(ui, "Angle of attack", value, 0.0..=30.0, Unit::Degrees, Some((12.0, "stall"))));
        assert_eq!(bench.text("stall").size, theme::TEXT_SMALL);
        assert_eq!(bench.text(&Unit::Degrees.format(value)).family, FontFamily::Monospace);
        let bars: Vec<RectShape> =
            bench.fills().into_iter().filter(|fill| fill.rect.height() == theme::GAUGE_RAIL).collect();
        let [rail, filled] = bars.as_slice() else { panic!("a rail and its fill, not {bars:?}") };
        let limit = bench.text("stall").pos.x;
        (filled.rect.width() / rail.rect.width(), filled.fill, limit - rail.rect.left(), rail.rect.width())
    };
    let (share, colour, _, _) = rail(7.5);
    assert!((share - 0.25).abs() < 1e-4, "7.5 of 30 fills a quarter: {share}");
    assert_eq!(colour, theme::VALLEY);
    let (share, colour, limit, width) = rail(21.0);
    assert!((share - 0.7).abs() < 1e-4);
    assert_eq!(colour, theme::MOUNTAIN, "beyond the limit");
    assert!((limit / width - 0.4).abs() < 0.02, "the limit's name starts at its tick: {limit} of {width}");
    let (share, _, _, _) = rail(99.0);
    assert_eq!(share, 1.0, "a value off the scale fills the rail and no more");
}

#[test]
fn a_time_slider_reports_play_and_scrubbing() {
    let mut bench = Bench::new(false);
    let row = Rect::from_min_size(Bench::area().min, Vec2::new(360.0, 36.0));
    let (time, toggled, scrubbed) = (Cell::new(1.0), Cell::new(0), Cell::new(0));
    let build = |ui: &mut Ui| {
        let mut now = time.get();
        let did = time_slider(ui, "replay", row, false, &mut now, 4.0);
        time.set(now);
        toggled.set(toggled.get() + usize::from(did.toggled));
        scrubbed.set(scrubbed.get() + usize::from(did.scrubbed));
    };
    bench.click("replay-play", build);
    assert_eq!((toggled.get(), scrubbed.get()), (1, 0));
    let slider = bench.rect("replay");
    bench.click_at(Pos2::new(slider.right() - 1.0, slider.center().y), build);
    assert!(scrubbed.get() >= 1 && time.get() > 3.8, "a click near the end goes there: {}", time.get());
    assert_eq!(toggled.get(), 1);
    let readout = bench.text(&text::time_of(time.get(), 4.0));
    assert_eq!(readout.family, FontFamily::Monospace, "the time runs while playing");

    // A flight without length cannot be played.
    let mut bench = Bench::new(false);
    bench.show(|ui| {
        let _ = time_slider(ui, "replay", row, false, &mut 0.0, 0.0);
    });
    assert!(!bench.registry.get("replay-play").expect("shown").enabled);
}

#[test]
fn a_result_card_sets_values_large_over_their_labels() {
    let mut bench = Bench::new(false);
    bench.show(|ui| {
        result_card(ui, &[("Distance", "12.4 m"), ("Time aloft", "3.1 s")], "A steady glide.", Some("Throw flatter."));
    });
    let (value, label) = (bench.text("12.4 m"), bench.text("Distance"));
    assert_eq!((value.size, value.family.clone()), (theme::TEXT_RESULT, theme::bold()));
    assert_eq!(label.size, theme::TEXT_SMALL);
    assert!(label.pos.y > value.pos.y && (label.pos.x - value.pos.x).abs() < 1.0, "the label stands under its value");
    assert!(bench.text("3.1 s").pos.x > value.pos.x + 40.0, "values stand side by side");
    assert_eq!(bench.text("Throw flatter.").colour, theme::PENCIL);
    assert!(bench.text("A steady glide.").pos.y < bench.text("Throw flatter.").pos.y);
}

#[test]
fn an_overlay_stays_inside_its_view_and_records_its_surface() {
    let mut bench = Bench::new(false);
    let view = Rect::from_min_size(Pos2::new(40.0, 100.0), Vec2::new(300.0, 400.0));
    bench.show(|ui| overlay(ui, "card", view, Align2::CENTER_BOTTOM, |ui| paragraph(ui, "Landed.")));
    let [card] = bench.registry.surfaces() else { panic!("one surface, not {:?}", bench.registry.surfaces()) };
    assert!(view.contains_rect(*card), "{card:?}");
    assert!((card.center().x - view.center().x).abs() < 1.0 && card.bottom() > view.bottom() - 40.0, "{card:?}");
    assert!(card.contains(bench.text("Landed.").pos));
}

#[test]
fn a_choice_list_reports_the_entry_under_the_pointer_and_the_one_clicked() {
    let mut bench = Bench::new(false);
    let mut seen = Choice::default();
    let mut build = |ui: &mut Ui| {
        let choice = choice_list(ui, "flap", Pos2::new(60.0, 80.0), "Which flap", &["Top flap", "Both flaps"]);
        seen = Choice { hovered: choice.hovered.or(seen.hovered), chosen: choice.chosen.or(seen.chosen) };
    };
    bench.click("flap-1", &mut build);
    assert_eq!(seen, Choice { hovered: Some(1), chosen: Some(1) });
    assert!(bench.rect("flap-0").top() >= 80.0 && bench.rect("flap-0").left() >= 60.0, "it opens at the pointer");
    assert_eq!(bench.text("Which flap").size, theme::TEXT_SMALL);
}

#[test]
fn a_confirm_dialog_answers_once() {
    let ask = |target: &str| {
        let mut bench = Bench::new(true);
        let mut answers = Vec::new();
        bench.click(target, |ui| {
            answers.extend(confirm_dialog(ui, "discard", "Discard the later steps?", "Discard", "Keep"));
        });
        answers
    };
    assert_eq!(ask("discard-confirm"), [Answer::Confirm]);
    assert_eq!(ask("discard-cancel"), [Answer::Cancel]);

    let mut bench = Bench::new(true);
    bench.show(|ui| {
        let _ = confirm_dialog(ui, "discard", "Discard the later steps?", "Discard", "Keep");
    });
    let (confirm, cancel) = (bench.rect("discard-confirm"), bench.rect("discard-cancel"));
    assert!(cancel.right() <= confirm.left(), "the safe answer comes first");
    assert!(confirm.height() >= 44.0 && cancel.width() == confirm.width());
    let [dialog] = bench.registry.surfaces() else { panic!("one surface") };
    assert!(dialog.contains_rect(confirm) && dialog.contains(bench.text("Discard the later steps?").pos));
}

#[test]
fn the_magnifier_stands_above_the_finger_and_stays_in_the_view() {
    let view = Rect::from_min_size(Pos2::new(0.0, 60.0), Vec2::new(400.0, 500.0));
    let radius = theme::MAGNIFIER_RADIUS;
    let inside = view.shrink(radius - 0.01);
    for focus in [Pos2::new(200.0, 400.0), Pos2::new(5.0, 300.0), Pos2::new(398.0, 300.0)] {
        let centre = lens_centre(focus, view);
        assert_eq!(centre.y, focus.y - theme::MAGNIFIER_LIFT, "above the finger at {focus:?}");
        assert!(inside.contains(centre), "{centre:?} for {focus:?}");
    }
    // No room above: beside the finger, clear of it.
    for focus in [Pos2::new(200.0, 80.0), Pos2::new(20.0, 70.0)] {
        let centre = lens_centre(focus, view);
        assert!(centre.y >= view.top() + radius && (centre.x - focus.x).abs() >= theme::MAGNIFIER_LIFT, "{centre:?}");
        assert!(centre.x >= view.left() + radius, "{centre:?} for {focus:?}");
    }
}

#[test]
fn the_magnifier_enlarges_around_its_focus_and_cuts_at_its_rim() {
    let mut bench = Bench::new(true);
    let (focus, view) = (Pos2::new(200.0, 400.0), Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 600.0)));
    let mut centre = Pos2::ZERO;
    bench.show(|ui| {
        let lens = magnifier(ui, "lens", focus, view);
        centre = lens.centre();
        assert_eq!(lens.enlarge(focus), lens.centre(), "the focus is the middle of the lens");
        let beside = lens.enlarge(focus + Vec2::new(10.0, 0.0));
        assert_eq!(beside, lens.centre() + Vec2::new(10.0 * theme::MAGNIFIER_ZOOM, 0.0));
        lens.line(focus - Vec2::new(500.0, 0.0), focus + Vec2::new(500.0, 0.0), Pen::INK);
        lens.mark(focus, MarkKind::SnapTarget);
        lens.mark(focus + Vec2::new(300.0, 0.0), MarkKind::Landmark);
        lens.ghost(&[focus, focus + Vec2::new(400.0, 0.0), focus + Vec2::new(0.0, 400.0)], GhostTone::Allowed);
    });
    // Nothing the lens drew reaches beyond its rim.
    let rim = Rect::from_center_size(centre, Vec2::splat(2.0 * theme::MAGNIFIER_RADIUS)).expand(1.0);
    let shadow = theme::PANEL_SHADOW.margin().sum().max_elem();
    for clipped in &bench.shapes {
        let bounds = clipped.shape.visual_bounding_rect();
        assert!(rim.expand(shadow).contains_rect(bounds), "{bounds:?} leaves the lens {rim:?}");
    }
}

#[test]
fn lines_and_polygons_are_cut_at_a_circle() {
    let centre = Pos2::new(100.0, 100.0);
    let (from, to) = clip_to_circle(Pos2::new(0.0, 100.0), Pos2::new(300.0, 100.0), centre, 50.0).expect("crosses");
    assert_eq!((from, to), (Pos2::new(50.0, 100.0), Pos2::new(150.0, 100.0)));
    let inside = (Pos2::new(90.0, 90.0), Pos2::new(110.0, 120.0));
    assert_eq!(clip_to_circle(inside.0, inside.1, centre, 50.0), Some(inside), "a line inside stays whole");
    assert_eq!(clip_to_circle(Pos2::new(0.0, 0.0), Pos2::new(300.0, 0.0), centre, 50.0), None, "a line beside");
    assert_eq!(clip_to_circle(Pos2::new(200.0, 100.0), Pos2::new(300.0, 100.0), centre, 50.0), None, "one beyond");

    let square = |half: f32| {
        vec![
            centre + Vec2::new(-half, -half),
            centre + Vec2::new(half, -half),
            centre + Vec2::new(half, half),
            centre + Vec2::new(-half, half),
        ]
    };
    assert_eq!(clip_polygon_to_circle(square(10.0), centre, 50.0), square(10.0), "a polygon inside stays whole");
    let cut = clip_polygon_to_circle(square(200.0), centre, 50.0);
    assert!(cut.len() >= RIM_CORNERS - 1, "the rim remains: {} corners", cut.len());
    assert!(cut.iter().all(|corner| corner.distance(centre) <= 50.01));
    let far: Vec<Pos2> = square(10.0).into_iter().map(|corner| corner + Vec2::new(200.0, 0.0)).collect();
    assert!(clip_polygon_to_circle(far, centre, 50.0).is_empty());
}

#[test]
fn a_plane_card_is_one_button_that_marks_the_open_plane() {
    let mut bench = Bench::new(false);
    let mut clicks = 0;
    let texture = egui::TextureId::User(7);
    let picture = PictureState::Ready(Picture { texture, size: Vec2::new(224.0, 140.0) });
    bench.click("plane-dart", |ui| {
        let kind = Some("Dart");
        let card =
            plane_card(ui, TestId::new("plane-dart"), picture, "Classic dart", kind, Some("Fast and far."), true);
        clicks += usize::from(card.clicked());
    });
    assert_eq!(clicks, 1);
    let card = bench.rect("plane-dart");
    assert_eq!(card.width(), theme::PLANE_CARD_WIDTH);
    let name = bench.text("Classic dart");
    assert_eq!(name.family, theme::bold());
    assert!(card.contains(name.pos) && name.pos.y > card.top() + theme::PLANE_CARD_PICTURE);
    assert!(bench.text("Dart").pos.y > name.pos.y && bench.text("Fast and far.").pos.y > bench.text("Dart").pos.y);
    let marked = bench.fills().into_iter().any(|fill| fill.fill == theme::MARKER);
    assert!(marked, "the open plane's name is highlighted");
    let [shown] = bench.registry.pictures() else { panic!("one picture") };
    assert!(card.contains_rect(*shown));

    let mut bench = Bench::new(false);
    bench.show(|ui| {
        plane_card(ui, TestId::new("plane-dart"), PictureState::Pending, "Classic dart", None, None, false);
    });
    assert!(bench.registry.pictures().is_empty(), "a picture not rendered yet is paper");
    assert!(!bench.fills().into_iter().any(|fill| fill.fill == theme::MARKER));
}

#[test]
fn the_step_control_drops_the_numbers_where_they_do_not_fit() {
    let labels = |width: f32| {
        let mut bench = Bench::new(true);
        let rect = Rect::from_min_size(Bench::area().min, Vec2::new(width, 44.0));
        bench.show(|ui| {
            let _ = step_control(ui, rect, Some(Step::Fold), Some("Step 2 cannot be folded."));
        });
        assert!(!bench.registry.get("step-throw").expect("shown").enabled);
        bench.texts().into_iter().map(|shown| shown.text).collect::<Vec<_>>()
    };
    assert_eq!(labels(288.0), ["1  Fold", "2  Shape", "3  Throw"]);
    assert_eq!(labels(170.0), ["Fold", "Shape", "Throw"]);
}

#[test]
fn a_verdict_is_bold_and_a_problem_is_red() {
    let mut bench = Bench::new(false);
    bench.show(|ui| {
        verdict(ui, "Balanced", Tone::Guide);
        verdict(ui, "Nose-heavy: will dive", Tone::Problem);
    });
    assert_eq!((bench.text("Balanced").colour, bench.text("Balanced").family), (theme::INK, theme::bold()));
    assert_eq!(bench.text("Nose-heavy: will dive").colour, theme::MOUNTAIN);
}

#[test]
fn the_hint_line_stays_one_line() {
    let mut bench = Bench::new(false);
    let rect = Rect::from_min_size(Bench::area().min, Vec2::new(200.0, 24.0));
    let long = "Drag a corner onto another point to make the first fold of this sheet of paper.";
    bench.show(|ui| hint_line(ui, rect, long, Tone::Problem));
    let [hint] = bench.texts().try_into().expect("one piece of text");
    assert_eq!(hint.colour, theme::MOUNTAIN);
    assert!(hint.text.ends_with('…') && hint.text.len() < long.len(), "{:?}", hint.text);
}

#[test]
fn a_canvas_senses_clicks_and_labels_its_drawing() {
    let mut bench = Bench::new(false);
    let mut clicked = None;
    let mut build = |ui: &mut Ui| {
        let canvas = graph_paper(ui, 120.0);
        canvas.label(canvas.rect.center(), Align2::CENTER_CENTER, "nose");
        axis_labels(&canvas, "x", "y");
        registry::record(ui, TestId::new("canvas"), &canvas.response, true);
        clicked = canvas.response.interact_pointer_pos().filter(|_| canvas.response.clicked()).or(clicked);
    };
    bench.click("canvas", &mut build);
    assert_eq!(clicked, Some(bench.rect("canvas").center()));
    assert_eq!(bench.text("nose").size, theme::TEXT_SMALL);
    assert!(bench.text("x").pos.x > bench.text("y").pos.x);
}

#[test]
fn units_are_written_as_d18_says() {
    assert_eq!(Unit::Metres.format(12.44), "12.4 m");
    assert_eq!(Unit::Seconds.format(3.06), "3.1 s");
    assert_eq!(Unit::Degrees.format(14.6), "15°");
    assert_eq!(Unit::MetresPerSecond.format(6.0), "6.0 m/s");
    assert_eq!(Unit::Grams.format(4.99), "5.0 g");
    assert_eq!(Unit::Millimetres.format(210.2), "210 mm");
    assert_eq!(Unit::GramsPerSquareMetre.format(80.0), "80 g/m²");
    assert_eq!(text::time_of(2.44, 5.1), "2.4 s of 5.1 s");
}
