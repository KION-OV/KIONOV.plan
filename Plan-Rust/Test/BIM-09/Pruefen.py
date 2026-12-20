"""Gründung am synthetischen Wohnhaus im IFC, Plänen und Mengen separat nachmessen."""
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
os.environ['OPENBLAS_NUM_THREADS']='1'
import numpy as np

import ifcopenshell as ifc
import ifcopenshell.geom as geom
import ifcopenshell.util.element as element
import ifcopenshell.util.shape as shape
import ifcopenshell.validate as schema

import hashlib

def read(path):
    return json.loads(path.read_bytes())

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


import itertools
from collections import Counter


def near(u,v,tol=1.1e-6):
    np.testing.assert_allclose(u,v,atol=tol,rtol=0)

def points(a,b,tol=2e-6):
    a,b=map(lambda p:np.asarray(p).reshape(-1,3),(a,b))
    dist=np.linalg.norm(a[:,None,:]-b[None,:,:],axis=2)
    err=max(dist.min(axis=0).max(),dist.min(axis=1).max())
    assert err<tol,(err,a,b)
    return float(err)

def closed(tri,expected):
    a=np.asarray(tri)
    edges=Counter((tuple(p),tuple(q)) for row in a for p,q in zip(row,np.roll(row,1,axis=0)))
    assert all(n==1 and edges[q,p]==1 for (p,q),n in edges.items())
    v=(np.cross(a[:,0],a[:,1])*a[:,2]).sum()/6
    near(abs(v),expected)
    return float(v)

c,s=math.cos(math.radians(18)),math.sin(math.radians(18))

def reference(kg,m):
    r=[]
    for i,(name,base,span,strip,wide,z,x,y) in enumerate([
        ("SF 01 · Keller",(0,8),8,[(0,.50)],.8,kg,(0,-1),(-1,0)),
        ("SF 02 · Anbau",(16,2),6,[(0,.50),(2.4,m),(4.2,.45)],.70,-.24,(0,1),(1,0)),
        ("EF 01 · Anbau",(14-.70*c,4.2-.70*s),1.40,[(0,.60)],1.2,-.24,(c,s),(s,-c))
    ]):
        xy=lambda l,t:np.asarray(base)+np.asarray(x)*l+np.asarray(y)*t
        seg=list(zip(strip,[v for v,_ in strip[1:]]+[span]))
        rows=[[lo,hi,wide,h,z,z-h,(hi-lo)*wide,(hi-lo)*wide*h,*xy(lo,0),*xy(hi,0)] for (lo,h),hi in seg]
        outline=[(0,z),(span,z)]+[(j,z-h) for (a,h),b in seg for j in (a,b)]
        corners=[[*xy(u,t),v] for u,v in outline for t in (-wide*.5,wide*.5)]
        r.append(dict(name=name,rows=rows,corners=corners,vol=sum(v[7] for v in rows),
                      top=z,low=min(p[2] for p in corners)))
    return r

def sections(case,kg,m):
    d=.70/c
    spec=[
        ([-1,4.2,17,4.2],[[1,13,kg,kg+.22],[13,17,-.24,0]],[(0,.6,1.4,kg,kg-.5),(1,16.65,17.35,-.24,-.74),(2,15-d,15+d,-.24,-.84)]),
        ([16,1,16,9],[[1,7,-.24,0]],[(1,1,3.4,-.24,-.74),(1,3.4,5.2,-.24,-.24-m),(1,5.2,7,-.24,-.69)]),
        ([13,4.2,15,4.2],[[0,2,-.24,0]],[(2,1-d,1+d,-.24,-.84)]),
        ([15,4.4,17,4.4],[[0,1,-.24,0]],[(1,.65,1.35,-.24,-.24-m)])
    ]
    for item,(axis,slabs,parts) in zip(case["sections"],spec,strict=True):
        near([p[k] for p in item["axis"] for k in ("x","y")],axis)
        near(item["slabs"],slabs)
        near(sorted([[v["n"],*v["x"],v["top"],v["bottom"]] for v in item["parts"]]),sorted(parts))
    return len(spec)

def ifc_test(f,case,kg,objects):
    model=ifc.open(f)
    report=schema.json_logger()
    schema.validate(model,report,express_rules=True)
    assert model.schema=="IFC4" and not report.statements,report.statements[:3]
    settings=geom.settings()
    settings.set(settings.USE_WORLD_COORDS,True)
    base_slabs=[e for e in model.by_type("IfcSlab") if e.PredefinedType=="BASESLAB"]
    feet={e.Name:e for e in model.by_type("IfcFooting")}
    assert len(base_slabs)==2 and len(feet)==len(model.by_type("IfcFooting"))==3
    summary=[]
    for slab in base_slabs:
        item=geom.create_shape(settings,slab)
        verts=shape.get_vertices(item.geometry)
        h=element.get_container(slab).Name
        assert h in ("EG","1. UG")
        ze=kg if h=="1. UG" else -.24
        near([verts[:,2].min(),verts[:,2].max(),shape.get_volume(item.geometry)],[kg,kg+.22,19.36] if h=="1. UG" else [-.24,0,5.76])
        summary.append(dict(name=slab.Name,guid=slab.GlobalId,lower=ze,concrete=float(shape.get_volume(item.geometry))))
    assert {v["name"] for v in summary}=={"Tragplatte","Bodenplatte Anbau"}
    for i,(u,v) in enumerate(zip(case["items"],objects,strict=True)):
        e=feet[v["name"]]
        assert e.Tag==u["id"] and e.PredefinedType==("PAD_FOOTING" if i==2 else "STRIP_FOOTING")
        assert element.get_container(e).Name==("EG" if i else "1. UG")
        body=geom.create_shape(settings,e)
        vert=shape.get_vertices(body.geometry)
        mv=shape.get_volume(body.geometry)
        near([u["volume"],u["bottom"],u["top"],mv],[v["vol"],v["low"],v["top"],v["vol"]])
        a=points(u["mesh"],v["corners"])
        b=points(vert*np.asarray([1,-1,1]),v["corners"])
        vv=closed(u["mesh"],v["vol"])
        iv=closed(vert[shape.get_faces(body.geometry)],v["vol"])
        summary.append(dict(name=e.Name,guid=e.GlobalId,tag=e.Tag,lower=v["low"],concrete=float(mv),ifc_error_mm=b*1000,
                            model_error_mm=a*1000,signed_model=vv,signed_ifc=iv))
    return summary
def pdf_geometry(path):
    stream=path.read_text("ascii")
    media=re.findall(r"/MediaBox \[0 0 (\S+) (\S+)\]",stream)
    near(np.asarray(media,dtype=float)*25.4/72.,[[594.,420.]],1.e-5)
    scale=re.search(r"stream\nq\n(\S+) 0 0 (\S+) 0 0 cm",stream)
    near([float(x) for x in scale.groups()],[72/25.4,72/25.4],1e-8)
    text=[re.sub(rb"\\([0-7]{3})",lambda m:bytes([int(m[1],8)]),row).decode("cp1252") for row in re.findall(rb"Tm \((.*)\) Tj ET",stream.encode("ascii"))]
    fills=[];path=[]
    for line in stream.splitlines():
        if line.endswith(" m"):path=[]
        if line.endswith((" l"," m")):path.append(list(map(float,line.split()[:2])))
        if line=="h f":fills.append(np.asarray(path))
    return fills,text

def amount(t):
    return float(t.lstrip("'").replace(",","."))

def table(path):
    text=path.read_text("utf-8-sig")
    rows=list(csv.reader(text.splitlines(),delimiter=";" if ";" in text.splitlines()[0] else ","))
    assert len({len(r) for r in rows})==1
    return rows

def drawings(d,case,kg,m,objects):
    name=case["label"]
    totals=sum(v["vol"] for v in objects)
    overview=table(d/(name+"-Mengen.csv"))[5:]
    footing=[r for r in overview if r[1].startswith(("SF ","EF "))]
    near([amount(r[7]) for r in footing],[t[7] for obj in objects for t in obj["rows"]])
    base=[r for r in overview if "Bodenplatte" in r[1]]
    near([amount(r[7]) for r in base],[19.36,5.76])
    out=[]
    for lang,title in zip(("DE","IT","EN","FR"),("Gründung","Fondazioni","Foundations","Fondations")):
        path=d/(name+"-"+lang)
        part=table(path.with_suffix(".csv"))
        assert part[0][0]==title and len(part)==12 and len(part[0])==18
        for row,values in zip(part[5:7],[[.22,kg+.22,kg,88,19.36],[.24,0,-.24,24,5.76]]):
            near([amount(x) for x in row[9:14]],values)
        p=7
        for i,v in enumerate(objects):
            for j,data in enumerate(v["rows"]):
                row=part[p];p+=1
                assert row[0]==case["items"][i]["id"] and row[1]==v["name"] and row[4]==("#78","#122","")[i] and int(row[5])==j+1
                near([amount(k) for k in row[6:]],data)
        pdf=path.with_suffix(".pdf")
        fills,text=pdf_geometry(pdf)
        assert title in text and text.count("1:75")==3
        t=[x.replace(",",".") for x in text]
        for num in (totals,totals+25.12,25.12):
            assert f"{num:.4f} m³" in t,t
        assert f"{kg-.5:.3f}" in t and f"{-.24-m:.3f}" in t and "16.750 m" in t
        # A2. Alle Vektorflächen direkt in Papiermillimetern, ohne die Geometrie im Programm.
        def rect(dim):
            candidates=[v for v in fills if len(v)==4 and np.max(np.abs(np.ptp(v,axis=0)*.075-dim))<1e-5]
            assert len(candidates)==1,(lang,dim)
            return candidates[0]
        for dim in [(.8,8),(.7,6),(12,.22),(4,.24),(.8,.50),(.7,.5),(1.4/c,.6),(2.4,.5),(1.8,m),(1.8,.45)]:
            rect(dim)
        near((rect((4,.24))[:,1].min()-rect((12,.22))[:,1].min())*.075,-.24-kg,1e-5)
        near((rect((.7,.50))[:,0].mean()-rect((.8,.50))[:,0].mean())*.075,16.,1e-5)
        pad=rect((1.40*c+1.20*s,1.40*s+1.20*c))
        near(sorted(np.linalg.norm(pad-np.roll(pad,1,axis=0),axis=1)*.075),[1.2,1.2,1.4,1.4],1.2e-5)
        out.append(dict(lang=lang,rows=p-5,scale=75,vector_fills=11,pdf=digest(pdf),csv=digest(path.with_suffix(".csv"))))
    return out

def verify(d):
    assert d.resolve().parent==base and d.is_dir()
    a=read(d/"Schritte.json")
    assert a["revision"]==8 and a["before"]==a["proposed"] and len(set(a["blocked"]))==4
    q=a["order"];is_ai=d.name.startswith("0.9.9-Lokal")
    assert bool(q["by"])==is_ai
    near([q["values"][i-1] for i in q["numbers"]],[.7,.50,2.4,.75])
    with sqlite3.connect((d/"Wohnhaus.kplan").as_uri()+"?mode=ro",uri=True) as db:
        assert db.execute("pragma integrity_check").fetchone()==("ok",)
        rev=list(db.execute("select number,written,removed,parent,content,digest from revisions order by number"))
        assert [x[:3] for x in rev]==[(i,w,0) for i,w in enumerate([116,0,0,12,12,0,0,0],1)]
        assert all(r[5]==s[3] for r,s in zip(rev,rev[1:]))
        values=[x[4] for x in rev];assert len(set(values))==4
        assert [values.index(k)+1 for k in values]==[1,2,3,4,3,2,1,2]
    assert len({x["model"] for x in a["cases"]})==4
    start=a["cases"][0]
    assert not ifc.open(d/"Ausgang.ifc").by_type("IfcFooting")
    out=[];idx={}
    for i,case in enumerate(a["cases"][1:]):
        assert case["triangles"]==start["triangles"]+52
        m=.75 if i==0 else .78
        kg=-3.27 if i==2 else -3.21
        near([case["sum"],case["plates"],case["area"]],[6.56 if i==0 else 6.5978,25.12,12.28])
        obj=reference(kg,m)
        elements=ifc_test(d/(case["label"]+".ifc"),case,kg,obj)
        for t in elements:
            assert idx.setdefault(t["name"],t["guid"])==t["guid"]
        out.append(dict(name=case["label"],ifc=elements,sections=sections(case,kg,m),
                        sheets=drawings(d,case,kg,m,obj),volume=round(case["sum"],6)))
    result=dict(passed=True,reader=ifc.version,express=True,seconds=a["seconds"],agent=q["by"],mapping=q["numbers"],
                input=digest(d/"Schritte.json"),cases=out,guards=a["blocked"],content=values)
    (d/"Kontrolle.json").write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding="utf-8")
    print(d.name,"OK",result["seconds"],result["mapping"],len(idx),[round(v["volume"]+25.12,6) for v in out])

if __name__=="__main__":
    if not __debug__: raise RuntimeError("Prüfungen brauchen aktive Assertions.")
    for name in sys.argv[1:]:
        verify(base/name)
