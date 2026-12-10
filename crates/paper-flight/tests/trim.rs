//! EXPERIMENT harness: what the model can do per plane over trim.

mod common;

use std::fs;
use std::path::Path;

use paper_flight::{
    AeroParams, Environment, FlightModel, FlightReport, Glide, Handling, ThrowParams, Trajectory, simulate,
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

fn shaped(program: &FoldProgram, packet: &Packet, setting: &Setting) -> Result<(Shape, PlaneGeometry), String> {
    let mut hinges: Vec<HingeAngle> = program.shape.hinges.clone();
    if let Some(dihedral) = setting.dihedral {
        // The wing folds are the pair of hinges that is opened closest to
        // level.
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
#[ignore = "exploration"]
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
#[ignore = "exploration"]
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
            let xcp = (balance.nose - (balance.center_of_mass + point.pitching_moment / normal)) / balance.length();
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

/// Where the normal force acts on flat plates, as a share of the chord (of
/// the root chord for a delta) behind the leading edge.
#[test]
#[ignore = "exploration"]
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

#[test]
#[ignore = "exploration"]
fn symmetry_probe() {
    for name in chosen() {
        let program = preset(&name);
        let plane = shape(&fold(&program).unwrap(), &program.shape).unwrap();
        let model = FlightModel::new(&plane).unwrap();
        let inertia = model.inertia();
        println!(
            "# {name}: cm z {:.3e} m; I_xz {:.3e}, I_yz {:.3e} of I_xx {:.3e}",
            model.center_of_mass().z,
            inertia.x_axis.z,
            inertia.y_axis.z,
            inertia.x_axis.x
        );
        let added = model.added_mass();
        // The entries that couple a symmetric motion (vx, vy, wz) to an
        // asymmetric one (vz, wx, wy).
        let mut worst: f64 = 0.0;
        for sym in [0, 1, 5] {
            for asym in [2, 3, 4] {
                worst = worst.max(added[sym][asym].abs());
            }
        }
        let largest = added.iter().flatten().fold(0.0f64, |a, b| a.max(b.abs()));
        println!("  added mass: largest coupling entry {worst:.3e}, largest entry {largest:.3e}");
        let speed = list("SPEED", &[15.0])[0];
        let t = ThrowParams { speed, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
        let mut simulation = paper_flight::Simulation::new(model.clone(), t, Environment::default(), params()).unwrap();
        let mut next = 0.0;
        for step in 0..20000 {
            if simulation.step().is_some() {
                break;
            }
            let state = simulation.state();
            let time = step as f64 * 0.0005;
            if time >= next {
                next += 0.1;
                let v = state.orientation.inverse() * state.velocity;
                println!(
                    "  t {time:.2}: z {:+.2e} m, vz(body) {:+.2e}, wx {:+.2e}, wy {:+.2e}, bank {:+.2e}°, speed {:.1}, aoa {:.1}°",
                    state.position.z,
                    v.z,
                    state.angular_velocity.x,
                    state.angular_velocity.y,
                    (state.orientation * DVec3::Z).y.asin().to_degrees(),
                    v.length(),
                    (-v.y).atan2(v.x).to_degrees(),
                );
            }
        }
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

/// How the bank grows after a release with the nose 3° beside the path and
/// 3° of bank: in the glide, and thrown 10° up, at the speeds a plane takes.
#[test]
#[ignore = "exploration"]
fn probe() {
    use paper_flight::{Hall, Simulation};
    let open =
        Environment { hall: Hall { length: 2e4, width: 2e4, height: 2e4, throw_line: 1e4 }, ..Environment::default() };
    let off = Angle::from_degrees(3.0);
    for name in chosen() {
        let program = preset(&name);
        let plane = shape(&fold(&program).unwrap(), &program.shape).unwrap();
        let model = FlightModel::new(&plane).unwrap();
        let handling = model.handling(&Environment::default(), &params());
        let Some(speeds) = handling.throw_speeds() else {
            println!("{name}: takes no speeds");
            continue;
        };
        let trim = handling.balance.trim.unwrap();
        let glide = trim.glide.unwrap();
        println!("{name}: {:?}, sideslip stiffness {:.1e}", handling.yaw_stability(), handling.sideslip_stiffness);
        for (label, speed) in [("slowest", speeds.slowest), ("glide", glide.speed), ("fastest", speeds.fastest)] {
            let in_glide = ThrowParams {
                speed,
                elevation: Angle::from_radians(-glide.descent.radians()),
                pitch_offset: trim.angle_of_attack,
                yaw_offset: off,
                bank: off,
                release_height: 1e4,
                ..ThrowParams::default()
            };
            let thrown = ThrowParams {
                speed,
                elevation: Angle::from_degrees(10.0),
                yaw_offset: off,
                bank: off,
                release_height: 1e4,
                ..ThrowParams::default()
            };
            let mut line = format!("  {label:<8} {speed:>5.2} m/s");
            for throw in [in_glide, thrown] {
                let mut simulation = Simulation::new(model.clone(), throw, open, params()).unwrap();
                let (mut over, mut largest) = (None, [0.0f64; 4]);
                while simulation.time() < 4.0 {
                    simulation.step();
                    let bank = (simulation.state().orientation * DVec3::Z).y.asin().to_degrees().abs();
                    let second = (simulation.time() as usize).min(3);
                    largest[second] = largest[second].max(bank);
                    if bank > 30.0 && over.is_none() {
                        over = Some(simulation.time());
                    }
                }
                line += &format!(
                    " | 30° after {:>5}, largest per second {:>3.0}° {:>3.0}° {:>3.0}° {:>3.0}°",
                    over.map_or("never".to_owned(), |t| format!("{t:.2} s")),
                    largest[0],
                    largest[1],
                    largest[2],
                    largest[3]
                );
            }
            // The real throw in the hall, for comparison.
            let hall = fly(
                &model,
                &handling,
                ThrowParams {
                    speed,
                    elevation: Angle::from_degrees(10.0),
                    yaw_offset: off,
                    bank: off,
                    ..ThrowParams::default()
                },
            );
            println!("{line} | in the hall: {:.1} m, {:.0}°, {}", hall.distance, hall.bank, hall.class);
        }
    }
}

/// The path of a point that keeps the lift coefficient and the glide ratio
/// of the glide, thrown level at `k` times the level speed: the steepest
/// climb and the steepest descent within one swing, degrees. Speeds in
/// units of the level speed, times in units of level speed over gravity.
fn point_path(k: f64, ratio: f64, pull_up: f64, share: f64) -> (f64, f64) {
    let (mut v, mut theta, mut t): (f64, f64, f64) = (k, 0.0, 0.0);
    let (mut up, mut down): (f64, f64) = (0.0, 0.0);
    let dt = 1e-3;
    while t < 9.0 && v > 0.05 && theta.abs() < std::f64::consts::PI {
        let lift = pull_up + (1.0 - pull_up) * theta.cos() / (v * v);
        let dv = -theta.sin() - v * v / ratio * (1.0 - share + share * lift * lift);
        let dtheta = pull_up * (v * v - theta.cos()) / v;
        v += dv * dt;
        theta += dtheta * dt;
        t += dt;
        up = up.max(theta);
        down = down.min(theta);
    }
    (up.to_degrees(), down.to_degrees())
}

/// Level throws at multiples of the level speed: what the flight does and
/// what the point with drag does.
#[test]
#[ignore = "exploration"]
fn band() {
    use paper_flight::{Hall, Simulation};
    let open =
        Environment { hall: Hall { length: 2e4, width: 2e4, height: 2e4, throw_line: 1e4 }, ..Environment::default() };
    for name in chosen() {
        let program = preset(&name);
        let plane = shape(&fold(&program).unwrap(), &program.shape).unwrap();
        let model = FlightModel::new(&plane).unwrap();
        let handling = model.handling(&Environment::default(), &params());
        let Some(glide) = handling.balance.trim.and_then(|trim| trim.glide) else { continue };
        let trim = handling.balance.trim.unwrap();
        let level = glide.level_speed();
        println!(
            "{name}: level speed {level:.2} m/s, glide ratio {:.2}, lift in use {:.2}, pull-up share {:.2}, {:?}, drag from lift {:.2}, takes {}",
            glide.ratio(),
            handling.lift_in_use().unwrap_or(0.0),
            trim.pull_up,
            handling.balance.verdict(),
            trim.drag_from_lift,
            handling.throw_speeds().map_or("no speeds".to_owned(), |s| format!(
                "{:.2} to {:.2} m/s ({:.2} to {:.2} x), loops above {:.2} m/s ({:.2} x)",
                s.slowest,
                s.fastest,
                s.slowest / level,
                s.fastest / level,
                s.loops_above,
                s.loops_above / level
            ))
        );
        for k in list("K", &[0.4, 0.5, 0.62, 0.8, 1.0, 1.34, 1.5, 1.73, 2.0, 2.5, 3.0, 4.0]) {
            let throw = ThrowParams {
                speed: k * level,
                elevation: Angle::ZERO,
                pitch_offset: trim.angle_of_attack,
                release_height: 1e4,
                ..ThrowParams::default()
            };
            let mut simulation = Simulation::new(model.clone(), throw, open, params()).unwrap();
            // One swing of the phugoid lasts π√2 · v₁ / g.
            let swing = std::f64::consts::PI * 2f64.sqrt() * level / 9.80665;
            let (mut up, mut down, mut turned): (f64, f64, f64) = (0.0, 0.0, 0.0);
            let mut before = simulation.state().orientation;
            while simulation.time() < 1.5 * swing {
                simulation.step();
                let state = simulation.state();
                let path = state.velocity.y.atan2(state.velocity.x.hypot(state.velocity.z)).to_degrees();
                let backward = state.velocity.x < 0.0;
                let path = if backward { if path >= 0.0 { 180.0 - path } else { -180.0 - path } } else { path };
                up = up.max(path);
                down = down.min(path);
                // Pitch turned so far, about the body's span axis.
                let step = before.inverse() * state.orientation;
                turned += 2.0 * step.z.atan2(step.w);
                before = state.orientation;
            }
            let (point_up, point_down) = point_path(k, glide.ratio(), trim.pull_up, trim.drag_from_lift);
            println!(
                "  {k:>4.2} x = {:>5.2} m/s | flight: climbs {up:>4.0}°, descends {down:>5.0}°, pitch turned {:>5.0}° | point with drag: {point_up:>4.0}° {point_down:>5.0}°",
                k * level,
                turned.to_degrees()
            );
        }
    }
}
