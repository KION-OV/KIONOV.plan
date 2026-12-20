"""Externe Gegenrechnung. Ausschließlich erzeugte Prüfdaten aus Test/AUF-09.
Die Bibliotheken dienen nur dieser Prüfung. Die Anwendung lädt sie nicht.
"""
import csv
import hashlib
import json
import re
import sqlite3
import sys
from pathlib import Path
from importlib.metadata import version

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[1] / "target" / "scan-qa"))
import laspy
import numpy as np
from scipy.spatial import cKDTree
import pye57

name = sys.argv[1] if len(sys.argv) > 1 else "0.9.7"
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*", name)
folder = here / name
source = folder / "Originale"
plan = folder / "Aufmass.kplan"
read = lambda file: json.loads((folder / file).read_text(encoding="utf-8"))
digest = lambda file: hashlib.sha256(file.read_bytes()).hexdigest()
summary = read("Probe.json")
stored = read("Stationen.json")
assert digest(plan) == summary["projekt_sha256"]
assert digest(folder / "Stationen.json") == summary["stationen_sha256"]
with sqlite3.connect(plan.as_uri() + "?mode=ro", uri=True) as db:
    assert db.execute("pragma integrity_check").fetchone()[0] == "ok"
    doc = json.loads(db.execute("select body from project where id=1").fetchone()[0])
    assert db.execute("select count(*) from objects").fetchone()[0] == 116
    assert db.execute("select max(number) from revisions").fetchone()[0] == 2
book = doc["book"]
assert book["scans"] == [stored]
assert sorted(book["media"][0]["hashes"].values()) == sorted(summary["originale"])
for sha in summary["originale"]:
    file = Path(str(plan) + ".Daten") / (sha + ".bin")
    assert file.exists() and digest(file) == sha

def e57(path):
    reader = pye57.E57(str(path))
    assert reader.scan_count == 1
    data = reader.read_scan_raw(0)
    return np.column_stack([data["cartesian" + k] for k in "XYZ"])

def ply(path):
    raw = path.read_bytes()
    h, b = raw.split(b"end_header\n", 1)
    assert b"binary_little_endian" in h
    rows = np.frombuffer(b, dtype=[("z","<f8"),("r","u1"),("x","<f8"),("g","u1"),("y","<f8"),("b","u1")])
    assert all((rows[k] == c).all() for k,c in zip("rgb", [52,144,172]))
    return np.column_stack([rows[k] for k in "xyz"])

a = np.loadtxt(source / "Erdgeschoss.xyz")
assert len(a) > 25000
formats = {}
for doc in summary["formate"]:
    p = source / doc["datei"]
    assert doc["beleg"]["hash"] == digest(p)
    if p.suffix in [".las",".laz"]:
        raw = laspy.read(p)
        assert bool(raw.header.are_points_compressed) == (p.suffix == ".laz")
        cloud = raw.xyz
    elif p.suffix == ".e57":
        cloud = e57(p)
    elif p.suffix == ".ply":
        cloud = ply(p)
    else:
        cloud = a
    assert cloud.shape == a.shape
    info = doc["beleg"]["info"]
    assert info["points"] == len(a)
    for check, key in [(cloud.min(axis=0),"min"),(cloud.max(axis=0),"max")]:
        np.testing.assert_allclose(check, info[key], rtol=0, atol=1e-8)
    delta = np.linalg.norm(cloud-a,axis=1)
    assert delta.max() < 1e-7
    formats[p.suffix] = float(delta.max())
assert len(formats) == 5

b = e57(source / "Eingang.e57")
assert digest(source / "Eingang.e57") == stored["pair"]["source"]["hash"]
assert digest(source / "Erdgeschoss.laz") == stored["reference"]["hash"]
report = stored["pair"]["fit"]
assert report["target"] == len(a) and report["source"] == len(b)
anchor = [m for m in report["marks"] if m["role"]=="Anchor"]
check = [m for m in report["marks"] if m["role"]=="Check"]
assert len(anchor)==5 and len(check)==3
tree=cKDTree(a)
def solve(x,y,w):
    w=w.reshape(-1,1)
    x0=(x*w).sum(axis=0)/w.sum()
    y0=(y*w).sum(axis=0)/w.sum()
    u,s,vt=np.linalg.svd(((x-x0)*w).T@(y-y0))
    assert s[1] > 1e-4
    r=vt.T@np.diag([1.,1.,np.sign(np.linalg.det(vt.T@u.T))])@u.T
    return r,y0-r@x0
r,t=solve(np.array([m["source"] for m in anchor]),np.array([m["target"] for m in anchor]),np.ones(len(anchor)))
residuals=[]
for j,step in enumerate(report["sweeps"]):
    np.testing.assert_allclose(r,step["pose"]["rotation"],rtol=0,atol=2e-8)
    np.testing.assert_allclose(t,step["pose"]["offset"],rtol=0,atol=2e-8)
    assert abs(np.linalg.det(r)-1)<1e-8
    q=b@r.T+t
    dist,ix=tree.query(q,distance_upper_bound=0.1)
    valid=np.isfinite(dist)
    order=np.where(valid)[0][np.argsort(dist[valid],kind="stable")]
    _,unique=np.unique(ix[order],return_index=True)
    order=order[np.sort(unique)]
    assert len(order)==step["matched"]
    n=len(order)*4//5
    assert n==step["kept"]
    use=order[:n]
    rms=np.sqrt(np.mean(dist[use]**2))
    assert abs(rms*1000-step["rms_mm"])<2e-6
    p95=np.percentile(dist[order],95,method="inverted_cdf")
    assert abs(p95*1000-step["p95_mm"])<2e-6
    residuals.append(float(1000*rms))
    if j+1<len(report["sweeps"]):
        knee=np.clip(rms*1.5,0.001,0.03)
        r,t=solve(b[use],a[ix[use]],knee/np.maximum(knee,dist[use]))
assert len(residuals)>1 and residuals[-1]<residuals[0]
known=np.array([[0.8,-0.6,0.],[0.6,0.8,0.],[0.,0.,1.]])
np.testing.assert_allclose(r,known,rtol=0,atol=0.0002)
np.testing.assert_allclose(t,[2.4,-1.8,0.65],rtol=0,atol=0.0005)
controls={m["id"]: float(1000*np.linalg.norm(r@np.array(m["source"])+t-np.array(m["target"]))) for m in check}
assert max(controls.values())<1
def differences(file):
    with open(folder/file,encoding="utf-8",newline="") as f:
        return {v["Name"]:float(v["Abstand_mm"]) for v in csv.DictReader(f,delimiter=";")}
good=differences("Abweichungen.csv")
bad=differences("Nachmessung.csv")
assert len(good)==len(bad)==8
for k,v in controls.items():
    assert abs(v-good[k])<2e-6
assert 26 < bad["K2"] < 28 and [k for k in bad if bad[k]!=good[k]]==["K2"]
np.testing.assert_allclose(summary["naht_m"],[4.2,6.,-0.68],rtol=0,atol=0.001)
result={"werkzeuge": {x:version(x) for x in ["numpy","scipy","laspy","pye57","lazrs"]},
        "eingang":len(b),"erdgeschoss":len(a),"formate_max_m":formats,"rms_mm":residuals,
        "kontrollen_mm":controls,"abweichung_K2_mm":bad["K2"],"referenzen":summary["originale"]}
(folder/"Gegenprobe.json").write_text(json.dumps(result,indent=2)+"\n", encoding="utf-8")
print(json.dumps(result))
