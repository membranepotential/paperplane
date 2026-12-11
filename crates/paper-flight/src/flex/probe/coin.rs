//! The owner's measurement (FX4, `flexible-plane.md`, "The owner's
//! measurement"): the classic dart upside down, its keel clamped between two
//! rulers, a coin on wing 0, the drop of the wing's outer edge read beside
//! it. Upside down, the weight of the coin pushes the wing along the body's
//! `+y`, the way lift pushes it in flight.

use super::*;

/// The coin's centre lies this far in from the outer edge, metres (step 6).
const COIN_IN: f64 = 0.010;

/// Radius of a 1-cent euro coin, 16.25 mm across, metres.
const ONE_CENT_RADIUS: f64 = 0.008125;

/// The places of the owner's measurement on one wing of the dart, body
/// frame. Every place lies on the paper of the wing.
#[derive(Debug, Clone, Copy)]
struct CoinPlaces {
    /// On the wing fold, a given distance in front of its rear end.
    fold: DVec3,
    /// Unit vector in the wing's plane, square to the fold, outward.
    across: DVec3,
    /// Where the line from `fold` along `across` leaves the paper of the
    /// wing: the point whose drop is read.
    edge: DVec3,
    /// The centre of the coin, [`COIN_IN`] from `edge` toward the fold.
    coin: DVec3,
}

impl CoinPlaces {
    /// Distance of the coin's centre from the fold, metres: its lever.
    fn coin_lever(&self) -> f64 {
        (self.coin - self.fold).dot(self.across)
    }

    /// Distance of the reading point from the fold, metres.
    fn edge_lever(&self) -> f64 {
        (self.edge - self.fold).dot(self.across)
    }
}

/// The paper of one wing (a part of the stiffness check): the outlines of
/// its panels, body frame.
struct WingPaper {
    panels: Vec<usize>,
    outlines: Vec<Vec<DVec3>>,
    /// The ends of its fold line, body frame: the rear end first.
    fold: [DVec3; 2],
    /// The point of the wing furthest from its fold line, body frame.
    tip: DVec3,
}

/// A point closer than this to the plane of a panel lies in it, metres: the
/// layers of a wing lie a few hundredths of a millimetre apart, and the
/// fold line runs between them.
const IN_PLANE: f64 = 3e-4;

impl WingPaper {
    fn new(plane: &PlaneGeometry, structure: &Structure, wing: usize) -> WingPaper {
        let com = structure.model().center_of_mass();
        let part = &structure.parts()[wing];
        let outlines =
            part.panels().iter().map(|&p| plane.panels()[p].outline().iter().map(|&c| c - com).collect()).collect();
        // The plane frame's `x` points to the nose (D9): the rear end of the
        // fold has the smaller `x`.
        let [a, b] = part.fold().map(|e| e - com);
        let fold = if a.x < b.x { [a, b] } else { [b, a] };
        WingPaper { panels: part.panels().to_vec(), outlines, fold, tip: part.tip() - com }
    }

    /// Whether `x` lies on a panel of the wing, at least `margin` metres
    /// inside its outline (a negative margin reaches outside).
    fn holds(&self, x: DVec3, margin: f64) -> bool {
        self.outlines.iter().any(|outline| {
            let n = (outline[1] - outline[0]).cross(outline[2] - outline[0]).normalize();
            let count = outline.len();
            let sides =
                (0..count).map(|i| n.cross((outline[(i + 1) % count] - outline[i]).normalize()).dot(x - outline[i]));
            let sides: Vec<f64> = sides.collect();
            // Counter-clockwise outlines put the inside on the left.
            let inside = sides.iter().all(|s| *s >= margin) || sides.iter().all(|s| *s <= -margin);
            (x - outline[0]).dot(n).abs() <= IN_PLANE && inside
        })
    }

    /// The places of the steps with the line across the fold `from_tail`
    /// metres in front of the fold's rear end. Panics if a place is not on
    /// the paper of the wing: the measurement must read and load paper.
    fn places(&self, from_tail: f64) -> CoinPlaces {
        let [rear, front] = self.fold;
        let axis = (front - rear).normalize();
        let fold = rear + axis * from_tail;
        let outward = self.tip - fold;
        let across = (outward - axis * outward.dot(axis)).normalize();
        // Walk out along the line in steps of 0.02 mm until the paper ends,
        // from 1 mm out: the layers' fold lines lie up to 0.4 mm apart.
        let step = 2e-5;
        let last = (50..5000).take_while(|&i| self.holds(fold + across * (i as f64 * step), -1e-9)).last();
        let edge = fold + across * (last.expect("the line starts on the wing") as f64 * step);
        let coin = edge - across * COIN_IN;
        assert!(
            self.holds(coin, ONE_CENT_RADIUS.min(COIN_IN) - 1e-4),
            "the coin {coin} lies on the wing; the edge lies {} mm from the fold",
            (edge - fold).length() * 1e3
        );
        assert!(self.holds(edge, -1e-6) && !self.holds(edge + across * 5e-4, -1e-9), "{edge} is on the edge");
        CoinPlaces { fold, across, edge, coin }
    }

    /// The mesh points around `x` on the wing's own triangles, with the
    /// weights that interpolate there.
    fn under(&self, mesh: &MeshModel, x: DVec3) -> [(usize, f64); 3] {
        let rest = mesh.rest();
        let (triangle, weights) = mesh
            .mesh
            .triangles
            .iter()
            .filter(|t| self.panels.contains(&t.panel))
            .map(|t| {
                let corners = t.corners.map(|i| rest[i]);
                let w = closest_on_triangle(x, corners);
                ((corners[0] * w[0] + corners[1] * w[1] + corners[2] * w[2]).distance(x), t, w)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(distance, t, w)| {
                assert!(distance < IN_PLANE, "{x} lies {distance} m from the mesh of the wing");
                (t, w)
            })
            .expect("the wing has triangles");
        std::array::from_fn(|i| (triangle.corners[i], weights[i]))
    }
}

/// How the dart is held: points of the mesh held still, body frame.
#[derive(Debug, Clone, Copy)]
enum Grip {
    /// Both walls of the keel clamped between two rulers whose edge lies
    /// `free` metres from the wing folds, along the whole keel; `depth`
    /// metres of ruler below that edge (`f64::INFINITY`: all of the keel).
    Rulers { free: f64, depth: f64 },
    /// Clamped as `Rulers` only where the keel lies within `half` metres of
    /// each of the body `x` values in `at`: binder clips without rulers.
    Clips { free: f64, at: [f64; 2], half: f64 },
    /// Both walls clamped between two rulers laid along the keel's bottom
    /// edge (the centre fold), `depth` metres of keel above that edge, where
    /// the keel is at least `depth + clear` deep: the rulers stay `clear`
    /// metres off the wings. The keel walls between rulers and wings give.
    Bottom { depth: f64, clear: f64 },
    /// Right side up, the outer edges of both wings resting on two rulers,
    /// from `from` metres behind the nose to the end of the straight edge:
    /// the dart hangs between them as it hangs from its wings in flight.
    Edges { from: f64 },
}

impl Grip {
    const STEPS: Grip = Grip::Rulers { free: 0.002, depth: f64::INFINITY };

    fn held(self, mesh: &MeshModel, wing: &WingPaper, other: Option<&WingPaper>) -> Vec<HeldAxes> {
        let [rear, front] = wing.fold;
        let fold_height = |x: f64| rear.y + (front.y - rear.y) * ((x - rear.x) / (front.x - rear.x)).clamp(0.0, 1.0);
        // The keel walls lie within 0.4 mm of the middle plane `z = 0`.
        let in_keel = |p: DVec3, free: f64, depth: f64| {
            let below = fold_height(p.x) - p.y;
            p.z.abs() < 0.006 && below > free && below <= free + depth
        };
        let rest = mesh.rest();
        // The keel's bottom edge runs from the nose (the front end of the
        // wing fold) to its lowest point, at the tail.
        let lowest = rest.iter().filter(|p| p.z.abs() < 0.006).min_by(|a, b| a.y.total_cmp(&b.y)).copied();
        let lowest = lowest.expect("a keel");
        let keel_depth =
            |x: f64| fold_height(x) - (front.y + (lowest.y - front.y) * (x - front.x) / (lowest.x - front.x));
        rest.iter()
            .map(|&p| {
                let held = match self {
                    Grip::Rulers { free, depth } => in_keel(p, free, depth),
                    Grip::Clips { free, at, half } => {
                        in_keel(p, free, f64::INFINITY) && at.iter().any(|x| (p.x - x).abs() <= half)
                    }
                    Grip::Edges { from } => {
                        // On the outer edge of the wing's paper: paper here,
                        // none half a millimetre further out; ahead of the
                        // kink where the edge turns into the trailing edge.
                        let on_edge = |w: &WingPaper| {
                            let axis = (w.fold[1] - w.fold[0]).normalize();
                            let out = w.tip - w.fold[0];
                            let out = (out - axis * out.dot(axis)).normalize();
                            let behind_nose = (w.fold[1] - p).dot(axis);
                            let kink = (w.fold[1] - w.tip).dot(axis);
                            w.holds(p, -1e-4)
                                && !w.holds(p + out * 5e-4, -1e-9)
                                && behind_nose > from
                                && behind_nose < kink - 0.002
                        };
                        on_edge(wing) || other.is_some_and(on_edge)
                    }
                    Grip::Bottom { depth, clear } => {
                        let free = keel_depth(p.x) - depth;
                        free >= clear && in_keel(p, free, f64::INFINITY)
                    }
                };
                if held { HeldAxes::ALL } else { HeldAxes::default() }
            })
            .collect()
    }
}

/// The drop of `read`, metres along the body's `+y`, under a coin of 1 g on
/// each of `coins`, the dart held as `held`.
fn sag_per_gram(
    mesh: &MeshModel,
    flexibility: &Flexibility,
    wings: &[&WingPaper],
    coins: &[DVec3],
    read: (usize, DVec3),
) -> f64 {
    let mut load = vec![DVec3::ZERO; mesh.mesh.points.len()];
    for (wing, coin) in wings.iter().zip(coins) {
        for (point, weight) in wing.under(mesh, *coin) {
            load[point] += DVec3::Y * (1e-3 * GRAVITY * weight);
        }
    }
    let bent = flexibility.deflection(&load);
    wings[read.0].under(mesh, read.1).iter().map(|(point, weight)| bent[*point].y * weight).sum()
}

/// The steps' line across the wing lies this far in front of the rear end
/// of the wing fold: half of its 302.8 mm, metres.
const STEPS_FROM_TAIL: f64 = 0.151;

/// The mesh edge for the owner's measurement, metres. The sag under the
/// coin has converged there: a 3 mm mesh changes it by less than 1 %. The
/// flight's mesh of [`MESH_EDGE`](crate::flex::MESH_EDGE) (12 mm) sags 24 % more.
const OWNER_MESH_EDGE: f64 = 0.004;

/// The places of the owner's measurement lie on the paper of the dart's
/// wing where the steps put them. Half-way along the 302.8 mm wing fold,
/// which runs from the nose at 11.25° to the centre fold, the wing is
/// `151.4 mm · tan 11.25°` = 30.1 mm wide; the coin lies 20.1 mm from the
/// fold and inside the wing with its whole rim. FX3's probe put the coin and
/// the reading point 43.6 mm from the fold, off the paper of that line
/// (R11, finding 1).
#[test]
fn the_places_of_the_owners_measurement_lie_on_the_wing() {
    let plane = preset("classic_dart");
    let model = FlightModel::new(&plane).unwrap();
    let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
    let wing = WingPaper::new(&plane, &structure, 0);
    let [rear, front] = wing.fold;
    let length = rear.distance(front);
    assert!((length - 0.297 / 11.25f64.to_radians().cos()).abs() < 1e-3, "fold {length} m");
    let places = wing.places(STEPS_FROM_TAIL);
    let width = (length - STEPS_FROM_TAIL) * 11.25f64.to_radians().tan();
    println!(
        "edge {:.2} mm from the fold (closed form {:.2} mm), coin {:.2} mm",
        places.edge_lever() * 1e3,
        width * 1e3,
        places.coin_lever() * 1e3
    );
    assert!((places.edge_lever() - width).abs() < 5e-4);
    assert!((places.coin_lever() - (width - COIN_IN)).abs() < 5e-4);
    assert!(wing.holds(places.coin + places.across * ONE_CENT_RADIUS, -1e-9), "the coin's rim lies on the wing");
    // FX3's places: 10 mm in from the part's tip, straight across the
    // middle of the fold; the tip lies 53.6 mm out, where the wing is widest.
    let com = model.center_of_mass();
    let tip = structure.parts()[0].tip() - com;
    assert!(!wing.holds(tip - places.across * COIN_IN, 1e-4), "FX3's coin lies beyond the edge");
}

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
