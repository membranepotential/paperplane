//! The wing turn of the held dart by the crease stiffness and by the
//! number of modes, the balance at the release of every preset throw, and
//! the first moments of a hard throw (FX3, D61).

use super::*;

/// The crease stiffness of the literature (FX3): the wing turn of the held
/// dart in balance with all modes, with `κ` of the build (0.015 N), the
/// best value of the sources for 80 g/m² (0.025 N) and their upper end
/// (0.045 N); and the first mode's air mass as a share of its own mass.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_wing_turn_by_the_crease_stiffness() {
    let params = AeroParams::default();
    for crease in [0.015, 0.025, 0.045] {
        let (_, flex) = dart_of(StiffnessParams { crease_stiffness: crease, ..StiffnessParams::default() });
        let first = &flex.modes()[0];
        let share = flex.air_mass()[0] * 1.225 / first.mass;
        let turns: Vec<String> = [6.95, 10.0, 15.0, 20.0, 30.0]
            .into_iter()
            .map(|speed| {
                balance(&flex, &held_at(&params, speed))
                    .map_or("none".into(), |q| format!("{:.1}°", wing_turn(&flex, &q)))
            })
            .collect();
        println!(
            "κ {crease} N: first mode {:.1} Hz, in air {:.1} Hz (air mass {:.0} %); wing turn at 6.95, 10, 15, 20, 30 m/s {turns:?}",
            first.stiffness.sqrt() / std::f64::consts::TAU,
            (first.stiffness / (1.0 + share)).sqrt() / std::f64::consts::TAU,
            share * 100.0
        );
    }
}

/// D61: in how many throws of the presets the release finds no balance and
/// starts in the stiff shape. The throws of `table_of_the_presets` in
/// `tests/flex_flight.rs` and 25 and 30 m/s, loose layers.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_balance_at_release_of_every_preset_throw() {
    let (env, params) = (Environment::default(), AeroParams::default());
    let mut failed = Vec::new();
    let mut count = 0;
    for name in crate::flex::checks::PRESETS {
        let plane = preset(name);
        let flex = Arc::new(flex_of(&plane, StiffnessParams::default(), Layers::Loose));
        for speed in [5.0, 10.0, 15.0, 20.0, 25.0, 30.0] {
            for sloppy in [0.0, 3.0] {
                let throw = ThrowParams {
                    speed,
                    elevation: Angle::from_degrees(10.0),
                    yaw_offset: Angle::from_degrees(sloppy),
                    bank: Angle::from_degrees(sloppy),
                    ..ThrowParams::default()
                };
                let simulation = Simulation::flexible(flex.clone(), throw, env, params).unwrap();
                count += 1;
                if simulation.release_shape() == Some(crate::flex::ReleaseShape::Unsettled) {
                    failed.push(format!("{name} {speed} m/s {sloppy}°"));
                }
            }
        }
    }
    println!("no balance at the release in {} of {count} throws: {failed:?}", failed.len());
}

/// Tasks 1 and 3 of FX3: the wing turn of the held dart, linear and in
/// balance with the air, with 1, 2, 4 and 8 modes, against the full mesh
/// (linear, loads spread as step 1 spreads them) and step 1.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_wing_turn_of_the_held_dart_by_the_number_of_modes() {
    let (plane, all) = dart();
    let params = AeroParams::default();
    let model = all.structure().model().clone();
    let weight = model.mass() * GRAVITY;
    let (_, _, structure, mesh) = preset_mesh("classic_dart", Layers::Loose);
    let rest = mesh.rest();
    let flexibility = Flexibility::free(&mesh.stiffness, &mesh.masses(), &rest).unwrap();
    let regions = mesh.part_regions(&structure);
    for speed in [6.95, 10.0, 15.0, 20.0, 30.0] {
        let flow = held_at(&params, speed);
        let throw = ThrowParams {
            speed,
            elevation: Angle::ZERO,
            pitch_offset: Angle::from_degrees(5.0),
            ..ThrowParams::default()
        };
        let loads = Simulation::new(model.clone(), throw, Environment::default(), params).unwrap().surface_loads();
        let full = flexibility.deflection(&spread(&plane, &model, &mesh, &loads));
        let mesh_turn = wings(all.structure())
            .iter()
            .map(|&w| regions[w].turn(&rest, &full).length().to_degrees())
            .fold(0.0, f64::max);
        let step_1 = structure.bending(&loads).ok().and_then(|b| match b.parts[wings(all.structure())[0]] {
            MemberState::Holds(bend) => Some(bend.angle().degrees()),
            _ => None,
        });
        let at_rest = load_at(&all, &flow, &[0.0; crate::flex::MAX_SHAPE_COORDINATES]).force.length() / weight;
        println!("{speed} m/s, load {at_rest:.2}: full mesh {mesh_turn:.1}°, step 1 {step_1:?}°");
        for count in [1, 2, 4, 8] {
            let flex = all.first_modes(count);
            let work = load_at(&flex, &flow, &vec![0.0; count]).work;
            let linear: Vec<f64> =
                (0..count).map(|k| work[k] / (flex.modes()[k].mass * flex.modes()[k].stiffness)).collect();
            let balanced = balance(&flex, &flow)
                .map(|q| (wing_turn(&flex, &q), load_at(&flex, &flow, &q).force.length() / weight));
            println!(
                "  {count} modes: linear {:.1}°, in balance {balanced:.2?} (turn °, load)",
                wing_turn(&flex, &linear)
            );
        }
    }
}

/// Task 5 of FX3: the first 0.4 s of the hard throw at 20 m/s, stiff, with
/// the first mode and with all modes: angle of attack, load, wing turn.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_first_moments_of_a_hard_throw() {
    let (_, all) = dart();
    let all = Arc::new(all);
    let one = Arc::new(all.first_modes(1));
    let model = all.structure().model().clone();
    let weight = model.mass() * GRAVITY;
    let throw = ThrowParams {
        speed: 20.0,
        elevation: Angle::from_degrees(10.0),
        pitch_offset: Angle::from_degrees(5.0),
        release_height: 1.8,
        ..ThrowParams::default()
    };
    let (env, params) = (Environment::default(), AeroParams::default());
    let runs = [
        ("stiff", Simulation::new(model, throw, env, params).unwrap(), None),
        ("1 mode", Simulation::flexible(one.clone(), throw, env, params).unwrap(), Some(one)),
        ("8 modes", Simulation::flexible(all.clone(), throw, env, params).unwrap(), Some(all)),
    ];
    for (name, mut simulation, flex) in runs {
        println!("-- {name}");
        for step in 0..=800 {
            if step % 10 == 0 {
                let state = simulation.state();
                let air = state.orientation.normalize().inverse() * -state.velocity;
                let force: DVec3 = simulation.surface_loads().iter().map(|l| l.force).sum();
                let wing = flex.as_ref().zip(simulation.shape()).map_or(0.0, |(f, s)| wing_turn(f, s.sizes()));
                println!(
                    "t {:.3} alpha {:+.1}° load {:.2} wing {wing:.1}°",
                    simulation.time(),
                    air.y.atan2(-air.x).to_degrees(),
                    force.length() / weight
                );
            }
            if simulation.advance().is_some() {
                break;
            }
        }
    }
}
