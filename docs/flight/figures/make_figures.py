# /// script
# requires-python = ">=3.10"
# dependencies = ["matplotlib>=3.8", "numpy>=1.26"]
# ///
"""Draws the figures of ../model.md from the numbers in data/.

Run in this folder:  uv run make_figures.py

The files in data/ hold numbers of the flight model itself; ../model.md,
"How the numbers and figures were made", says which command wrote each one.
The script only draws. Colours are mid-tones that read on a light and on a
dark page; the background stays transparent; text stays text.
"""

import csv
import json
import math
from pathlib import Path

import matplotlib

matplotlib.use("svg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.patches import Arc, FancyArrowPatch, Polygon

HERE = Path(__file__).parent
DATA = HERE / "data"

INK = "#878787"  # text, axes, outlines: 3.6:1 on white, 5:1 on a dark page
BLUE, ORANGE, AQUA = "#338ced", "#e76624", "#00a888"

plt.rcParams.update(
    {
        "svg.fonttype": "none",
        "svg.hashsalt": "paperplane",
        "font.family": "sans-serif",
        "font.sans-serif": ["DejaVu Sans", "Arial", "Helvetica"],
        "font.size": 10,
        "text.color": INK,
        "axes.labelcolor": INK,
        "axes.edgecolor": INK,
        "axes.titlecolor": INK,
        "axes.titlesize": 10,
        "axes.titleweight": "bold",
        "axes.titlelocation": "left",
        "xtick.color": INK,
        "ytick.color": INK,
        "axes.spines.top": False,
        "axes.spines.right": False,
        "axes.grid": True,
        "grid.color": INK,
        "grid.alpha": 0.25,
        "grid.linewidth": 0.6,
        "lines.linewidth": 1.7,
        "legend.frameon": False,
        "axes.facecolor": "none",
        "figure.facecolor": "none",
        "savefig.transparent": True,
    }
)


def load(name):
    return json.loads((DATA / name).read_text())


def save(fig, name):
    fig.savefig(HERE / name, metadata={"Date": None})
    plt.close(fig)
    print("wrote", name)


def arrow(ax, tail, head, color=INK, width=1.4, style="-|>", scale=11, **kw):
    patch = FancyArrowPatch(
        tail, head, arrowstyle=style, mutation_scale=scale, color=color, linewidth=width, shrinkA=0, shrinkB=0, **kw
    )
    ax.add_patch(patch)
    return patch


def bare(ax):
    ax.set_aspect("equal")
    ax.axis("off")


def mark(ax, x, y, text, dx=8, dy=8, color=INK, **kw):
    """A ring at a point with a label beside it."""
    ax.plot([x], [y], "o", ms=7, mfc="none", mec=color, mew=1.8, zorder=5)
    ax.annotate(text, (x, y), xytext=(dx, dy), textcoords="offset points", color=INK, **kw)


MODEL = load("dart_model.json")
HANDLING = load("dart_handling.json")
RHO, G = 1.225, 9.80665
WEIGHT = HANDLING["mass"] * G
LENGTH = HANDLING["nose"] - HANDLING["tail"]
TRIM = HANDLING["trim_angle"]


def behind_nose(x_ahead_of_mass):
    """A point on the body axis, as a share of the length behind the nose."""
    return (HANDLING["nose"] - (HANDLING["center_of_mass"] + x_ahead_of_mass)) / LENGTH


# ---------------------------------------------------------------------------
# Geometry of the classic dart, in millimetres, body frame.
# ---------------------------------------------------------------------------

PANELS = [np.array(p["outline"]) * 1000 for p in MODEL["panels"]]


def draw_panels(ax, project, shift=(0.0, 0.0), alpha=0.16):
    for outline in PANELS:
        points = np.array([project(c) for c in outline]) + np.array(shift)
        # A panel seen edge-on has no area: draw it as a line.
        ax.add_patch(Polygon(points, closed=True, facecolor=BLUE, alpha=alpha, edgecolor="none"))
        ax.add_patch(Polygon(points, closed=True, facecolor="none", edgecolor=INK, linewidth=0.7))


def side(c):
    return (c[0], c[1])


def top(c):
    return (c[0], -c[2])


def rear(c):
    return (c[2], c[1])


def frames():
    fig, ax = plt.subplots(figsize=(7.6, 4.2))
    bare(ax)
    # Side view at the top left, top view below it, view from behind at the right.
    views = [(side, (0, 0)), (top, (0, -150)), (rear, (315, -150))]
    for project, shift in views:
        draw_panels(ax, project, shift)
        ax.plot([shift[0]], [shift[1]], "o", ms=6, color=ORANGE, zorder=6)
    ax.text(-150, 36, "from the right side", ha="left")
    ax.text(-150, -84, "from above", ha="left")
    ax.text(255, -58, "from behind", ha="left")
    # Body axes from the centre of mass.
    arrow(ax, (0, 0), (215, 0), BLUE)
    ax.text(219, 0, "+x  nose", va="center")
    arrow(ax, (0, 0), (0, 58), BLUE)
    ax.text(5, 60, "+y  up", va="bottom")
    arrow(ax, (0, -150), (215, -150), BLUE)
    ax.text(219, -150, "+x", va="center")
    arrow(ax, (0, -150), (0, -222), BLUE)
    ax.text(5, -228, "+z  right wing", va="top")
    arrow(ax, (315, -150), (315, -92), BLUE)
    ax.text(320, -90, "+y", va="bottom")
    arrow(ax, (315, -150), (387, -150), BLUE)
    ax.text(391, -150, "+z", va="center")
    ax.annotate("centre of mass", (0, 0), xytext=(95, -40), textcoords="data", ha="left", va="center",
                arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    # Measures.
    nose, tail = max(p[:, 0].max() for p in PANELS), min(p[:, 0].min() for p in PANELS)
    half_span = max(p[:, 2].max() for p in PANELS)
    low = min(p[:, 1].min() for p in PANELS)
    ax.annotate("", (tail, -66), (nose, -66), arrowprops={"arrowstyle": "<->", "color": INK, "linewidth": 0.8})
    ax.text(60, -63, f"length {nose - tail:.0f} mm", ha="center", va="bottom")
    ax.annotate("", (315 - half_span, -150 + 24), (315 + half_span, -150 + 24),
                arrowprops={"arrowstyle": "<->", "color": INK, "linewidth": 0.8})
    ax.text(315 - half_span, -150 + 28, f"span {2 * half_span:.0f} mm", ha="left", va="bottom")
    ax.annotate("", (315 + half_span + 12, -150 + low), (315 + half_span + 12, -150 + 7),
                arrowprops={"arrowstyle": "<->", "color": INK, "linewidth": 0.8})
    ax.text(315 + half_span + 17, -150 + low - 4, f"keel {7 - low:.0f} mm", va="top", ha="center")
    ax.set_xlim(-160, 440)
    ax.set_ylim(-245, 80)
    save(fig, "frames.svg")


# A simple outline of the dart for the sketches, in millimetres.
SIDE_OUTLINE = np.array([(163, 7), (-139.5, 7), (-148.3, 9), (-139.5, 7), (-127.9, -51)])
TOP_OUTLINE = np.array([(163, 0), (-105.7, 53.9), (-148.3, 45.4), (-139.5, 0), (-148.3, -45.4), (-105.7, -53.9)])


def turned(points, degrees, scale=1.0, shift=(0, 0)):
    a = math.radians(degrees)
    rotation = np.array([[math.cos(a), -math.sin(a)], [math.sin(a), math.cos(a)]])
    return (np.asarray(points) @ rotation.T) * scale + np.array(shift)


def ray(ax, origin, degrees, length, **kw):
    a = math.radians(degrees)
    head = (origin[0] + length * math.cos(a), origin[1] + length * math.sin(a))
    return head, arrow(ax, origin, head, **kw)


def arc(ax, centre, radius, start, end, label, color=INK, at=None, offset=1.18):
    lo, hi = min(start, end), max(start, end)
    ax.add_patch(Arc(centre, 2 * radius, 2 * radius, theta1=lo, theta2=hi, color=color, linewidth=1.2))
    middle = math.radians((lo + hi) / 2 if at is None else at)
    ax.text(centre[0] + offset * radius * math.cos(middle), centre[1] + offset * radius * math.sin(middle), label,
            ha="center", va="center")


def angles():
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 3.6))
    # Angle of attack, seen from the right side.
    ax = axes[0]
    bare(ax)
    ax.set_title("Angle of attack α: side view")
    pitch, path = 10.0, -12.0
    ax.add_patch(Polygon(turned(SIDE_OUTLINE, pitch), closed=True, facecolor=BLUE, alpha=0.2, edgecolor="none"))
    ax.plot([-210, 250], [0, 0], color=INK, linewidth=0.7, linestyle=(0, (4, 4)))
    ax.text(-210, 5, "horizon", ha="left", va="bottom")
    head, _ = ray(ax, (0, 0), pitch, 235, color=BLUE)
    ax.text(head[0], head[1] + 6, "body +x", va="bottom", ha="right")
    head, _ = ray(ax, (0, 0), path, 235, color=ORANGE)
    ax.text(head[0], head[1] - 10, "velocity v", va="top", ha="right")
    tail = (250 * math.cos(math.radians(path)), 250 * math.sin(math.radians(path)) - 75)
    tip = (tail[0] - 110 * math.cos(math.radians(path)), tail[1] - 110 * math.sin(math.radians(path)))
    arrow(ax, tail, tip, AQUA)
    ax.text(tip[0] - 8, tip[1], "the air as the\nplane feels it: −v", ha="right", va="center")
    arc(ax, (0, 0), 150, path, pitch, "α", offset=1.1)
    arc(ax, (0, 0), 95, path, 0, "γ", offset=1.2)
    ax.plot([0], [0], "o", ms=6, color=ORANGE)
    ax.set_xlim(-215, 265)
    ax.set_ylim(-175, 95)
    # Sideslip, seen from above: z points down in the picture.
    ax = axes[1]
    bare(ax)
    ax.set_title("Sideslip β: seen from above")
    ax.add_patch(Polygon(TOP_OUTLINE * np.array((1, -1)), closed=True, facecolor=BLUE, alpha=0.2, edgecolor="none"))
    head, _ = ray(ax, (0, 0), 0, 235, color=BLUE)
    ax.text(head[0], head[1] + 6, "body +x", va="bottom", ha="right")
    head, _ = ray(ax, (0, 0), -90, 95, color=BLUE)
    ax.text(head[0] - 8, head[1], "+z  right wing", va="center", ha="right")
    head, _ = ray(ax, (0, 0), -20, 235, color=ORANGE)
    ax.text(head[0], head[1] - 10, "velocity v", va="top", ha="right")
    arc(ax, (0, 0), 150, -20, 0, "β", offset=1.1)
    ax.plot([0], [0], "o", ms=6, color=ORANGE)
    ax.text(-210, -172, "β > 0: the plane slips toward its right wing,\nthe air comes from the right", va="bottom")
    ax.set_xlim(-215, 265)
    ax.set_ylim(-175, 95)
    fig.tight_layout()
    save(fig, "angles.svg")


# ---------------------------------------------------------------------------
# The lattice.
# ---------------------------------------------------------------------------


def lattice():
    fig, axes = plt.subplots(2, 1, figsize=(7.6, 5.6), gridspec_kw={"height_ratios": [1.9, 1.0]})
    surfaces = MODEL["surfaces"]
    vortices = MODEL["vortices_from_nose"]
    views = [(axes[0], 0, top, [0, 1, 3, 4], "Wing sheet, seen from above: 12 strips × 4 panels"),
             (axes[1], 1, side, [2], "Keel, seen from the right side: 7 strips × 4 panels")]
    for ax, sheet, project, members, title in views:
        bare(ax)
        ax.set_title(title)
        for index in members:
            for outline in surfaces[index]["outlines"]:
                points = np.array([project(np.array(c) * 1000) for c in outline])
                ax.add_patch(Polygon(points, closed=True, facecolor=BLUE, alpha=0.16, edgecolor="none"))
                ax.add_patch(Polygon(points, closed=True, facecolor="none", edgecolor=INK, linewidth=0.9))
        for v in (v for v in vortices if v["sheet"] == sheet):
            for a, b in v["legs"]:
                p, q = project(np.array(a) * 1000), project(np.array(b) * 1000)
                ax.plot([p[0], q[0]], [p[1], q[1]], color=ORANGE, linewidth=0.8, alpha=0.9)
            a, b = (project(np.array(c) * 1000) for c in v["bound"])
            ax.plot([a[0], b[0]], [a[1], b[1]], color=BLUE, linewidth=1.9, solid_capstyle="round")
            c = project(np.array(v["control"]) * 1000)
            ax.plot([c[0]], [c[1]], "o", ms=2.6, color=AQUA)
        # The legs leave the paper at the trailing edge and run on downstream.
        ends = {tuple(np.round(project(np.array(t) * 1000), 2)) for v in vortices if v["sheet"] == sheet for t in v["trailing"]}
        for x, y in ends:
            ax.plot([x, x - 26], [y, y], color=ORANGE, linewidth=0.8, linestyle=(0, (2, 2)))
    ax = axes[0]
    arrow(ax, (238, 0), (188, 0), AQUA)
    ax.text(242, 0, "air", va="center")
    ax.plot([], [], color=BLUE, linewidth=1.9, label="bound vortex, at ¼ of each panel")
    ax.plot([], [], color=ORANGE, linewidth=0.8, label="legs along the strip edges, on to infinity downstream")
    ax.plot([], [], "o", ms=3, color=AQUA, label="control point, at ¾ of each panel")
    ax.legend(loc="lower right", bbox_to_anchor=(1.0, -0.12), ncol=1, handlelength=1.6)
    ax.annotate("bent trailing edge: the strips\nrun on across the kink", (-135, -46), xytext=(-150, -84), ha="left", va="center",
                arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    ax.annotate("one strip", (58, 13), xytext=(120, 50), ha="left", va="center",
                arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    ax.set_xlim(-185, 275)
    ax.set_ylim(-100, 64)
    axes[1].set_xlim(-185, 275)
    axes[1].set_ylim(-60, 20)
    arrow(axes[1], (238, -20), (188, -20), AQUA)
    axes[1].text(242, -20, "air", va="center")
    fig.tight_layout()
    save(fig, "lattice.svg")


def horseshoe():
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 3.5))
    ax = axes[0]
    bare(ax)
    ax.set_title("One horseshoe vortex on its panel")
    # A strip of four panels, air from the right.
    for j in range(4):
        ax.add_patch(Polygon([(j, 0), (j + 1, 0), (j + 1, 1), (j, 1)], closed=True, facecolor=BLUE,
                             alpha=0.22 if j == 2 else 0.08, edgecolor=INK, linewidth=0.8))
    x = 3 - 0.25
    ax.plot([x, x], [0, 1], color=BLUE, linewidth=2.4, solid_capstyle="round")
    for y in (0, 1):
        ax.plot([x, 0], [y, y], color=ORANGE, linewidth=1.6)
        ax.plot([0, -1.2], [y, y], color=ORANGE, linewidth=1.6, linestyle=(0, (3, 2)))
    arrow(ax, (1.3, 1.0), (1.25, 1.0), ORANGE, scale=12)
    arrow(ax, (1.25, 0.0), (1.3, 0.0), ORANGE, scale=12)
    arrow(ax, (x, 0.42), (x, 0.47), BLUE, scale=12)
    ax.plot([2.25], [0.5], "o", ms=6, color=AQUA)
    ax.annotate("control point at ¾:\nno air through the paper here", (2.25, 0.5), xytext=(0.6, -0.95), va="top",
                arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    ax.annotate("bound vortex at ¼,\nstrength Γ", (x, 0.9), xytext=(3.3, 1.55), va="bottom", ha="center",
                arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    ax.text(-1.2, 1.15, "legs: on to infinity\ndownstream", va="bottom", ha="left")
    arrow(ax, (5.05, 0.5), (4.3, 0.5), AQUA)
    ax.text(5.1, 0.5, "air", va="center")
    ax.text(0.0, -0.12, "trailing edge", ha="center", va="top")
    ax.text(4.0, -0.12, "leading edge", ha="center", va="top")
    ax.set_xlim(-1.4, 5.7)
    ax.set_ylim(-1.7, 2.3)
    # Biot-Savart for one straight piece.
    ax = axes[1]
    bare(ax)
    ax.set_title("Velocity from one straight piece")
    a, b, p = np.array((0.4, 0.3)), np.array((3.6, 0.9)), np.array((2.2, 2.4))
    ax.plot([a[0], b[0]], [a[1], b[1]], color=BLUE, linewidth=2.4, solid_capstyle="round")
    arrow(ax, a + 0.55 * (b - a), a + 0.6 * (b - a), BLUE, scale=13)
    ax.text(*(a + (-0.15, -0.28)), "A", ha="center")
    ax.text(*(b + (0.15, -0.28)), "B", ha="center")
    arrow(ax, a, p, INK, width=1.0)
    arrow(ax, b, p, INK, width=1.0)
    ax.text(*((a + p) / 2 + (-0.25, 0.1)), "r₁", ha="center")
    ax.text(*((b + p) / 2 + (0.28, 0.1)), "r₂", ha="center")
    ax.text(*((a + b) / 2 + (0.1, -0.36)), "r₀ = B − A,  strength Γ", ha="center")
    ax.plot([p[0]], [p[1]], "o", ms=6, color=AQUA)
    ax.text(p[0], p[1] + 0.2, "P: the velocity points out of the\npage, along r₁ × r₂", ha="center", va="bottom")
    ax.set_xlim(-0.6, 4.9)
    ax.set_ylim(-0.6, 3.5)
    fig.tight_layout()
    save(fig, "horseshoe.svg")


# ---------------------------------------------------------------------------
# Curves over the angle of attack.
# ---------------------------------------------------------------------------


def coefficients(sweep, key):
    """Angle, normal force coefficient, lift and drag coefficient, moment about z, per point."""
    q = 0.5 * RHO * sweep["speed"] ** 2 * sweep["plan_area"]
    rows = []
    for p in sweep[key]:
        a = math.radians(p["alpha"])
        fx, fy, _ = p["force"]
        lift = fx * math.sin(a) + fy * math.cos(a)
        drag = -fx * math.cos(a) + fy * math.sin(a)
        rows.append((p["alpha"], fy / q, lift / q, drag / q, p["torque_z"], fy))
    return np.array(rows)


def at_angle(rows, angle):
    return rows[np.argmin(np.abs(rows[:, 0] - angle))]


def normal_force():
    sweep = load("dart_alpha.json")
    fig, axes = plt.subplots(2, 1, figsize=(7.6, 6.0), sharex=True, gridspec_kw={"height_ratios": [3, 1]})
    ax = axes[0]
    ax.set_title("Classic dart: force along body +y over the plan area and the dynamic pressure")
    curves = [("attached", ORANGE, (0, (5, 2)), "attached flow only (f = 1)"),
              ("separated", AQUA, (0, (1.5, 1.5)), "separated flow only (f = 0)"),
              ("blended", BLUE, "-", "the model: blend of the two")]
    for key, color, style, label in curves:
        rows = coefficients(sweep, key)
        ax.plot(rows[:, 0], rows[:, 1], color=color, linestyle=style, label=label, linewidth=2.2 if key == "blended" else 1.7)
    rows = coefficients(sweep, "blended")
    trim = at_angle(rows, TRIM)
    mark(ax, trim[0], trim[1], f"trim: α = {TRIM:.1f}°, C_N = {trim[1]:.3f}", dx=14, dy=-14)
    stall = HANDLING["stall_angle"]
    peak = at_angle(rows, stall)
    mark(ax, peak[0], peak[1], f"greatest lift at {stall:.1f}°", dx=-12, dy=14, ha="right")
    ax.set_ylabel("normal force coefficient C_N (–)")
    ax.set_ylim(-0.4, 1.7)
    ax.legend(loc="lower right")
    ax = axes[1]
    ax.set_title("Weights of the two lattices that take part")
    alpha = np.linspace(-10, 90, 401)
    forward = np.maximum(np.cos(np.radians(alpha)) - 0.5, 0) ** 2
    below = np.maximum(np.sin(np.radians(alpha)) - 0.5, 0) ** 2
    ax.plot(alpha, forward / (forward + below), color=BLUE, label="lattice for air from the nose (+x)")
    ax.plot(alpha, below / (forward + below), color=ORANGE, linestyle=(0, (5, 2)), label="lattice for air from below (−y)")
    ax.set_ylabel("weight (–)")
    ax.set_xlabel("angle of attack α (degrees)")
    ax.set_xlim(-10, 90)
    ax.set_xticks(range(-10, 91, 10))
    ax.legend(loc="center left")
    fig.tight_layout()
    save(fig, "normal_force.svg")


# Torres and Mueller (2004), as tabulated by Ortiz, Rival and Wood (2015): aspect ratio, degrees.
ATTACHED_UP_TO = [(0.5, 35.0), (0.75, 33.0), (1.0, 28.0), (1.25, 20.0), (1.5, 15.0), (1.75, 14.0), (2.0, 13.0)]
WIDE_WING, STALL_ANGLE, STALL_WIDTH = 5.0, 14.0, 6.0


def attached_up_to(aspect):
    """`FiniteSpan::new` in lattice/span.rs."""
    if aspect <= ATTACHED_UP_TO[0][0]:
        return ATTACHED_UP_TO[0][1]
    for (a0, s0), (a1, s1) in zip(ATTACHED_UP_TO, ATTACHED_UP_TO[1:]):
        if aspect <= a1:
            return s0 + (s1 - s0) * (aspect - a0) / (a1 - a0)
    return WIDE_WING + (ATTACHED_UP_TO[-1][1] - WIDE_WING) * 2.0 / aspect


def blend():
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 3.5))
    ax = axes[0]
    ax.set_title("Middle of the blend")
    aspect = np.linspace(0.2, 6, 300)
    later = np.array([attached_up_to(a) - WIDE_WING for a in aspect])
    ax.plot(aspect, STALL_ANGLE + later, color=BLUE, label="the model: α₀ + Δ(AR)")
    ax.plot([a for a, _ in ATTACHED_UP_TO], [STALL_ANGLE + s - WIDE_WING for _, s in ATTACHED_UP_TO], "o", ms=5,
            mfc="none", mec=ORANGE, mew=1.6, label="measured stall angle + 9°")
    ax.axhline(STALL_ANGLE, color=INK, linewidth=0.9, linestyle=(0, (4, 3)))
    ax.text(5.9, STALL_ANGLE - 1.0, "α₀ = 14°, wide wing", ha="right", va="top")
    dart = MODEL["lattices"]["from_nose"][0]
    dart_later = math.degrees(dart["stalls_later"])
    share = dart["circulation_share"]
    dart_aspect = 4 * share / (1 - share * share)
    mark(ax, dart_aspect, STALL_ANGLE + dart_later, f"wing of the dart: AR {dart_aspect:.2f}, {STALL_ANGLE + dart_later:.0f}°",
         dx=14, dy=6, va="center")
    ax.set_xlabel("aspect ratio AR (–)")
    ax.set_ylabel("angle (degrees)")
    ax.set_ylim(0, 50)
    ax.set_xlim(0, 6)
    ax.legend(loc="center right", bbox_to_anchor=(1.0, 0.66))
    ax = axes[1]
    ax.set_title("Share of attached flow f")
    theta = np.linspace(0, 70, 281)
    series = [(dart_aspect, BLUE, "-", f"AR {dart_aspect:.2f} (dart)"), (1.5, ORANGE, (0, (5, 2)), "AR 1.5"),
              (6.0, AQUA, (0, (1.5, 1.5)), "AR 6")]
    for value, color, style, label in series:
        middle = STALL_ANGLE + attached_up_to(value) - WIDE_WING
        ax.plot(theta, 1 / (1 + np.exp(2 * (theta - middle) / STALL_WIDTH)), color=color, linestyle=style, label=label)
    ax.set_xlabel("blend angle α_b (degrees)")
    ax.set_ylabel("f (–)")
    ax.set_xlim(0, 70)
    ax.legend(loc="upper right")
    fig.tight_layout()
    save(fig, "blend.svg")


def centre_of_pressure():
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 3.7))
    ax = axes[0]
    ax.set_title("Flat rectangular plates")
    for name, color, style, label in [("plate_ar1_alpha.json", BLUE, "-", "model, AR 1"),
                                      ("plate_ar3_alpha.json", ORANGE, (0, (5, 2)), "model, AR 3")]:
        sweep = load(name)
        rows = coefficients(sweep, "blended")
        rows = rows[rows[:, 0] >= 1]
        ax.plot(rows[:, 0], 0.5 - rows[:, 4] / rows[:, 5] / 0.1, color=color, linestyle=style, label=label)
    measured = [(5, 0.20), (10, 0.25), (15, 0.29), (20, 0.33)]
    ax.plot([a for a, _ in measured], [x for _, x in measured], "s", ms=5, mfc="none", mec=AQUA, mew=1.6,
            label="measured, AR 1 (Wadlin et al.)")
    ax.set_xlabel("angle of attack α (degrees)")
    ax.set_ylabel("behind the leading edge (chords)")
    ax.set_xlim(0, 90)
    ax.set_ylim(0.0, 0.55)
    ax.legend(loc="lower right")
    ax = axes[1]
    ax.set_title("Classic dart")
    rows = coefficients(load("dart_alpha.json"), "blended")
    rows = rows[rows[:, 0] >= 3]
    ax.plot(rows[:, 0], [100 * behind_nose(m / f) for m, f in zip(rows[:, 4], rows[:, 5])], color=BLUE,
            label="centre of pressure")
    mass = 100 * behind_nose(0.0)
    ax.axhline(mass, color=ORANGE, linewidth=1.4, linestyle=(0, (5, 2)), label="centre of mass")
    mark(ax, TRIM, mass, f"trim at {TRIM:.1f}°", dx=12, dy=-16)
    ax.set_xlabel("angle of attack α (degrees)")
    ax.set_ylabel("behind the nose (% of the length)")
    ax.set_xlim(0, 90)
    ax.set_ylim(40, 70)
    ax.legend(loc="lower right")
    fig.tight_layout()
    save(fig, "centre_of_pressure.svg")


def polar():
    data = load("dart_polar.json")
    qs = data["dynamic_pressure"] * data["reference_area"]
    points = [p for p in data["points"] if -6 <= p["alpha"] <= 60]
    alpha = np.array([p["alpha"] for p in points])
    lift = np.array([sum(p["lift"]) for p in points]) / qs
    drag_parts = np.array([p["drag"] for p in points]) / qs
    drag = drag_parts.sum(axis=1)
    ratio = lift / drag
    best = int(np.argmax(ratio))
    trim = int(np.argmin(np.abs(alpha - TRIM)))
    fig, axes = plt.subplots(1, 3, figsize=(7.6, 3.6))
    ax = axes[0]
    ax.set_title("Lift")
    ax.plot(alpha, lift, color=BLUE)
    mark(ax, alpha[trim], lift[trim], f"trim\nC_L {lift[trim]:.3f}", dx=10, dy=-6, va="top")
    ax.set_xlabel("α (degrees)")
    ax.set_ylabel("lift coefficient C_L (–)")
    ax.set_xlim(-5, 60)
    ax = axes[1]
    ax.set_title("Drag by cause")
    friction = drag_parts[:, 3] + drag_parts[:, 4]
    stack = [(friction, INK, "friction"), (drag_parts[:, 0], BLUE, "lattice"), (drag_parts[:, 1], ORANGE, "edge vortices"),
             (drag_parts[:, 2], AQUA, "separated")]
    base = np.zeros_like(alpha)
    for part, color, label in stack:
        ax.fill_between(alpha, base, base + part, color=color, alpha=0.55, linewidth=0, label=label)
        base = base + part
    ax.plot(alpha, drag, color=INK, linewidth=1.0)
    ax.set_xlabel("α (degrees)")
    ax.set_ylabel("drag coefficient C_D (–)")
    ax.set_xlim(-5, 60)
    ax.set_ylim(0, 1.4)
    ax.legend(loc="upper left", fontsize=9.5, handlelength=1.2)
    ax = axes[2]
    ax.set_title("Polar")
    ax.plot(drag, lift, color=BLUE)
    ax.plot([0, drag[best] * 2.6], [0, lift[best] * 2.6], color=INK, linewidth=0.9, linestyle=(0, (4, 3)))
    mark(ax, drag[trim], lift[trim], f"trim {alpha[trim]:.0f}°: L/D {ratio[trim]:.2f}", dx=12, dy=-12, va="center")
    mark(ax, drag[best], lift[best], f"best {alpha[best]:.1f}°:\nL/D {ratio[best]:.2f}", dx=22, dy=6, va="center")
    ax.set_xlabel("drag coefficient C_D (–)")
    ax.set_ylabel("lift coefficient C_L (–)")
    ax.set_xlim(0, 0.45)
    ax.set_ylim(-0.15, 0.9)
    fig.tight_layout()
    save(fig, "polar.svg")


def glide():
    sweep = load("dart_alpha.json")
    points = [p for p in sweep["blended"] if p["glide_speed"] is not None and 2.5 <= p["alpha"] <= HANDLING["stall_angle"]]
    alpha = np.array([p["alpha"] for p in points])
    speed = np.array([p["glide_speed"] for p in points])
    descent = np.radians([p["descent"] for p in points])
    ratio, sink = 1 / np.tan(descent), speed * np.sin(descent)
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 3.6))
    best, slowest_sink = int(np.argmax(ratio)), int(np.argmin(sink))
    trim = int(np.argmin(np.abs(alpha - TRIM)))
    for ax, values, name, unit in [(axes[0], ratio, "glide ratio", "–"), (axes[1], sink, "sink speed", "m/s")]:
        ax.plot(speed, values, color=BLUE)
        ax.set_xlabel("speed of the steady glide (m/s)")
        ax.set_ylabel(f"{name} ({unit})")
        ax.set_xlim(0, 10)
        ax.set_ylim(0, 4)
    for angle, dx, dy in ((3, -4, 8), (15, 8, -4), (20, 8, -4), (30, 8, -4)):
        k = int(np.argmin(np.abs(alpha - angle)))
        axes[0].plot([speed[k]], [ratio[k]], "o", ms=3.5, color=INK)
        axes[0].annotate(f"{angle}°", (speed[k], ratio[k]), xytext=(dx, dy), textcoords="offset points", fontsize=9.5,
                         ha="right" if dx < 0 else "left")
    axes[0].set_title("Glide ratio at each angle of attack")
    axes[1].set_title("Sink speed at each angle of attack")
    mark(axes[0], speed[trim], ratio[trim], f"trim {TRIM:.1f}°:\n{speed[trim]:.1f} m/s, ratio {ratio[trim]:.2f}", dx=10, dy=12,
         ha="left", va="center")
    mark(axes[0], speed[best], ratio[best], f"best: {alpha[best]:.1f}°,\n{speed[best]:.1f} m/s, ratio {ratio[best]:.2f}", dx=14, dy=6,
         va="center")
    mark(axes[1], speed[trim], sink[trim], f"trim: {sink[trim]:.1f} m/s", dx=-12, dy=8, ha="right")
    mark(axes[1], speed[slowest_sink], sink[slowest_sink],
         f"least sink: {sink[slowest_sink]:.2f} m/s\nat {alpha[slowest_sink]:.0f}°, {speed[slowest_sink]:.1f} m/s", dx=16, dy=-14, va="top")
    fig.tight_layout()
    save(fig, "glide.svg")


def trim_picture():
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 4.0), gridspec_kw={"width_ratios": [1.25, 1.0]})
    ax = axes[0]
    bare(ax)
    ax.set_title("Forces in the steady glide of the dart")
    descent = HANDLING["descent"]
    path, pitch = -descent, TRIM - descent
    ax.add_patch(Polygon(turned(SIDE_OUTLINE, pitch), closed=True, facecolor=BLUE, alpha=0.2, edgecolor="none"))
    ax.plot([-185, 250], [0, 0], color=INK, linewidth=0.7, linestyle=(0, (4, 4)))
    ax.text(250, 5, "horizon", ha="right", va="bottom")
    scale = 3400.0  # millimetres of picture per newton
    lift, drag = WEIGHT * math.cos(math.radians(descent)), WEIGHT * math.sin(math.radians(descent))
    head, _ = ray(ax, (0, 0), -90, WEIGHT * scale, color=INK, width=2.0, scale=14)
    ax.text(head[0] - 8, head[1] + 2, f"weight W\n{1000 * WEIGHT:.1f} mN", ha="right", va="bottom")
    head, _ = ray(ax, (0, 0), path + 90, lift * scale, color=BLUE, width=2.0, scale=14)
    ax.text(head[0] + 8, head[1], f"lift L\n{1000 * lift:.1f} mN", ha="left", va="top")
    head, _ = ray(ax, (0, 0), path + 180, drag * scale, color=ORANGE, width=2.0, scale=14)
    ax.text(head[0] - 6, head[1] + 2, f"drag D\n{1000 * drag:.1f} mN", ha="right", va="bottom")
    head, _ = ray(ax, (0, 0), path, 250, color=AQUA, width=1.2)
    ax.text(head[0] + 4, head[1] - 6, f"v = {HANDLING['glide_speed']:.1f} m/s", ha="right", va="top")
    head, _ = ray(ax, (0, 0), pitch, 250, color=INK, width=0.9)
    ax.text(head[0] + 5, head[1] + 4, "+x", ha="left", va="center")
    arc(ax, (0, 0), 120, path, 0, "γ", at=-descent / 2, offset=1.12)
    arc(ax, (0, 0), 215, path, pitch, "α", at=(path + pitch) / 2, offset=1.07)
    ax.text(-185, 160, f"γ = {descent:.1f}°, α = {TRIM:.1f}°", ha="left", va="top")
    ax.plot([0], [0], "o", ms=6, color=ORANGE, zorder=6)
    ax.set_xlim(-190, 275)
    ax.set_ylim(-180, 170)
    ax = axes[1]
    ax.set_title("Pitching moment")
    rows = coefficients(load("dart_alpha.json"), "blended")
    rows = rows[(rows[:, 0] >= -10) & (rows[:, 0] <= 30)]
    ax.plot(rows[:, 0], 1000 * rows[:, 4], color=BLUE)
    ax.axhline(0, color=INK, linewidth=0.9)
    mark(ax, TRIM, 0.0, "trim: the moment\nfalls through zero", dx=12, dy=12)
    ax.text(-9.5, -1.6, "nose down", ha="left", va="top")
    ax.text(-9.5, 6.3, "nose up", ha="left", va="bottom")
    ax.set_xlabel("angle of attack α (degrees)")
    ax.set_ylabel(f"moment about the centre of mass (mN·m)")
    ax.set_xlim(-10, 30)
    ax.set_ylim(-24, 9)
    fig.tight_layout()
    save(fig, "trim.svg")


# ---------------------------------------------------------------------------
# Motion: phugoid, flights, release error.
# ---------------------------------------------------------------------------


def phugoid():
    data = load("dart_swing.json")
    level = data["level_speed"]
    length = level * level / data["gravity"]
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 3.8))
    ax = axes[0]
    ax.set_title("Paths of the point, thrown level")
    styles = [(ORANGE, (0, (5, 2)), 1.7), (BLUE, "-", 1.7), (AQUA, (0, (1.5, 1.5)), 1.7), (INK, (0, (6, 2, 1.5, 2)), 1.1), (INK, "-", 1.1)]
    for path, (color, style, width) in zip(data["paths"], styles):
        rows = np.array(path["rows"])
        rows = rows[rows[:, 3] * length <= 40]
        ax.plot(rows[:, 3] * length, rows[:, 4] * length, color=color, linestyle=style, linewidth=width,
                label=f"{path['multiple'] * level:.1f} m/s")
    ax.set_xlabel("distance (m)")
    ax.set_ylabel("height above the release (m)")
    ax.set_xlim(0, 40)
    ax.set_ylim(-18, 22)
    ax.legend(loc="upper right", ncol=2, fontsize=9.5, handlelength=2.6, columnspacing=1.0)
    ax = axes[1]
    ax.set_title("Steepest climb and dive of the path")
    swings = np.array(data["swings"])
    speed = swings[:, 0] * level
    ax.plot(speed, np.minimum(swings[:, 1], 180), color=BLUE, label="steepest climb")
    ax.plot(speed, swings[:, 2], color=ORANGE, linestyle=(0, (5, 2)), label="steepest dive")
    ax.axhline(30, color=INK, linewidth=0.9, linestyle=(0, (4, 3)))
    ax.text(27.5, 26, "30°: steep", ha="right", va="top")
    low, high = data["slowest"] * level, data["fastest"] * level
    ax.axvspan(low, high, color=AQUA, alpha=0.25, linewidth=0)
    ax.text(low, 112, f"gentle: {low:.1f} to {high:.1f} m/s", ha="left", va="center")
    ax.set_xlabel("speed of the level throw (m/s)")
    ax.set_ylabel("angle of the path (degrees)")
    ax.set_xlim(0, 28)
    ax.set_ylim(0, 150)
    ax.set_yticks(range(0, 151, 30))
    ax.legend(loc="upper right")
    fig.tight_layout()
    save(fig, "phugoid.svg")


def flight(name):
    with open(DATA / name) as f:
        rows = list(csv.DictReader(f))
    return {key: np.array([float(r[key]) for r in rows]) for key in rows[0]}


def trajectory():
    flights = [("flight_7.csv", BLUE, "-", "7 m/s, level"), ("flight_12.csv", ORANGE, (0, (5, 2)), "12 m/s, 10° up"),
               ("flight_4.csv", AQUA, (0, (1.5, 1.5)), "4 m/s, level")]
    fig, axes = plt.subplots(2, 1, figsize=(7.6, 5.6), gridspec_kw={"height_ratios": [1.15, 1.0]})
    ax = axes[0]
    ax.set_title("Paths of the classic dart from 1.8 m, nose 5° above the path at release")
    for name, color, style, label in flights:
        d = flight(name)
        ax.plot(d["x"], d["y"], color=color, linestyle=style, label=label)
        # The attitude every quarter of a second: a short line along body +x.
        step = max(1, round(0.25 / (d["t"][1] - d["t"][0])))
        for k in range(0, len(d["t"]), step):
            w, x, y, z = d["qw"][k], d["qx"][k], d["qy"][k], d["qz"][k]
            nose = np.array([1 - 2 * (y * y + z * z), 2 * (x * y + w * z)])
            a, b = np.array([d["x"][k], d["y"][k]]) - 0.22 * nose, np.array([d["x"][k], d["y"][k]]) + 0.22 * nose
            ax.plot([a[0], b[0]], [a[1], b[1]], color=INK, linewidth=1.3, solid_capstyle="round", zorder=4)
        ax.plot([d["x"][-1]], [d["y"][-1]], "o", ms=4, color=color)
    ax.set_aspect("equal")
    ax.set_xlabel("distance from the throw line X (m)")
    ax.set_ylabel("height Y (m)")
    ax.set_xlim(0, 15)
    ax.set_ylim(0, 5.6)
    ax.legend(loc="upper left", ncol=3)
    ax = axes[1]
    ax.set_title("Speed over time")
    for name, color, style, label in flights:
        d = flight(name)
        ax.plot(d["t"], np.hypot(np.hypot(d["vx"], d["vy"]), d["vz"]), color=color, linestyle=style, label=label)
    ax.axhline(HANDLING["glide_speed"], color=INK, linewidth=0.9, linestyle=(0, (4, 3)))
    ax.text(2.95, HANDLING["glide_speed"] + 0.3, f"glide speed {HANDLING['glide_speed']:.1f} m/s", ha="right", va="bottom")
    ax.set_xlabel("time since release (s)")
    ax.set_ylabel("speed (m/s)")
    ax.set_xlim(0, 3)
    ax.set_ylim(0, 13)
    fig.tight_layout()
    save(fig, "trajectory.svg")


def release_error():
    data = load("release_error.json")
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 3.9), sharey=True)
    groups = [(axes[0], "A small error dies down", [("classic_dart", BLUE, "-", "classic dart"), ("suzanne", ORANGE, (0, (5, 2)), "Suzanne"),
                                                     ("nakamura_lock", AQUA, (0, (1.5, 1.5)), "Nakamura lock")]),
              (axes[1], "A small error grows", [("heavy_nosed", BLUE, "-", "heavy-nosed"), ("the_basic", ORANGE, (0, (5, 2)), "The Basic"),
                                                 ("the_stable", AQUA, (0, (1.5, 1.5)), "The Stable")])]
    for ax, title, planes in groups:
        ax.set_title(title)
        for name, color, style, label in planes:
            rows = np.array(data[name]["rows"])
            # The data hold the height of the right wing tip as an angle; a bank to the right lowers it.
            ax.plot(rows[:, 0], -rows[:, 1], color=color, linestyle=style, label=f"{label}, {data[name]['speed']:.1f} m/s")
        for limit in (-30, 30):
            ax.axhline(limit, color=INK, linewidth=0.9, linestyle=(0, (4, 3)))
        ax.axvline(1.5, color=INK, linewidth=0.9, linestyle=(0, (1, 2)))
        ax.set_xlabel("time since release (s)")
        ax.set_xlim(0, 3)
        ax.set_ylim(-150, 95)
        ax.set_yticks(range(-90, 91, 30))
        ax.legend(loc="lower left", fontsize=9.5)
    axes[0].set_ylabel("bank, right wing down (degrees)")
    axes[0].text(1.54, 90, "the model looks\nuntil 1.5 s", va="top", fontsize=9.5)
    axes[0].text(2.95, 33, "30°: rolled off", ha="right", va="bottom", fontsize=9.5)
    fig.tight_layout()
    save(fig, "release_error.svg")


# ---------------------------------------------------------------------------
# Sketches: bent trailing edge, beam, what the model leaves out.
# ---------------------------------------------------------------------------

KINK_FOLLOWED = 16.0


def kink():
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 3.6), gridspec_kw={"width_ratios": [1.15, 1.0]})
    ax = axes[0]
    bare(ax)
    ax.set_title("A strip across a bent trailing edge")
    bend = math.radians(35)
    hinge = np.array((-1.2, 0.0))
    front, rear = np.array((2.6, 0.0)), hinge + 1.6 * np.array((-math.cos(bend), math.sin(bend)))
    ax.plot([front[0], hinge[0], rear[0]], [front[1], hinge[1], rear[1]], color=INK, linewidth=2.6, solid_capstyle="round")
    ax.plot([hinge[0], hinge[0] - 1.9], [0, 0], color=INK, linewidth=0.8, linestyle=(0, (3, 3)))
    ax.add_patch(Arc(tuple(hinge), 1.5, 1.5, theta1=180 - math.degrees(bend), theta2=180, color=INK, linewidth=1.2))
    ax.annotate("kink ϑ", (hinge[0] - 0.72, 0.2), xytext=(-2.9, -0.85), ha="left", va="top",
                arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    # What the lattice turns the air by.
    eff = bend * (1 + (math.degrees(bend) / KINK_FOLLOWED) ** 4) ** -0.25
    flow = hinge + 1.9 * np.array((-math.cos(eff), math.sin(eff)))
    ax.plot([hinge[0], flow[0]], [hinge[1], flow[1]], color=ORANGE, linewidth=1.6, linestyle=(0, (5, 2)))
    ax.annotate("what the air follows", tuple(hinge + 1.5 * np.array((-math.cos(eff), math.sin(eff)))), xytext=(-1.6, -0.85),
                ha="left", va="top", arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    ax.text(rear[0], rear[1] + 0.14, "paper", ha="center", va="bottom")
    for x in (2.2, 1.25, 0.3, -0.65):
        ax.plot([x], [0.0], "o", ms=4, color=AQUA)
    arrow(ax, (1.25, 0), (1.25, 0.9), AQUA, width=1.1)
    ax.text(1.25, 0.98, "normal of a panel", ha="center", va="bottom")
    arrow(ax, (4.3, 0.45), (3.4, 0.45), AQUA)
    ax.text(4.3, 0.6, "air", ha="right", va="bottom")
    ax.plot([hinge[0]], [hinge[1]], "o", ms=5, color=INK)
    ax.annotate("bend line", tuple(hinge), xytext=(-0.9, 1.3), ha="center", va="bottom",
                arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    ax.set_xlim(-3.2, 4.4)
    ax.set_ylim(-1.4, 2.0)
    ax = axes[1]
    ax.set_title("How far the air follows a kink")
    delta = np.linspace(0, 45, 181)
    ax.plot(delta, delta, color=INK, linewidth=1.0, linestyle=(0, (4, 3)), label="thin-airfoil theory")
    ax.plot(delta, delta * (1 + (delta / KINK_FOLLOWED) ** 4) ** -0.25, color=BLUE, label="the model")
    measured = [(10, 0.98), (20, 0.72), (30, 0.55), (40, 0.48)]
    ax.plot([d for d, _ in measured], [d * s for d, s in measured], "s", ms=5, mfc="none", mec=ORANGE, mew=1.6,
            label="plain flaps (Torenbeek)")
    six = 6 * (1 + (6 / KINK_FOLLOWED) ** 4) ** -0.25
    mark(ax, 6, six, f"bend of the dart:\n6° → {six:.2f}°", dx=18, dy=-10, va="center")
    ax.set_xlabel("kink ϑ (degrees)")
    ax.set_ylabel("angle the air turns by (degrees)")
    ax.set_xlim(0, 45)
    ax.set_ylim(0, 30)
    ax.legend(loc="upper left")
    fig.tight_layout()
    save(fig, "kink.svg")


def beam():
    fig, axes = plt.subplots(1, 2, figsize=(7.6, 3.6), gridspec_kw={"width_ratios": [1.5, 1.0]})
    ax = axes[0]
    bare(ax)
    ax.set_title("A part that hangs from a fold line, as a beam")
    span = 4.0
    x = np.linspace(0, span, 60)
    hinge_turn = 0.07
    sag = hinge_turn * x + 0.012 * x**2 * (6 * span**2 - 4 * span * x + x**2) / span**2 / 3
    ax.plot([0, span + 0.3], [0, 0], color=INK, linewidth=0.9, linestyle=(0, (4, 3)))
    ax.plot(x, sag, color=BLUE, linewidth=2.6, solid_capstyle="round")
    ax.plot([-0.9, 0], [0, 0], color=INK, linewidth=2.6, solid_capstyle="round")
    ax.plot([0], [0], "o", ms=8, mfc="none", mec=ORANGE, mew=2)
    ax.annotate("fold line: a hinge with\nthe spring of the crease", (0, 0.05), xytext=(-0.95, 0.75), va="bottom", ha="left",
                arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    ax.text(-0.95, -0.15, "rest of\nthe plane", va="top", ha="left")
    for k in range(8):
        px = 0.5 + k * 0.47
        py = np.interp(px, x, sag)
        arrow(ax, (px, py - 0.75), (px, py - 0.08), AQUA, width=1.0, scale=8)
    ax.text(2.3, -0.82, "air pressure, less the inertia of the paper", ha="center", va="top")
    for k in range(1, 12):
        px = k * span / 12
        py = np.interp(px, x, sag)
        ax.plot([px, px], [py - 0.07, py + 0.07], color=INK, linewidth=0.8)
    ax.annotate("stations", (2.0, np.interp(2.0, x, sag) + 0.08), xytext=(2.6, 1.0), ha="center", va="bottom",
                arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    ax.annotate("", (span + 0.2, 0), (span + 0.2, sag[-1]), arrowprops={"arrowstyle": "<->", "color": INK, "linewidth": 0.8})
    ax.text(span + 0.3, sag[-1] / 2, "sag", va="center")
    ax.text(span, sag[-1] + 0.12, "turn φ", ha="center", va="bottom")
    ax.set_xlim(-1.05, 4.9)
    ax.set_ylim(-1.3, 1.6)
    ax = axes[1]
    bare(ax)
    ax.set_title("Three layers, two bounds")
    for row, (name, gap) in enumerate([("loose: each bends about\nits own middle, 3 · B", 0.16),
                                       ("glued: they bend as one,\n3³ · B = 27 · B", 0.0)]):
        base = 1.6 - row * 1.7
        for layer in range(3):
            y = base + layer * (0.14 + gap)
            ax.add_patch(Polygon([(0, y), (2.6, y), (2.6, y + 0.12), (0, y + 0.12)], closed=True, facecolor=BLUE, alpha=0.3,
                                 edgecolor=INK, linewidth=0.8))
            if gap > 0:
                ax.plot([0, 2.6], [y + 0.06, y + 0.06], color=ORANGE, linewidth=1.0, linestyle=(0, (4, 2)))
        if gap == 0:
            ax.plot([0, 2.6], [base + 0.2, base + 0.2], color=ORANGE, linewidth=1.0, linestyle=(0, (4, 2)))
        ax.text(0, base - 0.12, name, va="top", ha="left")
    ax.plot([], [], color=ORANGE, linewidth=1.0, linestyle=(0, (4, 2)), label="line without stretch")
    ax.legend(loc="lower left", bbox_to_anchor=(-0.03, -0.1))
    ax.set_xlim(-0.2, 3.1)
    ax.set_ylim(-1.55, 2.5)
    fig.tight_layout()
    save(fig, "beam.svg")


def spiral(ax, centre, radius, turns=2.2, color=ORANGE, flip=1):
    t = np.linspace(0, turns * 2 * math.pi, 120)
    r = radius * t / t[-1]
    ax.plot(centre[0] + flip * r * np.cos(t), centre[1] + r * np.sin(t), color=color, linewidth=1.1)


def left_out():
    fig, axes = plt.subplots(2, 3, figsize=(7.6, 5.0))
    for ax in axes.flat:
        bare(ax)
        ax.set_xlim(-2.2, 2.2)
        ax.set_ylim(-1.6, 1.5)
    note = {"ha": "center", "va": "top", "fontsize": 9.5}
    # 1. The wings flex up under their load.
    ax = axes[0, 0]
    ax.set_title("Wings flex under load")
    ax.plot([-1.9, 0, 1.9], [0.25, 0.25, 0.25], color=INK, linewidth=1.0, linestyle=(0, (4, 3)))
    x = np.linspace(0, 1.9, 30)
    for sign in (-1, 1):
        ax.plot(sign * x, 0.25 + 0.16 * x**2, color=BLUE, linewidth=2.4, solid_capstyle="round")
        arrow(ax, (sign * 1.3, 0.72), (sign * 1.3, 1.3), AQUA, width=1.1, scale=9)
    ax.plot([0, 0], [0.25, -0.75], color=BLUE, linewidth=2.4, solid_capstyle="round")
    ax.text(0, -0.9, "from behind: more dihedral\nunder a hard throw", **note)
    # 2. Leading-edge vortices on a swept wing.
    ax = axes[0, 1]
    ax.set_title("Leading-edge vortices")
    ax.add_patch(Polygon([(1.9, 0.35), (-1.7, 1.4), (-1.7, -0.7)], closed=True, facecolor=BLUE, alpha=0.2, edgecolor="none"))
    for sign in (-1, 1):
        for s, radius in ((0.35, 0.10), (0.6, 0.17), (0.85, 0.24)):
            spiral(ax, (1.9 - 3.6 * s, 0.35 + sign * 0.72 * s * 1.05), radius, flip=sign)
    ax.text(0, -0.9, "from above: the air rolls up\nover the swept edges", **note)
    # 3. Camber.
    ax = axes[0, 2]
    ax.set_title("Curved paper (camber)")
    x = np.linspace(-1.8, 1.8, 40)
    ax.plot(x, 0.3 + 0 * x, color=INK, linewidth=1.0, linestyle=(0, (4, 3)))
    ax.plot(x, 0.3 + 0.3 * (1 - (x / 1.8) ** 2), color=BLUE, linewidth=2.4, solid_capstyle="round")
    ax.annotate("", (0, 0.3), (0, 0.6), arrowprops={"arrowstyle": "<->", "color": INK, "linewidth": 0.8})
    ax.text(0.0, 0.78, "height h, chord c", ha="center", va="bottom", fontsize=9.5)
    ax.text(0, -0.9, "from the side: zero lift\nat α = −2h/c, not at 0", **note)
    # 4. Ground effect.
    ax = axes[1, 0]
    ax.set_title("Ground effect")
    ax.plot([-2.1, 2.1], [0.2, 0.2], color=INK, linewidth=1.6)
    ax.plot([-1.3, 1.3], [0.85, 0.85], color=BLUE, linewidth=2.4, solid_capstyle="round")
    ax.plot([-1.3, 1.3], [-0.45, -0.45], color=INK, linewidth=1.0, linestyle=(0, (4, 3)))
    for sign in (-1, 1):
        spiral(ax, (sign * 1.3, 0.85), 0.28, flip=sign)
        spiral(ax, (sign * 1.3, -0.45), 0.28, flip=-sign, color=INK)
    ax.annotate("", (1.9, 0.2), (1.9, 0.85), arrowprops={"arrowstyle": "<->", "color": INK, "linewidth": 0.8})
    ax.text(2.0, 0.52, "h", va="center", fontsize=9.5)
    ax.text(0, -0.9, "from behind: the floor acts\nlike a mirrored wing", **note)
    # 5. A blunt folded leading edge with a separation bubble.
    ax = axes[1, 1]
    ax.set_title("Blunt folded edge")
    for layer in range(4):
        y = 0.3 + layer * 0.11
        ax.plot([-1.9, 1.2 - 0.25 * (3 - layer) * (layer > 0)], [y, y], color=BLUE, linewidth=2.2, solid_capstyle="butt")
    ax.plot([-1.9, 1.2], [0.19, 0.19], color=BLUE, linewidth=2.2, solid_capstyle="butt")
    t = np.linspace(0, math.pi, 40)
    ax.plot(1.2 - 1.1 * (1 - np.cos(t)) / 2 * 1.5, 0.68 + 0.3 * np.sin(t), color=ORANGE, linewidth=1.3)
    arrow(ax, (2.1, 1.05), (1.4, 0.85), AQUA, width=1.1)
    ax.text(-0.2, 1.05, "bubble", ha="center", va="bottom", fontsize=9.5)
    ax.text(0, -0.9, "from the side: the flow leaves\nthe edge and comes back", **note)
    # 6. Layers that open.
    ax = axes[1, 2]
    ax.set_title("Layers that open")
    ax.plot([-1.8, -0.14], [1.0, 1.0], color=BLUE, linewidth=2.4, solid_capstyle="round")
    ax.plot([0.14, 1.8], [1.0, 1.0], color=BLUE, linewidth=2.4, solid_capstyle="round")
    ax.plot([-0.14, 0, 0.14], [1.0, -0.6, 1.0], color=BLUE, linewidth=2.4, solid_capstyle="round", solid_joinstyle="round")
    ax.plot([0, 0], [1.0, -0.6], color=INK, linewidth=1.0, linestyle=(0, (4, 3)))
    ax.text(0, -0.9, "from behind: the two sides\nof the keel spread", **note)
    fig.tight_layout()
    save(fig, "left_out.svg")


def throw_picture():
    fig, ax = plt.subplots(figsize=(7.6, 3.5))
    bare(ax)
    # The hall, not to scale; the throw at the left.
    ax.plot([-1.2, 9.8], [0, 0], color=INK, linewidth=1.6)
    ax.plot([0, 0], [0, 0.25], color=INK, linewidth=1.2)
    ax.text(0, -0.15, "throw line\nX = 0", ha="center", va="top")
    arrow(ax, (0, 0), (9.6, 0), BLUE)
    ax.text(9.6, 0.12, "+X  downrange", ha="right", va="bottom")
    arrow(ax, (0, 0), (0, 3.6), BLUE)
    ax.text(-0.12, 3.6, "+Y  up", ha="right", va="top")
    ax.text(5.6, 0.75, "+Z: to the thrower's right,\ntoward the viewer", ha="left", va="bottom")
    origin = np.array((2.2, 1.8))
    ax.plot([0, origin[0]], [origin[1], origin[1]], color=INK, linewidth=0.7, linestyle=(0, (2, 3)))
    ax.annotate("", (1.1, 0), (1.1, 1.8), arrowprops={"arrowstyle": "<->", "color": INK, "linewidth": 0.8})
    ax.text(1.22, 0.75, "release\nheight", ha="left", va="center")
    elevation, pitch = 22.0, 16.0
    ax.plot([origin[0], origin[0] + 3.6], [origin[1], origin[1]], color=INK, linewidth=0.7, linestyle=(0, (4, 4)))
    head, _ = ray(ax, origin, elevation, 3.0, color=ORANGE)
    ax.text(head[0] + 0.1, head[1], "velocity, speed V", ha="left", va="center")
    head, _ = ray(ax, origin, elevation + pitch, 3.0, color=BLUE)
    ax.text(head[0] + 0.1, head[1] + 0.05, "body +x", ha="left", va="bottom")
    outline = turned(SIDE_OUTLINE, elevation + pitch, scale=0.0052, shift=origin)
    ax.add_patch(Polygon(outline, closed=True, facecolor=BLUE, alpha=0.25, edgecolor="none"))
    arc(ax, tuple(origin), 1.7, 0, elevation, "elevation", at=elevation / 2, offset=1.42)
    arc(ax, tuple(origin), 2.4, elevation, elevation + pitch, "", at=elevation + pitch / 2)
    ax.annotate("pitch offset", (origin[0] + 2.4 * math.cos(math.radians(31)), origin[1] + 2.4 * math.sin(math.radians(31))),
                xytext=(6.1, 3.45), ha="left", va="center", arrowprops={"arrowstyle": "-", "color": INK, "linewidth": 0.8})
    ax.plot([origin[0]], [origin[1]], "o", ms=6, color=ORANGE, zorder=6)
    ax.set_xlim(-1.4, 10.0)
    ax.set_ylim(-0.75, 4.1)
    save(fig, "throw.svg")


if __name__ == "__main__":
    frames()
    angles()
    throw_picture()
    lattice()
    horseshoe()
    normal_force()
    blend()
    centre_of_pressure()
    polar()
    glide()
    trim_picture()
    phugoid()
    trajectory()
    release_error()
    kink()
    beam()
    left_out()
