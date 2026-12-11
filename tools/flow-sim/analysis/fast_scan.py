"""The fast model's falling plate without ends over a range of the inertia I*.

    uv run fast_scan.py [--model force|today] [--theta0 11.5] [--chord 0.21] [--tend 200]

Prints for each I*: the class, the mean velocities in ut, the descent angle below the horizon
and the turning rate times chord over speed. The plate is thin (I = m L^2 / 12), aspect ratio 20.
"""
from __future__ import annotations

import argparse
import math
import types

import numpy as np

import fast_model as fm
from analyse import Series, means


def fly(istar: float, a) -> str:
    mstar = istar * 12 * math.pi / 32
    args = types.SimpleNamespace(chord=a.chord, aspect=a.aspect, mstar=mstar, istar_m=1 / 12, displaced=0.0, Re=a.Re)
    plate, ut, weight = fm.plate_of(args)
    c = plate.chord
    fl = fm.pm.fly(plate, fm.model_of(a.model), speed=0.0, pitch_deg=a.theta0, elevation_deg=0.0, height=1e9,
                   tmax=a.tend * c / ut, dt=2.5e-4 * math.sqrt(a.chord / 0.05), keep=4)
    s = np.array([row[:6] for row in fl.s]); t = np.array(fl.t)
    cs, sn = np.cos(s[:, 2]), np.sin(s[:, 2])
    VX, VY = s[:, 3] * cs - s[:, 4] * sn, s[:, 3] * sn + s[:, 4] * cs
    rows = fm.series(t, s[:, 0], s[:, 1] - 1e9, s[:, 2], VX, VY, s[:, 5], plate, ut, weight, fm.pm.G)
    r = means(Series(*(rows[:, i] for i in range(10))), a.skip)
    return (f"I* {istar:.2f} (m* {mstar:.3f}): {r.kind:8s} {r.turns:+6.1f} turns, {r.reversals:3d} reversals; "
            f"vx {r.vx:+.2f} (|vx| {r.abs_vx:.2f}), vy {r.vy:+.2f}, |omega| {r.abs_omega:.2f}; "
            f"descent {r.descent_angle:5.1f} deg, omega*chord/speed {r.spin_ratio:.2f}")


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--model", choices=("force", "today"), default="force")
    p.add_argument("--theta0", type=float, default=11.5)
    p.add_argument("--chord", type=float, default=0.21)
    p.add_argument("--aspect", type=float, default=20.0)
    p.add_argument("--Re", type=float, default=0.0)
    p.add_argument("--tend", type=float, default=200.0)
    p.add_argument("--skip", type=float, default=60.0)
    p.add_argument("--istar", default="0.12,0.16,0.19,0.22,0.264,0.29,0.30,0.33,0.39,0.48,0.7,1.0")
    a = p.parse_args()
    for v in a.istar.split(","):
        print(fly(float(v), a), flush=True)


if __name__ == "__main__":
    main()
