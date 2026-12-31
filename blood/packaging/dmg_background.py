#!/usr/bin/env python3
"""Render 1x and 2x Retina background PNGs for the TabSlinger macOS DMG."""
import argparse
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

# Finder window is 640x400 including the ~28pt titlebar, leaving ~640x372 content area.
BASE_W, BASE_H = 640, 372


def load_font(candidates, size):
    for path in candidates:
        if path and Path(path).is_file():
            return ImageFont.truetype(str(path), size)
    return ImageFont.load_default()


def render(version, fonts_dir, scale):
    w, h = BASE_W * scale, BASE_H * scale
    img = Image.new("RGBA", (w, h), (246, 244, 238, 255))
    px = img.load()

    # Warm paper gradient with subtle lilac (left) and mint-teal (right) tints.
    for y in range(h):
        ty = y / max(1, h - 1)
        br = 250 * (1 - ty) + 239 * ty
        bg = 248 * (1 - ty) + 237 * ty
        bb = 244 * (1 - ty) + 245 * ty
        for x in range(w):
            tx = x / max(1, w - 1)
            dl = math.hypot((tx - 0.27) / 0.36, (ty - 0.48) / 0.42)
            dr = math.hypot((tx - 0.74) / 0.34, (ty - 0.48) / 0.40)
            gl = max(0.0, 1.0 - dl) ** 2 * 0.14
            gr = max(0.0, 1.0 - dr) ** 2 * 0.12
            r = max(0, min(255, int(br + (143 - br) * gl + (79 - br) * gr)))
            g = max(0, min(255, int(bg + (124 - bg) * gl + (169 - bg) * gr)))
            b = max(0, min(255, int(bb + (201 - bb) * gl + (166 - bb) * gr)))
            px[x, y] = (r, g, b, 255)

    # Six horizontal guitar strings centred behind the icons (above the labels).
    overlay = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    od = ImageDraw.Draw(overlay)
    strings = [
        (118, 1.0),
        (138, 1.2),
        (158, 1.5),
        (178, 1.9),
        (198, 2.3),
        (218, 2.7),
    ]
    stops = [
        (0.00, (112, 98, 168, 42)),
        (0.38, (112, 98, 168, 92)),
        (0.70, (66, 146, 142, 82)),
        (1.00, (66, 146, 142, 38)),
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

    # TabSlinger orange drag arrow in the centre, aligned with icons (y=168).
    arrow_y = 168 * scale
    x0, x1 = 286 * scale, 354 * scale
    head = 11 * scale
    aw = max(2, int(round(3.5 * scale)))
    orange = (232, 130, 18, 255)
    od.line([(x0, arrow_y), (x1, arrow_y)], fill=orange, width=aw)
    od.line([(x1 - head, arrow_y - head), (x1, arrow_y)], fill=orange, width=aw)
    od.line([(x1 - head, arrow_y + head), (x1, arrow_y)], fill=orange, width=aw)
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
        21 * scale,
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
    title_y = 28 * scale
    draw.text((start_x, title_y), title, font=title_font, fill=(28, 30, 56, 245))
    draw.text((start_x + tw + gap, title_y + th - vh - 1 * scale), version, font=ver_font, fill=(102, 98, 132, 220))

    hint = "Drag TabSlinger into Applications to install"
    hb = draw.textbbox((0, 0), hint, font=hint_font)
    hw = hb[2] - hb[0]
    draw.text(((w - hw) / 2, 316 * scale), hint, font=hint_font, fill=(88, 86, 114, 230))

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
