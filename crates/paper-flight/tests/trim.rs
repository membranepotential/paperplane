//! A tool more than a test: what each preset plane does over its trim.
//!
//! The tool bends the rear of both wings of a preset up or down, as a hand
//! does to trim a paper plane, and prints what the flight model says about
//! the result. The bend is a wedge: the paper behind the line from the rear
//! end of the wing fold to a point `depth` ahead of the rear corner of the
//! wing tip, turned by `angle`. Both wings get the same bend.
//!
//! ```sh
//! cargo test --release -p paper-flight --test trim -- --ignored --nocapture --exact sweep
//! ```
//!
//! | Test | Prints | Environment variables |
//! | --- | --- | --- |
//! | `sweep` | Per preset and setting: balance, glide, speeds, yaw, and flights from a toss, a firm throw and a release 3° off; then the best glide ratio and the least sink | `PLANE` (names, comma-separated), `DEPTH` (mm), `ANGLE` (degrees, negative is down), `DIH` (dihedral, degrees) |
//! | `polars` | Lift, drag and centre of pressure of each unbent preset over the angle of attack, with the share of each cause | `PLANE`, `ALPHA`, `SPEED` |
//! | `modes` | The sideways derivatives of each preset in its glide, what each surface adds to them, and the roots of the linearised sideways motion | `PLANE`, `DIH`, `DEPTH`, `ANGLE` |
//! | `plate_polars` | Lift, greatest lift, drag and best glide of flat rectangles and deltas, for the comparison of D28 | `SPEED` |
//! | `plates` | The centre of pressure of flat rectangles and deltas, for the comparison of D23 | `ALPHA` |
//! | `fit` | The throw that comes closest to the flight a source reports | `PLANE`, `SPEEDS`, `ELEVATIONS`, `HEIGHT` |
//! | `throws` | Clean throws of each preset over speed and angle, as published and with other wedges | `PLANE`, `SPEEDS`, `ELEVATIONS`, `HEIGHT`, `DEPTH`, `ANGLE` |
//! | `budget` | What costs the glide: a hand estimate per preset against the model with one term left out at a time | `PLANE`, `SHIFT` |
//! | `mirror_error` | How far each preset is from its mirror image, with and without its bends | `PLANE` |
//! | `bends` | The two bends of one setting, written as in a preset file | `PLANE`, `DEPTH`, `ANGLE` |
//! | `added_mass_at_a_bend` | How far the added mass of each preset steps when the wedge is bent by 0.01° | `PLANE`, `DEPTH` |
//!
//! Results and how they were used: `docs/flight/README.md`, "The trim of
//! the presets" and D23.

mod common;

use std::fs;
use std::path::Path;

use paper_flight::{
    AeroParams, Environment, FlightModel, FlightReport, Glide, Handling, Polar, PolarPoint, ThrowParams, Trajectory,
    simulate,
};
use paper_fold::{
    Bend, Direction, EdgeKind, FlapChoice, FoldProgram, HingeAngle, LineSpec, Packet, PaperPoint, PlaneGeometry, Shape,
    flaps, fold, parse_program, partner_bend, shape, symmetry,
};
use paper_geom::{Angle, DVec2, DVec3};

fn preset(name: &str) -> FoldProgram {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../paper-fold/presets/{name}.ron"));
    parse_program(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The rear free edge of the left wing: its end at the body and its end at
/// the tip, each as a point of the paper and in the plane frame.
#[derive(Debug, Clone, Copy)]
struct RearEdge {
    root: (DVec2, DVec3),
    tip: (DVec2, DVec3),
}

fn rear_edge(plane: &PlaneGeometry) -> RearEdge {
    // Every free edge of a level panel of the left half that faces back.
    let mut edges: Vec<[(DVec2, DVec3); 2]> = Vec::new();
    for panel in plane.panels() {
        let centre = panel.centroid();
        if centre.z > -1e-3 || panel.normal().y.abs() < 0.7 {
            continue;
        }
        let (outline, paper) = (panel.outline(), panel.paper_points());
        for edge in 0..outline.len() {
            let next = (edge + 1) % outline.len();
            if plane.edge_kind(panel, edge) != EdgeKind::SheetEdge {
                continue;
            }
            let along = (outline[next] - outline[edge]).normalize();
            let mut outward = along.cross(panel.normal());
            if outward.dot((outline[edge] + outline[next]) / 2.0 - centre) < 0.0 {
                outward = -outward;
            }
            if outward.x < -0.7 {
                edges.push([(paper[edge], outline[edge]), (paper[next], outline[next])]);
            }
        }
    }
    // The rearmost one, and all that lie on its line of the paper.
    let middle = |edge: &[(DVec2, DVec3); 2]| (edge[0].1.x + edge[1].1.x) / 2.0;
    let rearmost = *edges.iter().min_by(|a, b| middle(a).total_cmp(&middle(b))).expect("a rear edge");
    let along = (rearmost[1].0 - rearmost[0].0).normalize();
    let on_line = |point: DVec2| along.perp_dot(point - rearmost[0].0).abs() < 1e-6;
    let ends: Vec<(DVec2, DVec3)> =
        edges.iter().filter(|edge| on_line(edge[0].0) && on_line(edge[1].0)).flatten().copied().collect();
    let root = *ends.iter().max_by(|a, b| a.1.z.total_cmp(&b.1.z)).expect("a rear edge");
    let tip = *ends.iter().min_by(|a, b| a.1.z.total_cmp(&b.1.z)).expect("a rear edge");
    RearEdge { root, tip }
}

/// The two bends that turn the part of each wing behind a line up by
/// `angle`. The line runs from the root of the rear edge to the point
/// `depth` ahead of the tip of the rear edge.
fn rear_bends(
    program: &FoldProgram,
    packet: &Packet,
    base: &PlaneGeometry,
    depth: f64,
    angle: f64,
) -> Result<[Bend; 2], String> {
    let edge = rear_edge(base);
    let (root, tip) = (edge.root.0, edge.tip.0);
    let along = (tip - root).normalize();
    // Toward the inside of the sheet.
    let size = program.paper.size;
    let centre = DVec2::new(size.width / 2.0, size.height / 2.0);
    let mut inward = along.perp();
    if inward.dot(centre - root) < 0.0 {
        inward = -inward;
    }
    let target = tip + inward * depth;
    // How far the tip of the rear edge lies above its root. The root lies on
    // the line of the bend and stays where it is on the wing.
    let tip_height = |plane: &PlaneGeometry| {
        let height = |of: DVec2| {
            plane
                .panels()
                .iter()
                .flat_map(|panel| panel.paper_points().iter().zip(panel.outline()))
                .filter(|(paper, _)| paper.distance(of) < 1e-6)
                .map(|(_, at)| at.y)
                .fold(f64::MIN, f64::max)
        };
        height(tip) - height(root)
    };
    let mut refused = "no flap behind the line".to_owned();
    let lines = [
        LineSpec::Through(PaperPoint(root), PaperPoint(target)),
        LineSpec::Through(PaperPoint(target), PaperPoint(root)),
    ];
    for line in lines {
        let choices = match flaps(packet, &line) {
            Ok(choices) => choices,
            Err(error) => {
                refused = error.to_string();
                continue;
            }
        };
        let single = (0..choices.len()).map(|flap| FlapChoice::Only(vec![flap]));
        for flaps in single.chain([FlapChoice::All]) {
            // Both sides at once: a plane bent on one side lies askew in its
            // frame. And both directions: the one that leaves the tip higher
            // is the bend up.
            let bent = |direction: Direction| {
                let bend = Bend { line, direction, angle: Angle::from_degrees(angle.abs()), flaps: flaps.clone() };
                let partner = partner_bend(packet, &program.mirror, &[], &bend)
                    .map_err(|error| format!("no mirror bend: {error}"))?;
                let trial = Shape { bends: vec![bend.clone(), partner.clone()], ..program.shape.clone() };
                let plane = shape(packet, &trial).map_err(|error| error.to_string())?;
                Ok::<_, String>(([bend, partner], tip_height(&plane)))
            };
            match (bent(Direction::Valley), bent(Direction::Mountain)) {
                (Ok((valley, high)), Ok((mountain, low))) => {
                    if (high - low).abs() < depth * angle.to_radians().sin().abs() {
                        // The flap does not hold the tip.
                        continue;
                    }
                    return Ok(if (high > low) == (angle > 0.0) { valley } else { mountain });
                }
                (Err(error), _) | (_, Err(error)) => refused = error,
            }
        }
    }
    Err(refused)
}

struct Setting {
    depth: f64,
    angle: f64,
    dihedral: Option<f64>,
}

/// The hinges of the program's shape with the wings raised to `dihedral`
/// degrees. The wing folds are the pair of hinges that is opened closest to
/// level.
fn hinges_with(program: &FoldProgram, dihedral: Option<f64>) -> Result<Vec<HingeAngle>, String> {
    let mut hinges: Vec<HingeAngle> = program.shape.hinges.clone();
    if let Some(dihedral) = dihedral {
        let pairs = symmetry(program).map_err(|e| e.to_string())?.pairs;
        let wing = pairs
            .iter()
            .filter(|(a, _)| hinges.iter().any(|h| h.step == *a))
            .min_by(|(a, _), (b, _)| {
                let off =
                    |step: &usize| (hinges.iter().find(|h| h.step == *step).unwrap().angle.degrees() - 90.0).abs();
                off(a).total_cmp(&off(b))
            })
            .copied()
            .ok_or("no pair of opened folds")?;
        for hinge in hinges.iter_mut().filter(|h| h.step == wing.0 || h.step == wing.1) {
            hinge.angle = Angle::from_degrees(90.0 - dihedral);
        }
    }
    Ok(hinges)
}

fn shaped(program: &FoldProgram, packet: &Packet, setting: &Setting) -> Result<(Shape, PlaneGeometry), String> {
    let hinges = hinges_with(program, setting.dihedral)?;
    let unbent = Shape { hinges, bends: Vec::new(), orientation: program.shape.orientation };
    let base = shape(packet, &unbent).map_err(|e| e.to_string())?;
    if setting.angle == 0.0 {
        return Ok((unbent, base));
    }
    let with = FoldProgram { shape: unbent.clone(), ..program.clone() };
    let bends = rear_bends(&with, packet, &base, setting.depth, setting.angle)?;
    let bent = Shape { bends: bends.to_vec(), ..unbent };
    let plane = shape(packet, &bent).map_err(|e| e.to_string())?;
    Ok((bent, plane))
}

struct Flown {
    distance: f64,
    time: f64,
    class: String,
    bank: f64,
    beside: f64,
}

fn fly(model: &FlightModel, handling: &Handling, throw: ThrowParams) -> Flown {
    let (environment, params) = (Environment::default(), params());
    let trajectory: Trajectory = simulate(model.clone(), throw, environment, params, 30.0).unwrap();
    let report = FlightReport::new(&trajectory, handling, &params).unwrap();
    let bank = trajectory
        .samples
        .iter()
        .filter(|state| state.velocity.length() > 2.0)
        .map(|state| (state.orientation * DVec3::Z).y.asin().to_degrees().abs())
        .fold(0.0, f64::max);
    let class = format!("{:?}", report.class);
    Flown {
        distance: report.numbers.distance,
        time: report.numbers.time_aloft,
        class: class.split([' ', '{']).next().unwrap().to_owned(),
        bank,
        beside: report.numbers.beside,
    }
}

fn throw(speed: f64, sloppy: bool) -> ThrowParams {
    let off = if sloppy { 3.0 } else { 0.0 };
    ThrowParams {
        speed,
        elevation: Angle::from_degrees(10.0),
        yaw_offset: Angle::from_degrees(off),
        bank: Angle::from_degrees(off),
        ..ThrowParams::default()
    }
}

fn row(name: &str, program: &FoldProgram, packet: &Packet, setting: &Setting) -> Option<Glide> {
    let label = format!(
        "{name:<14} {:>4.0} {:>4.0} {:>4}",
        setting.depth * 1e3,
        setting.angle,
        setting.dihedral.map_or("-".to_owned(), |d| format!("{d:.0}"))
    );
    match shaped(program, packet, setting) {
        Ok((_, plane)) => plane_row(&label, &plane),
        Err(refused) => {
            println!("{label}  cannot be shaped: {refused}");
            None
        }
    }
}

/// Prints one row of the table and returns the glide of the plane.
fn plane_row(label: &str, plane: &PlaneGeometry) -> Option<Glide> {
    let model = FlightModel::new(plane).unwrap();
    let (environment, params) = (Environment::default(), params());
    let handling = model.handling(&environment, &params);
    let trim = handling.balance.trim;
    let glide = trim.and_then(|trim| trim.glide);
    let speeds = handling.throw_speeds();
    let number = |value: Option<f64>, digits: usize| value.map_or("-".to_owned(), |v| format!("{v:.digits$}"));
    let flights: Vec<String> = [(5.0, false), (9.0, false), (5.0, true), (9.0, true)]
        .iter()
        .map(|&(speed, sloppy)| {
            let f = fly(&model, &handling, throw(speed, sloppy));
            if sloppy {
                format!("{:>5.1}m {:>3.0}° {:>+5.1}m {:<6.6}", f.distance, f.bank, f.beside, f.class)
            } else {
                format!("{:>5.1}m {:>4.2}s {:<6.6}", f.distance, f.time, f.class)
            }
        })
        .collect();
    let released = match (trim, glide) {
        (Some(trim), Some(glide)) => {
            let f = fly(
                &model,
                &handling,
                ThrowParams {
                    speed: glide.speed,
                    elevation: Angle::from_radians(-glide.descent.radians()),
                    pitch_offset: trim.angle_of_attack,
                    ..ThrowParams::default()
                },
            );
            format!("{:>5.1}m {:>4.2}s", f.distance, f.time)
        }
        _ => "-".to_owned(),
    };
    println!(
        "{label} | {:>5} {:>5} {:>5} {:>5} {:>4} {:>9} {:>9.1e} {:>9.1e} | {} | {} | {} | {} | {}",
        number(trim.map(|t| t.angle_of_attack.degrees()), 1),
        number(glide.map(|g| g.speed), 2),
        number(glide.map(|g| g.ratio()), 2),
        number(glide.map(|g| g.sink()), 2),
        number(handling.lift_in_use(), 2),
        speeds.map_or("-".to_owned(), |s| format!("{:.1}-{:.1}", s.slowest, s.fastest)),
        handling.yaw_stiffness,
        handling.sideslip_stiffness,
        flights[0],
        flights[1],
        released,
        flights[2],
        flights[3],
    );
    glide
}

fn params() -> AeroParams {
    let default = AeroParams::default();
    AeroParams { pressure_centre_shift: list("SHIFT", &[default.pressure_centre_shift])[0], ..default }
}

fn list(name: &str, default: &[f64]) -> Vec<f64> {
    std::env::var(name).ok().map_or(default.to_vec(), |text| text.split(',').filter_map(|v| v.parse().ok()).collect())
}

const PRESETS: [&str; 8] =
    ["classic_dart", "front_four", "heavy_nosed", "nakamura_lock", "suzanne", "the_basic", "the_champ", "the_stable"];

fn chosen() -> Vec<String> {
    std::env::var("PLANE")
        .ok()
        .map_or(PRESETS.iter().map(|s| s.to_string()).collect(), |text| text.split(',').map(str::to_owned).collect())
}

#[test]
#[ignore = "a table for the doc, several minutes"]
fn sweep() {
    println!(
        "plane          d mm    δ°  dih | trim° glide ratio  sink lift    speeds       yaw  sideslip | toss 5 m/s | firm 9 m/s | from glide | 3° off at 5: dist bank beside | 3° off at 9"
    );
    for name in chosen() {
        let program = preset(&name);
        let packet = fold(&program).unwrap();
        let base = shape(&packet, &Shape { bends: Vec::new(), ..program.shape.clone() }).unwrap();
        let edge = rear_edge(&base);
        println!(
            "# {name}: rear edge from ({:.4}, {:.4}) to ({:.4}, {:.4}) on the paper, {:.0} mm long",
            edge.root.0.x,
            edge.root.0.y,
            edge.tip.0.x,
            edge.tip.0.y,
            edge.root.1.distance(edge.tip.1) * 1e3
        );
        let mut glides: Vec<(String, Glide)> = Vec::new();
        let published = plane_row(&format!("{name:<14} as published "), &shape(&packet, &program.shape).unwrap());
        glides.extend(published.map(|glide| ("as published".to_owned(), glide)));
        for dihedral in list("DIH", &[-1.0]) {
            for depth in list("DEPTH", &[20.0, 40.0]) {
                for angle in list("ANGLE", &[0.0, 5.0, 10.0, 15.0, 20.0]) {
                    let setting =
                        Setting { depth: depth * 1e-3, angle, dihedral: (dihedral >= 0.0).then_some(dihedral) };
                    let glide = row(&name, &program, &packet, &setting);
                    glides.extend(glide.map(|glide| (format!("{depth:.0} mm by {angle:.0}°"), glide)));
                }
            }
        }
        let best = |better: &dyn Fn(&Glide, &Glide) -> bool| {
            glides.iter().reduce(|best, next| if better(&next.1, &best.1) { next } else { best })
        };
        if let (Some(flattest), Some(slowest)) =
            (best(&|a, b| a.ratio() > b.ratio()), best(&|a, b| a.sink() < b.sink()))
        {
            println!(
                "# {name}: best glide ratio {:.2} at {:.2} m/s ({}); least sink {:.2} m/s at {:.2} m/s ({})",
                flattest.1.ratio(),
                flattest.1.speed,
                flattest.0,
                slowest.1.sink(),
                slowest.1.speed,
                slowest.0
            );
        }
    }
}

#[test]
#[ignore = "a table for the doc"]
fn polars() {
    let (environment, params) = (Environment::default(), params());
    for name in chosen() {
        let program = preset(&name);
        let packet = fold(&program).unwrap();
        let plane = shape(&packet, &Shape { bends: Vec::new(), ..program.shape.clone() }).unwrap();
        let model = FlightModel::new(&plane).unwrap();
        let angles: Vec<Angle> = list("ALPHA", &[0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 15.0, 20.0, 25.0, 30.0])
            .iter()
            .map(|&a| Angle::from_degrees(a))
            .collect();
        let speed = list("SPEED", &[5.0])[0];
        let polar = model.polar(&environment, &params, speed, &angles);
        let handling = model.handling(&environment, &params);
        let balance = handling.balance;
        println!(
            "# {name}: unbent, {:.2} g, plan area {:.1} cm², wing loading {:.2} N/m², cm {:.1} % of {:.0} mm, at {speed} m/s",
            model.mass() * 1e3,
            polar.reference_area * 1e4,
            model.mass() * environment.gravity / polar.reference_area,
            100.0 * (balance.nose - balance.center_of_mass) / balance.length(),
            balance.length() * 1e3,
        );
        println!(
            "   α°     CL     CD    L/D |  CL: latt  edge   sep  upr |  CD: latt   edge    sep   fric    upr |  xcp %len   Cm"
        );
        for point in &polar.points {
            let c = |force: f64| polar.coefficient(force);
            let (lift, drag) = (point.lift, point.drag);
            // Where the normal force acts, as a share of the length behind the nose.
            let normal = lift.total() * point.angle_of_attack.cos() + drag.total() * point.angle_of_attack.sin();
            let xcp = if normal.abs() > 1e-9 {
                (balance.nose - (balance.center_of_mass + point.pitching_moment / normal)) / balance.length()
            } else {
                f64::NAN
            };
            println!(
                "{:>5.1} {:>6.3} {:>6.4} {:>6.2} | {:>8.3} {:>5.3} {:>5.3} {:>4.3} | {:>8.4} {:>6.4} {:>6.4} {:>6.4} {:>6.4} | {:>6.1} {:>8.4}",
                point.angle_of_attack.degrees(),
                c(lift.total()),
                c(drag.total()),
                point.lift_to_drag(),
                c(lift.lattice),
                c(lift.edge_vortices),
                c(lift.separated),
                c(lift.upright),
                c(drag.lattice),
                c(drag.edge_vortices),
                c(drag.separated),
                c(drag.friction),
                c(drag.upright),
                100.0 * xcp,
                c(point.pitching_moment) / balance.length(),
            );
        }
    }
}

/// How long a motion with the root `(real, imaginary)` takes to halve or to
/// double, in words.
fn pace(root: (f64, f64)) -> String {
    let time = std::f64::consts::LN_2 / root.0.abs();
    let trend = if root.0 < 0.0 { "halves" } else { "doubles" };
    if root.1.abs() < 1e-6 {
        format!("{trend} in {time:.2} s")
    } else {
        format!("swings in {:.2} s, {trend} in {time:.2} s", std::f64::consts::TAU / root.1.abs())
    }
}

/// The sideways motion of each preset in its trimmed glide: the derivatives
/// of the whole plane, what each surface adds to those of the sideslip, and
/// the roots of the linearised motion.
#[test]
#[ignore = "a table for the doc"]
fn modes() {
    let (environment, params) = (Environment::default(), params());
    for name in chosen() {
        let program = preset(&name);
        let packet = fold(&program).unwrap();
        // The published shape, then every dihedral of `DIH` with the
        // published bends, or with each wedge of `DEPTH` and `ANGLE`.
        let mut shapes: Vec<(String, Result<PlaneGeometry, String>)> =
            vec![("as published".to_owned(), shape(&packet, &program.shape).map_err(|e| e.to_string()))];
        for dihedral in list("DIH", &[]) {
            let angles = list("ANGLE", &[]);
            if angles.is_empty() {
                let bent = hinges_with(&program, Some(dihedral)).and_then(|hinges| {
                    shape(&packet, &Shape { hinges, ..program.shape.clone() }).map_err(|e| e.to_string())
                });
                shapes.push((format!("dihedral {dihedral:.0}°"), bent));
            }
            for angle in angles {
                let depth = list("DEPTH", &[20.0])[0];
                let setting = Setting { depth: depth * 1e-3, angle, dihedral: Some(dihedral) };
                shapes.push((
                    format!("dihedral {dihedral:.0}°, wedge {depth:.0} mm by {angle:.0}°"),
                    shaped(&program, &packet, &setting).map(|(_, plane)| plane),
                ));
            }
        }
        for (label, plane) in shapes {
            let plane = match plane {
                Ok(plane) => plane,
                Err(refused) => {
                    println!("# {name}, {label}: cannot be shaped: {refused}");
                    continue;
                }
            };
            let model = FlightModel::new(&plane).unwrap();
            let handling = model.handling(&environment, &params);
            let Some((trim, glide)) = handling.balance.trim.and_then(|trim| Some((trim, trim.glide?))) else {
                println!("# {name}, {label}: no glide");
                continue;
            };
            let corners = plane.panels().iter().flat_map(|panel| panel.outline().to_vec());
            let span = 2.0 * corners.map(|corner| corner.z.abs()).fold(0.0, f64::max);
            let wing = common::Wing { model: model.clone(), area: model.plan_area(), span, speed: glide.speed };
            let at = common::Motion { alpha: trim.angle_of_attack.radians(), ..common::Motion::default() };
            let inertia = model.inertia();
            println!(
                "# {name}, {label}: trim {:.1}°, {:.2} m/s, {:.1}° down; S {:.1} cm², b {:.0} mm, {:.2} g, Ixx {:.2e}, Iyy {:.2e}, Ixy {:.2e} kg m²",
                trim.angle_of_attack.degrees(),
                glide.speed,
                glide.descent.degrees(),
                wing.area * 1e4,
                span * 1e3,
                model.mass() * 1e3,
                inertia.x_axis.x,
                inertia.y_axis.y,
                inertia.x_axis.y,
            );
            let (sideslip, rolling, yawing) = (wing.per_beta(at), wing.per_roll_rate(at), wing.per_yaw_rate(at));
            println!(
                "  CN {:.3} | CYβ {:+.4} Clβ {:+.4} Cnβ {:+.4} | CYp {:+.4} Clp {:+.4} Cnp {:+.4} | CYr {:+.4} Clr {:+.4} Cnr {:+.4}",
                wing.load(at).normal,
                sideslip.side,
                sideslip.roll,
                sideslip.yaw,
                rolling.side,
                rolling.roll,
                rolling.yaw,
                yawing.side,
                yawing.roll,
                yawing.yaw,
            );
            for (slope, centre) in wing.surfaces_per_beta(at) {
                if slope.side.abs().max(slope.roll.abs()).max(slope.yaw.abs()) > 2e-4 {
                    println!(
                        "    surface at ({:>+6.1}, {:>+6.1}, {:>+6.1}) mm from the centre of mass: CNβ {:+.4} CYβ {:+.4} Clβ {:+.4} Cnβ {:+.4}",
                        centre.x * 1e3,
                        centre.y * 1e3,
                        centre.z * 1e3,
                        slope.normal,
                        slope.side,
                        slope.roll,
                        slope.yaw,
                    );
                }
            }
            let throw = ThrowParams {
                speed: glide.speed,
                elevation: Angle::from_radians(-glide.descent.radians()),
                pitch_offset: trim.angle_of_attack,
                ..ThrowParams::default()
            };
            let roots = common::roots(&common::sideways_matrix(&model, throw));
            let mut seen: Vec<String> = Vec::new();
            for root in roots.iter().filter(|root| root.1 >= -1e-6) {
                seen.push(format!("{:+.3}{:+.3}i 1/s: {}", root.0, root.1, pace(*root)));
            }
            println!("  roots: {}", seen.join("; "));
            println!(
                "  yaw stiffness {:.1e}, sideslip stiffness {:.1e}, bank after a release 3° off {:.0}°",
                handling.yaw_stiffness,
                handling.sideslip_stiffness,
                handling.bank_after_error.degrees(),
            );
        }
    }
}

/// Where the normal force acts on flat plates, as a share of the chord (of
/// the root chord for a delta) behind the leading edge.
#[test]
#[ignore = "a table for the doc"]
fn plates() {
    use common::{part, plane};
    let (environment, params) = (Environment::default(), params());
    let angles = list("ALPHA", &[2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0]);
    let rectangle = |ar: f64| {
        let (c, b) = (0.1, 0.1 * ar);
        (
            format!("rectangle AR {ar}"),
            plane(&[part(&[[0.0, 0.0, -b / 2.0], [0.0, 0.0, b / 2.0], [c, 0.0, b / 2.0], [c, 0.0, -b / 2.0]], 1)]),
            c,
            c,
        )
    };
    let delta = |ar: f64| {
        // Root chord c, span b: area b c / 2, AR = 2 b / c.
        let (c, b) = (0.1, 0.05 * ar);
        (format!("delta AR {ar}"), plane(&[part(&[[0.0, 0.0, -b / 2.0], [0.0, 0.0, b / 2.0], [c, 0.0, 0.0]], 1)]), c, c)
    };
    let cases = [
        rectangle(0.25),
        rectangle(0.5),
        rectangle(1.0),
        rectangle(1.5),
        rectangle(2.0),
        rectangle(3.0),
        rectangle(6.0),
        delta(1.0),
        delta(1.5),
        delta(2.0),
    ];
    print!("{:<18}", "x_cp/c at α =");
    angles.iter().for_each(|a| print!(" {a:>6.0}°"));
    println!("   | C_N at the same angles");
    for (name, geometry, chord, nose) in cases {
        let model = FlightModel::new(&geometry).unwrap();
        let polar = model.polar(
            &environment,
            &params,
            5.0,
            &angles.iter().map(|&a| Angle::from_degrees(a)).collect::<Vec<_>>(),
        );
        print!("{name:<18}");
        let mut forces = String::new();
        for point in &polar.points {
            let (sin, cos) = point.angle_of_attack.radians().sin_cos();
            let normal = point.lift.total() * cos + point.drag.total() * sin;
            let at = nose - (model.center_of_mass().x + point.pitching_moment / normal);
            print!(" {:>7.3}", at / chord);
            forces += &format!(" {:>6.3}", polar.coefficient(normal));
        }
        println!("   |{forces}");
    }
}

/// Lift and drag of flat plates over the angle of attack, at the Reynolds
/// number of the measurements they are compared with in the doc (D28): a
/// chord of 9 cm at 8.7 m/s, Reynolds number 52 000.
#[test]
#[ignore = "a table for the doc"]
fn plate_polars() {
    use common::{part, plane};
    let (environment, params) = (Environment::default(), params());
    let speed = list("SPEED", &[8.7])[0];
    let rectangle = |ar: f64| {
        let (c, b) = (0.09, 0.09 * ar);
        let corners = [[0.0, 0.0, -b / 2.0], [0.0, 0.0, b / 2.0], [c, 0.0, b / 2.0], [c, 0.0, -b / 2.0]];
        (format!("rectangle AR {ar}"), plane(&[part(&corners, 1)]))
    };
    let delta = |ar: f64| {
        let (c, b) = (0.09, 0.045 * ar);
        (format!("delta AR {ar}"), plane(&[part(&[[0.0, 0.0, -b / 2.0], [0.0, 0.0, b / 2.0], [c, 0.0, 0.0]], 1)]))
    };
    let cases = [
        rectangle(0.5),
        rectangle(0.75),
        rectangle(1.0),
        rectangle(1.25),
        rectangle(1.5),
        rectangle(2.0),
        rectangle(3.0),
        rectangle(4.0),
        rectangle(6.0),
        delta(0.5),
        delta(1.0),
        delta(2.0),
        delta(4.0),
    ];
    let shown = [5.0, 10.0, 15.0, 20.0, 30.0];
    println!(
        "plate              CL at 5°    10°    15°    20°    30° | greatest CL at | CD at 0° | best L/D at   CL | CD at 10°  20°  30° | (CD − CD0)/CL at 10° 20° 30°"
    );
    for (name, geometry) in cases {
        let model = FlightModel::new(&geometry).unwrap();
        let angles: Vec<Angle> = (0..=120).map(|i| Angle::from_degrees(i as f64 * 0.5)).collect();
        let polar = model.polar(&environment, &params, speed, &angles);
        let c = |force: f64| polar.coefficient(force);
        let at = |degrees: f64| &polar.points[(degrees * 2.0).round() as usize];
        let lifts: Vec<String> = shown.iter().map(|&a| format!("{:>6.2}", c(at(a).lift.total()))).collect();
        let greatest = polar.points.iter().max_by(|a, b| a.lift.total().total_cmp(&b.lift.total())).unwrap();
        let best = polar.best_glide().unwrap();
        let zero = c(at(0.0).drag.total());
        let drags: Vec<String> =
            [10.0, 20.0, 30.0].iter().map(|&a| format!("{:>5.3}", c(at(a).drag.total()))).collect();
        let slopes: Vec<String> = [10.0, 20.0, 30.0]
            .iter()
            .map(|&a| format!("{:>5.3}", (c(at(a).drag.total()) - zero) / c(at(a).lift.total())))
            .collect();
        println!(
            "{name:<18} {} | {:>5.2} at {:>4.1}° | {zero:>8.4} | {:>5.2} at {:>4.1}° {:>4.2} | {} | {}",
            lifts.join(" "),
            c(greatest.lift.total()),
            greatest.angle_of_attack.degrees(),
            best.lift_to_drag(),
            best.angle_of_attack.degrees(),
            c(best.lift.total()),
            drags.join(" "),
            slopes.join(" "),
        );
    }
}

/// The area of the upright panels as seen from the side, m²: the cells of a
/// grid of half a millimetre that one of them covers. Layers that lie on
/// each other count once.
fn side_area(plane: &PlaneGeometry) -> f64 {
    const CELL: f64 = 5e-4;
    let upright: Vec<Vec<DVec2>> = plane
        .panels()
        .iter()
        .filter(|panel| panel.normal().z.abs() > panel.normal().y.abs())
        .map(|panel| panel.outline().iter().map(|corner| DVec2::new(corner.x, corner.y)).collect())
        .collect();
    let corners = || upright.iter().flatten();
    let low = corners().fold(DVec2::INFINITY, |low, corner| low.min(*corner));
    let high = corners().fold(DVec2::NEG_INFINITY, |high, corner| high.max(*corner));
    if upright.is_empty() {
        return 0.0;
    }
    let inside = |outline: &Vec<DVec2>, point: DVec2| {
        let turns = |i: usize| (outline[(i + 1) % outline.len()] - outline[i]).perp_dot(point - outline[i]);
        (0..outline.len()).all(|i| turns(i) >= 0.0) || (0..outline.len()).all(|i| turns(i) <= 0.0)
    };
    let cells = |extent: f64| (extent / CELL).ceil() as usize;
    let covered = (0..cells(high.x - low.x))
        .flat_map(|i| (0..cells(high.y - low.y)).map(move |j| low + DVec2::new(i as f64 + 0.5, j as f64 + 0.5) * CELL))
        .filter(|&point| upright.iter().any(|outline| inside(outline, point)))
        .count();
    covered as f64 * CELL * CELL
}

/// What costs the glide of each preset: a hand estimate for a flat plate of
/// its aspect ratio at its Reynolds number, then the polar of the model
/// without the bends, with one term left out at a time, then the plane as
/// published. See the doc, D28.
///
/// The hand estimate: a thin plate without suction at its leading edge has
/// its force along its normal, so the drag that comes with the lift is
/// `C_L · tan α`, and with the lift slope `a` of Helmbold
/// `C_D = C_D0 + C_L² / a`. That is a span efficiency of `e = a / (π · AR)`.
/// The best glide ratio is then `½ · √(a / C_D0)` and the least sink
/// `√(2 · W / (ρ · S)) · C_D / C_L^1.5` at `C_L = √(3 · C_D0 · a)`.
#[test]
#[ignore = "a table for the doc"]
fn budget() {
    let (environment, default) = (Environment::default(), params());
    let angles: Vec<Angle> = (0..=80).map(|i| Angle::from_degrees(i as f64 * 0.5)).collect();
    for name in chosen() {
        let program = preset(&name);
        let packet = fold(&program).unwrap();
        let published = shape(&packet, &program.shape).unwrap();
        let unbent = shape(&packet, &Shape { bends: Vec::new(), ..program.shape.clone() }).unwrap();
        let (bent_model, model) = (FlightModel::new(&published).unwrap(), FlightModel::new(&unbent).unwrap());
        let handling = bent_model.handling(&environment, &default);
        let trim = handling.balance.trim;
        let glide = trim.and_then(|trim| trim.glide);
        let speed = glide.map_or(5.0, |glide| glide.speed);
        let corners = unbent.panels().iter().flat_map(|panel| panel.outline().to_vec());
        let span = 2.0 * corners.map(|corner| corner.z.abs()).fold(0.0, f64::max);
        let area = model.plan_area();
        let (aspect, chord) = (span * span / area, area / span);
        let loading = model.mass() * environment.gravity / area;
        let reynolds = speed * chord / environment.kinematic_viscosity;
        let sheet = program.paper.size.area();
        let side = side_area(&unbent);
        println!(
            "# {name}: S {:.0} cm², b {:.0} mm, AR {aspect:.2}, mean chord {:.0} mm, {:.2} g, W/S {loading:.2} N/m², at {speed:.2} m/s Re {reynolds:.0}; upright area from the side {:.0} cm²",
            area * 1e4,
            span * 1e3,
            chord * 1e3,
            model.mass() * 1e3,
            side * 1e4,
        );

        // By hand.
        let slope = std::f64::consts::TAU * aspect / (2.0 + (aspect * aspect + 4.0).sqrt());
        let friction = 2.0 * 1.328 / reynolds.sqrt() + default.extra_friction;
        // All layers of the sheet stacked at the front edge over the whole
        // span, with a drag coefficient of 1 on their face: more than any
        // of the presets has.
        let edge = sheet / (area + side) * program.paper.thickness.mm() * 1e-3 * span / area;
        let sink_scale = (2.0 * loading / environment.air_density).sqrt();
        let hand = |label: &str, zero: f64| {
            let lift = (3.0 * zero * slope).sqrt();
            println!(
                "  by hand, {label:<42} CD0 {zero:.4}  e {:.2}  best L/D {:>4.2} at CL {:.2}  least sink {:.2} m/s at CL {lift:.2}",
                slope / (std::f64::consts::PI * aspect),
                0.5 * (slope / zero).sqrt(),
                (zero * slope).sqrt(),
                sink_scale * (zero + lift * lift / slope) / lift.powf(1.5),
            );
        };
        hand("a plate of this aspect ratio:", friction);
        hand("with the friction of the upright area:", friction * (1.0 + side / area));
        hand("with the edge of the stack too:", friction * (1.0 + side / area) + edge);

        // The model without the bends, with one term left out at a time.
        // Each closure gives the drag that counts.
        type Counted = fn(&PolarPoint) -> f64;
        let whole: Counted = |point| point.drag.total();
        let runs: [(&str, AeroParams, Counted); 5] = [
            ("the model, no bends:", default, whole),
            ("without the drag of the upright surfaces:", default, |point| point.drag.total() - point.drag.upright),
            ("without the drag of the edge vortices:", default, |point| point.drag.total() - point.drag.edge_vortices),
            ("with laminar friction alone:", AeroParams { extra_friction: 0.0, ..default }, whole),
            (
                "with the flow attached at every angle:",
                AeroParams { stall_angle: Angle::from_degrees(80.0), ..default },
                whole,
            ),
        ];
        let line = |label: &str, polar: &Polar, counted: Counted| {
            let c = |force: f64| polar.coefficient(force);
            let ratio = |point: &PolarPoint| point.lift.total() / counted(point);
            let sink = |point: &PolarPoint| sink_scale * c(counted(point)) / c(point.lift.total()).powf(1.5);
            let lifting = || polar.points.iter().filter(|point| point.lift.total() > 0.0);
            let best = lifting().max_by(|a, b| ratio(a).total_cmp(&ratio(b))).unwrap();
            let slowest = lifting().min_by(|a, b| sink(a).total_cmp(&sink(b))).unwrap();
            let zero = &polar.points[0];
            println!(
                "  {label:<51} CD0 {:.4} (level {:.4}, upright {:.4})  best L/D {:>4.2} at {:>4.1}° CL {:.2}  least sink {:.2} m/s at {:>4.1}° CL {:.2}",
                c(counted(zero)),
                c(zero.drag.friction),
                c(zero.drag.upright),
                ratio(best),
                best.angle_of_attack.degrees(),
                c(best.lift.total()),
                sink(slowest),
                slowest.angle_of_attack.degrees(),
                c(slowest.lift.total()),
            );
        };
        for (label, params, counted) in runs {
            line(label, &model.polar(&environment, &params, speed, &angles), counted);
        }
        line("the model, as published:", &bent_model.polar(&environment, &default, speed, &angles), whole);
        let trimmed = |label: &str, params: &AeroParams| {
            let trim = bent_model.handling(&environment, params).balance.trim;
            match trim.and_then(|trim| Some((trim, trim.glide?))) {
                Some((trim, glide)) => println!(
                    "  {label:<51} balances at {:.1}°, {:.2} m/s, glide ratio {:.2}, sink {:.2} m/s",
                    trim.angle_of_attack.degrees(),
                    glide.speed,
                    glide.ratio(),
                    glide.sink(),
                ),
                None => println!("  {label:<51} no glide"),
            }
        };
        trimmed("as published, where it balances:", &default);
        trimmed("the same, centre of pressure not moving back:", &AeroParams { pressure_centre_shift: 0.0, ..default });
    }
}

/// The flights that the sources of the presets report: distance in metres and
/// time aloft in seconds. Fold'N Fly: "thrown by a 10yr old", an average,
/// method not stated (pages 0, 1, 2 and 7 of foldnfly.com, read 2026-12-10).
const SOURCE_FLIGHTS: [(&str, f64, f64); 4] =
    [("the_basic", 2.6, 4.0), ("classic_dart", 12.5, 1.4), ("the_stable", 5.5, 2.5), ("heavy_nosed", 7.4, 2.4)];

/// The throw that comes closest to the flight a source reports, per preset
/// as published.
#[test]
#[ignore = "a table for the doc, about a minute"]
fn fit() {
    let speeds = list("SPEEDS", &[3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0]);
    let elevations = list("ELEVATIONS", &[-10.0, 0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0]);
    let height = list("HEIGHT", &[1.3])[0];
    println!(
        "plane          source: dist time | nearest throw: speed elev | flight: dist  time class  | next best throws"
    );
    for (name, distance, time) in SOURCE_FLIGHTS {
        if !chosen().iter().any(|plane| plane == name) {
            continue;
        }
        let program = preset(name);
        let plane = shape(&fold(&program).unwrap(), &program.shape).unwrap();
        let model = FlightModel::new(&plane).unwrap();
        let handling = model.handling(&Environment::default(), &params());
        let mut tried: Vec<(f64, f64, f64, Flown)> = Vec::new();
        for &speed in &speeds {
            for &elevation in &elevations {
                let throw = ThrowParams {
                    speed,
                    elevation: Angle::from_degrees(elevation),
                    release_height: height,
                    ..ThrowParams::default()
                };
                let flown = fly(&model, &handling, throw);
                // A flight that ends behind the thrower is not the one the
                // source measured.
                let off = if flown.distance > 0.0 {
                    (flown.distance / distance).ln().hypot((flown.time / time).ln())
                } else {
                    f64::INFINITY
                };
                tried.push((off, speed, elevation, flown));
            }
        }
        tried.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (_, speed, elevation, best) = &tried[0];
        let others: Vec<String> = tried[1..4]
            .iter()
            .map(|(_, s, e, f)| format!("{s:.0} m/s {e:.0}°: {:.1} m {:.1} s {:.6}", f.distance, f.time, f.class))
            .collect();
        println!(
            "{name:<14} {distance:>10.1} {time:>4.1} | {speed:>19.0} {elevation:>4.0}° | {:>11.1} {:>5.2} {:<6.6} | {}",
            best.distance,
            best.time,
            best.class,
            others.join("; ")
        );
    }
}

/// Clean throws of each preset from a hand at `HEIGHT`: every speed of
/// `SPEEDS` at every angle of `ELEVATIONS`, as published and with each wedge
/// of `DEPTH` and `ANGLE`.
#[test]
#[ignore = "a table for the doc"]
fn throws() {
    let speeds = list("SPEEDS", &[5.0, 7.0, 9.0, 12.0]);
    let elevations = list("ELEVATIONS", &[0.0, 10.0]);
    let height = list("HEIGHT", &[1.5])[0];
    for name in chosen() {
        let program = preset(&name);
        let packet = fold(&program).unwrap();
        let mut shapes: Vec<(String, Result<PlaneGeometry, String>)> =
            vec![("as published".to_owned(), shape(&packet, &program.shape).map_err(|e| e.to_string()))];
        for depth in list("DEPTH", &[20.0]) {
            for angle in list("ANGLE", &[]) {
                let setting = Setting { depth: depth * 1e-3, angle, dihedral: None };
                shapes.push((
                    format!("wedge {depth:.0} mm by {angle:.0}°"),
                    shaped(&program, &packet, &setting).map(|(_, plane)| plane),
                ));
            }
        }
        for (label, plane) in shapes {
            let plane = match plane {
                Ok(plane) => plane,
                Err(refused) => {
                    println!("# {name}, {label}: cannot be shaped: {refused}");
                    continue;
                }
            };
            let model = FlightModel::new(&plane).unwrap();
            let handling = model.handling(&Environment::default(), &params());
            let trim = handling.balance.trim;
            let glide = trim.and_then(|trim| trim.glide);
            println!(
                "# {name}, {label}: balances at {}°, glides at {} m/s with a ratio of {}, speeds {}, {:?}, bank after an error {:.0}°",
                trim.map_or("-".to_owned(), |t| format!("{:.1}", t.angle_of_attack.degrees())),
                glide.map_or("-".to_owned(), |g| format!("{:.2}", g.speed)),
                glide.map_or("-".to_owned(), |g| format!("{:.2}", g.ratio())),
                handling
                    .throw_speeds()
                    .map_or("none".to_owned(), |s| format!("{:.1} to {:.1} m/s", s.slowest, s.fastest)),
                handling.balance.verdict(),
                handling.bank_after_error.degrees(),
            );
            for &elevation in &elevations {
                let row: Vec<String> = speeds
                    .iter()
                    .map(|&speed| {
                        let throw = ThrowParams {
                            speed,
                            elevation: Angle::from_degrees(elevation),
                            release_height: height,
                            ..ThrowParams::default()
                        };
                        let flown = fly(&model, &handling, throw);
                        format!(
                            "{speed:>4.1} m/s: {:>5.1} m {:>4.2} s {:<6.6}",
                            flown.distance, flown.time, flown.class
                        )
                    })
                    .collect();
                println!("  {elevation:>3.0}° up | {}", row.join(" | "));
            }
        }
    }
}

/// How far each preset is from its mirror image: the largest distance of a
/// panel corner from the nearest mirrored corner, the centre of mass beside
/// the plane of symmetry and the two products of inertia that a symmetric
/// plane does not have. As published, without its bends, and without bends
/// with the wings opened to a right angle.
#[test]
#[ignore = "a table for the doc"]
fn mirror_error() {
    println!("plane          shape                 | corner off, m | centre of mass z, m | Ixz, Iyz over Ixx");
    for name in chosen() {
        let program = preset(&name);
        let packet = fold(&program).unwrap();
        let unbent = Shape { bends: Vec::new(), ..program.shape.clone() };
        let square = Shape {
            hinges: unbent
                .hinges
                .iter()
                .map(|hinge| HingeAngle { angle: Angle::from_degrees(90.0), ..*hinge })
                .collect(),
            ..unbent.clone()
        };
        for (label, shape_of) in
            [("as published", &program.shape), ("no bends", &unbent), ("no bends, wings at 90°", &square)]
        {
            let plane = match shape(&packet, shape_of) {
                Ok(plane) => plane,
                Err(refused) => {
                    println!("{name:<14} {label:<21} | cannot be shaped: {refused}");
                    continue;
                }
            };
            let corners: Vec<DVec3> = plane.panels().iter().flat_map(|panel| panel.outline().to_vec()).collect();
            let off = |corner: &DVec3| {
                let mirrored = DVec3::new(corner.x, corner.y, -corner.z);
                corners.iter().map(|other| other.distance(mirrored)).fold(f64::INFINITY, f64::min)
            };
            let worst = corners.iter().map(off).fold(0.0, f64::max);
            let model = FlightModel::new(&plane).unwrap();
            let inertia = model.inertia();
            println!(
                "{name:<14} {label:<21} | {worst:>13.1e} | {:>19.1e} | {:+.1e}, {:+.1e}",
                model.center_of_mass().z,
                inertia.x_axis.z / inertia.x_axis.x,
                inertia.y_axis.z / inertia.x_axis.x,
            );
            // The corners without a mirror image, with their place on the
            // sheet and the rank of their panel in the stack.
            for panel in plane.panels() {
                for (corner, paper) in panel.outline().iter().zip(panel.paper_points()) {
                    if off(corner) > 1e-9 && label == "no bends, wings at 90°" {
                        println!(
                            "    sheet ({:.4}, {:.4}), rank {:>2}, normal ({:+.2}, {:+.2}, {:+.2}): at ({:+.5}, {:+.5}, {:+.5}), {:.1e} m from a mirror image",
                            paper.x,
                            paper.y,
                            panel.stack_rank(),
                            panel.normal().x,
                            panel.normal().y,
                            panel.normal().z,
                            corner.x,
                            corner.y,
                            corner.z,
                            off(corner)
                        );
                    }
                }
            }
        }
    }
}

/// The two bends of a setting, written as in a preset file.
#[test]
#[ignore = "prints the bends of one setting"]
fn bends() {
    let (depth, angle) = (list("DEPTH", &[20.0])[0], list("ANGLE", &[5.0])[0]);
    for name in chosen() {
        let program = preset(&name);
        let packet = fold(&program).unwrap();
        let setting = Setting { depth: depth * 1e-3, angle, dihedral: None };
        match shaped(&program, &packet, &setting) {
            Ok((shape, _)) => {
                println!("// {name}: the rear {depth} mm at the tip, by {angle}°");
                for bend in &shape.bends {
                    let LineSpec::Through(from, to) = bend.line else {
                        unreachable!("the tool bends along two points")
                    };
                    println!(
                        "(\n    line: Through((({:.5}, {:.5})), (({:.5}, {:.5}))),\n    direction: {:?},\n    angle: {:.1},\n    flaps: {:?},\n),",
                        from.0.x,
                        from.0.y,
                        to.0.x,
                        to.0.y,
                        bend.direction,
                        bend.angle.degrees(),
                        bend.flaps
                    );
                }
            }
            Err(refused) => println!("// {name}: cannot be shaped: {refused}"),
        }
    }
}

/// The added mass is summed surface by surface, each as a plate of its own
/// (`src/added_mass.rs`). A bend cuts a wing into two surfaces, so the sum
/// steps at the smallest bend. This prints the size of the step: the
/// largest change of an entry of the matrix, as a share of the largest
/// entry of its kind (force per acceleration, torque per acceleration,
/// torque per angular acceleration).
#[test]
#[ignore = "a table for the doc"]
fn added_mass_at_a_bend() {
    let depth = list("DEPTH", &[20.0])[0];
    for name in chosen() {
        let program = preset(&name);
        let packet = fold(&program).unwrap();
        let flat = Setting { depth: depth * 1e-3, angle: 0.0, dihedral: None };
        let bent = Setting { angle: 0.01, ..flat };
        let (Ok((_, flat)), Ok((_, bent))) = (shaped(&program, &packet, &flat), shaped(&program, &packet, &bent))
        else {
            println!("{name}: cannot be bent");
            continue;
        };
        let (flat, bent) = (FlightModel::new(&flat).unwrap(), FlightModel::new(&bent).unwrap());
        let (before, after) = (flat.added_mass(), bent.added_mass());
        let step = |rows: std::ops::Range<usize>, columns: std::ops::Range<usize>| {
            let entries = || rows.clone().flat_map(|row| columns.clone().map(move |column| (row, column)));
            let largest = entries().map(|(r, c)| before[r][c].abs()).fold(0.0, f64::max);
            entries().map(|(r, c)| (after[r][c] - before[r][c]).abs()).fold(0.0, f64::max) / largest
        };
        let glide = |model: &FlightModel| {
            let handling = model.handling(&Environment::default(), &params());
            handling.balance.trim.and_then(|trim| trim.glide).map_or(f64::NAN, |glide| glide.speed)
        };
        println!(
            "{name:<14} mass {:>5.1} %, coupling {:>5.1} %, inertia {:>5.1} %; glide speed {:.2} -> {:.2} m/s",
            100.0 * step(0..3, 0..3),
            100.0 * step(0..3, 3..6),
            100.0 * step(3..6, 3..6),
            glide(&flat),
            glide(&bent),
        );
    }
}

/// The contract of the tool, on one preset: the bend it makes leaves the
/// plane mirror-symmetric, a bend up raises the angle at which the plane
/// balances and a bend down lowers it.
#[test]
fn a_bend_of_the_rear_edge_keeps_both_sides_alike_and_moves_the_trim() {
    let program = preset("the_stable");
    let packet = fold(&program).unwrap();
    let trim = |angle: f64| {
        let setting = Setting { depth: 0.02, angle, dihedral: None };
        let (shape, plane) = shaped(&program, &packet, &setting).expect("the preset can be bent");
        assert_eq!(shape.bends.len(), if angle == 0.0 { 0 } else { 2 });
        let handling = FlightModel::new(&plane).unwrap().handling(&Environment::default(), &AeroParams::default());
        assert!(!handling.lopsided(), "bent by {angle}°: {handling:?}");
        handling.balance.trim.expect("the preset balances").angle_of_attack.degrees()
    };
    let (down, flat, up) = (trim(-4.0), trim(0.0), trim(8.0));
    assert!(down < flat && flat < up, "{down} {flat} {up}");
}
