#!/usr/bin/env python3
"""Generate the vector artwork for the lay3r mockups.

Real (procedural) meshes are projected and flat-shaded into SVG, so the mockups show
plausible plates, G-code layer previews and layer-by-layer progress without a 3D engine.

    python3 design/mockups/tools/gen_art.py   ->  design/mockups/assets/art.js
"""
from __future__ import annotations

import json
import math
import pathlib

OUT = pathlib.Path(__file__).resolve().parents[1] / "assets" / "art.js"

# Filament colours used in the mockups (they are the printers' "identity" colours)
JADE, COBALT, SAKURA, BONE = "#2DB59B", "#5B7CFA", "#F09AB8", "#E6DFD0"


# ----------------------------------------------------------------------------- maths
def norm(v):
    length = math.sqrt(sum(c * c for c in v)) or 1.0
    return tuple(c / length for c in v)


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def face_normal(poly):
    # Newell's method: robust for slightly non-planar polygons
    nx = ny = nz = 0.0
    for i, (x1, y1, z1) in enumerate(poly):
        x2, y2, z2 = poly[(i + 1) % len(poly)]
        nx += (y1 - y2) * (z1 + z2)
        ny += (z1 - z2) * (x1 + x2)
        nz += (x1 - x2) * (y1 + y2)
    return norm((nx, ny, nz))


class Camera:
    def __init__(self, azimuth_deg: float, elevation_deg: float):
        self.a = math.radians(azimuth_deg)
        self.e = math.radians(elevation_deg)
        ca, sa, ce, se = math.cos(self.a), math.sin(self.a), math.cos(self.e), math.sin(self.e)
        # direction from the scene towards the viewer, in world coordinates
        self.view = norm((sa * ce, -ca * ce, se))
        self._c = (ca, sa, ce, se)

    def project(self, p):
        x, y, z = p
        ca, sa, ce, se = self._c
        x1 = x * ca + y * sa
        y1 = -x * sa + y * ca
        sx = x1
        sy = -(z * ce + y1 * se)
        depth = -y1 * ce + z * se
        return sx, sy, depth


def shade(hex_color: str, light: float) -> str:
    r, g, b = (int(hex_color[i : i + 2], 16) for i in (1, 3, 5))
    k = 0.38 + 0.78 * light
    hi = max(0.0, light - 0.82) * 1.6  # a touch of highlight
    def ch(c):
        return max(0, min(255, int(c * k + 255 * hi)))
    return f"#{ch(r):02x}{ch(g):02x}{ch(b):02x}"


LIGHT = norm((-0.45, -0.65, 0.85))


# ----------------------------------------------------------------------------- meshes
def vase_profile(t: float) -> float:
    return 25 + 9.5 * math.sin(math.pi * (0.08 + 0.9 * t)) - 3.5 * t


def vase_ring(z: float, height: float, sides: int, twist: float, scale: float = 1.0):
    t = z / height
    r = vase_profile(t) * scale
    rot = twist * t
    return [
        (r * math.cos(rot + 2 * math.pi * j / sides), r * math.sin(rot + 2 * math.pi * j / sides), z)
        for j in range(sides)
    ]


def vase(height=112.0, sides=10, rings=30, twist=math.radians(72)):
    rs = [vase_ring(height * i / rings, height, sides, twist) for i in range(rings + 1)]
    faces = []
    for i in range(rings):
        for j in range(sides):
            a, b = rs[i][j], rs[i][(j + 1) % sides]
            c, d = rs[i + 1][(j + 1) % sides], rs[i + 1][j]
            faces.append([a, b, c, d])
    faces.append(list(reversed(rs[0])))
    faces.append(rs[-1])
    return faces


def gear_outline(teeth=16, r_root=33.0, r_tip=40.0):
    pts, p = [], 2 * math.pi / teeth
    for k in range(teeth):
        a0 = k * p
        for r, f in ((r_root, 0.0), (r_tip, 0.17), (r_tip, 0.40), (r_root, 0.57), (r_root, 0.79)):
            pts.append((r * math.cos(a0 + f * p), r * math.sin(a0 + f * p)))
    return pts


def circle(r, n=28):
    return [(r * math.cos(2 * math.pi * i / n), r * math.sin(2 * math.pi * i / n)) for i in range(n)]


def extrude(outline, z0, z1, hole=None):
    """Side faces + caps. Caps are returned separately because the top cap may have a hole."""
    sides = []
    def walls(loop, inward):
        n = len(loop)
        for i in range(n):
            (x1, y1), (x2, y2) = loop[i], loop[(i + 1) % n]
            q = [(x1, y1, z0), (x2, y2, z0), (x2, y2, z1), (x1, y1, z1)]
            sides.append(list(reversed(q)) if inward else q)
    walls(outline, False)
    if hole:
        walls(hole, True)
    top = ([(x, y, z1) for x, y in outline], [(x, y, z1) for x, y in hole] if hole else None)
    return sides, top


def gear(thickness=14.0):
    outline, hole = gear_outline(), list(reversed(circle(8.5)))
    sides, top = extrude(outline, 0, thickness, hole)
    return sides, top


def gear_tower(height=92.0, rings=20, twist=math.radians(48)):
    """A twisted gear pen cup: the gear outline swept upwards with a twist and a slight taper."""
    base = gear_outline(teeth=14, r_root=30, r_tip=36)
    def ring(i):
        t = i / rings
        a, k = twist * t, 1.0 - 0.06 * math.sin(math.pi * t)
        return [((x * math.cos(a) - y * math.sin(a)) * k, (x * math.sin(a) + y * math.cos(a)) * k, height * t) for x, y in base]
    rs = [ring(i) for i in range(rings + 1)]
    n = len(base)
    faces = [[rs[i][j], rs[i][(j + 1) % n], rs[i + 1][(j + 1) % n], rs[i + 1][j]] for i in range(rings) for j in range(n)]
    faces.append(list(reversed(rs[0])))
    faces.append(rs[-1])
    return faces


def stand(width=62.0):
    prof = [(0, 0), (84, 0), (84, 7), (34, 7), (58, 74), (50, 77), (24, 13), (9, 13), (9, 24), (0, 24)]
    # profile is in (y, z); extrude along x
    faces = []
    n = len(prof)
    for i in range(n):
        (y1, z1), (y2, z2) = prof[i], prof[(i + 1) % n]
        faces.append([(-width / 2, y1, z1), (width / 2, y1, z1), (width / 2, y2, z2), (-width / 2, y2, z2)])
    faces.append([(width / 2, y, z) for y, z in prof])
    faces.append([(-width / 2, y, z) for y, z in reversed(prof)])
    # centre it on the plate
    return [[(x, y - 42, z) for x, y, z in f] for f in faces]


# ----------------------------------------------------------------------------- svg helpers
class Canvas:
    def __init__(self):
        self.items: list[tuple[float, str]] = []  # (order, svg)
        self.xs: list[float] = []
        self.ys: list[float] = []

    def track(self, pts):
        for x, y in pts:
            self.xs.append(x)
            self.ys.append(y)

    def svg(self, pad=6.0, extra_defs="", width=None, height=None, cls=""):
        x0, x1 = min(self.xs) - pad, max(self.xs) + pad
        y0, y1 = min(self.ys) - pad, max(self.ys) + pad
        body = "".join(s for _, s in self.items)
        size = ""
        if width:
            size += f' width="{width}"'
        if height:
            size += f' height="{height}"'
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x0:.1f} {y0:.1f} {x1 - x0:.1f} {y1 - y0:.1f}"'
            f'{size} class="{cls}" preserveAspectRatio="xMidYMid meet"><defs>{extra_defs}</defs>{body}</svg>'
        )


def pts_attr(pts):
    return " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)


def draw_mesh(cv: Canvas, cam: Camera, faces, color, top_caps=(), stroke=None, order_base=0.0, clip=None):
    drawn = []
    for f in faces:
        n = face_normal(f)
        if dot(n, cam.view) <= 0.02:
            continue
        light = max(0.0, dot(n, LIGHT))
        proj = [cam.project(p) for p in f]
        depth = sum(p[2] for p in proj) / len(proj)
        drawn.append((depth, [(p[0], p[1]) for p in proj], shade(color, light)))
    drawn.sort(key=lambda d: d[0])
    clip_attr = f' clip-path="url(#{clip})"' if clip else ""
    st = f' stroke="{stroke}" stroke-width="0.25"' if stroke else ""
    for i, (_, pts, fill) in enumerate(drawn):
        cv.track(pts)
        st2 = st or f' stroke="{fill}" stroke-width="0.35" stroke-linejoin="round"'
        cv.items.append((order_base + i * 1e-6, f'<polygon points="{pts_attr(pts)}" fill="{fill}"{st2}{clip_attr}/>'))
    for outline, hole in top_caps:
        n = face_normal(outline)
        light = max(0.0, dot(n, LIGHT))
        o = [cam.project(p)[:2] for p in outline]
        cv.track(o)
        d = "M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in o) + "Z"
        if hole:
            h = [cam.project(p)[:2] for p in hole]
            d += " M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in h) + "Z"
        fill = shade(color, light)
        cv.items.append((order_base + 0.5, f'<path d="{d}" fill="{fill}" fill-rule="evenodd" stroke="{fill}" stroke-width="0.35"{clip_attr}/>'))
    return drawn


def draw_bed(cv: Canvas, cam: Camera, w: float, d: float, grid=16.0, label: str | None = "X1 Carbon · 256 × 256"):
    hw, hd = w / 2, d / 2
    corners = [(-hw, -hd, 0), (hw, -hd, 0), (hw, hd, 0), (-hw, hd, 0)]
    pc = [cam.project(p)[:2] for p in corners]
    cv.track(pc)
    # plate slab thickness
    slab = [(-hw, -hd, -4), (hw, -hd, -4), (hw, hd, -4), (-hw, hd, -4)]
    ps = [cam.project(p)[:2] for p in slab]
    cv.track(ps)
    cv.items.append((-10, f'<polygon points="{pts_attr([pc[0], pc[1], ps[1], ps[0]])}" class="bed-edge"/>'))
    cv.items.append((-10, f'<polygon points="{pts_attr([pc[1], pc[2], ps[2], ps[1]])}" class="bed-edge2"/>'))
    cv.items.append((-9, f'<polygon points="{pts_attr(pc)}" class="bed"/>'))
    lines = []
    g = grid
    k = -hw + g
    while k < hw - 1e-6:
        a, b = cam.project((k, -hd, 0))[:2], cam.project((k, hd, 0))[:2]
        lines.append(f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}"/>')
        k += g
    k = -hd + g
    while k < hd - 1e-6:
        a, b = cam.project((-hw, k, 0))[:2], cam.project((hw, k, 0))[:2]
        lines.append(f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}"/>')
        k += g
    cv.items.append((-8, f'<g class="bed-grid">{"".join(lines)}</g>'))
    # origin marker + label at the front edge
    o = cam.project((-hw + 6, -hd + 6, 0))[:2]
    cv.items.append((-7, f'<circle cx="{o[0]:.1f}" cy="{o[1]:.1f}" r="1.6" class="bed-origin"/>'))
    if not label:
        return
    lab = cam.project((hw - 4, -hd + 7, 0))[:2]
    ang = math.degrees(math.atan2(cam.project((hw, -hd, 0))[1] - cam.project((-hw, -hd, 0))[1],
                                  cam.project((hw, -hd, 0))[0] - cam.project((-hw, -hd, 0))[0]))
    cv.items.append((-7, f'<text x="{lab[0]:.1f}" y="{lab[1]:.1f}" class="bed-label" text-anchor="end" '
                         f'transform="rotate({ang:.1f} {lab[0]:.1f} {lab[1]:.1f}) skewX(-28)">{label}</text>'))


def shadow(cv: Canvas, cam: Camera, outline2d, opacity=0.35):
    pts = [cam.project((x, y, 0))[:2] for x, y in outline2d]
    cv.items.append((-6, f'<polygon points="{pts_attr(pts)}" class="contact-shadow" opacity="{opacity}"/>'))


# ----------------------------------------------------------------------------- artworks
def plate_art():
    cam = Camera(-32, 30)
    cv = Canvas()
    draw_bed(cv, cam, 256, 256)
    vf = vase()
    shadow(cv, cam, [(p[0] * 1.08 + 6, p[1] * 1.08 + 6) for p in vase_ring(0, 112, 10, 0)], 0.45)
    draw_mesh(cv, cam, vf, COBALT)
    # selection bounding box (dashed) around the vase
    r = 35
    box = [(-r, -r, 0), (r, -r, 0), (r, r, 0), (-r, r, 0)]
    top = [(x, y, 112) for x, y, _ in box]
    segs = []
    for a, b in zip(box, box[1:] + box[:1]):
        segs.append((a, b))
    for a, b in zip(top, top[1:] + top[:1]):
        segs.append((a, b))
    for a, b in zip(box, top):
        segs.append((a, b))
    sel = "".join(
        f'<line x1="{cam.project(a)[0]:.1f}" y1="{cam.project(a)[1]:.1f}" x2="{cam.project(b)[0]:.1f}" y2="{cam.project(b)[1]:.1f}"/>'
        for a, b in segs
    )
    cv.items.append((10, f'<g class="selection">{sel}</g>'))
    # dimension tag
    tag = cam.project((r, -r, 112))[:2]
    cv.items.append((11, f'<g class="dim-tag" transform="translate({tag[0] + 8:.1f} {tag[1] - 6:.1f})"><rect x="0" y="-9" width="58" height="14" rx="4"/><text x="29" y="1" text-anchor="middle">70 × 70 × 112</text></g>'))
    return cv.svg(pad=4, cls="art-plate")


def preview_art(z_cut=74.0):
    cam = Camera(-32, 32)
    cv = Canvas()
    draw_bed(cv, cam, 256, 256, label=None)
    H, sides, twist = 112.0, 10, math.radians(72)
    # skirt
    skirt = [cam.project((x * 1.35, y * 1.35, 0))[:2] for x, y, _ in vase_ring(0, H, 40, 0)]
    cv.items.append((-5, f'<polygon points="{pts_attr(skirt)}" class="gc-skirt"/>'))
    z, step, i = 0.3, 1.25, 0
    while z < z_cut:
        outer = [cam.project(p)[:2] for p in vase_ring(z, H, sides, twist)]
        inner = [cam.project(p)[:2] for p in vase_ring(z, H, sides, twist, 0.9)]
        cv.track(outer)
        cls_o = "gc-outer" if (i % 9) else "gc-outer gc-seam"
        cv.items.append((z, f'<polygon points="{pts_attr(inner)}" class="gc-inner"/><polygon points="{pts_attr(outer)}" class="{cls_o}"/>'))
        z += step
        i += 1
    # top (current) layer: solid fill + infill lines + walls highlighted
    ring = vase_ring(z_cut, H, sides, twist)
    top = [cam.project(p)[:2] for p in ring]
    inner = [cam.project(p)[:2] for p in vase_ring(z_cut, H, sides, twist, 0.86)]
    cv.items.append((z_cut, f'<clipPath id="toplayer"><polygon points="{pts_attr(inner)}"/></clipPath>'))
    lines = []
    for k in range(-80, 81, 4):
        a = cam.project((k - 45, -45, z_cut))
        b = cam.project((k + 45, 45, z_cut))
        lines.append(f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}"/>')
    cv.items.append((z_cut + 0.1, f'<polygon points="{pts_attr(top)}" class="gc-top-fill"/>'
                                   f'<g class="gc-infill" clip-path="url(#toplayer)">{"".join(lines)}</g>'
                                   f'<polygon points="{pts_attr(inner)}" class="gc-inner gc-cur"/>'
                                   f'<polygon points="{pts_attr(top)}" class="gc-outer gc-cur"/>'))
    # ghost of the rest of the model
    ghost = [cam.project(p)[:2] for p in vase_ring(H, H, sides, twist)]
    cv.track(ghost)
    for zz in (z_cut + 12, z_cut + 24, H):
        g = [cam.project(p)[:2] for p in vase_ring(min(zz, H), H, sides, twist)]
        cv.items.append((zz, f'<polygon points="{pts_attr(g)}" class="gc-ghost"/>'))
    # nozzle marker
    n = cam.project(ring[3])
    cv.items.append((200, f'<g class="nozzle" transform="translate({n[0]:.1f} {n[1]:.1f})"><path class="cone" d="M0,-1 L-3.2,-7 L3.2,-7 Z"/><rect x="-5.5" y="-15" width="11" height="8" rx="1.6"/><circle r="1.6"/></g>'))
    # travel moves
    a, b = cam.project(ring[3]), cam.project(vase_ring(z_cut, H, sides, twist, 0.86)[6])
    cv.items.append((201, f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}" class="gc-travel"/>'))
    # zoom: frame the model (plus some of the plate) instead of the whole bed
    model = [cam.project(p)[:2] for zz in (0, H) for p in vase_ring(zz, H, 40, 0, 1.45)] + [(n[0], n[1] - 24)]
    xs, ys = [x for x, _ in model], [y for _, y in model]
    cx, cy, w, h = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2, max(xs) - min(xs), max(ys) - min(ys)
    w, h = max(w, h * 1.35) * 1.25, max(h, w / 1.35) * 1.18
    cv.xs, cv.ys = [cx - w / 2, cx + w / 2], [cy - h / 2, cy + h / 2]
    return cv.svg(pad=0, cls="art-preview")


def progress_art(kind: str, color: str, fraction: float, ident: str):
    cam = Camera(-28, 14)
    cv = Canvas()
    if kind == "gear":
        sides, top = gear()
        faces, caps, height = sides, [top], 14.0
    elif kind == "vase":
        faces, caps, height = vase(), [], 112.0
    elif kind == "tower":
        faces, caps, height = gear_tower(), [], 92.0
    else:
        faces, caps, height = stand(), [], 77.0
    # ghost silhouette: all faces, flat
    ghost = Canvas()
    draw_mesh(ghost, cam, faces, "#808080", caps)
    sil = "".join(s.replace('fill="#', 'data-f="#') for _, s in ghost.items)
    cv.xs, cv.ys = ghost.xs, ghost.ys
    y_bottom, y_top = max(cv.ys), min(cv.ys)
    # projected y of the cut: approximate with the vertical extent (low elevation view)
    y_cut = y_bottom - (y_bottom - y_top) * fraction
    clip_id = f"done-{ident}"
    x0, x1 = min(cv.xs) - 2, max(cv.xs) + 2
    defs = (
        f'<clipPath id="{clip_id}"><rect x="{x0:.1f}" y="{y_cut:.1f}" width="{x1 - x0:.1f}" height="{y_bottom - y_cut + 4:.1f}"/></clipPath>'
        f'<clipPath id="sil-{ident}">{sil}</clipPath>'
        f'<pattern id="lines-{ident}" width="4" height="1.6" patternUnits="userSpaceOnUse">'
        f'<rect width="4" height="0.55" fill="rgba(0,0,0,0.22)"/></pattern>'
    )
    cv.items.append((0, f'<g class="ghost">{sil}</g>'))
    solid = Canvas()
    draw_mesh(solid, cam, faces, color, caps, clip=clip_id)
    cv.items.extend((1 + o, s) for o, s in solid.items)
    cv.items.append((5, f'<rect x="{x0:.1f}" y="{y_cut:.1f}" width="{x1 - x0:.1f}" height="{y_bottom - y_cut + 4:.1f}" fill="url(#lines-{ident})" clip-path="url(#sil-{ident})"/>'))
    if 0 < fraction < 1:
        cv.items.append((6, f'<rect x="{x0:.1f}" y="{y_cut - 0.9:.1f}" width="{x1 - x0:.1f}" height="1.8" class="hot-layer" clip-path="url(#sil-{ident})"/>'))
    return cv.svg(pad=3, extra_defs=defs, cls="art-progress")


def thumb_art(kind: str, color: str):
    cam = Camera(-34, 28)
    cv = Canvas()
    if kind == "gear":
        sides, top = gear()
        draw_mesh(cv, cam, sides, color, [top])
    elif kind == "vase":
        draw_mesh(cv, cam, vase(), color)
    elif kind == "stand":
        draw_mesh(cv, cam, stand(), color)
    elif kind == "tower":
        draw_mesh(cv, cam, gear_tower(), color)
    elif kind == "box":
        sides, top = extrude([(-40, -28), (40, -28), (40, 28), (-40, 28)], 0, 34,
                             list(reversed([(-36, -24), (36, -24), (36, 24), (-36, 24)])))
        draw_mesh(cv, cam, sides, color, [top])
    elif kind == "clip":
        outline = [(math.cos(a) * 14, math.sin(a) * 14) for a in [i * math.pi / 14 for i in range(-3, 18)]]
        outline += [(-6, -24), (6, -24)]
        sides, top = extrude(outline, 0, 10, list(reversed(circle(8.5, 24))))
        draw_mesh(cv, cam, sides, color, [top])
    return cv.svg(pad=4, cls="art-thumb")


def live_layer_art(fraction=0.62):
    """Top-down view of the current layer of the gear, as the X1C prints it."""
    outline = gear_outline()
    hole = circle(8.5, 36)
    def poly(pts, s=1.0):
        return pts_attr([(x * s, -y * s) for x, y in pts])
    lines, k = [], -48.0
    while k <= 48:
        lines.append(((k - 48, -48), (k + 48, 48)))
        k += 3.2
    n_done = int(len(lines) * fraction)
    done = "".join(f'<line x1="{a[0]:.1f}" y1="{-a[1]:.1f}" x2="{b[0]:.1f}" y2="{-b[1]:.1f}"/>' for a, b in lines[:n_done])
    todo = "".join(f'<line x1="{a[0]:.1f}" y1="{-a[1]:.1f}" x2="{b[0]:.1f}" y2="{-b[1]:.1f}"/>' for a, b in lines[n_done:])
    region = "M" + " L".join(f"{x * 0.9:.1f},{-y * 0.9:.1f}" for x, y in outline) + "Z M" + " L".join(f"{x * 1.25:.1f},{-y * 1.25:.1f}" for x, y in hole) + "Z"
    na, nb = lines[n_done - 1]
    t = 0.62
    nx, ny = na[0] + (nb[0] - na[0]) * t, -(na[1] + (nb[1] - na[1]) * t)
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="-50 -50 100 100" class="art-live">'
        f'<defs><clipPath id="infill-region"><path d="{region}" clip-rule="evenodd"/></clipPath></defs>'
        f'<polygon points="{poly(outline, 1.0)}" class="ll-fill"/>'
        f'<g class="ll-infill-todo" clip-path="url(#infill-region)">{todo}</g>'
        f'<g class="ll-infill" clip-path="url(#infill-region)">{done}</g>'
        f'<polygon points="{poly(outline, 1.0)}" class="ll-outer"/>'
        f'<polygon points="{poly(outline, 0.95)}" class="ll-inner"/>'
        f'<polygon points="{poly(hole, 1.0)}" class="ll-outer"/>'
        f'<polygon points="{poly(hole, 1.12)}" class="ll-inner"/>'
        f'<line x1="{nx:.1f}" y1="{ny:.1f}" x2="{nx + 14:.1f}" y2="{ny - 22:.1f}" class="ll-travel"/>'
        f'<g class="ll-nozzle" transform="translate({nx:.1f} {ny:.1f})"><circle r="3.2"/><circle r="0.9" class="core"/></g>'
        "</svg>"
    )


def main():
    art = {
        "plate": plate_art(),
        "preview": preview_art(),
        "progress-x1c": progress_art("tower", JADE, 0.46, "x1c"),
        "thumb-tower": thumb_art("tower", JADE),
        "progress-prusa": progress_art("vase", COBALT, 0.71, "prusa"),
        "progress-a1": progress_art("stand", SAKURA, 1.0, "a1"),
        "progress-ender": progress_art("vase", BONE, 0.0, "ender"),
        "thumb-gear": thumb_art("gear", JADE),
        "thumb-vase": thumb_art("vase", COBALT),
        "thumb-stand": thumb_art("stand", SAKURA),
        "thumb-box": thumb_art("box", BONE),
        "thumb-clip": thumb_art("clip", "#E8743B"),
        "thumb-box-jade": thumb_art("box", JADE),
        "live-layer": live_layer_art(),
    }
    OUT.write_text("/* generated by tools/gen_art.py */\nwindow.ART = " + json.dumps(art) + ";\n", encoding="utf-8")
    print(f"wrote {OUT} ({OUT.stat().st_size // 1024} KiB)")


if __name__ == "__main__" and "--frontend" not in __import__("sys").argv:
    main()


# ----------------------------------------------------------------------------- frontend export
def progress_parts(kind: str, color: str):
    """Static parts of the layer-fill progress for the Angular component: the ghost silhouette,
    the shaded solid and the silhouette as a clip path, plus the y range of the model."""
    cam = Camera(-28, 14)
    faces = {"tower": gear_tower, "vase": vase, "stand": stand}[kind]()
    ghost = Canvas()
    draw_mesh(ghost, cam, faces, "#808080")
    solid = Canvas()
    draw_mesh(solid, cam, faces, color)
    pad = 3
    x0, x1 = min(ghost.xs) - pad, max(ghost.xs) + pad
    y0, y1 = min(ghost.ys) - pad, max(ghost.ys) + pad
    sil = "".join(s for _, s in ghost.items)
    return {
        "viewBox": f"{x0:.1f} {y0:.1f} {x1 - x0:.1f} {y1 - y0:.1f}",
        "yTop": round(min(ghost.ys), 2),
        "yBottom": round(max(ghost.ys), 2),
        "x0": round(x0, 2),
        "width": round(x1 - x0, 2),
        "ghost": sil.replace('fill="#', 'data-f="#'),
        "solid": "".join(s for _, s in solid.items),
        "silhouette": sil,
    }


def export_frontend():
    import pathlib as _p
    out = _p.Path(__file__).resolve().parents[3] / "frontend/src/app/design-system/art/models.generated.ts"
    out.parent.mkdir(parents=True, exist_ok=True)
    models = {
        "gear-cup": progress_parts("tower", JADE),
        "planter": progress_parts("vase", COBALT),
        "phone-stand": progress_parts("stand", SAKURA),
        "planter-bone": progress_parts("vase", BONE),
    }
    thumbs = {
        "gear": thumb_art("gear", JADE), "planter": thumb_art("vase", COBALT), "phone-stand": thumb_art("stand", SAKURA),
        "box": thumb_art("box", BONE), "clip": thumb_art("clip", "#E8743B"), "box-jade": thumb_art("box", JADE),
        "gear-cup": thumb_art("tower", JADE),
    }
    out.write_text(
        "// Generated by design/mockups/tools/gen_art.py (export_frontend). Do not edit.\n"
        "// Flat-shaded projections of procedural meshes, used until real model thumbnails exist.\n\n"
        "export interface ModelArt {\n  viewBox: string;\n  yTop: number;\n  yBottom: number;\n  x0: number;\n  width: number;\n"
        "  ghost: string;\n  solid: string;\n  silhouette: string;\n}\n\n"
        f"export const MODEL_ART: Record<string, ModelArt> = {json.dumps(models)};\n\n"
        f"export const THUMBNAILS: Record<string, string> = {json.dumps(thumbs)};\n",
        encoding="utf-8",
    )
    print(f"wrote {out} ({out.stat().st_size // 1024} KiB)")


if __name__ == "__main__" and "--frontend" in __import__("sys").argv:
    export_frontend()
