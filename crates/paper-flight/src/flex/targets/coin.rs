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

use std::f64::consts::TAU;
use std::path::Path;

use paper_fold::{fold, parse_program, shape};

use super::*;

/// The coin's centre lies this far in from the outer edge, metres (step 6).
pub const COIN_IN: f64 = 0.010;

/// Radius of a 1-cent euro coin, 16.25 mm across, metres.
pub const ONE_CENT_RADIUS: f64 = 0.008125;

/// Mass of a 1-cent euro coin, kg.
pub const ONE_CENT_MASS: f64 = 2.30e-3;

/// The places of the owner's measurement on one wing of the dart, body
/// frame. Every place lies on the paper of the wing.
#[derive(Debug, Clone, Copy)]
pub struct CoinPlaces {
    /// On the wing fold, a given distance in front of its rear end.
    pub fold: DVec3,
    /// Unit vector in the wing's plane, square to the fold, outward.
    pub across: DVec3,
    /// Where the line from `fold` along `across` leaves the paper of the
    /// wing: the point whose drop is read.
    pub edge: DVec3,
    /// The centre of the coin, [`COIN_IN`] from `edge` toward the fold.
    pub coin: DVec3,
}

impl CoinPlaces {
    /// Distance of the coin's centre from the fold, metres: its lever.
    pub fn coin_lever(&self) -> f64 {
        (self.coin - self.fold).dot(self.across)
    }

    /// Distance of the reading point from the fold, metres.
    pub fn edge_lever(&self) -> f64 {
        (self.edge - self.fold).dot(self.across)
    }
}

/// The places of the owner's measurement of 2026-12-11 on one wing, body
/// frame: a 1-cent coin laid into the wing's rear corner, its rim touching
/// both edges there, and the corner, whose height is read.
#[derive(Debug, Clone, Copy)]
pub struct CornerPlaces {
    pub corner: DVec3,
    pub coin: DVec3,
    /// The corner's distance from the line of the wing fold, metres.
    pub lever: f64,
}

/// The paper of one wing (a part of the stiffness check): the outlines of
/// its panels, body frame.
pub struct WingPaper {
    pub panels: Vec<usize>,
    pub outlines: Vec<Vec<DVec3>>,
    /// The ends of its fold line, body frame: the rear end first.
    pub fold: [DVec3; 2],
    /// The point of the wing furthest from its fold line, body frame.
    pub tip: DVec3,
}

/// A point closer than this to the plane of a panel lies in it, metres: the
/// layers of a wing lie a few hundredths of a millimetre apart, and the
/// fold line runs between them.
pub const IN_PLANE: f64 = 3e-4;

impl WingPaper {
    pub fn new(plane: &PlaneGeometry, structure: &Structure, wing: usize) -> WingPaper {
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
    pub fn holds(&self, x: DVec3, margin: f64) -> bool {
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
    pub fn places(&self, from_tail: f64) -> CoinPlaces {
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
    pub fn corner_places(&self) -> CornerPlaces {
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
    pub fn under(&self, mesh: &MeshModel, x: DVec3) -> [(usize, f64); 3] {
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
    pub fn rise(&self, mesh: &MeshModel, bent: &[DVec3], x: DVec3) -> f64 {
        self.under(mesh, x).iter().map(|(point, weight)| bent[*point].y * weight).sum()
    }
}

/// How the dart is held: points of the mesh held still, body frame.
#[derive(Debug, Clone, Copy)]
pub enum Grip {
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
pub fn keel_bottom(rest: &[DVec3]) -> usize {
    let keel = (0..rest.len()).filter(|&i| rest[i].z.abs() < 0.006);
    keel.min_by(|&a, &b| rest[a].y.total_cmp(&rest[b].y)).expect("a keel")
}

impl Grip {
    pub const STEPS: Grip = Grip::Rulers { free: 0.002, depth: f64::INFINITY };

    pub fn held(self, mesh: &MeshModel, wing: &WingPaper, other: Option<&WingPaper>) -> Vec<HeldAxes> {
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

/// The displacement of every mesh point under a coin of 1 g on each of
/// `coins`, the load along the body's `+y`.
pub fn bent_per_gram(mesh: &MeshModel, flexibility: &Flexibility, wings: &[&WingPaper], coins: &[DVec3]) -> Vec<DVec3> {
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
pub const STEPS_FROM_TAIL: f64 = 0.151;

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

/// Whether the trailing edge of each wing is bent up as the preset bends it
/// (6°, a crease of the mesh that runs through the wing's rear corner), or
/// left flat. The owner's photos of 2026-12-11 show no bent corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tabs {
    Bent,
    Flat,
}

/// The classic dart with its trailing edges as `tabs` says.
pub fn classic_dart(tabs: Tabs) -> PlaneGeometry {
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
pub struct OwnersDart {
    pub mesh: MeshModel,
    pub wings: [WingPaper; 2],
    pub places: CornerPlaces,
    /// The keel's lowest point, the zero of the owner's ruler.
    pub keel: usize,
}

impl OwnersDart {
    pub fn new(tabs: Tabs, params: StiffnessParams, edge: f64) -> OwnersDart {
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
    pub fn keel_depth(&self) -> f64 {
        self.wings[0].fold[0].y - self.mesh.rest()[self.keel].y
    }

    pub fn flexibility(&self, grip: Grip) -> Flexibility {
        let held = grip.held(&self.mesh, &self.wings[0], Some(&self.wings[1]));
        Flexibility::held(&self.mesh.stiffness, &self.mesh.masses(), &held).unwrap()
    }

    /// The displacement of every mesh point under a 1-cent coin on each of
    /// `coins` on wing 0, linear, metres.
    pub fn bent(&self, flexibility: &Flexibility, coins: &[DVec3]) -> Vec<DVec3> {
        let wings = vec![&self.wings[0]; coins.len()];
        let bent = bent_per_gram(&self.mesh, flexibility, &wings, coins);
        bent.into_iter().map(|d| d * (ONE_CENT_MASS * 1e3)).collect()
    }

    /// How far `x` on wing 0 dropped against the keel's lowest point.
    pub fn drop_at(&self, bent: &[DVec3], x: DVec3) -> f64 {
        self.wings[0].rise(&self.mesh, bent, x) - bent[self.keel].y
    }

    /// The drop of the corner against the keel's lowest point under the
    /// 1-cent coin in the corner, linear, metres, the dart held as `grip`.
    pub fn drop(&self, grip: Grip) -> f64 {
        self.drop_at(&self.bent(&self.flexibility(grip), &[self.places.coin]), self.places.corner)
    }
}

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

/// The holds of the owner's dart that the probe compares: first the hold
/// of the new steps (the keel's rear part between two upright books, their
/// tops 25 mm below the wing folds, so that a wing that turns by 35° clears
/// a book 3 cm thick), then the walls held from their lower edge up to 2 mm
/// below the folds, then holds by hand.
pub const HOLDS: [(&str, Grip); 9] = [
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
