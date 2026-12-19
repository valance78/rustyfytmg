#!/usr/bin/env python3
"""Generate the RustyFytmg application icon and installer bitmaps.

Run from the repository root:
    /usr/bin/python3 scripts/make_icon.py
Requires Pillow.
"""

from __future__ import annotations

import os
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "assets")
INSTALLER = os.path.join(ROOT, "installer")
os.makedirs(ASSETS, exist_ok=True)
os.makedirs(INSTALLER, exist_ok=True)

NAVY = (11, 18, 32)
NAVY_LIGHT = (22, 34, 56)
CYAN = (56, 211, 234)
GREEN = (74, 222, 128)
AMBER = (251, 191, 36)
WHITE = (244, 247, 251)
MUTED = (148, 163, 184)


def lerp(a: tuple[int, int, int], b: tuple[int, int, int], t: float) -> tuple[int, int, int]:
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))  # type: ignore[return-value]


def gradient(size: int) -> Image.Image:
    img = Image.new("RGB", (size, size), NAVY)
    px = img.load()
    for y in range(size):
        for x in range(size):
            t = (x + y) / (2 * size)
            px[x, y] = lerp(NAVY_LIGHT, NAVY, t)
    return img.convert("RGBA")


def render_icon(size: int) -> Image.Image:
    # Work at 4x for smooth anti-aliased shapes, then downscale.
    s = size * 4
    img = gradient(s)
    draw = ImageDraw.Draw(img)
    radius = int(s * 0.22)
    mask = Image.new("L", (s, s), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, s - 1, s - 1), radius=radius, fill=255)
    img.putalpha(mask)

    # Grid monitor frame.
    pad = int(s * 0.16)
    top = int(s * 0.20)
    bottom = int(s * 0.70)
    draw.rounded_rectangle(
        (pad, top, s - pad, bottom),
        radius=int(s * 0.06),
        outline=(56, 211, 234, 130),
        width=max(2, int(s * 0.022)),
    )

    # Performance bars inside the monitor.
    bar_w = int(s * 0.075)
    base_y = bottom - int(s * 0.07)
    heights = [0.13, 0.24, 0.17, 0.31, 0.22]
    start_x = pad + int(s * 0.06)
    gap = int(s * 0.042)
    for i, h in enumerate(heights):
        x0 = start_x + i * (bar_w + gap)
        y0 = base_y - int(s * h)
        color = CYAN if i != 3 else GREEN
        draw.rounded_rectangle(
            (x0, y0, x0 + bar_w, base_y),
            radius=bar_w // 2,
            fill=color + (235,),
        )

    # Heartbeat / activity line.
    pts = [
        (int(s * 0.14), int(s * 0.50)),
        (int(s * 0.27), int(s * 0.50)),
        (int(s * 0.34), int(s * 0.36)),
        (int(s * 0.42), int(s * 0.61)),
        (int(s * 0.49), int(s * 0.44)),
        (int(s * 0.56), int(s * 0.50)),
        (int(s * 0.86), int(s * 0.50)),
    ]
    draw.line(pts, fill=WHITE + (255,), width=max(3, int(s * 0.032)), joint="curve")

    # Stand.
    draw.rounded_rectangle(
        (int(s * 0.43), bottom, int(s * 0.57), bottom + int(s * 0.075)),
        radius=int(s * 0.015),
        fill=CYAN + (220,),
    )
    draw.rounded_rectangle(
        (int(s * 0.32), bottom + int(s * 0.075), int(s * 0.68), bottom + int(s * 0.115)),
        radius=int(s * 0.02),
        fill=CYAN + (220,),
    )

    # Small status dot.
    r = int(s * 0.038)
    cx, cy = int(s * 0.78), int(s * 0.31)
    draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=GREEN + (255,))

    return img.resize((size, size), Image.LANCZOS)


def make_ico() -> None:
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    images = [render_icon(s) for s in sizes]
    out = os.path.join(ASSETS, "icon.ico")
    images[-1].save(out, format="ICO", sizes=[(s, s) for s in sizes], append_images=images[:-1])
    # Also keep a PNG for documentation and installer/favicon use.
    render_icon(256).save(os.path.join(ASSETS, "icon.png"))
    # Raw RGBA pixels for the egui window icon.
    raw = render_icon(64).tobytes()
    with open(os.path.join(ASSETS, "icon_64.rgba"), "wb") as f:
        f.write(raw)
    print("wrote", out)


def font(size: int, bold: bool = True) -> ImageFont.FreeTypeFont:
    candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ]
    for path in candidates:
        if os.path.exists(path):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def make_installer_bitmaps() -> None:
    # NSIS welcome page bitmap: 164 x 314 px (BGR BMP).
    w, h = 164, 314
    img = Image.new("RGB", (w, h), NAVY)
    px = img.load()
    for y in range(h):
        for x in range(w):
            t = min(1.0, max(0.0, (y / h) * 0.85 + (x / w) * 0.15))
            px[x, y] = lerp(NAVY_LIGHT, NAVY, t)
    draw = ImageDraw.Draw(img)
    # Decorative chart motif.
    for i, (x, hh, col) in enumerate([(22, 70, CYAN), (50, 112, CYAN), (78, 90, GREEN), (106, 142, CYAN)]):
        draw.rounded_rectangle((x, 250 - hh, x + 18, 250), radius=8, fill=col)
    pts = [(18, 170), (44, 170), (58, 138), (74, 190), (92, 150), (108, 166), (146, 166)]
    draw.line(pts, fill=WHITE, width=4, joint="curve")
    draw.line([(20, 274), (144, 274)], fill=(51, 65, 85), width=1)

    logo = render_icon(72)
    img.paste(logo, ((w - 72) // 2, 34), logo)
    draw = ImageDraw.Draw(img)
    try:
        f_logo = font(19)
        f_sub = font(10, bold=False)
    except Exception:
        f_logo = ImageFont.load_default()
        f_sub = ImageFont.load_default()
    title = "RustyFytmg"
    tw = draw.textlength(title, font=f_logo)
    draw.text(((w - tw) / 2, 116), title, font=f_logo, fill=WHITE)
    sub = "TASK MANAGER"
    sw = draw.textlength(sub, font=f_sub)
    draw.text(((w - sw) / 2, 142), sub, font=f_sub, fill=CYAN)
    img.save(os.path.join(INSTALLER, "welcome.bmp"), format="BMP")
    print("wrote", os.path.join(INSTALLER, "welcome.bmp"))

    # Header bitmap for inner pages: 150 x 57 px.
    hw, hh = 150, 57
    header = Image.new("RGB", (hw, hh), NAVY)
    d = ImageDraw.Draw(header)
    d.rectangle((0, 0, hw, 4), fill=CYAN)
    small = render_icon(38)
    header.paste(small, (10, 11), small)
    try:
        f = font(13)
    except Exception:
        f = ImageFont.load_default()
    d.text((56, 21), "RustyFytmg", font=f, fill=WHITE)
    header.save(os.path.join(INSTALLER, "header.bmp"), format="BMP")
    print("wrote", os.path.join(INSTALLER, "header.bmp"))


if __name__ == "__main__":
    make_ico()
    make_installer_bitmaps()
