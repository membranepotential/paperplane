//! How the plane is thrown, and the state of the plane at the moment of
//! release.

use paper_geom::{Angle, DQuat, DVec3};

use crate::RigidState;

/// How the plane is thrown.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct ThrowParams {
    /// Speed at release in m/s.
    pub speed: f64,
    /// Horizontal direction of the throw: 0 along the hall (`+X`), positive
    /// toward the right (`+Z`). The velocity and the plane turn together.
    pub heading: Angle,
    /// Angle of the velocity above the horizon.
    pub elevation: Angle,
    /// Angle of the nose above the velocity: the angle of attack at release.
    pub pitch_offset: Angle,
    /// Roll to the right at release.
    pub bank: Angle,
    /// Angle of the nose to the right of the velocity at release.
    pub yaw_offset: Angle,
    /// Angular velocity at release, body frame, rad/s.
    pub spin: DVec3,
    /// Height of the centre of mass above the floor at release, in metres.
    pub release_height: f64,
}

impl Default for ThrowParams {
    /// A gentle, level throw at walking pace with a little angle of attack.
    fn default() -> Self {
        ThrowParams {
            speed: 5.0,
            heading: Angle::ZERO,
            elevation: Angle::ZERO,
            pitch_offset: Angle::from_degrees(5.0),
            bank: Angle::ZERO,
            yaw_offset: Angle::ZERO,
            spin: DVec3::ZERO,
            release_height: 1.8,
        }
    }
}

impl ThrowParams {
    /// The state at release. The velocity points `elevation` above the
    /// horizon in the vertical plane that `heading` turns away from `+X`
    /// toward `+Z`.
    ///
    /// The attitude is built in the wind frame, whose `x` axis points along
    /// the velocity and whose `y` axis points up in the vertical plane of
    /// the throw: the nose is pitched up by `pitch_offset`, then turned to
    /// the right about the wind frame's `y` axis by `yaw_offset`, and last
    /// the whole plane is rolled to the right about the velocity by `bank`.
    /// A roll about the velocity does not change how the air meets the
    /// plane, so in the body frame the angle of attack is `pitch_offset` and
    /// the air comes from the left at the angle `yaw_offset`, whatever the
    /// bank.
    ///
    /// The numbers are not checked here; [`Simulation::new`](crate::Simulation::new) does that.
    pub fn release(&self) -> RigidState {
        // A positive turn about `Y` takes `X` toward `-Z`.
        let wind_frame =
            DQuat::from_rotation_y(-self.heading.radians()) * DQuat::from_rotation_z(self.elevation.radians());
        let velocity = wind_frame * DVec3::X * self.speed;
        let orientation = wind_frame
            * DQuat::from_rotation_x(self.bank.radians())
            * DQuat::from_rotation_y(-self.yaw_offset.radians())
            * DQuat::from_rotation_z(self.pitch_offset.radians());
        RigidState {
            position: DVec3::new(0.0, self.release_height, 0.0),
            velocity,
            orientation,
            angular_velocity: self.spin,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_sets_angle_of_attack_and_sideslip_whatever_the_bank() {
        let offsets = |bank: f64| ThrowParams {
            speed: 10.0,
            elevation: Angle::from_degrees(20.0),
            pitch_offset: Angle::from_degrees(5.0),
            bank: Angle::from_degrees(bank),
            yaw_offset: Angle::from_degrees(10.0),
            ..ThrowParams::default()
        };
        for bank in [0.0, 30.0, -75.0, 180.0] {
            let state = offsets(bank).release();
            assert!((state.velocity.angle_between(DVec3::X) - 20f64.to_radians()).abs() < 1e-12);
            assert_eq!(state.position, DVec3::new(0.0, 1.8, 0.0));
            // The velocity of the plane through the air, body frame.
            let v = state.orientation.inverse() * state.velocity;
            // Angle of attack: the plane moves toward its own underside.
            let angle_of_attack = (-v.y).atan2(v.x);
            // Sideslip: positive if the plane moves toward its right wing.
            // With the nose to the right of the velocity it moves to its left.
            let sideslip = (v.z / v.length()).asin();
            assert!((angle_of_attack - 5f64.to_radians()).abs() < 1e-12, "bank {bank}: {angle_of_attack}");
            assert!((sideslip + 10f64.to_radians()).abs() < 1e-12, "bank {bank}: {sideslip}");
        }
    }

    #[test]
    fn bank_rolls_the_plane_to_the_right_about_the_velocity() {
        let banked = |bank: f64| ThrowParams {
            elevation: Angle::from_degrees(20.0),
            pitch_offset: Angle::ZERO,
            bank: Angle::from_degrees(bank),
            ..ThrowParams::default()
        };
        let state = banked(30.0).release();
        let right_wing = state.orientation * DVec3::Z;
        let velocity = state.velocity.normalize();
        // The wing stays square to the velocity and turns away from the
        // horizontal by the bank angle, the right tip down.
        assert!(right_wing.dot(velocity).abs() < 1e-12);
        assert!((right_wing.angle_between(DVec3::Z) - 30f64.to_radians()).abs() < 1e-12);
        assert!(right_wing.y < 0.0);
        let level = banked(0.0).release();
        assert!((level.orientation * DVec3::Z).distance(DVec3::Z) < 1e-12);
    }
}
