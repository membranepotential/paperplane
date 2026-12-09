"""Builds the comparison tables for docs/research/11-flow-solvers.md.

Usage: python3 -I tables.py <lattice.csv> <present.csv> [shape ...]
Prints markdown tables: normal force coefficient and centre of pressure of
the prototype (three shedding modes), of the present model, and of the
reference curves quoted in docs/research/06-aerodynamic-data.md.
"""
import csv
import math
import sys


def helmbold(ar):
    return 2 * math.pi * ar / (2 + math.sqrt(ar * ar + 4))


# Converged lift slopes of the lattice (docs/flight/README.md, D11) where
# listed, Helmbold otherwise.
KP_LATTICE = {0.5: 0.773, 1.0: 1.459, 2.0: 2.472}
# Torres and Mueller, via Ortiz et al.: measured K_p and the largest angle of
# the fit (note 06).
TORRES = {0.5: (0.831, 35.0), 1.0: (1.59, 28.0), 2.0: (2.59, 13.0)}


def torres(ar, a):
    """C_N of the Torres-Mueller fit, or None outside its range."""
    if ar not in TORRES or a > TORRES[ar][1] + 1e-9:
        return None
    kp = TORRES[ar][0]
    s, c = math.sin(math.radians(a)), math.cos(math.radians(a))
    return kp * s * c + math.pi * s * s


def lamar(ar, a):
    """Potential lift of the lattice plus Lamar's side-edge vortex lift
    (Larson's fit pi / (1 + AR/2))."""
    kp = KP_LATTICE.get(ar, helmbold(ar))
    kv = math.pi / (1 + ar / 2)
    s, c = math.sin(math.radians(a)), math.cos(math.radians(a))
    return kp * s * c + kv * s * s


def lindenburg(ar, a):
    """Lindenburg's finite-aspect-ratio fit for deep stall (note 06)."""
    s = math.sin(math.radians(a))
    if s < 1e-9:
        return 0.0
    cn = 1.0
    for _ in range(200):
        ar_eff = ar * 2 / max(cn, 1e-6)
        cn = 2.0 * (1 / (0.56 + 0.44 * s) - 0.41 * (1 - math.exp(-17 / ar_eff))) * s
    return cn


def polhamus_delta(a, kp=1.35, kv=3.2):
    s, c = math.sin(math.radians(a)), math.cos(math.radians(a))
    return kp * s * c + kv * s * s


def li_xcp(a):
    """Centre of pressure of Li et al. 2022 (2D plate), from the leading edge."""
    f = 0.5 * (1 - math.tanh((a - 14) / 6))
    r = math.radians(a)
    return 0.5 - (f * (0.3 - 3.5 * r * r) + (1 - f) * 0.2 * (1 - a / 90))


def fmt(x, digits=3):
    return "" if x is None else f"{x:.{digits}f}"


def main():
    lattice, present = sys.argv[1], sys.argv[2]
    shapes = sys.argv[3:] or ["rect", "delta", "keel"]
    rows = {}
    for r in csv.DictReader(open(lattice)):
        rows[(r["shape"], float(r["ar"]), r["shed"], float(r["alpha"]))] = r
    pres = {}
    for r in csv.DictReader(open(present)):
        pres[(r["shape"], float(r["ar"]), float(r["alpha"]))] = r
    keys = sorted({(k[0], k[1]) for k in rows})
    for shape, ar in keys:
        if shape not in shapes:
            continue
        alphas = sorted({k[3] for k in rows if k[0] == shape and k[1] == ar})
        print(f"\n### {shape}, AR {ar:g}: normal force coefficient\n")
        if shape == "rect":
            head = ["alpha", "TE only", "TE + sides", "all edges", "sd (all)", "present", "Torres-Mueller fit", "lattice + Lamar", "Lindenburg"]
        elif shape == "delta":
            head = ["alpha", "TE only", "LE + TE", "present", "Polhamus"]
        else:
            head = ["beta", "TE only", "TE + sides", "all edges", "sd (all)", "present", "slender + Lamar"]
        print("| " + " | ".join(head) + " |")
        print("|" + "---|" * len(head))
        for a in alphas:
            get = lambda mode, col="cn": (float(rows[(shape, ar, mode, a)][col]) if (shape, ar, mode, a) in rows else None)
            p = pres.get((shape, ar, a))
            pc = float(p["cn"]) if p else None
            if shape == "rect":
                cells = [fmt(get("te")), fmt(get("te+sides")), fmt(get("all")), fmt(get("all", "cn_sd")), fmt(pc), fmt(torres(ar, a)), fmt(lamar(ar, a)), fmt(lindenburg(ar, a))]
            elif shape == "delta":
                cells = [fmt(get("te")), fmt(get("te+sides")), fmt(pc), fmt(polhamus_delta(a))]
            else:
                s, c = math.sin(math.radians(a)), math.cos(math.radians(a))
                ref = (math.pi / 2) * ar * s * c + math.pi / (1 + ar / 2) * s * s
                cells = [fmt(get("te")), fmt(get("te+sides")), fmt(get("all")), fmt(get("all", "cn_sd")), fmt(pc), fmt(ref)]
            print(f"| {a:g}° | " + " | ".join(cells) + " |")
        print(f"\n### {shape}, AR {ar:g}: centre of pressure, chords behind the leading edge\n")
        if shape == "delta":
            head = ["alpha", "TE only", "LE + TE", "present"]
        else:
            head = ["alpha", "TE only", "TE + sides", "all edges", "present", "Li et al. (2D)"]
        print("| " + " | ".join(head) + " |")
        print("|" + "---|" * len(head))
        for a in alphas:
            if a == 0:
                continue
            get = lambda mode: (float(rows[(shape, ar, mode, a)]["xcp"]) if (shape, ar, mode, a) in rows else None)
            p = pres.get((shape, ar, a))
            pc = float(p["xcp"]) if p else None
            if shape == "delta":
                cells = [fmt(get("te")), fmt(get("te+sides")), fmt(pc)]
            else:
                cells = [fmt(get("te")), fmt(get("te+sides")), fmt(get("all")), fmt(pc), fmt(li_xcp(a))]
            print(f"| {a:g}° | " + " | ".join(cells) + " |")


main()
