"""Prüft den tatsächlichen Windows-Einstieg. Keine Veränderung der Originalbilder."""
import os
from pathlib import Path
import sys
import json
import hashlib
os.environ["OPENBLAS_NUM_THREADS"]="1"
base=Path(__file__).resolve().parent
sys.path.insert(0,str(base.parents[1]/"target"/"scan-qa"))
import cv2
import numpy as np
cv2.setNumThreads(1)
names="Rendern KameraLicht Oberflaechen Bildauftrag Bildvergleich Bildpruefung Bildkorrektur Bildausgabe Renderbild Dachblick".split()
def run(path,sizes):
    out={}
    for size in sizes:
        d=path/size
        n=int(size.split("-")[0]);small=n<1030
        h={720:640,1024:620,1280:720,1440:900}[n]
        file=lambda name:d/name if (d/name).exists() else path/(size+"-"+name)
        sample=[];files={};before=None
        interior=file("Bild-157.json").is_file()
        current=names+(["Standort","Grundrissblick","Wohnung"] if interior else [])
        for i,k in enumerate(current,147):
            card=json.loads(file("Bild-%d.json"%i).read_text(encoding="utf-8"))
            sample.append(card)
            raw=file(k+".png").read_bytes()
            a=cv2.imdecode(np.frombuffer(raw,np.uint8),cv2.IMREAD_COLOR)
            py,px=a.shape[:2];s=px/n
            assert abs(py-h*s)<2 and int(s*100+.5)==(int(size.split("-")[-1]) if "-" in size else 125)
            def crop(x,y,w,b):
                return a[round(y*s):round((y+b)*s),round(x*s):round((x+w)*s)]
            def ink(area):
                return int((area.max(axis=2)<155).sum())
            # Eine nach oben oder unten aus dem Fenster gerutschte Hauptansicht
            # darf trotz erfolgreicher Berechnung die Probe nicht bestehen.
            assert ink(crop(30,26,118,44))>110,(size,k,"Überschrift")
            assert ink(crop(n-250,26,220,44))>120,(size,k,"Schließen")
            assert ink(crop(30,71,510,46))>370,(size,k,"Reiter")
            assert ink(crop(n-240,h-81,215,58))>420,(size,k,"Freigabe")
            area=card["area"]
            if not small or i in (147,151,155,156,158,159):
                assert area and min(area[:2])>=18 and area[2]>500 and area[3]>315, (size,k,area)
                assert area[0]+area[2]<n-20 and area[1]+area[3]<h-98
                image=crop(*area)
                assert image.std()>14 and ink(image)>1200,(size,k,"Bildinhalt")
                if i==147:before=image.copy()
                if i==151:
                    assert card["pins"] and before.shape==image.shape
                    height,width=before.shape[:2]
                    left=cv2.absdiff(image,before)[height//4:height*3//4,width//4:width//2-20]
                    right=cv2.absdiff(image,before)[height//4:height*3//4,width//2+20:width*3//4]
                    assert left.mean()<2 and right.mean()>16,(size,k,left.mean(),right.mean())
            if not small or i in (148,149,150,152,153,154,157):
                # In der kompakten Ansicht beginnt das Bedienfeld links.
                # Bei 1024 Punkten ist rechts neben den Reglern bewusst Platz.
                left=30 if small else n-340
                assert ink(crop(left,118,310,h-211))>200,(size,k,"Einstellungen")
            if i>=157:
                camera=card["recipe"]["camera"]
                assert "foot" in camera and camera["lens"]=="straight"
                if i==157 or not small:
                    m=card["map"]
                    assert m and m[2]>204 and m[3]>96 and m[0]+m[2]<n-23 and m[1]+m[3]<h-48,(size,k,m)
                    assert ink(crop(*m))>100,(size,k,m)
                if i==158:
                    a0=np.array(sample[-2]["recipe"]["camera"]["foot"])
                    assert abs(np.linalg.norm(np.array(camera["foot"])-a0)-.24)<.00001
                if i==159:
                    assert abs(camera["foot"][2]-3.33)<.00001
            assert card["faces"]>=10000
            assert card["preview"] in ("gpu","cpu")
            files[k]=dict(bytes=len(raw),sha256=hashlib.sha256(raw).hexdigest(),
                  backend=card["preview"],ms=card["ms"],final_ms=card["final_ms"])
        assert len({c["hash"] for c in sample})==1
        assert all(c["recipe"]["camera"]==sample[0]["recipe"]["camera"] for c in sample[:9])
        assert all(c["proposal"] and c["proposal"]["fixed"] for c in sample[4:7])
        assert sample[4]["recipe"]["paint"]["trim"]=="dark" and sample[6]["recipe"]["paint"]["trim"]=="bronze"
        assert sample[7]["accepted"]==sample[6]["proposal"] and not sample[7]["proposal"]
        assert sample[8]["final"]["geometry_sha256"]==sample[0]["hash"] and sample[8]["final"]["engine"]==sample[8]["preview"]
        assert sample[9]["recipe"]["camera"]["lens"]=="aerial"
        out[size]=files
        print(size, len(files), sample[0]["adapter"],round(sample[8]["final_ms"],2))
    (path/"Fensterkontrolle.json").write_text(json.dumps(out,ensure_ascii=False,indent=2),encoding="utf-8")
if __name__=="__main__":
    path=base/sys.argv[1]
    assert path.is_dir() and path.resolve().parent==base.resolve()
    run(path,sys.argv[2:])
