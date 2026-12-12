"""Mean values of a falling section's time series (the CSV that run.jl writes).

    uv run analyse.py <run.csv> [...] [--skip T] [--ut 16.44 --chord 0.648] [--until T]

Speeds are in `ut`, lengths in chords, times in chords per `ut`. With --ut (any unit of speed)
and --chord (the matching unit of length) the means are also printed in those units.

Tumbling: the means run over a whole number of half turns. Fluttering: over a whole number
of swings (between reversals of the horizontal velocity).
"""
from __future__ import annotations

import argparse
import math
from dataclasses import dataclass

import numpy as np


@dataclass(frozen=True)
class Series:
    t: np.ndarray
    x: np.ndarray
    y: np.ndarray
    theta: np.ndarray
    vx: np.ndarray
    vy: np.ndarray
    omega: np.ndarray
    fx: np.ndarray
    fy: np.ndarray
    mom: np.ndarray


def load(path: str) -> Series:
    d = np.genfromtxt(path, delimiter=",", comments="#", skip_header=3)
    d = d[np.isfinite(d).all(axis=1)]
    return Series(*(d[:, i] for i in range(10)))


@dataclass(frozen=True)
class Means:
    kind: str            # "tumble", "flutter" or "mixed"
    turns: float         # net turns in the window
    reversals: int       # reversals of the horizontal velocity in the window
    t0: float
    t1: float
    vx: float            # mean horizontal velocity (signed)
    vy: float
    abs_vx: float
    omega: float         # mean turning rate (signed)
    abs_omega: float
    period: float        # of one swing (flutter) or one full turn (tumble)

    @property
    def descent_angle(self) -> float:
        """Below the horizon, degrees, of the mean path."""
        return math.degrees(math.atan2(-self.vy, abs(self.vx)))

    @property
    def spin_ratio(self) -> float:
        """Mean turning rate times chord over the speed of the mean path."""
        return abs(self.omega) / math.hypot(self.vx, self.vy)


def crossings(t: np.ndarray, v: np.ndarray) -> np.ndarray:
    """Times at which v changes sign (linear interpolation)."""
    i = np.nonzero(np.sign(v[:-1]) * np.sign(v[1:]) < 0)[0]
    return t[i] - v[i] * (t[i + 1] - t[i]) / (v[i + 1] - v[i])


def window_mean(s: Series, a: float, b: float, v: np.ndarray) -> float:
    m = (s.t >= a) & (s.t <= b)
    return float(np.trapezoid(v[m], s.t[m]) / (s.t[m][-1] - s.t[m][0]))


def means(s: Series, skip: float, until: float = math.inf) -> Means:
    m = (s.t >= skip) & (s.t <= until)
    t, th = s.t[m], s.theta[m]
    turns = (th[-1] - th[0]) / (2 * math.pi)
    rev = crossings(t, s.vx[m])
    # half turns: the chord passes the horizontal (theta = k pi)
    half = crossings(t, np.sin(th))
    span = t[-1] - t[0]
    if abs(turns) >= 1.5 and len(half) >= 3 and len(rev) <= max(2, 0.2 * len(half)):
        kind, marks = "tumble", half[(len(half) - 1) % 2:]          # whole turns
        period = 2 * (half[-1] - half[0]) / (len(half) - 1)
    elif abs(turns) < 0.75 and len(rev) >= 3:
        kind, marks = "flutter", rev[(len(rev) - 1) % 2:]           # whole swings
        period = 2 * (rev[-1] - rev[0]) / (len(rev) - 1)
    else:
        kind, marks, period = "mixed", np.array([t[0], t[-1]]), float("nan")
    a, b = float(marks[0]), float(marks[-1])
    return Means(kind, turns, len(rev), a, b,
                 window_mean(s, a, b, s.vx), window_mean(s, a, b, s.vy), window_mean(s, a, b, np.abs(s.vx)),
                 window_mean(s, a, b, s.omega), window_mean(s, a, b, np.abs(s.omega)), period)


def row(name: str, r: Means, ut: float | None, chord: float | None) -> str:
    out = (f"{name}: {r.kind}, {r.turns:+.1f} turns, {r.reversals} reversals in t = {r.t0:.1f} to {r.t1:.1f}; "
           f"vx {r.vx:+.3f} (|vx| {r.abs_vx:.3f}), vy {r.vy:+.3f}, omega {r.omega:+.3f} (|omega| {r.abs_omega:.3f}); "
           f"descent {r.descent_angle:.1f} deg, omega*chord/speed {r.spin_ratio:.3f}, period {r.period:.2f}")
    if ut and chord:
        w = ut / chord
        out += (f"\n    in the given units: vx {r.vx * ut:+.2f} (|vx| {r.abs_vx * ut:.2f}), vy {r.vy * ut:+.2f}, "
                f"omega {r.omega * w:+.2f} (|omega| {r.abs_omega * w:.2f}) rad per time, "
                f"swing or turn frequency {2 * math.pi / r.period * w:.2f} rad per time")
    return out


def flight(name: str, s: Series, ut: float | None, chord: float | None) -> str:
    """One flight to the ground: where and when it ends, and how far the section turned."""
    th = s.theta - s.theta[0]
    scale_x, scale_t, ux, ut_name = (chord, chord / ut, "m", "s") if ut and chord else (1.0, 1.0, "chords", "chords per ut")
    return (f"{name}: ends after {s.t[-1] * scale_t:.2f} {ut_name} at x {s.x[-1] * scale_x:+.2f} {ux}, "
            f"y {s.y[-1] * scale_x:+.2f} {ux} (highest {s.y.max() * scale_x:+.2f}); "
            f"turned {math.degrees(th[-1]):+.0f} deg in the end, between {math.degrees(th.min()):+.0f} and {math.degrees(th.max()):+.0f} deg; "
            f"{len(crossings(s.t, s.vx))} reversals; fastest fall {-s.vy.min():.2f} ut")


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("csv", nargs="+")
    p.add_argument("--skip", type=float, default=30.0, help="start of the window, chords per ut")
    p.add_argument("--until", type=float, default=math.inf)
    p.add_argument("--ut", type=float)
    p.add_argument("--chord", type=float)
    p.add_argument("--drop", type=float, help="with --flight: the ground lies this many chords below the release")
    p.add_argument("--flight", action="store_true", help="one flight to the ground instead of mean values")
    a = p.parse_args()
    for path in a.csv:
        s = load(path)
        if a.flight:
            if a.drop is not None:                       # cut the series at the ground
                below = np.nonzero(s.y <= -a.drop)[0]
                n = int(below[0]) + 1 if len(below) else len(s.t)
                s = Series(*(getattr(s, f)[:n] for f in s.__dataclass_fields__))
            print(flight(path.rsplit("/", 1)[-1].removesuffix(".csv"), s, a.ut, a.chord))
            continue
        print(row(path.rsplit("/", 1)[-1].removesuffix(".csv"), means(s, a.skip, a.until), a.ut, a.chord))


if __name__ == "__main__":
    main()
