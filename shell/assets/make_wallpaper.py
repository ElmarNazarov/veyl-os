#!/usr/bin/env python3
"""Generate the default Veyl wallpapers (original work, no source images).

Usage: make_wallpaper.py OUTPUT_DIR    needs numpy and Pillow
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

W, H = 3840, 2160
HORIZON = 0.66  # height of the far shore


def noise1d(rng, n, octaves, first=3, gain=0.5):
    """Sum of linearly interpolated random curves: a natural ridge line."""
    x = np.linspace(0, 1, n)
    out, amp, freq = np.zeros(n), 1.0, first
    for i in range(octaves):
        knots = rng.uniform(-1, 1, freq + 2)
        t = x * freq
        i0 = t.astype(int)
        f = t - i0
        if i < 2:
            f = f * f * (3 - 2 * f)
        out += amp * (knots[i0] * (1 - f) + knots[i0 + 1] * f)
        amp *= gain
        freq *= 2
    return out


def rgb(h):
    return np.array([int(h[i : i + 2], 16) for i in (1, 3, 5)], float) / 255


def gradient(stops, t):
    pos = [p for p, _ in stops]
    cols = np.array([rgb(c) for _, c in stops])
    return np.stack([np.interp(t, pos, cols[:, k]) for k in range(3)], -1)


def smooth(img, r):
    k = np.hanning(2 * r + 1)
    k /= k.sum()
    pad = np.pad(img, ((r, r), (0, 0)), mode="edge")
    return np.apply_along_axis(lambda c: np.convolve(c, k, "valid"), 0, pad)


def render(p, seed):
    rng = np.random.default_rng(seed)
    y = np.linspace(0, 1, H)[:, None]
    x = np.linspace(0, 1, W)[None, :]
    img = np.broadcast_to(gradient(p["sky"], y[:, 0] / HORIZON)[:, None, :], (H, W, 3)).copy()

    # Low light behind the mountains, right of centre.
    d = ((x - 0.72) / 0.42) ** 2 + ((y - HORIZON) / 0.26) ** 2
    img += np.exp(-d)[..., None] * (rgb(p["glow"]) - img) * p["glow_strength"]

    # Long thin clouds.
    for _ in range(9):
        cy, cx = rng.uniform(0.2, 0.5), rng.uniform(0.35, 1.1)
        wx, wy = rng.uniform(0.12, 0.32), rng.uniform(0.003, 0.011)
        wave = noise1d(rng, W, 6, 4, 0.55) * 0.008
        c = np.exp(-(((x - cx) / wx) ** 2) - ((y - cy - wave[None, :] - (x - cx) * -0.06) / wy) ** 2)
        img += c[..., None] * (rgb(p["cloud"]) - img) * rng.uniform(0.12, 0.34)

    layers = p["ridges"]
    for i, (base, height, top, foot) in enumerate(layers):
        line = noise1d(rng, W, 9, 3 + i, 0.52)
        peak = 0.55 + 0.6 * np.exp(-(((x[0] - (0.86 - 0.5 * (i % 2))) / 0.3) ** 2))
        ridge = base - height * (0.45 + 0.5 * line) * peak
        ridge = np.minimum(ridge, HORIZON - 0.004)
        mask = np.clip((y - ridge[None, :]) * H / 1.6, 0, 1)
        depth = np.clip((y - ridge[None, :]) / max(HORIZON - (base - height), 0.05), 0, 1)
        col = rgb(top) * (1 - depth[..., None]) + rgb(foot) * depth[..., None]
        # Light from the right on slopes that face it.
        slope = np.gradient(line) * W
        slope = np.convolve(slope, np.hanning(181) / np.hanning(181).sum(), "same")
        light = np.clip(-slope / 9, 0, 1)[None, :] * np.exp(-depth * 9)
        col = col + light[..., None] * (rgb(p["rim"]) - col) * p["rim_strength"] * (1 - 0.18 * i)
        img = img * (1 - mask[..., None]) + col * mask[..., None]

    # Haze over the far shore, then the lake as a softened mirror.
    haze = np.exp(-(((y - HORIZON) / 0.055) ** 2))
    img += haze[..., None] * (rgb(p["haze"]) - img) * p["haze_strength"]
    h0 = int(HORIZON * H)
    rows = np.clip(h0 - ((np.arange(H - h0)) * 1.35).astype(int), 0, h0)
    water = img[rows]
    for c in range(3):
        water[..., c] = smooth(water[..., c], 26)
    t = np.linspace(0, 1, H - h0)[:, None, None]
    ripple = np.stack([noise1d(rng, H - h0, 8, 40, 0.8)] * 1, 0)[0][:, None, None]
    water = water * (0.86 - 0.3 * t) + rgb(p["water"]) * (0.14 + 0.3 * t) + ripple * 0.0045 * (1 - t)
    img[h0:] = water
    shore = np.exp(-(((y - HORIZON) / 0.0016) ** 2))
    img += shore[..., None] * (rgb(p["haze"]) - img) * 0.35

    # Fine noise hides banding in the long gradients.
    img += rng.normal(0, 0.0045, (H, W, 1))
    small = Image.fromarray((np.clip(img, 0, 1) * 255).round().astype("uint8"))
    return small.resize((2560, 1440), Image.LANCZOS)


DARK = {
    "sky": [(0, "#0b1c30"), (0.45, "#17344f"), (0.8, "#3b5a75"), (1, "#6b7f91")],
    "glow": "#d99a78", "glow_strength": 0.72,
    "cloud": "#c98f7c", "rim": "#e2a98c", "rim_strength": 0.5,
    "ridges": [
        (0.60, 0.20, "#3f5a74", "#5c7388"),
        (0.645, 0.17, "#274059", "#3d566d"),
        (0.675, 0.10, "#152a3e", "#223a50"),
        (0.685, 0.045, "#0b1b2b", "#122638"),
    ],
    "haze": "#7f92a3", "haze_strength": 0.38, "water": "#0a1a2b",
}
LIGHT = {
    "sky": [(0, "#86b3d3"), (0.45, "#b2d0e2"), (0.8, "#d9e6ec"), (1, "#f1ece4")],
    "glow": "#fbe6cd", "glow_strength": 0.8,
    "cloud": "#ffffff", "rim": "#fff3e2", "rim_strength": 0.55,
    "ridges": [
        (0.60, 0.20, "#a3bfd1", "#c6d7e1"),
        (0.645, 0.17, "#7d9fb6", "#a9c1cf"),
        (0.675, 0.10, "#58809a", "#84a4b6"),
        (0.685, 0.045, "#3d667f", "#5f8599"),
    ],
    "haze": "#eaf1f3", "haze_strength": 0.45, "water": "#8db4c8",
}

if __name__ == "__main__":
    out = Path(sys.argv[1])
    for name, palette in (("dark", DARK), ("light", LIGHT)):
        render(palette, 11).save(out / f"wallpaper-{name}.jpg", quality=90, optimize=True)
