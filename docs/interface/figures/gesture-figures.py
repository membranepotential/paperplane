#!/usr/bin/env python3
"""Draws the schematic screens of docs/interface/fold-gesture.md (D132).

Run: python3 docs/interface/figures/gesture-figures.py
It writes gesture-*.svg beside itself. The pictures are drawings of a design,
not output of the program. Lengths on the paper are millimetres of an A4
sheet, x to the right and y up; the fold lines and landings are computed.
"""

import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))

# The tokens of docs/interface/README.md, "Colour".
INK = "#1F2A2E"
PENCIL = "#5E6A6B"
PAPER = "#EDF1E7"
GRID = "#C9D6C2"
VALLEY = "#2B6CB0"
MOUNTAIN = "#B23A27"
MARKER = "#F2D64B"
# Only in these drawings: the mat, the sheet, a flap on it, the ghost.
MAT = "#D5E0D3"
SHEET = "#FBF4E6"
FLAP = "#EBDFC6"
GHOST = "#6F7B86"
FONT = "font-family=\"B612, 'DejaVu Sans', Arial, sans-serif\""
CHAR = 7.3  # width of a 13 px character, roughly


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def reflect(p, a, b):
    """The mirror image of p across the line through a and b."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)
    fx, fy = a[0] + t * dx, a[1] + t * dy
    return (2 * fx - p[0], 2 * fy - p[1])


class Fig:
    def __init__(self, w, h, title):
        self.w, self.h, self.title = w, h, title
        self.out = []

    def add(self, s):
        self.out.append(s)

    def rect(self, x, y, w, h, fill, stroke="none", sw=1, rx=2, extra=""):
        self.add(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{rx}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" {extra}/>')

    def text(self, x, y, s, size=13, fill=INK, anchor="start", weight="normal"):
        self.add(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}" text-anchor="{anchor}" font-weight="{weight}" {FONT}>{esc(s)}</text>')

    def line(self, a, b, stroke=INK, sw=1.2, dash=None, cap="butt", opacity=1):
        d = f' stroke-dasharray="{dash}"' if dash else ""
        self.add(f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}" stroke="{stroke}" stroke-width="{sw}" stroke-linecap="{cap}" opacity="{opacity}"{d}/>')

    def poly(self, pts, fill, stroke=INK, sw=1.2, dash=None, opacity=1):
        d = f' stroke-dasharray="{dash}"' if dash else ""
        p = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)
        self.add(f'<polygon points="{p}" fill="{fill}" fill-opacity="{opacity}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round"{d}/>')

    def circle(self, c, r, fill, stroke=INK, sw=1.2, opacity=1):
        self.add(f'<circle cx="{c[0]:.1f}" cy="{c[1]:.1f}" r="{r}" fill="{fill}" fill-opacity="{opacity}" stroke="{stroke}" stroke-width="{sw}"/>')

    def save(self, name):
        head = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.w} {self.h}" width="{self.w}" height="{self.h}" role="img">\n'
                f'  <title>{esc(self.title)}</title>\n'
                f'  <defs><marker id="ah" viewBox="0 0 10 10" refX="8.5" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">'
                f'<path d="M0,0.8 L9.5,5 L0,9.2 z" fill="{INK}"/></marker></defs>\n'
                f'  <rect x="0" y="0" width="{self.w}" height="{self.h}" fill="#FFFFFF"/>\n')
        with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
            f.write(head + "\n".join("  " + s for s in self.out) + "\n</svg>\n")


class View:
    """Millimetres on the paper to pixels in the figure."""

    def __init__(self, fig, x0, ybot, s):
        self.f, self.x0, self.ybot, self.s = fig, x0, ybot, s

    def p(self, q):
        return (self.x0 + q[0] * self.s, self.ybot - q[1] * self.s)

    def sheet(self, pts, fill=SHEET):
        self.f.poly([self.p(q) for q in pts], fill)

    def crease(self, a, b):
        self.f.line(self.p(a), self.p(b), PENCIL, 1.1)

    def mirror_line(self, a, b):
        self.f.line(self.p(a), self.p(b), PENCIL, 1, dash="9 3 2 3")

    def fold_line(self, a, b, kind="valley"):
        stroke, dash = {"valley": (VALLEY, "9 5"), "mountain": (MOUNTAIN, "10 4 2 4"), "crease": (PENCIL, "5 4")}[kind]
        self.f.line(self.p(a), self.p(b), stroke, 2.4, dash=dash)

    def ghost(self, pts):
        self.f.poly([self.p(q) for q in pts], GHOST, PENCIL, 1, opacity=0.38)

    def hidden(self, pts):
        self.f.poly([self.p(q) for q in pts], "none", PENCIL, 1.4, dash="4 3")

    def marks(self, pts):
        for q in pts:
            self.f.circle(self.p(q), 3.2, "#FFFFFF", INK, 1.1)

    def lit_edge(self, a, b):
        self.f.line(self.p(a), self.p(b), MARKER, 7, cap="round")
        self.f.line(self.p(a), self.p(b), INK, 1.2)

    def ring(self, q):
        self.f.circle(self.p(q), 8.5, MARKER, INK, 1.3)
        self.f.circle(self.p(q), 3, "#FFFFFF", INK, 1.1)

    def dot(self, q):
        self.f.circle(self.p(q), 5, MARKER, INK, 1.2)

    def arrow(self, a, b, bend=0.18):
        (x1, y1), (x2, y2) = self.p(a), self.p(b)
        mx, my = (x1 + x2) / 2, (y1 + y2) / 2
        cx, cy = mx - (y2 - y1) * bend, my + (x2 - x1) * bend
        self.f.add(f'<path d="M{x1:.1f},{y1:.1f} Q{cx:.1f},{cy:.1f} {x2:.1f},{y2:.1f}" fill="none" stroke="{INK}" stroke-width="1.5" marker-end="url(#ah)"/>')

    def cursor(self, q):
        x, y = self.p(q)
        pts = [(x, y), (x, y + 17), (x + 4.5, y + 13), (x + 7.5, y + 20), (x + 10.5, y + 18.5), (x + 7.5, y + 12), (x + 13, y + 12)]
        self.f.poly(pts, "#FFFFFF", INK, 1.3)

    def finger(self, q):
        x, y = self.p(q)
        self.f.add(f'<ellipse cx="{x:.1f}" cy="{y + 20:.1f}" rx="17" ry="24" fill="{INK}" fill-opacity="0.22" stroke="{INK}" stroke-width="1.2"/>')


def note(fig, x, y, lines, number=None, width=None):
    """A remark on the picture, not part of the screen: a white label."""
    w = width or max(len(s) for s in lines) * CHAR + (34 if number else 16)
    h = 17 * len(lines) + 10
    fig.rect(x, y, w, h, "#FFFFFF", MOUNTAIN, 1.2, rx=4)
    tx = x + 8
    if number:
        fig.circle((x + 15, y + 15), 9.5, MOUNTAIN, MOUNTAIN, 1)
        fig.text(x + 15, y + 19.5, str(number), 13, "#FFFFFF", "middle", "bold")
        tx = x + 30
    for i, s in enumerate(lines):
        fig.text(tx, y + 19 + 17 * i, s)


def button(fig, x, y, w, h, label, chosen=False, off=False, badge=False, key=None):
    fill = INK if chosen else "#FFFFFF"
    ink = "#FFFFFF" if chosen else (PENCIL if off else INK)
    fig.rect(x, y, w, h, fill, INK if not off else GRID, 1.2, rx=3)
    fig.text(x + w / 2, y + h / 2 + 4.5, label, 13, ink, "middle", "bold" if chosen else "normal")
    if badge:
        fig.circle((x + w - 4, y + 4), 6, MARKER, INK, 1.2)


def top_row(fig, cx, y, kind, mirror, badge=False, other_open=False, h=30, compact=False):
    """The top row of D132: the kinds, "Other folds", "Mirror". No tools."""
    items = [("Valley", 62, kind == "valley"), ("Mountain", 80, kind == "mountain"), ("Crease", 62, kind == "crease"),
             None, ("Other folds", 98, other_open), None, ("Mirror", 62, mirror)]
    if compact:
        items = [it and (it[0], it[1] - 7, it[2]) for it in items]
    total = sum(i[1] + 6 if i else (4 if compact else 10) for i in items) - 6
    x = cx - total / 2
    places = {}
    for it in items:
        if it is None:
            x += 4 if compact else 10
            continue
        button(fig, x, y, it[1], h, it[0], chosen=it[2], badge=badge and it[0] == "Other folds")
        places[it[0]] = x
        x += it[1] + 6
    return places


def hint(fig, cx, y, lines, width=600):
    h = 17 * len(lines) + 10
    fig.rect(cx - width / 2, y, width, h, "#FFFFFF", GRID, 1, rx=3)
    for i, s in enumerate(lines):
        fig.text(cx, y + 18.5 + 17 * i, s, 13, INK, "middle")


def line_row(fig, cx, y, fold_label, h=30, flaps_off=True):
    items = [(fold_label, max(60, len(fold_label) * CHAR + 22), True, False), ("Cancel", 64, False, False),
             ("Other side", 88, False, False), ("Flaps", 58, False, flaps_off)]
    total = sum(i[1] + 6 for i in items) - 6
    x = cx - total / 2
    for label, w, chosen, off in items:
        button(fig, x, y, w, h, label, chosen=chosen, off=off)
        x += w + 6


PANEL = 236


def desktop(title, steps, selected, kind="valley", mirror=True, hint_lines=(), row=None, this_fold=None,
            badge=False, other_open=False, hint_bottom=False, x0=None, flaps_off=True):
    """A schematic fold screen of a desktop window, 900 by 560. Returns the figure, the view and the top row's places."""
    f = Fig(900, 560, title)
    f.rect(0.5, 0.5, 899, 559, MAT, INK, 1, rx=3)
    # Top bar.
    f.rect(0.5, 0.5, 899, 34, PAPER, INK, 1, rx=3)
    f.text(12, 23, "Paperplane", 14, INK, "start", "bold")
    x = 372
    for i, name in enumerate(["1  Fold", "2  Shape", "3  Throw"]):
        f.rect(x, 6, 74, 23, INK if i == 0 else "#FFFFFF", INK, 1)
        f.text(x + 37, 22.5, name, 13, "#FFFFFF" if i == 0 else INK, "middle")
        x += 74
    # The left panel: the step list, and the block "This fold".
    f.rect(0.5, 34.5, PANEL, 525, PAPER, INK, 1, rx=0)
    f.text(12, 60, "Steps", 16, INK, "start", "bold")
    y = 72
    for i, s in enumerate(steps):
        if i == selected:
            f.rect(8, y, PANEL - 16, 22, MARKER, "none")
        f.text(14, y + 16, s)
        y += 24
    if this_fold:
        y += 10
        f.line((8, y), (PANEL - 8, y), GRID, 1.2)
        f.text(12, y + 26, "This fold", 16, INK, "start", "bold")
        y += 38
        for label, value in this_fold:
            f.text(14, y + 14, label, 13, PENCIL)
            f.rect(88, y - 2, PANEL - 100, 22, "#FFFFFF", GRID, 1)
            f.text(94, y + 14, value)
            y += 26
    cx = (PANEL + 900) / 2
    places = top_row(f, cx, 44, kind, mirror, badge, other_open)
    if hint_lines and not hint_bottom:
        hint(f, cx, 82, hint_lines)
    if hint_lines and hint_bottom:
        hint(f, 742, 486, hint_lines, 296)
    if row:
        line_row(f, cx, 134, row, flaps_off=flaps_off)
    s = 1.16
    v = View(f, (cx - 105 * s) if x0 is None else x0, 536, s)
    return f, v, places


A4 = [(0, 0), (210, 0), (210, 297), (0, 297)]
A4_MARKS = A4 + [(105, 0), (105, 297), (0, 148.5), (210, 148.5)]
HALF = [(105, 0), (210, 0), (210, 297), (105, 297)]


def dart_1():
    f, v, _ = desktop("Dart, move 1: the left edge is carried onto the right edge, with Crease chosen",
                      ["0  Unfolded sheet"], 0, kind="crease",
                      hint_lines=["The left edge would lie on the right edge.",
                                  "The crease runs halfway between them. Let go to keep the line."])
    v.sheet(A4)
    v.mirror_line((105, 0), (105, 297))
    v.lit_edge((0, 0), (0, 297))
    v.lit_edge((210, 0), (210, 297))
    v.fold_line((105, 0), (105, 297), "crease")
    v.marks(A4_MARKS)
    v.arrow((0, 170), (205, 170), -0.14)
    v.cursor((207, 166))
    note(f, 252, 300, ["press the", "left edge"], 1)
    note(f, 722, 300, ["drag it onto the", "right edge, which", "lights up"], 2)
    note(f, 722, 440, ["the line the", "fold would make"], 3)
    f.save("gesture-dart-1.svg")


def dart_2():
    f, v, _ = desktop("Dart, move 2: a top corner is carried onto the centre crease, and the other side follows",
                      ["0  Unfolded sheet", "1  Crease"], 1,
                      hint_lines=["The corner lands on the crease. The fold runs through the end of the crease,",
                                  "marked yellow. Mirror is on: the other corner follows. Let go to keep the line."])
    v.sheet(A4)
    v.lit_edge((105, 0), (105, 297))
    v.ghost([(0, 192), (105, 297), (105, 192)])
    v.ghost([(210, 192), (105, 297), (105, 192)])
    v.fold_line((0, 192), (105, 297))
    v.fold_line((210, 192), (105, 297))
    v.marks(A4_MARKS)
    for y in (277.8, 115.1):
        v.dot((105, y))
    v.ring((0, 297))
    v.dot((105, 192))
    v.arrow((0, 297), (101, 196), -0.2)
    v.arrow((210, 297), (109, 196), 0.2)
    v.cursor((106, 190))
    note(f, 252, 196, ["take the corner"], 1)
    note(f, 252, 330, ["carry it onto the", "crease: it slides", "along it and snaps", "to the yellow dots"], 2)
    note(f, 722, 196, ["the mirror image,", "previewed at once"], 3)
    note(f, 722, 330, ["grey: where the", "paper would lie"], 4)
    f.save("gesture-dart-2.svg")


HOUSE = [(0, 0), (210, 0), (210, 192), (105, 297), (0, 192)]


def house(v):
    v.sheet(HOUSE)
    v.sheet([(0, 192), (105, 297), (105, 192)], FLAP)
    v.sheet([(210, 192), (105, 297), (105, 192)], FLAP)
    v.crease((105, 0), (105, 192))


def dart_3():
    f, v, _ = desktop("Dart, move 3: the slanted edge was laid on the centre crease; the line waits for Fold",
                      ["0  Unfolded sheet", "1  Crease", "2  Valley folds, both sides"], 2,
                      hint_lines=["The edge lies along the crease. A valley fold on both sides. Not folded yet."],
                      row="Fold both sides",
                      this_fold=[("Takes", "the slanted edge"), ("Lays it on", "the centre crease"), ("Kind", "Valley"),
                                 ("Does", "Plain fold"), ("Flaps", "All"), ("Sides", "Both sides"), ("Moves", "the taken part")])
    house(v)
    v.ghost([(0, 43.5), (105, 297), (105, 148.5)])
    v.ghost([(210, 43.5), (105, 297), (105, 148.5)])
    v.lit_edge((0, 192), (105, 297))
    v.lit_edge((105, 148.5), (105, 297))
    v.fold_line((0, 43.5), (105, 297))
    v.fold_line((210, 43.5), (105, 297))
    v.marks([(0, 0), (210, 0), (0, 192), (210, 192), (105, 297), (105, 192), (105, 0), (0, 96), (210, 96)])
    v.arrow((40, 232), (103, 225), -0.25)
    v.arrow((170, 232), (107, 225), 0.25)
    note(f, 722, 196, ["let go on the", "crease: the line", "waits, nothing", "is folded yet"], 1)
    note(f, 722, 300, ["“Fold both sides”", "or Enter makes it:", "one move, one", "row, one undo"], 2)
    note(f, 252, 430, ["the panel holds", "every value of", "the fold"], 3)
    f.save("gesture-dart-3.svg")


KITE = [(0, 0), (210, 0), (210, 43.5), (105, 297), (0, 43.5)]


def dart_4():
    f, v, _ = desktop("Dart, move 4: a bottom corner is carried onto the other bottom corner, which folds the plane in half",
                      ["0  Unfolded sheet", "1  Crease", "2  Valley folds, both sides", "3  Valley folds, both sides"], 3,
                      hint_lines=["The corner lands on the corner: the paper folds in half, along the crease.",
                                  "Let go to keep the line."])
    v.sheet(KITE)
    v.sheet([(0, 43.5), (105, 297), (105, 148.5)], FLAP)
    v.sheet([(210, 43.5), (105, 297), (105, 148.5)], FLAP)
    v.crease((105, 0), (105, 148.5))
    v.ghost([(105, 0), (210, 0), (210, 43.5), (105, 297)])
    v.fold_line((105, 0), (105, 297))
    v.marks([(0, 0), (210, 0), (0, 43.5), (210, 43.5), (105, 297), (105, 148.5), (105, 0)])
    v.ring((0, 0))
    v.ring((210, 0))
    v.arrow((0, 0), (204, 4), -0.22)
    v.cursor((211, 1))
    note(f, 252, 440, ["take the corner"], 1)
    note(f, 722, 420, ["lay it on the", "other corner"], 2)
    note(f, 722, 250, ["the left half would", "lie on the right"], 3)
    f.save("gesture-dart-4.svg")


def dart_5():
    nose, tail = (105, 297), (164.08, 0)
    wing = [tail, (210, 0), (210, 43.5), nose]
    f, v, _ = desktop("Dart, move 5: the slanted edge was laid on the centre fold; both wings fold with one press",
                      ["0  Unfolded sheet", "1  Crease", "2  Valley folds, both sides", "3  Valley folds, both sides",
                       "4  Valley fold", "5  Valley folds, both sides"], 5,
                      hint_lines=["The edge lies along the centre fold. A valley fold on both sides: the wing",
                                  "underneath folds the other way, behind. Not folded yet."],
                      row="Fold both sides", flaps_off=False,
                      this_fold=[("Takes", "the slanted edge"), ("Lays it on", "the centre fold"), ("Kind", "Valley"),
                                 ("Does", "Plain fold"), ("Flaps", "Top 2 of 4"), ("Sides", "Both sides"), ("Moves", "the taken part")])
    v.sheet([(105, 0), (210, 0), (210, 43.5), nose])
    v.ghost([reflect(q, nose, tail) for q in wing])
    v.lit_edge(nose, (210, 43.5))
    v.lit_edge(nose, (105, 0))
    v.fold_line(nose, tail)
    v.marks([(105, 0), (210, 0), (210, 43.5), nose])
    v.arrow((180, 116), (107, 120), 0.3)
    note(f, 722, 196, ["the slanted edge", "was taken ..."], 1)
    note(f, 252, 250, ["... and laid on", "the centre fold"], 2)
    note(f, 722, 300, ["the wing would lie", "here; the other one", "under the packet"], 3)
    f.save("gesture-dart-5.svg")


def line_taps():
    f, v, _ = desktop("A line by two taps: a wing fold 40 mm from the centre fold",
                      ["0  Unfolded sheet", "1  Valley fold", "2  Valley folds, both sides"], 2,
                      hint_lines=["The fold runs through both points and leaves the bottom edge at a right angle.",
                                  "A valley fold on both sides. Not folded yet."],
                      row="Fold both sides",
                      this_fold=[("Line", "through 2 points"), ("Point 1", "40 mm on the edge"), ("Point 2", "straight across"),
                                 ("Kind", "Valley"), ("Does", "Plain fold"), ("Flaps", "Top 1 of 2"), ("Sides", "Both sides"),
                                 ("Moves", "the smaller part")])
    v.sheet(HALF)
    v.ghost([(80, 0), (145, 0), (145, 297), (80, 297)])
    v.lit_edge((105, 0), (145, 0))
    v.fold_line((145, 0), (145, 297))
    v.marks([(105, 0), (210, 0), (210, 297), (105, 297), (157.5, 0), (157.5, 297), (105, 148.5), (210, 148.5)])
    v.ring((145, 0))
    v.dot((145, 297))
    v.cursor((146, 296))
    note(f, 722, 470, ["tap the bottom", "edge: 40 mm, to", "type in the panel"], 1)
    note(f, 722, 196, ["tap the dot straight", "across: the fold", "leaves the edge", "square"], 2)
    note(f, 252, 430, ["the smaller part", "moves; “Other", "side” turns that"], 3)
    f.save("gesture-line.svg")


def reverse():
    a, p, q = (105, 297), (105, 217), (165, 297)
    f, v, places = desktop("A reverse fold: a line by two taps across a folded corner, then a choice from Other folds",
                           ["0  Unfolded sheet", "1  Valley fold", "2  Inside reverse fold"], 2, mirror=False,
                           hint_lines=["An inside reverse fold. Not folded yet.", "Dashed: under other paper."],
                           badge=True, other_open=True, hint_bottom=True, x0=330)
    v.sheet(HALF)
    v.hidden([p, q, reflect(a, p, q)])
    v.fold_line(p, q)
    v.marks([(105, 0), (210, 0), (210, 297), a, (105, 148.5), (210, 148.5), (157.5, 297), (157.5, 0)])
    v.ring(p)
    v.ring(q)
    v.arrow(a, reflect(a, p, q), 0.3)
    # The list "What the line does" under its button.
    x, y = places["Other folds"], 78
    f.rect(x, y, 272, 248, "#FFFFFF", INK, 1.2, rx=3)
    f.text(x + 10, y + 20, "What the line does", 13, PENCIL)
    entries = [("Plain fold", "The tip folds over, both layers.", False, False),
               ("Tuck", "No layers lie above this flap here.", True, False),
               ("Inside reverse fold", "The tip turns in between its layers.", False, True),
               ("Outside reverse fold", "The tip wraps around its layers.", False, False),
               ("Squash", "The flap opens and is pressed flat.", False, False)]
    yy = y + 30
    for name, words, off, chosen in entries:
        if chosen:
            f.rect(x + 4, yy, 264, 40, MARKER, "none")
        f.text(x + 12, yy + 16, ("✓ " if chosen else "") + name, 13, PENCIL if off else INK, "start", "bold")
        f.text(x + 12, yy + 33, words, 13, PENCIL if off else INK)
        yy += 43
    note(f, 246, 190, ["two taps on the", "folded corner", "drew the line"], 1)
    note(f, 246, 84, ["the yellow mark on", "“Other folds”: this", "line can do more"], 2)
    note(f, 640, 340, ["choose what the line does;", "a grey entry says what it", "needs"], 3)
    note(f, 246, 330, ["dashed: the tip", "ends between", "the layers"], 4)
    f.save("gesture-reverse.svg")


def squash():
    m, b, a = (105, 192), (210, 297), (105, 297)
    d, d2, a2 = (148.5, 297), (210, 235.5), (179.25, 266.25)
    f, v, _ = desktop("A squash: the hinge by two taps, Squash chosen from Other folds; the line waits",
                      ["0  Unfolded sheet", "1  Valley fold", "2  Squash"], 2, mirror=False,
                      hint_lines=["A squash: the flap opens and is pressed flat on this line.",
                                  "Not folded yet. Dashed: under other paper."],
                      row="Fold", badge=True,
                      this_fold=[("Line", "through 2 points"), ("Point 1", "105 mm on the fold"), ("Point 2", "the corner"),
                                 ("Kind", "Valley"), ("Does", "Squash"), ("Opens at", "the folded edge"), ("Flaps", "All"),
                                 ("Sides", "This side only")])
    v.sheet(HALF)
    v.ghost([m, b, d2])
    v.hidden([m, a2, d])
    v.fold_line(m, b)
    v.marks([(105, 0), (210, 0), b, a, (210, 148.5), (157.5, 297), (157.5, 0)])
    v.ring(m)
    v.ring(b)
    v.arrow(a, a2, -0.3)
    note(f, 252, 250, ["two taps drew the", "hinge of the squash"], 1)
    note(f, 722, 196, ["the corner of the", "folded edge opens", "and lands on the", "hinge"], 2)
    note(f, 722, 330, ["grey: the flap,", "pressed flat"], 3)
    note(f, 252, 470, ["one move and", "one row: “Squash”"], 4)
    f.save("gesture-squash.svg")


def mirrored():
    f, v, _ = desktop("A mirrored fold: one corner carried onto a mark, the other side made by the same press",
                      ["0  Unfolded sheet", "1  Crease", "2  Valley folds, both sides", "3  Valley fold", "4  Crease"], 4,
                      hint_lines=["The corner lands on the crossing of two creases.",
                                  "Mirror is on: the other corner follows. Let go to keep the line."])
    v.sheet([(0, 0), (210, 0), (210, 192), (0, 192)])
    v.sheet([(0, 192), (210, 192), (105, 87)], FLAP)
    v.crease((105, 192), (105, 87))
    v.crease((0, 117), (210, 117))
    v.mirror_line((105, 0), (105, 192))
    v.ghost([(0, 81), (79.3, 192), (105, 117)])
    v.ghost([(210, 81), (130.7, 192), (105, 117)])
    v.fold_line((0, 81), (79.3, 192))
    v.fold_line((210, 81), (130.7, 192))
    v.marks([(0, 0), (210, 0), (210, 192), (105, 87), (0, 117), (210, 117), (105, 192), (105, 0)])
    v.ring((0, 192))
    v.ring((105, 117))
    v.arrow((0, 192), (100, 121), -0.22)
    v.arrow((210, 192), (110, 121), 0.22)
    v.cursor((106, 116))
    note(f, 252, 250, ["take one corner"], 1)
    note(f, 252, 400, ["lay it on the mark", "where the creases", "cross"], 2)
    note(f, 722, 250, ["the mirror image", "across the dash-dot", "line: same press,", "same move"], 3)
    f.save("gesture-mirror.svg")


def phone():
    f = Fig(390, 780, "The phone layout: the top row in one line, the hint, the lens over the finger")
    f.rect(0.5, 0.5, 389, 779, MAT, INK, 1, rx=10)
    f.rect(0.5, 0.5, 389, 42, PAPER, INK, 1, rx=10)
    x = 10
    for i, name in enumerate(["1  Fold", "2  Shape", "3  Throw"]):
        f.rect(x, 8, 72, 26, INK if i == 0 else "#FFFFFF", INK, 1)
        f.text(x + 36, 26, name, 13, "#FFFFFF" if i == 0 else INK, "middle")
        x += 72
    f.text(300, 27, "↶   ↷   ≡", 16, INK)
    top_row(f, 195, 52, "valley", True, h=40, compact=True)
    hint(f, 195, 100, ["The corner lands on the crease. The fold runs", "through the end of the crease, marked yellow.",
                       "Let go to keep the line."], 372)
    s = 1.22
    v = View(f, 195 - 105 * s, 668, s)
    v.sheet(A4)
    v.lit_edge((105, 0), (105, 297))
    v.ghost([(0, 192), (105, 297), (105, 192)])
    v.ghost([(210, 192), (105, 297), (105, 192)])
    v.fold_line((0, 192), (105, 297))
    v.fold_line((210, 192), (105, 297))
    v.marks(A4_MARKS)
    for y in (277.8, 115.1):
        v.dot((105, y))
    v.ring((0, 297))
    v.dot((105, 192))
    v.arrow((0, 297), (101, 196), -0.2)
    v.finger((105, 192))
    # The lens above the finger shows what the finger hides.
    cx, cy = v.p((105, 192))
    cy -= 78
    f.circle((cx, cy), 46, "#FFFFFF", INK, 1.6)
    f.line((cx, cy - 46), (cx, cy + 46), MARKER, 7)
    f.line((cx, cy - 46), (cx, cy + 46), INK, 1.2)
    f.line((cx - 32, cy + 32), (cx, cy), VALLEY, 2.4, dash="9 5")
    f.line((cx + 32, cy + 32), (cx, cy), VALLEY, 2.4, dash="9 5")
    f.circle((cx, cy), 6, MARKER, INK, 1.3)
    f.rect(0.5, 716, 389, 63.5, PAPER, INK, 1, rx=10)
    f.line((175, 726), (215, 726), INK, 3, cap="round")
    for i, name in enumerate(["Steps", "Pattern", "Balance"]):
        f.text(65 + 130 * i, 757, name, 14, INK, "middle", "bold" if i == 0 else "normal")
    f.save("gesture-phone.svg")


def pairs():
    f = Fig(900, 356, "What a drag and two taps mean: the three pairs of the drag, and the line by taps")
    panels = [
        ("Corner on corner", ["The fold lies halfway", "between the two."]),
        ("Corner on crease or edge", ["It slides along the line and", "snaps to the yellow dots."]),
        ("Edge on edge or crease", ["The fold halves the angle", "between the two."]),
        ("Two taps", ["The fold runs through", "both points."]),
    ]
    s = 0.62
    for i, (title, words) in enumerate(panels):
        x = 8 + 223 * i
        f.rect(x, 8, 215, 340, MAT, INK, 1, rx=3)
        f.text(x + 107.5, 30, title, 13, INK, "middle", "bold")
        v = View(f, x + 107.5 - 105 * s, 238, s)
        v.sheet(A4)
        if i == 0:
            v.ghost([(0, 148.5), (210, 148.5), (210, 297), (0, 297)])
            v.fold_line((0, 148.5), (210, 148.5))
            v.marks(A4_MARKS)
            v.ring((0, 0))
            v.ring((0, 297))
            v.arrow((0, 0), (0, 290), -0.25)
        elif i == 1:
            v.lit_edge((105, 0), (105, 297))
            v.ghost([(0, 192), (105, 297), (105, 192)])
            v.fold_line((0, 192), (105, 297))
            v.marks(A4_MARKS)
            for y in (277.8, 115.1, 192):
                v.dot((105, y))
            v.ring((0, 297))
            v.arrow((0, 297), (100, 197), -0.2)
        elif i == 2:
            v.ghost([(0, 0), (210, 210), (0, 210)])
            v.lit_edge((0, 0), (210, 0))
            v.lit_edge((0, 0), (0, 297))
            v.fold_line((0, 0), (210, 210))
            v.marks(A4_MARKS)
            v.arrow((120, 0), (4, 120), 0.3)
        else:
            v.ghost([(0, 148.5), (210, 148.5), (210, 297), (0, 297)])
            v.fold_line((0, 148.5), (210, 148.5))
            v.marks(A4_MARKS)
            v.ring((0, 148.5))
            v.ring((210, 148.5))
        f.rect(x + 6, 256, 203, 84, "#FFFFFF", GRID, 1)
        f.text(x + 107.5, 278, "drag" if i < 3 else "tap, tap", 13, MOUNTAIN, "middle", "bold")
        for j, w in enumerate(words):
            f.text(x + 107.5, 300 + 18 * j, w, 13, INK, "middle")
    f.save("gesture-pairs.svg")


LINE_TOOLS = [("Point to point", 116), ("Edge to edge", 108), ("Two points", 94), ("Align", 64), ("Free", 56)]


def line_tools():
    """The optional row of line tools, shown by the setting "Line tools", with "Align" chosen."""
    f, v, _ = desktop("The row of line tools: shown by a setting in the menu, under the top row; Align is chosen",
                      ["0  Unfolded sheet", "1  Crease"], 1)
    # The menu button of the top bar, and its menu, drawn open beside the paper.
    button(f, 858, 6, 32, 23, "≡")
    mx, my = 712, 214
    f.line((874, 30), (mx + 176, my), PENCIL, 1, dash="3 3")
    f.rect(mx, my, 176, 98, "#FFFFFF", INK, 1.2, rx=3)
    for i, (label, checked) in enumerate([("Gallery", False), ("Line tools", True), ("About", False)]):
        yy = my + 6 + 30 * i
        if checked:
            f.rect(mx + 4, yy, 168, 26, MARKER, "none")
        f.text(mx + 14, yy + 18, ("✓  " if checked else "     ") + label)
    # The row of line tools, under the top row, with the keys in the corners.
    cx = (PANEL + 900) / 2
    total = sum(w + 6 for _, w in LINE_TOOLS) - 6
    x = cx - total / 2
    for i, (label, w) in enumerate(LINE_TOOLS):
        button(f, x, 80, w, 28, label, chosen=label == "Align")
        f.text(x + w - 4, 91, str(i + 1), 9, "#FFFFFF" if label == "Align" else PENCIL, "end")
        x += w + 6
    hint(f, cx, 116, ["Align is chosen: a press on the paper goes to it.",
                      "Press Align again or Escape to fold by dragging and tapping."], 520)
    v.sheet(A4)
    v.crease((105, 0), (105, 297))
    v.marks(A4_MARKS + [(105, 148.5)])
    # The line Align made: the corner onto the crease, the fold through the crease's end.
    v.ghost([(0, 192), (105, 297), (105, 192)])
    v.fold_line((0, 192), (105, 297))
    v.ring((0, 297))
    v.cursor((106, 190))
    note(f, 252, 300, ["the row of line", "tools: off by", "default"], 1)
    note(f, 252, 400, ["keys 1 to 5 act", "only while the", "row shows"], 2)
    note(f, 712, 330, ["the setting, in", "the menu of the", "top bar"], 3)
    note(f, 712, 430, ["a chosen tool takes", "presses on the paper", "until it is let go"], 4)
    f.save("gesture-line-tools.svg")


if __name__ == "__main__":
    for draw in (pairs, dart_1, dart_2, dart_3, dart_4, dart_5, line_taps, reverse, squash, mirrored, phone, line_tools):
        draw()
