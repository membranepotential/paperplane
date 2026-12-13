"""Draws the figures of docs/flight/measurements.md as SVG files beside this script.

Run: python3 docs/flight/img/measurement_figures.py

The classic dart's sizes come from the flight model (the preset classic_dart.ron,
printed by `the_drop_of_the_rear_corner_in_a_hand` in
crates/paper-flight/src/flex/targets/coin.rs): the wing fold is 302.8 mm long, the wing's
rear corner lies 45.0 mm from the fold and 8.9 mm behind the fold's rear end, the
widest point 53.6 mm from the fold and 33.7 mm in front of it, the keel is 57.9 mm
deep at the tail. Every figure has a light background of its own and dark strokes,
so that it reads in a Markdown reader with a dark theme.
"""

import math
from pathlib import Path

HERE = Path(__file__).parent
INK = "#1d1d1f"
PAPER = "#ffffff"
BACK = "#f6f4ee"
ACCENT = "#b3261e"
BLUE = "#1f5fa8"
GREY = "#8a8a8a"
WOOD = "#d9c3a0"
FONT = "font-family='DejaVu Sans, Arial, sans-serif'"

# The dart in the plane of one wing, millimetres: `a` along the wing fold from its
# rear end toward the nose, `c` across it, outward.
FOLD = 302.8
CORNER = (-8.9, 45.0)
WIDEST = (33.7, 53.6)
KEEL_TAIL = 57.9
COIN_R = 8.125
COIN = (0.6, 38.6)  # the coin's centre in the rear corner, from the model
LINE_106 = 106.0
EDGE_106 = (FOLD - LINE_106) * math.tan(math.radians(11.25))  # 39.1 mm


def svg(name, width, height, body, title):
    text = (
        f"<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' "
        f"viewBox='0 0 {width} {height}' {FONT} font-size='15'>\n"
        f"<title>{title}</title>\n"
        f"<rect x='0' y='0' width='{width}' height='{height}' fill='{BACK}'/>\n"
        f"<defs><marker id='arrow' viewBox='0 0 10 10' refX='9' refY='5' markerWidth='7' markerHeight='7' "
        f"orient='auto-start-reverse'><path d='M0,0 L10,5 L0,10 z' fill='{INK}'/></marker></defs>\n"
        + "\n".join(body)
        + "\n</svg>\n"
    )
    (HERE / name).write_text(text)


def line(x1, y1, x2, y2, color=INK, width=1.5, dash=None, arrows=False):
    d = f" stroke-dasharray='{dash}'" if dash else ""
    m = " marker-start='url(#arrow)' marker-end='url(#arrow)'" if arrows else ""
    return f"<line x1='{x1:.1f}' y1='{y1:.1f}' x2='{x2:.1f}' y2='{y2:.1f}' stroke='{color}' stroke-width='{width}'{d}{m}/>"


def arrow(x1, y1, x2, y2, color=INK, width=1.5):
    return (
        f"<line x1='{x1:.1f}' y1='{y1:.1f}' x2='{x2:.1f}' y2='{y2:.1f}' stroke='{color}' "
        f"stroke-width='{width}' marker-end='url(#arrow)'/>"
    )


def poly(points, fill=PAPER, stroke=INK, width=1.5, dash=None):
    d = f" stroke-dasharray='{dash}'" if dash else ""
    pts = " ".join(f"{x:.1f},{y:.1f}" for x, y in points)
    return f"<polygon points='{pts}' fill='{fill}' stroke='{stroke}' stroke-width='{width}'{d}/>"


def path(d, fill="none", stroke=INK, width=1.5, dash=None):
    s = f" stroke-dasharray='{dash}'" if dash else ""
    return f"<path d='{d}' fill='{fill}' stroke='{stroke}' stroke-width='{width}'{s}/>"


def rect(x, y, w, h, fill=PAPER, stroke=INK, width=1.5):
    return f"<rect x='{x:.1f}' y='{y:.1f}' width='{w:.1f}' height='{h:.1f}' fill='{fill}' stroke='{stroke}' stroke-width='{width}'/>"


def circle(x, y, r, fill="#c9a227", stroke=INK, width=1.2):
    return f"<circle cx='{x:.1f}' cy='{y:.1f}' r='{r:.1f}' fill='{fill}' stroke='{stroke}' stroke-width='{width}'/>"


def label(x, y, text, anchor="start", size=15, color=INK, weight="normal"):
    return (
        f"<text x='{x:.1f}' y='{y:.1f}' text-anchor='{anchor}' font-size='{size}' fill='{color}' "
        f"font-weight='{weight}'>{text}</text>"
    )


def coin_places():
    """(a) The dart from above, nose to the left, so that its right wing lies above: the coin in the rear corner K of the right wing (place A), and place B on the line 106 mm in front of the tail on the left wing."""
    s = 2.1  # px per mm
    x0, y0 = 690, 225  # the fold's rear end; the nose lies to the left

    def p(a, c, side=1):
        return (x0 - a * s, y0 - side * c * s)

    body = []
    for side in (1, -1):
        body.append(poly([p(FOLD, 0, side), p(*WIDEST, side), p(*CORNER, side), p(0, 0, side)]))
    body.append(line(*p(0, 0), *p(FOLD, 0), width=2.2))
    body.append(label(p(FOLD, 0)[0] - 6, p(FOLD, 0)[1] + 5, "nose", anchor="end", size=14))
    body.append(label(p(0, 0)[0] + 8, p(0, 0)[1] + 5, "tail", size=14))
    body.append(label(p(200, 0)[0], p(200, 0)[1] - 8, "wing folds (the keel hangs below them)", anchor="middle", size=13, color=GREY))
    body.append(label(p(150, 12)[0], p(150, 12)[1], "right wing", anchor="middle", size=14))
    body.append(label(p(150, 8, -1)[0], p(150, 8, -1)[1] + 12, "left wing", anchor="middle", size=14))
    # Right wing: the coin in the rear corner K.
    cx, cy = p(*COIN)
    body.append(circle(cx, cy, COIN_R * s))
    body.append(label(cx, cy + 5, "1 c", anchor="middle", size=13))
    kx, ky = p(*CORNER)
    body.append(circle(kx, ky, 3.5, fill=ACCENT, stroke=ACCENT))
    body.append(label(kx + 8, ky - 10, "K", size=15, color=ACCENT, weight="bold"))
    tx, ty = p(70, 60)
    body.append(label(tx, ty - 30, "A: the coin's rim touches", anchor="end", size=14))
    body.append(label(tx, ty - 12, "the trailing edge and the outer edge", anchor="end", size=14))
    body.append(arrow(tx + 4, ty - 18, cx - 14, cy - 8))
    # Left wing: the line 106 mm in front of the fold's rear end.
    e = p(LINE_106, EDGE_106, -1)
    body.append(line(*p(LINE_106, 0, -1), *e, color=BLUE, dash="5,4"))
    c = p(LINE_106, EDGE_106 - 10, -1)
    body.append(circle(c[0], c[1], COIN_R * s, fill="none", stroke=BLUE, width=1.5))
    body.append(circle(c[0], c[1], 2.5, fill=BLUE, stroke=BLUE))
    body.append(label(c[0] - 22, c[1] + 5, "B: coin's centre C, 10 mm in from E", anchor="end", size=14, color=BLUE))
    body.append(circle(e[0], e[1], 3.5, fill=BLUE, stroke=BLUE))
    body.append(label(e[0] - 10, e[1] + 18, "E: on the edge, 39 mm from the fold", anchor="end", size=14, color=BLUE))
    # Dimension: 106 mm along the fold.
    yd = p(0, 0, -1)[1] - 22
    body.append(line(p(0, 0)[0], yd, p(LINE_106, 0)[0], yd, arrows=True))
    body.append(label((p(0, 0)[0] + p(LINE_106, 0)[0]) / 2, yd - 6, "106 mm along the fold", anchor="middle", size=14))
    body.append(label(20, 32, "Seen from above, nose to the left. Place A: the rear corner K of the right wing.", size=15, weight="bold"))
    body.append(label(20, 52, "Place B: the line 106 mm in front of the tail on the left wing.", size=15, weight="bold", color=BLUE))
    body.append(label(20, 420, "Drawn to scale from the model's classic dart (A4). The 1-cent coin is 16.25 mm across.", size=13, color=GREY))
    svg("coin-places.svg", 760, 435, body, "Where the coin lies on the wing")


def book_hold():
    """(b) The dart from behind, its keel between two upright books; the ruler stands on the table."""
    s = 3.0
    xk, yf = 330, 150  # keel's centre line; height of the wing folds
    body = []
    table = 470
    body.append(rect(0, table, 760, 30, fill=WOOD, stroke=INK))
    body.append(label(20, table + 21, "table", size=14))
    top = yf + 25 * s
    for x, w in ((xk - 2 - 30 * s, 30 * s), (xk + 2, 30 * s)):
        body.append(rect(x, top, w, table - top, fill="#e9e1d0"))
    body.append(label(xk - 15 * s - 2, table - 20, "book", anchor="middle", size=14))
    body.append(label(xk + 15 * s + 2, table - 20, "book", anchor="middle", size=14))
    body.append(label(xk, table - 50, "rubber band", anchor="middle", size=13, color=GREY))
    body.append(line(xk - 2 - 30 * s, table - 62, xk + 2 + 30 * s, table - 62, color=GREY, width=3))
    # The keel: two walls pressed together, from the folds down 57.9 mm at the tail.
    body.append(rect(xk - 2, yf, 4, KEEL_TAIL * s, fill=PAPER))
    # Wings, level, and the left wing loaded, turned by 32°.
    body.append(line(xk - 2, yf, xk - 2 - 45 * s, yf, width=2.5))
    t = math.radians(32)
    body.append(line(xk + 2, yf, xk + 2 + 45 * s * math.cos(t), yf + 45 * s * math.sin(t), color=ACCENT, width=2.5))
    body.append(line(xk + 2, yf, xk + 2 + 45 * s, yf, width=2.5, dash="6,4"))
    kx, ky = xk + 2 + 45 * s * math.cos(t), yf + 45 * s * math.sin(t)
    # The coin, seen edge on, lying on the wing 38.6 mm from the fold.
    mx, my = xk + 2 + 38.6 * s * math.cos(t), yf + 38.6 * s * math.sin(t)
    body.append(f"<rect x='{mx - 8.1 * s:.1f}' y='{my - 6:.1f}' width='{16.25 * s:.1f}' height='5' fill='#c9a227' stroke='{INK}' transform='rotate({math.degrees(t):.1f} {mx:.1f} {my:.1f})'/>")
    body.append(label(mx + 22, my - 14, "coin", size=14))
    body.append(circle(xk + 2 + 45 * s, yf, 3.5, fill=INK, stroke=INK))
    body.append(circle(kx, ky, 3.5, fill=ACCENT, stroke=ACCENT))
    # The ruler standing on the table, beside the corner.
    rx = xk + 2 + 45 * s + 30
    body.append(rect(rx, 90, 26, table - 90, fill="#fbf7e6"))
    for i in range(0, int((table - 90) / 6)):
        y = table - i * 6
        body.append(line(rx, y, rx + (12 if i % 5 == 0 else 6), y, width=1))
    body.append(line(xk + 2 + 45 * s + 6, yf, rx - 2, yf, dash="3,3"))
    body.append(line(kx + 6, ky, rx - 2, ky, color=ACCENT, dash="3,3"))
    body.append(label(rx + 34, yf + 5, "h₀: corner, no coin", size=15))
    body.append(label(rx + 34, ky + 5, "h₁: corner, coin on it", size=15, color=ACCENT))
    body.append(label(rx + 34, (yf + ky) / 2 + 5, "drop = h₀ − h₁", size=15, weight="bold"))
    body.append(label(rx + 13, 82, "ruler", anchor="middle", size=14))
    # Dimension: 25 mm from the wing folds down to the books' tops.
    xd = xk - 2 - 30 * s - 30
    body.append(line(xd, yf, xd, top, arrows=True))
    body.append(line(xd - 8, yf, xk - 2 - 45 * s - 4, yf, color=GREY, dash="3,3"))
    body.append(line(xd - 8, top, xk - 2 - 30 * s, top, color=GREY, dash="3,3"))
    body.append(label(xd - 8, (yf + top) / 2 + 5, "25 mm", anchor="end", size=15, weight="bold"))
    body.append(label(xk - 8, top - 8, "keel", anchor="end", size=14))
    body.append(label(xk - 2 - 45 * s, yf - 14, "left wing", size=14))
    body.append(label(xk + 2 + 22 * s, yf - 14, "right wing", anchor="middle", size=14))
    body.append(label(20, 30, "Seen from behind: the keel's rear part pinched between two upright books; place A.", size=15, weight="bold"))
    body.append(label(20, 50, "Nothing touches the wings. The ruler stands on the table beside the corner.", size=15))
    svg("book-hold.svg", 760, 510, body, "The hold, and what is measured from where to where")


def hanging_sheet():
    """(c) The hanging sheet from the side: overhang L, drop d."""
    s = 3.2
    body = []
    edge_x, top = 330, 160
    body.append(rect(0, top, edge_x, 26, fill=WOOD))
    body.append(label(20, top + 19, "table", size=14))
    body.append(rect(edge_x - 200, top - 34, 200, 32, fill="#e9e1d0"))
    body.append(label(edge_x - 100, top - 13, "book", anchor="middle", size=14))
    body.append(line(edge_x - 290, top - 1.5, edge_x, top - 1.5, width=2.5))
    body.append(label(edge_x - 290, top - 10, "sheet", size=14))
    # The free part, drawn with the beam's shape for 74 mm and a drop of 15 mm.
    L, d = 74, 15
    pts = []
    for i in range(41):
        u = i / 40
        x = edge_x + L * s * (u - 0.02 * u**3)
        y = top - 1.5 + d * s * (6 * u**2 - 4 * u**3 + u**4) / 3
        pts.append((x, y))
    body.append(path("M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in pts), width=2.5))
    ex, ey = pts[-1]
    body.append(circle(ex, ey, 3.5, fill=ACCENT, stroke=ACCENT))
    # The overhang, measured on the flat sheet before it hangs.
    body.append(line(edge_x, top - 70, edge_x + L * s, top - 70, arrows=True))
    body.append(line(edge_x, top - 76, edge_x, top - 2, color=GREY, dash="3,3"))
    body.append(line(edge_x + L * s, top - 76, edge_x + L * s, top - 6, color=GREY, dash="3,3"))
    body.append(label(edge_x + L * s / 2, top - 78, "overhang L, to the mm", anchor="middle", size=15, weight="bold"))
    # The ruler held upright against the table's edge, and the drop.
    rx = edge_x + L * s + 36
    body.append(rect(rx, top - 30, 24, 160, fill="#fbf7e6"))
    for i in range(0, 27):
        y = top - 30 + i * 6
        body.append(line(rx, y, rx + (12 if i % 5 == 0 else 6), y, width=1))
    body.append(line(edge_x, top, rx - 2, top, color=GREY, dash="3,3"))
    body.append(line(ex + 6, ey, rx - 2, ey, color=ACCENT, dash="3,3"))
    body.append(line(rx + 36, top, rx + 36, ey, arrows=True))
    body.append(label(rx + 46, top - 4, "table top", size=14))
    body.append(label(rx + 46, (top + ey) / 2 + 6, "drop d", size=15, weight="bold"))
    body.append(label(rx + 46, ey + 16, "free edge", size=14, color=ACCENT))
    body.append(label(20, 30, "The hanging sheet from the side.", size=15, weight="bold"))
    body.append(label(20, 50, "The book's edge lies exactly on the table's edge. Read the table top and the", size=15))
    body.append(label(20, 70, "free edge on the ruler; d is the difference.", size=15))
    body.append(label(20, 300, "Drawn to scale for L = 74 mm and d = 15 mm, the owner's reading of 2026-12-11.", size=13, color=GREY))
    svg("hanging-sheet.svg", 760, 315, body, "The hanging sheet: overhang and drop")


def sheet_directions():
    """(d) The two directions of the sheet, seen from above."""
    s = 0.75
    body = []
    edge_y = 340
    body.append(rect(0, 70, 760, edge_y - 70, fill=WOOD))
    body.append(label(20, 92, "table", size=14))
    body.append(label(380, edge_y + 82, "the table's edge; you stand here", anchor="middle", size=14))
    for x0, w, h, name, sub in ((90, 210, 297, "A: along the long side", "the 297 mm side crosses the edge"),
                                (400, 297, 210, "B: along the short side", "the 210 mm side crosses the edge")):
        x, y = x0, edge_y + 74 * s - h * s
        body.append(rect(x, y, w * s, h * s))
        body.append(rect(x, edge_y, w * s, 74 * s, fill="#fff3f0", stroke=ACCENT))
        body.append(label(x + w * s / 2, y - 24, name, anchor="middle", size=15, weight="bold"))
        body.append(label(x + w * s / 2, y - 8, sub, anchor="middle", size=13))
        body.append(arrow(x + w * s + 14, y + h * s - 10, x + w * s + 14, y + 10))
        body.append(label(x + w * s + 20, y + h * s / 2, f"{h} mm", size=14))
        body.append(label(x + w * s / 2, edge_y + 74 * s / 2 + 5, "74 mm hangs", anchor="middle", size=13, color=ACCENT))
        body.append(rect(x + 12, y + 12, 26, 22, fill=PAPER))
        body.append(label(x + 25, y + 29, "1", anchor="middle", size=15, weight="bold"))
    body.append(line(0, edge_y, 760, edge_y, width=2.5))
    body.append(label(20, 28, "Seen from above. Mark one face with a small 1 in a corner.", size=15, weight="bold"))
    body.append(label(20, 48, "Each direction twice: face 1 up, then face 1 down.", size=15))
    svg("sheet-directions.svg", 760, 440, body, "Which direction of the sheet is along the long side")


def tilt_test():
    """(e) The coin on a sheet on a tilted book: raise one end until the coin slides."""
    body = []
    table = 330
    body.append(rect(0, table, 760, 26, fill=WOOD))
    x0, length, h = 160, 420, 120
    ang = math.asin(h / length)
    x1, y1 = x0 + length * math.cos(ang), table - h
    body.append(poly([(x0, table), (x1, y1), (x1 + 30 * math.sin(ang), y1 + 30 * math.cos(ang) - 0), (x0 + 30 * math.sin(ang), table)], fill="#e9e1d0"))
    body.append(line(x0, table - 1, x1, y1 - 1, width=2.5))
    mx, my = x0 + 0.55 * (x1 - x0), table - 0.55 * h
    body.append(f"<rect x='{mx - 17:.1f}' y='{my - 7:.1f}' width='34' height='5' fill='#c9a227' stroke='{INK}' transform='rotate({-math.degrees(ang):.1f} {mx:.1f} {my:.1f})'/>")
    body.append(label(mx, my - 22, "coin", anchor="middle", size=14))
    body.append(line(x1 + 50, table, x1 + 50, y1, arrows=True))
    body.append(label(x1 + 60, (table + y1) / 2 + 5, "height H of the", size=15, weight="bold"))
    body.append(label(x1 + 60, (table + y1) / 2 + 24, "raised end", size=15, weight="bold"))
    body.append(line(x0, table + 46, x1, table + 46 - 0, arrows=True))
    body.append(label((x0 + x1) / 2, table + 66, "length B of the book (its cover, end to end)", anchor="middle", size=15))
    body.append(label(20, 30, "The coin's friction: a sheet of the same paper lies on the book.", size=15, weight="bold"))
    body.append(label(20, 50, "Raise one end slowly until the coin starts to slide; read H.", size=15))
    svg("tilt-test.svg", 760, 420, body, "The tilt test for the coin's friction")


def keel_opening():
    """(f) The dart lying free, from behind: the gap between the wing folds and the angles."""
    s = 2.6
    body = []
    table = 330
    body.append(rect(0, table, 760, 26, fill=WOOD))
    cx = 380
    half = math.radians(25)  # half the angle between the keel walls, drawn
    yb = table - 2
    yt = yb - KEEL_TAIL * s * math.cos(half)
    dx = KEEL_TAIL * s * math.sin(half)
    lx, rx = cx - dx, cx + dx
    body.append(line(cx, yb, lx, yt, width=2.5))
    body.append(line(cx, yb, rx, yt, width=2.5))
    w = math.radians(12)
    body.append(line(lx, yt, lx - 45 * s * math.cos(w), yt - 45 * s * math.sin(w), width=2.5))
    body.append(line(rx, yt, rx + 45 * s * math.cos(w), yt - 45 * s * math.sin(w), width=2.5))
    body.append(line(lx, yt - 40, rx, yt - 40, arrows=True, color=ACCENT))
    body.append(line(lx, yt - 46, lx, yt - 4, color=GREY, dash="3,3"))
    body.append(line(rx, yt - 46, rx, yt - 4, color=GREY, dash="3,3"))
    body.append(label(cx, yt - 48, "gap G between the wing folds", anchor="middle", size=15, weight="bold", color=ACCENT))
    body.append(path(f"M{cx - 22 * math.sin(half):.1f},{yb - 22 * math.cos(half):.1f} A22,22 0 0 1 {cx + 22 * math.sin(half):.1f},{yb - 22 * math.cos(half):.1f}"))
    body.append(label(cx, yb - 30, "keel angle", anchor="middle", size=13))
    body.append(label(cx + 40, yb - 6, "keel's lower edge", size=13))
    body.append(label(lx - 45 * s * math.cos(w), yt - 45 * s * math.sin(w) - 10, "wing", size=14))
    body.append(label(20, 30, "The dart lying free on the table, seen straight from behind (the tail).", size=15, weight="bold"))
    body.append(label(20, 50, "Measure G at the tail, or take a photo from behind at the table's height.", size=15))
    svg("keel-opening.svg", 760, 370, body, "How far the keel stands open")


def throw_film():
    """(g) A throw filmed from the side, in front of a wall with two marks."""
    body = []
    floor = 360
    body.append(rect(0, floor, 760, 24, fill=WOOD))
    body.append(rect(40, 60, 680, floor - 60, fill="#efece4", stroke=GREY))
    body.append(label(60, 84, "wall", size=14, color=GREY))
    for x in (230, 530):
        body.append(rect(x - 3, 140, 6, 40, fill=ACCENT, stroke=ACCENT))
    body.append(line(230, 125, 530, 125, arrows=True))
    body.append(label(380, 117, "two marks, 1.00 m apart, measured", anchor="middle", size=15, weight="bold"))
    body.append(path("M90,230 C260,215 420,240 690,330", width=2, dash="7,5"))
    body.append(poly([(90, 230), (64, 224), (66, 236)], fill=INK))
    body.append(label(90, 260, "release height", size=14))
    body.append(line(80, 230, 80, floor, arrows=True))
    body.append(label(700, 352, "landing", anchor="end", size=14))
    body.append(label(370, 338, "the throw crosses the picture, about 1 m in front of the wall", anchor="middle", size=14))
    body.append(label(20, 30, "Seen from the phone: fixed on a stand 3 to 4 m from the wall, at shoulder height.", size=15, weight="bold"))
    body.append(label(20, 50, "Slow motion if the phone has it. Measure the distance to the landing with a tape.", size=15))
    svg("throw-film.svg", 760, 395, body, "A throw filmed from the side")


if __name__ == "__main__":
    for draw in (coin_places, book_hold, hanging_sheet, sheet_directions, tilt_test, keel_opening, throw_film):
        draw()
