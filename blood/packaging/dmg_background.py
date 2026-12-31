#!/usr/bin/env python3
"""Render 1x and 2x Retina background PNGs for the TabSlinger macOS DMG."""
import argparse
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

BASE_W, BASE_H = 640, 370


def load_font(candidates, size):
    for path in candidates:
        if path and Path(path).is_file():
            return ImageFont.truetype(str(path), size)
    return ImageFont.load_default()


def render(version, fonts_dir, scale):
    w, h = BASE_W * scale, BASE_H * scale
    img = Image.new("RGBA", (w, h), (23, 25, 49, 255))
    px = img.load()

    # Vertical dusk->night gradient plus soft lilac (left) and teal (right) glows.
    for y in range(h):
        ty = y / max(1, h - 1)
        br = 33 * (1 - ty) + 23 * ty
        bg = 31 * (1 - ty) + 25 * ty
        bb = 66 * (1 - ty) + 49 * ty
        for x in range(w):
            tx = x / max(1, w - 1)
            dl = math.hypot((tx - 0.27) / 0.34, (ty - 0.54) / 0.42)
            dr = math.hypot((tx - 0.74) / 0.32, (ty - 0.54) / 0.40)
            gl = max(0.0, 1.0 - dl) ** 2 * 0.20
            gr = max(0.0, 1.0 - dr) ** 2 * 0.16
            r = min(255, int(br + (143 - br) * gl + (79 - br) * gr))
            g = min(255, int(bg + (124 - bg) * gl + (169 - bg) * gr))
            b = min(255, int(bb + (201 - bb) * gl + (166 - bb) * gr))
            px[x, y] = (r, g, b, 255)

    # Six horizontal guitar strings with subtle lilac->mint gradient.
    overlay = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    od = ImageDraw.Draw(overlay)
    strings = [
        (114, 1.0),
        (142, 1.2),
        (170, 1.5),
        (198, 1.9),
        (226, 2.3),
        (254, 2.8),
    ]
    stops = [
        (0.00, (143, 124, 201, 42)),
        (0.38, (203, 188, 247, 88)),
        (0.70, (159, 234, 219, 72)),
        (1.00, (79, 169, 166, 36)),
    ]

    def interp(t):
        for i in range(len(stops) - 1):
            t0, c0 = stops[i]
            t1, c1 = stops[i + 1]
            if t <= t1:
                u = (t - t0) / max(1e-6, t1 - t0)
                return tuple(int(c0[k] * (1 - u) + c1[k] * u) for k in range(4))
        return stops[-1][1]

    step = max(1, 2 * scale)
    for sy, sw in strings:
        y = int(round(sy * scale))
        width = max(1, int(round(sw * scale)))
        for x in range(0, w, step):
            col = interp(x / max(1, w - 1))
            od.line([(x, y), (min(w, x + step), y)], fill=col, width=width)

    # Orange drag arrow in the centre (x=284..356, y=184).
    arrow_y = 184 * scale
    x0, x1 = 286 * scale, 354 * scale
    head = 11 * scale
    aw = max(2, int(round(3.5 * scale)))
    orange = (245, 146, 31, 255)
    od.line([(x0, arrow_y), (x1, arrow_y)], fill=orange, width=aw)
    od.line([(x1 - head, arrow_y - head), (x1, arrow_y)], fill=orange, width=aw)
    od.line([(x1 - head, arrow_y + head), (x1, arrow_y)], fill=orange, width=aw)
    # Round caps at endpoints.
    r_cap = aw // 2
    for cx, cy in ((x0, arrow_y), (x1, arrow_y), (x1 - head, arrow_y - head), (x1 - head, arrow_y + head)):
        od.ellipse([(cx - r_cap, cy - r_cap), (cx + r_cap, cy + r_cap)], fill=orange)

    img = Image.alpha_composite(img, overlay)
    draw = ImageDraw.Draw(img)

    title_font = load_font(
        [
            "/System/Library/Fonts/Supplemental/Georgia Bold.ttf",
            fonts_dir / "Inter-SemiBold.ttf",
        ],
        20 * scale,
    )
    ver_font = load_font([fonts_dir / "IBMPlexMono-Regular.ttf"], 11 * scale)
    hint_font = load_font([fonts_dir / "Inter-Regular.ttf"], 12 * scale)

    title = "TabSlinger"
    tb = draw.textbbox((0, 0), title, font=title_font)
    vb = draw.textbbox((0, 0), version, font=ver_font)
    tw, th = tb[2] - tb[0], tb[3] - tb[1]
    vw, vh = vb[2] - vb[0], vb[3] - vb[1]
    gap = 8 * scale
    start_x = (w - (tw + gap + vw)) / 2
    title_y = 26 * scale
    draw.text((start_x, title_y), title, font=title_font, fill=(242, 239, 252, 235))
    draw.text((start_x + tw + gap, title_y + th - vh - 1 * scale), version, font=ver_font, fill=(203, 188, 247, 175))

    hint = "Drag TabSlinger into Applications to install"
    hb = draw.textbbox((0, 0), hint, font=hint_font)
    hw = hb[2] - hb[0]
    draw.text(((w - hw) / 2, (BASE_H - 36) * scale), hint, font=hint_font, fill=(203, 188, 247, 198))

    return img.convert("RGB")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", required=True)
    parser.add_argument("--fonts-dir", required=True)
    parser.add_argument("--out-1x", required=True)
    parser.add_argument("--out-2x", required=True)
    args = parser.parse_args()
    fonts_dir = Path(args.fonts_dir)
    render(args.version, fonts_dir, 1).save(args.out_1x, "PNG")
    render(args.version, fonts_dir, 2).save(args.out_2x, "PNG")


if __name__ == "__main__":
    main()
