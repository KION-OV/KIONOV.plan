"""Die bekannten Kamerastandorte werden erst hier, außerhalb von CAD, geöffnet."""
from pathlib import Path
import json,sys,zlib,math
from collections import defaultdict
here=Path(__file__).resolve().parent
root=here.parents[1]
sys.path.insert(0,str(root/"target"/"scan-qa"))
import numpy as np
import cv2
cv2.setNumThreads(1)
cv2.setRNGSeed(501)
base=root/"Test"/"AUF-06"/"Eingang"
truth=json.loads((base/"Sollwerte.json").read_text(encoding="utf-8"))
cam=truth["truth"]
dmap=[np.frombuffer(zlib.decompress((base/(a["file"]+".z")).read_bytes()),"<u2").reshape(540,800).astype(float)/1000 for a in cam]
ray=lambda p:np.column_stack(((np.asarray(p)-[400,270])/700.,np.ones(len(p))))
r0=np.array(cam[0]["r"]);c0=np.array(cam[0]["pos"])
scale=np.linalg.norm(c0-cam[1]["pos"])
def degrees(q):return float(np.rad2deg(np.arccos(np.clip((np.trace(q)-1)/2,-1.,1.))))
def compare(s):
    assert len(s["poses"])==6 and len(s["steps"])==5
    rr=[];cc=[];obs=defaultdict(list)
    for i,c in enumerate(s["poses"]):
        expected=np.array(cam[i]["r"])@r0.T
        center=r0@(np.array(cam[i]["pos"])-c0)/scale
        r=np.array(c["rotation"])
        assert abs(np.linalg.det(r)-1)<1e-8
        assert np.linalg.norm(r@r.T-np.eye(3))<1e-8
        rr.append(degrees(r@expected.T))
        cc.append(float(np.linalg.norm(center-np.array(c["center"]))))
    for track in s["points"]:
        assert len(track["views"])>=2
        seen=set()
        for o in track["views"]:
            i=o["camera"]
            assert i not in seen;seen.add(i)
            obs[i].append((track["xyz"],o["image"]["pixel"],o["error"],len(track["views"])))
    depth=[];gooddepth=[];repro=[];rms=[];counts=[];peak=0;worst=0
    for i,c in enumerate(s["poses"]):
        rows=obs[i]
        counts.append(len(rows))
        xyz=np.asarray([r[0] for r in rows])
        px=np.asarray([r[1] for r in rows])
        times=np.asarray([r[3] for r in rows])
        q=(xyz-c["center"])@np.asarray(c["rotation"]).T
        assert (q[:,2]>0).all()
        project=q[:,:2]/q[:,2,None]*700.+[400.,270.]
        err=np.linalg.norm(px-project,axis=1)
        assert np.max(abs(err-np.array([r[2] for r in rows])))<1e-6
        rms.append(float(np.mean(err**2)**.5))
        repro.extend(err.tolist())
        peak=max(peak,float(err.max()))
        x,y=px.astype(int).T
        t=dmap[i]
        stable=np.ptp(np.stack([t[y+j,x+k] for j in range(-1,2) for k in range(-1,2)]),axis=0)<.06
        rel=np.abs(q[:,2]*scale/t[y,x]-1.)
        depth.extend(rel[stable].tolist())
        gooddepth.extend(rel[stable&(times>=3)].tolist())
        worst=max(worst,float(rel.max()))
    return dict(anzahl=len(s["points"]),ab_drei=sum(1 for p in s["points"] if len(p["views"])>=3),messungen=counts,
       basis_m=float(scale),winkel_grad=rr,position_basis=cc,position_fehler_m=[x*scale for x in cc],
       pro_bild_rms_px=rms,gesamt_rms_px=float(np.mean(np.square(repro))**.5),max_px=peak,
       tiefenfehler_prozent_median=float(np.median(depth)*100),tiefenfehler_prozent_p95=float(np.percentile(depth,95)*100),
       drei_p95_prozent=float(np.percentile(gooddepth,95)*100) if gooddepth else None,max_prozent=worst*100,
       verworfen=[len(q["rejected"]) for q in s["steps"]],weiter=[q["extended"] for q in s["steps"]])

import sqlite3,csv,hashlib,re
name=sys.argv[1] if len(sys.argv)>1 else "0.9.7"
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",name)
folder=here/name
read=lambda p:json.loads(p.read_text(encoding="utf-8"))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def table(p):
    with open(p,encoding="utf-8",newline="") as src:
        return list(csv.DictReader(src,delimiter=";"))
def reference(study):
    result=[]
    intr=np.array([[700.,0.,400.],[0.,700.,270.],[0.,0.,1.]])
    for k,link in enumerate(study["links"]):
        active=[v for i,v in enumerate(link["pair"]["inliers"]) if i not in link["removed"]]
        a,b=[np.array([v[side] for v in active],np.float64) for side in ("a","b")]
        e,ok=cv2.findEssentialMat(a,b,intr,method=cv2.RANSAC,prob=.999,threshold=.90)
        assert e is not None
        n,r,t,mask=cv2.recoverPose(e,a,b,intr,mask=ok)
        # Reine Gegenrechnung mit bekanntem Referenzweg, keine Datenrückgabe an die Anwendung
        rtrue=np.array(cam[k+1]["r"])@np.array(cam[k]["r"]).T
        trans=np.array(cam[k+1]["r"])@(np.array(cam[k]["pos"])-cam[k+1]["pos"])
        trans/=np.linalg.norm(trans)
        result.append(dict(paar=k+1,positiv=int(n),drehung_grad=degrees(r@rtrue.T),
           richtung_grad=float(np.rad2deg(np.arccos(np.clip(t.reshape(3)@trans,-1.,1.))))))
    return result
with sqlite3.connect((folder/"Kamerabahn.kplan").as_uri()+"?mode=ro",uri=True) as db:
    assert db.execute("pragma integrity_check").fetchone()[0]=="ok"
    log=read(folder/"Pruefung.json")
    assert len(log)==3 and db.execute("select max(number) from revisions").fetchone()[0]==4
    book=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    assert db.execute("select count(*) from objects").fetchone()[0]==116
assert len(book["images"])==3
files={sha(base/n) for n in ["Rundgang.mp4","Rundgang.mov","Unscharf.png"]}|{m["sha"] for m in cam}
assert {h for study in book["media"] for h in study["hashes"].values()}==files
for hsh in files:
    assert sha(folder/"Kamerabahn.kplan.Daten"/(hsh+".bin"))==hsh
results=[]
for i,medium in enumerate(("fotos","mp4","mov")):
    sub=folder/medium
    geometry=read(sub/"Raumtiefe.json")
    selection=read(sub/"Bildfolge.json")
    solution=geometry["geometrie"]
    item=log[i]
    assert item["art"]==medium and item["revision"]==i+2
    assert selection["depth"]["model"]==solution and selection["depth"]["source"]==geometry["quelle"]==item["raum"]["quelle"]
    data=compare(solution)
    assert max(data["winkel_grad"])<0.6 and max(data["position_fehler_m"])<.05
    assert data["gesamt_rms_px"]<.60 and data["ab_drei"]>150
    assert data["tiefenfehler_prozent_p95"]<5.
    points=table(sub/"Punkte-relativ.csv")
    shots=table(sub/"Kameras-relativ.csv")
    measures=table(sub/"Beobachtungen.csv")
    rejected=table(sub/"Ausschluesse.csv")
    assert len(points)==len(geometry["sicht"])==data["anzahl"]
    assert len(shots)==6 and len(measures)==sum(data["messungen"]) and len(rejected)==sum(data["verworfen"])
    for k,(v,t) in enumerate(zip(points,solution["points"])):
        assert int(v["Nr"])==k+1 and [float(v[c+"_rel"]) for c in "XYZ"]==t["xyz"]
        assert int(v["Bilder"])==len(t["views"]) and abs(float(v["Fehler_max_px"])-t["peak"])<1e-6
    for k,(v,p) in enumerate(zip(shots,solution["poses"])):
        assert int(v["Bild"])==p["frame"]["number"]==item["genutzt"][k]+1
        assert [float(v["C"+c+"_rel"]) for c in "xyz"]==p["center"]
        assert v["Quelle_SHA256"]==selection["frames"][item["genutzt"][k]]["file"]
        assert abs(float(v["RMS_px"])-data["pro_bild_rms_px"][k])<1e-6
    for row in measures:
        p=solution["points"][int(row["Punkt"])-1]
        view=next(v for v in p["views"] if solution["poses"][v["camera"]]["frame"]["number"]==int(row["Bild"]))
        assert view["image"]["feature"]==int(row["Merkmal"])
        assert [float(row["U_px"]),float(row["V_px"])]==view["image"]["pixel"]
    corrected=read(sub/"Korrigiert.json")
    stored=book["images"][i]
    assert stored["depth"]==corrected and corrected["source"]!=geometry["quelle"]
    assert stored["links"][0]["removed"]==[2]
    control=compare(corrected["model"])
    assert control["gesamt_rms_px"]<.7
    flags=geometry["sicht"]
    warn=sum(1 for f in flags if f["narrow"] or f["two_views"] or f["edge"] or f["conflict"])
    data.update(medium=medium,ohne_warnung=len(flags)-warn,verdeckt=sum(bool(f["hidden"]) for f in flags),
                konflikt=sum(bool(f["conflict"]) for f in flags),tiefensprung=sum(bool(f["edge"]) for f in flags),
                quelle=geometry["quelle"],opencv=reference(selection),korrigiert=control)
    results.append(data)
    print(medium,data["anzahl"],data["ohne_warnung"],data["gesamt_rms_px"],max(data["position_fehler_m"]),data["tiefenfehler_prozent_p95"])
(folder/"Gegenprobe.json").write_text(json.dumps(results,indent=2,ensure_ascii=False,allow_nan=False)+"\n",encoding="utf-8")
