"""Pictures of a run of run.jl.

    uv run plot.py path <run.csv> [...] -o path.png [--every 1.0] [--labels a,b]
    uv run plot.py wake <run-fields dir> -o wake.png --frames 10,20,30,40 [--beta 0.125]
    uv run plot.py film <run-fields dir> -o wake.mp4 [--beta 0.125] [--step 1]

`path`: the centre of mass's path with the chord drawn every `--every` chords per ut, and the
velocities over time. `wake`: the vorticity (times chord over ut) around the body at chosen
frames. `film`: all frames as a film (needs ffmpeg).
"""
from __future__ import annotations

import argparse
import math
import os
import subprocess
import tempfile

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

from analyse import load


def plot_path(paths: list[str], out: str, every: float, labels: list[str] | None) -> None:
    fig, axes = plt.subplots(1, 2, figsize=(13, 7), gridspec_kw={"width_ratios": [1.1, 1]})
    ax = axes[0]
    for k, path in enumerate(paths):
        s = load(path)
        name = labels[k] if labels else os.path.basename(path).removesuffix(".csv")
        colour = f"C{k}"
        ax.plot(s.x, s.y, lw=0.6, color=colour, label=name)
        for tm in np.arange(0, s.t[-1], every):
            i = int(np.searchsorted(s.t, tm))
            c, sn = 0.5 * math.cos(s.theta[i]), 0.5 * math.sin(s.theta[i])
            ax.plot([s.x[i] - c, s.x[i] + c], [s.y[i] - sn, s.y[i] + sn], color=colour, lw=1.4)
        if k == 0:
            a2 = axes[1]
            a2.plot(s.t, s.vx, label="vx / ut")
            a2.plot(s.t, s.vy, label="vy / ut")
            a2.plot(s.t, s.omega, label="turning rate · chord / ut")
            a2.set_xlabel("time · ut / chord"); a2.legend(); a2.grid(alpha=0.3)
            a2.set_title(name)
    ax.set_aspect("equal"); ax.set_xlabel("x / chord"); ax.set_ylabel("y / chord")
    ax.grid(alpha=0.3); ax.legend(fontsize=8)
    fig.tight_layout(); fig.savefig(out, dpi=110); plt.close(fig)


def read_frames(folder: str):
    with open(os.path.join(folder, "frames.csv")) as f:
        head = f.readline()
    n = int(head.split("N=")[1].split()[0]); cells = int(head.split("L=")[1].split()[0])
    cx, cy = (float(v) for v in head.split("centre=")[1].split(","))
    rows = np.genfromtxt(os.path.join(folder, "frames.csv"), delimiter=",", skip_header=2, ndmin=2)
    return n, cells, (cx, cy), rows


def draw_frame(ax, folder: str, row, n: int, cells: int, centre, beta: float, lim: float) -> None:
    k = int(row[0])
    w = np.fromfile(os.path.join(folder, f"{k:04d}.f32"), dtype=np.float32).reshape((n + 2, n + 2), order="F")
    half = n / (2 * cells)
    # cell centres relative to the body's centre, in chords (WaterLily: cell I sits at I - 1.5, 1-based)
    x0 = (-0.5 - centre[0]) / cells; x1 = (n + 1.5 - centre[0]) / cells
    y0 = (-0.5 - centre[1]) / cells; y1 = (n + 1.5 - centre[1]) / cells
    ax.imshow(w.T * cells, origin="lower", extent=(x0, x1, y0, y1), cmap="RdBu_r", vmin=-lim, vmax=lim)
    shapes = os.path.join(folder, "shapes.csv")
    if os.path.exists(shapes):                 # a bending chord: its nodes, relative to the centre of mass
        nodes = np.loadtxt(shapes, delimiter=",", ndmin=2)[k].reshape(-1, 2)
        ax.plot(nodes[:, 0], nodes[:, 1], color="k", lw=1.5)
    else:
        th = row[4]; c, s = math.cos(th), math.sin(th)
        corners = np.array([[-0.5, -beta / 2], [0.5, -beta / 2], [0.5, beta / 2], [-0.5, beta / 2], [-0.5, -beta / 2]])
        ax.fill(corners[:, 0] * c - corners[:, 1] * s, corners[:, 0] * s + corners[:, 1] * c, color="k")
    ax.set_xlim(-half, half); ax.set_ylim(-half, half); ax.set_aspect("equal")
    ax.set_title(f"t = {row[1]:.1f}, x = {row[2]:.1f}, y = {row[3]:.1f}", fontsize=9)
    ax.set_xticks([]); ax.set_yticks([])


def plot_wake(folder: str, out: str, frames: list[int], beta: float, lim: float) -> None:
    n, cells, centre, rows = read_frames(folder)
    cols = min(4, len(frames)); nrow = math.ceil(len(frames) / cols)
    fig, axes = plt.subplots(nrow, cols, figsize=(4 * cols, 4.2 * nrow), squeeze=False)
    for ax in axes.flat:
        ax.axis("off")
    for ax, k in zip(axes.flat, frames):
        ax.axis("on"); draw_frame(ax, folder, rows[k], n, cells, centre, beta, lim)
    fig.tight_layout(); fig.savefig(out, dpi=110); plt.close(fig)


def film(folder: str, out: str, beta: float, lim: float, step: int) -> None:
    n, cells, centre, rows = read_frames(folder)
    with tempfile.TemporaryDirectory() as tmp:
        for j, row in enumerate(rows[::step]):
            fig, ax = plt.subplots(figsize=(6, 6.3))
            draw_frame(ax, folder, row, n, cells, centre, beta, lim)
            fig.tight_layout(); fig.savefig(os.path.join(tmp, f"{j:05d}.png"), dpi=80); plt.close(fig)
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", "20", "-i", os.path.join(tmp, "%05d.png"),
                        "-pix_fmt", "yuv420p", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", out], check=True)


def main() -> None:
    p = argparse.ArgumentParser()
    sub = p.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("path"); a.add_argument("csv", nargs="+"); a.add_argument("-o", required=True)
    a.add_argument("--every", type=float, default=1.0); a.add_argument("--labels")
    for name in ("wake", "film"):
        b = sub.add_parser(name); b.add_argument("folder"); b.add_argument("-o", required=True)
        b.add_argument("--beta", type=float, default=0.125); b.add_argument("--lim", type=float, default=10.0)
        if name == "wake":
            b.add_argument("--frames", required=True)
        else:
            b.add_argument("--step", type=int, default=1)
    args = p.parse_args()
    if args.cmd == "path":
        plot_path(args.csv, args.o, args.every, args.labels.split(",") if args.labels else None)
    elif args.cmd == "wake":
        plot_wake(args.folder, args.o, [int(v) for v in args.frames.split(",")], args.beta, args.lim)
    else:
        film(args.folder, args.o, args.beta, args.lim, args.step)


if __name__ == "__main__":
    main()
