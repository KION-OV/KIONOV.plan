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
import ezdxf
import ifcopenshell as ifc
import ifcopenshell.geom as geom
import ifcopenshell.util.element as element
import ifcopenshell.util.shape as shape
import ifcopenshell.validate as schema


def q(p):
    return complex(p["x"], p["y"])


def pair(i):
    return q(i["a"]), q(i["b"])


def leaf(i):
    a, b = pair(i)
    return a + (-1j if i.get("back_swing") else 1j) * (b-a)


def near(x, y, tol=1e-8):
    assert abs(x-y) <= tol, (x, y, abs(x-y), tol)


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def svg_dxf(folder, label, rows):
    door = {n: i for n, i in rows.items() if i["kind"] == "door"}
    svg = ET.parse(folder / (label+".svg"))
    group = svg.find(".//{*}g[@id='TUER']")
    assert len(group) == len(door)*2
    segs = []
    arcs = []
    for path in group:
        text = path.attrib["d"]
        numbers = list(map(float, re.findall(r"-?\d+(?:\.\d+)?", text)))
        a, b = complex(*numbers[:2]), complex(*numbers[-2:])
        if "A" in text:
            assert len(numbers) == 9 and numbers[2] == numbers[3] and numbers[4:7] == [0, 0, 1]
            arcs.append((a, b, numbers[2]))
        else:
            assert "L" in text and len(numbers) == 4
            segs.append((a, b))
    doc = ezdxf.readfile(folder / (label+".dxf"))
    assert doc.units == 6 and doc.dxfversion == "AC1015"
    audit = doc.audit()
    assert not audit.errors and not audit.fixes, ([(z.code, z.message) for z in audit.errors], [(z.code, z.message) for z in audit.fixes][:3])
    grid = doc.modelspace()
    dxf = [e for e in grid if e.dxf.layer == "TUER"]
    assert len(dxf) == 2*len(door)

    def xy(p):
        near(p.z, 0.)
        return complex(p.x, -p.y)

    lines = [(xy(e.dxf.start), xy(e.dxf.end)) for e in dxf if e.dxftype() == "LINE"]
    curves = [e for e in dxf if e.dxftype() == "ARC"]
    for n, i in door.items():
        a, b = pair(i)
        l = leaf(i)
        x, y = (l, b) if i.get("back_swing") else (b, l)
        for strokes in (segs, lines):
            assert sum(max(abs(h-a), abs(k-l)) < 1e-6 for h, k in strokes) == 1, (label, n)
        assert sum(max(abs(h-x), abs(k-y), abs(radius-abs(a-b))) < 1e-6 for h,k,radius in arcs) == 1
        e, = (u for u in curves if abs(xy(u.dxf.center)-a) < 1e-6)
        near(xy(e.start_point), y, 2e-6)
        near(xy(e.end_point), x, 2e-6)
        near((e.dxf.end_angle - e.dxf.start_angle) % 360, 90., 2e-6)
    # Prüfe tatsächliche Anfangs- und Endpunkte jeder Fensterlinie.
    win = [v for v in rows.values() if v["kind"] == "window"]
    strokes = []
    for line in svg.find(".//{*}g[@id='FENSTER']"):
        values = list(map(float, re.findall(r"-?\d+(?:\.\d+)?", line.attrib["d"])))
        assert len(values)==4
        strokes.append((complex(*values[:2]),complex(*values[2:])))
    cad = [(xy(e.dxf.start),xy(e.dxf.end)) for e in grid if e.dxf.layer=="FENSTER" and e.dxftype()=="LINE"]
    for lines in (strokes, cad):
        assert len(lines)==len(win)*4
        for item in win:
            a,b = pair(item)
            v = (b-a)*1j/abs(b-a)*item["thick"]*.22
            p = (a-v,b-v,b+v,a+v,a-v)
            for x,y in zip(p,p[1:]):
                assert sum(1 for c,d in lines if max(abs(x-c),abs(y-d))<2e-6)==1
    return [len(door),len(win)]


def exchange(folder, label, rows):
    model = ifc.open(str(folder / (label+".ifc")))
    assert model.schema == "IFC4"
    report = schema.json_logger()
    schema.validate(model, report, express_rules=True)
    assert not report.statements, [str(entry)[:500] for entry in report.statements[:3]]
    mapping = {int(i.Tag): i for t in ("IfcWindow", "IfcDoor", "IfcWall") for i in model.by_type(t)}
    guids = {n: v.GlobalId for n, v in mapping.items()}
    assert len(guids) == len(set(guids.values()))
    cfg = geom.settings()
    volumes = {}
    for n, entry in rows.items():
        if entry["kind"] not in ("wall", "window", "door"):
            continue
        item = mapping[n]
        props = element.get_psets(item, should_inherit=False)["KIONOV"]
        a, b = pair(entry)
        if entry["kind"] == "wall":
            if n not in (4, 121, 122, 123) and n <= 130:
                continue
            cut = sum(abs(q(i["a"])-q(i["b"]))*i["height"] for i in rows.values() if i["host"] == n)
            expected = (abs(a-b)*entry["height"]-cut)*entry["thick"]
            body = geom.create_shape(cfg, item)
            vol = shape.get_volume(body.geometry)
            near(vol, expected, 3e-6)
            near(props["NetVolume"], expected, 2e-6)
            volumes[n] = vol
            continue
        host = entry["host"]
        assert int(props["Host"]) == host
        assert item.FillsVoids[0].RelatingOpeningElement.VoidsElements[0].RelatingBuildingElement == mapping[host]
        near(item.OverallWidth, abs(a-b), 1e-6)
        if entry["kind"] == "door":
            h, k = pair(rows[host])
            along = ((b-a)/(k-h)).real > 0.
            assert props["HingeTowardHostStart"] == along
            assert props["OpensAgainstPlanNormal"] == bool(entry.get("back_swing"))
    cfg.set(cfg.USE_WORLD_COORDS, True)
    def bounds(item):
        body=geom.create_shape(cfg,item)
        pts=np.asarray(body.geometry.verts).reshape(-1,3)
        return pts.min(axis=0), pts.max(axis=0)
    win=mapping[125]
    opening=win.FillsVoids[0].RelatingOpeningElement
    # Rohbauöffnung und Rahmen sind zwei verschiedene Geometrien.
    row=rows[125]
    a,b=pair(row)
    width=abs(a-b)
    h=row["height"]
    sill=row["sill"]
    props=element.get_psets(win,should_inherit=False)["KIONOV"]
    for k,target in {"Width":width,"Height":h,"SillHeight":sill,"InstallationGap":.019,
                     "FrameRecess":.094,"ModeledInstallationGap":.019,
                     "FrameOuterWidth":width-.038,"FrameOuterHeight":h-.038,
                     "FrameBottom":sill+.019}.items():
        near(props[k],target,1e-6)
    assert props["InstallationDetailAvailable"]
    frame_depth = props["FrameDepth"]
    cutlo,cuthi = bounds(opening)
    framelo,framehi = bounds(win)
    assert abs(a.real-16.)<1e-8 and a.imag<b.imag
    np.testing.assert_allclose(cutlo,[15.815,-b.imag,sill],rtol=0,atol=2e-6)
    np.testing.assert_allclose(cuthi,[16.185,-a.imag,sill+h],rtol=0,atol=2e-6)
    np.testing.assert_allclose(framelo,[16.18-.094-frame_depth,-b.imag+.019,sill+.019],rtol=0,atol=2e-6)
    np.testing.assert_allclose(framehi,[16.18-.094,-a.imag-.019,sill+h-.019],rtol=0,atol=2e-6)
    # Der GUID der Öffnung muss wie der des Elements erhalten bleiben.
    guids["cut"]=opening.GlobalId
    return guids,volumes,dict(raw=[cutlo.tolist(),cuthi.tolist()],frame=[framelo.tolist(),framehi.tolist()])



def amount(t):
    return float(t.replace(",",".").replace("\u202f","").replace("−","-"))


def tables(folder,label,records):
    def read_rows(kind):
        with (folder/(label+"-"+kind+".csv")).open(encoding="utf-8-sig",newline="") as stream:
            return list(csv.reader(stream,delimiter=";"))[5:]
    op=read_rows("Fenster")
    net=read_rows("Mengen")
    layers=read_rows("Schichten")
    assert len(op)==38
    for i in [125,126]:
        entry=records[i]
        wall=records[entry["host"]]
        a,b=pair(entry)
        h,k=pair(wall)
        width=abs(a-b)
        station=min(abs(a-h),abs(b-h))
        area=width*entry["height"]
        val,=[r for r in op if r[1].startswith(("F-" if i==125 else "T-")+str(i)+" ")]
        assert val[2]=="W-"+str(entry["host"])
        for col,target in zip(val[3:],(station,width,entry["height"],entry["sill"],area)):
            near(amount(col),target,5.1e-5)
        parent,=[r for r in net if r[1].startswith(val[2]+" ")]
        near(amount(parent[5]),area,5.1e-5)
        near(amount(parent[6]),abs(k-h)*wall["height"]-area,5.1e-5)
    listed=[amount(r[6]) for r in layers if r[1]=="W-122"]
    assert len(listed)>=4
    return sum(listed)


def db_data(path,n):
    with sqlite3.connect(path.as_uri()+"?mode=ro",uri=True) as db:
        assert db.execute("pragma integrity_check").fetchone()==("ok",)
        rev=list(db.execute("select number,written,removed from revisions order by number"))
        chain=list(db.execute("select parent,content,digest from revisions order by number"))
        state=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
        obj={i:(token,level,json.loads(body)) for i,token,level,body in db.execute("select local_id,token,storey,body from objects")}
    assert len(obj)==116
    assert rev==[(1,116,0)]+[(r,1,0) for r in range(2,n+1)],rev
    assert all(a[2]==b[0] for a,b in zip(chain,chain[1:]))
    if n==7:
        assert chain[0][1]==chain[2][1] and chain[1][1]==chain[3][1] and chain[4][1]==chain[6][1]
        assert len({c[1] for c in chain})==4
    assert state["windows"]["125"]["gap"]==19 and state["windows"]["125"]["recess"]==94
    for item_id,(token,level,block) in obj.items():
        data=block["item"]
        if data["kind"] not in ("door","window"):
            continue
        param=block["parameters"]["opening"]
        host=data["host"]
        assert obj[host][0]==param["host"]["token"]
        a,b=pair(data)
        h,k=pair(obj[host][2]["item"])
        u=(k-h)/abs(k-h)
        center=((a+b)*.5-h)/u
        near(center.imag,0.)
        near(center.real,param["center"])
        near(abs(a-b),param["width"])
        assert param["reversed"]==(((b-a)/u).real<0.)
    return obj,rev


def check(name):
    assert re.fullmatch(r"0\.[0-9.]+-(Fenster|Lokal)-\d+",name)
    folder=base/name
    steps=read(folder/"Schritte.json")
    assert len(steps["blocked"])==4
    assert steps["order"]["numbers"]==[2,0,1,0,0]
    assert steps["order"]["hold"]=="head" and steps["order"]["station"]=="center"
    for label,field in [("left",.9),("width",2.6),("height",1.25),("sill",1.05)]:
        near(steps["manual"][label],field)
        near(steps["proposed"]["change"]["size"][label],field)
    before,_=db_data(folder/"Wand-122.kplan",1)
    after,rev=db_data(folder/"Fenster.kplan",7)
    assert all(before[n][:2]==after[n][:2] for n in before)
    assert [n for n in before if before[n][2]!=after[n][2]]==[125]
    assert steps["proposed"]["basis"]["stable"]==before[125][0]
    changes={}
    previous=None
    for label,w,sill,door in [("Ausgang",2.8,.72,2.60),("Sturz",2.60,1.05,2.60),
                             ("Korrektur",2.60,1.08,2.60),("Tuer",2.60,1.08,2.10)]:
        scene=read(folder/(label+".json"))
        rows={i["id"]:i for i in scene["items"]}
        row=rows[125]
        a,b=pair(row)
        near(a,complex(16.,4.2-w*.5))
        near(b,complex(16.,4.2+w*.5))
        near(row["sill"],sill)
        near(row["height"]+row["sill"],2.3)
        p,q=pair(rows[126])
        near(p,complex(15.45,8.))
        near(q,complex(15.45-door,8.))
        if label=="Korrektur":
            near(abs(a-b),after[125][2]["parameters"]["opening"]["width"])
            near(after[125][2]["item"]["sill"],sill)
        guids,volumes,bounds=exchange(folder,label,rows)
        assert previous is None or previous==guids
        previous=guids
        near(volumes[122],(18.-w*(2.3-sill))*.36,2e-6)
        changes[label]={"body":bounds,"wall122":volumes[122],"wall123":volumes[123],
            "layers122":tables(folder,label,rows),"2D":svg_dxf(folder,label,rows)}
        pdf=(folder/(label+".pdf")).read_bytes()
        assert pdf.startswith(b"%PDF-") and b"%%EOF" in pdf[-180:]
    assert changes["Korrektur"]["body"]==changes["Tuer"]["body"]
    for label,key,other in [("Sturz","proposed","Ausgang"),("Korrektur","corrected","Sturz")]:
        delta=changes[label]["layers122"]-changes[other]["layers122"]
        near(delta,steps[key]["change"]["delta"],.001)
    result={"application":steps["version"],"ifc":ifc.version,"dxf":ezdxf.__version__,
            "revisions":rev,"measures":changes,"source":steps["order"]["source"],
            "seconds":steps["seconds"],"kept":len(previous),"rejected":steps["blocked"]}
    (folder/"Gegenprobe.json").write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding="utf-8")
    print(name,len(rev),"Revisionen · IFC",ifc.version,"· Volumen",[round(v["wall122"],6) for v in changes.values()],
        "· Rahmen",changes["Sturz"]["body"]["frame"],result["source"],round(result["seconds"],3))


if __name__=="__main__":
    for directory in sys.argv[1:]:
        check(directory)
