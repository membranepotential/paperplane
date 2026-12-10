//! The body axes of the flight model are the plane frame of the fold
//! engine: `+x` to the nose, `+y` up, `+z` to the right wing. The model
//! reads the corners of the panels in that frame and nothing else of a
//! program's orientation.
//!
//! A program can name one frame in several ways. A preset names an axis on
//! the paper and one of four directions for up. The fold screen writes the
//! frame it finds for a plane folded by hand as an axis on the packet and
//! `Up::Turned { pitch, roll }`. A plane must fly alike however its frame
//! is written, and differently if the frame is another.

use paper_flight::{AeroParams, Environment, FlightModel, FlightReport, Handling, ThrowParams, simulate};
use paper_fold::{FoldProgram, LineSpec, Orientation, PlaneGeometry, Preset, Shape, Up, build};
use paper_geom::{Angle, DVec3};

/// The classic dart with its frame written as `orientation`.
fn dart_with(orientation: Orientation) -> PlaneGeometry {
    let dart = Preset::ClassicDart.program();
    build(&FoldProgram { shape: Shape { orientation, ..dart.shape.clone() }, ..dart }).expect("the dart shapes")
}

fn turned(pitch: f64, roll: f64) -> Up {
    Up::Turned { pitch: Angle::from_degrees(pitch), roll: Angle::from_degrees(roll) }
}

/// What the flight model says about a plane, without the place of the
/// origin of its frame: lengths from the tail, and where two throws end.
#[derive(Debug)]
struct Flown {
    /// Nose, centre of mass and neutral point ahead of the tail, m.
    lengths: [f64; 3],
    /// Trim angle in degrees, glide speed in m/s, yaw stiffness.
    glide: [f64; 3],
    /// Where a level throw at 8 m/s and one released 3° off to the right
    /// end, and after how many seconds.
    landings: [(DVec3, f64); 2],
    classes: [String; 2],
}

fn flown(plane: &PlaneGeometry) -> Flown {
    let model = FlightModel::new(plane).expect("the dart can fly");
    let (environment, params) = (Environment::default(), AeroParams::default());
    let handling: Handling = model.handling(&environment, &params);
    let balance = handling.balance;
    let trim = balance.trim.expect("the dart balances");
    let off = Angle::from_degrees(3.0);
    let clean = ThrowParams { speed: 8.0, elevation: Angle::ZERO, ..ThrowParams::default() };
    let throws = [clean, ThrowParams { yaw_offset: off, bank: off, ..clean }];
    let flights = throws.map(|throw| {
        let trajectory = simulate(model.clone(), throw, environment, params, 30.0).expect("a valid throw");
        let report = FlightReport::new(&trajectory, &handling, &params).expect("a flight to report");
        let end = trajectory.samples.last().expect("a flight has samples").position;
        ((end, report.numbers.time_aloft), format!("{:?}", report.class))
    });
    Flown {
        lengths: [balance.nose, balance.center_of_mass, balance.neutral_point.expect("the dart lifts")]
            .map(|at| at - balance.tail),
        glide: [trim.angle_of_attack.degrees(), trim.glide.expect("the dart glides").speed, handling.yaw_stiffness],
        landings: flights.clone().map(|(landing, _)| landing),
        classes: flights.map(|(_, class)| class),
    }
}

/// The largest difference between two planes in any value, with lengths
/// in metres, times in seconds and the yaw stiffness left out (it is tiny
/// and has its own check).
fn apart(a: &Flown, b: &Flown) -> f64 {
    let lengths = a.lengths.iter().zip(b.lengths).map(|(a, b)| (a - b).abs());
    let glide = a.glide[..2].iter().zip(b.glide).map(|(a, b)| (a - b).abs());
    let landings = a.landings.iter().zip(b.landings).map(|(a, b)| a.0.distance(b.0).max((a.1 - b.1).abs()));
    lengths.chain(glide).chain(landings).fold(0.0, f64::max)
}

#[test]
fn a_dart_whose_frame_is_written_as_turned_flies_like_the_preset() {
    let preset = Preset::ClassicDart.program().shape.orientation;
    assert_eq!(preset.up, Up::RightOfAxis);
    let LineSpec::Through(tail_end, nose_end) = preset.axis else { panic!("the preset names its axis by two points") };
    let published = flown(&dart_with(preset));
    // The throw released to the right ends on the right: the model has
    // left and right where the frame has them.
    assert!(published.landings[1].0.z > 0.05, "{:?}", published.landings);

    let written = [
        // The same axis, up turned by a quarter turn to the right of it.
        ("turned", Orientation { axis: preset.axis, up: turned(0.0, -90.0) }),
        // The axis from the nose to the tail: the nose is pitched over the
        // top by half a turn, and up then lies to the left of the axis.
        // The origin is at the other end of the plane.
        ("pitched over", Orientation { axis: LineSpec::Through(nose_end, tail_end), up: turned(180.0, 90.0) }),
        ("pitched under", Orientation { axis: LineSpec::Through(nose_end, tail_end), up: turned(-180.0, 90.0) }),
    ];
    for (name, orientation) in written {
        let turned = flown(&dart_with(orientation));
        // A frame from another origin sums in another order: a few
        // rounding steps, which a flight of two seconds multiplies.
        assert!(apart(&turned, &published) < 1e-6, "{name}: {turned:?} against {published:?}");
        assert_eq!(turned.classes, published.classes, "{name}");
        assert!((turned.glide[2] / published.glide[2] - 1.0).abs() < 1e-6, "{name}: yaw stiffness");
    }
}

#[test]
fn a_dart_in_another_frame_flies_differently() {
    let preset = Preset::ClassicDart.program().shape.orientation;
    let trim_of = |up: Up| {
        let model = FlightModel::new(&dart_with(Orientation { axis: preset.axis, up })).expect("the dart can fly");
        model.handling(&Environment::default(), &AeroParams::default()).balance.trim
    };
    assert!(trim_of(preset.up).and_then(|trim| trim.glide).is_some());
    // The keel up, the plane on its back: the bends of its wings now point
    // down, and it has no glide.
    let on_its_back = trim_of(turned(0.0, 90.0));
    assert!(on_its_back.and_then(|trim| trim.glide).is_none(), "{on_its_back:?}");
}
