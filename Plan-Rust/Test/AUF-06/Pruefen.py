"""Abgleich gegen die getrennten Bildtiefen und bekannten Kameras der lokalen Probe."""
from pathlib import Path
import sys
import json
import zlib
import csv
import hashlib
import sqlite3
import re
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import numpy as np
import cv2
cv2.setNumThreads(1)
cv2.setRNGSeed(842341)
name=sys.argv[1] if len(sys.argv)>1 else "0.9.7"
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",name)
dir=here/name
raw=here/"Eingang"
read=lambda p:json.loads(p.read_text(encoding="utf-8"))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
t=read(raw/"Sollwerte.json")
w,h,f=t["w"],t["h"],t["f"]
cam=t["truth"]
z=[]
for m in cam:
    assert sha(raw/(m["file"]+".png"))==m["sha"]
    z.append(np.frombuffer(zlib.decompress((raw/(m["file"]+".z")).read_bytes()),"<u2").reshape(h,w)/1000.)
with sqlite3.connect((dir/"Aufnahme.kplan").as_uri()+"?mode=ro",uri=True) as db:
    assert db.execute("pragma integrity_check").fetchone()[0]=="ok"
    p=read(dir/"Pruefung.json")
    assert len(p)==3 and db.execute("select max(number) from revisions").fetchone()[0]==4
    book=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    assert db.execute("select count(*) from objects").fetchone()[0]==116
assert len(book["images"])==3
files={sha(raw/n) for n in ["Rundgang.mp4","Rundgang.mov","Unscharf.png"]}|{m["sha"] for m in cam}
assert {h for study in book["media"] for h in study["hashes"].values()}==files
for hsh in files:
    assert sha(dir/"Aufnahme.kplan.Daten"/(hsh+".bin"))==hsh
results=[]
def project(i,first,last):
    a,b=cam[i:i+2]
    x,y=first.astype(int).T
    depth=z[i][y,x,None]
    stable=np.ptp(np.stack([z[i][y+j,x+k] for j in range(-1,2) for k in range(-1,2)]),axis=0)<0.06
    world=np.column_stack(((first-[w/2,h/2])/f,np.ones(len(x))))*depth@a["r"]+a["pos"]
    q=(world-b["pos"])@np.array(b["r"]).T
    exact=q[:,:2]/q[:,2,None]*f+[w/2,h/2]
    d=np.linalg.norm(last-exact,axis=1)
    # Zweite Schätzung der Epipolargeometrie nur für die Gegenprobe.
    mat,mask=cv2.findFundamentalMat(first,last,cv2.FM_RANSAC,1.8,0.999)
    assert mat is not None
    h1=np.column_stack((first,np.ones(len(x))))
    h2=np.column_stack((last,np.ones(len(x))))
    l=h1@mat.T
    r=h2@mat
    error=np.abs((h2*l).sum(axis=1))/np.sqrt((l[:,:2]**2+r[:,:2]**2).sum(axis=1))
    return {"von":i+1,"bis":i+2,"n":len(d),"flaeche_n":int(stable.sum()),"rand_n":int((~stable).sum()),
            "flaeche_p95":float(np.percentile(d[stable],95)),"gesamt_p95":float(np.percentile(d,95)),
            "gesamt_median":float(np.median(d)),"ueber_8px":int((d>8).sum()),"max_px":float(d.max()),
            "opencv_inlier":int(mask.sum()),"opencv_median_sampson_px":float(np.median(error))}
for i,item in enumerate(p):
    source=item["art"]
    out=dir/source
    plan=read(out/"Bildfolge.json")
    stored=book["images"][i]
    assert len(plan["links"])==5
    assert stored["links"][0]["removed"]==[2]
    stored["links"][0]["removed"]=[]
    assert plan==stored and item["aktiv"]+1==item["paare"]
    assert item["revision"]==i+2
    frames=plan["frames"]
    is_video=source!="fotos"
    assert len(frames)==(18 if is_video else 9)
    step=2 if is_video else 1
    selected=[j for j,o in enumerate(frames) if o["reason"] is None]
    assert selected==item["genutzt"]
    assert [t["order"][j//step] for j in selected]==list(range(6))
    assert all(o["reason"]=="Blur" for j,o in enumerate(frames) if t["order"][j//step]<0)
    for j,obj in enumerate(frames):
        ix=t["order"][j//step]
        if is_video:
            assert obj["file"]==sha(raw/("Rundgang."+source)) and obj["time_ms"]==j*200
        elif ix>=0:
            assert obj["file"]==cam[ix]["sha"]
    checks=[]
    for j,link in enumerate(plan["links"]):
        assert [link["left"],link["right"]]==selected[j:j+2]
        pair=link["pair"]
        points=pair["inliers"]
        assert len(points)>=40 and len(points)<=pair["candidates"]
        first=np.array([p["a"] for p in points])
        last=np.array([p["b"] for p in points])
        result=project(j,first,last)
        checks.append(result)
    with (out/"Punktpaare.csv").open("r",encoding="utf-8",newline="") as stream:
        assert len(list(csv.DictReader(stream,delimiter=";")))==sum(m["n"] for m in checks)
    summary={"quelle":source,"bilder":len(frames),"genutzt":selected,"punkte":sum(m["n"] for m in checks),
             "p95_flaechen_max":max(m["flaeche_p95"] for m in checks),"max_median":max(m["gesamt_median"] for m in checks),
             "grob":sum(m["ueber_8px"] for m in checks),"opencv":cv2.__version__}
    print(json.dumps(summary))
    results.append({**summary,"bildpaare":checks})
(dir/"Gegenprobe.json").write_text(json.dumps(results,indent=2)+"\n",encoding="utf-8")
for q in results:
    assert q["p95_flaechen_max"]<=2.5 and q["max_median"]<1 and q["grob"]<=q["punkte"]*0.08
    assert all(t["opencv_inlier"]>=0.60*t["n"] for t in q["bildpaare"])
