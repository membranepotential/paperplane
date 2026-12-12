"""Planar free flight of a thin rectangular plate: the model of Li, Goodwill, Wang
and Ristroph (JFM 937 A6, 2022, eqs. 4.7-4.15, 5.1-5.7) beside a planar copy of the
strip model of paper-flight (docs/flight/model.md, formulas (9), (13)-(31)), with a
switch for every term in which the two differ.

Body frame: x' along the chord toward the leading edge, y' along the normal (up).
State: X, Y (world), theta (nose up), vx, vy (velocity of the centre of mass in
body axes), w (pitch rate). All SI.

Not the flight model itself: one strip stands for the twelve of the lattice, the
attached load is the thin-plate result scaled by Helmbold's slope, the energy
guard is left out. `check_against_cli.py` compares it with paper-cli.
"""
from __future__ import annotations

import math
from dataclasses import dataclass, field

RHO, NU, G = 1.225, 1.4607e-5, 9.80665
DEG = math.pi / 180


# ---------------------------------------------------------------- the plate
@dataclass(frozen=True)
class Plate:
    chord: float          # m, along the flight
    span: float           # m
    mass: float           # kg
    inertia: float        # kg m^2 about the centre of mass, pitch
    d: float              # m, centre of mass ahead of mid-chord

    @property
    def aspect(self) -> float:
        return self.span / self.chord

    @property
    def istar(self) -> float:
        """Li's and Andersen's I* = 32 I / (pi rho l^4), per span."""
        return 32 * (self.inertia / self.span) / (math.pi * RHO * self.chord ** 4)


def sheet(chord: float, span: float, gsm: float = 80.0) -> Plate:
    m = gsm * 1e-3 * chord * span
    return Plate(chord, span, m, m * chord ** 2 / 12, 0.0)


def folded(c0: float, span: float, strip: float, folds: int, gsm: float = 80.0) -> Plate:
    """A sheet of chord c0 whose leading edge is folded over `folds` times in strips
    of width `strip`: the front strip has folds + 1 layers (page 16, the owner's test)."""
    sigma = gsm * 1e-3
    c = c0 - folds * strip
    m_plate = sigma * c * span
    m_extra = sigma * folds * strip * span
    x_extra = c / 2 - strip / 2                      # from mid-chord
    m = m_plate + m_extra
    d = m_extra * x_extra / m
    inertia = (m_plate * c ** 2 / 12 + m_plate * d ** 2
               + m_extra * strip ** 2 / 12 + m_extra * (x_extra - d) ** 2)
    return Plate(c, span, m, inertia, d)


# ---------------------------------------------------------------- options
@dataclass(frozen=True)
class Ours:
    """The switches of the planar copy of our model. Defaults are the model of today."""
    c90: float | None = None           # None: formula (17) from the aspect ratio
    added_mass_factor: float | None = None   # None: formula (29); 1.0: plane flow
    eta: float | None = None           # None: Helmbold's share; 1.0: plane flow
    rot_lift_eta: float | None = None  # share of C_R in separated flow; None: eta
    c_r: float = 1.1
    stalls_later: float | None = None  # rad; None: table (24)
    stall_angle: float = 14 * DEG
    stall_width: float = 6 * DEG
    kv: float | None = None            # None: pi min(2/AR, 1)
    cp_shift: float = 3.5
    cp_attached0: float = 0.25         # attached centre ahead of mid-chord at 0 deg (only without lattice_3d)
    lattice_3d: bool = True            # attached load from the vortex lattice of the rectangle (as the model)
    cp_forward: float = 0.0            # D95 candidate: attached centre moved forward by this many chords
    turning: str = "ours"              # "ours": (20) about mid-chord; "li": blade elements about the centre of mass
    turning_c90: float | None = None   # None: same as c90
    kirchhoff_force: float = 0.0       # share of the force -w x P (Li keep 1)
    munk: float = 0.0                  # share of Munk's moment -v x P
    six_lattices: bool = True          # blend of the nose/tail and above/below lattices (9)
    upright_strips: str = "auto"       # strips of the above/below lattices: "chord", "span", "auto" (the short way)
    friction_extra: float = 0.008
    lindenburg: tuple = (0.56, 0.44)
    sep_centre: float = 0.2
    sep_peak: float = 0.0              # extra normal force near 45 deg, share of the plate force
    lag: float = 0.0                   # D96 candidate: the attached share follows its static value after this many chords of travel
    lag_separating: float | None = None  # the same while the share falls; None: as lag
    lift_lag: float = 0.0              # R15: the flow through the paper that the attached load sees follows the real one after this many chords
    chord_sum: bool = False             # R15: D95, the separated force summed at three Gauss points along the chord, no rule (20)
    kv_ahead: float = 0.0              # R15: vortex lift acts this many chords ahead of mid-chord (toward the edge the air comes from)


@dataclass(frozen=True)
class Li:
    cl1: float = 5.2
    cl2: float = 0.95
    cd0: float = 0.1
    cd1: float = 5.0
    cd90: float = 1.9
    c_r: float = 1.1
    kirchhoff_force: float = 1.0
    munk: float = 0.0


def helmbold(ar: float) -> float:
    return ar / (2 + math.sqrt(ar * ar + 4))


def attached_up_to(ar: float) -> float:
    table = [(0.5, 35), (0.75, 33), (1.0, 28), (1.25, 20), (1.5, 15), (1.75, 14), (2.0, 13)]
    if ar <= 0.5:
        return 35 * DEG
    if ar > 2.0:
        return (5 + 8 * 2 / ar) * DEG
    for (a0, v0), (a1, v1) in zip(table, table[1:]):
        if ar <= a1:
            return (v0 + (v1 - v0) * (ar - a0) / (a1 - a0)) * DEG
    raise AssertionError


def c90_of(ar: float) -> float:
    return min(1.11 + 0.02 * (ar + 1 / ar), 2.0)


def added_mass(p: Plate, factor: float | None):
    """Normal added mass and pitch inertia about mid-chord, with air density, formulas (28)-(30)."""
    c, b = p.chord, p.span
    m1 = math.pi / 4 * c * c * b           # strips along the chord
    m2 = math.pi / 4 * b * b * c           # strips along the span
    if factor is None:
        q = 1.27
        s = m1 ** -q + m2 ** -q
        mp = s ** (-1 / q)
        mu1 = mp * m1 ** -q / (s * m1)
        mu2 = mp * m2 ** -q / (s * m2)
    else:
        mp, mu1, mu2 = factor * m1, factor, 0.0
    ia = mu1 * math.pi / 128 * c ** 4 * b + mu2 * (math.pi / 4 * b * b) * c ** 3 / 12
    return RHO * mp, RHO * ia


# ---------------------------------------------------------------- the lattice of a flat rectangle
_LATTICE: dict = {}


def lattice(chord: float, span: float, strips: int = 12, panels: int = 4):
    """The vortex lattice of model.md section 5 on a flat rectangle, for air along the chord:
    horseshoes with the bound piece at a quarter of each panel and the control point at three
    quarters, the lattice ending a quarter of a strip width inside each side edge (TIP_INSET).
    Returns (S_w, T_w, S_q, T_q): normal force and its moment about mid-chord (positive toward
    the leading edge), each per unit of rho * U_t, for a unit flow through the paper (w) and for
    a unit pitch rate about mid-chord that lowers the leading edge's flow (through = -xi)."""
    key = (round(chord, 9), round(span, 9), strips, panels)
    if key in _LATTICE:
        return _LATTICE[key]
    width = span / (strips + 0.5)
    z0 = -strips * width / 2
    dx = chord / panels
    horseshoes, controls = [], []
    for i in range(strips):
        za, zb = z0 + i * width, z0 + (i + 1) * width
        for j in range(panels):
            x_le = chord / 2 - j * dx                     # xi of the panel's front
            horseshoes.append((x_le - 0.25 * dx, za, zb))
            controls.append((x_le - 0.75 * dx, 0.5 * (za + zb)))

    def ray(ax, az, px, pz):
        """Normal velocity at P of a unit vortex ray from A to xi = -infinity."""
        rz = pz - az
        rx = px - ax
        r = math.hypot(rx, rz)
        # t = (-1, 0); (t x r1)_y = t_z r_x - t_x r_z = r_z
        cross = rz
        return cross / (cross * cross) * (1 + (-rx) / r) / (4 * math.pi)

    def segment(ax, az, bx, bz, px, pz):
        r1x, r1z, r2x, r2z = px - ax, pz - az, px - bx, pz - bz
        cross = r1z * r2x - r1x * r2z                   # (r1 x r2)_y
        if abs(cross) < 1e-15:
            return 0.0
        r1, r2 = math.hypot(r1x, r1z), math.hypot(r2x, r2z)
        r0x, r0z = bx - ax, bz - az
        dot = r0x * (r1x / r1 - r2x / r2) + r0z * (r1z / r1 - r2z / r2)
        return cross / (cross * cross) * dot / (4 * math.pi)

    n = len(horseshoes)
    a = [[0.0] * n for _ in range(n)]
    for i, (px, pz) in enumerate(controls):
        for j, (xb, za, zb) in enumerate(horseshoes):
            a[i][j] = segment(xb, za, xb, zb, px, pz) + ray(xb, zb, px, pz) - ray(xb, za, px, pz)

    def solve(rhs):
        m = [row[:] + [r] for row, r in zip(a, rhs)]
        for col in range(n):
            piv = max(range(col, n), key=lambda r: abs(m[r][col]))
            m[col], m[piv] = m[piv], m[col]
            for r in range(col + 1, n):
                f = m[r][col] / m[col][col]
                if f:
                    for k in range(col, n + 1):
                        m[r][k] -= f * m[col][k]
        x = [0.0] * n
        for r in range(n - 1, -1, -1):
            x[r] = (m[r][n] - sum(m[r][k] * x[k] for k in range(r + 1, n))) / m[r][r]
        return x

    out = []
    for through in ([1.0] * n, [-px for px, _ in controls]):
        gam = solve([-t for t in through])
        s = sum(g * (zb - za) for g, (_, za, zb) in zip(gam, horseshoes))
        t = sum(g * (zb - za) * xb for g, (xb, za, zb) in zip(gam, horseshoes))
        out += [s, t]
    if out[0] < 0:
        out = [-v for v in out]
    _LATTICE[key] = tuple(out)
    return _LATTICE[key]


# ---------------------------------------------------------------- our loads
_STATIC = [1.0]


def ours_loads(p: Plate, o: Ours, vx: float, vy: float, w: float, share: float | None = None, through_att: float | None = None):
    """Force (body axes) and torque about the centre of mass of the air loads of our model."""
    c, b, d = p.chord, p.span, p.d
    area = c * b
    ar = p.aspect
    eta = helmbold(ar) if o.eta is None else o.eta
    kv = math.pi * min(2 / ar, 1) if o.kv is None else o.kv
    later = (attached_up_to(ar) - 5 * DEG) if o.stalls_later is None else o.stalls_later
    c90 = c90_of(ar) if o.c90 is None else o.c90
    c90t = c90 if o.turning_c90 is None else o.turning_c90
    rl_eta = eta if o.rot_lift_eta is None else o.rot_lift_eta
    xm = -d                                   # mid-chord from the centre of mass
    vn = vy + w * xm                          # normal velocity of the paper at mid-chord
    speed = math.hypot(vx, vn)
    fx = fy = tau = 0.0
    if speed < 1e-9:
        return 0.0, 0.0, -RHO * c90t * c ** 4 * b * w * abs(w) / 64
    through = -vn
    in_plane = abs(vx)
    alpha = math.atan2(abs(through), in_plane)

    # weights of the lattices (9), from the velocity of the centre of mass
    vc = math.hypot(vx, vy)
    if o.six_lattices and vc > 1e-9:
        cosx, cosy = vx / vc, vy / vc
        raw = {"nose": max(cosx - 0.5, 0) ** 2, "tail": max(-cosx - 0.5, 0) ** 2,
               "up": max(abs(cosy) - 0.5, 0) ** 2}
        tot = sum(raw.values())
        wts = {k: v / tot for k, v in raw.items()}
    else:
        wts = {"nose": 1.0 if vx >= 0 else 0.0, "tail": 0.0 if vx >= 0 else 1.0, "up": 0.0}

    def turning_drag(share: float):
        nonlocal tau
        if o.turning == "ours":
            tau += -share * RHO * c90t * c ** 4 * b * w * abs(w) / 64
        else:  # Li (4.15): blade elements about the centre of mass
            x = 2 * d / c
            tau += -share * RHO * c90t * c ** 4 * b * w * abs(w) / 128 * ((x + 1) ** 4 + (x - 1) ** 4)

    def separated(share: float):
        """Separated load of one strip of full chord at mid-chord: formulas (16), (18), (19), (20)."""
        nonlocal fx, fy, tau
        if share <= 0:
            return
        k0, k1 = o.lindenburg
        ahead = (1 - alpha / (math.pi / 2)) * o.sep_centre * c
        if o.chord_sum:
            g = math.sqrt(0.6) * c / 2
            for xi, wi in ((-g, 5 / 18), (0.0, 8 / 18), (g, 5 / 18)):
                thr = -(vy + w * (xm + xi))
                sp = math.hypot(vx, thr)
                if sp < 1e-12:
                    continue
                al = math.atan2(abs(thr), in_plane)
                cni = c90 * abs(thr) / (k0 * sp + k1 * abs(thr))
                if o.sep_peak:
                    cni *= 1 + o.sep_peak * math.sin(2 * al) ** 2
                ni = wi * 0.5 * RHO * area * sp * sp * cni * math.copysign(1, thr)
                xa = xm + xi + (math.copysign(ahead, vx) if in_plane > 1e-9 else 0.0)
                fy += share * ni
                tau += share * ni * xa
        else:
            cn = c90 * abs(through) / (k0 * speed + k1 * abs(through))
            if o.sep_peak:
                s2 = math.sin(2 * alpha)
                cn *= 1 + o.sep_peak * s2 * s2
            n = 0.5 * RHO * area * speed * speed * cn * math.copysign(1, through)
            x = xm + math.copysign(ahead, vx) if in_plane > 1e-9 else xm
            fy += share * n
            tau += share * n * x
        # rotational lift at mid-chord
        k = -0.5 * RHO * o.c_r * rl_eta * c * c * b * w
        fx += share * k * vn
        fy += share * k * (-vx)
        tau += share * k * (-vx) * xm
        if not o.chord_sum:
            turning_drag(share)

    for name in ("nose", "tail"):
        wt = wts[name]
        if wt <= 0:
            continue
        ex = 1.0 if name == "nose" else -1.0
        ut = vx * ex                                    # speed of the air along the strip, downstream
        at_edge = abs(through) + 0.5 * c * abs(w)
        edge_sine = at_edge / math.hypot(at_edge, in_plane)
        ab = math.asin(min(edge_sine, 1.0))
        f = 1 / (1 + math.exp(min(2 * (ab - (o.stall_angle + later)) / o.stall_width, 50)))
        if wt >= 0.5:
            _STATIC[0] = f
        if share is not None:
            f = share
        if f > 0:
            ts = alpha * o.stall_angle / (o.stall_angle + later)
            back = min(o.cp_shift * ts * ts, 0.5) * c
            if o.lattice_3d:
                s_w, t_w, s_q, t_q = lattice(c, b)
                tha = through if through_att is None else through_att
                n_lat = RHO * ut * (s_w * tha + s_q * w * ex)
                m_lat = RHO * ut * (t_w * tha + t_q * w * ex) + o.cp_forward * c * RHO * ut * s_w * tha
            else:
                a = 2 * math.pi * eta
                n_alpha = 0.5 * RHO * a * area * ut * through
                n_q = 0.5 * RHO * a * area * ut * (w * ex * c / 4)
                n_lat = n_alpha + n_q
                m_lat = n_alpha * o.cp_attached0 * c
            thv = through if through_att is None else through_att
            n_v = 0.5 * RHO * kv * area * thv * abs(thv)
            fy += wt * f * (n_lat + n_v)
            tau += wt * f * (n_lat * (xm - ex * back) + ex * m_lat + n_v * (xm + ex * o.kv_ahead * c))
        separated(wt * (1 - f))

    wt = wts["up"]
    if wt > 0:
        strips = o.upright_strips
        if strips == "auto":
            strips = "chord" if c <= b else "span"
        if strips == "chord":
            separated(wt)
        else:
            # twelve strips that run along the span, spread over the chord: each has its own air,
            # no centre shift along the chord, no turning terms about the pitch axis
            k0, k1 = o.lindenburg
            n_strips = 12
            for i in range(n_strips):
                xi = xm + (i + 0.5 - n_strips / 2) * c / n_strips
                vni = vy + w * xi
                sp = math.hypot(vx, vni)
                if sp < 1e-12:
                    continue
                n = -0.5 * RHO * (area / n_strips) * sp * sp * c90 * vni / (k0 * sp + k1 * abs(vni))
                fy += wt * n
                tau += wt * n * xi

    re = max(speed * c / NU, 1.0)
    cf = 2 * 1.328 / math.sqrt(re) + o.friction_extra
    fx += -0.5 * RHO * speed * cf * area * vx
    return fx, fy, tau


# ---------------------------------------------------------------- Li's loads
def li_coefficients(alpha: float, m: Li):
    f = 0.5 * (1 - math.tanh((alpha - 14 * DEG) / (6 * DEG)))
    s = math.sin(alpha)
    cl = f * m.cl1 * s + (1 - f) * m.cl2 * math.sin(2 * alpha)
    cd = f * (m.cd0 + m.cd1 * s * s) + (1 - f) * m.cd90 * s * s
    cp = f * (0.3 - 3.5 * alpha * alpha) + (1 - f) * 0.2 * (1 - alpha / (math.pi / 2))
    return cl, cd, cp


def li_loads(p: Plate, m: Li, vx: float, vy: float, w: float):
    c, b, d = p.chord, p.span, p.d
    vn = vy - w * d
    speed = math.hypot(vx, vn)
    x = 2 * d / c
    shape = (x + 1) ** 4 + (x - 1) ** 4 if abs(x) <= 1 else (x + 1) ** 4 - (x - 1) ** 4
    tau_r = -RHO * c ** 4 * b * m.cd90 * w * abs(w) / 128 * shape
    if speed < 1e-12:
        return 0.0, 0.0, tau_r
    alpha = math.atan2(abs(vn), abs(vx))
    cl, cd, cp = li_coefficients(alpha, m)
    q = 0.5 * RHO * c * b * speed
    sx = math.copysign(1, vx) if vx != 0 else 1.0
    sn = math.copysign(1, vn) if vn != 0 else 1.0
    lx, ly = q * cl * abs(vn) * sx, -q * cl * abs(vx) * sn
    dx, dy = -q * cd * vx, -q * cd * vn
    k = -0.5 * RHO * c * c * b * m.c_r * w
    rx, ry = k * vn, k * (-vx)
    fx, fy = lx + dx + rx, ly + dy + ry
    x_cp = sx * cp * c - d
    tau = (ly + dy) * x_cp + tau_r
    return fx, fy, tau


# ---------------------------------------------------------------- equations of motion
def masses(p: Plate, model):
    if isinstance(model, Li):
        return RHO * math.pi / 4 * p.chord ** 2 * p.span, RHO * math.pi / 128 * p.chord ** 4 * p.span
    return added_mass(p, model.added_mass_factor)


def rate(p: Plate, model, s):
    X, Y, th, vx, vy, w = s[:6]
    d = p.d
    dshare = None
    if isinstance(model, Li):
        fx, fy, tau = li_loads(p, model, vx, vy, w)
    elif getattr(model, 'lift_lag', 0.0) > 0:
        g = s[6]
        fx, fy, tau = ours_loads(p, model, vx, vy, w, None, g)
        through_now = -(vy - w * d)
        dshare = (through_now - g) * math.hypot(vx, vy) / (model.lift_lag * p.chord)
    elif len(s) == 7:
        _STATIC[0] = 0.0                      # broadside: no lifting lattice has half the weight
        fx, fy, tau = ours_loads(p, model, vx, vy, w, s[6])
        chords = model.lag if _STATIC[0] >= s[6] or model.lag_separating is None else model.lag_separating
        dshare = (_STATIC[0] - s[6]) * math.hypot(vx, vy) / (chords * p.chord)
    else:
        fx, fy, tau = ours_loads(p, model, vx, vy, w)
    ma, ia = masses(p, model)
    vn = vy - w * d
    # the two quadratic terms of Kirchhoff's equations for a plate (m11 = 0): force -w x P, torque -v x P
    fx += model.kirchhoff_force * ma * w * vn
    tau += -model.munk * ma * vx * vn
    gx, gy = -G * math.sin(th), -G * math.cos(th)
    m, inertia = p.mass, p.inertia
    ax = fx / m + gx + w * vy
    # [m + ma, -ma d; -ma d, I + ia + ma d^2] [dvy; dw] = [fy + m gy - m w vx; tau]
    a11, a12, a22 = m + ma, -ma * d, inertia + ia + ma * d * d
    b1, b2 = fy + m * gy - m * w * vx, tau
    det = a11 * a22 - a12 * a12
    ay = (b1 * a22 - a12 * b2) / det
    aw = (a11 * b2 - a12 * b1) / det
    c, sn = math.cos(th), math.sin(th)
    out = (vx * c - vy * sn, vx * sn + vy * c, w, ax, ay, aw)
    return out if dshare is None else out + (dshare,)


def energy(p: Plate, model, s) -> float:
    X, Y, th, vx, vy, w = s[:6]
    ma, ia = masses(p, model)
    vn = vy - w * p.d
    return (0.5 * p.mass * (vx * vx + vy * vy) + 0.5 * p.inertia * w * w + p.mass * G * Y
            + 0.5 * ma * vn * vn + 0.5 * ia * w * w)


@dataclass
class Flight:
    t: list = field(default_factory=list)
    s: list = field(default_factory=list)
    energy_gain: float = 0.0     # largest rise of the energy in one step, J

    def summary(self, skip: float = 0.0):
        """Numbers of the flight after the first `skip` seconds."""
        i0 = next((i for i, t in enumerate(self.t) if t >= skip), 0)
        t0, s0, t1, s1 = self.t[i0], self.s[i0], self.t[-1], self.s[-1]
        th = [s[2] for s in self.s[i0:]]
        turns = (s1[2] - s0[2]) / (2 * math.pi)
        swing = (max(th) - min(th)) / DEG
        rev_x = rev_w = 0
        prev_x = prev_w = 0.0
        for s in self.s[i0:]:
            c, sn = math.cos(s[2]), math.sin(s[2])
            wx = s[3] * c - s[4] * sn
            if abs(wx) > 0.05:
                if prev_x and wx * prev_x < 0:
                    rev_x += 1
                prev_x = wx
            if abs(s[5]) > 0.5:
                if prev_w and s[5] * prev_w < 0:
                    rev_w += 1
                prev_w = s[5]
        dt = t1 - t0
        dx, dy = s1[0] - s0[0], s1[1] - s0[1]
        return {"time": dt, "turns": turns, "swing_deg": swing, "rev_x": rev_x, "rev_w": rev_w,
                "dx": dx, "drop": -dy, "sink": -dy / dt if dt else 0.0,
                "glide": abs(dx) / -dy if dy < 0 else float("inf")}

    def mode(self, skip: float = 1.0) -> str:
        q = self.summary(skip)
        if q["time"] <= 0:
            return "?"
        turns = abs(q["turns"])
        if turns >= 1.5 and q["rev_w"] <= max(2, 0.3 * turns):
            return "tumble"
        if turns >= 1.0:
            return "mixed"
        if q["rev_x"] >= 2:
            return "flutter"
        if q["rev_w"] >= 3:
            return "rocks, drifts one way" if q["glide"] >= 0.3 else "rocks, falls straight"
        if q["glide"] < 0.3:
            return "falls straight"
        return "glide"


def fly(p: Plate, model, speed: float = 0.0, pitch_deg: float = 0.0, elevation_deg: float = 0.0,
        height: float = 14.0, tmax: float = 20.0, dt: float = 5e-4, spin: float = 0.0, keep: int = 10) -> Flight:
    """Release at `speed` along a path `elevation_deg` above the horizon, the nose `pitch_deg` above the path."""
    th = (elevation_deg + pitch_deg) * DEG
    a = pitch_deg * DEG
    s = (0.0, height, th, speed * math.cos(a), -speed * math.sin(a), spin)
    if isinstance(model, Ours) and model.lift_lag > 0:
        s = s + (speed * math.sin(a),)
    elif isinstance(model, Ours) and model.lag > 0:
        s = s + (1.0,)
    out = Flight()
    t, n = 0.0, 0
    e = energy(p, model, s)
    while t < tmax and s[1] > 0:
        if n % keep == 0:
            out.t.append(t)
            out.s.append(s)
        k1 = rate(p, model, s)
        k2 = rate(p, model, tuple(x + 0.5 * dt * k for x, k in zip(s, k1)))
        k3 = rate(p, model, tuple(x + 0.5 * dt * k for x, k in zip(s, k2)))
        k4 = rate(p, model, tuple(x + dt * k for x, k in zip(s, k3)))
        s = tuple(x + dt / 6 * (a1 + 2 * a2 + 2 * a3 + a4) for x, a1, a2, a3, a4 in zip(s, k1, k2, k3, k4))
        t += dt
        n += 1
        e1 = energy(p, model, s)
        out.energy_gain = max(out.energy_gain, e1 - e)
        e = e1
    out.t.append(t)
    out.s.append(s)
    return out


def describe(p: Plate, model, **throw) -> str:
    fl = fly(p, model, **throw)
    q = fl.summary(1.0)
    return (f"{fl.mode():22s} turns {q['turns']:+6.1f} in {q['time']:5.1f} s, swing {q['swing_deg']:6.0f} deg, "
            f"rev x {q['rev_x']:2d} w {q['rev_w']:2d}, sink {q['sink']:4.2f} m/s, G {q['glide']:4.2f}, "
            f"dx {q['dx']:+6.1f} m, dE+ {fl.energy_gain:.1e}")


A4_LONG = sheet(0.297, 0.210)     # flying along the long side, AR 0.71
A4_SHORT = sheet(0.210, 0.297)    # flying along the short side, AR 1.41
