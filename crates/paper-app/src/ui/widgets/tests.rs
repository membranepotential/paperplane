//! The widgets alone, in a bare egui context with the theme: what each
//! draws and what it answers to a click. The probe screen's tests show
//! them inside the program and as pictures.

use std::cell::Cell;

use egui::epaint::{ClippedShape, RectShape};
use egui::{
    Align2, Color32, Event, FontFamily, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Ui, UiBuilder, Vec2,
};

use super::magnifier::{RIM_CORNERS, clip_polygon_to_circle, clip_to_circle, lens_centre};
use super::*;
use crate::pictures::{Picture, PictureState};
use crate::screen::{GhostTone, MarkKind};
use crate::state::Step;
use crate::ui::dump::{self, ShownText};
use crate::ui::pen::Pen;
use crate::ui::registry::{self, Registry, TestId};
use crate::ui::text;
use crate::ui::theme::{self, Metrics};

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
        // At least one shape of the icon; at rest the button has no fill.
        assert!(bench.shapes.len() > empty, "{icon:?} draws {} shapes", bench.shapes.len() - empty);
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

/// The place a piece of text takes on screen, from the drawn shapes.
fn text_rect(shapes: &[ClippedShape], text: &str) -> Rect {
    shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(shape) if shape.galley.text() == text => Some(shape.galley.rect.translate(shape.pos.to_vec2())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{text:?} is drawn"))
}

/// A label too long for its row wraps beside the value, or the value goes
/// below it; the value never covers the label. The review found "Layers at
/// the thickest place" run into its value in a side panel 208 points wide.
#[test]
fn a_readout_keeps_its_value_clear_of_a_long_label() {
    let cases = [
        ("Mass", "4.9 g", 160.0),
        ("Layers at the thickest place", "16", 160.0),
        ("Layers at the thickest place", "16", 90.0),
        ("Centre of mass behind the nose", "123.4 mm", 120.0),
        ("Thickness", "0.104 mm", 60.0),
    ];
    for (label, value, width) in cases {
        for live in [false, true] {
            let mut bench = Bench::new(false);
            bench.show(|ui| {
                ui.set_max_width(width);
                if live { live_readout(ui, label, value) } else { number_readout(ui, label, value) }
            });
            let (label_rect, value_rect) = (text_rect(&bench.shapes, label), text_rect(&bench.shapes, value));
            assert!(
                !label_rect.intersects(value_rect),
                "{label:?} and {value:?} in {width}: {label_rect:?} {value_rect:?}"
            );
            let right = Bench::area().left() + width;
            assert!(value_rect.right() <= right + 0.5, "{value:?} stays in its row: {value_rect:?}");
            assert!(label_rect.right() <= right + 0.5 || label.split_whitespace().count() == 1, "{label:?} wraps");
        }
    }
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

/// The fills of a frame in the highlighter's colour that are as high as a
/// tick: the band of a scale lying across.
fn bands_across(bench: &Bench) -> Vec<Rect> {
    let band = |fill: &RectShape| fill.fill == theme::MARKER && (fill.rect.height() - theme::GAUGE_TICK).abs() < 0.01;
    bench.fills().into_iter().filter(band).map(|fill| fill.rect).collect()
}

#[test]
fn a_number_slider_has_a_field_for_the_exact_number_a_band_and_named_marks() {
    let mut bench = Bench::new(true);
    let (value, changes) = (Cell::new(6.0), Cell::new(0));
    let scale = Scale { band: Some(4.0..=9.0), marks: &[(3.0, "stall"), (12.0, "too fast")], ..Scale::default() };
    let build = |ui: &mut Ui| {
        let mut now = value.get();
        let id = TestId::new("speed");
        let response = number_slider(ui, id, "Speed", &mut now, 1.0..=15.0, Unit::MetresPerSecond, &scale);
        value.set(now);
        changes.set(changes.get() + usize::from(response.changed()));
    };
    bench.show(build);
    let (field, slider) = (bench.rect("speed-number"), bench.rect("speed"));
    assert!(field.height() >= 44.0 && field.width() >= 44.0, "a finger reaches the number field: {field:?}");
    // Egui sets the number and its unit as two pieces of text.
    let (number, unit) = (bench.text("6.0"), bench.text(" m/s"));
    assert!(field.contains(number.pos) && field.contains(unit.pos), "the field shows the value with its unit");
    assert!(unit.pos.x > number.pos.x);
    assert!(field.bottom() <= slider.top() + 0.5 && field.right() <= Bench::area().right() + 0.5);
    assert_eq!(bench.text("Speed").colour, theme::PENCIL);

    // The band lies where the slider puts those values: a click on its
    // ends sets them.
    let [band] = bands_across(&bench)[..] else { panic!("one band, not {:?}", bands_across(&bench)) };
    assert!(slider.contains_rect(band.shrink(0.5)), "the band lies on the slider: {band:?} on {slider:?}");
    bench.click_at(Pos2::new(band.left(), slider.center().y), build);
    assert!((value.get() - 4.0).abs() < 0.05, "the band begins at 4: {}", value.get());
    assert!(changes.get() >= 1, "the response says that the value changed");
    bench.click_at(Pos2::new(band.right(), slider.center().y), build);
    assert!((value.get() - 9.0).abs() < 0.05, "the band ends at 9: {}", value.get());

    // The names of the marks stand below the slider, in the order of their values.
    let (stall, fast) = (bench.text("stall"), bench.text("too fast"));
    assert_eq!((stall.size, stall.colour), (theme::TEXT_SMALL, theme::PENCIL));
    assert!(stall.pos.y >= slider.bottom() - 0.5 && stall.pos.x < band.left() && fast.pos.x > band.right());

    // Without a scale it is a slider with a number field, and no higher.
    let mut plain = Bench::new(true);
    plain.show(|ui| {
        let id = TestId::new("speed");
        number_slider(ui, id, "Speed", &mut 6.0, 1.0..=15.0, Unit::MetresPerSecond, &Scale::default());
        list_row(ui, TestId::new("below"), 1, "Below", false);
    });
    assert!(bands_across(&plain).is_empty());
    assert!((plain.rect("below").top() - plain.rect("speed").bottom()).abs() <= 8.0, "nothing below a plain slider");
}

/// With [`Names::OneRowKept`] the row of names is there without a mark, and
/// two names that would run into each other move aside in it: a mark that
/// comes or goes moves nothing below the slider (D80).
#[test]
fn a_number_slider_keeps_one_row_of_names_whether_or_not_it_has_marks() {
    let below = |marks: &[(f64, &str)]| {
        let mut bench = Bench::new(true);
        let scale = Scale { band: Some(4.0..=9.0), marks, names: Names::OneRowKept };
        bench.show(|ui| {
            number_slider(ui, TestId::new("speed"), "Speed", &mut 6.0, 1.0..=15.0, Unit::MetresPerSecond, &scale);
            list_row(ui, TestId::new("below"), 1, "Below", false);
        });
        bench
    };
    let plain = below(&[]);
    let close = below(&[(10.0, "rears up"), (10.5, "can fold up")]);
    assert_eq!(close.rect("below"), plain.rect("below"), "the marks move nothing");
    assert!(plain.rect("below").top() - plain.rect("speed").bottom() > theme::TEXT_SMALL, "the row is there");
    let (rears, folds) = (close.text("rears up"), close.text("can fold up"));
    assert_eq!(rears.pos.y, folds.pos.y, "one row");
    // "rears up" is about four times as wide as its font is high.
    assert!(
        folds.pos.x - rears.pos.x > theme::TEXT_SMALL * 3.0,
        "aside, not on top of each other: {rears:?} {folds:?}"
    );
}

/// Text typed into the number field is taken on Enter. A number beyond the
/// range becomes its end; text that is no finite number, such as "nan",
/// "inf" or a number too large for a float, leaves the value as it was.
#[test]
fn a_number_field_takes_a_typed_number_and_keeps_its_value_for_anything_else() {
    let typed = |text: &str| {
        let mut bench = Bench::new(false);
        let value = Cell::new(6.0);
        let build = |ui: &mut Ui| {
            let mut now = value.get();
            number_slider(
                ui,
                TestId::new("speed"),
                "Speed",
                &mut now,
                1.0..=15.0,
                Unit::MetresPerSecond,
                &Scale::default(),
            );
            value.set(now);
        };
        bench.click("speed-number", build);
        bench.events.push(Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        });
        bench.frame(&mut { build });
        bench.events.push(Event::Text(text.to_owned()));
        bench.frame(&mut { build });
        bench.events.push(Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        bench.frame(&mut { build });
        bench.frame(&mut { build });
        value.get()
    };
    assert_eq!(typed("7.5"), 7.5, "a number is taken");
    assert_eq!(typed("7,5 m/s"), 7.5, "with a decimal comma and the unit, as the owner writes");
    assert_eq!(typed("100"), 15.0, "beyond the range: its end");
    for not_a_number in ["nan", "NaN", "-nan", "inf", "-inf", "infinity", "1e400", "abc", ""] {
        assert_eq!(typed(not_a_number), 6.0, "{not_a_number:?} leaves the value as it was");
    }
}

#[test]
fn a_scale_gauge_shows_a_band_and_every_named_mark_and_turns_red_outside_the_band() {
    let scale = Scale {
        band: Some(6.0..=12.0),
        marks: &[(15.0, "stall"), (9.0, "best glide"), (9.5, "trim")],
        ..Scale::default()
    };
    let shown = |value: f64| {
        let mut bench = Bench::new(false);
        bench.show(|ui| {
            scale_gauge(ui, "Angle of attack", value, 0.0..=30.0, Unit::Degrees, &scale, GaugeShape::Across)
        });
        bench
    };
    let bench = shown(7.5);
    let bars: Vec<RectShape> =
        bench.fills().into_iter().filter(|fill| (fill.rect.height() - theme::GAUGE_RAIL).abs() < 0.01).collect();
    let [rail, filled] = bars.as_slice() else { panic!("a rail and its fill, not {bars:?}") };
    assert!((filled.rect.width() / rail.rect.width() - 0.25).abs() < 1e-4, "7.5 of 30 fills a quarter");
    assert_eq!(filled.fill, theme::VALLEY, "inside the band");
    let [band] = bands_across(&bench)[..] else { panic!("one band") };
    let along = |x: f32| (x - rail.rect.left()) / rail.rect.width();
    assert!((along(band.left()) - 0.2).abs() < 1e-3 && (along(band.right()) - 0.4).abs() < 1e-3, "{band:?}");
    assert_eq!(bench.text(&Unit::Degrees.format(7.5)).family, FontFamily::Monospace, "the value runs");

    // Every mark has its name; two that are close stand in two rows.
    let (stall, glide, trim) = (bench.text("stall"), bench.text("best glide"), bench.text("trim"));
    assert!((along(stall.pos.x) - 0.5).abs() < 0.1, "a name stands under its tick: {stall:?}");
    assert!(glide.pos.y >= rail.rect.bottom() && (trim.pos.y - glide.pos.y).abs() > theme::TEXT_SMALL - 1.0);
    for name in [&stall, &glide, &trim] {
        assert!(name.pos.x >= rail.rect.left() - 0.5 && name.pos.x < rail.rect.right(), "{name:?}");
    }

    let colour = |value: f64| {
        let fills = shown(value).fills();
        let filled = fills.iter().filter(|fill| (fill.rect.height() - theme::GAUGE_RAIL).abs() < 0.01).nth(1);
        filled.expect("a fill").fill
    };
    assert_eq!(colour(20.0), theme::MOUNTAIN, "above the band");
    assert_eq!(colour(2.0), theme::MOUNTAIN, "below the band");
    let mut plain = Bench::new(false);
    plain.show(|ui| scale_gauge(ui, "Speed", 99.0, 0.0..=30.0, Unit::Metres, &Scale::default(), GaugeShape::Across));
    assert!(bands_across(&plain).is_empty());
    assert!(plain.fills().iter().all(|fill| fill.fill != theme::MOUNTAIN), "without a band nothing is a problem");
}

#[test]
fn a_scale_gauge_stands_upright() {
    let mut bench = Bench::new(false);
    let scale = Scale { band: Some(1.0..=2.0), marks: &[(2.0, "release"), (0.0, "floor")], ..Scale::default() };
    bench.show(|ui| {
        scale_gauge(ui, "Height", 1.0, 0.0..=4.0, Unit::Metres, &scale, GaugeShape::Upright { height: 200.0 });
        list_row(ui, TestId::new("below"), 1, "Below", false);
    });
    let bars: Vec<RectShape> =
        bench.fills().into_iter().filter(|fill| (fill.rect.width() - theme::GAUGE_RAIL).abs() < 0.01).collect();
    let [rail, filled] = bars.as_slice() else { panic!("a rail and its fill, not {bars:?}") };
    assert!(rail.rect.height() > 180.0 && rail.rect.height() <= 200.0, "the rail stands: {:?}", rail.rect);
    assert_eq!(filled.rect.bottom(), rail.rect.bottom(), "the bar grows from the bottom");
    assert!((filled.rect.height() / rail.rect.height() - 0.25).abs() < 1e-3, "1 of 4 fills a quarter");
    assert_eq!(filled.fill, theme::VALLEY, "the ends of the band belong to it");
    let band = bench.fills().into_iter().find(|fill| fill.fill == theme::MARKER).expect("the band").rect;
    assert!(
        (band.width() - theme::GAUGE_TICK).abs() < 0.01 && (band.height() / rail.rect.height() - 0.25).abs() < 1e-3
    );
    assert!((band.bottom() - filled.rect.top()).abs() < 0.01, "the band begins at 1, where the bar ends");
    let (release, floor) = (bench.text("release"), bench.text("floor"));
    assert!(release.pos.x > rail.rect.right() && floor.pos.x > rail.rect.right(), "names stand right of the rail");
    assert!(release.pos.y < floor.pos.y, "the higher value stands higher");
    assert!(bench.rect("below").top() >= rail.rect.bottom(), "the gauge takes its height");
}

#[test]
fn a_plane_card_shows_readouts_in_a_row_and_a_problem_in_red() {
    let shown = |card: PlaneCard<'_>| {
        let mut bench = Bench::new(false);
        bench.show(|ui| {
            plane_card_with(ui, TestId::new("plane-dart"), PictureState::Pending, &card);
        });
        bench
    };
    let plain =
        PlaneCard { kind: Some("Dart"), description: Some("Fast and far."), ..PlaneCard::named("Classic dart") };
    let readouts = [("Best distance", "12.4 m"), ("Time aloft", "3.1 s")];
    let (without, with) = (shown(plain), shown(PlaneCard { readouts: &readouts, ..plain }));
    assert_eq!(without.text("Fast and far.").colour, theme::PENCIL);
    let card = with.rect("plane-dart");
    assert!(card.height() > without.rect("plane-dart").height() + theme::TEXT_BODY, "the readouts take a row");
    let (value, label) = (with.text("12.4 m"), with.text("Best distance"));
    assert_eq!((value.family.clone(), value.colour), (theme::bold(), theme::INK));
    assert_eq!((label.size, label.colour), (theme::TEXT_SMALL, theme::PENCIL));
    assert!(
        value.pos.y > with.text("Fast and far.").pos.y && label.pos.y > value.pos.y,
        "value over label, below the text"
    );
    let second = with.text("3.1 s");
    assert!((second.pos.y - value.pos.y).abs() < 0.5 && second.pos.x > value.pos.x + 40.0, "side by side");
    assert!(card.contains(with.text("Time aloft").pos));

    let broken = shown(PlaneCard { description: Some("Step 3 cannot be folded."), tone: Tone::Problem, ..plain });
    assert_eq!(broken.text("Step 3 cannot be folded.").colour, theme::MOUNTAIN);
    assert_eq!(broken.text("Dart").colour, theme::PENCIL, "the kind stays quiet");
}

#[test]
fn a_picture_is_as_large_as_asked_has_a_caption_and_senses_the_pointer() {
    let mut bench = Bench::new(false);
    let mut clicks = 0;
    let ready = PictureState::Ready(Picture { texture: egui::TextureId::User(7), size: Vec2::new(300.0, 180.0) });
    bench.click("large", |ui| {
        let size = Vec2::new(300.0, 180.0);
        let response = picture(ui, TestId::new("large"), ready, size, "Picture of the plane", Some("Drag to turn."));
        clicks += usize::from(response.clicked());
    });
    assert_eq!(clicks, 1, "the caller gives a click its meaning");
    let rect = bench.rect("large");
    assert_eq!(rect.size(), Vec2::new(300.0, 180.0));
    assert_eq!(bench.registry.pictures(), [rect], "the picture fills its place");
    let caption = bench.text("Drag to turn.");
    assert!(caption.pos.y >= rect.bottom() && caption.colour == theme::PENCIL, "the caption stands below: {caption:?}");

    let mut bench = Bench::new(false);
    bench.show(|ui| {
        picture(ui, TestId::new("large"), PictureState::Pending, Vec2::new(300.0, 180.0), "Picture", None);
    });
    assert!(bench.registry.pictures().is_empty(), "a picture not rendered yet is paper");
    assert_eq!(bench.rect("large").size(), Vec2::new(300.0, 180.0), "and keeps its place");
}

#[test]
fn an_overlay_is_as_wide_as_the_caller_says_where_there_is_room() {
    let surface = |view: Rect, width: f32| {
        let mut bench = Bench::new(false);
        bench.show(|ui| overlay_of_width(ui, "card", view, Align2::RIGHT_CENTER, width, |ui| paragraph(ui, "Height")));
        let [card] = bench.registry.surfaces() else { panic!("one surface") };
        *card
    };
    let view = Rect::from_min_size(Pos2::new(20.0, 100.0), Vec2::new(360.0, 400.0));
    let narrow = surface(view, 96.0);
    assert!((narrow.width() - (96.0 + 2.0 * theme::SPACE_3)).abs() < 1.0, "96 points of content: {narrow:?}");
    assert!(view.contains_rect(narrow) && narrow.right() > view.right() - 2.0 * theme::SPACE_4);
    let wide = surface(view, 5000.0);
    assert!(view.contains_rect(wide), "no wider than its view: {wide:?}");
}

#[test]
fn a_segmented_control_shows_the_choice_and_a_click_changes_it() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Kind {
        Valley,
        Mountain,
        Crease,
    }
    let options = [(Kind::Valley, "Valley"), (Kind::Mountain, "Mountain"), (Kind::Crease, "Crease")];
    let kind = Cell::new(Kind::Valley);
    let changed = Cell::new(0);
    let mut build = |ui: &mut Ui| {
        let mut current = kind.get();
        if segmented(ui, TestId::new("kind"), &options, &mut current).changed() {
            changed.set(changed.get() + 1);
        }
        kind.set(current);
    };
    let mut bench = Bench::new(false);
    bench.show(&mut build);
    let cells: Vec<Rect> = (0..3).map(|index| bench.rect(&format!("kind-{index}"))).collect();
    assert!(cells[0].right() == cells[1].left() && cells[1].right() == cells[2].left(), "joined cells: {cells:?}");
    assert_eq!(bench.text("Valley").family, theme::bold(), "the choice is bold on ink");
    assert_eq!(bench.text("Valley").colour, theme::PAPER);
    assert_eq!(bench.text("Mountain").colour, theme::INK);

    bench.click_at(cells[1].center(), &mut build);
    assert_eq!((kind.get(), changed.get()), (Kind::Mountain, 1));
    assert_eq!(bench.text("Mountain").colour, theme::PAPER);
    assert_eq!(bench.rect("kind-1"), cells[1], "no cell moves when the choice does");
    // A click on the choice itself changes nothing.
    bench.click_at(cells[1].center(), &mut build);
    assert_eq!(changed.get(), 1);

    // On a touch screen every cell is high enough for a finger.
    let mut touch = Bench::new(true);
    touch.show(&mut build);
    assert!(touch.rect("kind-0").height() >= 44.0);
}

#[test]
fn a_choice_list_ticks_the_choice_in_force() {
    let view = Bench::area();
    let ticks = |selected: Option<usize>| {
        let mut bench = Bench::new(false);
        bench.show(|ui| {
            choice_list_with(ui, "flaps", view.center(), "Which flaps move", &["1 flap", "2 flaps"], selected);
        });
        bench.texts().iter().filter(|text| text.text == text::TICK).map(|tick| tick.pos.y).collect::<Vec<f32>>()
    };
    assert!(ticks(None).is_empty(), "nothing is ticked until something is chosen");
    let [tick] = ticks(Some(1))[..] else { panic!("one tick") };
    let mut bench = Bench::new(false);
    bench.show(|ui| {
        choice_list_with(ui, "flaps", view.center(), "Which flaps move", &["1 flap", "2 flaps"], Some(1));
    });
    assert!(bench.rect("flaps-1").y_range().contains(tick), "the tick stands in the second row");
}

/// An overlay is invisible in the first frame egui sees it. A busy note is
/// for the one frame before the program is busy, so it must show in that.
#[test]
fn a_busy_note_shows_in_the_first_frame_it_is_asked_for() {
    let view = Rect::from_min_size(Pos2::new(20.0, 100.0), Vec2::new(360.0, 400.0));
    let mut bench = Bench::new(false);
    bench.frame(&mut |ui| busy_note(ui, "busy", view, "One moment: getting the plane ready to fly."));
    let texts = dump::texts(&bench.shapes);
    let [text] = texts.as_slice() else { panic!("one text in the first frame: {texts:?}") };
    assert_eq!(text.text, "One moment: getting the plane ready to fly.");
    assert_eq!(text.colour, theme::INK);
    let [card] = bench.registry.surfaces() else { panic!("one surface") };
    assert!(view.contains_rect(*card) && card.contains(text.pos), "the text on its card in the view: {card:?}");
    assert!((card.center().x - view.center().x).abs() < 1.0 && (card.center().y - view.center().y).abs() < 1.0);

    // In a narrow place the text wraps and the card stays inside.
    let narrow = Rect::from_min_size(Pos2::new(20.0, 100.0), Vec2::new(160.0, 400.0));
    bench.frame(&mut |ui| busy_note(ui, "busy", narrow, "One moment: getting the plane ready to fly."));
    let [card] = bench.registry.surfaces() else { panic!("one surface") };
    assert!(narrow.contains_rect(*card), "{card:?}");
}

/// On a phone the scroll bar lay on the right edge of the content, over
/// the last digits of values that end there.
#[test]
fn the_scroll_bar_of_a_panel_stands_beside_its_content() {
    let mut bench = Bench::new(true);
    let body = Rect::from_min_size(Bench::area().min, Vec2::new(200.0, 120.0));
    let build = |ui: &mut Ui| {
        panel_body(ui, "body", body, |ui| {
            secondary_button(ui, TestId::new("wide"), "As wide as the panel", true);
            for _ in 0..12 {
                number_readout(ui, "Mass", "4.9 g");
            }
        });
    };
    // The bar shows while the pointer is on the panel.
    bench.events.push(Event::PointerMoved(body.center()));
    for _ in 0..30 {
        bench.frame(&mut { build });
    }
    assert_eq!(bench.rect("wide").x_range(), body.x_range(), "the content keeps the whole width");
    let bars: Vec<Rect> = bench
        .fills()
        .into_iter()
        .map(|fill| fill.rect)
        .filter(|rect| rect.width() <= theme::SCROLL_BAR_GUTTER + 0.5 && rect.height() > 20.0)
        .collect();
    assert!(!bars.is_empty(), "the panel scrolls, so it shows its bar");
    for bar in bars {
        assert!(
            bar.left() >= body.right() - 0.01,
            "the bar at {bar:?} lies on the content, which ends at {}",
            body.right()
        );
        assert!(bar.right() <= body.right() + theme::SCROLL_BAR_GUTTER + 0.01, "{bar:?} stays in its margin");
    }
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
    let readout = bench.text(&Unit::Seconds.format(time.get()));
    assert_eq!(readout.family, FontFamily::Monospace, "the time runs while playing");

    // A flight without length cannot be played.
    let mut bench = Bench::new(false);
    bench.show(|ui| {
        let _ = time_slider(ui, "replay", row, false, &mut 0.0, 0.0);
    });
    assert!(!bench.registry.get("replay-play").expect("shown").enabled);
}

/// The tool row of a phone is 366 points wide. The readout is the moment
/// alone there, and the slider gets what the rest of the readout took.
#[test]
fn a_time_slider_in_a_narrow_row_has_a_short_readout_and_a_long_slider() {
    let width_in = |row_width: f32| {
        let row = Rect::from_min_size(Bench::area().min, Vec2::new(row_width, 44.0));
        let mut bench = Bench::new(true);
        bench.show(|ui| {
            let _ = time_slider(ui, "replay", row, false, &mut 1.5, 4.0);
        });
        let (slider, play) = (bench.rect("replay"), bench.rect("replay-play"));
        assert!(row.contains_rect(slider) && row.contains_rect(play), "{row_width}: {slider:?}");
        let texts = bench.texts();
        let readout = texts.iter().find(|shown| shown.family == FontFamily::Monospace).expect("the time shows");
        assert!(readout.pos.x >= slider.right(), "{row_width}: the readout stands after the slider");
        (slider.width(), readout.text.clone())
    };
    let (narrow, moment) = width_in(366.0);
    assert_eq!(moment, Unit::Seconds.format(1.5));
    assert!(narrow >= 250.0, "two thirds of the row are slider: {narrow}");
    let (_, whole) = width_in(theme::TIME_ROW_NARROW);
    assert_eq!(whole, text::time_of(1.5, 4.0), "a wide row says the length of the flight too");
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

/// Escape closed the question and also reached the screen behind it, and
/// Enter did nothing. The question owns both keys.
#[test]
fn a_confirm_dialog_owns_enter_and_escape() {
    let press = |key: egui::Key| {
        let mut bench = Bench::new(false);
        let answers = std::cell::RefCell::new(Vec::new());
        let seen_behind = Cell::new(false);
        let mut build = |ui: &mut Ui| {
            answers.borrow_mut().extend(confirm_dialog(ui, "discard", "Discard the later steps?", "Discard", "Keep"));
            // The screen reads its keys after the dialog.
            if ui.input(|input| input.key_pressed(key)) {
                seen_behind.set(true);
            }
        };
        bench.show(&mut build);
        for pressed in [true, false] {
            bench.events.push(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
            bench.frame(&mut build);
        }
        (answers.into_inner(), seen_behind.get())
    };
    assert_eq!(press(egui::Key::Enter), (vec![Answer::Confirm], false), "Enter confirms and goes no further");
    assert_eq!(press(egui::Key::Escape), (vec![Answer::Cancel], false), "Escape cancels and goes no further");
}

#[test]
fn the_time_slider_says_where_its_slider_is_and_a_close_icon_is_two_strokes() {
    let mut bench = Bench::new(false);
    let rect = Rect::from_min_size(Bench::area().min, Vec2::new(360.0, 32.0));
    let found = Cell::new(Rect::NOTHING);
    bench.show(|ui| {
        let mut time = 1.0;
        found.set(time_slider(ui, "replay", rect, false, &mut time, 5.0).slider);
    });
    assert_eq!(found.get(), bench.rect("replay"), "the slider's own rectangle");
    assert!(rect.contains_rect(found.get()) && found.get().width() > 100.0);

    let mut bench = Bench::new(false);
    bench.show(|ui| {
        icon_button(ui, TestId::new("close"), Icon::Close, "Close", true);
    });
    let button = bench.rect("close");
    let strokes: Vec<[Pos2; 2]> = bench
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::LineSegment { points, .. } => Some(*points),
            _ => None,
        })
        .collect();
    let [one, other] = strokes[..] else { panic!("two strokes: {strokes:?}") };
    let middle = |stroke: [Pos2; 2]| stroke[0] + (stroke[1] - stroke[0]) / 2.0;
    assert!(middle(one).distance(button.center()) < 0.5 && middle(other).distance(button.center()) < 0.5);
    assert!(button.contains(one[0]) && button.contains(other[1]), "inside the button");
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

/// `hint_fits` tells whether the hint shows whole, by the same rule.
#[test]
fn the_hint_takes_the_lines_its_place_has_and_no_more() {
    let long = "Drag a corner onto another point to make the first fold of this sheet of paper.";
    let shown = |size: Vec2| {
        let mut bench = Bench::new(false);
        let rect = Rect::from_min_size(Bench::area().min, size);
        let mut fits = None;
        bench.show(|ui| {
            fits = Some(hint_fits(ui, rect, long));
            hint_line(ui, rect, long, Tone::Problem);
        });
        let [hint] = bench.texts().try_into().expect("one piece of text");
        assert_eq!(hint.colour, theme::MOUNTAIN);
        // `hint_fits` says what `hint_line` does: whole, or cut.
        assert_eq!(fits, Some(!hint.text.ends_with('…')), "{size:?}: {:?}", hint.text);
        hint.text
    };
    // The wide layout's one line.
    let one = shown(Vec2::new(200.0, theme::HINT_HEIGHT));
    assert!(one.ends_with('…') && one.len() < long.len() / 2, "{one:?}");
    // The narrow layout's two lines hold about twice as much.
    let two = shown(Vec2::new(200.0, theme::HINT_HEIGHT_NARROW));
    assert!(two.len() > one.len() + 10 && two.ends_with('…'), "{two:?}");
    // And a hint that fits in two lines is whole.
    let whole = shown(Vec2::new(300.0, theme::HINT_HEIGHT_NARROW));
    assert_eq!(whole.replace('\n', " ").split_whitespace().collect::<Vec<_>>().join(" "), long);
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
