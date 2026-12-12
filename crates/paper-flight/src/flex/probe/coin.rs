//! The owner's measurement (FX4, `flexible-plane.md`, "The owner's
//! measurement"): the classic dart upside down, its keel clamped between two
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

use std::f64::consts::{FRAC_PI_2, TAU};
use std::path::Path;

use paper_fold::{fold, parse_program, shape};

use super::*;

/// The coin's centre lies this far in from the outer edge, metres (step 6).
const COIN_IN: f64 = 0.010;

/// Radius of a 1-cent euro coin, 16.25 mm across, metres.
const ONE_CENT_RADIUS: f64 = 0.008125;

/// Mass of a 1-cent euro coin, kg.
pub(super) const ONE_CENT_MASS: f64 = 2.30e-3;

/// The places of the owner's measurement on one wing of the dart, body
/// frame. Every place lies on the paper of the wing.
#[derive(Debug, Clone, Copy)]
pub(super) struct CoinPlaces {
    /// On the wing fold, a given distance in front of its rear end.
    fold: DVec3,
    /// Unit vector in the wing's plane, square to the fold, outward.
    across: DVec3,
    /// Where the line from `fold` along `across` leaves the paper of the
    /// wing: the point whose drop is read.
    pub(super) edge: DVec3,
    /// The centre of the coin, [`COIN_IN`] from `edge` toward the fold.
    pub(super) coin: DVec3,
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

/// The places of the owner's measurement of 2026-12-11 on one wing, body
/// frame: a 1-cent coin laid into the wing's rear corner, its rim touching
/// both edges there, and the corner, whose height is read.
#[derive(Debug, Clone, Copy)]
pub(super) struct CornerPlaces {
    pub(super) corner: DVec3,
    pub(super) coin: DVec3,
    /// The corner's distance from the line of the wing fold, metres.
    pub(super) lever: f64,
}

/// The paper of one wing (a part of the stiffness check): the outlines of
/// its panels, body frame.
pub(super) struct WingPaper {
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
    pub(super) fn places(&self, from_tail: f64) -> CoinPlaces {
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

    /// The owner's places: the wing's rear corner is the corner of its
    /// outline furthest behind the nose. The coin's centre lies on the line
    /// that halves the corner's angle, one radius from both edges. Panics if
    /// the coin's rim leaves the paper of the wing.
    fn corner_places(&self) -> CornerPlaces {
        let corners = self.outlines.iter().flat_map(|outline| (0..outline.len()).map(move |i| (outline, i)));
        let (outline, i) = corners.min_by(|(a, i), (b, j)| a[*i].x.total_cmp(&b[*j].x)).expect("a wing has corners");
        let count = outline.len();
        let corner = outline[i];
        let sides = [outline[(i + count - 1) % count], outline[(i + 1) % count]].map(|p| (p - corner).normalize());
        let half = sides[0].angle_between(sides[1]) / 2.0;
        let coin = corner + (sides[0] + sides[1]).normalize() * (ONE_CENT_RADIUS / half.sin());
        let normal = sides[0].cross(sides[1]).normalize();
        let mut rim = (0..32).map(|k| {
            let a = k as f64 * TAU / 32.0;
            coin + (sides[0] * a.cos() + normal.cross(sides[0]) * a.sin()) * (ONE_CENT_RADIUS - 1e-5)
        });
        assert!(rim.all(|p| self.holds(p, -1e-6)), "the coin's rim lies on the wing");
        let axis = (self.fold[1] - self.fold[0]).normalize();
        let out = corner - self.fold[0];
        CornerPlaces { corner, coin, lever: (out - axis * out.dot(axis)).length() }
    }

    /// The mesh points around `x` on the wing's own triangles, with the
    /// weights that interpolate there.
    pub(super) fn under(&self, mesh: &MeshModel, x: DVec3) -> [(usize, f64); 3] {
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

    /// How far the paper of the wing at `x` moved along the body's `+y`
    /// when the mesh moved by `bent`.
    fn rise(&self, mesh: &MeshModel, bent: &[DVec3], x: DVec3) -> f64 {
        self.under(mesh, x).iter().map(|(point, weight)| bent[*point].y * weight).sum()
    }
}

/// How the dart is held: points of the mesh held still, body frame.
#[derive(Debug, Clone, Copy)]
pub(super) enum Grip {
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
    /// Both walls pinched by a hand: where they lie between `below[0]` and
    /// `below[1]` metres below the wing folds, and between `from_tail[0]`
    /// and `from_tail[1]` metres in front of the rear end of the folds.
    Hand { below: [f64; 2], from_tail: [f64; 2] },
}

/// The keel's lowest point, at the tail: the zero of the owner's ruler.
fn keel_bottom(rest: &[DVec3]) -> usize {
    let keel = (0..rest.len()).filter(|&i| rest[i].z.abs() < 0.006);
    keel.min_by(|&a, &b| rest[a].y.total_cmp(&rest[b].y)).expect("a keel")
}

impl Grip {
    const STEPS: Grip = Grip::Rulers { free: 0.002, depth: f64::INFINITY };

    pub(super) fn held(self, mesh: &MeshModel, wing: &WingPaper, other: Option<&WingPaper>) -> Vec<HeldAxes> {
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
        let lowest = rest[keel_bottom(&rest)];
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
                    Grip::Hand { below, from_tail } => {
                        let ahead = p.x - rear.x;
                        in_keel(p, below[0], below[1] - below[0]) && ahead >= from_tail[0] && ahead <= from_tail[1]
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
    let bent = bent_per_gram(mesh, flexibility, wings, coins);
    wings[read.0].rise(mesh, &bent, read.1)
}

/// The displacement of every mesh point under a coin of 1 g on each of
/// `coins`, the load along the body's `+y`.
fn bent_per_gram(mesh: &MeshModel, flexibility: &Flexibility, wings: &[&WingPaper], coins: &[DVec3]) -> Vec<DVec3> {
    let mut load = vec![DVec3::ZERO; mesh.mesh.points.len()];
    for (wing, coin) in wings.iter().zip(coins) {
        for (point, weight) in wing.under(mesh, *coin) {
            load[point] += DVec3::Y * (1e-3 * GRAVITY * weight);
        }
    }
    flexibility.deflection(&load)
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

/// Whether the trailing edge of each wing is bent up as the preset bends it
/// (6°, a crease of the mesh that runs through the wing's rear corner), or
/// left flat. The owner's photos of 2026-12-11 show no bent corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tabs {
    Bent,
    Flat,
}

/// The classic dart with its trailing edges as `tabs` says.
fn classic_dart(tabs: Tabs) -> PlaneGeometry {
    match tabs {
        Tabs::Bent => preset("classic_dart"),
        Tabs::Flat => {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../paper-fold/presets/classic_dart.ron");
            let mut program = parse_program(&std::fs::read_to_string(path).expect("the preset")).expect("a program");
            program.shape.bends.clear();
            shape(&fold(&program).expect("it folds"), &program.shape).expect("it shapes")
        }
    }
}

/// The dart of the owner's measurement of 2026-12-11, meshed: the coin in
/// the rear corner of wing 0.
pub(super) struct OwnersDart {
    pub(super) mesh: MeshModel,
    pub(super) wings: [WingPaper; 2],
    pub(super) places: CornerPlaces,
    /// The keel's lowest point, the zero of the owner's ruler.
    keel: usize,
}

impl OwnersDart {
    pub(super) fn new(tabs: Tabs, params: StiffnessParams, edge: f64) -> OwnersDart {
        let plane = classic_dart(tabs);
        let model = FlightModel::new(&plane).unwrap();
        let structure = Structure::new(&plane, &model, params).unwrap();
        let mesh = MeshModel::new(&plane, model.center_of_mass(), &params, Layers::Loose, edge).unwrap();
        let [left, right] = wings(&structure)[..] else { panic!("two wings") };
        let wings = [left, right].map(|w| WingPaper::new(&plane, &structure, w));
        let places = wings[0].corner_places();
        let keel = keel_bottom(&mesh.rest());
        OwnersDart { mesh, wings, places, keel }
    }

    /// The depth of the keel below the wing fold at the tail, metres.
    fn keel_depth(&self) -> f64 {
        self.wings[0].fold[0].y - self.mesh.rest()[self.keel].y
    }

    fn flexibility(&self, grip: Grip) -> Flexibility {
        let held = grip.held(&self.mesh, &self.wings[0], Some(&self.wings[1]));
        Flexibility::held(&self.mesh.stiffness, &self.mesh.masses(), &held).unwrap()
    }

    /// The displacement of every mesh point under a 1-cent coin on each of
    /// `coins` on wing 0, linear, metres.
    fn bent(&self, flexibility: &Flexibility, coins: &[DVec3]) -> Vec<DVec3> {
        let wings = vec![&self.wings[0]; coins.len()];
        let bent = bent_per_gram(&self.mesh, flexibility, &wings, coins);
        bent.into_iter().map(|d| d * (ONE_CENT_MASS * 1e3)).collect()
    }

    /// How far `x` on wing 0 dropped against the keel's lowest point.
    pub(super) fn drop_at(&self, bent: &[DVec3], x: DVec3) -> f64 {
        self.wings[0].rise(&self.mesh, bent, x) - bent[self.keel].y
    }

    /// The drop of the corner against the keel's lowest point under the
    /// 1-cent coin in the corner, linear, metres, the dart held as `grip`.
    fn drop(&self, grip: Grip) -> f64 {
        self.drop_at(&self.bent(&self.flexibility(grip), &[self.places.coin]), self.places.corner)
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

/// The holds of the owner's dart that the probe compares: first the hold
/// of the new steps (the keel's rear part between two upright books, their
/// tops 25 mm below the wing folds, so that a wing that turns by 35° clears
/// a book 3 cm thick), then the walls held from their lower edge up to 2 mm
/// below the folds, then holds by hand.
pub(super) const HOLDS: [(&str, Grip); 9] = [
    ("two books, tops 25 mm below the folds", Grip::Hand { below: [0.025, f64::INFINITY], from_tail: [0.0, 0.180] }),
    ("walls held up to 2 mm below the folds", Grip::Rulers { free: 0.002, depth: f64::INFINITY }),
    ("walls held up to 10 mm below the folds", Grip::Rulers { free: 0.010, depth: f64::INFINITY }),
    ("walls held up to 25 mm below the folds", Grip::Rulers { free: 0.025, depth: f64::INFINITY }),
    ("rear half only, up to 10 mm below", Grip::Hand { below: [0.010, f64::INFINITY], from_tail: [0.0, 0.151] }),
    ("rear half only, up to 25 mm below", Grip::Hand { below: [0.025, f64::INFINITY], from_tail: [0.0, 0.151] }),
    (
        "pinch 5 to 30 mm below, 0 to 40 mm ahead of the tail",
        Grip::Hand { below: [0.005, 0.030], from_tail: [0.0, 0.040] },
    ),
    ("pinch 5 to 30 mm below, 30 to 70 mm ahead", Grip::Hand { below: [0.005, 0.030], from_tail: [0.030, 0.070] }),
    ("pinch 5 to 30 mm below, 80 to 120 mm ahead", Grip::Hand { below: [0.005, 0.030], from_tail: [0.080, 0.120] }),
];

/// The coin of the owner's measurement lies in the wing's rear corner, on
/// the paper. The corner is the corner of the A4 sheet: its bottom edge
/// meets the wing fold `105 − 297 tan 11.25°` = 45.9 mm from the sheet's
/// side, at 78.75° to the fold, so the corner lies 45.0 mm from the fold
/// line; the keel is `297 sin 11.25°` = 57.9 mm deep at the tail; the coin's
/// centre, 8.125 mm from both edges, lies 38.6 mm from the fold line.
#[test]
fn the_coin_in_the_rear_corner_lies_on_the_wing() {
    let dart = OwnersDart::new(Tabs::Flat, StiffnessParams::default(), 0.012);
    let wing = &dart.wings[0];
    let places = dart.places;
    let axis = (wing.fold[1] - wing.fold[0]).normalize();
    let from_fold = |x: DVec3| {
        let out = x - wing.fold[0];
        (out - axis * out.dot(axis)).length()
    };
    let width = (0.105 - 0.297 * 11.25f64.to_radians().tan()) * 11.25f64.to_radians().cos();
    assert!((places.lever - width).abs() < 3e-4, "corner {} m from the fold", places.lever);
    assert!((dart.keel_depth() - 0.297 * 11.25f64.to_radians().sin()).abs() < 3e-4, "keel {} m", dart.keel_depth());
    assert!((from_fold(places.coin) - 0.0386).abs() < 3e-4, "coin {} m from the fold", from_fold(places.coin));
    assert!((places.corner.distance(places.coin) - ONE_CENT_RADIUS * 2f64.sqrt()).abs() < 1e-5, "a right corner");
}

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
