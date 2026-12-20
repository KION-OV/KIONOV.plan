"""Vergleicht fünf Stände des Anbaus direkt in den exportierten Dateien.

Benötigt nur die lokalen Prüfbibliotheken der CAD-05- und KER-05-Proben.
Einheit im Projekt und beim Export ist m. Der Grundriss verwendet Y nach unten.
"""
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
tools = base.parents[1] / "target"
sys.path[:0] = [str(tools / x) for x in ("ifc-referenz", "ifc-regeln", "dxf-probe", "scan-qa")]
os.environ["EZDXF_DISABLE_C_EXT"] = "1"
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
    return len(door)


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
    return guids, volumes


def contour(folder, data):
    assert data["vergleich"] == ["de", "it", "direkt"]
    assert len(data["rundung"]) == len(data["teilung"]) == 1
    prev, arc, split = [data[k] for k in ("vorher", "gerundet", "geteilt")]
    assert len({k["id"] for k in (prev, arc, split)}) == 1
    assert len({k["querschnitt"] for k in (prev, arc, split)}) == 1
    with sqlite3.connect((folder/"Terrasse.kplan").as_uri()+"?mode=ro", uri=True) as db:
        assert db.execute("pragma integrity_check").fetchone() == ("ok",)
        revs = list(db.execute("select number,written,removed from revisions order by number"))
        assert revs == [(1,116,0),(2,0,0),(3,0,0)], revs
        state = json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    drawing = state["sketches"][split["querschnitt"]]
    assert drawing == data["kontur"]
    assert state["solids"][split["id"]]["sketch"] == split["querschnitt"]
    edges = drawing["shape"]["outside"]["edges"]
    assert len(edges) == 13 and [e["kind"] for e in edges[:3]] == ["line", "arc", "line"]
    a, b = [q(edges[i]["end"]) for i in [0,1]]
    center, radius = complex(6.38,8.92), .42
    near(a, center-1j*radius, 1e-12)
    near(b, center+radius, 1e-12)
    near(q(edges[1]["through"]), center+complex(1.,-1.)*radius/math.sqrt(2.), 1e-12)
    near(((b-center).conjugate()*(q(edges[2]["end"])-b)).real, 0., 1e-12)
    near(((a-center).conjugate()*(a-q(drawing["shape"]["outside"]["start"]))).real, 0., 1e-12)
    lost = radius**2*(1-math.pi/4)*.24
    near(prev["volumen_m3"]-arc["volumen_m3"], lost, 1e-12)
    near(arc["volumen_m3"], split["volumen_m3"], 1e-12)
    # x = 4,8 - 2t und y = 13,5 + 3t(1-t) besitzen eine explizite Bogenlänge.
    cut = q(edges[6]["end"])
    def primitive(u):
        return .5*(u*math.sqrt(4+u*u)+4*math.asinh(u/2))
    t = (4.8-cut.real)/2
    distance = (primitive(3)-primitive(3-6*t))/6
    near(distance,.82,1e-12)
    near(cut.imag,13.5+3*t*(1-t),1e-12)
    assert edges[6]["kind"] == edges[7]["kind"] == "cubic"
    doc = ezdxf.readfile(folder/"Kontur.dxf")
    errors = doc.audit()
    assert not errors.fixes and not errors.errors
    grid = list(doc.modelspace())
    assert len(grid) == 15
    piece = [e for e in grid if e.dxftype()=="ARC" and abs(e.dxf.radius-radius)<1e-9]
    assert len(piece) == 1
    dxf_arc = piece[0]
    def pt(v):
        return complex(v.x,-v.y)
    near(pt(dxf_arc.dxf.center),center)
    near(pt(dxf_arc.start_point),b)
    near(pt(dxf_arc.end_point),a)
    bezier = [e.construction_tool() for e in grid if e.dxftype()=="SPLINE"]
    assert len(bezier) == 2
    for s,k in zip(bezier,[1.,0.]):
        near(pt(s.point(k)),cut,1e-9)
    for k in range(101):
        u = k/100
        out = bezier[0].point(u/t) if u<t else bezier[1].point((u-t)/(1-t))
        near(pt(out),complex(4.8-2*u,13.5+3*u*(1-u)),1e-9)
    return dict(radius_mm=1000*radius,abtrag_m3=lost,volumen_m3=split["volumen_m3"],
                spline_parameter=t,bogenlaenge_mm=distance*1000,spline_proben=101,revisionen=revs)


def check(name):
    assert re.fullmatch(r"0\.[0-9.]+-(Anbau|Lokal)-\d+", name)
    folder = base/name
    steps = read(folder/"Schritte.json")
    assert steps["direkt_gleich"] and len(steps["abgewiesen"]) == 2
    assert "125" in steps["abgewiesen"][0] and "Auswahl" in steps["abgewiesen"][1]
    copies = {int(a): b for a, b in steps["spiegelung"]["preview"]["copies"].items()}
    assert set(copies) == {4, *range(121, 128)} and len(set(copies.values())) == 8
    split = steps["teilung"]["preview"]["copies"]["122"]
    assert split not in copies.values()
    with sqlite3.connect((folder/"Anbau.kplan").as_uri()+"?mode=ro", uri=True) as db:
        assert db.execute("pragma integrity_check").fetchone() == ("ok",)
        rev = list(db.execute("select number,written,removed from revisions order by number"))
        chain = list(db.execute("select parent,content,digest from revisions order by number"))
        state = json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
        obj = {n:(token,level,json.loads(body)) for n,token,level,body in db.execute("select local_id,token,storey,body from objects")}
    assert len(obj) == 125 and len(rev) == steps["revisionen"] == 8
    assert rev[:6] == [(1,116,0),(2,8,0),(3,0,8),(4,8,0),(5,8,0),(6,3,0)], rev
    assert all(a[2] == b[0] for a,b in zip(chain, chain[1:]))
    assert chain[0][1] == chain[2][1] and chain[1][1] == chain[3][1] and len({c[1] for c in chain}) == 6
    assert len({token for token,_,_ in obj.values()}) == len(obj)
    for i, (token,level,block) in obj.items():
        data = block["item"]
        if data["kind"] not in ("door","window"):
            continue
        param = block["parameters"]["opening"]
        host = data["host"]
        assert obj[host][0] == param["host"]["token"]
        assert bool(param.get("back_swing")) == bool(data.get("back_swing"))
        a,b = pair(data)
        h,k = pair(obj[host][2]["item"])
        u = (k-h) / abs(k-h)
        c = ((a+b)*0.5-h)/u
        near(c.imag,0.)
        near(c.real,param["center"])
        near(abs(a-b),param["width"])
        assert param["reversed"] == (((b-a)/u).real < 0.)
    assert state["windows"][str(copies[125])] == state["windows"]["125"]
    assert state["windows"]["125"]["gap"] == 19. and state["windows"]["125"]["recess"] == 94.
    for n,k in [(121,copies[121]),(122,copies[122]),(123,copies[123]),(122,split)]:
        assert state["walls"][str(n)] == state["walls"][str(k)]
        assert state["types"]["links"][str(n)] == state["types"]["links"][str(k)]
    labels = ["Ausgang","Gespiegelt","Gedreht","Geteilt","Gestreckt"]
    drawings = []
    previous = {}
    sheets = []
    for label in labels:
        data = read(folder/(label+".json"))
        rows = {i["id"]:i for i in data["items"]}
        drawings.append(rows)
        guids, volumes = exchange(folder,label,rows)
        assert all(guids.get(n) == guid for n,guid in previous.items()),label
        previous = guids
        n = svg_dxf(folder,label,rows)
        sheets.append(dict(stand=label,tueren=n,ifc_objekte=len(guids),volumen_m3=volumes))
        assert (folder/(label+".pdf")).read_bytes().startswith(b"%PDF-")
    base_doc, mirror, rotated, split_doc, final = drawings
    for i,(_,level,block) in obj.items():
        if level==1:
            assert block["item"] == final[i]
    point = complex(18.,4.25)
    pivot = complex(22.,4.25)

    def reflect(p):
        return point + cmath.exp(2j*math.radians(83.5))*(p-point).conjugate()

    def turn(p):
        return pivot + cmath.exp(1j*math.radians(-16.5))*(p-pivot)

    err = []
    for n,t in copies.items():
        i = base_doc[n]
        a,b = pair(i)
        if i["kind"]=="wall":
            a,b=b,a
        for before,z,v in zip((a,b),pair(mirror[t]),pair(rotated[t])):
            err += [abs(z-reflect(before)),abs(v-turn(reflect(before)))]
        if i["kind"]=="door":
            err += [abs(leaf(mirror[t])-reflect(leaf(i))),abs(leaf(rotated[t])-turn(reflect(leaf(i))))]
        if i["host"]:
            assert mirror[t]["host"] == copies[i["host"]]
    assert max(err) < 1e-10
    assert split_doc[125]["host"] == final[125]["host"] == split
    assert pair(split_doc[125]) == pair(base_doc[125])
    assert pair(split_doc[122]) == (complex(16.,2.),complex(16.,2.5))
    assert pair(split_doc[split]) == (complex(16.,2.5),complex(16.,8.))
    near(pair(final[split])[1],complex(16.65,8.45))
    near(pair(final[123])[0],pair(final[split])[1])
    for old,new in zip(pair(base_doc[125]),pair(final[125])):
        near(new-old, .65)
    a = sheets[2]["volumen_m3"][122]
    b = sheets[3]["volumen_m3"][122] + sheets[3]["volumen_m3"][split]
    near(a,b,3e-6)
    assert steps["folgeschritt"]["id"] == copies[127] and steps["folgeschritt"]["back_swing"]
    near(abs(leaf(steps["folgeschritt"])-leaf(final[copies[127]])),0.125)
    result = dict(objekte=len(obj),revisionen=rev,tuerspitze_und_achsen_max_m=max(err),ifc_volumen_teilung_m3=[a,b],
                  ifc_schema=ifc.version, dxf=ezdxf.__version__,agent=steps["auftrag"]["model"],
                  zeit_s=steps["sekunden"],pruefungen=sheets,terrasse=contour(folder,steps['profil']))
    (folder/"Gegenprobe.json").write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding="utf-8")
    print(name, len(obj),rev,"max",max(err),"m³",a,b,"Bögen",sum(x["tueren"] for x in sheets),steps["sekunden"])


if __name__=="__main__":
    assert len(sys.argv)>1
    for key in sys.argv[1:]:
        check(key)
