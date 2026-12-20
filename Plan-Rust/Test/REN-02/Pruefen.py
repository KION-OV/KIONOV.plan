"""Unabhängige Prüfung der lokalen Testausgaben. Die PNG-Dateien bleiben unverändert."""
import hashlib
import json
import math
import os
from pathlib import Path
import sys
os.environ["OPENBLAS_NUM_THREADS"] = "1"
base = Path(__file__).resolve().parent
sys.path.insert(0,str(base.parents[1] / "target" / "scan-qa"))
import cv2
import numpy as np
cv2.setNumThreads(1)

# Die App speichert die Bildeinstellungen als 32-Bit-Zahlen. Ihr Bericht
# verwendet JSON-Doppelpräzision, die Bildkarte die kürzeste Darstellung.
# Der Vergleich prüft alle Bits des tatsächlich verwendeten f32-Werts.
def as_float(t):
    return float(np.float32(t))

def read_json(p):
    return json.loads(p.read_text(encoding="utf-8"),parse_float=as_float)

def read(root, i, report):
    name=f"Renderbild-{i:03}"
    path=root/name
    data=read_json(path/"Ansicht.kbild")
    raw=(path/"Ansicht.png").read_bytes()
    assert hashlib.sha256(raw).hexdigest()==data["image_sha256"]
    assert sum(data["roles"])==data["faces"] and len(data["roles"])==17
    assert data["roles"][0]>0 and data["roles"][5]>0
    assert len(data["geometry_sha256"])==64
    photo=cv2.imdecode(np.frombuffer(raw, np.uint8), cv2.IMREAD_COLOR)
    w,h=data["pixels"]
    assert list(photo.shape)==[h,w,3] and photo.std()>5.
    r=data["recipe"]
    assert abs(r["ratio"][0]/r["ratio"][1]-w/h)<1.9/h
    f=data["frame"]
    assert abs(f["aspect"]-w/h)<2e-6
    m=np.array([f["right"], f["forward"],f["up"]])
    assert np.allclose(m@m.T,np.eye(3),atol=2e-5) and np.linalg.det(m)>.99999
    if r["camera"]["lens"]=="straight":
        assert np.allclose(m[2],[0,0,1.],atol=1.e-6)
        c = r["camera"]
        if "foot" in c:
            foot = c["foot"]
            assert np.allclose(f["eye"][:2],foot[:2],atol=1.e-6)
            assert abs(f["eye"][2]-foot[2]-c["eye"])<3.e-5
            yaw=math.radians(c["yaw"])
            assert np.allclose(f["forward"],[-math.sin(yaw),math.cos(yaw),0.],atol=2.e-6)
            assert abs(f["width"]-36./c["mm"]/c["zoom"])<1.e-5
        else:
            assert abs(f["eye"][2]-r["grade"]-r["camera"]["eye"])<3.e-5
    cy=data["cycles"]
    if cy:
        assert data["engine"] in ("neural","cycles") and cy["engine"]=="CYCLES"
        assert cy["denoised"]==(data["engine"]=="neural") and cy["faces"]==data["faces"]
        assert cy["max_pixel_error"]<.1
    else:
        assert data["engine"] in ("cpu","gpu")
    report["files"][name]=dict(engine=data["engine"],size=[w,h],sha256=data["image_sha256"],
        faces=data["faces"],geometry=data["geometry_sha256"],camera_error=cy and cy["max_pixel_error"])
    return data,photo

def different(a,b):
    err=cv2.absdiff(a,b)
    return dict(mae=float(np.mean(err)),over3=int((err.max(2)>3).sum()),maximum=int(err.max()))

def same_cam(items):
    for k in ("geometry_sha256","roles","frame","pixels"):
        assert all(row[k]==items[0][k] for row in items),k
    assert all(row["recipe"]["camera"]==items[0]["recipe"]["camera"] for row in items)

def gray(im):
    return cv2.cvtColor(im,cv2.COLOR_BGR2GRAY).astype(np.float32)

def flat(im):
    a=gray(im)
    # Nur die lokale Varianz von Flächen messen, keine harten Gebäudekanten.
    g=cv2.GaussianBlur(a,(9,9),1.6)
    return (cv2.dilate(g,np.ones((9,9),np.uint8))-cv2.erode(g,np.ones((9,9),np.uint8)))<6

def residual(im, mask):
    a=gray(im)
    return float((a-cv2.GaussianBlur(a,(5,5),.95))[mask].std())

def noise(samples,reference=True):
    raw,clean=samples[:2]
    control=samples[2] if reference else clean
    flat_area=flat(control)&flat(clean)
    assert np.count_nonzero(flat_area)>.05*flat_area.size
    signals=[residual(im,flat_area) for im in samples]
    metrics={"area":int(flat_area.sum()),"raw":signals[0],"neural":signals[1],"reduction":1-signals[1]/max(.001,signals[0])}
    assert signals[1]<signals[0]
    if reference:
        # Der Referenzlauf nutzt mehr Abtastungen, bleibt selbst stochastisch.
        metrics["reference"]=signals[2]
        metrics["against_reference"]=[different(q,control)["mae"] for q in (raw,clean)]
        metrics["flat_mae"]=[float(cv2.absdiff(q,control)[flat_area].mean()) for q in (raw,clean)]
        edges=cv2.Canny(control,50,100)>0
        assert int(edges.sum())>500
        metrics["edge_mae"]=[float(cv2.absdiff(q,control)[edges].mean()) for q in (raw,clean)]
        assert metrics["flat_mae"][1]<metrics["flat_mae"][0]
        assert metrics["against_reference"][1]<metrics["against_reference"][0]
    return metrics

def compare_proposal(model,records,ims):
    same_cam(records[:4])
    initial,agent,accepted,manual=records[:4]
    o=model["offer"]
    assert initial["recipe"]==o["before"] and agent["recipe"]==o["after"]
    assert o["fixed"] and agent["recipe"]["paint"]["plaster"]=="wood"
    assert agent["recipe"]["paint"]["trim"]=="dark" and agent["recipe"]["sky"]=="blue"
    assert accepted["recipe"]["paint"]["trim"]=="bronze"
    assert abs(accepted["recipe"]["paint"]["window_warmth"]-.48)<.00001
    assert manual==accepted and np.array_equal(ims[2],ims[3])
    diff1=different(ims[0],ims[1]);diff2=different(ims[1],ims[2])
    assert diff1["mae"]>4 and diff2["over3"]>50
    # Teilflächen außerhalb der hellen Fenster sollten durch die Korrektur
    # an deren Rahmen und Innenlicht überwiegend gleich bleiben.
    assert diff2["over3"]<0.25*ims[2].shape[0]*ims[2].shape[1]
    return dict(source=o["by"],agent=diff1,correction=diff2,manual=different(ims[2],ims[3]))

def run(d):
    root=base/d
    assert root.resolve().parent==base.resolve() and root.is_dir()
    report={"folder":d,"files":{}}
    slots=sorted(root.glob("Renderbild-???"))
    records=[];ims=[]
    for i in range(len(slots)):
        record,im=read(root,i+1,report)
        records.append(record)
        ims.append(im)
    if d.startswith("Optik-"):
        assert len(ims)==5
        same_cam(records[:3])
        report["noise"]=noise(ims[1:3],False)
    elif d.startswith("Gpu-"):
        assert len(ims)==10
        scores=[]
        for i in range(0,len(ims),2):
            same_cam(records[i:i+2])
            scores.append(different(ims[i],ims[i+1]))
        assert max(q["mae"] for q in scores)<.7
        report["pairs"]=scores
    else:
        model=read_json(root/"Schritte.json")
        key="hash" if "-GPU-" in d or "-Standort-" in d else "model"
        assert all(item["geometry_sha256"]==model[key] for item in records[:4])
        assert all(a["recipe"]==records[int(a["path"].split("-")[-1])-1] for a in model["images"])
        if "-GPU-" in d:
            assert len(ims)==8
            pairs=[]
            for j in (0,2):
                same_cam(records[j:j+2])
                diff=different(ims[j],ims[j+1])
                assert diff["mae"]<.7
                pairs.append(diff)
            same_cam(records[4:6])
            report["pairs"]=pairs
            report["times"]=[]
            for row in model["runs"]:
                z=np.sort(row["ms"])
                p95=z[math.ceil(.95*len(z))-1]
                assert abs(float(p95)-row["p95"])<.001
                report["times"].append(dict(long=row["long"],quality=row["kind"],n=len(z),
                  median=float(np.median(z)),p95=float(p95)))
        else:
            assert model["unchanged"]
            if "-Standort-" in d:
                assert len(records)==6 and len(model["images"])==6
                assert all(x["geometry_sha256"]==model["hash"] for x in records)
                assert [x["engine"] for x in records]==["gpu","cpu","gpu","neural","gpu","gpu"]
                same_cam(records[:2])
                diff=different(ims[0],ims[1])
                assert diff["mae"]<.7
                f=[x["frame"] for x in records]
                rr=[x["recipe"] for x in records]
                assert rr[3]["camera"]==rr[0]["camera"]
                assert all(abs(rr[k]["camera"]["foot"][2]-z)<1.e-5 for k,z in [(0,0.),(4,3.33),(5,-2.88)])
                delta=np.array(f[2]["eye"])-np.array(f[0]["eye"])
                assert np.allclose(delta,.24*np.array(f[0]["forward"]),atol=1.e-5)
                shift=different(ims[0],ims[2])
                assert shift["mae"]>1.,shift
                report["viewpoint"]=dict(cpu_gpu=diff,step=shift,mm=float(np.linalg.norm(delta)*1000),levels=[rr[k]["camera"]["foot"][2] for k in (0,4,5)])
            if "-KI-" in d or "-Haus-" in d:
                report["proposal"]=compare_proposal(model,records,ims)
                if "-KI-" in d: assert "Beispiel" not in model["offer"]["by"]
                else:
                    assert len(ims)==6
                    assert records[5]["faces"]<records[4]["faces"] and records[5]["geometry_sha256"]!=model[key]
            if "-Cycles-" in d:
                same_cam(records)
                assert [r["cycles"]["samples"] for r in records]==[6,6,64]
                assert [r["cycles"]["denoised"] for r in records]==[False,True,False]
                report["noise"]=noise(ims)
            if "-Galerie-" in d:
                same_cam(records)
                assert all(x["cycles"]["denoised"] and x["pixels"][0]==1920 for x in records)
                report["difference"]=different(*ims)
                assert report["difference"]["mae"]>4
    (root/"Bildkontrolle.json").write_text(json.dumps(report,indent=2,ensure_ascii=False),encoding="utf-8")
    print(d,len(ims),{k:v for k,v in report.items() if k not in ("folder","files")})

if __name__=="__main__":
    for d in sys.argv[1:]:
        run(d)
