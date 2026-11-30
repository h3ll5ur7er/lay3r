#!/usr/bin/env python3
"""Export the mockup meshes (design/mockups/tools/gen_art.py) as binary STL test models.

    python3 tools/fixtures/gen_models.py [--hires]   -> backend/fixtures/models/*.stl

The meshes are procedural, so the files are reproducible. `--hires` also writes a 150k-triangle
vase for benchmarks into backend/target/ (not committed).
"""
import importlib.util
import math
import pathlib
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("gen_art", ROOT / "design/mockups/tools/gen_art.py")
art = importlib.util.module_from_spec(spec)
spec.loader.exec_module(art)


def ear_clip(poly):
    """Triangulate a simple polygon given as 3D points lying in a plane (projected by its normal)."""
    n = art.face_normal(poly)
    ax = max(range(3), key=lambda i: abs(n[i]))
    u, v = [i for i in range(3) if i != ax]
    pts = [(p[u], p[v]) for p in poly]
    idx = list(range(len(poly)))
    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    # winding of the polygon in the projection plane decides which corners are convex
    orient = 1 if sum(cross((0, 0), pts[i], pts[(i + 1) % len(pts)]) for i in range(len(pts))) > 0 else -1
    tris, guard = [], 0
    while len(idx) > 3 and guard < 10000:
        guard += 1
        for k in range(len(idx)):
            i0, i1, i2 = idx[k - 1], idx[k], idx[(k + 1) % len(idx)]
            a, b, c = pts[i0], pts[i1], pts[i2]
            if cross(a, b, c) * orient <= 0:
                continue
            if any(j not in (i0, i1, i2) and cross(a, b, pts[j]) * orient > 0 and cross(b, c, pts[j]) * orient > 0
                   and cross(c, a, pts[j]) * orient > 0 for j in idx):
                continue
            tris.append((poly[i0], poly[i1], poly[i2]))
            idx.pop(k)
            break
    tris.append(tuple(poly[i] for i in idx))
    return tris


def triangles(faces):
    out = []
    for f in faces:
        if len(f) == 3:
            out.append(tuple(f))
        elif len(f) == 4:
            out += [(f[0], f[1], f[2]), (f[0], f[2], f[3])]
        else:
            out += ear_clip(f)
    return out


def write_stl(path, tris):
    with open(path, "wb") as fh:
        fh.write(b"lay3r fixture".ljust(80, b" "))
        fh.write(struct.pack("<I", len(tris)))
        for t in tris:
            fh.write(struct.pack("<3f", 0, 0, 0))
            for p in t:
                fh.write(struct.pack("<3f", *p))
            fh.write(b"\0\0")
    print(path.relative_to(ROOT), len(tris), "triangles")


def main():
    out = ROOT / "backend/fixtures/models"
    out.mkdir(parents=True, exist_ok=True)
    write_stl(out / "twisted-planter.stl", triangles(art.vase()))
    write_stl(out / "gear-tower.stl", triangles(art.gear_tower()))
    write_stl(out / "phone-stand.stl", triangles(art.stand()))
    if "--hires" in sys.argv:
        target = ROOT / "backend/target/bench"
        target.mkdir(parents=True, exist_ok=True)
        write_stl(target / "planter-hires.stl", triangles(art.vase(sides=240, rings=320)))


if __name__ == "__main__":
    main()
