"""Unabhängige Maßkontrolle direkt an der Projektdatei und den 2D- und 3D-Ausgaben."""
import csv
import json
import math
import os
from pathlib import Path
import re
import sqlite3
import sys
import xml.etree.ElementTree as ET

base = Path(__file__).resolve().parent
tools = base.parents[1] / "target"
sys.path[:0] = [str(tools / x) for x in ("ifc-referenz", "ifc-regeln", "dxf-probe", "scan-qa")]
os.environ["EZDXF_DISABLE_C_EXT"] = "1"
import numpy as np
from collections import Counter

import ifcopenshell as ifc
import ifcopenshell.geom as geom
import ifcopenshell.util.element as element
import ifcopenshell.util.shape as shape
import ifcopenshell.validate as schema



def close(x,y,tol=2e-6):
    assert abs(x-y)<=tol,(x,y,abs(x-y),tol)


def analytic(width,ratio):
    # Separater Ansatz über 2 Rechtecke und die Stammfunktion
    # der absoluten Entfernung zur Firstlinie.
    slope=math.tan(math.radians(27))
    ridge=12.3-ratio*12.6
    half=width/2
    rise=max(12.3-ridge,ridge+.3)*slope
    above=lambda x:rise-slope*abs(x-ridge)
    def primitive(x):
        return rise*x - .5*slope*(x-ridge)*abs(x-ridge)
    def top(d):
        return ((8+2*d)*(primitive(8+d)-primitive(-d))+
                (6+2*d)*(primitive(12+d)-primitive(8+d)))
    def area(d):
        return (12+2*d)*(8+2*d)-8
    vol=top(half)-top(-half) + .20*(area(half)-area(0))
    facade=(2*(primitive(12+half)-primitive(-half))+
            above(-half)*(8+2*half)+2*above(8+half)+above(12+half)*(6+2*half)
            +.20*(40+8*half))
    return vol,facade,area(half)-area(-half),above


def model(folder,label):
    m=ifc.open(str(folder/(label+".ifc")))
    assert m.schema=="IFC4"
    report=schema.json_logger()
    schema.validate(m,report,express_rules=True)
    assert not report.statements,[str(s)[:450] for s in report.statements[:4]]
    return m


def one(folder,s,w,r):
    m=model(folder,s["label"])
    wall,=[q for q in m.by_type("IfcWall") if q.Name=="Giebel und Dachrand"]
    assert element.get_container(wall).is_a("IfcBuildingStorey")
    props=element.get_psets(wall,should_inherit=False)["KIONOV"]
    v,a,cap,z=analytic(w,r)
    close(s["thickness"],w);close(s["ridge"],r)
    close(s["volume_m3"],v);close(s["area_m2"],a);close(s["cap_m2"],cap)
    close(s["low"],6.08);close(s["high"],6.28)
    close(props["Volume"],v);close(props["OutsideArea"],a)
    close(props["Thickness"],w);assert props["RoofBody"]==s["id"]
    tri,=wall.Representation.Representations[0].Items
    indices=np.array(tri.CoordIndex,dtype=int)-1
    assert len(indices)==s["faces"]
    verts=np.array(tri.Coordinates.CoordList,dtype=float)
    all_edges=Counter((k[i-1],k[i]) for k in indices for i in range(3))
    assert all(n==1 and all_edges[t,u]==1 and t!=u for (u,t),n in all_edges.items())
    # Die geschlossene Wand ist topologisch ein Torus.
    assert len(verts)-len(all_edges)//2+len(indices)==0
    cfg=geom.settings()
    cfg.set(cfg.USE_WORLD_COORDS,True)
    geom_wall=geom.create_shape(cfg,wall)
    geom_volume=shape.get_volume(geom_wall.geometry)
    close(geom_volume,v,3e-5)
    world=shape.get_vertices(geom_wall.geometry)
    close(world[:,0].min(),-w/2);close(world[:,0].max(),12+w/2)
    close(world[:,1].min(),-8-w/2);close(world[:,1].max(),w/2)
    close(world[:,2].min(),6.08)
    for x,y,h in world:
        assert min(abs(h-k) for k in (6.08,6.28,6.28+z(x)))<3e-6,(x,y,h)
    # Eigener Vorzeichen- und Volumennachweis an den exportierten Dreiecken.
    corner=verts[indices]
    normal=np.cross(corner[:,1]-corner[:,0],corner[:,2]-corner[:,0])
    tetra=np.sum(normal*corner[:,0])/6
    close(tetra,v,3e-5)
    assert np.min(np.linalg.norm(normal,axis=1))>1.e-7
    segments=sorted(s["spans"])
    assert len(segments)==4
    for j,(lo,hi,x,y,base) in enumerate(segments):
        close(hi-lo,w/2)
        close(base,6.08 if j in (0,3) else 6.28)
        close(x,6.28+z(6));close(x,y)
    with (folder/(s["label"]+".csv")).open(encoding="utf-8-sig",newline="") as stream:
        row,=[r for r in csv.reader(stream,delimiter=";") if any("Giebel und Dachrand" in x for x in r)]
    def val(i):
        return float(row[i].replace(",","."))
    close(val(3),1000*w);close(val(6),v/w,.0051);close(val(7),v,.0051)
    return dict(guid=wall.GlobalId,ifc_volume=geom_volume,volume=v,facade=a,
                cap=cap,nfaces=len(indices),nvertices=len(verts),twin_edges=len(all_edges)//2,section=segments)


def run(directory):
    p=json.loads((directory/"Schritte.json").read_text(encoding="utf-8"))
    assert p["revision"]==6 and len(p["blocked"])==2 and len(p["snapshots"])==2
    a,b=p["snapshots"]
    assert a["id"]==b["id"]
    original=model(directory,"Offen")
    assert not any(w.Name=="Giebel und Dachrand" for w in original.by_type("IfcWall"))
    assert '"gable":' not in (directory/"Offen.json").read_text(encoding="utf-8")
    first=one(directory,a,.36,.5)
    second=one(directory,b,.4,.36)
    assert first["guid"]==second["guid"] and second["volume"]>first["volume"]
    for file in ("Wohnhaus.kplan","Gartenhaus.kplan"):
        with sqlite3.connect((directory/file).as_uri()+"?mode=ro",uri=True) as db:
            assert db.execute("pragma integrity_check").fetchall()==[("ok",)]
    out=dict(engine="IfcOpenShell "+ifc.version,first=first,second=second)
    (directory/"Kontrolle.json").write_text(json.dumps(out,indent=2),encoding="utf-8")
    print(first["guid"],[(s["volume"],s["facade"],s["nfaces"]) for s in (first,second)])
if __name__=="__main__":
    run(base/sys.argv[1])
