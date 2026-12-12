//! Renders a fixed set of views without a window, for checking the look by
//! eye: the flat packet on the workbench and on the floor, the shaped plane
//! close up, the throw view, a plane
//! far down the hall, a plane low over the floor, stacks of many layers, a
//! phone-sized picture, and the shaped dart from above and from four sides,
//! where a symmetric plane must look symmetric, and every preset pressed
//! flat on the mat and shaped in the hall. The views `hall-*` show the hall
//! alone and `plane-*` the dart in it without a trail; they are the pictures
//! of `docs/aesthetics/README.md`.
//!
//! ```sh
//! cargo run --release -p paper-render --example look -- <folder> [high|low]
//! ```
//!
//! The pictures depend only on the renderer and the quality, so two folders
//! rendered before and after a change that must not change the look can be
//! compared byte for byte.

use std::path::{Path, PathBuf};

use paper_fold::{
    FoldProgram, HingeAngle, LineSpec, Orientation, Packet, PlaneGeometry, Preset, Shape, Up, fold, parse_program,
    shape,
};
use paper_geom::{Angle, DVec2, DVec3};
use paper_render::{
    Camera, Colour, DrawnPile, Exaggeration, Gpu, LinePattern, OrbitCamera, OverlayLine, PlacedPlane, Pose, Quality,
    Renderer, Scene, Setting,
};

const FIELD_OF_VIEW: Angle = Angle::from_degrees(40.0);
const EXAGGERATION: f64 = 4.0;

fn program(file: &str) -> FoldProgram {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../paper-fold").join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    parse_program(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The packet lying on its back, front up, as the app shows it in the Fold
/// step, with the folds of `hinges` opened to their angles.
fn lying(packet: &Packet, hinges: Vec<HingeAngle>) -> Option<PlaneGeometry> {
    let corners = packet.facets().iter().flat_map(|facet| facet.packet_outline().vertices().to_vec());
    let (min, max) = corners
        .fold((DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)), |(min, max), p| (min.min(p), max.max(p)));
    let axis = LineSpec::Free { point: (min + max) / 2.0, direction: Angle::from_degrees(90.0) };
    shape(packet, &Shape { hinges, bends: Vec::new(), orientation: Orientation { axis, up: Up::TowardViewer } }).ok()
}

/// The packet as it lies flat, front up.
fn flat(packet: &Packet) -> PlaneGeometry {
    lying(packet, Vec::new()).expect("a packet lies flat")
}

/// The finished packet of `program` with fold `step` (counted from 0)
/// opened to `degrees`, as the Fold step shows it while that fold turns.
fn half_open_fold(program: &FoldProgram, step: usize, degrees: f64) -> Option<PlaneGeometry> {
    lying(&fold(program).ok()?, vec![HingeAngle { step, angle: Angle::from_degrees(degrees) }])
}

/// Centre and radius of a sphere around the geometry, in the plane frame.
fn bounds(geometry: &PlaneGeometry) -> (DVec3, f64) {
    let mut points = geometry.panels().iter().flat_map(|panel| panel.outline().iter().copied());
    let first = points.next().expect("a plane has panels");
    let (min, max) = points.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
    ((min + max) / 2.0, (max - min).length() / 2.0)
}

/// A camera that looks at `target` from `yaw` and `pitch` at `distance`, as
/// the app's orbit camera does.
fn orbit(target: DVec3, distance: f64, yaw: f64, pitch: f64) -> Camera {
    let mut orbit = OrbitCamera::new(target, distance, Angle::from_degrees(yaw), Angle::from_degrees(pitch));
    orbit.fov_y = FIELD_OF_VIEW;
    orbit.camera()
}

/// The distance at which a sphere of `radius` fills the view of `aspect`.
fn fit(radius: f64, aspect: f64) -> f64 {
    let half_y = FIELD_OF_VIEW.radians() / 2.0;
    let half_x = (half_y.tan() * aspect).atan();
    radius / half_y.min(half_x).sin()
}

struct View<'a> {
    name: String,
    /// `None` for a view of the hall alone.
    geometry: Option<&'a PlaneGeometry>,
    pose: Pose,
    camera: Camera,
    size: [u32; 2],
    setting: Setting,
    overlay: Vec<OverlayLine>,
}

// The interface's colours for the 3D view, from `docs/interface/README.md`.
const VALLEY: (u8, u8, u8) = (0x2B, 0x6C, 0xB0);
const MOUNTAIN: (u8, u8, u8) = (0xB2, 0x3A, 0x27);
const MARKER: (u8, u8, u8) = (0xF2, 0xD6, 0x4B);
const INK: (u8, u8, u8) = (0x1F, 0x2A, 0x2E);
const PENCIL: (u8, u8, u8) = (0x5E, 0x6A, 0x6B);

fn segment(from: DVec3, to: DVec3, (r, g, b): (u8, u8, u8), width: f64) -> OverlayLine {
    OverlayLine { from, to, colour: Colour::from_srgb8(r, g, b), width }
}

/// Fold previews over a flat packet whose middle is at `middle`: a valley
/// fold across, a mountain fold along, and snap marks at the ends of the
/// valley fold, a marker dot on an ink dot.
fn fold_preview(middle: DVec3, half: f64) -> Vec<OverlayLine> {
    let lift = DVec3::Y * 0.001;
    let across = (middle + lift - DVec3::Z * half, middle + lift + DVec3::Z * half);
    let along = (middle + lift - DVec3::X * half, middle + lift + DVec3::X * half);
    let mut lines = segment(across.0, across.1, VALLEY, 3.0).with_pattern(LinePattern::Dashed, 0.012);
    lines.extend(segment(along.0, along.1, MOUNTAIN, 3.0).with_pattern(LinePattern::DashDot, 0.012));
    for end in [across.0, across.1] {
        lines.push(segment(end, end, INK, 16.0));
        lines.push(segment(end, end, MARKER, 11.0));
    }
    lines
}

/// A flight's trail from `start`: a gentle glide that sinks and drifts.
fn trail(start: DVec3) -> Vec<OverlayLine> {
    let point = |i: usize| {
        let t = i as f64 * 0.25;
        start + DVec3::new(t, -0.04 * t * t, 0.015 * t * t)
    };
    (0..40).map(|i| segment(point(i), point(i + 1), PENCIL, 2.0)).collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "usage: look <folder> [high|low]";
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().ok_or(USAGE)?);
    let quality = match args.next().as_deref() {
        None | Some("high") => Quality::High,
        Some("low") => Quality::Low,
        Some(_) => return Err(USAGE.into()),
    };
    std::fs::create_dir_all(&folder)?;
    let gpu = pollster::block_on(Gpu::headless())?;
    let info = gpu.adapter_info();
    println!("adapter: {} ({:?})", info.name, info.backend);
    let mut renderer = Renderer::new(&gpu, Renderer::IMAGE_FORMAT);
    renderer.set_quality(&gpu, quality);
    let exaggeration = Exaggeration::new(EXAGGERATION).ok_or("bad factor")?;

    let dart = program("presets/classic_dart.ron");
    let dart_packet = fold(&dart)?;
    let dart_flat = flat(&dart_packet);
    let dart_shaped = shape(&dart_packet, &dart.shape)?;
    let rolled = program("tests/corpus/dart_nose_rolled_six_times.ron");
    let rolled_flat = flat(&fold(&rolled)?);
    let accordion = program("tests/corpus/accordion_12.ron");
    let accordion_shaped = paper_fold::build(&accordion)?;
    // The dart's upper wing (step 6) half open: it stands up from the
    // packet. The last fold turns the lower wing behind the packet, into
    // the mat.
    let half_open = half_open_fold(&dart, 6, 90.0).ok_or("the dart's wing fold opens")?;
    let presets = Preset::ALL.iter().map(|&preset| {
        let program = preset.program();
        let packet = fold(&program)?;
        Ok((preset, flat(&packet), shape(&packet, &program.shape)?))
    });
    let presets: Vec<(Preset, PlaneGeometry, PlaneGeometry)> =
        presets.collect::<Result<_, Box<dyn std::error::Error>>>()?;

    let wide = [1280, 800];
    let aspect = 1280.0 / 800.0;
    let fold_spot = DVec3::new(1.2, 0.002, 0.0);
    let shape_spot = DVec3::new(1.2, 0.7, 0.0);
    let throw_spot = DVec3::new(0.0, 1.5, 0.25);
    let (centre, radius) = bounds(&dart_flat);
    let (shaped_centre, shaped_radius) = bounds(&dart_shaped);
    let (rolled_centre, _) = bounds(&rolled_flat);
    let (accordion_centre, accordion_radius) = bounds(&accordion_shaped);
    let far = DVec3::new(60.0, 1.1, 0.4);
    let landing = DVec3::new(8.0, 0.3, 0.3);

    let bench = Setting::Workbench.work_surface().ok_or("the workbench has a mat")?;
    let views = [
        View {
            name: "fold-bench".to_owned(),
            geometry: Some(&dart_flat),
            pose: Pose::at(bench),
            camera: orbit(bench + centre, fit(radius, aspect) * 1.2, 0.0, 58.0),
            size: wide,
            setting: Setting::Workbench,
            overlay: fold_preview(bench + centre, radius * 0.6),
        },
        View {
            name: "fold-bench-wide".to_owned(),
            geometry: Some(&dart_flat),
            pose: Pose::at(bench),
            camera: orbit(bench + centre, fit(radius, aspect) * 3.0, -30.0, 40.0),
            size: wide,
            setting: Setting::Workbench,
            overlay: Vec::new(),
        },
        View {
            name: "fold".to_owned(),
            geometry: Some(&dart_flat),
            pose: Pose::at(fold_spot),
            camera: orbit(fold_spot + centre, fit(radius, aspect) * 1.2, 0.0, 58.0),
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        },
        View {
            name: "shape-close".to_owned(),
            geometry: Some(&dart_shaped),
            pose: Pose::at(shape_spot),
            camera: orbit(shape_spot + shaped_centre, fit(shaped_radius, aspect) * 0.75, -38.0, 22.0),
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        },
        View {
            name: "throw".to_owned(),
            geometry: Some(&dart_shaped),
            pose: Pose::at(throw_spot),
            camera: orbit(throw_spot + shaped_centre, fit(shaped_radius, aspect) * 2.6, 14.0, 9.0),
            size: wide,
            setting: Setting::Hall,
            overlay: trail(throw_spot + shaped_centre + DVec3::X * 0.3),
        },
        View {
            name: "flight-60m".to_owned(),
            geometry: Some(&dart_shaped),
            pose: Pose::at(far),
            camera: Camera { eye: DVec3::new(-1.2, 1.7, -0.3), target: far, fov_y: FIELD_OF_VIEW },
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        },
        View {
            name: "flight-60m-chase".to_owned(),
            geometry: Some(&dart_shaped),
            pose: Pose::at(far),
            camera: orbit(far, 1.6, 20.0, 12.0),
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        },
        View {
            name: "landing".to_owned(),
            geometry: Some(&dart_shaped),
            pose: Pose::at(landing),
            camera: orbit(landing, 1.4, 25.0, 32.0),
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        },
        View {
            name: "stack-rolled-nose".to_owned(),
            geometry: Some(&rolled_flat),
            pose: Pose::at(fold_spot),
            camera: orbit(fold_spot + rolled_centre + DVec3::X * 0.1, 0.12, 30.0, 25.0),
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        },
        View {
            name: "stack-accordion".to_owned(),
            geometry: Some(&accordion_shaped),
            pose: Pose::at(shape_spot),
            camera: orbit(shape_spot + accordion_centre, fit(accordion_radius, aspect) * 0.9, -38.0, 22.0),
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        },
        View {
            name: "phone-throw".to_owned(),
            geometry: Some(&dart_shaped),
            pose: Pose::at(throw_spot),
            camera: orbit(throw_spot + shaped_centre, fit(shaped_radius, 390.0 / 844.0) * 2.6, 14.0, 9.0),
            size: [780, 1688],
            setting: Setting::Hall,
            overlay: Vec::new(),
        },
    ];
    // The dart from above and from four sides, where a symmetric plane must
    // look symmetric.
    let symmetry = [("sym-top", 0.0, 85.0), ("sym-yaw0", 0.0, 20.0), ("sym-yaw90", 90.0, 20.0)]
        .into_iter()
        .chain([("sym-yaw180", 180.0, 20.0), ("sym-yaw270", 270.0, 20.0)])
        .map(|(name, yaw, pitch)| View {
            name: name.to_owned(),
            geometry: Some(&dart_shaped),
            pose: Pose::at(shape_spot),
            camera: orbit(shape_spot + shaped_centre, fit(shaped_radius, aspect) * 0.8, yaw, pitch),
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        });
    // Every preset pressed flat on the mat, from above and from the side.
    let pressed = presets.iter().flat_map(|(preset, geometry, _)| {
        let (centre, radius) = bounds(geometry);
        let bottom = DrawnPile::of(geometry, exaggeration).map_or(0.0, |pile| pile.bottom);
        let pose = Pose::at(bench - DVec3::Y * bottom);
        [("above", 0.0, 85.0, 1.1), ("side", 60.0, 8.0, 0.9)].map(|(from, yaw, pitch, distance)| View {
            name: format!("pressed-{}-{from}", preset.id()),
            geometry: Some(geometry),
            pose,
            camera: orbit(bench + centre, fit(radius, aspect) * distance, yaw, pitch),
            size: wide,
            setting: Setting::Workbench,
            overlay: Vec::new(),
        })
    });
    // Every preset shaped, in the hall where the Shape step shows it.
    let shaped = presets.iter().map(|(preset, _, geometry)| {
        let (centre, radius) = bounds(geometry);
        View {
            name: format!("shaped-{}", preset.id()),
            geometry: Some(geometry),
            pose: Pose::at(shape_spot),
            camera: orbit(shape_spot + centre, fit(radius, aspect) * 0.9, -38.0, 22.0),
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        }
    });
    // The dart's last fold half open on the mat, as the Fold step shows it
    // while the fold turns.
    let (half_centre, half_radius) = bounds(&half_open);
    let turning = [View {
        name: "fold-half-open".to_owned(),
        geometry: Some(&half_open),
        pose: Pose::at(bench + DVec3::Y * 0.001),
        camera: orbit(bench + half_centre, fit(half_radius, aspect) * 1.3, -20.0, 40.0),
        size: wide,
        setting: Setting::Workbench,
        overlay: Vec::new(),
    }];
    // The shaped dart above the floor at several heights, with the same
    // patch of floor around its shadow in each picture: the shadow's edge
    // must grow softer with the height.
    let sun = paper_render::sun_direction();
    let heights = [0.1, 0.5, 1.0, 1.8, 4.0].map(|height| {
        let at = DVec3::new(28.5, height, 8.7);
        let shadow = at - sun * (height / sun.y);
        View {
            name: format!("shadow-{:03}cm", (height * 100.0).round()),
            geometry: Some(&dart_shaped),
            pose: Pose::at(at),
            camera: orbit(shadow, 1.3, -90.0, 70.0),
            size: wide,
            setting: Setting::Hall,
            overlay: Vec::new(),
        }
    });
    // The hall's own shadows: the floor and the lit wall down the hall, an
    // arch's foot at the lit wall, and the far end.
    let hall = [
        ("hall-down", DVec3::new(-6.0, 7.0, -12.0), DVec3::new(50.0, 1.0, 10.0)),
        ("hall-arch-foot", DVec3::new(24.0, 1.7, 10.0), DVec3::new(27.0, 1.2, 15.0)),
        ("hall-far-end", DVec3::new(80.0, 3.0, -8.0), DVec3::new(111.0, 4.0, 6.0)),
        // The views of `docs/aesthetics/README.md`: what a thrower sees from
        // the throw line, the end behind the throw line seen from the lane,
        // the hall from under its ridge, one side wall at eye height, and
        // the roof with its beams and skylights.
        ("hall-from-throw-line", DVec3::new(0.0, 1.6, 0.0), DVec3::new(60.0, 2.0, 0.0)),
        ("hall-home-end", DVec3::new(14.0, 2.2, -5.0), DVec3::new(-6.0, 1.5, 2.0)),
        ("hall-from-ridge", DVec3::new(-8.0, 13.0, 0.0), DVec3::new(60.0, 0.0, 0.0)),
        ("hall-across", DVec3::new(20.0, 1.6, -13.0), DVec3::new(24.0, 3.0, 15.0)),
        ("hall-roof", DVec3::new(30.0, 1.6, 0.0), DVec3::new(45.0, 14.0, 0.0)),
    ]
    .map(|(name, eye, target)| View {
        name: name.to_owned(),
        geometry: None,
        pose: Pose::at(DVec3::ZERO),
        camera: Camera { eye, target, fov_y: FIELD_OF_VIEW },
        size: wide,
        setting: Setting::Hall,
        overlay: Vec::new(),
    });
    // The dart in the hall for `docs/aesthetics/README.md`, without a trail:
    // in the hand, in flight seen from the side against the lit wall, and
    // from behind and above.
    let mid_flight = DVec3::new(15.0, 2.2, 0.0);
    let in_hall = [
        ("plane-in-hand", throw_spot, orbit(throw_spot + shaped_centre, fit(shaped_radius, aspect) * 2.6, 14.0, 9.0)),
        (
            "plane-flight-side",
            mid_flight,
            Camera { eye: DVec3::new(14.6, 1.9, -1.6), target: mid_flight, fov_y: FIELD_OF_VIEW },
        ),
        (
            "plane-flight-behind",
            mid_flight,
            Camera { eye: DVec3::new(13.5, 2.75, -0.45), target: mid_flight, fov_y: FIELD_OF_VIEW },
        ),
    ]
    .map(|(name, at, camera)| View {
        name: name.to_owned(),
        geometry: Some(&dart_shaped),
        pose: Pose::at(at),
        camera,
        size: wide,
        setting: Setting::Hall,
        overlay: Vec::new(),
    });
    let all = views
        .into_iter()
        .chain(in_hall)
        .chain(symmetry)
        .chain(pressed)
        .chain(shaped)
        .chain(turning)
        .chain(heights)
        .chain(hall);
    for view in all {
        renderer.set_setting(view.setting);
        let plane = view.geometry.map(|geometry| PlacedPlane { geometry, pose: view.pose, exaggeration });
        let scene = Scene { camera: view.camera, plane, overlay: &view.overlay };
        let image = renderer.render_to_image(&gpu, &scene, view.size)?;
        let path = folder.join(format!("{}.png", view.name));
        image.save_png(&path)?;
        println!("{}", path.display());
    }
    Ok(())
}
