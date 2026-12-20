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
names="Fensterfamilien Fensterteilung Glaslichte Typmasse Fensterwahl Familienauftrag Teilungsvorschlag Familienpruefung Familienvergleich Buerovorlagen Fensterfehler Familienfenster".split()
def run(path,sizes):
    out={}
    for size in sizes:
        d=path/size
        n=int(size.split("-")[0]);small=n<999
        h={720:640,1024:620,1280:720,1440:900}[n]
        file=lambda name:d/name if (d/name).exists() else path/(size+"-"+name)
        sample=[];files={}
        for i,k in enumerate(names,160):
            raw=file(k+".png").read_bytes()
            a=cv2.imdecode(np.frombuffer(raw,np.uint8),cv2.IMREAD_COLOR)
            py,px=a.shape[:2];s=px/n
            assert abs(py-h*s)<2 and int(s*100+.5)==(int(size.split("-")[-1]) if "-" in size else 125)
            def crop(x,y,w,b):
                return a[round(y*s):round((y+b)*s),round(x*s):round((x+w)*s)]
            def ink(area):
                return int((area.max(axis=2)<155).sum())
            def color(area):
                b,g,r=cv2.split(area)
                return int(((b>95)&(g>75)&(r<68)).sum())
            if i<171:
                assert ink(crop(20,12,230,60))>200,(size,k,"Überschrift")
                assert ink(crop(20,52,530,74))>230,(size,k,"Reiter")
                action=crop(n-250,h-106,238,93)
                # Bisher sperrt die Freigabe. Die Schaltfläche wechselt auf gedämpftes Türkis.
                if i==168:
                    blue,_,red=cv2.split(action.astype(np.int16))
                    assert color(action)<120 and ((blue-red>45)&(red>80)&(red<160)).sum()>670,(size,k,"Übernahme gesperrt")
                else:
                    assert color(action)>670,(size,k,"Aktion")
                def alert(a):
                    b,g,r=cv2.split(a)
                    return ((r>165)&(g<105)&(b<96)).sum()
                if i==170:
                    assert alert(crop(22,h-113,n-42,106))>170,(size,k,"Falsches Grenzmaß")
                if not small or i in [160,161,162,168]:
                    width=(n-52 if small else n-min(422,max(365,(n-60)*.326))-80)
                    pic=crop(32,140,width,h-250)
                    if i==170:
                        assert alert(pic)>200,(size,k,"Fehler statt Ansicht")
                    else:
                        assert ink(pic)>1800 and pic.std()>11,(size,k,"Fensteransicht",ink(pic),pic.std())
                if not small or i in (163,164,165,166,167,169,170):
                    left=29 if small else n-min(422,max(365,(n-60)*.326))-28
                    assert ink(crop(left,112,330,h-210))>380,(size,k,"Bedienfeld")
            else:
                assert a.std()>28 and ink(crop(50,85,n-120,h-135))>2300,(size,k,"Gesamtansicht")
            files[k]=dict(bytes=len(raw),sha256=hashlib.sha256(raw).hexdigest())
        assert len({f["sha256"] for f in files.values()})==len(names)
        out[size]=files
        print(size, len(files))
    (path/"Fensterkontrolle.json").write_text(json.dumps(out,ensure_ascii=False,indent=2),encoding="utf-8")
if __name__=="__main__":
    path=base/sys.argv[1]
    assert path.is_dir() and path.resolve().parent==base.resolve()
    run(path,sys.argv[2:])
