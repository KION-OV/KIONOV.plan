"""Lokale GEO-02-Probe mit Blenders OBJ-Operatoren und dem synthetischen Beispieldach."""
from collections import Counter
import hashlib
import json
import math
from pathlib import Path

import bpy

ROOT = Path(__file__).resolve().parent
SOURCE = ROOT / "Pultdach-Nord.obj"
RESULT = ROOT / "Pultdach-Nord-Blender.obj"
LOG = ROOT / "Pruefung.json"
TOLERANCE = 1e-6
SHIFT = 0.125

# Direkte Entsprechung von Free::sample() und Free::obj() in src/gelaende/freiform.rs.
META = {
    "source": SOURCE.name, "unit": "m", "version": 1,
    "matrix": [
        [1.0, 0.0, 0.0, 0.0], [0.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0],
    ],
}
POINTS = [(0, 0, 3), (9, 0, 3.2), (8, -3, 5.6), (0, -2, 4.7), (8, -7, 3.5), (1, -7, 3.1)]
FACES = [(1, 4, 2), (2, 4, 3), (4, 6, 3), (3, 6, 5)]


def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def fallback():
    # Nur für die erste Probe ohne Rust-Export. Eine vorhandene Quelle nie überschreiben.
    lines = [
        "# KIONOV-OBJ-1 " + json.dumps(META, separators=(",", ":")),
        "# Local XYZ, right-handed, Z up. Keep Y forward and Z up in Blender.",
        "o KIONOV_reference",
        *[f"v {x} {y} {z}" for x, y, z in POINTS],
        *[f"f {a} {b} {c}" for a, b, c in FACES],
    ]
    with SOURCE.open("x", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")


def read_mesh(path):
    vertices, faces, header = [], [], None
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        if line.startswith("# KIONOV-OBJ-1 "):
            require(header is None, "Doppelte OBJ-Kopfzeile")
            header = json.loads(line[len("# KIONOV-OBJ-1 "):])
        data = line.strip().split()
        if not data or data[0].startswith("#"):
            continue
        require(data[0] in ("v", "f", "o", "s", "g", "vn", "vt"), "Unerwartete OBJ-Anweisung")
        if data[0] == "v":
            require(len(data) == 4, "Drei Koordinaten pro Punkt nötig")
            vertices.append(tuple(map(float, data[1:])))
        elif data[0] == "f":
            faces.append(tuple(int(t.split("/")[0]) for t in data[1:]))
    return vertices, faces, header


def oriented(faces):
    # Zyklische Verschiebung der Indizes ist erlaubt. Die Richtung muss erhalten bleiben.
    return sorted(min(f[i:] + f[:i] for i in range(len(f))) for f in faces)


def verify(label, vertices, faces, expected):
    require(len(vertices) == 6 and len(faces) == 4, f"{label} falsche Netzgröße")
    require(oriented(faces) == oriented(FACES), f"{label} Dreiecksrichtung oder Indexbezug verändert")
    for number, (a, b) in enumerate(zip(vertices, expected), start=1):
        require(math.dist(a, b) <= TOLERANCE, f"{label} Punkt {number} weicht ab, {a} statt {b}")


def project(v):
    x, y, z = v
    return (x, -y, z)


def orientation(points):
    a, b, c = map(project, points[:3])
    return (b[0]-a[0])*(c[1]-a[1]) - (b[1]-a[1])*(c[0]-a[0])


def main():
    require(bpy.app.background, "Nur im Hintergrund ausführen")
    require(not getattr(bpy.app, "online_access", False), "Blender im Offlinemodus starten")
    require(not bpy.data.filepath, "Kein bestehendes Projekt öffnen")
    for path in (SOURCE, RESULT, LOG):
        require(not path.is_symlink() and path.resolve().parent == ROOT, "Verknüpfungen sind nicht zulässig")
    created = not SOURCE.exists()
    if created:
        fallback()
    before, faces, meta = read_mesh(SOURCE)
    require(meta == META, "Die Eingabe muss die ursprüngliche Matrix, Einheit und Version enthalten")
    verify("Eingabe", before, faces, POINTS)

    factory_objects = set(bpy.context.scene.objects)
    for default in factory_objects:
        default.select_set(False)
    axes = dict(forward_axis="Y", up_axis="Z", global_scale=1.0)
    status = bpy.ops.wm.obj_import(
        filepath=str(SOURCE), use_split_objects=False, use_split_groups=False, **axes
    )
    require(status == {"FINISHED"}, "Blender-Import fehlgeschlagen")
    objects = [v for v in bpy.context.scene.objects if v not in factory_objects]
    require(len(objects) == 1 and objects[0].type == "MESH", "Genau ein Dachnetz erwartet")
    obj = objects[0]
    mesh = obj.data
    verify("Blender-Import",
           [tuple(obj.matrix_world @ v.co) for v in mesh.vertices],
           [tuple(i + 1 for i in f.vertices) for f in mesh.polygons], POINTS)
    mesh.vertices[5].co.z += SHIFT
    mesh.update()
    bpy.context.view_layer.update()
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    target = POINTS.copy()
    target[5] = (1, -7, 3.225)
    verify("Blender-Änderung",
           [tuple(obj.matrix_world @ v.co) for v in mesh.vertices],
           [tuple(i + 1 for i in f.vertices) for f in mesh.polygons], target)
    status = bpy.ops.wm.obj_export(
        filepath=str(RESULT), check_existing=False, export_selected_objects=True,
        export_uv=False, export_normals=False, export_materials=False, **axes
    )
    require(status == {"FINISHED"}, "Blender-Export fehlgeschlagen")
    after, output_faces, received_meta = read_mesh(RESULT)
    verify("OBJ-Rückgabe", after, output_faces, target)
    require(orientation(before) == orientation(after) == 27.0, "Kontrolldreieck falsch orientiert")
    edges = Counter(tuple(sorted((f[i], f[(i+1) % 3]))) for f in output_faces for i in range(3))
    boundary = sum(n == 1 for n in edges.values())
    require(boundary == 6, "Offener Rand nicht erhalten")
    report = {
        "test": "GEO-02",
        "blender": bpy.app.version_string,
        "offline": not bpy.app.online_access,
        "input": SOURCE.name,
        "input_created_by_this_run": created,
        "input_sha256": hashlib.sha256(SOURCE.read_bytes()).hexdigest(),
        "output": RESULT.name,
        "output_sha256": hashlib.sha256(RESULT.read_bytes()).hexdigest(),
        "metadata_in_output": received_meta is not None,
        "source_metadata": meta,
        "settings": axes,
        "tolerance_m": TOLERANCE,
        "points": len(after),
        "triangles": len(output_faces),
        "open_edges": boundary,
        "control_points_project_m": [project(p) for p in after[:3]],
        "control_max_error_m": max(math.dist(a,b) for a,b in zip(before[:3],after[:3])),
        "control_xy_signed_double_area_m2": orientation(after),
        "edited_vertex_one_based": 6,
        "point_6_before_project_m": project(before[5]),
        "point_6_after_project_m": project(after[5]),
        "delta_z_m": after[5][2]-before[5][2],
        "oriented_faces_preserved": True,
    }
    LOG.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"GEO-02 OK | Blender {bpy.app.version_string} | 6 Punkte | 4 Dreiecke | P6 +125 mm")


if __name__ == "__main__":
    main()
