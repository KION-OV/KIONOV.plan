"""Kontrolle der Zeitstempel, Schreibbereiche und Pixel aus sechs GPU-Bildern."""
from pathlib import Path
import math, json, statistics, sys, zlib
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import numpy as np
import cv2

def test(path):
    report=json.loads((path/"Messung.json").read_text(encoding="utf-8-sig"))
    assert report["ergebnis"]=="abgeschlossen" and not report["adapter"]["software"]
    assert report["objekte"]in(107904,500000) and report["geschosse"]in(8,25)
    rows=report["messungen"];assert len(rows)==report["wiederholungen"]==33
    assert rows[1]["aktion"]=="Rücknahme"and rows[2]["aktion"]=="Wiederholung"
    for i,r in enumerate(rows):
        assert r["schritt"]==i+1 and r["neuaufbauten"]==0
        assert 0<r["modell_ms"]<=r["zeichnung_ms"]<=r["naechster_ui_aufruf_ms"]
        assert 0<r["bytes"]<=65536 and r["felder"]>0
    def times(array):
        s=sorted(array)
        return [s[math.ceil(k*len(s))-1]for k in (.5,.95,1.)]
    draw=times([r["zeichnung_ms"]for r in rows])
    assert draw[:2]==[report["p50_ms"],report["p95_ms"]]
    hits=sum(r["zeichnung_ms"]<=50. for r in rows);assert hits==report["bis_50_ms"]
    values=[]
    roi=report["Ausgang"]["ausschnitt_px"]
    for i,name in enumerate(["Ausgang","Versetzt","Ruecknahme","Wiederholt","LetzterStand","Neuaufbau"]):
        q=report[name]
        assert q["ausschnitt_px"]==roi and q["fehler_px"]<=1 and q["pixel_pro_meter"]>=75
        assert q["fenster"]["id"]==report["fenster"]["id"]
        shift=0. if i in (0,2)else .125
        for key in "ab":
            assert abs(q["fenster"][key]["x"]-report["fenster"][key]["x"]-shift)<1e-8
        picture=cv2.imdecode(np.frombuffer((path/q["datei"]).read_bytes(),dtype=np.uint8),cv2.IMREAD_UNCHANGED)
        assert picture.shape==(1200,1920,4)
        x,y,X,Y=roi
        a=np.ascontiguousarray(picture[y:Y,x:X,:][:,:,[2,1,0,3]])
        assert zlib.crc32(a.tobytes())==q["crc32"]
        assert a.size>10000 and np.ptp(a[:,:,:3])>60
        values.append(a[:,:,:3].astype(np.int16))
    assert report["Neuaufbau"]["uploads"]>report["Ausgang"]["uploads"]
    assert report["Versetzt"]["uploads"]==report["Ausgang"]["uploads"]
    changed=np.max(np.abs(values[0]-values[1]),axis=2)
    assert np.count_nonzero(changed>12)>400
    assert np.array_equal(values[0],values[2])
    assert np.array_equal(values[1],values[3]) and np.array_equal(values[1],values[4])
    diff=np.abs(values[4]-values[5]);peak=np.max(diff,axis=2)
    # Veränderung der Sortierfolge kann an gemeinsamen Dreieckskanten wenige Pixel treffen.
    assert diff.mean()<.12 and (peak>16).mean()<.001,(diff.mean(),(peak>16).mean())
    # Die Vorderkante des Glases muss sich auf der waagerechten Projektionsachse bewegen.
    # Nur die mittlere Hälfte des Ausschnitts verwenden. Sie enthält beide Pfosten.
    h,w=changed.shape; a,b=[v[h//4:3*h//4,:,:]for v in values[:2]]
    expected=report["Ausgang"]["pixel_pro_meter"]*.125
    losses=[float(np.mean(np.abs(a[:,:w-k,:]-b[:,k:,:])))for k in range(math.ceil(expected*1.6)+1)]
    shift=int(np.argmin(losses))
    assert abs(expected-shift)<=1.4 and losses[shift]<.45*losses[0],(expected,shift,losses[shift],losses[0])
    out={"objekte":report["objekte"],"auswahl":report["auswahl"],"fenster":report["fenster"]["id"],
        "achtel_meter_soll_px":expected,"versatz_gemessen_px":shift,"sichtbar_geaendert":int((changed>12).sum()),
        "differenz_zum_neuaufbau":{"mittel":float(diff.mean()),"max":int(diff.max()),"ueber_16":int((peak>16).sum())},
        "modell_ms":times([r["modell_ms"] for r in rows]),"zeichnung_ms":draw,
        "naechster_aufruf_ms":times([r["naechster_ui_aufruf_ms"] for r in rows]),
        "bis_50_ms":hits,"anzahl":len(rows),"gesamt_bytes":report["modell_bytes"],
        "geschrieben_bytes":sorted({r["bytes"]for r in rows}),"pufferbereiche":sorted({r["felder"]for r in rows}),
        "neuaufbau_ms":report["neuaufbau_ms"],"treffer":report["Versetzt"]["treffer"]}
    (path/"Gegenrechnung.json").write_text(json.dumps(out,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")
    print(path.name,json.dumps(out,ensure_ascii=False))
if __name__=="__main__":
    assert len(sys.argv)>1
    for folder in sys.argv[1:]:
        assert Path(folder).name==folder
        test(here/folder)
