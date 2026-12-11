//! Part 3 of FX4: a chordwise correction of thin aerofoil theory per strip,
//! evaluated offline. The lattice sees no bending inside a strip's chord
//! (D60); this adds what 2D thin aerofoil theory says that bending does.

use super::coupling::{at_point, first_growth, jacobian, lattice_push, panels_under, with_strips};
use super::*;

/// Panels of the 2D lattice along a chord: the review of R11 found a tab of
/// 15 % of the chord within 1 % of thin aerofoil theory from 200 panels and
/// within 6 % from 20.
const CHORD_PANELS: usize = 60;

/// The 2D lumped-vortex lattice of a chord of unit length with
/// [`CHORD_PANELS`] panels (vortex at the quarter, control point at the
/// three quarters of each): the inverse of the downwash matrix, so that
/// `Γ_j = Σ_i inverse[j][i] · v_i` for the normal inflow `v_i` at the
/// control points, per unit chord.
fn chord_lattice() -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    use std::f64::consts::PI;
    let n = CHORD_PANELS;
    let h = 1.0 / n as f64;
    let vortex: Vec<f64> = (0..n).map(|j| (j as f64 + 0.25) * h).collect();
    let control: Vec<f64> = (0..n).map(|i| (i as f64 + 0.75) * h).collect();
    // Downwash at control point i of a unit vortex at j.
    let mut a = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            a[i * n + j] = 1.0 / (2.0 * PI * (control[i] - vortex[j]));
        }
    }
    (invert(a, n), vortex, control)
}

/// The inverse of a square matrix, row-major, column by column through the
/// factors of the lattice (D48).
fn invert(matrix: Vec<f64>, n: usize) -> Vec<f64> {
    let factors = crate::linalg::Factors::new(matrix, n);
    let mut inverse = vec![0.0; n * n];
    for i in 0..n {
        let mut column = vec![[0.0]; n];
        column[i] = [1.0];
        factors.solve(&mut column);
        column.iter().enumerate().for_each(|(j, x)| inverse[j * n + i] = x[0]);
    }
    inverse
}

/// Thin aerofoil theory (Glauert), a flap of `ratio` of the chord, hinged on
/// the chord line: the flap effectiveness `τ = ∂α_eff/∂δ` and the hinge
/// moment derivative `C_hδ` (on the flap chord, about the hinge, positive
/// trailing edge down), both from the 2D lattice.
fn flap_by_lattice(ratio: f64) -> (f64, f64) {
    use std::f64::consts::PI;
    let n = CHORD_PANELS;
    let (inverse, vortex, control) = chord_lattice();
    let hinge = 1.0 - ratio;
    // Trailing edge down by δ = 1: the surface falls behind the hinge, its
    // slope is −1 there, and the inflow it meets is +1 (per unit V).
    let inflow: Vec<f64> = control.iter().map(|&x| if x > hinge { 1.0 } else { 0.0 }).collect();
    let gamma: Vec<f64> = (0..n).map(|j| (0..n).map(|i| inverse[j * n + i] * inflow[i]).sum()).collect();
    // Per unit V, ρ and chord: lift `Σ Γ`; `c_l = 2 Σ Γ`, and a flat plate
    // gives `c_l = 2π α`.
    let lift: f64 = gamma.iter().sum();
    let tau = 2.0 * lift / (2.0 * PI);
    // Moment of the flap's load about the hinge, trailing edge down
    // positive: the load pushes up behind the hinge, so it is negative.
    let moment: f64 = gamma.iter().zip(&vortex).filter(|(_, x)| **x > hinge).map(|(g, x)| -g * (x - hinge)).sum();
    // `C_h = M / (q c_f²)` with `q = ρ V² / 2`: per unit ρ, V and chord.
    (tau, 2.0 * moment / (ratio * ratio))
}

/// Per strip of the forward lattice and per mode: the paper's displacement
/// along the strip's normal at the panel edges and vortex points of the 2D
/// lattice, less the motion of the strip itself (which excludes the pitch,
/// D60) if `less_strip`. Metres per metre of mode size.
fn chordwise_bending(flex: &FlexModel, mesh: &MeshModel, less_strip: bool) -> Vec<Vec<(Vec<f64>, Vec<f64>)>> {
    let lattice = &flex.structure().model().lattices()[0];
    let n = CHORD_PANELS;
    let (_, vortex, _) = chord_lattice();
    let edges: Vec<f64> = (0..=n).map(|j| j as f64 / n as f64).collect();
    lattice
        .strips
        .iter()
        .zip(&flex.air().footprints[0])
        .map(|(strip, footprint)| {
            let at = |xi: f64| strip.centre + strip.upstream * (strip.chord * (0.5 - xi));
            let across = |places: &[f64]| -> Vec<Vec<f64>> {
                let motions: Vec<(DVec3, Vec<ModeMotion>)> =
                    places.iter().map(|&xi| (at(xi), at_point(mesh, flex.modes(), at(xi), strip.normal))).collect();
                (0..flex.coordinates())
                    .map(|k| {
                        motions
                            .iter()
                            .map(|(p, m)| {
                                let strip_motion = if less_strip { footprint[k].at(*p) } else { DVec3::ZERO };
                                (m[k].at(*p) - strip_motion).dot(strip.normal)
                            })
                            .collect()
                    })
                    .collect()
            };
            let (at_edges, at_vortices) = (across(&edges), across(&vortex));
            at_edges.into_iter().zip(at_vortices).collect()
        })
        .collect()
}

/// The 2D air stiffness `∂Q_k/∂q_l` and damping `∂Q_k/∂q̇_l` of the
/// chordwise bending, summed over the strips of the forward lattice, in the
/// flow `flow`: the load of each strip's 2D lattice on its paper.
fn chordwise_air(flex: &FlexModel, bending: &[Vec<(Vec<f64>, Vec<f64>)>], flow: &Flow) -> (Vec<f64>, Vec<f64>) {
    let lattice = &flex.structure().model().lattices()[0];
    let (n, modes) = (CHORD_PANELS, flex.coordinates());
    let (inverse, _, _) = chord_lattice();
    let speed = flow.air.length();
    let (mut stiffness, mut damping) = (vec![0.0; modes * modes], vec![0.0; modes * modes]);
    for (strip, per_mode) in lattice.strips.iter().zip(bending) {
        let c = strip.chord;
        let h = c / n as f64;
        let scale = flow.density * strip.width * strip.share;
        // Per unit of mode size: the normal inflow at the control points
        // that a slope (`−z′ V`) and a rate (`−ż`) of the paper give.
        let slope = |edges: &[f64]| -> Vec<f64> { (0..n).map(|i| -(edges[i + 1] - edges[i]) / h).collect() };
        let at_control =
            |edges: &[f64]| -> Vec<f64> { (0..n).map(|i| -(0.25 * edges[i] + 0.75 * edges[i + 1])).collect() };
        // `Γ = c · inverse · inflow` for a chord of length `c` (the downwash
        // matrix scales with 1/c).
        let gamma = |inflow: &[f64]| -> Vec<f64> {
            (0..n).map(|j| c * (0..n).map(|i| inverse[j * n + i] * inflow[i]).sum::<f64>()).collect()
        };
        for l in 0..modes {
            let (by_size, by_rate) = (gamma(&slope(&per_mode[l].0)), gamma(&at_control(&per_mode[l].0)));
            for k in 0..modes {
                let on_k = |g: &[f64]| g.iter().zip(&per_mode[k].1).map(|(g, w)| g * w).sum::<f64>();
                // `Q_k = ρ V Σ Γ_j w_k(x_j)`, Γ per unit inflow: `V · slope` or `ż`.
                stiffness[k * modes + l] += scale * speed * speed * on_k(&by_size);
                damping[k * modes + l] += scale * speed * on_k(&by_rate);
            }
        }
    }
    (stiffness, damping)
}

/// Part 3 of FX4, offline: the hinge moment and flap effectiveness of thin
/// aerofoil theory from the 2D lattice, against the closed forms; then the
/// chordwise correction added to the air of the build (D60) for the held
/// dart: its diagonal at 10 m/s and the speed from which a mode grows.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn a_chordwise_correction_of_thin_aerofoil_theory() {
    use std::f64::consts::PI;
    for ratio in [0.15_f64, 0.25, 0.30] {
        let (tau, hinge) = flap_by_lattice(ratio);
        // Glauert: `cos θ_h = 2E − 1` for the hinge at `1 − E` of the chord.
        let theta = (2.0 * ratio - 1.0).acos();
        let tau_glauert = 1.0 - (theta - theta.sin()) / PI;
        println!(
            "flap of {ratio:.2} of the chord: τ {tau:.3} (Glauert {tau_glauert:.3}), C_hδ {hinge:+.3} on the flap chord"
        );
    }
    let (plane, flex) = dart();
    let (_, _, _, mesh) = preset_mesh("classic_dart", Layers::Loose);
    let params = AeroParams::default();
    let n = flex.coordinates();
    let zero = vec![0.0; n];
    let flow = held_at(&params, 10.0);
    let motions = with_strips(&flex);
    let stiffness = jacobian(n, 1e-5, |q| lattice_push(&flex, &motions, &flow, q, &zero));
    let damping = jacobian(n, 1e-3, |r| lattice_push(&flex, &motions, &flow, &zero, r));
    let bending = chordwise_bending(&flex, &mesh, true);
    let (k2, c2) = chordwise_air(&flex, &bending, &flow);
    let diagonal =
        |m: &[f64], digits: usize| -> Vec<String> { (0..n).map(|k| format!("{:+.*}", digits, m[k * n + k])).collect() };
    println!(
        "m ω² per mode, N/m: {:?}",
        flex.modes().iter().map(|m| format!("{:.2}", m.mass * m.stiffness)).collect::<Vec<_>>()
    );
    println!("D60 lattice: ∂Q/∂q {:?}, ∂Q/∂q̇ {:?}", diagonal(&stiffness, 3), diagonal(&damping, 5));
    println!("chordwise 2D: ∂Q/∂q {:?}, ∂Q/∂q̇ {:?}", diagonal(&k2, 3), diagonal(&c2, 5));
    let sum = |a: &[f64], b: &[f64]| -> Vec<f64> { a.iter().zip(b).map(|(x, y)| x + y).collect() };
    println!(
        "a mode of the held dart grows from: D60 {:?} m/s, with the chordwise correction {:?} m/s",
        first_growth(&flex, &stiffness, &damping),
        first_growth(&flex, &sum(&stiffness, &k2), &sum(&damping, &c2))
    );
    // The same without the pitch of each strip: the straight line that
    // fits the displacement along the chord taken out, camber only.
    let camber: Vec<Vec<(Vec<f64>, Vec<f64>)>> = bending
        .iter()
        .map(|per_mode| {
            per_mode
                .iter()
                .map(|(edges, vortices)| {
                    let m = edges.len() as f64;
                    let xs: Vec<f64> = (0..edges.len()).map(|j| j as f64 / (m - 1.0)).collect();
                    let (mx, my) = (xs.iter().sum::<f64>() / m, edges.iter().sum::<f64>() / m);
                    let slope = xs.iter().zip(edges).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>()
                        / xs.iter().map(|x| (x - mx).powi(2)).sum::<f64>();
                    let line = |x: f64| my + slope * (x - mx);
                    let (_, vortex, _) = chord_lattice();
                    (
                        edges.iter().zip(&xs).map(|(y, &x)| y - line(x)).collect(),
                        vortices.iter().zip(&vortex).map(|(y, &x)| y - line(x)).collect(),
                    )
                })
                .collect()
        })
        .collect();
    let (k3, c3) = chordwise_air(&flex, &camber, &flow);
    println!("camber only 2D: ∂Q/∂q {:?}, ∂Q/∂q̇ {:?}", diagonal(&k3, 3), diagonal(&c3, 5));
    println!("grows from, camber only: {:?} m/s", first_growth(&flex, &sum(&stiffness, &k3), &sum(&damping, &c3)));
    // Scaled by the ratio of a slender wing's lift slope to the 2D one,
    // `(π A / 2) / 2π = A / 4` (Jones), with the dart's aspect ratio.
    let model = flex.structure().model();
    let span = model.corners().iter().map(|c| c.z).fold(f64::NEG_INFINITY, f64::max)
        - model.corners().iter().map(|c| c.z).fold(f64::INFINITY, f64::min);
    let area: f64 = lattice_area(&flex);
    let ratio = span * span / area / 4.0;
    let scaled = |m: &[f64]| -> Vec<f64> { m.iter().map(|x| x * ratio).collect() };
    println!(
        "span {span:.3} m, lifting area {area:.4} m², aspect ratio {:.2}; scaled by {ratio:.2}: grows from {:?} m/s (with pitch), {:?} m/s (camber only)",
        span * span / area,
        first_growth(&flex, &sum(&stiffness, &scaled(&k2)), &sum(&damping, &scaled(&c2))),
        first_growth(&flex, &sum(&stiffness, &scaled(&k3)), &sum(&damping, &scaled(&c3)))
    );
    // The tab of the dart (part 1) turned about its fold line: its hinge
    // moment per radian from the chordwise correction, through the strips
    // that cross it.
    let lattice = &flex.structure().model().lattices()[0];
    let part = &flex.structure().parts()[1];
    let com = flex.structure().model().center_of_mass();
    let [a, b] = part.fold().map(|e| e - com);
    let axis = (b - a).normalize();
    let axis = if axis.cross(part.tip() - com - a).y > 0.0 { axis } else { -axis };
    let on_tab = |p: DVec3, normal: DVec3| panels_under(&plane, &flex, p, normal).contains(&part.panels()[0]);
    let (inverse, vortex, control) = chord_lattice();
    let (mut moment, mut tab_span, mut chords) = (0.0, 0.0, Vec::new());
    for strip in &lattice.strips {
        let at = |xi: f64| strip.centre + strip.upstream * (strip.chord * (0.5 - xi));
        if !on_tab(at(0.995), strip.normal) {
            continue;
        }
        // Tip up by a unit turn: the normal displacement of each place.
        let up = |xi: f64| if on_tab(at(xi), strip.normal) { axis.cross(at(xi) - a).dot(strip.normal) } else { 0.0 };
        let h = 1.0 / CHORD_PANELS as f64;
        let inflow: Vec<f64> =
            control.iter().map(|&x| -(up(x + 0.25 * h) - up(x - 0.75 * h)) / (strip.chord * h)).collect();
        let gamma: Vec<f64> = (0..CHORD_PANELS)
            .map(|j| strip.chord * (0..CHORD_PANELS).map(|i| inverse[j * CHORD_PANELS + i] * inflow[i]).sum::<f64>())
            .collect();
        let speed = flow.air.length();
        let work: f64 = gamma.iter().zip(&vortex).map(|(g, &x)| flow.density * speed * speed * g * up(x)).sum();
        moment += work * strip.width * strip.share;
        tab_span += strip.width;
        let flap = (0..200).filter(|&i| on_tab(at(i as f64 / 200.0), strip.normal)).count() as f64 / 200.0;
        chords.push((strip.chord, flap));
    }
    let q = 0.5 * flow.density * 100.0;
    println!("tab strips (chord m, flap share): {chords:.3?}");
    println!(
        "tab: ∂M/∂δ {moment:+.3e} N·m/rad (tip up) over {tab_span:.3} m of span; per metre {:+.3e}; q {q:.1} Pa",
        moment / tab_span.max(1e-9)
    );
}

/// The area of the strips of the forward lattice that carry vortices, m².
fn lattice_area(flex: &FlexModel) -> f64 {
    let lattice = &flex.structure().model().lattices()[0];
    lattice.strips.iter().filter(|s| s.attached.is_some()).map(|s| s.chord * s.width * s.share).sum()
}

/// The least-squares slope of `values` at `places`.
fn slope_of(places: &[f64], values: &[f64]) -> f64 {
    let m = places.len() as f64;
    let (mx, my) = (places.iter().sum::<f64>() / m, values.iter().sum::<f64>() / m);
    places.iter().zip(values).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>()
        / places.iter().map(|x| (x - mx).powi(2)).sum::<f64>()
}

/// Option (a) of review R11, offline: on the strips that a tab's crease
/// crosses, the tab's turn against the paper ahead of the crease meets the
/// 2D air of thin aerofoil theory (its hinge moment and, through `τ`, its
/// lift), and that load works on the whole motion of each mode. Every
/// other bending inside a chord stays invisible, as in D60.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_hinge_moment_and_lift_of_the_tabs_by_thin_aerofoil_theory() {
    let (plane, flex) = dart();
    let (_, _, _, mesh) = preset_mesh("classic_dart", Layers::Loose);
    let params = AeroParams::default();
    let n = flex.coordinates();
    let zero = vec![0.0; n];
    let flow = held_at(&params, 10.0);
    let motions = with_strips(&flex);
    let stiffness = jacobian(n, 1e-5, |q| lattice_push(&flex, &motions, &flow, q, &zero));
    let damping = jacobian(n, 1e-3, |r| lattice_push(&flex, &motions, &flow, &zero, r));
    let lattice = &flex.structure().model().lattices()[0];
    let tabs: Vec<usize> = [1, 3].map(|p| flex.structure().parts()[p].panels()[0]).to_vec();
    let relative = chordwise_bending(&flex, &mesh, true);
    let full = chordwise_bending(&flex, &mesh, false);
    let edges: Vec<f64> = (0..=CHORD_PANELS).map(|j| j as f64 / CHORD_PANELS as f64).collect();
    let q = 0.5 * flow.density * flow.air.length_squared();
    let (mut theory, mut crossed) = (0.0, 0);
    let tab_only: Vec<Vec<(Vec<f64>, Vec<f64>)>> = lattice
        .strips
        .iter()
        .zip(relative.iter().zip(&full))
        .map(|(strip, (relative, full))| {
            let at = |xi: f64| strip.centre + strip.upstream * (strip.chord * (0.5 - xi));
            let on_tab = |xi: f64| panels_under(&plane, &flex, at(xi), strip.normal).iter().any(|p| tabs.contains(p));
            // The crease: the first place from the leading edge on a tab,
            // if the tab reaches the trailing edge.
            let hinge = (on_tab(0.995)).then(|| (0..400).map(|i| i as f64 / 400.0).find(|&xi| on_tab(xi))).flatten();
            let modes = relative.iter().zip(full);
            match hinge.filter(|&h| h > 2.0 / CHORD_PANELS as f64 && h < 1.0 - 2.0 / CHORD_PANELS as f64) {
                None => modes.map(|(_, (_, at_vortices))| (vec![0.0; edges.len()], at_vortices.clone())).collect(),
                Some(h) => {
                    crossed += 1;
                    let ratio = 1.0 - h;
                    theory += q * (ratio * strip.chord).powi(2) * strip.width * strip.share * flap_by_lattice(ratio).1;
                    modes
                        .map(|((at_edges, _), (_, at_vortices))| {
                            let split = |ahead: bool| -> (Vec<f64>, Vec<f64>) {
                                edges
                                    .iter()
                                    .zip(at_edges)
                                    .filter(|(x, _)| (**x < h) == ahead)
                                    .map(|(x, y)| (*x, *y))
                                    .unzip()
                            };
                            let ((xa, ya), (xb, yb)) = (split(true), split(false));
                            let turn = slope_of(&xb, &yb) - slope_of(&xa, &ya);
                            (edges.iter().map(|&x| turn * (x - h).max(0.0)).collect(), at_vortices.clone())
                        })
                        .collect()
                }
            }
        })
        .collect();
    let (k, c) = chordwise_air(&flex, &tab_only, &flow);
    let diagonal =
        |m: &[f64], digits: usize| -> Vec<String> { (0..n).map(|i| format!("{:+.*}", digits, m[i * n + i])).collect() };
    let sum = |a: &[f64], b: &[f64]| -> Vec<f64> { a.iter().zip(b).map(|(x, y)| x + y).collect() };
    println!(
        "{crossed} strips cross a tab's crease; thin aerofoil theory strip by strip: hinge moment {theory:+.3e} N·m per radian of both tabs at 10 m/s"
    );
    println!("tabs by thin aerofoil theory: ∂Q/∂q {:?}, ∂Q/∂q̇ {:?}", diagonal(&k, 3), diagonal(&c, 5));
    println!(
        "a mode of the held dart grows from: D60 {:?} m/s, with the tabs {:?} m/s",
        first_growth(&flex, &stiffness, &damping),
        first_growth(&flex, &sum(&stiffness, &k), &sum(&damping, &c))
    );
}
