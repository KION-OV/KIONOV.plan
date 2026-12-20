"""Pixelvergleich im fertigen Architekturbild. Liest die Original-PNGs ohne Skalierung."""
import hashlib
import json
import os
from pathlib import Path
import sys
os.environ["OPENBLAS_NUM_THREADS"] = "1"
base = Path(__file__).resolve().parent
sys.path.insert(0,str(base.parents[1] / "target" / "scan-qa"))
import cv2
import numpy as np
cv2.setNumThreads(1)

def read(root,ref,expect):
    assert ref["file"]==expect
    data=(root/expect).read_bytes()
    assert hashlib.sha256(data).hexdigest()==ref["sha256"]
    im=cv2.imdecode(np.frombuffer(data,np.uint8),cv2.IMREAD_COLOR)
    assert im.shape==(600,960,3) and np.std(im)>8
    return im

def differences(a,b):
    diff=cv2.absdiff(a,b)
    peak=diff.max(axis=2)
    mask=(peak>3).astype(np.uint8)
    n,_,areas,_=cv2.connectedComponentsWithStats(mask,connectivity=8)
    return dict(pixels=int(mask.size),changed=int((peak>0).sum()),over3=int(mask.sum()),
        max=int(peak.max()),mae=float(diff.mean()),groups=int(n-1),
        longest=int(areas[1:,2:4].max()) if n>1 else 0,area=int(areas[1:,4].max()) if n>1 else 0)

def run(folder):
    root=base/folder
    assert root.resolve().parent==base.resolve() and root.is_dir()
    d=root/"Fassaden"
    data=json.loads((d/"Modellvergleich.json").read_text(encoding="utf-8"))
    assert len(data)==21
    m,im={},{}
    for t in data:
        s=t["scene"]
        a=[0.,-31.,166.].index(t["angle"])
        assert 130<=s<=136 and (s,a) not in m
        m[s,a]=t
        im[s,a]=read(d,t,f"Ansicht-{s}-{a}.png")
    proof=[]
    controls=[]
    for a in range(3):
        for s in (130,132,134):
            x=m[s,a]
            y=m[s+1,a]
            assert x["model"]!=y["model"]
            assert x["recipe"]==y["recipe"]
            assert x["origin"]==y["origin"]
            for key,v in x["camera"].items():
                assert np.allclose(v,y["camera"][key],rtol=0.,atol=.00001),(s,a,key,v,y["camera"][key])
            pair=differences(im[s,a],im[s+1,a])
            pair.update(single=x["file"],split=y["file"])
            proof.append(pair)
        # Echte Veränderungen bleiben auch im Bild erkennbar.
        for other in (132,136):
            change=differences(im[130,a],im[other,a])
            change.update(first=m[130,a]["file"],other=m[other,a]["file"])
            controls.append(change)
    summary={"comparisons":proof,"controls":controls,"pixels":sum(q["pixels"] for q in proof),
        "changed":sum(q["changed"] for q in proof),"over3":sum(q["over3"] for q in proof),
        "span":max(q["longest"] for q in proof),"max_mae":max(q["mae"] for q in proof)}
    (d/"Pixel.json").write_text(json.dumps(summary,indent=2)+"\n",encoding="utf-8")
    print(folder,{k:q for k,q in summary.items() if not isinstance(q,list)})
    assert all(t["over3"]>5000 and t["longest"]>70 for t in controls)
    assert summary["max_mae"]<.03 and summary["span"]<6
if __name__=="__main__":
    for folder in sys.argv[1:]:
        run(folder)
