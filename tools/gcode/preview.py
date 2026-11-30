#!/usr/bin/env python3
"""Render G-code to a PNG: an isometric view of all extrusions plus a top view of one layer.

    python3 tools/gcode/preview.py file.gcode out.png [--layer N] [--title "..."]

Used as visual evidence for slicer work (not part of the product; the app renders in the browser).
"""
import math
import sys

from PIL import Image, ImageDraw, ImageFont

COLORS = {  # the mockup G-code palette (docs/Design/Design-language.md)
    "Outer wall": (255, 138, 92), "Inner wall": (242, 191, 75), "Solid infill": (201, 107, 214),
    "Sparse infill": (150, 90, 170), "Skirt": (127, 211, 166),
}
BG, FG, MUTED = (18, 17, 16), (239, 235, 228), (127, 121, 111)


def parse(path):
    layers, cur, pos, feature, z = [], None, [0.0, 0.0, 0.0], "Custom", 0.0
    for raw in open(path, encoding="utf-8"):
        line, _, comment = raw.partition(";")
        comment = comment.strip()
        if comment.startswith("TYPE:"):
            feature = comment[5:]
        elif comment == "LAYER_CHANGE":
            cur = []
            layers.append(cur)
        words = line.split()
        if not words or words[0] not in ("G0", "G1"):
            continue
        args = {w[0]: float(w[1:]) for w in words[1:] if len(w) > 1 and w[0] in "XYZEF"}
        to = [args.get("X", pos[0]), args.get("Y", pos[1]), args.get("Z", pos[2])]
        if args.get("E", 0) > 0 and (to[0], to[1]) != (pos[0], pos[1]) and cur is not None:
            cur.append((feature, pos[0], pos[1], to[0], to[1], to[2]))
        pos = to
    return [l for l in layers if l]


def iso(x, y, z, cx, cy):
    a = math.radians(-35)
    x1, y1 = (x - cx) * math.cos(a) - (y - cy) * math.sin(a), (x - cx) * math.sin(a) + (y - cy) * math.cos(a)
    e = math.radians(30)
    return x1, -(z * math.cos(e) + y1 * math.sin(e))


def render(layers, out, layer_no, title):
    xs = [s[i] for l in layers for s in l for i in (1, 3)]
    ys = [s[i] for l in layers for s in l for i in (2, 4)]
    cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    W, H, S = 1600, 900, 2
    img = Image.new("RGB", (W * S, H * S), BG)
    d = ImageDraw.Draw(img)
    # left: isometric, every layer
    pts = [iso(s[1], s[2], s[5], cx, cy) for l in layers for s in l]
    minx, maxx = min(p[0] for p in pts), max(p[0] for p in pts)
    miny, maxy = min(p[1] for p in pts), max(p[1] for p in pts)
    k = min(880 * S / (maxx - minx + 1e-9), 760 * S / (maxy - miny + 1e-9))
    ox, oy = 40 * S + (880 * S - (maxx - minx) * k) / 2 - minx * k, 100 * S - miny * k
    for li, l in enumerate(layers):
        for f, x0, y0, x1, y1, z in l:
            c = COLORS.get(f, MUTED)
            if f == "Sparse infill" and li % 3:
                continue  # thin out sparse infill for readability
            p, q = iso(x0, y0, z, cx, cy), iso(x1, y1, z, cx, cy)
            d.line([(ox + p[0] * k, oy + p[1] * k), (ox + q[0] * k, oy + q[1] * k)], fill=c, width=max(1, S))
    # right: top view of one layer
    l = layers[min(layer_no, len(layers) - 1)]
    lx = [s[i] for s in l for i in (1, 3)]
    ly = [s[i] for s in l for i in (2, 4)]
    k2 = min(560 * S / (max(lx) - min(lx) + 1e-9), 680 * S / (max(ly) - min(ly) + 1e-9))
    bx, by = 980 * S + (560 * S - (max(lx) - min(lx)) * k2) / 2, 130 * S + (680 * S + (max(ly) - min(ly)) * k2) / 2
    for f, x0, y0, x1, y1, z in l:
        d.line([(bx + (x0 - min(lx)) * k2, by - (y0 - min(ly)) * k2), (bx + (x1 - min(lx)) * k2, by - (y1 - min(ly)) * k2)],
               fill=COLORS.get(f, MUTED), width=max(2, int(0.45 * k2)))
    try:
        font = ImageFont.truetype("DejaVuSans.ttf", 22 * S)
        small = ImageFont.truetype("DejaVuSans.ttf", 14 * S)
    except OSError:
        font = small = ImageFont.load_default()
    d.text((40 * S, 36 * S), title, fill=FG, font=font)
    d.text((980 * S, 96 * S), f"layer {layer_no + 1} of {len(layers)} · z {l[0][5]:.2f} mm (top view)", fill=MUTED, font=small)
    x = 40 * S
    for name, c in COLORS.items():
        d.rectangle([x, (H - 40) * S, x + 22 * S, (H - 34) * S], fill=c)
        d.text((x + 30 * S, (H - 46) * S), name, fill=MUTED, font=small)
        x += 190 * S
    img.save(out)
    print("wrote", out)


if __name__ == "__main__":
    src, dst = sys.argv[1], sys.argv[2]
    layer = int(sys.argv[sys.argv.index("--layer") + 1]) if "--layer" in sys.argv else None
    title = sys.argv[sys.argv.index("--title") + 1] if "--title" in sys.argv else src
    ls = parse(src)
    render(ls, dst, layer if layer is not None else len(ls) // 2, title)
