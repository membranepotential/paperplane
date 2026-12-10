# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Draws the figures of docs/folding/model.md from data.json.

Run it in this folder:  uv run make_figures.py

data.json holds numbers that the fold engine computed; dump.rs writes it
(see the head of that file). The pictures are drawn from those numbers.
Four small pictures are sketches instead, and say so in the picture or in
the function that draws them: the tear rule and the moved line (numbers of
two tests in crates/paper-fold/tests/folding.rs), and the two slivers and
the section of the blocked fold (not to scale).
"""

from __future__ import annotations

import json
import math
from pathlib import Path

HERE = Path(__file__).parent
DATA = json.loads((HERE / "data.json").read_text())

# Mid-tone colours that read on a light and on a dark page.
INK = "#8a96a8"  # text and outlines
FRONT = "#5d9bd3"  # the front of the paper
BACK = "#d6a03c"  # the back of the paper
LINE = "#c96bb0"  # the line of a step, an axis
VALLEY = "#4f8fd6"
MOUNTAIN = "#e0685a"
MOVES = "#52b17e"  # paper that moves
STOP = "#e3963b"  # what refuses a fold
FLAPS = ["#52b17e", "#c96bb0", "#e3963b", "#4f8fd6"]
FONT = "font-family=\"Inter, 'Helvetica Neue', Arial, sans-serif\""


def f(x: float) -> str:
    return f"{x:.2f}".rstrip("0").rstrip(".")


class Svg:
    """A list of SVG elements with a transparent background."""

    def __init__(self, width: float, height: float, title: str):
        self.width, self.height, self.title = width, height, title
        self.parts: list[str] = []

    def add(self, element: str) -> None:
        self.parts.append(element)

    def polygon(self, points, fill="none", stroke=INK, opacity=1.0, width=1.0, dash=None, stroke_opacity=1.0):
        pts = " ".join(f"{f(x)},{f(y)}" for x, y in points)
        dash_attr = f' stroke-dasharray="{dash}"' if dash else ""
        self.add(
            f'<polygon points="{pts}" fill="{fill}" fill-opacity="{f(opacity)}" stroke="{stroke}" '
            f'stroke-opacity="{f(stroke_opacity)}" stroke-width="{f(width)}" stroke-linejoin="round"{dash_attr}/>'
        )

    def line(self, a, b, stroke=INK, width=1.0, dash=None, opacity=1.0, cap="round"):
        dash_attr = f' stroke-dasharray="{dash}"' if dash else ""
        self.add(
            f'<line x1="{f(a[0])}" y1="{f(a[1])}" x2="{f(b[0])}" y2="{f(b[1])}" stroke="{stroke}" '
            f'stroke-width="{f(width)}" stroke-opacity="{f(opacity)}" stroke-linecap="{cap}"{dash_attr}/>'
        )

    def arrow(self, a, b, stroke=INK, width=1.4, head=7.0, dash=None):
        self.line(a, b, stroke, width, dash)
        dx, dy = b[0] - a[0], b[1] - a[1]
        length = math.hypot(dx, dy) or 1.0
        ux, uy = dx / length, dy / length
        left = (b[0] - head * ux + head * 0.45 * uy, b[1] - head * uy - head * 0.45 * ux)
        right = (b[0] - head * ux - head * 0.45 * uy, b[1] - head * uy + head * 0.45 * ux)
        self.polygon([b, left, right], fill=stroke, stroke=stroke, width=0.6)

    def circle(self, c, r, fill=INK, stroke="none", width=1.0, opacity=1.0):
        self.add(
            f'<circle cx="{f(c[0])}" cy="{f(c[1])}" r="{f(r)}" fill="{fill}" fill-opacity="{f(opacity)}" '
            f'stroke="{stroke}" stroke-width="{f(width)}"/>'
        )

    def path(self, d, stroke=INK, width=1.0, fill="none", dash=None):
        dash_attr = f' stroke-dasharray="{dash}"' if dash else ""
        self.add(f'<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{f(width)}"{dash_attr}/>')

    def arc(self, c, r, start, end, stroke=INK, width=1.2):
        """An arc about `c` from angle `start` to `end`, in degrees, counter-clockwise on the page."""
        a = (c[0] + r * math.cos(math.radians(start)), c[1] - r * math.sin(math.radians(start)))
        b = (c[0] + r * math.cos(math.radians(end)), c[1] - r * math.sin(math.radians(end)))
        large = 1 if abs(end - start) > 180 else 0
        sweep = 0 if end > start else 1
        self.path(f"M {f(a[0])} {f(a[1])} A {f(r)} {f(r)} 0 {large} {sweep} {f(b[0])} {f(b[1])}", stroke, width)

    def text(self, at, text, size=12, fill=INK, anchor="start", weight="normal", italic=False):
        style = ' font-style="italic"' if italic else ""
        text = text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
        self.add(
            f'<text x="{f(at[0])}" y="{f(at[1])}" font-size="{size}" fill="{fill}" text-anchor="{anchor}" '
            f'font-weight="{weight}"{style} {FONT}>{text}</text>'
        )

    def save(self, name: str) -> None:
        body = "\n  ".join(self.parts)
        text = (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {f(self.width)} {f(self.height)}" '
            f'width="{f(self.width)}" height="{f(self.height)}" role="img">\n'
            f"  <title>{self.title}</title>\n  {body}\n</svg>\n"
        )
        (HERE / name).write_text(text)
        print(f"{name}: {self.width:.0f} by {self.height:.0f}")


class View:
    """Maps model coordinates in metres, y up, to the page."""

    def __init__(self, origin, scale, flip_y=False):
        self.origin, self.scale, self.flip_y = origin, scale, flip_y

    def __call__(self, p):
        y = -p[1] if self.flip_y else p[1]
        return (self.origin[0] + p[0] * self.scale, self.origin[1] - y * self.scale)

    def all(self, points):
        return [self(p) for p in points]


def add(a, b, k=1.0):
    return (a[0] + k * b[0], a[1] + k * b[1])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1]


def perp(d):
    """The direction turned by +90°: the left normal of a directed line."""
    return (-d[1], d[0])


def signed_distance(line, p):
    return dot(perp(line["dir"]), sub(p, line["point"]))


def reflect(line, p):
    return add(p, perp(line["dir"]), -2.0 * signed_distance(line, p))


def clip_line(line, box, margin=0.0):
    """The part of a line inside the rectangle `box` = (x0, y0, x1, y1), as two points."""
    (px, py), (dx, dy) = line["point"], line["dir"]
    x0, y0, x1, y1 = box[0] - margin, box[1] - margin, box[2] + margin, box[3] + margin
    lo, hi = -1e9, 1e9
    for p, d, a, b in ((px, dx, x0, x1), (py, dy, y0, y1)):
        if abs(d) < 1e-12:
            continue
        t0, t1 = (a - p) / d, (b - p) / d
        lo, hi = max(lo, min(t0, t1)), min(hi, max(t0, t1))
    return add(line["point"], line["dir"], lo), add(line["point"], line["dir"], hi)


def centroid(points):
    area = cx = cy = 0.0
    for i, a in enumerate(points):
        b = points[(i + 1) % len(points)]
        cross = a[0] * b[1] - a[1] * b[0]
        area += cross
        cx += (a[0] + b[0]) * cross
        cy += (a[1] + b[1]) * cross
    return (cx / (3 * area), cy / (3 * area))


def bounds(points):
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    return min(xs), min(ys), max(xs), max(ys)


def split_polygon(points, line):
    """The parts of a convex polygon on the left and on the right of a line."""
    left, right = [], []
    for i, a in enumerate(points):
        b = points[(i + 1) % len(points)]
        da, db = signed_distance(line, a), signed_distance(line, b)
        if da >= -1e-9:
            left.append(a)
        if da <= 1e-9:
            right.append(a)
        if (da > 1e-9 and db < -1e-9) or (da < -1e-9 and db > 1e-9):
            cut = add(a, sub(b, a), da / (da - db))
            left.append(cut)
            right.append(cut)
    return left, right


def facet_fill(facet):
    return BACK if facet["placement"]["mirrored"] else FRONT


def draw_packet(svg, view, packet, opacity=0.3, outline=INK, width=0.9):
    """The facets of a packet as they lie, bottom to top: where layers lie on each other the colour deepens."""
    for facet in packet["facets"]:
        svg.polygon(view.all(facet["on_packet"]), fill=facet_fill(facet), opacity=opacity, stroke=outline, width=width)


def packet_bounds(packet):
    return bounds([p for facet in packet["facets"] for p in facet["on_packet"]])


def draw_step_line(svg, view, line, box, margin=0.012, label=None, color=LINE):
    a, b = clip_line(line, box, margin)
    svg.arrow(view(a), view(b), stroke=color, width=1.8, head=8)
    if label:
        svg.text(add(view(b), (6, 4)), label, fill=color, size=12)


def legend_swatch(svg, at, fill, label, opacity=0.45, stroke=INK):
    svg.polygon([at, add(at, (16, 0)), add(at, (16, 12)), add(at, (0, 12))], fill=fill, opacity=opacity, stroke=stroke)
    svg.text(add(at, (22, 11)), label)


def legend_line(svg, at, stroke, label, dash=None, width=2.0):
    svg.line(add(at, (0, 6)), add(at, (26, 6)), stroke=stroke, width=width, dash=dash)
    svg.text(add(at, (32, 11)), label)


DASH_VALLEY = "7 4"
DASH_MOUNTAIN = "9 3 2 3"

DART = DATA["dart"]
SHEET = (0.0, 0.0, DART["paper"]["width"], DART["paper"]["height"])
SHEET_CORNERS = [(0, 0), (SHEET[2], 0), (SHEET[2], SHEET[3]), (0, SHEET[3])]


def mm(x: float, digits=1) -> str:
    return f"{x * 1000:.{digits}f}"


# ---------------------------------------------------------------- geometry


def fig_split():
    """The sheet cut by the line of step 1 of the dart."""
    svg = Svg(560, 470, "A convex polygon split by a directed line")
    view = View((120, 425), 1250)
    line = DART["steps"][1]["line"]
    left, right = split_polygon(SHEET_CORNERS, line)
    svg.polygon(view.all(right), fill=FRONT, opacity=0.28)
    svg.polygon(view.all(left), fill=MOVES, opacity=0.45)
    a, b = clip_line(line, SHEET, 0.03)
    svg.arrow(view(a), view(b), stroke=LINE, width=2, head=9)
    svg.text(add(view(b), (8, 2)), "line ℓ, direction d", fill=LINE)
    cuts = [p for p in left if abs(signed_distance(line, p)) < 1e-9]
    for cut in cuts:
        svg.circle(view(cut), 4, fill=LINE)
    svg.text(add(view(cuts[0]), (-10, 4)), f"cut ({mm(cuts[0][0], 0)}, {mm(cuts[0][1], 0)})", anchor="end")
    svg.text(add(view(cuts[1]), (12, 18)), f"cut ({mm(cuts[1][0], 0)}, {mm(cuts[1][1], 0)})")
    # The left normal at the stored point of the line.
    p = line["point"]
    n = perp(line["dir"])
    tip = add(p, n, 0.03)
    svg.arrow(view(p), view(tip), stroke=MOVES, width=1.8)
    svg.text(add(view(tip), (9, 6)), "n", fill=MOVES, weight="700", size=14)
    svg.circle(view(p), 3.2, fill=LINE)
    # Two sample points with their signed distances.
    for q, anchor, shift in (((0.0, 0.297), "end", (-8, 4)), ((0.16, 0.12), "start", (8, 4))):
        distance = signed_distance(line, q)
        foot = add(q, n, -distance)
        svg.line(view(q), view(foot), stroke=INK, dash="3 3")
        svg.circle(view(q), 3.2)
        svg.text(add(view(q), shift), f"s = {distance * 1000:+.1f} mm", anchor=anchor)
    svg.text((112, 104), "left part", fill=MOVES, weight="600", anchor="end")
    svg.text((112, 120), "s > 0", fill=MOVES, anchor="end")
    svg.text(view((0.105, 0.03)), "right part, s < 0", anchor="middle", weight="600")
    svg.text(add(view((0, 0)), (0, 18)), "(0, 0)", anchor="middle")
    svg.text(add(view((0.21, 0)), (0, 18)), "(210, 0)", anchor="middle")
    svg.text(add(view((0.21, 0.297)), (8, 4)), "(210, 297)")
    svg.text((400, 150), "n: the left normal of ℓ", fill=MOVES)
    svg.text((400, 168), "s: signed distance")
    svg.text((400, 186), "coordinates in mm")
    svg.save("split.svg")


def fig_reflection():
    """The top left corner of the sheet mirrored across the line of step 1."""
    svg = Svg(560, 330, "Reflection of a point across a line")
    view = View((60, 300), 2200)
    line = DART["steps"][1]["line"]
    shift = lambda p: (p[0], p[1] - 0.17)
    a, b = clip_line(line, (0.0, 0.18, 0.125, 0.3))
    svg.arrow(view(shift(a)), view(shift(b)), stroke=LINE, width=2, head=9)
    svg.text(add(view(shift(b)), (8, 6)), "ℓ", fill=LINE, size=14)
    p = (0.0, 0.297)
    image = reflect(line, p)
    n = perp(line["dir"])
    s = signed_distance(line, p)
    foot = add(p, n, -s)
    svg.line(view(shift(p)), view(shift(image)), stroke=INK, dash="4 3")
    svg.circle(view(shift(p)), 4, fill=MOVES)
    svg.circle(view(shift(image)), 4, fill=FRONT)
    svg.circle(view(shift(foot)), 3)
    svg.text(add(view(shift(p)), (10, -6)), f"p = ({mm(p[0], 0)}, {mm(p[1], 0)})", fill=MOVES)
    svg.text(add(view(shift(image)), (10, 16)), f"p′ = ({mm(image[0], 0)}, {mm(image[1], 0)})", fill=FRONT)
    svg.text(add(view(shift(foot)), (16, 4)), "foot p − s·n")
    # d and n at the stored point of the line.
    q = line["point"]
    svg.arrow(view(shift(q)), view(shift(add(q, line["dir"], 0.03))), stroke=LINE, width=2)
    svg.arrow(view(shift(q)), view(shift(add(q, n, 0.03))), stroke=MOVES, width=2)
    svg.circle(view(shift(q)), 3.5, fill=LINE)
    svg.text(add(view(shift(add(q, line["dir"], 0.03))), (8, 14)), "d", fill=LINE, size=14, weight="600")
    svg.text(add(view(shift(add(q, n, 0.03))), (-12, -4)), "n", fill=MOVES, size=14, weight="600")
    svg.text(add(view(shift(q)), (10, 16)), f"q = ({mm(q[0], 2)}, {mm(q[1], 2)})", fill=LINE)
    middle = add(p, n, -s / 2)
    svg.text(add(view(shift(middle)), (-10, 16)), f"s = {mm(s, 2)} mm", anchor="end")
    svg.text((380, 40), "p′ = p − 2·s·n", size=14, weight="600")
    svg.text((380, 62), "s = n · (p − q)")
    svg.text((380, 84), f"d = ({line['dir'][0]:.4f}, {line['dir'][1]:.4f})")
    svg.text((380, 104), f"n = ({n[0]:.4f}, {n[1]:.4f})")
    svg.text((380, 124), "coordinates in mm")
    svg.save("reflection.svg")


def fig_landmarks():
    """The landmarks of the sheet after step 0 and the four line constructions."""
    packet = DART["steps"][0]["after"]
    svg = Svg(900, 400, "Landmarks and the four constructions of a line")
    scale = 760
    panels = [(40, "landmarks"), (250, "Through(a, b)"), (420, "PointOnto"), (590, "EdgeOnto"), (760, "Free")]
    kinds = {
        "SheetCorner": (INK, 4.5, "corner of the sheet"),
        "CreaseEnd": (LINE, 4.5, "end of a crease"),
        "CreaseCrossing": (MOUNTAIN, 4.5, "crossing of creases"),
        "EdgeMidpoint": (FRONT, 3.5, "middle on the edge"),
        "CreaseMidpoint": (BACK, 3.5, "middle on a crease"),
    }

    def sheet(x, title):
        view = View((x, 290), scale * (0.62 if x > 100 else 0.8))
        svg.polygon(view.all(SHEET_CORNERS), fill=FRONT, opacity=0.18)
        svg.text((x, 34), title, weight="600", size=13)
        return view

    view = sheet(panels[0][0], "13 landmarks after step 0")
    svg.line(view((0.105, 0)), view((0.105, 0.297)), stroke=INK, dash="2 4")
    seen = set()
    for landmark in packet["landmarks"]:
        colour, radius, _ = kinds[landmark["kind"]]
        svg.circle(view(landmark["point"]), radius, fill=colour)
        seen.add(landmark["kind"])
    y = 312
    for kind, (colour, radius, label) in kinds.items():
        if kind in seen:
            svg.circle((48, y), radius, fill=colour)
            svg.text((60, y + 4), label)
            y += 18

    def moving_side(view, line, colour=MOVES):
        left, _ = split_polygon(SHEET_CORNERS, line)
        if len(left) > 2:
            svg.polygon(view.all(left), fill=colour, opacity=0.4, stroke="none")

    def point(view, p, label, colour, shift=(7, -6), anchor="start"):
        svg.circle(view(p), 4, fill=colour)
        svg.text(add(view(p), shift), label, fill=colour, anchor=anchor, weight="600")

    # Through: the line of steps 0 and 5.
    view = sheet(panels[1][0], panels[1][1])
    through = DART["steps"][5]["line"]
    moving_side(view, through)
    draw_step_line(svg, view, through, SHEET)
    point(view, (0.105, 0.0), "a", LINE, (8, -6))
    point(view, (0.105, 0.297), "b", LINE, (8, 14))
    svg.text((panels[1][0], 318), "directed from a to b")
    svg.text((panels[1][0], 334), "left side moves")

    # PointOnto: the top left corner onto the centre line.
    view = sheet(panels[2][0], panels[2][1])
    moving, target = (0.0, 0.297), (0.105, 0.192)
    middle = ((moving[0] + target[0]) / 2, (moving[1] + target[1]) / 2)
    d = perp(sub(target, moving))
    length = math.hypot(*d)
    bisector = {"point": middle, "dir": (d[0] / length, d[1] / length)}
    moving_side(view, bisector)
    draw_step_line(svg, view, bisector, SHEET)
    svg.line(view(moving), view(target), stroke=INK, dash="3 3")
    point(view, moving, "moving", MOVES, (4, -8))
    point(view, target, "target", FRONT, (8, 4))
    svg.text((panels[2][0], 318), "bisector of the two")
    svg.text((panels[2][0], 334), "points, moving on the left")

    # EdgeOnto: step 1 of the dart, with the bisector that is not taken.
    view = sheet(panels[3][0], panels[3][1])
    edge_onto = DART["steps"][1]["line"]
    moving_side(view, edge_onto)
    other = {"point": (0.105, 0.297), "dir": perp(edge_onto["dir"])}
    a, b = clip_line(other, SHEET, 0.0)
    svg.line(view(a), view(b), stroke=LINE, dash="2 4", width=1.4)
    draw_step_line(svg, view, edge_onto, SHEET)
    svg.line(view((0.0, 0.297)), view((0.105, 0.297)), stroke=MOVES, width=4)
    svg.line(view((0.105, 0.0)), view((0.105, 0.297)), stroke=FRONT, width=4)
    svg.text(add(view((0.0, 0.297)), (0, -8)), "moving edge", fill=MOVES, weight="600")
    svg.text(add(view((0.105, 0.05)), (6, 0)), "target edge", fill=FRONT, weight="600")
    svg.text((panels[3][0], 318), "of the two bisectors, the")
    svg.text((panels[3][0], 334), "one that lays edge on edge")
    svg.text((panels[3][0], 350), "(dotted: the other one)")

    # Free: a point of the packet and an angle.
    view = sheet(panels[4][0], panels[4][1])
    free = {"point": (0.06, 0.1), "dir": (math.cos(math.radians(30)), math.sin(math.radians(30)))}
    moving_side(view, free)
    draw_step_line(svg, view, free, SHEET)
    point(view, free["point"], "point", LINE, (-2, 18))
    c = view(free["point"])
    svg.line(c, add(c, (44, 0)), stroke=INK, dash="3 3")
    svg.arc(c, 30, 0, 30)
    svg.text(add(c, (36, -6)), "30°")
    svg.text((panels[4][0], 318), "packet coordinates,")
    svg.text((panels[4][0], 334), "angle from +x")
    svg.save("landmarks.svg")


def fig_snap():
    """A line that passes two corners closely is moved onto them.

    The numbers are those of the test
    `a_line_is_moved_onto_corners_only_if_it_stays_where_it_was_asked_for`
    in crates/paper-fold/tests/folding.rs: corners at (0, 100) and (210, 100) mm,
    the line through (0, 100.004) and (210, 99.996).
    """
    svg = Svg(720, 300, "A line moved onto two near corners")
    x0, x1, base, lift = 90, 630, 150, 9.0  # lift: px per micrometre
    over = 4.0 * (1 + 2 * 40 / (x1 - x0))  # how far the line is off, 40 px beyond a corner
    svg.polygon(
        [(x0 - 40, base - 10 * lift), (x1 + 40, base - 10 * lift), (x1 + 40, base + 10 * lift), (x0 - 40, base + 10 * lift)],
        fill=INK, opacity=0.08, stroke=INK, dash="2 5", width=0.8,
    )
    svg.text((x1 + 32, base - 10 * lift + 18), "± 10 µm: the finest detail δ", anchor="end")
    svg.line((x0, base), (x1, base), stroke=MOVES, width=2.2)
    svg.arrow((x0 - 40, base - over * lift), (x1 + 40, base + over * lift), stroke=LINE, width=1.8)
    svg.circle((x0, base), 5, fill=INK)
    svg.text((x0, base + 24), "corner (0, 100)")
    svg.circle((x1, base), 5, fill=INK)
    svg.text((x1, base - 14), "corner (210, 100)", anchor="end")
    svg.line((x0, base), (x0, base - 4 * lift), stroke=INK, dash="3 3")
    svg.line((x1, base), (x1, base + 4 * lift), stroke=INK, dash="3 3")
    svg.text((x0 + 8, base - 4 * lift - 14), "constructed line: 4 µm above this corner", fill=LINE)
    svg.text((x1 - 8, base + 4 * lift + 24), "4 µm below this one", fill=LINE, anchor="end")
    svg.text(((x0 + x1) / 2, base + 24), "moved line: through both corners", fill=MOVES, anchor="middle", weight="600")
    ratio = lift * 1000 / ((x1 - x0) / 210)
    svg.text((x0 - 40, 284), f"coordinates in mm; heights are drawn {ratio:.0f} times larger than widths")
    svg.save("snap.svg")


# ---------------------------------------------------------------- one step


def fig_fold_step():
    """Step 3 of the dart: the pieces that move, their mirror images, the layer order."""
    step = DART["steps"][3]
    before, after = DART["steps"][2]["after"], step["after"]
    svg = Svg(900, 470, "A fold step before and after, with the layer order")
    scale = 1150
    # Before, with the line and the moving pieces.
    view = View((40, 420), scale)
    svg.text((40, 30), "before: 3 facets, bottom to top A, B, C", weight="600", size=13)
    draw_packet(svg, view, before, opacity=0.3)
    for piece in step["moving"]:
        on_packet = [apply_iso(piece["from"], p) for p in piece["outline"]]
        svg.polygon(view.all(on_packet), fill=MOVES, opacity=0.5, stroke=MOVES, width=1.6)
    draw_step_line(svg, view, step["line"], SHEET, margin=0.0)
    svg.text((40, 446), "green: the pieces left of the line; they move", fill=MOVES)
    for name, at in {"A": (0.15, 0.1), "B": (0.07, 0.235), "C": (0.14, 0.235)}.items():
        svg.text(view(at), name, weight="700", size=14, anchor="middle")
    # After.
    view = View((330, 420), scale)
    svg.text((330, 30), "after: 5 facets", weight="600", size=13)
    draw_packet(svg, view, after, opacity=0.3)
    for piece in step["moving"]:
        landed = [apply_iso(piece["to"], p) for p in piece["outline"]]
        svg.polygon(view.all(landed), fill="none", stroke=MOVES, width=1.6)
    a, b = clip_line(step["line"], SHEET, 0.0)
    svg.line(view(a), view(b), stroke=LINE, width=1.4, dash="6 4")
    svg.text(add(view((0.105, 0.297)), (10, 4)), "nose (105, 297)")
    svg.text((330, 446), "green outline: where the mirrored pieces lie", fill=MOVES)
    # The layer order as a stack, from the facets of the packet after the step.
    x, base = 640, 420
    svg.text((x, 30), "layer order after the step", weight="600", size=13)
    notes = [
        "The two moved pieces are mirrored and",
        "their order is reversed: A lay under B,",
        "now B lies under A. A valley fold puts",
        "them on top of everything.",
    ]
    for index, note in enumerate(notes):
        svg.text((x, 56 + 16 * index), note)
    legend_swatch(svg, (x, 128), FRONT, "front of the paper faces up")
    legend_swatch(svg, (x, 150), BACK, "back faces up (mirrored placement)")
    names = {(): "A", (1,): "B", (2,): "C", (1, 3): "B", (3,): "A"}
    for index, facet in enumerate(after["facets"]):
        moved_by = facet["moved_by"]
        top = base - 34 * (index + 1)
        what = "moved" if 3 in moved_by else "stays"
        svg.polygon([(x, top), (x + 110, top), (x + 110, top + 28), (x, top + 28)], fill=facet_fill(facet), opacity=0.45)
        svg.text((x + 8, top + 19), f"{index}  {names[tuple(moved_by)]}, {what}", weight="600")
        svg.text((x + 118, top + 19), f"moved_by {moved_by}", size=11)
    svg.text((x, base + 16), "bottom", size=11)
    svg.text((x, base - 34 * len(after["facets"]) - 8), "top", size=11)
    svg.save("fold-step.svg")


def apply_iso(iso, p):
    c0, c1, t = iso["col0"], iso["col1"], iso["t"]
    return (c0[0] * p[0] + c1[0] * p[1] + t[0], c0[1] * p[0] + c1[1] * p[1] + t[1])


def section_band(panel, thickness, x=0.05):
    """The cut of a panel of the card with the plane x = `x`, as a band one paper thick, in (z, y)."""
    corners = [(c[2], c[1]) for c in panel["outline"] if abs(c[0] - x) < 1e-9]
    a, b = corners[0], corners[1]
    n = (panel["normal"][2], panel["normal"][1])
    half = thickness / 2
    return [add(a, n, -half), add(b, n, -half), add(b, n, half), add(a, n, half)], (a, b), n


def draw_section(svg, view, plane, thickness, colours=None, front_mark=True):
    """All panels of a card plane in section, to scale. The front of the paper gets a coloured edge."""
    for index, panel in enumerate(plane["panels"]):
        band, (a, b), n = section_band(panel, thickness)
        fill = colours[index] if colours else INK
        svg.polygon(view.all(band), fill=fill, opacity=0.4, stroke=INK, width=0.9)
        if front_mark:
            # `front` says which side faces along the normal.
            side = 1.0 if panel["front"] else -1.0
            half = thickness / 2 * side
            svg.line(view(add(a, n, half)), view(add(b, n, half)), stroke=FRONT, width=3)


def fig_valley_mountain():
    """One fold of a card, valley and mountain, pressed and opened, and the same paper turned over."""
    hinge = DATA["hinge"]
    t = 0.005
    svg = Svg(900, 440, "Valley and mountain folds in section, seen from both sides")
    scale = 1100
    columns = [(30, "valley", "180"), (250, "valley", "120"), (470, "mountain", "180"), (690, "mountain", "120")]
    titles = {
        ("valley", "180"): "valley, pressed flat",
        ("valley", "120"): "valley, hinge angle 120°",
        ("mountain", "180"): "mountain, pressed flat",
        ("mountain", "120"): "mountain, hinge angle 120°",
    }
    for x, name, angle in columns:
        plane = hinge[name]["angles"][angle]
        svg.text((x, 24), titles[(name, angle)], weight="600", size=13)
        draw_section(svg, View((x, 140), scale), plane, t)
        # The same paper seen from the other side: the section turned upside down.
        draw_section(svg, View((x, 330), scale, flip_y=True), plane, t)
        other = "mountain" if name == "valley" else "valley"
        svg.text((x, 284), "reads as", size=11)
        svg.text((x, 298), other, size=11, weight="600")
    svg.text((30, 60), "the viewer looks from above", size=12)
    svg.line((20, 236), (880, 236), stroke=INK, dash="2 5", width=0.8)
    svg.text((30, 258), "the same paper turned over", size=12)
    legend_line(svg, (560, 420), FRONT, "the front of the paper", width=3)
    svg.text((30, 431), "card 5 mm thick, in section and to scale; the flap is the 80 mm on the right", size=11)
    svg.save("valley-mountain.svg")


def fig_flaps():
    """The flaps that the wing fold of the dart, step 6, can choose from."""
    step = DART["steps"][6]
    before = DART["steps"][5]["after"]
    svg = Svg(900, 480, "The flaps on the moving side of the wing fold")
    scale = 1250
    # Left: the packet with the line.
    view = View((90 - 0.105 * scale, 440), scale)
    svg.text((30, 30), "the packet before step 6", weight="600", size=13)
    svg.text((30, 48), "8 facets, folded in half", size=12)
    draw_packet(svg, view, before, opacity=0.14)
    draw_step_line(svg, view, step["line"], (0.105, 0.0, 0.21, 0.297), margin=0.0)
    svg.text(add(view((0.19, 0.2)), (0, 0)), "left of", fill=MOVES, anchor="middle")
    svg.text(add(view((0.19, 0.2)), (0, 15)), "the line", fill=MOVES, anchor="middle")
    svg.text(view((0.112, 0.06)), "right", anchor="start")
    svg.text(add(view((0.105, 0.297)), (0, -8)), "nose", anchor="middle")
    svg.text(add(view((0.105, 0.14)), (-6, 0)), "centre fold", anchor="end", size=11)
    svg.line(view((0.105, 0)), view((0.105, 0.297)), stroke=INK, width=2.2)

    # Right: the same pieces on the sheet, coloured by flap.
    view = View((290, 440), scale)
    svg.text((290, 30), "the same paper on the sheet", weight="600", size=13)
    svg.text((290, 48), "left pieces coloured by flap, right pieces grey", size=12)
    line = step["line"]
    flap_of = {facet: number for number, flap in enumerate(step["flaps"]) for facet in flap}
    cuts = []
    for index, facet in enumerate(before["facets"]):
        # The line in the paper coordinates of this facet.
        inverse = invert_iso(facet["placement"])
        on_paper = {"point": apply_iso(inverse, line["point"]), "dir": apply_dir(inverse, line["dir"])}
        if facet["placement"]["mirrored"]:
            # A mirrored placement swaps the sides: the left of the line on
            # the packet is the right of its image on the paper.
            on_paper["dir"] = (-on_paper["dir"][0], -on_paper["dir"][1])
        left, right = split_polygon(facet["outline"], on_paper)
        if len(right) > 2:
            svg.polygon(view.all(right), fill=INK, opacity=0.12)
        if len(left) > 2:
            svg.polygon(view.all(left), fill=FLAPS[flap_of[index]], opacity=0.5)
            c = centroid(left)
            svg.text(add(view(c), (0, 4)), str(index), anchor="middle", size=11, weight="600")
            on_line = [p for p in left if abs(signed_distance(on_paper, p)) < 1e-9]
            if len(on_line) == 2:
                cuts.append(on_line)
    for a, b in cuts:
        svg.line(view(a), view(b), stroke=LINE, width=2.6)
    svg.line(view((0.105, 0)), view((0.105, 0.297)), stroke=INK, width=2.2)
    x, y = 575, 80
    for number, flap in enumerate(step["flaps"]):
        legend_swatch(svg, (x, y), FLAPS[number], f"flap {number}: facets {flap[0]} and {flap[1]}", opacity=0.5)
        y += 22
    legend_line(svg, (x, y), LINE, "the line of step 6 on each layer", width=2.6)
    notes = [
        "A flap is a set of left pieces that are",
        "joined along edges which do not lie on",
        "the line. Flaps are numbered from the",
        "top of the packet down.",
        "",
        "Flaps 1 and 3 are the tips of the corner",
        "flaps of steps 1 to 4. On the sheet the",
        "line bounds each of them on two sides:",
        "they hang on the rest only along the",
        "line, so they can stay behind.",
    ]
    y += 40
    for note in notes:
        svg.text((x, y), note)
        y += 16
    svg.text((x, y + 12), "Step 6 folds Only([0, 1]): the upper half.", fill=MOVES)
    svg.text((x, y + 28), "Step 7 then finds flaps 2 and 3 alone.", fill=MOVES)
    svg.save("flaps.svg")


def invert_iso(iso):
    c0, c1, t = iso["col0"], iso["col1"], iso["t"]
    # The inverse of an orthogonal matrix is its transpose.
    r0, r1 = (c0[0], c1[0]), (c0[1], c1[1])
    it = (-(c0[0] * t[0] + c0[1] * t[1]), -(c1[0] * t[0] + c1[1] * t[1]))
    return {"col0": r0, "col1": r1, "t": it}


def apply_dir(iso, d):
    c0, c1 = iso["col0"], iso["col1"]
    return (c0[0] * d[0] + c1[0] * d[1], c0[1] * d[0] + c1[1] * d[1])


def fig_rules():
    """One refused fold per rule, from the corpus programs."""
    refusals = DATA["refusals"]
    svg = Svg(900, 560, "Folds that the rules refuse")
    scale = 620

    def title(x, y, name, note):
        svg.text((x, y), name, weight="700", size=13, fill=STOP)
        svg.text((x, y + 16), note, size=12)

    # LineMissesPaper.
    r = refusals["refuse_line_misses_paper"]
    title(30, 28, "LineMissesPaper", "nothing lies on the left of the line")
    view = View((40, 260), scale * 0.9)
    draw_packet(svg, view, r["before"], opacity=0.3)
    shown = {"point": (0.29, 0.0), "dir": r["constructed"]["dir"]}
    a, b = clip_line(shown, (0.0, 0.0, 0.3, 0.297), 0.0)
    svg.arrow(view(a), view(b), stroke=LINE, width=1.8)
    svg.text(add(view((0.29, 0.15)), (8, 0)), f"x = {r['constructed']['point'][0] * 1000:.0f} mm", fill=LINE, size=11)
    svg.text(add(view((0.29, 0.15)), (8, 14)), "(drawn nearer)", fill=LINE, size=11)

    # Blocked.
    r = refusals["refuse_blocked"]
    title(330, 28, f"Blocked {{ by: {r['error'].split('by: ')[1].split(',')[0]} }}", "the upper layer lies on the flap")
    view = View((330 - 0.105 * scale * 0.9, 260), scale * 0.9)
    draw_packet(svg, view, r["before"], opacity=0.3)
    line = r["constructed"]
    left, _ = split_polygon(r["before"]["facets"][0]["on_packet"], line)
    svg.polygon(view.all(left), fill=MOVES, opacity=0.45, stroke=MOVES)
    draw_step_line(svg, view, line, (0.105, 0, 0.21, 0.297), margin=0.0)
    at = r["at"]["on_packet"]["point"]
    svg.circle(view(at), 5, fill=STOP)
    svg.text(add(view(at), (10, 4)), "at", fill=STOP, weight="600")
    # The section through the two layers, heights not to scale.
    sx, sy = 470, 150
    svg.text((sx, sy - 44), "section, not to scale", size=11)
    svg.line((sx, sy), (sx + 95, sy), stroke=FRONT, width=5)
    svg.line((sx, sy - 9), (sx + 95, sy - 9), stroke=BACK, width=5)
    svg.path(f"M {sx} {sy} A 4.5 4.5 0 0 1 {sx} {sy - 9}", stroke=INK, width=1.5)
    svg.line((sx + 55, sy), (sx + 95, sy), stroke=MOVES, width=5)
    svg.path(f"M {sx + 75} {sy + 8} C {sx + 110} {sy + 30} {sx + 120} {sy - 40} {sx + 70} {sy - 26}", stroke=STOP, width=1.5, dash="4 3")
    svg.text((sx, sy + 46), "valley: the flap must", size=11)
    svg.text((sx, sy + 60), "rise through facet 1", size=11)

    # TooThick, to scale.
    r = refusals["refuse_too_thick"]
    thick = r["paper"]["thickness"] * 1000
    title(620, 28, "TooThick { layers: 1 }", f"a 5 mm strip of card {thick:.0f} mm thick")
    px = 9.0  # pixels per millimetre
    bx, by = 640, 170
    svg.polygon([(bx, by), (bx + 26 * px, by), (bx + 26 * px, by + thick * px), (bx, by + thick * px)], fill=FRONT, opacity=0.4)
    svg.polygon([(bx, by), (bx + 5 * px, by), (bx + 5 * px, by + thick * px), (bx, by + thick * px)], fill=MOVES, opacity=0.55, stroke=MOVES)
    svg.line((bx + 5 * px, by - 40), (bx + 5 * px, by + thick * px + 14), stroke=LINE, width=1.8, dash="6 4")
    svg.text((bx + 5 * px + 6, by - 30), "fold line", fill=LINE)
    svg.line((bx, by + thick * px + 30), (bx + 5 * px, by + thick * px + 30), stroke=MOVES, width=1.5)
    svg.text((bx, by + thick * px + 46), "flap: 5 mm", fill=MOVES)
    svg.line((bx + 5 * px, by + thick * px + 62), (bx + 5 * px + 3 * thick * px, by + thick * px + 62), stroke=STOP, width=1.5)
    svg.text((bx + 5 * px, by + thick * px + 78), f"needs 3 · 1 · {thick:.0f} mm = {3 * thick:.0f} mm", fill=STOP)
    svg.text((bx + 26 * px, by + thick * px + 14), "section, to scale", size=11, anchor="end")

    # Sliver: a wedge of 1° folded over, then a line across it 0.2 mm above
    # its tip. The angles are drawn 20 times larger.
    r = refusals["refuse_sliver"]
    edge = r["at"]["on_packet"]["segment"][0]  # the far corner of the sliver, on the packet
    width_um = (edge[0] - edge[1] * math.tan(math.radians(1.0))) * 1e6
    title(30, 318, "Sliver", f"a cut through a wedge where it is {width_um:.1f} µm wide")
    ox, oy, top, cut = 60, 530, 160, 44
    fold, far = math.tan(math.radians(70)), math.tan(math.radians(50))
    svg.polygon([(ox, oy), (ox + 230, oy), (ox + 230, oy - top), (ox + top / fold, oy - top)], fill=FRONT, opacity=0.25)
    svg.polygon([(ox, oy), (ox + top / far, oy - top), (ox + top / fold, oy - top)], fill=BACK, opacity=0.45)
    svg.polygon([(ox, oy), (ox + cut / far, oy - cut), (ox + cut / fold, oy - cut)], fill=STOP, opacity=0.7, stroke=STOP)
    svg.arrow((ox - 30, oy - cut), (ox + 250, oy - cut), stroke=LINE, width=1.8)
    svg.text((ox + cut / far + 14, oy - cut - 10), f"the piece below the line: {width_um:.1f} µm wide", fill=STOP)
    svg.text((ox + 100, oy - 14), "0.2 mm above the corner", size=11)
    svg.text((ox + 96, oy - 136), "wedge of 1°, folded over", size=11)
    svg.text((ox - 30, oy + 20), "not to scale: the angles are drawn larger", size=11)

    # WouldTear: the numbers of the test `a_partial_flap_would_tear`:
    # the bottom 100 mm folded up, then a line x = 100 mm and only the
    # strip's part on its left.
    title(330, 318, "WouldTear", "a part of a flap, held by its own crease")
    view = View((340, 530), scale * 0.9)
    svg.polygon(view.all([(0, 0.1), (0.21, 0.1), (0.21, 0.297), (0, 0.297)]), fill=FRONT, opacity=0.3)
    svg.polygon(view.all([(0, 0.1), (0.21, 0.1), (0.21, 0.2), (0, 0.2)]), fill=BACK, opacity=0.35)
    svg.polygon(view.all([(0, 0.1), (0.1, 0.1), (0.1, 0.2), (0, 0.2)]), fill=MOVES, opacity=0.5, stroke=MOVES)
    svg.arrow(view((0.1, 0.08)), view((0.1, 0.31)), stroke=LINE, width=1.8)
    svg.line(view((0, 0.1)), view((0.1, 0.1)), stroke=STOP, width=4)
    svg.text(add(view((0.0, 0.1)), (0, 18)), "at: the strip's crease", fill=STOP, weight="600")
    svg.text(add(view((0.0, 0.1)), (0, 34)), "holds the moving part,", size=11)
    svg.text(add(view((0.0, 0.1)), (0, 48)), "and does not lie on the line", size=11)
    svg.text(view((0.11, 0.25)), "sheet", size=11)
    svg.text(view((0.11, 0.15)), "strip, stays", size=11)

    # Sliver by a moved line that would turn: refuse_snap_turns_line.
    title(620, 318, "Sliver (the line would turn)", "two corners 20 µm apart")
    cx, cy = 780, 450
    svg.circle((cx, cy), 5, fill=INK)
    svg.circle((cx - 70, cy), 5, fill=STOP)
    svg.text((cx + 8, cy + 18), "corner of the strip", size=11)
    svg.text((cx - 76, cy + 18), "tip of the flap", size=11, anchor="end", fill=STOP)
    angle = math.radians(160)
    svg.arrow((cx - 110 * math.cos(angle), cy + 110 * math.sin(angle)), (cx + 150 * math.cos(angle), cy - 150 * math.sin(angle)), stroke=LINE, width=1.8)
    svg.line((cx - 150, cy), (cx + 60, cy), stroke=MOVES, width=1.6, dash="6 4")
    svg.text((720, cy - 76), "asked: 160°, 7 µm", fill=LINE)
    svg.text((720, cy - 60), "beside the tip", fill=LINE)
    svg.text((620, cy + 44), "through both corners: 180°,", fill=MOVES)
    svg.text((620, cy + 60), "20° off, so it is refused", fill=MOVES)
    svg.text((620, cy + 84), "not to scale", size=11)
    svg.save("rules.svg")


# ---------------------------------------------------------------- mirror


def fig_mirror():
    """A pair on an open sheet (steps 1 and 2) and on a sheet folded in half (steps 6 and 7)."""
    svg = Svg(900, 490, "Mirrored pairs of folds on the sheet and on the packet")
    scale = 1150

    def mirror(view, label):
        svg.line(view((0.105, -0.012)), view((0.105, 0.309)), stroke=INK, width=1.4, dash="10 3 2 3")
        svg.text(add(view((0.105, 0.309)), (6, 8)), label, size=12)

    def crease_of(step):
        """The crease that a step made, on the sheet: edges between its moving pieces and the rest."""
        packet = DART["steps"][step]["after"]
        moved = [facet for facet in packet["facets"] if facet["moved_by"] and facet["moved_by"][-1] == step]
        rest = [facet for facet in packet["facets"] if not (facet["moved_by"] and facet["moved_by"][-1] == step)]
        segments = []
        for a in moved:
            for b in rest:
                shared = shared_edge(a["outline"], b["outline"])
                if shared:
                    segments.append(shared)
        return segments

    # (a) Open: the creases of steps 1 and 2 on the sheet.
    view = View((40, 420), scale)
    svg.text((40, 28), "(a) paper open across the mirror line", weight="600", size=13)
    svg.polygon(view.all(SHEET_CORNERS), fill=FRONT, opacity=0.18)
    mirror(view, "mirror line m")
    for step, colour in ((1, MOVES), (2, LINE)):
        for a, b in crease_of(step):
            svg.line(view(a), view(b), stroke=colour, width=3)
    svg.text(add(view((0.05, 0.245)), (-12, 14)), "step 1", fill=MOVES, weight="600", anchor="end")
    svg.text(add(view((0.16, 0.245)), (12, 14)), "step 2", fill=LINE, weight="600")
    svg.text((40, 456), "the creases are mirror images, both valley;", size=12)
    svg.text((40, 472), "on the packet: mirrored line, same direction", size=12)

    # (b) Folded in half: the creases of steps 6 and 7 on the sheet.
    view = View((330, 420), scale)
    svg.text((330, 28), "(b) paper folded in half along m", weight="600", size=13)
    svg.polygon(view.all(SHEET_CORNERS), fill=FRONT, opacity=0.18)
    mirror(view, "m")
    for step, colour in ((6, MOVES), (7, LINE)):
        for a, b in crease_of(step):
            svg.line(view(a), view(b), stroke=colour, width=3)
    svg.text(view((0.03, 0.06)), "step 6", fill=MOVES, weight="600", anchor="middle")
    svg.text(view((0.18, 0.06)), "step 7", fill=LINE, weight="600", anchor="middle")
    svg.text((330, 456), "the creases of steps 6 and 7 on the sheet:", size=12)
    svg.text((330, 472), "mirror images again", size=12)

    # (c) The same two folds on the packet: one line.
    view = View((640 - 0.105 * scale, 420), scale)
    svg.text((640, 28), "(c) steps 6 and 7 on the packet", weight="600", size=13)
    draw_packet(svg, view, DART["steps"][5]["after"], opacity=0.14)
    draw_step_line(svg, view, DART["steps"][6]["line"], (0.105, 0.0, 0.21, 0.297), margin=0.0)
    svg.line(view((0.105, 0)), view((0.105, 0.297)), stroke=INK, width=2.2)
    svg.text((770, 120), "one line for both:", size=12)
    svg.text((770, 138), "step 6 valley,", fill=MOVES, size=12, weight="600")
    svg.text((770, 154), "upper half", fill=MOVES, size=12)
    svg.text((770, 176), "step 7 mountain,", fill=LINE, size=12, weight="600")
    svg.text((770, 192), "lower half", fill=LINE, size=12)
    svg.text((640, 456), "the packet symmetry is the identity:", size=12)
    svg.text((640, 472), "same line, other flaps, other direction", size=12)
    svg.save("mirror-pair.svg")


def shared_edge(a, b, eps=1e-9):
    """The segment that two convex polygons share, if they share one."""
    for i, a1 in enumerate(a):
        a2 = a[(i + 1) % len(a)]
        length = math.hypot(a2[0] - a1[0], a2[1] - a1[1])
        along = ((a2[0] - a1[0]) / length, (a2[1] - a1[1]) / length)
        for j, b1 in enumerate(b):
            b2 = b[(j + 1) % len(b)]
            on_line = lambda p: abs(along[0] * (p[1] - a1[1]) - along[1] * (p[0] - a1[0])) < eps
            if not (on_line(b1) and on_line(b2)) or dot(sub(b2, b1), along) >= 0:
                continue
            t1, t2 = dot(sub(b1, a1), along), dot(sub(b2, a1), along)
            lo, hi = max(min(t1, t2), 0.0), min(max(t1, t2), length)
            if hi - lo > eps:
                return add(a1, along, lo), add(a1, along, hi)
    return None


# ---------------------------------------------------------------- shaping


def fig_hinge():
    """One valley fold of a card opened to several hinge angles, in section and to scale."""
    hinge = DATA["hinge"]["valley"]
    t = 0.005
    svg = Svg(900, 420, "A hinge in section: the flap turns about the upper face of the paper it hangs on")
    scale = 2300
    view = View((330 - 0.12 * scale, 330), scale)
    colours = {"180": INK, "120": BACK, "90": MOVES, "60": FRONT}
    rest = hinge["angles"]["90"]["panels"][0]
    band, _, _ = section_band(rest, t)
    svg.polygon(view.all(band), fill=INK, opacity=0.35)
    for angle in ("180", "120", "90", "60"):
        flap = hinge["angles"][angle]["panels"][1]
        band, (a, b), n = section_band(flap, t)
        svg.polygon(view.all(band), fill=colours[angle], opacity=0.4, stroke=colours[angle], width=1.2)
        far = max((a, b), key=lambda p: (p[0] - 0.12) ** 2 + p[1] ** 2)
        if angle == "180":
            svg.text(add(view(far), (-10, -10)), "α = 180°", weight="600", anchor="end")
        else:
            svg.text(add(view(far), (8, -6)), f"α = {angle}°", fill=colours[angle], weight="600")
    axis = view((0.12, 0.0))
    svg.circle(axis, 5, fill=LINE)
    svg.text(add(axis, (12, 22)), "axis: the crease line, at the", fill=LINE)
    svg.text(add(axis, (12, 38)), "height of the upper face", fill=LINE)
    svg.text(add(view((0.03, -0.0025)), (0, 30)), "paper that stays", size=12)
    svg.text(add(view((0.03, -0.0025)), (0, 46)), "(middle surface at −t/2)", size=11)
    # The turn of the 120° flap.
    svg.arc(axis, 60, 120, 180, stroke=BACK, width=1.4)
    svg.text(add(axis, (-78, -38)), "θ = 60°", fill=BACK, weight="600", anchor="end")
    svg.text((40, 30), "θ = 180° − α", size=14, weight="600")
    svg.text((40, 52), "α: hinge angle, how far the fold is folded: 180° is pressed flat, 0° is open", size=12)
    svg.text((40, 68), "θ: how far the flap turns back from the flat packet; the angle between flap and rest", size=12)
    svg.text((40, 84), "card 5 mm thick, in section and to scale", size=11)
    # Opened flat, at half the size.
    view0 = View((600, 400), scale / 2)
    draw_section(svg, view0, hinge["angles"]["0"], t, front_mark=False)
    svg.text((600, 366), "α = 0°: unfolded on the flat packet first,", size=12)
    svg.text((600, 382), "one plane (drawn at half the size)", size=12)
    svg.save("hinge-section.svg")


def fig_compose():
    """Two nested joints of the card stack: the inner one turns first."""
    stack = DATA["stack"]
    t = stack["paper"]["thickness"]
    svg = Svg(900, 560, "Nested joints: the inner flap turns first, then both turn together")
    scale = 1150
    colours = [INK, MOVES, BACK, LINE]
    left = 40 - 0.04 * scale
    rows = [
        ("flat", 28, 100, "flat packet: 4 facets, bottom to top 0, 1, 2, 3"),
        ("inner_90", 150, 270, "joint of step 2 opened to 90°: facet 3 turns about the upper face of facet 1"),
        ("both", 310, 520, "then the joint of step 0 opened to 60°: facets 1 and 3 turn together about the upper face of facet 0"),
    ]
    for key, title_y, base, text in rows:
        view = View((left, base), scale)
        svg.text((40, title_y), text, weight="600", size=13)
        draw_section(svg, view, stack[key], t, colours=colours, front_mark=False)
    # Facet numbers on the flat packet: beside each band, where nothing covers it.
    view = View((left, 100), scale)
    for index, (z, above) in enumerate(((0.145, False), (0.225, True), (0.06, True), (0.175, True))):
        _, (a, _), _ = section_band(stack["flat"]["panels"][index], t)
        at = view((z, a[1] + (t / 2 if above else -t / 2)))
        svg.text(add(at, (0, -5 if above else 15)), str(index), anchor="middle", size=12, weight="700", fill=colours[index])
    svg.circle(View((left, 270), scale)((0.15, t / 2)), 4.5, fill=LINE)
    svg.circle(View((left, 520), scale)((0.25, -t / 2)), 4.5, fill=MOVES)
    svg.circle((640, 236), 4.5, fill=LINE)
    svg.text((652, 240), "axis of the inner joint", fill=LINE)
    svg.circle((640, 486), 4.5, fill=MOVES)
    svg.text((652, 490), "axis of the outer joint", fill=MOVES)
    svg.text((40, 548), "sheet 400 mm by 100 mm, 5 mm thick, in section and to scale; facet 2 hangs on facet 0 at the left and takes no part", size=11)
    svg.save("hinge-compose.svg")


def fig_heights():
    """Layer heights: the card stack to scale, and the 16 layers of the dart."""
    stack = DATA["stack"]
    t = stack["paper"]["thickness"]
    svg = Svg(900, 640, "Layer heights of a stack")
    scale = 1900
    view = View((60 - 0.04 * scale, 110), scale)
    svg.text((40, 28), "(a) four facets of card 5 mm thick, in section and to scale", weight="600", size=13)
    colours = [INK, MOVES, BACK, LINE]
    draw_section(svg, view, stack["flat"], t, colours=colours, front_mark=False)
    svg.line(view((0.03, 0.0)), view((0.265, 0.0)), stroke=INK, dash="2 5", width=0.9)
    svg.text(add(view((0.265, 0.0)), (6, 4)), "h = 0", size=11)
    for index, (z, above) in enumerate(((0.145, False), (0.225, True), (0.06, True), (0.175, True))):
        _, (a, _), _ = section_band(stack["flat"]["panels"][index], t)
        at = view((z, a[1] + (t / 2 if above else -t / 2)))
        svg.text(add(at, (0, -6 if above else 16)), str(index), anchor="middle", size=12, weight="700", fill=colours[index])
    # The counts of each facet, from its height and its rank.
    columns = (600, 660, 720, 780)
    for x, head in zip(columns, ("facet", "below", "above", "height h")):
        svg.text((x, 62), head, weight="600")
    for index, panel in enumerate(stack["flat"]["panels"]):
        _, (a, _), _ = section_band(panel, t)
        below = panel["stack_rank"]
        above = round(below - 2 * a[1] / t)
        y = 82 + 18 * index
        for x, value in zip(columns, (str(index), str(below), str(above), f"{a[1] / t:+.1f} t = {a[1] * 1000:+.1f} mm")):
            svg.text((x, y), value, fill=colours[index] if x == columns[0] else INK, weight="700" if x == columns[0] else "normal")
    svg.text((40, 186), "Facet 2 lies on facet 0 only. Its height is half the difference of its two counts, so it hovers half a thickness above facet 0.", size=12)

    # (b) The dart: a section across the flat packet at the thickest place.
    packet = DART["packet"]
    flat = DART["shapes"]["flat"]
    td = DART["paper"]["thickness"]
    y_cut = packet["thickest"]["at"][1]
    x_scale, h_scale = 12000, 180000
    svg.text((40, 236), f"(b) the flat dart, cut across at y = {mm(y_cut, 0)} mm of the packet: {packet['thickest']['layers']} layers", weight="600", size=13)
    svg.text((40, 254), f"widths to scale, heights {h_scale / x_scale:.0f} times larger; the numbers are the facets, bottom to top", size=12)
    ox, oy = 160 - 0.105 * x_scale, 440
    bars = []
    for index, (facet, panel) in enumerate(zip(packet["facets"], flat["panels"])):
        xs = [p[0] for p in polygon_on_line(facet["on_packet"], y_cut)]
        if len(xs) < 2:
            continue
        # In the flat shape of the dart the packet lies in the plane z = 0
        # and its top faces −z: the height above the middle of the packet is −z.
        bars.append((index, min(xs), max(xs), -panel["outline"][0][2], facet, panel))
    right = ox + max(bar[2] for bar in bars) * x_scale
    for index, x0, x1, height, facet, panel in bars:
        y = oy - height * h_scale
        half = td / 2 * h_scale
        svg.polygon([(ox + x0 * x_scale, y - half), (ox + x1 * x_scale, y - half), (ox + x1 * x_scale, y + half), (ox + x0 * x_scale, y + half)],
                    fill=facet_fill(facet), opacity=0.45, width=0.7)
        svg.text((right + 10, y + 4), str(index), size=11)
        if index in (0, 7, 8, 15):
            below = panel["stack_rank"]
            above = round(below - 2 * height / td)
            svg.text((right + 36, y + 4), f"below {below}, above {above}, h = {height * 1000:+.2f} mm", size=11)
    svg.line((ox + 0.105 * x_scale, oy - 9 * td * h_scale), (ox + 0.105 * x_scale, oy + 9 * td * h_scale), stroke=INK, width=1.6)
    svg.text((ox + 0.105 * x_scale - 8, oy + 4), "centre fold", anchor="end", size=11)
    svg.line((ox + 0.105 * x_scale, oy), (right, oy), stroke=INK, dash="2 5", width=0.9)
    legend_swatch(svg, (700, 300), FRONT, "front up")
    legend_swatch(svg, (700, 322), BACK, "back up")
    svg.text((40, 624), f"The packet is {packet['thickest']['layers'] * td * 1000:.1f} mm thick here. The dotted line is h = 0, the middle of the packet.", size=12)
    svg.save("layer-heights.svg")


def polygon_on_line(points, y):
    """Where the horizontal line at height `y` crosses a polygon."""
    out = []
    for i, a in enumerate(points):
        b = points[(i + 1) % len(points)]
        if (a[1] - y) * (b[1] - y) < 0:
            k = (y - a[1]) / (b[1] - a[1])
            out.append((a[0] + k * (b[0] - a[0]), y))
        elif abs(a[1] - y) < 1e-12:
            out.append(a)
    return out


def fig_bend():
    """A bend: the card in section, and the trim bends of the dart from above."""
    bend = DATA["bend"]
    t = bend["paper"]["thickness"]
    svg = Svg(900, 470, "A bend along a new line")
    scale = 2000
    view = View((40, 150), scale)
    svg.text((40, 28), "(a) a valley bend of 20° in a card 5 mm thick, in section and to scale", weight="600", size=13)
    draw_section(svg, view, bend["valley_20"], t, front_mark=False)
    axis = view((0.14, t / 2))
    svg.circle(axis, 4.5, fill=LINE)
    svg.text(add(axis, (-8, -10)), "axis on the upper face", fill=LINE, anchor="end")
    svg.line(axis, add(axis, (110, 0)), stroke=INK, dash="3 3")
    svg.arc(axis, 84, 0, 20)
    svg.text(add(axis, (92, -12)), "20°")
    svg.text((40, 196), "The paper goes on across the bend line: both parts have the height of the facet. A valley bend lifts the part left of the line.", size=12)

    # (b) The dart from above with its two bent corners.
    preset = DART["shapes"]["preset"]
    bent = [panel for panel in preset["panels"] if abs(panel["normal"][0]) > 0.01]
    svg.text((40, 240), f"(b) the classic dart from above: each wing has one bend of 6°, {bent[0]['area'] * 1e4:.2f} cm²", weight="600", size=13)
    scale = 1500
    origin = (40 + 0.165 * scale, 350)
    for panel in preset["panels"]:
        if abs(panel["normal"][1]) < 0.9:
            continue
        pts = [(origin[0] + c[0] * scale, origin[1] + c[2] * scale) for c in panel["outline"]]
        is_bent = abs(panel["normal"][0]) > 0.01
        svg.polygon(pts, fill=STOP if is_bent else FRONT, opacity=0.55 if is_bent else 0.2, stroke=STOP if is_bent else INK, width=1.2 if is_bent else 0.7)
    rise = max(c[1] for panel in bent for c in panel["outline"]) - min(c[1] for panel in bent for c in panel["outline"])
    svg.text((origin[0] + 0.151 * scale + 8, origin[1] + 4), "nose, +x")
    svg.text((origin[0] - 0.16 * scale, origin[1] + 0.054 * scale + 22), "right wing, +z", size=12)
    svg.text((origin[0] - 0.16 * scale + 130, origin[1] + 0.054 * scale + 22), f"orange: the bent corners, they rise {rise * 1000:.1f} mm at the tip", fill=STOP, size=12)
    svg.text((640, 330), "bend lines: from the rear end of", size=12)
    svg.text((640, 346), "the wing fold to the point 20 mm", size=12)
    svg.text((640, 362), "ahead of the rear corner of the tip", size=12)
    svg.save("bend.svg")


# ---------------------------------------------------------------- the dart


def fig_dart_steps():
    """Every step of the dart: the packet with the line of the step, and the packet after it."""
    svg = Svg(900, 590, "The eight steps of the classic dart")
    scale = 440
    width = 0.21 * scale
    gap = (900 - 40 - 8 * width) / 7
    names = ["0  crease", "1  valley", "2  valley", "3  valley", "4  valley", "5  valley", "6  valley", "7  mountain"]
    svg.text((20, 22), "before the step, with its line: the paper left of the arrow moves", weight="600", size=13)
    svg.text((20, 290), "after the step", weight="600", size=13)
    sheet_packet = {"facets": [{"on_packet": SHEET_CORNERS, "placement": {"mirrored": False}}]}
    count = lambda n, word: f"{n} {word}{'' if n == 1 else 's'}"
    for index, step in enumerate(DART["steps"]):
        x = 20 + index * (width + gap)
        before = sheet_packet if index == 0 else DART["steps"][index - 1]["after"]
        base = 62 + 0.297 * scale
        view = View((x, base), scale)
        svg.text((x, 50), names[index], size=12, weight="600", fill=MOUNTAIN if index == 7 else (INK if index == 0 else VALLEY))
        draw_packet(svg, view, before, opacity=0.2, width=0.6)
        for piece in step["moving"]:
            svg.polygon(view.all([apply_iso(piece["from"], p) for p in piece["outline"]]), fill=MOVES, opacity=0.35, stroke="none")
        a, b = clip_line(step["line"], packet_bounds(before), 0.012)
        if index == 0:
            svg.line(view(a), view(b), stroke=LINE, width=1.6, dash="5 4")
        else:
            svg.arrow(view(a), view(b), stroke=LINE, width=1.6, head=7)
        svg.text((x, base + 24), "guide line" if index == 0 else count(len(step["flaps"]), "flap"), size=11)
        if index == 6:
            svg.text((x, base + 38), "Only([0, 1])", size=11)
        base = 310 + 0.297 * scale
        view = View((x, base), scale)
        after = step["after"]
        draw_packet(svg, view, after, opacity=0.2, width=0.6)
        svg.text((x, base + 28), count(len(after["facets"]), "facet"), size=11)
        svg.text((x, base + 42), count(after["thickest"]["layers"], "layer"), size=11)
    legend_swatch(svg, (20, 512), FRONT, "front up", opacity=0.3)
    legend_swatch(svg, (120, 512), BACK, "back up", opacity=0.3)
    legend_swatch(svg, (220, 512), MOVES, "moves in this step", opacity=0.45)
    svg.text((20, 552), "Layers are drawn translucent: the colour deepens where more paper lies. Under each packet: the number of facets", size=12)
    svg.text((20, 568), "and the most layers at one place (Packet::thickest_place).", size=12)
    svg.save("dart-steps.svg")


def fig_crease_pattern():
    """The crease pattern of the folded dart with its 16 facets."""
    packet = DART["packet"]
    svg = Svg(800, 580, "The crease pattern of the classic dart")
    scale = 1650
    view = View((80, 540), scale)
    svg.polygon(view.all(SHEET_CORNERS), fill=FRONT, opacity=0.1, width=1.2)
    nose = (0.105, 0.297)
    for index, facet in enumerate(packet["facets"]):
        svg.polygon(view.all(facet["outline"]), fill=facet_fill(facet), opacity=0.22, stroke="none")
        # Push the labels of the narrow facets toward the sheet's edge.
        c = add(nose, sub(centroid(facet["outline"]), nose), 1.32)
        svg.text(add(view(c), (0, 4)), str(index), anchor="middle", size=11, weight="600")

    def on_edge_of(facet, point):
        outline = facet["outline"]
        for i, a in enumerate(outline):
            b = outline[(i + 1) % len(outline)]
            ab, ap = sub(b, a), sub(point, a)
            length = math.hypot(*ab)
            along = dot(ap, ab) / length
            across = abs(ab[0] * ap[1] - ab[1] * ap[0]) / length
            if across < 1e-7 and 1e-7 < along < length - 1e-7:
                return True
        return False

    made_by = {}
    for crease in packet["creases"]:
        valley = crease["kind"] == "Valley"
        svg.line(view(crease["from"]), view(crease["to"]), stroke=VALLEY if valley else MOUNTAIN, width=2,
                 dash=DASH_VALLEY if valley else DASH_MOUNTAIN)
        # The step that folded a crease moved the facet on one side of it and not the one on the other.
        middle = ((crease["from"][0] + crease["to"][0]) / 2, (crease["from"][1] + crease["to"][1]) / 2)
        sides = [set(facet["moved_by"]) for facet in packet["facets"] if on_edge_of(facet, middle)]
        assert len(sides) == 2, sides
        (step,) = sides[0] ^ sides[1]
        made_by[step] = made_by.get(step, 0) + 1
        end = max((crease["from"], crease["to"]), key=lambda p: math.hypot(p[0] - nose[0], p[1] - nose[1]))
        colour = VALLEY if valley else MOUNTAIN
        if end[0] < 1e-9:
            svg.text(add(view(end), (-6, 4)), f"step {step}", anchor="end", size=11, fill=colour)
        elif end[0] > SHEET[2] - 1e-9:
            svg.text(add(view(end), (6, 4)), f"step {step}", size=11, fill=colour)
        else:
            svg.text(add(view(end), (0, 16)), f"step {step}", anchor="middle", size=11, fill=colour)
    svg.circle(view(nose), 4, fill=INK)
    svg.text(add(view(nose), (0, -10)), "nose (105, 297): all 15 creases end here", anchor="middle")
    x = 500
    kinds = [crease["kind"] for crease in packet["creases"]]
    legend_line(svg, (x, 60), VALLEY, f"valley, seen on the front ({kinds.count('Valley')})", dash=DASH_VALLEY)
    legend_line(svg, (x, 82), MOUNTAIN, f"mountain ({kinds.count('Mountain')})", dash=DASH_MOUNTAIN)
    legend_swatch(svg, (x, 108), FRONT, "facet lies front up in the packet", opacity=0.3)
    legend_swatch(svg, (x, 130), BACK, "facet lies back up", opacity=0.3)
    notes = [
        "Numbers in the facets: position in the",
        "packet, 0 at the bottom.",
        "",
        "At the end of each crease: the step that",
        "folded it. Pieces of crease per step:",
    ]
    y = 176
    for note in notes:
        svg.text((x, y), note, size=12)
        y += 16
    for step in sorted(made_by):
        svg.text((x + 12, y), f"step {step}: {made_by[step]}", size=12)
        y += 16
    svg.text((x, y + 16), "Steps 3, 4, 6 and 7 cross paper that", size=12)
    svg.text((x, y + 32), "was folded before, so each leaves", size=12)
    svg.text((x, y + 48), "several creases on the sheet.", size=12)
    svg.text((x, y + 80), "Coordinates in mm on the sheet,", size=11)
    svg.text((x, y + 94), "origin bottom left.", size=11)
    svg.save("dart-crease-pattern.svg")


def fig_dart_views():
    """The shaped dart from above, from the front and from the side."""
    preset = DART["shapes"]["preset"]
    svg = Svg(900, 600, "The shaped classic dart in three views")
    scale = 1500
    com = preset["centre_of_mass"]
    corners = [c for panel in preset["panels"] for c in panel["outline"]]
    nose, tail = max(c[0] for c in corners), min(c[0] for c in corners)
    span = max(c[2] for c in corners) - min(c[2] for c in corners)
    depth = -min(c[1] for c in corners)
    rise = max(c[1] for c in corners)

    def colour_of(panel):
        if abs(panel["normal"][0]) > 0.01:
            return STOP
        return FRONT if abs(panel["normal"][1]) > 0.9 else BACK

    def draw(project, opacity=0.22, coloured_edges=False):
        for panel in preset["panels"]:
            fill = colour_of(panel)
            svg.polygon([project(c) for c in panel["outline"]], fill=fill, opacity=opacity, stroke=fill if coloured_edges else INK, width=1.4 if coloured_edges else 0.7)

    def mark_centre(at):
        svg.circle(at, 5, fill="none", stroke=MOUNTAIN, width=2)
        svg.circle(at, 1.6, fill=MOUNTAIN)

    # From above: x to the right, z down.
    top = lambda c: (300 + c[0] * scale, 150 + c[2] * scale)
    svg.text((40, 28), "from above (x to the nose, z to the right wing)", weight="600", size=13)
    draw(top)
    mark_centre(top(com))
    svg.text(add(top((nose, 0, 0)), (8, 4)), "nose")
    svg.text(add(top((tail, 0, span / 2)), (0, 18)), f"span {span * 1000:.1f} mm", size=12)
    svg.circle(top((0, 0, 0)), 3, fill=LINE)
    svg.text(add(top((0, 0, 0)), (6, -8)), "origin", fill=LINE, size=11)
    # From the side: x to the right, y up.
    side = lambda c: (300 + c[0] * scale, 330 - c[1] * scale)
    svg.text((40, 276), "from the side (y up)", weight="600", size=13)
    draw(side)
    mark_centre(side(com))
    svg.text(add(side((tail, -depth, 0)), (0, 18)), f"keel {depth * 1000:.1f} mm deep at the tail", size=12)
    share = (nose - com[0]) / (nose - tail)
    svg.line(add(side(com), (4, 5)), (326, 396), stroke=MOUNTAIN, width=1)
    svg.text((330, 402), f"centre of mass, {share * 100:.0f} % of the length behind the nose", fill=MOUNTAIN, size=12)
    svg.text(add(side((tail, rise, 0)), (0, -8)), f"bent corners rise to {rise * 1000:.1f} mm", fill=STOP, size=11)
    # From the front: z to the right, y up, twice as large.
    front = lambda c: (700 + c[2] * scale * 2, 330 - c[1] * scale * 2)
    svg.text((560, 276), "from the front, twice as large", weight="600", size=13)
    draw(front, opacity=0.3, coloured_edges=True)
    svg.text((700, 310), "wings level, hinge angle 90°", anchor="middle", size=12)
    svg.text((712, 430), "keel: 8 layers", size=12)
    legend_swatch(svg, (40, 480), FRONT, "wing panels (8)", opacity=0.3)
    legend_swatch(svg, (40, 502), BACK, "keel panels (8)", opacity=0.3)
    legend_swatch(svg, (40, 524), STOP, "bent corners (2)", opacity=0.3)
    svg.text((40, 566), f"{len(preset['panels'])} panels, mass {preset['mass'] * 1000:.2f} g. Plane frame: +x nose, +y up, +z right wing, metres.", size=12)
    svg.save("dart-views.svg")


def fig_dart_root():
    """The wing root of the dart in section: where the layers go when the wings open."""
    svg = Svg(900, 460, "The wing root of the dart in section")
    td = DART["paper"]["thickness"]
    plane = DART["shapes"]["level_no_bends"]
    scale = 160000  # px per metre: 16 px per layer
    origin = (450, 250)
    project = lambda z, y: (origin[0] + z * scale, origin[1] - y * scale)

    def section(panel, station):
        pts = []
        outline = panel["outline"]
        for i, a in enumerate(outline):
            b = outline[(i + 1) % len(outline)]
            if (a[0] - station) * (b[0] - station) < 0:
                k = (station - a[0]) / (b[0] - a[0])
                pts.append((a[2] + k * (b[2] - a[2]), a[1] + k * (b[1] - a[1])))
        return pts

    # The station that cuts the most panels; among those, the middle one.
    xs = [c[0] for panel in plane["panels"] for c in panel["outline"]]
    stations = [min(xs) + (max(xs) - min(xs)) * (i + 0.5) / 400 for i in range(400)]
    cuts = [sum(len(section(panel, x)) == 2 for panel in plane["panels"]) for x in stations]
    best = [x for x, n in zip(stations, cuts) if n == max(cuts)]
    station = best[len(best) // 2]

    wide, deep = 0.0025, 0.0007  # how much of the wings and of the keel is shown
    for index, panel in enumerate(plane["panels"]):
        pts = section(panel, station)
        if len(pts) != 2:
            continue
        (z0, y0), (z1, y1) = pts
        half = td / 2
        if abs(panel["normal"][1]) > 0.9:
            lo, hi = sorted((z0, z1))
            lo, hi = max(lo, -wide), min(hi, wide)
            svg.polygon([project(lo, y0 - half), project(hi, y0 - half), project(hi, y0 + half), project(lo, y0 + half)], fill=FRONT, opacity=0.4, width=0.8)
            outer = hi if hi > 0 else lo
            svg.text(add(project(outer, y0), (8 if hi > 0 else -8, 4)), str(index), size=11, anchor="start" if hi > 0 else "end")
        else:
            lo, hi = max(min(y0, y1), -deep), max(y0, y1)
            svg.polygon([project(z0 - half, lo), project(z0 + half, lo), project(z0 + half, hi), project(z0 - half, hi)], fill=BACK, opacity=0.4, width=0.8)
            svg.text(add(project(z0, lo), (0, 16)), str(index), size=11, anchor="middle")
    for sign, colour, label in ((1, LINE, "axis of step 7"), (-1, MOVES, "axis of step 6")):
        at = project(sign * 4 * td, 0.0)
        svg.circle(at, 5, fill=colour)
        svg.text(add(at, (sign * 12, 22)), label, fill=colour, anchor="start" if sign > 0 else "end", weight="600")
    svg.text((40, 28), f"The classic dart cut across at x = {station * 1000:.0f} mm, wings level (hinges of steps 6 and 7 at 90°)", weight="600", size=13)
    svg.text((40, 46), f"Each bar is one layer of paper, {td * 1000:.1f} mm thick, to scale with the gaps. {max(cuts)} panels are cut here.", size=12)
    svg.text((40, 62), "The numbers are the facets of the flat packet, 0 at the bottom.", size=12)
    svg.text((40, 410), "keel: facets 4 to 11 stay as in the flat packet, 8 layers side by side", size=12)
    svg.text((40, 426), "wings: facets 0 to 3 turn about the lower face of facet 4, facets 12 to 15 about the upper face of facet 11", size=12)
    svg.text((40, 442), "right wing (+z) on the right; the wings start 0.4 mm from the middle of the keel", size=12)
    legend_swatch(svg, (700, 90), FRONT, "wing layers", opacity=0.4)
    legend_swatch(svg, (700, 112), BACK, "keel layers", opacity=0.4)
    svg.save("dart-root.svg")


# ---------------------------------------------------------------- theorems


def fig_kawasaki():
    """An interior vertex of The Basic with four creases: the two conditions of flat folding."""
    basic = DATA["presets"]["the_basic"]
    width, height = basic["paper"]["width"], basic["paper"]["height"]
    interior = [
        p for crease in basic["creases"] if crease["kind"] != "Guide" for p in (crease["from"], crease["to"])
        if 1e-7 < p[0] < width / 2 and 1e-7 < p[1] < height - 1e-7
    ]
    vertex = interior[0]
    svg = Svg(900, 440, "Maekawa and Kawasaki at a vertex of four creases")
    # The whole crease pattern, small.
    scale = 1150
    view = View((40, 380), scale)
    svg.text((40, 28), "crease pattern of The Basic (US Letter)", weight="600", size=13)
    corners = [(0, 0), (width, 0), (width, height), (0, height)]
    svg.polygon(view.all(corners), fill=FRONT, opacity=0.14)
    for crease in basic["creases"]:
        kind = crease["kind"]
        colour = VALLEY if kind == "Valley" else MOUNTAIN if kind == "Mountain" else INK
        dash = DASH_VALLEY if kind == "Valley" else DASH_MOUNTAIN if kind == "Mountain" else "2 4"
        svg.line(view(crease["from"]), view(crease["to"]), stroke=colour, width=1.6, dash=dash)
    svg.circle(view(vertex), 12, fill="none", stroke=STOP, width=2)
    svg.text(add(view(vertex), (-16, -14)), "v", fill=STOP, weight="700", size=14, anchor="end")
    # The vertex, enlarged.
    centre = (560, 230)
    radius = 150
    rays = []
    for crease in basic["creases"]:
        if crease["kind"] == "Guide":
            continue
        for a, b in ((crease["from"], crease["to"]), (crease["to"], crease["from"])):
            if math.hypot(a[0] - vertex[0], a[1] - vertex[1]) < 1e-7:
                rays.append((math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])) % 360, crease["kind"]))
    rays.sort()
    svg.text((400, 28), f"vertex v = ({mm(vertex[0], 2)}, {mm(vertex[1], 2)}) mm, enlarged", weight="600", size=13)
    for angle, kind in rays:
        end = (centre[0] + radius * math.cos(math.radians(angle)), centre[1] - radius * math.sin(math.radians(angle)))
        valley = kind == "Valley"
        svg.line(centre, end, stroke=VALLEY if valley else MOUNTAIN, width=2.4, dash=DASH_VALLEY if valley else DASH_MOUNTAIN)
        label = (centre[0] + (radius + 16) * math.cos(math.radians(angle)), centre[1] - (radius + 16) * math.sin(math.radians(angle)) + 4)
        svg.text(label, "V" if valley else "M", fill=VALLEY if valley else MOUNTAIN, weight="700", anchor="middle", size=14)
    sectors = [((rays[(i + 1) % len(rays)][0] - rays[i][0]) % 360) for i in range(len(rays))]
    for index, ((angle, _), sector) in enumerate(zip(rays, sectors)):
        colour = MOVES if index % 2 == 0 else STOP
        r = 52 if index % 2 == 0 else 66
        svg.arc(centre, r, angle, angle + sector, stroke=colour, width=2.2)
        mid = math.radians(angle + sector / 2)
        at = (centre[0] + (r + 26) * math.cos(mid), centre[1] - (r + 26) * math.sin(mid) + 4)
        svg.text(at, f"θ{index + 1} = {sector:.0f}°", fill=colour, anchor="middle", weight="600")
    svg.circle(centre, 4, fill=INK)
    valleys = sum(1 for _, kind in rays if kind == "Valley")
    mountains = len(rays) - valleys
    svg.text((740, 110), "Maekawa", weight="700", size=13)
    svg.text((740, 130), f"V − M = {valleys} − {mountains} = {valleys - mountains}", size=13)
    svg.text((740, 180), "Kawasaki", weight="700", size=13)
    svg.text((740, 200), f"θ1 + θ3 = {sum(sectors[0::2]):.0f}°", fill=MOVES, size=13, weight="600")
    svg.text((740, 220), f"θ2 + θ4 = {sum(sectors[1::2]):.0f}°", fill=STOP, size=13, weight="600")
    legend_line(svg, (740, 270), VALLEY, "valley", dash=DASH_VALLEY)
    legend_line(svg, (740, 292), MOUNTAIN, "mountain", dash=DASH_MOUNTAIN)
    for index, note in enumerate(("The classic dart has no", "such vertex: all its creases", "meet at the nose, on the", "edge of the sheet.")):
        svg.text((740, 346 + 16 * index), note, size=12)
    svg.save("kawasaki.svg")


def main():
    fig_split()
    fig_reflection()
    fig_landmarks()
    fig_snap()
    fig_fold_step()
    fig_valley_mountain()
    fig_flaps()
    fig_rules()
    fig_mirror()
    fig_hinge()
    fig_compose()
    fig_heights()
    fig_bend()
    fig_dart_steps()
    fig_crease_pattern()
    fig_dart_views()
    fig_dart_root()
    fig_kawasaki()


if __name__ == "__main__":
    main()
