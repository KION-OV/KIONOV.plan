"""Numerische Prüfung der unveränderten Renderdateien aus dem Windows-Fenster."""
import sys
import json
from pathlib import Path
import os
os.environ["OPENBLAS_NUM_THREADS"] = "1"
base=Path(__file__).resolve().parent
sys.path.insert(0,str(base.parents[1] / "target" / "scan-qa"))
import cv2
import numpy as np
cv2.setNumThreads(1)
def read(directory, size, name):
    f = directory / (size + "-" + name + ".png")
    if not f.exists():
        f = base.parent / "Fenster" / "0.9.9" / size / (name + ".png")
    data = cv2.imdecode(np.frombuffer(f.read_bytes(), np.uint8), cv2.IMREAD_COLOR)
    assert data is not None, f
    return data[:, :, ::-1]
def content(directory, size):
    a=read(directory,size,"Putz").astype(np.int16)
    h,w,_=a.shape
    def changed(label):
        b=read(directory,size,label).astype(np.int16)
        mask=np.abs(a-b).max(axis=2)
        return int(np.count_nonzero(mask[int(.3*h):int(.73*h),int(.12*w):int(.88*w)]>15))
    count=changed("PutzFenster")
    fold=changed("Versprung")
    assert count>h*w*.002 and fold>h*w*.01,(size,count,fold)
    return dict(fenster=count,ruecksprung=fold)
def compare(directory, size, name):
    a=read(directory,size,name)
    b=read(directory,size,name+"Geteilt")
    assert a.shape == b.shape
    h,w,_=a.shape
    # Über das mittlere Feld ohne Fensterrand, Menüs und mögliche Statusmeldungen.
    x=int(w*.12); y=int(h*.30)
    a=a[y:int(h*.73),x:int(w*.88)]
    b=b[y:int(h*.73),x:int(w*.88)]
    error=np.abs(a.astype(np.int16)-b).max(axis=2)
    diff=np.count_nonzero(error)
    strong=np.count_nonzero(error>3)
    col=np.max((error>3).sum(0))
    row=np.max((error>3).sum(1))
    # Bei einer ungeteilten, ebenen Wand darf sich im mittleren Flächenstreifen
    # weder der Farbton noch die Helligkeit an der Teilung ändern.
    return dict(shape=[h,w],pixels=error.size,abweichung=int(diff),ueber3=int(strong),
                worst=int(error.max()),spalte=int(col),zeile=int(row),mittel=float(error.mean()))
if __name__=="__main__":
    d=base/sys.argv[1]
    result={}
    for size in sys.argv[2:]:
        result[size]={}
        for name in ("Putz","PutzFenster","Schraeg"):
            row=compare(d,size,name)
            result[size][name]=row
            assert max(row["spalte"],row["zeile"])<=3 and row["ueber3"]<=10, (size,name,row)
            assert row["mittel"]<.002,(size,name,row)
            if name=="Putz":
                assert row["ueber3"]==0,(size,row)
        result[size]["geometrie"]=content(d,size)
        print(size, [result[size][n]["ueber3"] for n in ("Putz","PutzFenster","Schraeg")], result[size]["geometrie"])
    if d.is_dir():
        (d/"Pixel.json").write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding="utf-8")
