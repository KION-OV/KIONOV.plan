"""Lokale Vier-Augen-Probe der Aufbauten mit IfcOpenShell, SQLite und CSV."""
from pathlib import Path
import csv, json, math, re, sqlite3, sys
import xml.etree.ElementTree as ET
here=Path(__file__).resolve().parent
for d in ("ifc-referenz","ifc-regeln"):
    sys.path.insert(0,str(here.parents[1]/"target"/d))
import ifcopenshell as ifc
import ifcopenshell.geom as geom
import ifcopenshell.util.element as element
import ifcopenshell.util.shape as shape
import ifcopenshell.validate as schema
import numpy as np
name=sys.argv[1] if len(sys.argv)>1 else "0.9.7"
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",name)
folder=here/name
def number(x):
    return float(str(x).replace(",","."))
def read_file(p):
    return json.loads(p.read_text(encoding="utf-8"))
def eq(x,y,eps=1.e-7):
    assert abs(x-y)<=eps,(x,y)
def length(i):
    return math.hypot(i["a"]["x"]-i["b"]["x"],i["a"]["y"]-i["b"]["y"])
with sqlite3.connect((folder/"Wandtypen.kplan").as_uri()+"?mode=ro",uri=True)as db:
    assert db.execute("pragma integrity_check").fetchone()[0]=="ok"
    assert list(db.execute("select number from revisions order by number"))==[(1,),(2,),(3,),(4,)]
    b=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    obj={n:json.loads(body)["item"] for n,body in db.execute("select local_id,body from objects")}
assert len(obj)==116
typ=b["types"]["definitions"]["1"]
links=b["types"]["links"]
assert typ["kind"]=="wall" and typ["assembly"]["material"]=="clt"
assert typ["mm"][0]==410. and b["types"]["last"]==1
north={n for n,i in obj.items() if i["kind"]=="wall" and list(i["a"].values())==[0.,0.] and i["b"]=={"x":8.,"y":0.}}
assert len(north)==3
walls=north|{121,122,123}
assert set(map(int,b["walls"]))==set(map(int,links))==walls and set(b["windows"])=={"125"}
assert {int(n) for n,v in links.items() if v["local"]&1}=={121}
assert b["walls"]["121"]["concrete"]==True and b["windows"]["125"]["recess"]==94.
for n in sorted(walls):
    w=b["walls"][str(n)]
    if n!=121:
        assert w["system"]=="clt" and w["recess"]==150.
    eq(sum(w[k] for k in ("outside","insulation","core","inside"))/1000.,obj[n]["thick"])
    for f in obj.values():
        if f.get("host")==n:eq(f["thick"],obj[n]["thick"])
def net(n):
    wall=obj[n]
    return length(wall)*wall["height"]-sum(length(i)*i["height"] for i in obj.values() if i.get("host")==n)
assert b["windows"]["125"]["gap"]==19.
delta=sum(net(n)*.05 for n in walls-{121})
studies=read_file(folder/"Vergleich.json")
codes=["MASONRY","REINFORCED_CONCRETE","CLT","STEEL_STUD_WALL","TIMBER_CONCRETE_COMPOSITE"]
assert [r["code"] for r in studies]==codes
for r in studies:
    assert len(r["waende"])==6 and r["geaendert"]==5
    assert {v["ebene"] for v in r["waende"]}=={0,1,2}
    for v in r["waende"]:
        n=v["id"]
        assert v["achse"]==[obj[n]["a"],obj[n]["b"]]
        assert v["vorher_mm"][1]==v["jetzt_mm"][1]
    eq(r["volumen_delta_m3"],delta)
    eq(r["flaeche_delta_m2"],0.)
def attrs(wall):
    return element.get_psets(wall,should_inherit=False)["KIONOV"]
first=None
summary=[]
cfg=geom.settings()
for code in ["Vorher","Ausnahmen",*codes]:
    m=ifc.open(str(folder/(code+".ifc")))
    assert m.schema=="IFC4"
    log=schema.json_logger()
    schema.validate(m,log,express_rules=True)
    assert not log.statements, [str(s)[:600] for s in log.statements[:3]]
    all_walls={int(w.Tag):w for w in m.by_type("IfcWall")}
    ids={int(i.Tag):i.GlobalId for name in ("IfcWindow","IfcDoor","IfcWall") for i in m.by_type(name)}
    assert len(all_walls)==39 and len(ids)==77
    if first is None:first=ids
    assert first==ids
    volumes={}
    for n in sorted(walls):
        w=all_walls[n]
        thickness=(.320 if code=="Vorher" and n>=121 else .360 if code in ("Vorher","Ausnahmen") or n==121 else .410)
        body=geom.create_shape(cfg,w)
        vol=shape.get_volume(body.geometry)
        eq(vol,net(n)*thickness,1.e-6)
        eq(vol,attrs(w)["NetVolume"],1.e-6)
        volumes[n]=vol
        if code=="Vorher":continue
        axis=next(x for x in w.Representation.Representations if x.RepresentationIdentifier=="Axis")
        assert axis.RepresentationType=="Curve2D" and len(axis.Items)==1
        eq(axis.Items[0].Points[1].Coordinates[0],length(obj[n]))
        usage=element.get_material(w)
        assert usage.is_a("IfcMaterialLayerSetUsage")
        assert usage.LayerSetDirection=="AXIS2" and usage.DirectionSense=="NEGATIVE"
        eq(usage.OffsetFromReferenceLine,thickness/2.)
        assert attrs(w)["AssemblyOverride"]==(n==121)
        layers=usage.ForLayerSet.MaterialLayers
        assert len(layers)==4
        system="REINFORCED_CONCRETE" if n==121 else "MASONRY" if code=="Ausnahmen" else code
        assert attrs(w)["CoreMaterial"]==system
        assert [x.Material.Category for x in layers]==["EXTERIOR_RENDER","MINERAL_WOOL" if thickness==.360 else "WOOD_FIBRE",system,"INTERIOR_PLASTER"]
        for layer,wanted in zip(layers,([10,160,175,15] if thickness==.360 else [15,195,185,15])):
            eq(layer.LayerThickness,wanted/1000.)
        eq(usage.OffsetFromReferenceLine-sum(x.LayerThickness for x in layers),-thickness/2.)
        assert attrs(w)["QuantityBasis"]==("ASSEMBLY_ENVELOPE" if system in codes[3:] else "LAYER_VOLUME")
        family=element.get_type(w)
        if n==121:assert family is None
        else:
            assert family.is_a("IfcWallType") and element.get_material(family)==usage.ForLayerSet
    if code!="Vorher":
        assert len(m.by_type("IfcWallType"))==1
        assert len(m.by_type("IfcMaterialLayerSet"))==2 and len(m.by_type("IfcMaterialLayer"))==8
        assert len(m.by_type("IfcMaterialLayerSetUsage"))==6
        for win in m.by_type("IfcWindow"):
            if win.Tag not in ("124","125"):continue
            local=win.Tag=="125"
            data=attrs(win)
            assert data["ConnectionOverride"]==local
            eq(data["FrameRecess"],.094 if local else .115)
            eq(data["InstallationGap"],.019 if local else .012)
            eq(data["Overlap"],.026 if local else .027)
            placement=win.ObjectPlacement.RelativePlacement.Location.Coordinates
            host_thick=.360 if code=="Ausnahmen" or not local else .410
            eq(placement[1],host_thick/2.-data["FrameRecess"]-data["FrameDepth"]/2.)
    summary.append(dict(datei=code,schemameldungen=0,netto_m3=volumes))
for current in summary[2:]:
    eq(sum(current["netto_m3"].values())-sum(summary[1]["netto_m3"].values()),delta)
cells={}
for lang,timber,cement in [("DE","Brettsperrholz","Stahlbeton"),("IT","Legno a strati incrociati","Cemento armato"),("EN","Cross-laminated timber","Reinforced concrete"),("FR","Bois lamellé-croisé","Béton armé")]:
    with open(folder/("Schichten-"+lang+".csv"),encoding="utf-8-sig",newline="")as f:
        rows=list(csv.reader(f,delimiter="," if lang=="EN" else ";"))[5:]
        for n in walls:
            lines=[v for v in rows if v[1]==f"W-{n:02}" and v[3]==(cement if n==121 else timber)]
            assert len(lines)==1,(lang,n,lines)
            row=lines[0]
            eq(number(row[4]),175. if n==121 else 185.)
            assert number(row[6])>0.
            if lang=="DE":cells[n]=number(row[6])
            else:eq(cells[n],number(row[6]))
for key,material in [(121,"Stahlbeton"),(122,"Brettsperrholz"),(124,"Stahlbeton"),(125,"Brettsperrholz")]:
    sheet=ET.parse(folder/f"Detail-{key}.svg")
    assert material in " ".join(sheet.getroot().itertext()),key
assert len(list(ET.parse(folder/"Schnitt.svg").iter()))>20
out=dict(ifcopenshell=ifc.version,versuche=summary,anzahl_ids=len(first),feste_kennungen=first,netto_delta_m3=delta,tragschichten_m3=cells)
(folder/"Gegenprobe.json").write_text(json.dumps(out,ensure_ascii=False,indent=2,allow_nan=False)+"\n",encoding="utf-8")
print("IfcOpenShell",ifc.version,"·",len(summary),"IFC4-Projekte ·",len(first),"stabile IDs ·",round(delta,5),"m³ Differenz")
