#!/usr/bin/env python3
"""Render 1x and 2x Retina background PNGs for the TabSlinger macOS DMG."""
import argparse
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

# Finder window is 640x400 including the ~28pt titlebar, leaving ~640x372 content area.
BASE_W, BASE_H = 640, 372


def load_font(candidates, size, weight=None):
    for path in candidates:
        if path and Path(path).is_file():
            font = ImageFont.truetype(str(path), size)
            if weight is not None:
                try:
                    font.set_variation_by_axes([weight])
                except Exception:
                    pass
            return font
    return ImageFont.load_default()


def draw_tab_arrow(w, h, scale, fonts_dir):
    """Draw a right-pointing arrow formed by TabSlinger-style fret badges on the guitar strings."""
    ss = 4
    sw, sh = w * ss, h * ss
    layer = Image.new("RGBA", (sw, sh), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)

    s = scale * ss
    fret_font = load_font([fonts_dir / "Inter-SemiBold.ttf"], int(round(10.5 * s)))

    # Strings sit at y = 118, 138, 158, 178, 198, 218 (centre between 158 and 178 is 168).
    # Build a crisp right-pointing arrow on strings 2..6 (y=138..218) shifted so the shaft
    # runs along y=178 (string 4) or symmetrically across strings 1..5 (y=118..198, shaft y=158).
    # Shaft along string 3 (y=158) and string 4 (y=178): let's use strings 2..6 with shaft on string 4 (y=178)
    # and strings 1..5 -> wait: icons are centred at y=168, so strings 1..5 (118..198) has centre at 158 (slightly high)
    # and strings 2..6 (138..218) has centre at 178 (slightly low). Let's put strings at 120, 140, 160, 180, 200, 220
    # and put the 5-row tab arrow on strings 2..6 (y=140, 160, 180, 200, 220 -> centre 180) OR
    # 3-row compact arrow on strings 3, 4, 5 (y=158, 178, 198 -> wait, 3 rows on 148, 168, 188!).
    # Using strings 2, 3, 4, 5 (or 3 rows on y=138, 158, 178, 198):
    # Actually: 5-row arrow on strings 1..5 (128, 148, 168, 188, 208) is dead-centred at y=168!
    # String positions: 118, 138, 158, 178, 198, 218 -> wait, let's place the 6 strings at
    # 128, 148, 168, 188, 208, 228? No, 6 strings centred at 168 are: 118, 138, 158, 178, 198, 218.
    # On those 6 strings, a crisp 4-string or 5-string arrow:
    # Top wing: string 2 (y=138) at x=330, string 3 (y=158) at x=346
    # Tip + shaft on string 4 (y=178) — wait, let's make it symmetric around y=168!
    # Two-string shaft (strings 3 & 4, y=158 & y=178) converging to a bright orange tip at (358, 168):
    #   (282, 158) "5"   (306, 158) "7"   (330, 158) "9"
    #   (282, 178) "7"   (306, 178) "9"   (330, 178) "10"
    # Plus outer chevron wings:
    #   (322, 138) "8"
    #   (322, 198) "9"
    # Plus glowing orange tip right at the point:
    #   (354, 168) "12"
    # Even cleaner & more unmistakable: single-row shaft on string 3 (y=158) + wings on strings 2 & 4 (y=138 & y=178)
    # Wait — if the 6 strings are at 128, 148, 168, 188, 208, 228, then string 3 is EXACTLY y=168!
    # Let's draw the arrow right on strings 1..5 centred on string 3 (y=168):
    #   string 1 (128): x=326 -> "12"
    #   string 2 (148): x=342 -> "10"
    #   string 3 (168): x=278 "5", x=302 "7", x=326 "9", x=356 "12" (orange tip)
    #   string 4 (188): x=342 -> "9"
    #   string 5 (208): x=326 -> "7"
    nodes = [
        (278, 168, "5", False),
        (302, 168, "7", False),
        (326, 168, "9", False),
        (326, 132, "8", False),
        (342, 150, "10", False),
        (342, 186, "9", False),
        (326, 204, "7", False),
        (358, 168, "12", True),
    ]

    # Subtle orange connector lines along the arrow shape (like slide/legato strokes).
    line_col = (232, 130, 18, 175)
    lw = max(2, int(round(2.0 * s)))
    d.line([(278 * s, 168 * s), (358 * s, 168 * s)], fill=line_col, width=lw)
    d.line([(326 * s, 132 * s), (358 * s, 168 * s)], fill=line_col, width=lw)
    d.line([(326 * s, 204 * s), (358 * s, 168 * s)], fill=line_col, width=lw)

    for nx, ny, text, highlight in nodes:
        cx, cy = nx * s, ny * s
        pw = (21 if len(text) > 1 else 17) * s
        ph = 15 * s
        box = [cx - pw / 2, cy - ph / 2, cx + pw / 2, cy + ph / 2]
        if highlight:
            fill = (232, 130, 18, 255)
            ink = (255, 252, 246, 255)
            outline = (206, 108, 10, 255)
        else:
            fill = (250, 248, 244, 248)
            ink = (42, 44, 72, 245)
            outline = (140, 134, 172, 170)
        d.rounded_rectangle(box, radius=4.5 * s, fill=fill, outline=outline, width=max(1, int(round(1.1 * s))))
        d.text((cx, cy), text, font=fret_font, fill=ink, anchor="mm")

    return layer.resize((w, h), Image.Resampling.LANCZOS)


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
        (114, 1.0),
        (132, 1.2),
        (150, 1.5),
        (168, 1.9),
        (186, 2.3),
        (204, 2.7),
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

    img = Image.alpha_composite(img, overlay)
    img = Image.alpha_composite(img, draw_tab_arrow(w, h, scale, fonts_dir))
    draw = ImageDraw.Draw(img)

    title_font = load_font([fonts_dir / "Inter-SemiBold.ttf"], 21 * scale)
    ver_font = load_font([fonts_dir / "Inter-Regular.ttf"], 13 * scale)
    hint_font = load_font([fonts_dir / "Inter-Regular.ttf"], 12.5 * scale)

    title = "TabSlinger"
    tb = draw.textbbox((0, 0), title, font=title_font, anchor="ls")
    vb = draw.textbbox((0, 0), version, font=ver_font, anchor="ls")
    tw = tb[2] - tb[0]
    vw = vb[2] - vb[0]
    gap = 7 * scale
    start_x = (w - (tw + gap + vw)) / 2
    baseline_y = 48 * scale
    draw.text((start_x, baseline_y), title, font=title_font, fill=(28, 30, 56, 245), anchor="ls")
    draw.text((start_x + tw + gap, baseline_y), version, font=ver_font, fill=(102, 98, 132, 225), anchor="ls")

    hint = "Drag TabSlinger into Applications to install"
    draw.text((w / 2, 326 * scale), hint, font=hint_font, fill=(88, 86, 114, 230), anchor="ms")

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
