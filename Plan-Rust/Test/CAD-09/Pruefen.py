"""Unabhängige Prüfung der geschriebenen CAD-Dateien.
Berechnet die Schnittbereiche aus Vorgabemaßen und den Höhen der Geschossdecken.
Anschließend werden die Hüllen und IFC-Geometrien separat rekonstruiert.
"""
import csv
import json
import math
from collections import Counter
from pathlib import Path
import re
import sqlite3
import sys
import xml.etree.ElementTree as ET

base = Path(__file__).resolve().parent
tools = base.parents[1] / "target"
sys.path[:0] = [str(tools / x) for x in ("ifc-referenz", "ifc-regeln", "scan-qa")]
import ifcopenshell as ifc
import ifcopenshell.geom as geom
import ifcopenshell.util.element as element
import ifcopenshell.util.shape as shape
import ifcopenshell.validate as schema
import numpy as np


def near(x, y, tol=1e-8):
    assert math.isfinite(x) and abs(x-y) <= tol, (x, y, abs(x-y), tol)


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def database(path, n):
    with sqlite3.connect(path.as_uri()+"?mode=ro", uri=True) as db:
        assert db.execute("pragma integrity_check").fetchone() == ("ok",)
        rev = list(db.execute("select number,written,removed from revisions order by number"))
        chain = list(db.execute("select parent,content,digest from revisions order by number"))
        block = json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
        things = list(db.execute("select local_id,token,storey,body from objects order by local_id"))
    assert len(things) == 116 and len(rev) == len(chain) == n
    assert rev == [(1,116,0)]+[(k,0,0) for k in range(2,n+1)], rev
    assert all(a[2] == b[0] for a,b in zip(chain,chain[1:]))
    if n==7:
        assert chain[0][1] == chain[2][1] and chain[1][1] == chain[3][1] and chain[4][1]==chain[6][1]
        assert len(set(row[1] for row in chain)) == 4
    assert len(block["cuts"]) == 1 and len(block["solids"]) == len(block["sketches"]) == 3
    return block, things, rev


def expected(i, width):
    t = (.26, .22)[i]
    z = (0., 3.33)[i]
    gross = 70-1.35*2.4
    area = gross-width*.8
    ring = 2*(width*math.hypot(1,.5/4.53)+.8*math.hypot(1,1.2/4.53))
    surface = 2*area + (34.+7.5+ring)*t
    return dict(z=z, t=t, gross=gross*t, volume=area*t, area=area,
                overlap=width*.8*t, surface=surface, rim=ring*t)


def surface(points, faces, wanted, flip):
    pairs = Counter()
    for a,b,c in faces:
        assert len({a,b,c})==3 and min(a,b,c)>=0 and max(a,b,c)<len(points)
        pairs.update([(a,b),(b,c),(c,a)])
    assert all(v==1 and pairs[b,a]==1 for (a,b),v in pairs.items())
    # Außenmantel mit bestehender Aussparung und einem zusätzlichen Durchbruch
    assert len(points)-len(pairs)//2+len(faces) == (2-2*2)
    v = np.array(points,dtype=np.float64)
    near(v[:,2].max(),wanted["z"])
    near(v[:,2].min(),wanted["z"]-wanted["t"])
    near(v[:,1].min(),-8. if flip else 1.)
    near(v[:,1].max(),-1. if flip else 8.)
    a,b,c=(v-v.mean(axis=0))[np.asarray(faces)].transpose((1,0,2))
    n=np.cross(b-a,c-a)
    sizes=np.linalg.norm(n,axis=1)*0.5
    assert sizes.min()>1e-17
    area=sizes.sum()
    volume=(n*a).sum()/6
    near(area,wanted["surface"],1e-7)
    near(volume,wanted["volume"],1e-7)
    return dict(flaeche_m2=float(area),volumen_m3=float(volume),punkte=len(points),dreiecke=len(faces)),sizes


def obj(path):
    rows={}
    count=0
    for ln in path.read_text(encoding="utf-8").splitlines():
        bits=ln.split()
        if not bits or bits[0]=="#":
            continue
        if bits[0]=="o":
            tag=bits[1].removeprefix("Koerper_")
            assert tag not in rows
            points,faces,tool=[],[],[]
            rows[tag]=(points,faces,tool)
            offset=count+1
        elif bits[0]=="v":
            points.append(tuple(map(float,bits[1:])))
            count+=1
        elif bits[0]=="g":
            source=bits[1]
        else:
            assert bits[0]=="f" and len(bits)==4
            faces.append(tuple(int(k)-offset for k in bits[1:]))
            if source.startswith("B_"):
                tool.append(len(faces)-1)
    return rows


def svg(path,width,x0,z,wanted):
    root=ET.parse(path).getroot()
    near(float(root.attrib["data-z-m"]),z)
    near(float(root.attrib["data-area-m2"]),wanted["area"])
    figure=root.find(".//{*}path")
    assert figure.attrib["fill-rule"]=="evenodd"
    loops=[]
    for group in figure.attrib['d'].split('Z'):
        if not group.strip():
            continue
        flat=np.asarray(list(map(float,re.findall(r"-?\d+(?:\.\d+)?",group))))
        loop=flat.reshape((-1,2))
        u,v=loop.T
        integral=(u*np.roll(v,-1)-v*np.roll(u,-1)).sum()/2
        loops.append((float(integral),loop))
    loops.sort(key=lambda t:abs(t[0]))
    assert len(loops)==3
    for i,area in enumerate([-width*.8,-1.35*2.4,70.]):
        near(loops[i][0],area)
    expected_x=x0+.320+(z+.6)/4.53*1.2
    expected_y=2.8-.080+(z+.6)/4.53*.5
    x,y=loops[0][1].T
    for got,ideal in [(x.min(),expected_x),(y.min(),expected_y),(x.max(),expected_x+width),(y.max(),expected_y+.8)]:
        near(got,ideal)
    return [float(x.min()),float(y.min()),float(z)]


def high(section, width, wanted):
    # Die Querachse läuft parallel zu (1,2 / 0,5).
    # Genau auf dem Werkzeugmittelpunkt begrenzt hier die X-Ausdehnung den Schnitt.
    loops=section["schnitt"]["rings"]
    assert len(loops)==2
    for h in [wanted["z"],wanted["z"]-wanted["t"]]:
        xx=sorted(pt["x"] for ln in loops for pt in ln["points"] if abs(pt["y"]-h)<1e-8)
        assert len(xx)==4,xx
        near(xx[2]-xx[1],width*1.3/1.2)
        near((xx[1]+xx[2])/2,(h+.6)*1.3/4.53)


def exchange(path,link,k,book,width,free=False):
    model=ifc.open(str(path))
    assert model.schema=="IFC4"
    report=schema.json_logger()
    schema.validate(model,report,express_rules=True)
    assert not report.statements,[str(a)[:580] for a in report.statements[:3]]
    cfg=geom.settings()
    cfg.set(cfg.USE_WORLD_COORDS,True)
    targets=link["targets"]
    ids=set(targets)|{link["tool"]}
    items=[x for x in model.by_type("IfcElement") if x.Tag in ids]
    assert len(items)==(3 if free else 2),[(x.Tag,x.is_a()) for x in items]
    data={}
    for x in items:
        props=element.get_psets(x,should_inherit=False)["KIONOV"]
        assert props["KIONOV-ID"]==x.Tag and props["ProfileID"]==book["solids"][x.Tag]["sketch"]
        tess=x.Representation.Representations[0].Items[0]
        assert tess.is_a("IfcTriangulatedFaceSet") and tess.Closed
        blob=geom.create_shape(cfg,x)
        v=shape.get_volume(blob.geometry)
        if x.Tag==link["tool"]:
            assert free and x.is_a("IfcBuildingElementProxy")
            near(v,width*.8*4.53,1e-6)
            near(props["NetVolume"],v,1e-6)
            continue
        i=targets.index(x.Tag)
        want=expected(i,width)
        assert x.is_a("IfcSlab") and x.PredefinedType=="FLOOR"
        floor=element.get_container(x)
        assert floor.is_a("IfcBuildingStorey")
        near(floor.Elevation,want["z"])
        mesh=shape.get_vertices(blob.geometry)
        near(mesh[:,2].max(),want["z"],3e-7)
        near(mesh[:,2].min(),want["z"]-want["t"],3e-7)
        near(mesh[:,1].min(),-8.)
        near(v,want["gross" if free else "volume"],1e-6)
        near(props["NetVolume"],v,1e-6)
        if not free:
            assert props["Construction"]=="DIFFERENCE"
            assert props["ToolID"]==link["tool"] and props["CombinationID"]==k
            near(props["OffsetX"],.32)
            near(props["OffsetY"],.08)
            near(props["OverlapVolume"],want["overlap"])
            near(props["BeforeVolume"],want["gross"])
            near(props["SurfaceArea"],want["surface"])
            near(shape.get_area(blob.geometry),want["surface"],3e-6)
        data[x.Tag]=dict(guid=x.GlobalId,volumen_m3=float(v),geschoss=floor.Name)
    assert len(data)==2
    return data

def check(name):
    folder=(base/name).resolve(strict=True)
    assert folder.parent==base
    steps=read(folder/"Schritte.json")
    first,c1,_=database(folder/"Durchbruch.kplan",2)
    last,c2,revs=database(folder/"Schacht.kplan",7)
    assert c1==c2 and steps["direkt_gleich"] and len(steps["abgewiesen"])==3
    k=steps["kennung"]
    link=last["cuts"][k]
    assert link==first["cuts"][k] and link["operation"]=="difference"
    assert link["offset"]==[.32,-.08,0] and link["origin"]==steps["auftrag"]
    assert link["origin"]["offset"]==[.24,-.08,0]
    assert set(link["targets"])|{link["tool"]}==set(first["solids"])
    assert first["solids"]==last["solids"]
    assert [x for x in first["sketches"] if first["sketches"][x]!=last["sketches"][x]]==[steps["querschnitt"]]
    result={"agent":steps["auftrag"]["model"],"sekunden":steps["sekunden"],"revisionen":revs,"ifcopenshell":ifc.version}
    guids=None
    for j,(label,width,x0,book) in enumerate([("Eingesetzt",1.20,21.,first),("Verbreitert",1.50,21.10,last)]):
        set_=read(folder/(label+".json"))
        assert set_["vorgang"]==link
        report=set_["ergebnis"]
        near(report["tool_volume"],width*.8*4.53)
        segment=report["tracked"]
        near(math.dist(segment["start"],segment["end"]),width)
        assert segment["key"]==link["reference"]["key"]
        for u in (segment["start"],segment["end"]):
            near(u[2],0.)
            near(u[1],2.8-.08+.6*.5/4.53)
        parts=obj(folder/(label+".obj"))
        assert set(parts)==set(link["targets"]) and steps["schritte"][j]["geschlossene_koerper"]
        exported=exchange(folder/(label+".ifc"),link,k,book,width)
        used={key:e["guid"] for key,e in exported.items()}
        if guids is not None:
            assert guids==used
        guids=used
        rows=list(csv.DictReader((folder/(label+".csv")).read_text(encoding="utf-8").splitlines(),delimiter=";"))
        assert len(rows)==len(report["targets"])==2
        layers=[]
        for i,tag in enumerate(link["targets"]):
            t=expected(i,width)
            q=report["targets"][i]
            assert q["id"]==tag and q["level"]==i+1
            near(q["material"],t["volume"])
            near(q["overlap"],t["overlap"])
            near(q["original"],t["gross"])
            obj_pts,obj_faces,tool=parts[tag]
            check_obj,sizes=surface(obj_pts,obj_faces,t,True)
            near(sizes[tool].sum(),t["rim"])
            body=q["result"]
            check_k,sizes=surface(body["points"],[a["nodes"] for a in body["faces"]],t,False)
            tool=[j for j,facet in enumerate(body["faces"]) if facet["source"]["tool"]]
            near(sizes[tool].sum(),t["rim"])
            corner=svg(folder/(label+"-"+str(i+1)+".svg"),width,x0,t["z"]-t["t"]/2,t)
            high(steps["schritte"][j]["schnitte"][i],width,t)
            rec=rows[i]
            assert rec["Koerper"]=="K-"+tag and int(rec["Geschossindex"])==i+1
            for key,field in [("Volumen_vorher_m3","gross"),("Gemeinsam_m3","overlap"),("Volumen_nachher_m3","volume"),("Oberflaeche_m2","surface")]:
                near(float(rec[key].replace(",",".")),t[field])
            layers.append(dict(analytisch=t,obj=check_obj,kern=check_k,ifc=exported[tag],aussparung_m=corner))
        result[label]=layers
    released=exchange(folder/"Geloest.ifc",link,k,last,1.50,True)
    assert guids=={key:e["guid"] for key,e in released.items()}
    result["Geloest"]=released
    amounts=[sum(e["ifc"]["volumen_m3"] for e in result[key]) for key in ["Eingesetzt","Verbreitert"]]
    near(amounts[0],31.584,1e-6)
    near(amounts[1],31.4688,1e-6)
    result["netto_m3"]=amounts
    (folder/"Gegenprobe.json").write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding="utf-8")
    print(name,"Revisionen",len(revs),"IFC",ifc.version,"Netto",amounts,"Modell",result["agent"],result["sekunden"])


if __name__=="__main__":
    assert len(sys.argv)>1
    for value in sys.argv[1:]:
        check(value)
