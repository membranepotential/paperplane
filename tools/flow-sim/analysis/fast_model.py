"""The fast flight model on the same plate as a flow simulation, in the same units and file format.

    uv run fast_model.py fly  -o out.csv [--model force|today] [plate and release, see --help]
    uv run fast_model.py cli  -o out.csv --program plate.ron [--force] -- <paper-cli arguments>
    uv run fast_model.py loads <flow run.csv> -o loads.csv [--model force|today] [--t0 T --t1 T]

`fly`: the planar copy of the flight model (library/scripts/next-model/r15/planar_r15.py), a plate
of aspect ratio `--aspect` (20 stands for "no ends"). `cli`: the real model through paper-cli
(a flight in the vertical plane). Both write the columns of run.jl: chords, `ut`, the fluid's
force over the weight, so analyse.py and plot.py read them.

`loads`: the fast model's force and moment for the motion that the flow simulation computed
(its velocities and accelerations at each instant), beside the simulation's own, in body axes:
along the chord, normal to it, and the moment, over weight and weight times chord.
"""
from __future__ import annotations

import argparse
import math
import os
import subprocess
import sys
import tempfile

import numpy as np

sys.dont_write_bytecode = True
PLANAR = os.environ.get("PLANAR_R15", "/home/felix/Documents/paperplane/library/scripts/next-model/r15")
CLI = os.environ.get("PAPER_CLI", "/home/felix/Documents/paperplane/target/slot-2/release/paper-cli")
sys.path.insert(0, PLANAR)
import planar_r15 as pm  # noqa: E402

from analyse import load  # noqa: E402

HEADER = "t,x,y,theta,vx,vy,omega,fx,fy,mom"
G0 = 9.80665


def model_of(name: str) -> pm.Ours:
    return pm.Ours(kirchhoff_force=1.0) if name == "force" else pm.Ours()


def plate_of(a) -> tuple[pm.Plate, float, float]:
    """The plate in SI units for the dimensionless numbers of a flow run; returns (plate, ut, weight)."""
    c = a.chord
    span = a.aspect * c
    m = a.mstar * pm.RHO * c * c * span
    plate = pm.Plate(c, span, m, a.istar_m * m * c * c, 0.0)
    pm.G = G0 * (1 - a.displaced)                 # the weight less the buoyancy; the inertia keeps the full mass
    ut = math.sqrt(2 * a.mstar * c * pm.G)
    if a.Re:
        pm.NU = ut * c / a.Re
    return plate, ut, m * pm.G


def write(path: str, rows: np.ndarray, note: str) -> None:
    np.savetxt(path, rows, delimiter=",", fmt="%.6f", header=f" {note}\n \n{HEADER}", comments="#")
    # analyse.load skips three lines: two comments and the column names
    with open(path) as f:
        text = f.read().replace("#" + HEADER, HEADER, 1)
    with open(path, "w") as f:
        f.write(text)


def series(t, X, Y, th, VX, VY, w, plate: pm.Plate, ut: float, weight: float, g: float) -> np.ndarray:
    """Dimensionless rows; the fluid's force from the motion: m (dV/dt - g), I dw/dt."""
    c = plate.chord
    ax, ay, aw = np.gradient(VX, t), np.gradient(VY, t), np.gradient(w, t)
    fx, fy, mo = plate.mass * ax, plate.mass * (ay + g), plate.inertia * aw
    return np.column_stack([t * ut / c, X / c, Y / c, th, VX / ut, VY / ut, w * c / ut, fx / weight, fy / weight, mo / (weight * c)])


def cmd_fly(a) -> None:
    plate, ut, weight = plate_of(a)
    c = plate.chord
    height = a.drop * c if math.isfinite(a.drop) else 1e9
    fl = pm.fly(plate, model_of(a.model), speed=a.speed0 * ut, pitch_deg=a.theta0 - a.path0, elevation_deg=a.path0,
                height=height, tmax=a.tend * c / ut, dt=a.dt, spin=a.spin0 * ut / c, keep=4)
    s = np.array([row[:6] for row in fl.s]); t = np.array(fl.t)
    cs, sn = np.cos(s[:, 2]), np.sin(s[:, 2])
    VX, VY = s[:, 3] * cs - s[:, 4] * sn, s[:, 3] * sn + s[:, 4] * cs
    rows = series(t, s[:, 0], s[:, 1] - height, s[:, 2], VX, VY, s[:, 5], plate, ut, weight, pm.G)
    write(a.o, rows, f"planar copy, model {a.model}, chord {c} m, aspect {a.aspect}, ut {ut:.4f} m/s, I* {plate.istar:.3f}, "
          f"ends at t = {t[-1]:.3f} s, x = {s[-1, 0]:.3f} m")
    print(f"{a.o}: {fl.mode()}, {t[-1]:.2f} s, x = {s[-1, 0]:+.2f} m, ut = {ut:.4f} m/s, I* = {plate.istar:.3f}")


def cmd_cli(a) -> None:
    """paper-cli with a fold program; the plate's numbers come from the program (80 g/m^2 assumed for ut)."""
    env = {k: v for k, v in os.environ.items() if not k.startswith("PAPER_EXP_")}
    env["PAPER_EXP_OPEN_HALL"] = "1"
    if a.force:
        env["PAPER_EXP_FORCE"] = "1"
    with tempfile.TemporaryDirectory() as tmp:
        csv = os.path.join(tmp, "f.csv")
        done = subprocess.run([CLI, "--program", a.program, *a.rest, "--stiff", "--csv", csv], capture_output=True, text=True, env=env)
        print((done.stdout + done.stderr).strip())
        d = np.loadtxt(csv, delimiter=",", skiprows=1)
    t, pos, vel, om = d[:, 0], d[:, 1:4], d[:, 4:7], d[:, 11:14]
    sigma = a.gsm * 1e-3
    c = a.chord
    ut = math.sqrt(2 * sigma * G0 / pm.RHO)
    theta0 = math.radians(a.theta0)
    th = theta0 + np.concatenate([[0.0], np.cumsum(0.5 * (om[1:, 2] + om[:-1, 2]) * np.diff(t))])
    plate = pm.Plate(c, 1.0, sigma * c, sigma * c ** 3 / 12, 0.0)          # per metre of span
    rows = series(t, pos[:, 0] - pos[0, 0], pos[:, 1] - pos[0, 1], th, vel[:, 0], vel[:, 1], om[:, 2], plate, ut, plate.mass * G0, G0)
    write(a.o, rows, f"paper-cli {'with the force of D103' if a.force else 'as on main'}, {os.path.basename(a.program)}, {' '.join(a.rest)}; "
          f"ends at t = {t[-1]:.3f} s, x = {pos[-1, 0] - pos[0, 0]:.3f} m; sideways {pos[-1, 2] - pos[0, 2]:+.3f} m")


def cmd_loads(a) -> None:
    plate, ut, weight = plate_of(a)
    c = plate.chord
    s = load(a.csv)
    m = (s.t >= a.t0) & (s.t <= a.t1)
    t = s.t[m] * c / ut
    th, w = s.theta[m], s.omega[m] * ut / c
    VX, VY = s.vx[m] * ut, s.vy[m] * ut
    cs, sn = np.cos(th), np.sin(th)
    vxb, vyb = VX * cs + VY * sn, -VX * sn + VY * cs
    k = max(1, a.smooth)
    box = np.ones(k) / k
    sm = lambda v: np.convolve(v, box, mode="same")
    dvy, dw = np.gradient(sm(vyb), t), np.gradient(sm(w), t)
    model = model_of(a.model)
    ma, ia = pm.masses(plate, model)
    out = []
    for i in range(len(t)):
        fx, fy, tau = pm.ours_loads(plate, model, vxb[i], vyb[i], w[i])
        fx += model.kirchhoff_force * ma * w[i] * vyb[i]
        fy_added, tau_added = -ma * dvy[i], -ia * dw[i]
        # the simulation's force, turned into body axes
        sfx = (s.fx[m][i] * cs[i] + s.fy[m][i] * sn[i])
        sfy = (-s.fx[m][i] * sn[i] + s.fy[m][i] * cs[i])
        # Thin-plate theory for attached flow (Theodorsen), per span, with the share `lag` of the
        # circulation: the lift at the quarter chord from the flow through the three-quarter point,
        # and the couple that resists turning, which does not depend on the circulation.
        lead = math.copysign(1.0, vxb[i])
        thr = -(vyb[i] - w[i] * lead * c / 4)
        lift = math.pi * pm.RHO * c * abs(vxb[i]) * thr * plate.span
        couple = -math.pi / 16 * pm.RHO * abs(vxb[i]) * c ** 3 * w[i] * plate.span
        thin = [(k * lift + fy_added) / weight for k in (1.0, a.lag)] + \
               [(k * lift * lead * c / 4 + couple + tau_added) / (weight * c) for k in (1.0, a.lag)]
        out.append([s.t[m][i], math.degrees(math.atan2(-vyb[i], abs(vxb[i]))), math.hypot(vxb[i], vyb[i]) / ut, s.omega[m][i],
                    sfx, fx / weight, sfy, (fy + fy_added) / weight, fy_added / weight,
                    s.mom[m][i], (tau + tau_added) / (weight * c), tau_added / (weight * c), *thin])
    cols = ("t,angle_of_attack_deg,speed,omega,sim_fx,fast_fx,sim_fn,fast_fn,fast_fn_added,sim_mom,fast_mom,fast_mom_added,"
            "thin_fn,thin_fn_lag,thin_mom,thin_mom_lag")
    o = np.array(out)[2 * k:len(out) - 2 * k]          # the derivatives are wrong at the ends of the window
    np.savetxt(a.o, o, delimiter=",", fmt="%.5f", header=cols, comments="")
    print(f"{a.o}: rms over t = {o[0, 0]:.1f} to {o[-1, 0]:.1f}: normal force sim {np.sqrt(np.mean(o[:, 6] ** 2)):.3f} fast {np.sqrt(np.mean(o[:, 7] ** 2)):.3f}, "
          f"difference {np.sqrt(np.mean((o[:, 6] - o[:, 7]) ** 2)):.3f}; chord force sim {np.sqrt(np.mean(o[:, 4] ** 2)):.3f} fast {np.sqrt(np.mean(o[:, 5] ** 2)):.3f}, "
          f"difference {np.sqrt(np.mean((o[:, 4] - o[:, 5]) ** 2)):.3f}; moment sim {np.sqrt(np.mean(o[:, 9] ** 2)):.4f} fast {np.sqrt(np.mean(o[:, 10] ** 2)):.4f}, "
          f"difference {np.sqrt(np.mean((o[:, 9] - o[:, 10]) ** 2)):.4f}")


def add_plate(p) -> None:
    p.add_argument("--chord", type=float, default=0.21, help="m")
    p.add_argument("--aspect", type=float, default=20.0)
    p.add_argument("--mstar", type=float, default=0.08 / (1.225 * 0.21), help="mass per span over rho chord^2")
    p.add_argument("--istar-m", dest="istar_m", type=float, default=1 / 12, help="inertia over mass chord^2")
    p.add_argument("--displaced", type=float, default=0.0, help="displaced fluid mass over the mass")
    p.add_argument("--Re", type=float, default=0.0, help="ut chord / nu; 0 keeps air")
    p.add_argument("--model", choices=("force", "today"), default="force")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    f = sub.add_parser("fly"); add_plate(f); f.add_argument("-o", required=True)
    f.add_argument("--theta0", type=float, default=0.0); f.add_argument("--speed0", type=float, default=0.0, help="in ut")
    f.add_argument("--path0", type=float, default=0.0); f.add_argument("--spin0", type=float, default=0.0)
    f.add_argument("--tend", type=float, default=40.0); f.add_argument("--drop", type=float, default=math.inf)
    f.add_argument("--dt", type=float, default=2.5e-4)
    c = sub.add_parser("cli"); c.add_argument("-o", required=True); c.add_argument("--program", required=True)
    c.add_argument("--force", action="store_true"); c.add_argument("--chord", type=float, default=0.21)
    c.add_argument("--gsm", type=float, default=80.0); c.add_argument("--theta0", type=float, default=0.0)
    c.add_argument("rest", nargs=argparse.REMAINDER)
    l = sub.add_parser("loads"); add_plate(l); l.add_argument("csv"); l.add_argument("-o", required=True)
    l.add_argument("--t0", type=float, default=0.0); l.add_argument("--t1", type=float, default=math.inf)
    l.add_argument("--smooth", type=int, default=9)
    l.add_argument("--lag", type=float, default=0.73, help="share of the circulation in the thin-plate columns")
    a = p.parse_args()
    if a.cmd == "cli" and a.rest and a.rest[0] == "--":
        a.rest = a.rest[1:]
    {"fly": cmd_fly, "cli": cmd_cli, "loads": cmd_loads}[a.cmd](a)


if __name__ == "__main__":
    main()
