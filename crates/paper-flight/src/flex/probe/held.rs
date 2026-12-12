//! A blank A4 sheet of the program's paper, held level at a corner or at the
//! middle of a short edge, under a share of its own weight, on the mesh with
//! exact angles (D105). A share below 1 stands for air that carries part of
//! the weight. No measurement and no closed form exists for this case; it is
//! the case in which paper must bend in one direction only, and the one that
//! a method for bending inside a part is tested on (D106).

use paper_fold::fixtures::flat_sheet;

use super::*;
use crate::flex::checks::{holding, weight};
use crate::flex::energy::balance::{Balance, HeldMesh, NoBalance};
use crate::flex::energy::exact::ExactSprings;

/// The side of the square patch of the sheet that the hold grips, metres.
const GRIP: f64 = 0.030;

/// Where the sheet is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hold {
    /// A square of [`GRIP`] in one corner.
    Corner,
    /// A strip of [`GRIP`] by twice that at the middle of a short edge.
    ShortEdge,
}

impl Hold {
    pub const BOTH: [Hold; 2] = [Hold::Corner, Hold::ShortEdge];

    /// Whether the hold grips the point `p` of the flat sheet (long side
    /// along `x`, centre at the origin).
    fn grips(self, p: DVec3) -> bool {
        let near_the_edge = p.x < -0.1485 + GRIP + 1e-4;
        match self {
            Hold::Corner => near_the_edge && p.z < -0.105 + GRIP + 1e-4,
            Hold::ShortEdge => near_the_edge && p.z.abs() < GRIP + 1e-4,
        }
    }
}

/// The held sheet on a mesh.
pub(super) struct HeldSheet {
    pub mesh: MeshModel,
    pub held: Vec<HeldAxes>,
}

impl HeldSheet {
    /// `edge` is the edge of the mesh's triangles, metres.
    pub fn new(hold: Hold, edge: f64) -> HeldSheet {
        let mesh = MeshModel::new(&flat_sheet(), DVec3::ZERO, &StiffnessParams::default(), Layers::Loose, edge)
            .expect("a mesh of the flat sheet");
        let held = holding(&mesh, |p| hold.grips(p));
        HeldSheet { mesh, held }
    }

    /// The sheet's own weight times `share`, newtons per point.
    pub fn load(&self, share: f64) -> Vec<DVec3> {
        weight(&self.mesh).iter().map(|f| *f * share).collect()
    }

    /// The balances of the mesh with exact angles under each of `shares` of
    /// the weight, every one reached from the one before. It ends with the
    /// first share that has no balance.
    pub fn reference(&self, shares: &[f64], stretch: f64) -> Vec<Result<Balance, NoBalance>> {
        let springs = ExactSprings::new(&self.mesh.springs).expect("one layer").with_stretch_times(stretch);
        let held = HeldMesh::new(&springs, self.held.clone());
        let mut balances: Vec<Result<Balance, NoBalance>> = Vec::new();
        let mut last = held.unloaded();
        for &share in shares {
            let next = held.balance(&last, &self.load(share));
            let failed = next.is_err();
            if let Ok(balance) = &next {
                last = balance.clone();
            }
            balances.push(next);
            if failed {
                break;
            }
        }
        balances
    }

    /// The shape under `share` of the weight by the stiffness matrix of the
    /// build, with small angles.
    pub fn linear(&self, share: f64) -> Vec<DVec3> {
        let flexibility = Flexibility::held(&self.mesh.stiffness, &self.mesh.masses(), &self.held).expect("held");
        let moved = flexibility.deflection(&self.load(share));
        self.mesh.rest().iter().zip(&moved).map(|(x, u)| *x + *u).collect()
    }
}

/// How a shape of a flat sheet is bent.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bend {
    /// The furthest any point has moved, metres.
    pub moved: f64,
    /// The largest turn of a triangle from the flat sheet, degrees.
    pub slope: f64,
    /// The sum over the inner points of the mesh of how far the angles of
    /// the triangles around the point miss a full turn, steradians: the
    /// area that the shape's normals cover on the unit sphere. Zero for a
    /// sheet bent without stretch (Gauss's Theorema Egregium: bending
    /// without stretch keeps the curvature of a surface, and a flat sheet
    /// has none); a dome or a saddle has it.
    pub two_way: f64,
}

pub(super) fn bend_of(mesh: &MeshModel, x: &[DVec3]) -> Bend {
    let rest = mesh.rest();
    let mut around = vec![0.0; x.len()];
    let mut sides: std::collections::BTreeMap<(usize, usize), usize> = std::collections::BTreeMap::new();
    for t in &mesh.mesh.triangles {
        for k in 0..3 {
            let (a, b, c) = (t.corners[k], t.corners[(k + 1) % 3], t.corners[(k + 2) % 3]);
            around[a] += (x[b] - x[a]).angle_between(x[c] - x[a]);
            *sides.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut inner = vec![true; x.len()];
    for (&(a, b), _) in sides.iter().filter(|(_, count)| **count == 1) {
        inner[a] = false;
        inner[b] = false;
    }
    Bend {
        moved: x.iter().zip(&rest).map(|(x, r)| x.distance(*r)).fold(0.0, f64::max),
        slope: largest_slope(mesh, x),
        two_way: (0..x.len()).filter(|&i| inner[i]).map(|i| (std::f64::consts::TAU - around[i]).abs()).sum(),
    }
}

/// The shares of the weight of the tables and tests: the reference's largest
/// slope passes 30° inside them for both holds.
pub(super) const SHARES: [f64; 8] = [0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5];

/// A sheet held at a corner or at an edge bends as paper that cannot
/// stretch: in one direction at every point, and by the same amount
/// whatever its stretch stiffness is.
///
/// The source is Gauss's Theorema Egregium: a surface bent without stretch
/// keeps its curvature, and that of a flat sheet is zero, so it can only
/// curl one way. Paper stretches so much less easily than it bends
/// (`E·t` L² over `D` is 10⁸ for a sheet of 0.3 m) that a held sheet takes
/// such a shape. The mesh with small angles does not know this: it bends
/// the same sheet into a dome.
///
/// Each hold at the share of the weight at which the sheet slopes by about
/// 20°, on the 12 mm mesh. The area that the normals cover on the unit
/// sphere, zero for a one-way bend: 0.0018 and 0.0027 sr, against 0.037 and
/// 0.094 sr for the mesh with small angles; 0.0008 and 0.0013 sr with four
/// times the stretch stiffness. The furthest point moves by 98.9 and
/// 80.4 mm, and by 97.7 and 79.5 mm with four times the stretch stiffness.
///
/// No measurement and no closed form gives the size of the bend, so the
/// test does not bound it. It depends on the mesh as the stiffness with
/// small angles does: on meshes of 12, 8, 6 and 4 mm the furthest point
/// moves by 98.9, 88.3, 85.7 and 81.5 mm (corner) and by 80.4, 70.2, 70.2
/// and 67.8 mm (edge), which is 0.74 to 0.78 and 0.69 to 0.72 of the mesh
/// with small angles on every one of them. The area of the normals grows
/// on finer meshes, to 0.0033 and 0.0040 sr at 4 mm (0.030 and 0.078 sr
/// with small angles): a sheet curls the other way in a band of about
/// 3 mm along its free edges, which a finer mesh shows
/// (`the_held_sheet_by_mesh_and_load`).
#[test]
fn a_held_sheet_bends_one_way_and_as_paper_that_cannot_stretch() {
    for (hold, share) in [(Hold::Corner, 0.02), (Hold::ShortEdge, 0.05)] {
        let sheet = HeldSheet::new(hold, 0.012);
        let bend = |stretch: f64| {
            let balance = sheet.reference(&[share], stretch).swap_remove(0).expect("a balance");
            bend_of(&sheet.mesh, balance.shape())
        };
        let (paper, stiffer, linear) = (bend(1.0), bend(4.0), bend_of(&sheet.mesh, &sheet.linear(share)));
        assert!((15.0..25.0).contains(&paper.slope), "{hold:?}: the sheet slopes by {}°", paper.slope);
        assert!(paper.two_way < 0.1 * linear.two_way, "{hold:?}: {} sr against {} sr", paper.two_way, linear.two_way);
        assert!(stiffer.two_way < 0.6 * paper.two_way, "{hold:?}: {} sr against {} sr", stiffer.two_way, paper.two_way);
        assert!(
            (stiffer.moved / paper.moved - 1.0).abs() < 0.03,
            "{hold:?}: {} m against {} m",
            stiffer.moved,
            paper.moved
        );
    }
}

/// The held sheet by hold, mesh edge, stretch stiffness and load: the mesh
/// with exact angles beside the mesh with small angles.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_held_sheet_by_mesh_and_load() {
    let mut cases = Vec::new();
    for hold in Hold::BOTH {
        for (edge, stretch) in [(0.012, 1.0), (0.012, 4.0), (0.012, 0.25), (0.008, 1.0), (0.006, 1.0), (0.004, 1.0)] {
            cases.push((hold, edge, stretch));
        }
    }
    println!(
        "hold | edge mm | E·t × | points | share of the weight | moved mm | slope ° | two-way sr | linear: moved mm | slope ° | two-way sr | factors"
    );
    // A row is printed as soon as it is known: the finest meshes take minutes.
    on_many_cores(cases, |(hold, edge, stretch)| {
        let sheet = HeldSheet::new(hold, edge);
        let head = format!("{hold:?} | {:.0} | {stretch} | {}", edge * 1e3, sheet.mesh.rest().len());
        for (share, balance) in SHARES.iter().zip(sheet.reference(&SHARES, stretch)) {
            let linear = bend_of(&sheet.mesh, &sheet.linear(*share));
            match balance {
                Ok(balance) => {
                    let bend = bend_of(&sheet.mesh, balance.shape());
                    println!(
                        "{head} | {share} | {:.1} | {:.1} | {:.4} | {:.1} | {:.1} | {:.4} | {}",
                        bend.moved * 1e3,
                        bend.slope,
                        bend.two_way,
                        linear.moved * 1e3,
                        linear.slope,
                        linear.two_way,
                        balance.factors
                    );
                }
                Err(why) => println!("{head} | {share} | {why:?}"),
            }
        }
    });
}
