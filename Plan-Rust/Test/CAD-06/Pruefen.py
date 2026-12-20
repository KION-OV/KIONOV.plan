"""Unabhängige Kontrolle der gemessenen Lage am SQLite-Projekt und den Kurvendateien."""
import cmath
import json
import math
import os
from pathlib import Path
import re
import sqlite3
import sys
import xml.etree.ElementTree as ET

base = Path(__file__).resolve().parent
key = sys.argv[1] if len(sys.argv)>1 else (base/"Letzter-Lage.txt").read_text().strip()
assert re.fullmatch(r"0\.[\d.]+-Lage-\d+",key)
folder = base/key
tools = base.parent.parent/"target"
sys.path[:0] = [str(tools/f) for f in ("dxf-probe","scan-qa")]
os.environ["EZDXF_DISABLE_C_EXT"]="1"
import ezdxf

data=json.loads((folder/"Messung.json").read_bytes())
q=data["massauftrag"]
def xy(v):
    return complex(v["x"],v["y"])
def near(a,b,tol=1e-10):
    assert abs(a-b)<tol,(a,b,abs(a-b))
a=.2+3.8j
direction=cmath.exp(1j*math.radians(17.5))
corners=[a+direction*d for d in [0,4.25,4.25+2.8j,2.8j,0]]
z=1.12
assert q["source"]["model"] is None
pose=q["source"]["recipe"]["placement"]
near(pose["radians"],math.radians(17.5))
near(pose["z"],z)
near(data["vorgabe"]["base"],z)
for drawing in [q,data["manuell"]]:
    near(drawing["z"],z)
    assert drawing["floor"]==q["floor"]
    path=drawing["shape"]["outside"]
    pts=[xy(path["start"])]+[xy(edge["end"]) for edge in path["edges"]]
    assert len(pts)==5
    for target,actual in zip(corners,pts):
        near(actual,target)
    lengths=[abs(b-a)for a,b in zip(pts,pts[1:])]
    near(sum(lengths),14.10)
    area=.5*sum((a.conjugate()*b).imag for a,b in zip(pts,pts[1:]))
    near(area,11.9)
    near(math.degrees(cmath.phase(pts[1]-pts[0])),17.5)
with sqlite3.connect((folder/"Anbau.kplan").as_uri()+"?mode=ro",uri=True)as db:
    assert db.execute("pragma integrity_check").fetchone()==("ok",)
    book=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    assert book["sketches"]=={data["id"]:q}
    chain=list(db.execute("select content,parent,digest from revisions order by number"))
    assert len(chain)==3
    assert chain[0][0]==chain[2][0]!=chain[1][0]
    assert all(x[2]==y[1] for x,y in zip(chain,chain[1:]))
    rev=list(db.execute("select number,written,removed from revisions order by number"))
    assert rev==[(1,116,0),(2,0,0),(3,0,0)]
doc=ezdxf.readfile(folder/"Anbau.dxf")
audit=doc.audit()
assert not audit.errors and not audit.fixes
entities=list(doc.modelspace())
assert doc.units==6 and len(entities)==4
for e,p,r in zip(entities,corners,corners[1:]):
    assert e.dxftype()=="LINE" and e.dxf.layer=="KIONOV_PROFILE"
    for point,goal in [(e.dxf.start,p),(e.dxf.end,r)]:
        near(complex(point.x,-point.y),goal)
        near(point.z,z)
group=ET.parse(folder/"Anbau.svg").find(".//{*}g[@class='KIONOV_PROFILE']")
near(float(group.get("data-uk-m")),z)
ops=group.find("{*}path").get("d").split()
assert ops.count("M")==1 and ops.count("L")==4 and ops[-1]=="Z"
for i,c in enumerate(corners):
    near(complex(float(ops[i*3+1]),float(ops[i*3+2])),c)
labels=[x["fang"].split()[0] for x in data["faelle"]]
assert labels==["Mittelpunkt","Endpunkt","Halbpunkt","Lotfuß","Kreuzung","Endpunkt"],labels
for f in data["faelle"]:
    near(xy(f["gesucht"]),xy(f["quelle"]))
report=[]
for sample,size in zip(data["modelle"],[107904,500000]):
    assert sample["objekte"]==size
    seq=sample["us"]
    assert len(seq)==1024==sample["anzahl"] and seq==sorted(seq)
    assert sample["besucht_max"]<=sample["geschoss"] and sample["besucht_max"]>0
    for k,target,hit,text,visits in sample["punkte"]:
        near(xy(target),xy(hit))
        assert visits>=1 and "Raster" not in text
    report.append(dict(objekte=size,geschoss=sample["geschoss"],index_ms=sample["aufbau_ms"],
                       betrachtet_max=sample["besucht_max"],treffer=len(seq),begrenzt=sample["begrenzt"],
                       median_us=seq[511],p95_us=seq[math.ceil(.95*len(seq))-1],max_us=max(seq)))
assert len(report)==2
result=dict(flaeche=area,umfang=sum(lengths),seite=lengths[0],uk=z,
            winkel_grad=17.5,revisionen=rev,fang=labels,dxf=ezdxf.__version__,messungen=report)
print(json.dumps(result,ensure_ascii=False))
(folder/"Gegenprobe.json").write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding="utf-8")
