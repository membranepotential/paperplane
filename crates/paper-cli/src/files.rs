//! The files the tool writes: the trajectory as CSV (`--csv`) and the
//! handling values with the flight report as JSON (`--report`). An existing
//! file is overwritten.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use paper_flight::{BalanceVerdict, FlightReport, Handling, SpeedRange, ThrowParams, Trajectory, YawStability};
use serde::Serialize;

use crate::flight::Flight;

/// One row per sample: time, position and velocity in the world frame,
/// orientation as a quaternion, angular velocity in the body frame.
pub fn write_csv(path: &Path, trajectory: &Trajectory) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    writeln!(out, "t,x,y,z,vx,vy,vz,qw,qx,qy,qz,wx,wy,wz")?;
    for (i, s) in trajectory.samples.iter().enumerate() {
        let (p, v, q, w) = (s.position, s.velocity, s.orientation, s.angular_velocity);
        writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            i as f64 * trajectory.sample_interval,
            p.x,
            p.y,
            p.z,
            v.x,
            v.y,
            v.z,
            q.w,
            q.x,
            q.y,
            q.z,
            w.x,
            w.y,
            w.z
        )?;
    }
    out.flush()
}

/// Writes the JSON file of `--report` for the plane named `plane`.
pub fn write_report(path: &Path, plane: String, throw: ThrowParams, flight: &Flight) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    serde_json::to_writer_pretty(&mut out, &Document::new(plane, throw, &flight.handling, &flight.report))?;
    writeln!(out)?;
    out.flush()
}

/// What `--report` writes. Lengths are in metres, speeds in m/s, times in
/// seconds, angles in degrees; positions along the plane are `x` in the plane
/// frame of the geometry.
#[derive(Debug, Serialize)]
struct Document<'a> {
    plane: String,
    throw: ThrowParams,
    handling: &'a Handling,
    /// The values that `Handling` derives, for a reader without the library.
    derived: Derived,
    report: &'a FlightReport,
}

#[derive(Debug, Serialize)]
struct Derived {
    balance: BalanceVerdict,
    static_margin: Option<f64>,
    lift_in_use: Option<f64>,
    throw_speeds: Option<SpeedRange>,
    yaw: YawStability,
    lopsided: bool,
}

impl<'a> Document<'a> {
    fn new(plane: String, throw: ThrowParams, handling: &'a Handling, report: &'a FlightReport) -> Self {
        let derived = Derived {
            balance: handling.balance.verdict(),
            static_margin: handling.balance.static_margin(),
            lift_in_use: handling.lift_in_use(),
            throw_speeds: handling.throw_speeds(),
            yaw: handling.yaw_stability(),
            lopsided: handling.lopsided(),
        };
        Document { plane, throw, handling, derived, report }
    }
}
