"""Zoomreihe auf der GPU. Messprotokoll, echte Fensterbilder und Kanten prüfen."""
from pathlib import Path
import math, json, statistics, sys, zlib, re
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import numpy as np
import cv2

def run(name):
    assert re.fullmatch(r"[0-9.]+-(XXL|Komplex)-Detail-\d+",name)
    path=here/name
    data=json.loads((path/"Messung.json").read_bytes())
    assert data["ergebnis"]=="abgeschlossen" and not data["adapter"]["software"]
    assert data["objekte"]in(107904,500000)
    rows=data["stufen"]
    assert len(rows)==128,len(rows)
    assert len(set(q["uploads"] for q in rows))==1
    assert len(set(q["gesamt"] for q in rows))==1
    assert len(set(q["glas"] for q in rows))==1 and rows[0]["glas"]>0
    assert len(set(sum(q["einbauten"]) for q in rows))==1 and sum(rows[0]["einbauten"])>0
    shots={}
    for i,r in enumerate(rows):
        assert abs(r["sensor_px_m"]-r["pixel_pro_meter"])<max(.015,.0021*r["pixel_pro_meter"]),(i,r)
        assert abs(r["pixel_pro_meter"]*r["abstand_m_px"]-1)<.00001
        assert r["versatz_px"]<1 and 0<r["sichtbar"]<=r["gewaehlt"]<=r["gesamt"]
        if r["alle"]:assert r["gewaehlt"]==r["gesamt"]
        assert r["a"]==data["fenster"]["a"]and r["b"]==data["fenster"]["b"]
        assert math.isclose(r["breite_m"],2.25)
        b=r["bild"]
        if b:
            img=cv2.imread(str(path/b["datei"]),cv2.IMREAD_UNCHANGED)
            assert img.shape==(1200,1920,4)
            x,y,r1,d=b["ausschnitt_px"]
            roi=cv2.cvtColor(img[y:d,x:r1],cv2.COLOR_BGRA2RGBA)
            assert zlib.crc32(roi.tobytes())==b["crc32"]
            assert roi[:,:,:3].std()>1
            shots[Path(b["datei"]).stem]=roi
    up=[r for r in rows if r["phase"]=="Näher"]
    down=[r for r in rows if r["phase"]=="Zurück"][::-1]
    assert len(up)==len(down)==61
    assert all(r["gewaehlt"]<=s["gewaehlt"]for series in (up,down)for r,s in zip(series,series[1:])),[r["gewaehlt"]for r in up]
    assert up[0]["gewaehlt"]<up[-1]["gewaehlt"]==up[-1]["gesamt"]
    assert all(abs(r["pixel_pro_meter"]-s["pixel_pro_meter"])<.002 and r["gewaehlt"]<=s["gewaehlt"]for r,s in zip(up,down))
    different=[r["pixel_pro_meter"]for r,s in zip(up,down)if r["gewaehlt"]<s["gewaehlt"]]
    assert different
    def changed(a,b):
        return int(np.count_nonzero(np.any(shots[a]!=shots[b],axis=2)))
    assert not changed("Anschluss","AnschlussVoll")
    assert not changed("Anschluss","WiederAuto")
    assert not changed("Campus","CampusZurueck")
    far=changed("Campus","CampusVoll")
    assert far>0
    expected=[data["geschosse"]-1,data["fenster"]["id"]]
    miss=[(i,r["pixel_pro_meter"],r["treffer"])for i,r in enumerate(rows)if r["treffer"]!=expected]
    assert not miss,(expected,len(miss),miss[:4])
    times=sorted(r["treffer_ms"]for r in rows)
    out={"stand":name,"objekte":data["objekte"],"fenster":expected,"schritte":len(rows),"auswahl_p95_ms":times[math.ceil(.95*len(times))-1],"auswahl_max_ms":times[-1],"max_versatz_px":max(r["versatz_px"]for r in rows),"glas":rows[0]["glas"],"einbauten":sum(rows[0]["einbauten"]),"alle_koerper":rows[0]["gesamt"],"fern_koerper":rows[0]["gewaehlt"],"fern_entfallen":rows[0]["gesamt"]-rows[0]["gewaehlt"],"stufen":len(set(r["gewaehlt"]for r in up)),"hysterese_paare":len(different),"fern_unterschied_px":far,"nah_unterschied_px":changed("Anschluss","AnschlussVoll"),"neuaufbauten":0}
    (path/"Gegenprobe.json").write_text(json.dumps(out,ensure_ascii=False,indent=2),encoding="utf-8")
    print(json.dumps(out,ensure_ascii=False))
for q in sys.argv[1:]:
    run(q)
if not sys.argv[1:]:raise SystemExit("Messordner angeben")
