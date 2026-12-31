# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "scipy", "fast-simplification", "trimesh"]
# ///
import struct
import sys
from pathlib import Path

import fast_simplification
import numpy as np
import trimesh
from scipy.ndimage import maximum_filter
from scipy.spatial import cKDTree

# SMK – National Gallery of Denmark, Royal Cast Collection. CC0.
# https://sketchfab.com/smkmuseum / https://huggingface.co/datasets/allenai/objaverse
# Pass the directory containing the four original Objaverse GLBs (named by UID).
# Each wrap is fitted at waist and thigh in coordinates normalized to height 200.
CASTS = [
    # KAS1549, Discobolus
    ("discus", 166, "50f50abf45414ad8a658325df7a5fcb3", (-13, 117, -9, 21, 21), (-10, 84, -6, 32, 28)),
    # KAS2100, Zeus or Poseidon from the Artemision
    ("artemision", 192, "d4876aa609304682945145debedfc77e", (-6, 113, 5, 21, 16), (-6, 81, 4, 32, 19)),
    # KAS11, Doryphoros
    ("doryphoros", 168, "2b213f98afa742a5880af130b4d4eddc", (-1, 119, 12, 19, 15), (-1, 90, 12, 24, 19)),
    # KAS353, Apollo Belvedere
    ("apollo", 224, "fe5c0cffdc2a4f3985872212c692af0c", (-13, 121, 6, 19, 17), (-13, 89, 6, 25, 19)),
]


def drapery(waist, hem):
    rings = []
    angle = np.arange(96) * 2 * np.pi / 96
    x, z = np.sin(angle), np.cos(angle)
    # A rolled edge, gathered folds and a sloping hem. Close both ends so the
    # underside of the cloth remains solid from below the floating plinth.
    for t, inset in [
        (0, -9),
        (0, -2),
        (0.04, 1),
        (0.1, 2),
        (0.14, 0.6),
        (0.2, 1.6),
        (0.24, 0),
        *[(i / 32, 0) for i in range(10, 33)],
        (1, -2),
        (1, -12),
    ]:
        cx, y, cz, w, d = np.array(waist) * (1 - t) + np.array(hem) * t
        folds = (np.sin(14 * angle + t * 2 + 1.7 * z) + 0.36 * np.sin(23 * angle - t * 3)) * t
        gathered = np.sin(28 * t + 6 * x - 4 * z + 2 * np.sin(5 * t + x))
        r = inset + folds * 1.25 + 1.15 * gathered * (1 - t) + 0.75 * np.sin(10 * t + 2 * x)
        h = y + 3 * x + t * t * (3 * np.sin(3 * angle) - 3 * z + 5 * x - 4) - 2 * z * z
        rings.append(np.column_stack((cx + (w + r) * x, h, cz + (d + r) * z)))
    v = np.vstack(rings)
    f = []
    for i in range(len(rings) - 1):
        for j in range(96):
            a, b = i * 96 + j, i * 96 + (j + 1) % 96
            f.extend([(a, a + 96, b), (b, a + 96, b + 96)])
    for i in range(1, 95):
        f.extend([(0, i, i + 1), (-96, i - 95, i - 96)])
    return trimesh.Trimesh(v, np.array(f) % len(v), process=False)


def illumination(mesh):
    # Approximate ambient occlusion by projecting the dense surface onto
    # depth maps around a Fibonacci sphere. No runtime shadows are required.
    v, n = mesh.vertices.view(np.ndarray), mesh.vertex_normals.view(np.ndarray)
    visible = np.zeros(len(v))
    for i in range(40):
        y = (i + 0.5) / 20 - 1
        a = i * 2.399963
        right = np.array([np.cos(a), 0, np.sin(a)])
        direction = np.cross(right, [0, 1, 0]) * np.sqrt(1 - y * y) + [0, y, 0]
        u, w, h = (v @ np.array([right, np.cross(direction, right), direction]).T).T
        u, w = ((axis - axis.min()).astype(int) for axis in (u, w))
        depth = np.full((u.max() + 1, w.max() + 1), -np.inf)
        np.maximum.at(depth, (u, w), h)
        visible += np.maximum(n @ direction, 0) * (maximum_filter(depth, 3)[u, w] < h + 2.6)
    sun = np.maximum(0, n @ [-0.56, 0.74, 0.38])
    return (0.52 + 0.45 * sun + 0.15 * n[:, 1]) * (0.42 + 0.58 * np.minimum(1, visible / 10))


def bake(path, name, height, uid, waist, hem):
    scan = trimesh.load_scene(path / (uid + ".glb")).to_mesh()
    scan.merge_vertices(merge_tex=True, merge_norm=True)
    scan.apply_translation(-scan.bounds.mean(axis=0))
    scan.apply_scale(200 / scan.extents[1])
    scan.apply_translation([0, 100, 0])
    # Discard the covered core of the cast before packing the game asset.
    x, y, z = scan.triangles_center.T
    covered = (
        (y > hem[1] + 4)
        & (y < waist[1] - 5)
        & (abs(x - waist[0]) < waist[3] * 0.63)
        & (abs(z - waist[2]) < hem[4] + 2)
    )
    scan.update_faces(~covered)
    scan.remove_unreferenced_vertices()
    mesh = trimesh.util.concatenate([scan, drapery(waist, hem)])
    light = illumination(mesh)
    v, f = fast_simplification.simplify(mesh.vertices.copy(), mesh.faces.copy(), target_count=32000)
    dist, ids = cKDTree(mesh.vertices).query(v, k=4)
    weights = 1 / (0.12 + dist**2)
    shade = (light[ids] * weights).sum(1) / weights.sum(1)
    v[:, 1] = v[:, 1].clip(min=0)
    v *= height / 200
    assert len(v) < 65536 and abs(v).max() < 327
    packed = np.column_stack((v * 100, shade * 10000)).round().astype("<i2")
    out = Path("assets/olympus") / (name + ".bin")
    out.write_bytes(struct.pack("<I", len(v)) + packed.tobytes() + f.astype("<u2").tobytes())
    print(name, len(v), len(f), flush=True)


if __name__ == "__main__":
    for cast in CASTS:
        bake(Path(sys.argv[1]), *cast)
