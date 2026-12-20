"""Nur für im lokalen Test selbst erzeugte Blender-Szenen.

In Blender ohne Benutzerprofil und ohne ausführbare Dateiinhalte starten.
Das Gebäude wird vom eingelesenen Netz aus neu geprüft.
"""
from pathlib import Path
import math
import sys
import hashlib
import json
import struct
import bpy
import numpy as np
from bpy_extras.object_utils import world_to_camera_view

root = Path(bpy.data.filepath).resolve().parent.parent
assert root.parent.name == "REN-02" and Path(bpy.data.filepath).name == "Szene.blend"
name = sys.argv[-1]
assert name in ("Renderbild-001", "Renderbild-002", "Renderbild-003", "Renderbild-004", "Renderbild-005")
data = json.loads((root / name / "Ansicht.kbild").read_text(encoding="utf-8"))
if root.name.startswith("Optik-"):
    # Die orthogonale Studie speichert die Szene mit 640 × 384 und 12 Samples.
    assert name == "Renderbild-005" and data["recipe"]["ratio"] == [5,3]
    data["pixels"] = [640,384]
    data["cycles"]["samples"] = 12
scene = bpy.context.scene
assert scene.render.engine == "CYCLES" and scene.cycles.seed == 31415
park = data["recipe"]["paint"]["site"] == "park"
sky = bpy.data.images.get("Voralpen · fiktive Kulisse")
assert park == bool(sky)
if sky:
    assert sky.packed_file and list(sky.size) == [8192,704]
    assert sky.channels == 4 and sky.packed_file.size>1000
    assert any(node.type=="TEX_IMAGE" and node.image==sky for node in scene.world.node_tree.nodes)

cam = scene.camera
assert scene.cycles.use_denoising == data["cycles"]["denoised"]
assert scene.cycles.samples == data["cycles"]["samples"]
if scene.cycles.use_denoising:
    assert scene.cycles.denoiser == "OPENIMAGEDENOISE"
    assert scene.cycles.denoising_input_passes == "RGB_ALBEDO_NORMAL"
assert [scene.render.resolution_x, scene.render.resolution_y] == data["pixels"]
assert scene.render.resolution_percentage == 100
obj = scene.objects["Gebäude"]
mesh = obj.data
assert not obj.modifiers
assert len(mesh.polygons) == data["faces"]
assert len(mesh.vertices) == 3 * data["faces"]
assert np.allclose(obj.matrix_world, np.eye(4))
roles = [0 for _ in data["roles"]]
ids = mesh.attributes["kionov_objekt"].data
digest = hashlib.sha256(b"KIONOV.Geometry.v1\0")
for i, face in enumerate(mesh.polygons):
    assert len(face.vertices) == 3
    assert list(face.vertices) == [3*i+j for j in range(3)]
    role = face.material_index
    roles[role] += 1
    digest.update(struct.pack("<II", int(ids[i].value) & 0xFFFFFFFF, role))
    for j in face.vertices:
        digest.update(struct.pack("<3f", *mesh.vertices[j].co))
digest = digest.hexdigest()
assert roles == data["roles"]
assert digest == scene["KIONOV_geometry_sha256"] == data["geometry_sha256"], (digest, data["geometry_sha256"])
lights=[o for o in scene.objects if o.type=="LIGHT" and o.data.type=="AREA"]
assert len(lights)==scene.get("KIONOV_lighting_studies",0)
for o in lights:
    assert o.get("KIONOV_visual_only") and 0<o.data.energy<=70 and o.data.shape=="DISK"
if "lighting" in root.name.lower() or "Innenlicht" in root.name:
    assert lights
extra = [o for o in scene.objects if o.type == "MESH" and o != obj]
assert all(o.get("KIONOV_visual_only") for o in extra)
f = data["frame"]
w, h = data["pixels"]
coords = np.empty(len(mesh.vertices)*3, dtype=np.float32)
mesh.vertices.foreach_get("co", coords)
coords = coords.reshape((-1, 3)).astype(np.float64)
local = coords - np.array(f["eye"])
depth = local @ f["forward"]
positioned="foot" in data["recipe"]["camera"]
if positioned:
    assert depth.min()<0 and depth.max()>0
    assert np.allclose(cam.location,f["eye"],atol=1.e-6)
    # Sehstrahlen am oder hinter dem Augpunkt haben kein Bild.
    selected=(depth>.05)&(np.abs(local@f["right"]) < 1.5*depth*f["width"])&(np.abs(local@f["up"]) < 1.5*depth*f["width"])
    assert selected.sum()>500
    indexes=np.flatnonzero(selected)
    coords=coords[indexes]
    local=local[indexes]
    depth=depth[indexes]
else:
    assert depth.min()>0
    indexes=np.arange(len(depth))
den = f["width"] if f["orthographic"] else depth * f["width"]
x = (0.5 + (local @ f["right"]) / den - f["shift"][0]) * w
y = 0.5*h - ((local @ f["up"]) / den - f["shift"][1])*w
model_cam = np.array(cam.matrix_world.inverted(), dtype=np.float64)
projection = np.array(cam.calc_matrix_camera(bpy.context.evaluated_depsgraph_get(), x=w, y=h), dtype=np.float64)
clip = np.column_stack((coords, np.ones(len(coords)))) @ (projection @ model_cam).T
actual = (clip[:, :2]/clip[:, 3:4] * (0.5, -0.5)+0.5) * (w, h)
error = np.sqrt((actual[:,0]-x)**2+(actual[:,1]-y)**2)
assert np.isfinite(error).all() and error.max() < 0.1, error.max()
for i in np.linspace(0, len(coords)-1, 31).astype(int):
    p = world_to_camera_view(scene, cam, mesh.vertices[int(indexes[i])].co)
    assert math.hypot(p.x*w-x[i], (1-p.y)*h-y[i]) < 0.1
well_test = None
if len(mesh.polygons)==12562 and math.isclose(data["recipe"]["grade"],-.18,abs_tol=1.e-6):
    # Die Testszene hat eine rechteckige Deckenaussparung über dem Keller.
    # Anhand der mitgelieferten Dreiecke beobachten, ob die Kulisse sie quert.
    from mathutils.bvhtree import BVHTree
    floor = scene.objects.get("Umgebung · nur Darstellung")
    if floor is not None and len(floor.data.polygons)>1:
        nodes = BVHTree.FromObject(floor,bpy.context.evaluated_depsgraph_get())
        def hits(x,y):
            return nodes.ray_cast((x,y,1.),(0.,0.,-1.),3.)[0] is not None
        holes = [(x,y) for x in (8.21,8.52,9.0,9.31) for y in (-6.82,-4.75,-3.61)]
        bed = [(8.19,-4.65),(9.33,-4.65),(9.,-6.84),(9.,-3.59),(1.,1.),(-5.,-12.)]
        assert all(not hits(*q) for q in holes)
        assert all(hits(*q) for q in bed)
        well_test=dict(open=len(holes),closed=len(bed))
    if "-Standort-" in root.name or "-Galerie-" in root.name:
        assert well_test is not None

report = dict(well=well_test, version=bpy.app.version_string, points=len(mesh.vertices), projected=len(coords), positioned=positioned, triangles=data["faces"],
              geometry_sha256=digest, roles=roles, max_px=float(error.max()),
              p95_px=float(np.percentile(error, 95)), neural=scene.cycles.use_denoising,
              panorama=park, lamps=len(lights), samples=scene.cycles.samples, resolution=[w,h], extras=[o.name for o in extra])
(root / "Blenderkontrolle.json").write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
print("KIONOV", report)
