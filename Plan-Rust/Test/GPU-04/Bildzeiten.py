"""Nachrechnung der Zeitreihen aus laufender Navigation, getrennt vom diskreten Zoomtest."""
from pathlib import Path
import math,json,sys,zlib,re
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import cv2

def rank(data,p):
    return sorted(data)[math.ceil(len(data)*p)-1]

def compare(key):
    assert re.fullmatch(r"[0-9.]+-[0-9]+",key)
    root=here.parent/"GPU-02"/key
    result=[]
    exe=None
    for target in ("Raum","Gesamt"):
        path=root/target/"Netze"
        raw=json.loads((path/"Messung.json").read_bytes())
        proc=json.loads((path/"Prozess.json").read_bytes())
        assert not raw["adapter"]["software"] and raw["stand"]=="abgeschlossen"
        assert proc["Stand"]==raw["version"]==key.rsplit("-",1)[0]
        if exe is None:exe=proc["EXE"]
        assert proc["EXE"]==exe
        assert len(raw["durchlaeufe"])==2 and "--gpu-einzelteile" not in proc["Aufruf"]
        for n,r in enumerate(raw["durchlaeufe"]):
            assert r["objekte"]==500000 and r["pfad"]=="WGPU"
            c=r["kamera"]
            seq=c["abstaende_ms"]
            assert min(seq)>0 and len(seq)+1==c["bilder"]==r["gpu_callbacks"]
            assert r["uploads_im_orbit"]==r["cpu_vorschauen"]==0
            assert c["dauer_s"]>=8 and abs(c["bilder_pro_s"]-c["bilder"]/c["dauer_s"])<1e-5
            assert abs(rank(seq,.5)-c["kamera_p50_ms"])<1e-7
            assert abs(rank(seq,.95)-c["kamera_p95_ms"])<1e-7
            assert abs(sum(seq)+c["erstes_bewegungsbild_ms"]-1000*c["dauer_s"])<max(500,max(seq)*3)
            for name in ("Ruhe","Bewegung"):
                q=r[name]
                img=cv2.imread(str(path/q["datei"]),cv2.IMREAD_UNCHANGED)
                assert img.shape==(1200,1920,4)
                x,y,right,bottom=q["modellbereich_px"]
                roi=cv2.cvtColor(img[y:bottom,x:right],cv2.COLOR_BGRA2RGBA)
                assert zlib.crc32(roi.tobytes())==q["crc32"]
            assert r["Ruhe"]["crc32"]!=r["Bewegung"]["crc32"]
            if n==1 and target=="Raum":
                assert r["ziel"]["abweichung_px"]<=1 and r["ziel"]["zoom"]>=16
            result.append(dict(ansicht=target,flug=r["fall"],bilder=c["bilder"],median_fps=1000/rank(seq,.5),mittel_fps=c["bilder_pro_s"],p95_ms=rank(seq,.95),maximum_ms=max(seq),spitzen_mib=proc["PeakWorkingSet"]/2**20,ueber20ms=sum(v>20 for v in seq),neuladen=r["uploads_im_orbit"]))
    out=dict(quelle="../GPU-02/"+key,programm=exe,adapter=raw["adapter"],fahrten=result)
    (here/("Bildzeiten-"+key+".json")).write_text(json.dumps(out,ensure_ascii=False,indent=2),encoding="utf-8")
    print(exe)
    for r in result:
        print(r["ansicht"],r["flug"],r["bilder"],*(round(r[k],2)for k in ["median_fps","mittel_fps","p95_ms","maximum_ms","spitzen_mib"]),r["ueber20ms"])
for name in sys.argv[1:]:compare(name)
if len(sys.argv)<2:raise SystemExit("Messreihe angeben")
