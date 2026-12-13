//! The owner's measurement (FX4, `docs/archive/flexible-plane-contracts-and-coin-test-2026-12-11.md`,
//! "The owner's measurement"): the classic dart upside down, its keel clamped between two
//! rulers, a coin on wing 0, the drop of the wing's outer edge read beside
//! it. Upside down, the weight of the coin pushes the wing along the body's
//! `+y`, the way lift pushes it in flight.
//!
//! And the measurement the owner made on 2026-12-11
//! (`docs/flight/measurements.md`): the dart right side up in his hand, a
//! 1-cent coin in the rear corner of a wing, the height of that corner above
//! the keel's lower edge. The model is linear, so the drop under a weight
//! along `−y` equals the rise under the same load along `+y`, which the
//! helpers here compute.

use std::f64::consts::FRAC_PI_2;

use super::*;
use paper_flight::flex::targets::coin::*;

/// The drop of `read`, metres along the body's `+y`, under a coin of 1 g on
/// each of `coins`, the dart held as `held`.
fn sag_per_gram(
    mesh: &MeshModel,
    flexibility: &Flexibility,
    wings: &[&WingPaper],
    coins: &[DVec3],
    read: (usize, DVec3),
) -> f64 {
    let bent = bent_per_gram(mesh, flexibility, wings, coins);
    wings[read.0].rise(mesh, &bent, read.1)
}

/// The mesh edge for the owner's measurement, metres. The sag under the
/// coin has converged there: a 3 mm mesh changes it by less than 1 %. The
/// flight's mesh of [`MESH_EDGE`](MESH_EDGE) (12 mm) sags 24 % more.
const OWNER_MESH_EDGE: f64 = 0.004;

/// The owner's measurement in the model (FX4): sag per gram at the steps'
/// places, by crease stiffness `κ` and paper stiffness `D`; how much the
/// grip and a misplaced coin change it; and the candidates for a sharper
/// measurement: a coin on each wing, lines nearer the tail where the wing
/// is wider, the keel walls left free for 10 mm, the keel clamped along its
/// bottom edge, and the dart hung by its wing edges with a weight on the
/// keel.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_sag_of_a_wing_under_a_coin() {
    let plane = preset("classic_dart");
    let base = StiffnessParams::default();
    let bottom = Grip::Bottom { depth: 0.010, clear: 0.005 };
    const TEN_FREE: Grip = Grip::Rulers { free: 0.010, depth: f64::INFINITY };
    let grips = [
        ("rulers, 2 mm free (steps)", Grip::STEPS),
        ("rulers, 1 mm free", Grip::Rulers { free: 0.001, depth: f64::INFINITY }),
        ("rulers, 3 mm free", Grip::Rulers { free: 0.003, depth: f64::INFINITY }),
        ("rulers, 5 mm free", Grip::Rulers { free: 0.005, depth: f64::INFINITY }),
        ("rulers, 10 mm free", TEN_FREE),
        ("rulers, 15 mm free", Grip::Rulers { free: 0.015, depth: f64::INFINITY }),
        ("rulers 25 mm wide, 2 mm free", Grip::Rulers { free: 0.002, depth: 0.025 }),
        ("two clips 30 mm wide, 2 mm free", Grip::Clips { free: 0.002, at: [-0.04, 0.06], half: 0.015 }),
        ("rulers along the keel's bottom, 10 mm", bottom),
    ];
    let build_with = |crease: f64, stiffer: f64, edge: f64| {
        let params = StiffnessParams {
            crease_stiffness: crease,
            modulus_machine: base.modulus_machine * stiffer,
            modulus_cross: base.modulus_cross * stiffer,
            ..base
        };
        let model = FlightModel::new(&plane).unwrap();
        let structure = Structure::new(&plane, &model, params).unwrap();
        let mesh = MeshModel::new(&plane, model.center_of_mass(), &params, Layers::Loose, edge).unwrap();
        let wings = [WingPaper::new(&plane, &structure, 0), WingPaper::new(&plane, &structure, 2)];
        (mesh, wings)
    };
    let build = |crease: f64, stiffer: f64| build_with(crease, stiffer, OWNER_MESH_EDGE);
    // One coin on wing 0, or one on each wing, the line across `from_tail`
    // in front of the rear end of the fold; the drop of wing 0's edge.
    let sag = |mesh: &MeshModel, wings: &[WingPaper; 2], flexibility: &Flexibility, from_tail: f64, both: bool| {
        let [left, right] = wings;
        let (places, mirror) = (left.places(from_tail), right.places(from_tail));
        let coins = [places.coin, mirror.coin];
        let count = if both { 2 } else { 1 };
        sag_per_gram(mesh, flexibility, &[left, right][..count], &coins[..count], (0, places.edge))
    };

    println!("-- the mesh: the steps, D as built, sag per gram by mesh edge 12 / 8 / 6 / 4 / 3 mm");
    for crease in [0.015, 0.025, 0.045] {
        let sags: Vec<String> = [0.012, 0.008, 0.006, 0.004, 0.003]
            .map(|edge| {
                let (mesh, wings) = build_with(crease, 1.0, edge);
                let held = Grip::STEPS.held(&mesh, &wings[0], None);
                let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
                format!("{:.3}", sag(&mesh, &wings, &flexibility, STEPS_FROM_TAIL, false) * 1e3)
            })
            .into();
        println!("κ {crease} N: {} mm/g", sags.join(" / "));
    }
    println!("-- the grip and the places, κ 0.015 N, D as built, the steps' line");
    let (mesh, wings) = build(0.015, 1.0);
    for (name, grip) in grips {
        let held = grip.held(&mesh, &wings[0], Some(&wings[1]));
        let count = held.iter().filter(|h| **h == HeldAxes::ALL).count();
        let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
        let places = wings[0].places(STEPS_FROM_TAIL);
        let at = |from_tail: f64, inward: f64| {
            let moved = wings[0].places(from_tail);
            sag_per_gram(&mesh, &flexibility, &[&wings[0]], &[moved.coin - moved.across * inward], (0, moved.edge))
        };
        println!(
            "{name} ({count} points held): coin {:.1} mm, edge {:.1} mm from the fold: {:.3} mm/g, both wings {:.3}; line 3 mm ahead/behind {:.3}/{:.3}; coin 1 mm in/out {:.3}/{:.3}; read 5 mm toward the nose {:.3}",
            places.coin_lever() * 1e3,
            places.edge_lever() * 1e3,
            at(STEPS_FROM_TAIL, 0.0) * 1e3,
            sag(&mesh, &wings, &flexibility, STEPS_FROM_TAIL, true) * 1e3,
            at(STEPS_FROM_TAIL + 0.003, 0.0) * 1e3,
            at(STEPS_FROM_TAIL - 0.003, 0.0) * 1e3,
            at(STEPS_FROM_TAIL, 0.001) * 1e3,
            at(STEPS_FROM_TAIL, -0.001) * 1e3,
            sag_per_gram(
                &mesh,
                &flexibility,
                &[&wings[0]],
                &[places.coin],
                (0, wings[0].places(STEPS_FROM_TAIL + 0.005).edge)
            ) * 1e3,
        );
    }

    println!("-- by κ and D: sag per gram of wing 0's edge, mm/g");
    println!(
        "κ N | D × | steps (151 mm) | steps, a coin on each wing | steps at 106 mm | steps at 34 mm | 10 mm free | keel bottom, one coin | keel bottom, a coin on each wing"
    );
    for crease in [0.015, 0.025, 0.045] {
        for stiffer in [0.8, 1.0, 1.25] {
            let (mesh, wings) = build(crease, stiffer);
            let flexibility = |grip: Grip| {
                Flexibility::held(&mesh.stiffness, &mesh.masses(), &grip.held(&mesh, &wings[0], Some(&wings[1])))
                    .unwrap()
            };
            let (steps, ten, keel) = (flexibility(Grip::STEPS), flexibility(TEN_FREE), flexibility(bottom));
            println!(
                "{crease} | {stiffer} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3}",
                sag(&mesh, &wings, &steps, STEPS_FROM_TAIL, false) * 1e3,
                sag(&mesh, &wings, &steps, STEPS_FROM_TAIL, true) * 1e3,
                sag(&mesh, &wings, &steps, 0.106, false) * 1e3,
                sag(&mesh, &wings, &steps, 0.034, false) * 1e3,
                sag(&mesh, &wings, &ten, STEPS_FROM_TAIL, false) * 1e3,
                sag(&mesh, &wings, &keel, STEPS_FROM_TAIL, false) * 1e3,
                sag(&mesh, &wings, &keel, STEPS_FROM_TAIL, true) * 1e3,
            );
        }
    }

    println!(
        "-- right side up, wing edges on two rulers from 60 mm behind the nose, 1 g hung on the keel's bottom under the centre of mass: drop, mm/g"
    );
    println!("κ N | D × | points held | keel bottom | wing folds there");
    for crease in [0.015, 0.025, 0.045] {
        for stiffer in [0.8, 1.0, 1.25] {
            let (mesh, wings) = build(crease, stiffer);
            let held = Grip::Edges { from: 0.060 }.held(&mesh, &wings[0], Some(&wings[1]));
            let count = held.iter().filter(|h| **h == HeldAxes::ALL).count();
            let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
            let rest = mesh.rest();
            // The keel's lowest point within 6 mm of the centre of mass along
            // `x`, and the wing fold's points there.
            let keel = (0..rest.len()).filter(|&i| rest[i].z.abs() < 0.006 && rest[i].x.abs() < 0.006);
            let hook = keel.min_by(|&a, &b| rest[a].y.total_cmp(&rest[b].y)).unwrap();
            let mut load = vec![DVec3::ZERO; rest.len()];
            load[hook] = DVec3::NEG_Y * (1e-3 * GRAVITY);
            let bent = flexibility.deflection(&load);
            let fold_y = wings[0].fold[0].y;
            let folds: Vec<usize> = (0..rest.len())
                .filter(|&i| rest[i].x.abs() < 0.006 && (rest[i].y - fold_y).abs() < 1e-3 && rest[i].z.abs() < 0.002)
                .collect();
            let fold_drop = -folds.iter().map(|&i| bent[i].y).sum::<f64>() / folds.len() as f64;
            println!("{crease} | {stiffer} | {count} | {:.3} | {:.3}", -bent[hook].y * 1e3, fold_drop * 1e3);
        }
    }
}

/// The turn of a wing about its fold under a weight that stays vertical,
/// radians. The linear model turns the level wing by `linear`; the wing
/// starts `start` below level, and the weight's moment arm shortens with the
/// cosine of the angle below level, so `turn = linear · cos(start + turn)`.
fn turn_under_a_vertical_weight(linear: f64, start: f64) -> f64 {
    let (mut low, mut high) = (0.0, FRAC_PI_2 - start);
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if mid < linear * (start + mid).cos() { low = mid } else { high = mid }
    }
    0.5 * (low + high)
}

/// How far a point `lever` metres from the fold drops when the wing turns
/// by `turn` from `start` below level, metres.
fn drop_of_turn(lever: f64, start: f64, turn: f64) -> f64 {
    lever * ((start + turn).sin() - start.sin())
}

/// The owner's readings of 2026-12-11 as the main session reads his words:
/// the height of a wing's rear corner above the keel's lower edge, metres,
/// without the coin and with the 1-cent coin, each as the range he gave.
const READINGS: [(&str, [f64; 2], [f64; 2]); 3] = [
    ("first wing", [0.057, 0.057], [0.030, 0.035]),
    ("other wing, the coin slid", [0.051, 0.052], [0.030, 0.030]),
    ("other wing, bent up first", [0.068, 0.068], [0.048, 0.050]),
];

/// The owner's measurement of 2026-12-11 in the model: the drop of the
/// wing's rear corner under a 1-cent coin in that corner, the dart held by
/// a hand at its keel. By hold, by `κ` and `D`, with the trailing edge bent
/// as the preset bends it or flat; linear, and corrected for the weight
/// that stays vertical while the wing turns; and the owner's readings
/// turned into the linear drop they stand for.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_drop_of_the_rear_corner_in_a_hand() {
    let base = StiffnessParams::default();
    let paper = |crease: f64, machine: f64, cross: f64| StiffnessParams {
        crease_stiffness: crease,
        modulus_machine: base.modulus_machine * machine,
        modulus_cross: base.modulus_cross * cross,
        ..base
    };
    let mm = |x: f64| x * 1e3;
    let corrected = |dart: &OwnersDart, linear: f64| {
        let lever = dart.places.lever;
        drop_of_turn(lever, 0.0, turn_under_a_vertical_weight(linear / lever, 0.0))
    };

    println!("-- the places, D as built, κ 0.015 N");
    for tabs in [Tabs::Bent, Tabs::Flat] {
        let dart = OwnersDart::new(tabs, base, OWNER_MESH_EDGE);
        let p = dart.places;
        println!(
            "{tabs:?}: corner {:.1} mm from the fold, keel {:.1} mm deep, coin centre at {} (corner at {})",
            mm(p.lever),
            mm(dart.keel_depth()),
            p.coin * 1e3,
            p.corner * 1e3
        );
    }

    println!(
        "-- the mesh: flat tabs, two books / walls held up to 2 mm below the folds, drop per 1-cent coin by mesh edge"
    );
    for edge in [0.008, 0.006, 0.004, 0.003] {
        let dart = OwnersDart::new(Tabs::Flat, base, edge);
        println!("{:.0} mm: {:.2} / {:.2} mm", mm(edge), mm(dart.drop(HOLDS[0].1)), mm(dart.drop(HOLDS[1].1)));
    }

    println!("-- the hold, κ 0.015 N, D as built: linear drop of the corner per 1-cent coin (turn), corrected drop");
    println!("hold | bent tabs | flat tabs");
    let darts = [Tabs::Bent, Tabs::Flat].map(|tabs| OwnersDart::new(tabs, base, OWNER_MESH_EDGE));
    for (name, grip) in HOLDS {
        let cells: Vec<String> = darts
            .iter()
            .map(|dart| {
                let linear = dart.drop(grip);
                let turn = (linear / dart.places.lever).to_degrees();
                format!("{:.1} mm ({turn:.0}°), {:.1} mm", mm(linear), mm(corrected(dart, linear)))
            })
            .collect();
        println!("{name} | {}", cells.join(" | "));
    }

    println!("-- by κ and D, flat tabs: linear drop / corrected drop per 1-cent coin, mm");
    let papers = [
        ("as built", 1.0, 1.0),
        ("long side 1.9e-4 only", 1.9 / 3.7, 1.0),
        ("long side 3.0e-4 only", 3.0 / 3.7, 1.0),
        ("both × 1.9/3.7", 1.9 / 3.7, 1.9 / 3.7),
        ("both × 3.0/3.7", 3.0 / 3.7, 3.0 / 3.7),
    ];
    let grips = [HOLDS[0], HOLDS[1], HOLDS[7]];
    println!("κ N | D | {} | line 106 mm, edge, two books", grips.map(|g| g.0).join(" | "));
    // The linear drops with the paper as built, by `κ`, for the readings.
    let mut as_built = Vec::new();
    for crease in [0.015, 0.025, 0.045, 0.075] {
        for (name, machine, cross) in papers {
            let dart = OwnersDart::new(Tabs::Flat, paper(crease, machine, cross), OWNER_MESH_EDGE);
            let linear = grips.map(|(_, grip)| dart.drop(grip));
            let cells = linear.map(|l| format!("{:.1} / {:.1}", mm(l), mm(corrected(&dart, l))));
            let line = dart.wings[0].places(0.106);
            let books = dart.bent(&dart.flexibility(HOLDS[0].1), &[line.coin]);
            println!("{crease} | {name} | {} | {:.2}", cells.join(" | "), mm(dart.drop_at(&books, line.edge)));
            if machine == 1.0 && cross == 1.0 {
                as_built.push((crease, linear));
            }
        }
    }

    let dart = &darts[1];
    let (keel, lever) = (dart.keel_depth(), dart.places.lever);
    println!(
        "-- the owner's readings, the model's flat dart: start and end below level, turn, drop, the linear drop they stand for"
    );
    let below = |height: f64| ((keel - height) / lever).asin();
    for (name, without, with) in READINGS {
        let [(s0, e0, l0), (s1, e1, l1)] = [(without[0], with[1]), (without[1], with[0])].map(|(before, after)| {
            let (start, end) = (below(before), below(after));
            (start, end, lever * (end - start) / end.cos())
        });
        println!(
            "{name}: start {:.1}° to {:.1}°, end {:.1}° to {:.1}°, turn {:.1}° to {:.1}°, drop {:.1} to {:.1} mm, linear {:.1} to {:.1} mm",
            s0.to_degrees(),
            s1.to_degrees(),
            e0.to_degrees(),
            e1.to_degrees(),
            (e0 - s0).to_degrees(),
            (e1 - s1).to_degrees(),
            mm(drop_of_turn(lever, s0, e0 - s0)),
            mm(drop_of_turn(lever, s1, e1 - s1)),
            mm(l0),
            mm(l1)
        );
        // The model's drop from the same start, corrected, by `κ` and hold.
        let start = below(0.5 * (without[0] + without[1]));
        let cells: Vec<String> = as_built
            .iter()
            .map(|(crease, linear)| {
                let drops =
                    linear.map(|l| mm(drop_of_turn(lever, start, turn_under_a_vertical_weight(l / lever, start))));
                format!("κ {crease}: {:.1} / {:.1} / {:.1}", drops[0], drops[1], drops[2])
            })
            .collect();
        println!(
            "   model from {:.1}°, D as built, corrected, {}: {}",
            start.to_degrees(),
            grips.map(|g| g.0).join(" / "),
            cells.join("; ")
        );
    }

    println!(
        "-- the shape of the loaded wing, flat tabs, κ 0.015 N, D as built, two books: drop along the trailing edge, linear"
    );
    let flexibility = dart.flexibility(HOLDS[0].1);
    let bent = dart.bent(&flexibility, &[dart.places.coin]);
    let rear = dart.wings[0].fold[0];
    let profile: Vec<String> = [0.0, 0.25, 0.5, 0.75, 1.0]
        .iter()
        .map(|f| {
            let x = rear + (dart.places.corner - rear) * *f;
            format!("{:.0} %: {:.1} mm", f * 100.0, mm(dart.drop_at(&bent, x)))
        })
        .collect();
    println!("from the fold's rear end to the corner: {}", profile.join(", "));
    // The slope of the paper under the coin against the slope of the line
    // from the fold to the corner, both linear.
    let wing = &dart.wings[0];
    let axis = (wing.fold[1] - wing.fold[0]).normalize();
    let out = dart.places.coin - wing.fold[0];
    let across = (out - axis * out.dot(axis)).normalize();
    let step = 0.002;
    let slope = |d: DVec3| {
        (dart.drop_at(&bent, dart.places.coin + d * step) - dart.drop_at(&bent, dart.places.coin - d * step))
            / (2.0 * step)
    };
    let under_coin = slope(across).hypot(slope(axis));
    let chord = dart.drop(HOLDS[0].1) / lever;
    println!(
        "slope under the coin {:.2} (across {:.2}, along {:.2}), line from the fold to the corner {:.2}: ratio {:.2}",
        under_coin,
        slope(across),
        slope(axis),
        chord,
        under_coin / chord
    );

    println!(
        "-- how sharp each step set is, flat tabs, D as built, one 1-cent coin: drop at κ 0.015 / 0.025 / 0.045 / 0.075 N, mm"
    );
    for (name, grip) in [HOLDS[0], HOLDS[1], HOLDS[7]] {
        let rows: Vec<[f64; 4]> = [0.015, 0.025, 0.045, 0.075]
            .iter()
            .map(|&crease| {
                let dart = OwnersDart::new(Tabs::Flat, paper(crease, 1.0, 1.0), OWNER_MESH_EDGE);
                let flexibility = dart.flexibility(grip);
                let at = |from_tail: f64| {
                    let places = dart.wings[0].places(from_tail);
                    dart.drop_at(&dart.bent(&flexibility, &[places.coin]), places.edge)
                };
                let linear = dart.drop_at(&dart.bent(&flexibility, &[dart.places.coin]), dart.places.corner);
                [linear, corrected(&dart, linear), at(0.106), at(STEPS_FROM_TAIL)]
            })
            .collect();
        let column = |i: usize| rows.iter().map(|r| format!("{:.2}", mm(r[i]))).collect::<Vec<_>>().join(" / ");
        println!(
            "{name}: corner, linear {}; corrected {}; line 106 mm, edge {}; line 151 mm, edge {}",
            column(0),
            column(1),
            column(2),
            column(3)
        );
    }

    println!("-- the book hold's tolerance, κ 0.015 N, D as built: corner linear / corrected, line 106 mm edge, mm");
    let line = dart.wings[0].places(0.106);
    for (gap, length) in [(0.015, 0.18), (0.020, 0.18), (0.025, 0.18), (0.030, 0.18), (0.025, 0.15), (0.025, 0.22)] {
        let flexibility = dart.flexibility(Grip::Hand { below: [gap, f64::INFINITY], from_tail: [0.0, length] });
        let linear = dart.drop_at(&dart.bent(&flexibility, &[dart.places.coin]), dart.places.corner);
        let b = dart.drop_at(&dart.bent(&flexibility, &[line.coin]), line.edge);
        println!(
            "tops {:.0} mm below the folds, books {:.0} mm long: {:.1} / {:.1}; {:.2}",
            mm(gap),
            mm(length),
            mm(linear),
            mm(corrected(dart, linear)),
            mm(b)
        );
    }
}
