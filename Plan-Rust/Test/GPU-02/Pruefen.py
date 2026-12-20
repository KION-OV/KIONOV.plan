"""Prüft ausschließlich die vorhandenen, lokalen Desktop-Aufnahmen und Messprotokolle."""
from pathlib import Path
import zlib, hashlib, json, math, sys
root=Path(__file__).resolve().parent
sys.path.insert(0,str(root.parent.parent/"target/scan-qa"))
import numpy as np
import cv2
folder=root/(sys.argv[1] if len(sys.argv)>1 else "0.9.8")
def read(path):return json.loads(path.read_text(encoding="utf-8-sig"))
def percentile(values,f):return sorted(values)[math.ceil(len(values)*f)-1]
def rendered(path,frame):
    arr=cv2.imdecode(np.fromfile(path/frame["datei"],dtype=np.uint8),cv2.IMREAD_UNCHANGED)
    assert arr.shape==(1200,1920,4)
    x,y,a,b=frame["modellbereich_px"]
    raw=np.ascontiguousarray(arr[y:b,x:a,:][:,:,[2,1,0,3]])
    assert zlib.crc32(raw.tobytes())==frame["crc32"]
    assert np.count_nonzero(np.any(raw[:,:,:3]<[202,202,195],axis=2))==frame["kontrastpunkte"]
    return raw
def run(scenario,kind):
    path=folder/scenario/kind
    t=read(path/"Messung.json")
    p=read(path/"Prozess.json")
    assert t["stand"]=="abgeschlossen" and not t["adapter"]["software"]
    assert len(t["durchlaeufe"])==2 and p["PeakWorkingSet"]>0
    use=kind=="Netze"
    assert use==("--gpu-einzelteile" not in p["Aufruf"])
    rooms=89*16*2*25
    for a in t["durchlaeufe"]:
        assert a["objekte"]==500000 and a["geschosse"]==25
        assert a["pfad"]=="WGPU" and a["uploads_im_orbit"]==0 and a["cpu_vorschauen"]==0
        assert a["dach"]==(scenario=="Gesamt")
        g=a["puffer"]
        assert g["einbauten"]==(2*rooms if use else 0)
        assert g["teilkoerper"]==(rooms*(6+8)if use else 0)
        assert g["typen"]==(3 if use else 0)
        stride=g.get("einzeln_stride",52)
        assert stride in (52,56)
        assert g["einzeln_bytes"]==g["teilkoerper"]*stride
        assert g["geteilt_bytes"]==g["einbauten"]*24+(6+6+8)*8*16*int(use)
        assert g["vorher_bytes"]-g["einzeln_bytes"]+g["geteilt_bytes"]==g["jetzt_bytes"]
        k=a["kamera"]
        assert k["bilder"]==a["gpu_callbacks"]==len(k["abstaende_ms"])+1
        for frac,label in ((.5,"kamera_p50_ms"),(.95,"kamera_p95_ms"),(1.,"kamera_max_ms")):
            assert abs(percentile(k["abstaende_ms"],frac)-k[label])<1e-8
        assert abs(k["bilder"]/k["dauer_s"]-k["bilder_pro_s"])<1e-6
    return path,t,p
report={}
for case in sys.argv[2:] or ["Raum","Gesamt"]:
    path1,r1,p1=run(case,"Einzelteile")
    path2,r2,p2=run(case,"Netze")
    assert p1["EXE"]==p2["EXE"] and r1["adapter"]==r2["adapter"]
    groups=[]
    for a,b in zip(r1["durchlaeufe"],r2["durchlaeufe"]):
        assert a["puffer"]["vorher_bytes"]==b["puffer"]["vorher_bytes"]
        for field in ("fall","yaw_start","yaw_ende","pitch","pitch_ende","zoom","zoom_ende","pan","zimmer"):
            assert a.get(field)==b.get(field)
        if b.get("ziel"):assert b["ziel"]["abweichung_px"]<=1 and b["ziel"]["zoom"]>=16
        summary={"fahrt":a["fall"],"puffer":b["puffer"]}
        for x,s in [(a,"vorher"),(b,"jetzt")]:
            k=x["kamera"]
            summary[s]={"bilder":k["bilder"],"mittlere_fps":k["bilder_pro_s"],"median_fps":1000/k["kamera_p50_ms"],"p95_ms":k["kamera_p95_ms"],"erste_ansicht_ms":x["erstansicht_ms"],"alle_details_ms":x["ansicht_bereit_ms"],"aufrufe":x["letztes_bild"]["zeichenaufrufe_körper"]}
        for position in ("Ruhe","Bewegung"):
            assert a[position]["modellbereich_px"]==b[position]["modellbereich_px"]
            x=rendered(path1,a[position])
            y=rendered(path2,b[position])
            diff=np.abs(x.astype("i2")-y.astype("i2"))
            peak=np.max(diff,axis=2)
            stat={"pixel":int(peak.size),"abweichend":int(np.count_nonzero(peak)),"mehr_als_16":int(np.count_nonzero(peak>16)),"mittel":float(diff[:,:,:3].mean()),"maximum":int(peak.max())}
            # Ein Subpixel an einer Kante kann die Deckung eines Pixels verändern.
            # Freiflächen und der überwiegende Teil der Kanten müssen gleich bleiben.
            assert stat["mittel"]<0.1 and stat["mehr_als_16"]<stat["pixel"]*0.001,(case,a["fall"],position,stat)
            summary[position]=stat
            print(case,a["fall"],position,stat)
        groups.append(summary)
    report[case]={"exe":p2["EXE"],"adapter":r2["adapter"],"arbeitsspeicher_spitze":[p1["PeakWorkingSet"],p2["PeakWorkingSet"]],"fahrten":groups}
(folder/("Gegenrechnung"+("-"+sys.argv[2]if len(sys.argv)==3 else "")+".json")).write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")
