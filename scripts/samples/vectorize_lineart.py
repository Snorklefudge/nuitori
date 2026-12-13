# Line art (even black outlines + flat colours) → embroidery-ready SVG:
#   colour areas become fills that meet under the middle of the lines (no gaps, no fill on fill),
#   lines become strokes along their centre (→ satin in Nuitori), thick black blobs (nose) become fills.
# Sewing order in the file: fills by colour, then line colours. Needs: pip install scikit-image shapely
# Usage: python vectorize_lineart.py in.png out.svg width_mm
import sys
import numpy as np
from PIL import Image
from scipy import ndimage as ndi
from skimage.measure import find_contours
from skimage.morphology import skeletonize, remove_small_objects
from shapely.geometry import LineString, Polygon
from shapely.ops import unary_union

src, dst, width_mm = sys.argv[1], sys.argv[2], float(sys.argv[3])
PAL = {  # name: (rgb, kind)
    "white": ((255, 255, 255), "fill"),
    "pink": ((244, 168, 168), "fill"),
    "red": ((228, 64, 52), "fill"),
    "gold": ((250, 204, 84), "fill"),
    "darkgold": ((206, 150, 44), "line"),
    "black": ((22, 22, 22), "line"),
}
names = list(PAL)
img = np.asarray(Image.open(src).convert("RGB")).astype(np.float32)
pal = np.array([PAL[n][0] for n in names], np.float32)
lab = np.argmin(((img[:, :, None, :] - pal[None, None]) ** 2).sum(-1), -1)
idx = {n: i for i, n in enumerate(names)}

black = lab == idx["black"]
black = remove_small_objects(black, max_size=40)
inside = ndi.binary_fill_holes(black | ((lab != idx["white"]) & ~black))
ys, xs = np.nonzero(inside)
y0, y1, x0, x1 = ys.min() - 4, ys.max() + 5, xs.min() - 4, xs.max() + 5
lab, black, inside = lab[y0:y1, x0:x1], black[y0:y1, x0:x1], inside[y0:y1, x0:x1]
H, W = lab.shape

# Line width: typical thickness of the black lines.
dist = ndi.distance_transform_edt(black)
skel = skeletonize(black)
lw = float(np.median(dist[skel]) * 2)
# Thick black parts (nose, bell slot) are fills, not lines.
core = dist > lw * 0.75
thick = ndi.binary_dilation(core, iterations=int(lw * 0.75) + 1) & black
lines_black = black & ~thick

# Label map inside the silhouette: line pixels take the nearest colour area → fills meet under the line centre.
area_lab = np.where(lab == idx["darkgold"], idx["gold"], lab)
area = np.zeros_like(black)
for n in ["white", "pink", "red", "gold"]:
    # Small specks are anti-aliased line edges, not colour areas.
    area |= remove_small_objects(inside & ~black & (area_lab == idx[n]), max_size=int(lw * lw * 1.5))
_, (iy, ix) = ndi.distance_transform_edt(~area, return_indices=True)
# Fills end at the centre of the outer outline, not at its outer edge.
core_in = ndi.distance_transform_edt(inside) > lw / 2
fill_lab = np.where(core_in, area_lab[iy, ix], -1)
fill_lab[thick] = idx["black"]


def polys(mask, simplify=0.8):
    m = np.pad(mask, 1)
    rings = [Polygon(np.c_[c[:, 1] - 1, c[:, 0] - 1]) for c in find_contours(m.astype(float), 0.5) if len(c) > 8]
    rings = [r.buffer(0) for r in rings if r.is_valid or r.buffer(0).area > 0]
    # even-odd: nested rings are holes
    g = None
    for r in sorted(rings, key=lambda r: -r.area):
        g = r if g is None else g.symmetric_difference(r)
    if g is None:
        return []
    g = g.buffer(3, join_style=1).buffer(-3, join_style=1).buffer(-2, join_style=1).buffer(2, join_style=1)  # no pixel steps
    g = g.simplify(simplify)
    return [p for p in getattr(g, "geoms", [g]) if p.area > 20]


def strokes(mask):
    """Skeleton → polylines between ends/junctions; short spurs dropped."""
    sk = skeletonize(mask)
    pts = set(zip(*np.nonzero(sk)))
    nb = lambda p: [(p[0] + dy, p[1] + dx) for dy in (-1, 0, 1) for dx in (-1, 0, 1) if (dy or dx) and (p[0] + dy, p[1] + dx) in pts]
    deg = {p: len(nb(p)) for p in pts}
    nodes = [p for p in pts if deg[p] != 2]
    used, out = set(), []
    def walk(a, b):
        path, prev, cur = [a, b], a, b
        used.add((a, b)); used.add((b, a))
        while deg[cur] == 2:
            nxt = [q for q in nb(cur) if q != prev and q not in path[-3:]]
            if not nxt:
                break
            prev, cur = cur, nxt[0]
            used.add((prev, cur)); used.add((cur, prev))
            path.append(cur)
        return path
    for n in nodes:
        for m in nb(n):
            if (n, m) not in used:
                out.append(walk(n, m))
    # loops without nodes
    seen = {p for l in out for p in l}
    for p in pts:
        if p not in seen and deg[p] == 2:
            l = walk(p, nb(p)[0])
            seen.update(l)
            l.append(p)
            out.append(l)
    lines = []
    for l in out:
        ls = LineString([(x, y) for y, x in l])
        if ls.length < lw * 0.9:  # spur from a blob end
            continue
        lines.append(ls)
    # Join lines that continue each other through a junction (nearly straight on).
    return join(lines)


def join(lines, near=None):
    near = near or lw * 0.8
    def ends(l):
        c = list(l.coords)
        k = min(6, len(c) - 1)
        def d(a, b):
            v = np.subtract(b, a); return v / (np.hypot(*v) or 1)
        return [(c[0], d(c[k], c[0])), (c[-1], d(c[-1 - k], c[-1]))]
    while True:
        best = None
        for i in range(len(lines)):
            for j in range(i + 1, len(lines)):
                for a, (pa, da) in enumerate(ends(lines[i])):
                    for b, (pb, db) in enumerate(ends(lines[j])):
                        dd = np.hypot(pa[0] - pb[0], pa[1] - pb[1])
                        cos = -float(np.dot(da, db))
                        if dd <= near and cos > 0.8 and (best is None or cos > best[0]):
                            best = (cos, i, a, j, b)
        if not best:
            return lines
        _, i, a, j, b = best
        ci, cj = list(lines[i].coords), list(lines[j].coords)
        if a == 0: ci.reverse()
        if b == 1: cj.reverse()
        lines[i] = LineString(ci + cj)
        del lines[j]


def bezier_d(c, closed):
    """Polyline → smooth cubic path (Catmull-Rom)."""
    p = np.array(c)
    if closed:
        p = p[:-1]
    n = len(p)
    if n < 3:
        return "M" + " L".join(f"{x:.1f} {y:.1f}" for x, y in p)
    out = [f"M{p[0][0]:.1f} {p[0][1]:.1f}"]
    rng = range(n) if closed else range(n - 1)
    for i in rng:
        p0, p1, p2, p3 = p[(i - 1) % n if closed else max(i - 1, 0)], p[i], p[(i + 1) % n], p[(i + 2) % n if closed else min(i + 2, n - 1)]
        a, b = p1 + (p2 - p0) / 6, p2 - (p3 - p1) / 6
        out.append(f"C{a[0]:.1f} {a[1]:.1f} {b[0]:.1f} {b[1]:.1f} {p2[0]:.1f} {p2[1]:.1f}")
    return " ".join(out) + (" Z" if closed else "")


def hexc(n):
    return "#%02x%02x%02x" % PAL[n][0]


U = lw * 0.12  # underlap of the first-sewn colour under its neighbours
out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width_mm}mm" height="{width_mm * H / W:.1f}mm" viewBox="0 0 {W} {H}">',
       "  <!-- Made with scripts/samples/vectorize_lineart.py: fills by colour (meeting under the line centres),",
       "       then lines along their centre (satin in Nuitori). -->"]
def fill_paths(n):
    for p in polys(fill_lab == idx[n]):
        if n == "white":
            p = p.buffer(U, join_style=2)
        d = " ".join("M" + " L".join(f"{x:.1f} {y:.1f}" for x, y in r.coords[:-1]) + " Z" for r in [p.exterior, *p.interiors])
        out.append(f'  <path d="{d}" fill="{hexc(n)}"/>')


def line_paths(n, mask):
    mask = remove_small_objects(mask, max_size=30)
    d2 = ndi.distance_transform_edt(mask)
    for l in strokes(mask):
        w = float(np.median([d2[int(round(y)), int(round(x))] for x, y in l.coords])) * 2
        c = list(l.simplify(1.2).coords)
        closed = np.hypot(c[0][0] - c[-1][0], c[0][1] - c[-1][1]) < lw * 0.6 and l.length > lw * 4
        if closed:
            c[-1] = c[0]
        out.append(f'  <path d="{bezier_d(c, closed)}" fill="none" stroke="{hexc(n)}" stroke-width="{max(w, lw * 0.5):.1f}" stroke-linecap="round" stroke-linejoin="round"/>')


# Sewing order: one block per thread — light fills, gold details, then everything black.
for n in ["white", "pink", "red", "gold"]:
    fill_paths(n)
line_paths("darkgold", (lab == idx["darkgold"]) & inside)
fill_paths("black")
line_paths("black", lines_black)
out.append("</svg>")
open(dst, "w", encoding="utf-8", newline="\n").write("\n".join(out) + "\n")
print(f"ok: {W}x{H}px, line width {lw:.1f}px, {len(out) - 4} elements")
