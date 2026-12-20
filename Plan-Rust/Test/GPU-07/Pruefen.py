"""Objektkennung, Sehstrahl, Projektstand, Pixel und Gerätezeiten gegenprüfen."""
import math
import json
from pathlib import Path
import re
import sys
import zlib
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import cv2
import numpy as np

def haus(row,items):
    # Der Strahl geht durch den Mittelpunkt der Durchgangstür. Beide Wände
    # laufen entlang Y. Deshalb lassen sich die Durchstiche in dieser Probe
    # direkt aus der X-Position und den beiden Blickwinkeln bestimmen.
    angle=row["yaw"]
    x,y,z=12.,4.2,1.04
    slope=math.tan(row["pitch"])/math.sin(angle)
    if row["oben"] and z+(10-x)*slope>row["oben"]:
        return 0
    for wall,hole in [(122,125),(4,127)]:
        w=items[wall]
        near=w["a"]["x"]+w["thick"]/2
        far=near-w["thick"]
        if row["x"]:
            near=min(near,row["x"])
        if near<far: continue
        py=y+(near-x)/math.tan(angle)
        pz=z+(near-x)*slope
        q=items[hole]
        if (min(q["a"]["y"],q["b"]["y"])<py<max(q["a"]["y"],q["b"]["y"])
            and q["sill"]<pz<q["sill"]+q["height"]):
            return hole
        if row["ausblenden"] and wall==row["vorher"]: continue
        if min(w["a"]["y"],w["b"]["y"])<=py<=max(w["a"]["y"],w["b"]["y"]) and 0<=pz<=w["height"]:
            return wall
    return 0

def check(name):
    assert re.fullmatch(r"[0-9.]+-(Haus|XXL|Komplex)-\d+",name)
    folder=here/name
    data=json.loads((folder/"Messung.json").read_bytes())
    n=data["objekte"]
    home=n==116
    assert data["unveraendert"] and not data["adapter"]["software"]
    assert n in (116,107904,500000)
    assert data["geschoss"]=={116:1,107904:7,500000:24}[n]
    items={q["id"]:q for q in data["bauteile"]}
    assert set(items)==({4,122,125,127} if home else {n-6})
    if home:
        assert data["grundriss"]["geschoss"]==1 and data["grundriss"]["auswahl"]==items[127]
        assert items[127]["host"]==4 and items[125]["host"]==122
        assert np.allclose(data["ziel"],[12.,4.2,1.04])
    else:
        o=items[n-6]
        assert abs(o["a"]["y"]-o["b"]["y"])<1e-8
        assert np.allclose(data["ziel"][:2],[(o["a"]["x"]+o["b"]["x"])*.5,o["a"]["y"]])
        assert o["sill"]<data["ziel"][2]<o["sill"]+o["height"]
    rows=data["messungen"]
    assert len(rows)==(33 if home else 26)
    shots={}
    def picture(b):
        assert Path(b["datei"]).name==b["datei"]
        img=cv2.imread(str(folder/b["datei"]),cv2.IMREAD_UNCHANGED)
        assert img.shape==(1200,1920,4)
        x,y,a,c=b["ausschnitt_px"]
        roi=cv2.cvtColor(img[y:c,x:a],cv2.COLOR_BGRA2RGBA)
        assert roi.shape==(448,620,4)
        assert zlib.crc32(roi.tobytes())==b["crc32"]
        shots[Path(b["datei"]).stem]=roi[:,:,:3]
    for i,r in enumerate(rows):
        expected=haus(r,items) if home else (0 if r["ausblenden"] else n-6)
        assert expected==r["grafik"]==r["auswahl"]==r["soll"],(i,expected,r)
        assert r["geometrie"]==([data["geschoss"],expected] if expected else None)
        assert bool(r["schluessel"])==bool(expected) and r["geschoss"]==data["geschoss"]
        assert r["uploads"]==data["uploads"]>0
        assert r["koerper"]>=0 and 0<=r["einreichen_ms"]<=r["rueckgabe_ms"]<=r["anwenden_ms"]<=r["zeichnung_ms"]
        if r["bild"]: picture(r["bild"])
    def delta(a,b):
        return int(np.count_nonzero(np.any(shots[a]!=shots[b],axis=2)))
    if home:
        picture(data["grundriss"]["bild"])
        assert len(shots)==10
        assert len({r["schluessel"] for r in rows if r["auswahl"]==127})==1
        pairs=[("Aussen","Transparent"),("Transparent","Frei"),("Laengsschnitt","Laibung"),("Glas","Leer"),("Tuer","Grundriss")]
    else:
        pairs=[("Einbau","Abgeblendet")]
    differences={a+"_"+b:delta(a,b) for a,b in pairs}
    assert min(differences.values())>1500,differences
    def times(column):
        seq=sorted(r[column] for r in rows)
        return [round(seq[math.ceil(k*len(seq))-1],4) for k in (.5,.95,1)]
    report=dict(objekte=n,treffer=len(rows),bilder=len(shots),neuaufbauten=0,pixel=differences,
                unter_50_ms=sum(x["zeichnung_ms"]<=50 for x in rows),werte="Median, p95, Maximum in ms")
    for col in ("vergleich_ms","einreichen_ms","rueckgabe_ms","anwenden_ms","zeichnung_ms"):
        report[col]=times(col)
    (folder/"Gegenprobe.json").write_text(json.dumps(report,indent=2,ensure_ascii=False),encoding="utf-8")
    print(name,json.dumps(report))

if __name__=="__main__":
    assert len(sys.argv)>1
    for key in sys.argv[1:]:
        check(key)
