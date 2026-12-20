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

def pixels(root,n,s,a,b,info):
    h,w=a.shape[:2]
    raw=np.fromfile(root/f"Sicht-{w}.bin",np.uint8).reshape((h,w))
    chosen=raw==255
    assert n["wh"]==[w,h] and np.count_nonzero(chosen)==n["field"]
    f=info["camera"]
    res={"picked":n["field"]}
    # Unabhängiger Rückschnitt der Bildstrahlen in die Fassadenebene.
    # Der Test kennt die Maße des synthetischen Anbaus in Metern.
    if info.get("band"):
        front=(raw>=254)
        band=info["band"]
        assert np.allclose(band["axis"],[1,0],atol=1.e-6)
        assert np.allclose(band["span"],[12.18,16.18],atol=2.e-5)
        assert np.allclose(band["level"],[-.18,3],atol=2.e-5)
        y,x=np.nonzero(front)
        dx=((x+.5)/w-.5+f["shift"][0])*f["width"]
        dz=((.5-(y+.5)/h)/f["aspect"]+f["shift"][1])*f["width"]
        rays=np.array(f["forward"]) + np.outer(dx, f["right"]) + np.outer(dz,f["up"])
        origin=np.array(f["eye"])
        points=origin+rays*((-8.18-origin[1])/rays[:,1])[:,None]
        lo=np.array([12.18,-.18])
        hi=np.array([16.18,3.])
        test=points[:,[0,2]]
        expected=((test>=lo)&(test<=hi)).all(axis=1)
        wrong=expected!=chosen[y,x]
        dist=np.minimum(abs(lo-test),abs(hi-test)).min(axis=1)
        res.update(front=int(front.sum()),outside=int((raw==254).sum()),
            difference_at_boundary=int(wrong.sum()),farther_than_002mm=int((wrong&(dist>2.e-5)).sum()))
        assert not res["farther_than_002mm"] and res["picked"]>5000
        # Feste Zeugen deutlich im Haupthaus und über dem Anbau.
        # Der zurückgerechnete x-Wert im Bildmodell ist in Metern.
        witness=(points[:,0]<=11.8)|(points[:,2]>3.1)
        assert np.any(witness) and not chosen[y[witness],x[witness]].any()
        res["protected_front_samples"]=int(witness.sum())
    err=cv2.absdiff(a,b).max(axis=2)
    fringe=(cv2.dilate(chosen.astype(np.uint8),np.ones((3,3),np.uint8))>0)&~chosen
    mirror=raw==6
    # Still hat vier Abtastungen und eine getrennte 2 × 6 Pixel breite
    # Diffusverschattung (horizontal und vertikal), Motion hat beides nicht.
    # Nahbereich und strenger Außenbereich separat auswerten.
    aa=1 if w==1280 else 0
    radius=aa+(6 if w==1280 else 0)
    near=cv2.dilate(chosen.astype(np.uint8),np.ones((2*radius+1,2*radius+1),np.uint8))>0
    fringe &= near
    shadow=near&~chosen&~fringe&~mirror
    other=~near&~mirror
    res.update(shadow_pixels=int((shadow&(err>0)).sum()),
        shadow_over3=int((shadow&(err>3)).sum()),shadow_max=int(err[shadow].max(initial=0)),
        radius=radius,unaffected_pixels=int(other.sum()))
    res.update(changed=int((err>0).sum()),direct=int((chosen&(err>0)).sum()),
        edge=int((fringe&(err>0)).sum()),glass=int((mirror&~fringe&(err>0)).sum()),
        other=int((other&(err>0)).sum()),other_over3=int((other&(err>3)).sum()),
        outside_wood=int(((raw==254)&other&(err>0)).sum()),unchanged=int((err==0).sum()),
        indirect_by_role={int(k):int(((raw==k)&other&(err>0)).sum()) for k in np.unique(raw[other&(err>0)])})
    if w==1280 and (root/"Abtastung.bin").exists():
        samples=np.fromfile(root/"Abtastung.bin",np.uint8).reshape((h,w))
        assert np.max(samples)==4
        hit=samples>0
        filtered=(~hit)&~mirror&(err>0)
        neighborhood=cv2.dilate(np.asarray(hit,dtype=np.uint8),np.ones((13,13),np.uint8))>0
        res.update(partial=int(((samples>0)&(samples<4)).sum()),filled=int((samples==4).sum()),
            subpixel=int((hit&~chosen&(err>0)).sum()),
            diffuse_only=int(filtered.sum()),diffuse_max=int(err[filtered].max(initial=0)),
            beyond_filter=int((filtered&~neighborhood).sum()))
        assert not res["beyond_filter"] and res["filled"]>5000 and res["partial"]>100
    print(w,res,flush=True)
    return res

def test(d):
    assert Path(d).name==d and d.startswith("0.9.9-Feld")
    root=base/d
    data=read_json(root/"Schritte.json")
    evidence=read_json(root/"Anstrich.json")
    a=evidence["proposal"]
    assert a["field"]==data["field"] and a["fixed"] and a["task"] and a["by"]
    assert a.get("band")==data.get("band") and a["after"]==evidence["hand"]==data["proposal"]["after"]
    assert data["stale"] and (("Feld-KI" in d)==("Beispiel" not in a["by"]))
    assert data["model"]==12562
    out=dict(folder=d,files={},agent=a["by"],field=data["field"],seconds=evidence["seconds"],band=a.get("band"))
    print(d,out["agent"],round(out["seconds"],2),data["field"],flush=True)
    count=len(data["images"])
    items,images=zip(*(read(root,i,out) for i in range(1,count+1)))
    for i,c in enumerate(items):
        assert c["geometry_sha256"]==data["hash"] and c["frame"]==data["camera"]
        assert c["recipe"]==data["images"][i]["recipe"]["recipe"]
        diff=c["recipe"]["paint"].get("surfaces",[])
        same=json.loads(json.dumps(c["recipe"]))
        same["paint"].pop("surfaces",None)
        assert same==a["before"]
        assert all(v["material"] in ("wood","clay") for v in diff)
        if diff:
            pick=next(v for v in diff if v["field"]==a["field"])
            assert pick.get("band")==a.get("band")
    if count==2:
        same_cam(items)
        assert all(c["engine"]=="neural" for c in items)
        out["neural"]=different(*images)
        assert len(items[1]["recipe"]["paint"]["surfaces"])==2 and out["neural"]["over3"]>20000
    else:
        assert count in (8,9)
        same_cam(items[:2])
        same_cam(items[2:])
        assert all(items[i]["recipe"]==a["before"] for i in [0,2])
        assert all(items[i]["recipe"]==a["after"] for i in [1,3,4,7])
        assert all(items[i]["recipe"]==data["corrected"] for i in [5,6])
        assert data["corrected"]["paint"]["surfaces"][0]["material"]=="clay"
        assert [x["engine"] for x in items[:8]]==["gpu"]*4+["cpu","gpu","cpu","gpu"]
        out["manual_to_agent"]=different(images[3],images[7])
        out["wood_gpu_cpu"]=different(images[3],images[4])
        out["clay_gpu_cpu"]=different(images[5],images[6])
        assert out["manual_to_agent"]["maximum"]==0 and out["clay_gpu_cpu"]["mae"]<0.03 and out["wood_gpu_cpu"]["mae"]<0.03
        out["motion"]=pixels(root,data["masks"][0],items[0],images[0],images[1],data)
        out["still"]=pixels(root,data["masks"][1],items[2],images[2],images[3],data)
        if count==9 and data.get("band"):
            out["side"]=different(images[3],images[8])
            assert len(items[8]["recipe"]["paint"]["surfaces"])==2 and out["side"]["over3"]>10000
        assert all(out[k]["direct"]>=out[k]["picked"]*.999 and out[k]["other_over3"]==0 for k in ["motion","still"])
    (root/"Bildkontrolle.json").write_text(json.dumps(out,indent=2,ensure_ascii=False),encoding="utf-8")
    print("OK",d,out.get("wood_gpu_cpu",out.get("neural")))

if __name__=="__main__":
    for d in sys.argv[1:]:
        test(d)
