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

# Die unabhängige Lösung rechnet mit Rotationsvektoren, Projektionsmatrizen
# und dünn besetzten numerischen Differenzen statt der Rust-Blockelimination.
from scipy.sparse import lil_matrix
from scipy.optimize import least_squares
from scipy.spatial.transform import Rotation
def independent(s,limit=55,stiffness=0.,version=1):
    nb=len(s["poses"]);npnt=len(s["points"])
    offset=6*(nb-1)
    xs=np.array([p["xyz"] for p in s["points"]])
    cameras=np.array([p["center"] for p in s["poses"][1:]])
    rot=Rotation.from_matrix(np.array([p["rotation"] for p in s["poses"][1:]])).as_rotvec()
    cells=[(i,o["camera"],o["image"]["ray"]) for i,p in enumerate(s["points"]) for o in p["views"]]
    ik=np.array([r[0] for r in cells]);ic=np.array([r[1] for r in cells])
    obs=np.array([r[2] for r in cells])
    f=np.array([p["frame"]["focal"] for p in s["poses"]])[ic]
    x0=np.r_[np.hstack([cameras,rot]).ravel(),xs.ravel()]
    rows=np.arange(len(cells)*2)
    pattern=lil_matrix((len(rows)+1+len(xs),len(x0)),dtype=np.int8)
    for k in range(3):pattern[rows,offset+3*ik[rows//2]+k]=1
    shifted=rows[ic[rows//2]>0]
    for k in range(6):pattern[shifted,6*(ic[shifted//2]-1)+k]=1
    pattern[len(rows),:3]=1
    pattern[len(rows)+1+np.arange(len(xs)),offset+3*np.arange(len(xs))+2]=1
    def unpack(x):
        values=x[:offset].reshape(-1,6)
        c=np.vstack((np.zeros((1,3)),values[:,:3]))
        r=np.vstack((np.eye(3)[None],Rotation.from_rotvec(values[:,3:]).as_matrix()))
        return c,r,x[offset:].reshape(-1,3)
    def residuals(x,weight=True):
        c,r,points=unpack(x)
        cp=np.einsum("ijk,ik->ij",r[ic],points[ik]-c[ic])
        res=(cp[:,:2]/cp[:,2,None]-obs)*f
        if weight:
            u=np.sum(res*res,axis=1)/(.90**2)
            alpha=0.15 if version>=2 else 0.
            res=res*np.sqrt(alpha+(1.-alpha)*np.log1p(u)/np.maximum(u,1.e-25))[:,None]
        return np.r_[res.ravel(),(np.linalg.norm(c[1])-1.)*1000,(points[:,2]/xs[:,2]-1.)*stiffness]
    def metrics(x):
        res=residuals(x,False)[:len(rows)].reshape(-1,2)
        return [float(np.sqrt(np.sum(res[ic==k]**2)/np.sum(ic==k))) for k in range(nb)]
    result=least_squares(residuals,x0,method="trf",jac_sparsity=pattern.tocsr(),x_scale="jac",tr_solver="lsmr",max_nfev=limit,
                   ftol=2.e-8,xtol=1.e-10,gtol=1.e-10,tr_options={"atol":1.e-9,"btol":1.e-9,"maxiter":500})
    c,r,_=unpack(result.x)
    return dict(schritte=int(result.nfev),status=int(result.status),kosten_vorher=float(np.sum(residuals(x0)**2)),
      kosten_nachher=float(2*result.cost),rms_vorher=metrics(x0),rms_nachher=metrics(result.x),
      ort=c.tolist(),drehung=r.tolist())

sys.path.insert(0,str(here))
from Sollstrecken import create
import re,csv,hashlib,sqlite3
name=sys.argv[1] if len(sys.argv)>1 else "0.9.7"
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",name)
folder=here/name
read=lambda p:json.loads(p.read_text(encoding="utf-8"))
def table(p):
    with open(p,encoding="utf-8-sig",newline="") as src:
        return list(csv.DictReader(src,delimiter=";"))
with sqlite3.connect((folder/"Ausgleich.kplan").as_uri()+"?mode=ro",uri=True) as db:
    assert db.execute("pragma integrity_check").fetchone()[0]=="ok"
    log=read(folder/"Pruefung.json")
    assert len(log)==3 and db.execute("select max(number) from revisions").fetchone()[0]==4
    book=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    assert db.execute("select count(*) from objects").fetchone()[0]==116
assert len(book["images"])==3
field=table(folder/"Feldbuch.csv")
obs={r["evidence"]:r for r in book["survey"]["observations"] if r["id"].startswith("bildmass-")}
export={r["Beleg"]:r for r in field if r["Beobachtung"].startswith("bildmass-")}
assert len(obs)==192 and obs.keys()==export.keys()
def measures(s,data):
    xyz=np.array([p["xyz"] for p in s["points"]])
    pairs=np.array([a["ends"] for a in data])-1
    norm=np.linalg.norm(xyz[pairs[:,0]]-xyz[pairs[:,1]],axis=1)*1000.
    distance=np.array([a["mm"] for a in data])
    sigma=np.array([a["sigma"] for a in data])
    used=np.array([a["purpose"]=="scale" for a in data])
    assert np.sum(used)==4 and len(data)==64
    k=float(np.linalg.lstsq((norm[used]/sigma[used]).reshape(-1,1),distance[used]/sigma[used],rcond=None)[0][0])
    errors=k*norm-distance
    v=abs(errors[~used])
    return k,errors,dict(anzahl=len(v),innerhalb_20=int(np.sum(v<=20.)),p95_mm=float(np.percentile(v,95)),median_mm=float(np.median(v)),max_mm=float(v.max()))

def verify_tracks(raw,original,edit,report):
    assert raw["poses"]==original["poses"] and raw["steps"]==original["steps"]
    assert edit["version"]==1
    assert len(raw["points"])==len(original["points"])
    assert len(report)==len(edit["changes"])>=200
    changed={(u["point"],u["camera"]):u["observation"] for u in edit["changes"]}
    assert len(changed)==len(report)
    delta={}
    for i,(before,after) in enumerate(zip(original["points"],raw["points"])):
        assert len(before["views"])==len(after["views"])
        if before==after:continue
        delta[i]=before
        norm=np.zeros((3,3))
        rhs=np.zeros(3)
        for t,(a,b) in enumerate(zip(before["views"],after["views"])):
            j=b["camera"]
            pose=raw["poses"][j]
            x,y=a["image"],b["image"]
            assert j==a["camera"] and x["feature"]==y["feature"]
            if x!=y:
                assert t>=2 and y==changed.pop((i,j))
                assert np.linalg.norm(np.array(x["pixel"])-y["pixel"])<=2.6
            direction=np.array(pose["rotation"]).T@np.array([*y["ray"],1.])
            h=np.eye(3)-np.outer(direction,direction)/direction.dot(direction)
            norm+=h
            rhs+=h@np.array(pose["center"])
        assert np.linalg.norm(np.linalg.solve(norm,rhs)-after["xyz"])<1.e-7
    assert not changed and dict(edit["original"])==delta
    for r,trace in zip(report,edit["changes"]):
        i=trace["point"]
        j=trace["camera"]
        assert int(r["Punkt"])==i+1 and int(r["Bild"])==raw["poses"][j]["frame"]["number"]
        old=next(t["image"]["pixel"] for t in delta[i]["views"] if t["camera"]==j)
        for axis,x,y in zip("UV",old,trace["observation"]["pixel"]):
            assert x==float(r[axis+"_vorher_px"]) and y==float(r[axis+"_neu_px"])
    return dict(punkte=len(delta),beobachtungen=len(report))
def check_stages(log,models,data):
    vals={}
    assert len(models)==len(log)
    for row,(name,model) in zip(log,models):
        assert row["stand"]==name and row["hinweis"] is None
        scale,errors,stats=measures(model,data)
        assert abs(row["rms_px"]-compare(model)["gesamt_rms_px"])<1.e-8
        assert abs(scale-row["auswertung"]["scale"])<1.e-10
        blocked=[j for j,v in enumerate(row["auswertung"]["rows"]) if v["status"]=="Sicht prüfen"]
        assert all(j>=4 for j in blocked)
        assert row["auswertung"]["within"]==sum(abs(errors[i])<=20.0 for i in range(4,64) if i not in blocked)
        stats["sichtwarnungen"]=blocked
        stats["ohne_warnung_im_ziel"]=row["auswertung"]["within"]
        p95=sorted(abs(errors[4:]))[56]
        assert abs(p95-row["p95_absolut_mm"])<1.e-6
        vals[name]=dict(**stats,p95_rang_mm=float(p95))
    return vals

result=[]
for i,medium in enumerate(("fotos","mp4","mov")):
    sub=folder/medium
    geometry=read(sub/"Raumtiefe.json")
    selection=read(sub/"Bildfolge.json")
    frames=selection["depth"]
    assert frames==book["images"][i]["depth"]
    s=geometry["geometrie"]
    assert frames["model"]==s
    m=read(sub/"Massbelege.json")
    a=read(sub/"Ausgleich.json")
    assert frames["adjustment"]==a
    item=log[i]
    reference=create(medium)
    assert reference==read(here/"Strecken"/(medium+".json"))
    assert [dict(v,synthetic=True) for v in reference["daten"]]==m["strecken"]==frames["measures"]
    raw_record=read(here.parent/"AUF-07"/"0.9.7"/medium/"Raumtiefe.json")
    assert frames["source"]==m["quelle"]==raw_record["quelle"]==reference["quelle"]
    raw=raw_record["geometrie"]
    models=[("Ausgangslage",raw)]
    tracks=None
    if "tracking" in frames:
        earlier=raw
        raw=read(sub/"Vor-Ausgleich.json")
        tracks=verify_tracks(raw,earlier,frames["tracking"],table(sub/"Bildspuren.csv"))
        models.append(("Bildspuren",raw))
    models.append(("Ausgleich",s))
    stages=check_stages(read(sub/"Kontrollvergleich.json"),models,m["strecken"]) if (sub/"Kontrollvergleich.json").exists() else None
    if tracks: assert len(stages)==3
    assert a["original_cameras"]==raw["poses"] and a["original_points"]==[p["xyz"] for p in raw["points"]]
    report=compare(s);start=compare(raw)
    assert start["gesamt_rms_px"]>report["gesamt_rms_px"]
    assert report["tiefenfehler_prozent_p95"]<=start["tiefenfehler_prozent_p95"]+.01
    assert a["version"] in (1,2,3)
    limit=.005 if a["version"]==2 else .01
    if a["version"]==3:
        disparity=[]
        for point in raw["points"]:
            if len(point["views"])<3:continue
            for first,last in zip(point["views"],point["views"][1:]):
                x=np.array(point["xyz"])
                u=x-np.array(raw["poses"][first["camera"]]["center"])
                v=x-np.array(raw["poses"][last["camera"]]["center"])
                disparity.append(np.linalg.norm(np.cross(u,v))/np.linalg.norm(u)/np.linalg.norm(v)*700.)
        limit=float(np.clip(start["gesamt_rms_px"]/np.median(disparity),.002,.015))
        assert abs(a["drift_limit"]-limit)<1e-10
    assert a["stabilized"]==(abs(a["unconstrained_shift"])>limit)
    ref=independent(raw,version=a["version"],stiffness=20. if a["stabilized"] else 0.)
    assert ref["status"]>0
    assert abs(ref["kosten_vorher"]-a["costs"][0])<1e-6
    assert abs(ref["kosten_nachher"]-a["costs"][-1])<.05
    assert np.max(abs(np.array(ref["rms_nachher"])-report["pro_bild_rms_px"]))<.002
    raw_scale,raw_err,raw_mm=measures(raw,m["strecken"])
    k,errors,stats=measures(s,m["strecken"])
    assert abs(raw_scale-item["vorher"]["scale"])<1e-9 and abs(k-item["nachher"]["scale"])<1e-9
    assert abs(k-item["faktor_kontrollversuch"])<1e-10
    assert abs(errors[4]-125.-item["kontrolle_plus_125"]["error"])<1e-7
    rows=table(sub/"Bildstrecken.csv")
    assert len(rows)==len(errors)
    for j,(r,v) in enumerate(zip(m["strecken"],rows)):
        saved=obs[r["evidence"]]
        output=export[r["evidence"]]
        first,last=r["ends"]
        seg=saved["segment"]["points"]
        assert seg["a"]==s["points"][first-1]["xyz"] and seg["b"]==s["points"][last-1]["xyz"] and not seg["metric"]
        assert saved["role"]==r["purpose"] and saved["measured_mm"]==r["mm"]
        assert abs(float(v["Differenz_mm"])-errors[j])<1e-6
        assert abs(float(output["Differenz_mm"].replace(",","."))-errors[j])<1e-5
        if saved.get("sight"): assert v["Stand"]==output["Status"]=="Sicht prüfen" and saved["role"]!="scale"
        assert v["Quelle"]==output["Quelle"]=="Synthetische Referenz"
    points=table(sub/"Punkte-Meter.csv")
    assert len(points)==len(s["points"])
    assert np.max(np.abs(np.array([[float(r[c+"_m"]) for c in "XYZ"] for r in points])-np.array([p["xyz"] for p in s["points"]])*k))<1e-8
    for j,r in enumerate(table(sub/"Ausgleich.csv")):
        assert abs(float(r["RMS_vorher_px"])-start["pro_bild_rms_px"][j])<1e-7
        assert abs(float(r["RMS_nachher_px"])-report["pro_bild_rms_px"][j])<1e-7
    result.append(dict(art=medium,spuren=tracks,strecken=stages,berechnung_ms=item["dauer_ms"],quelle=frames["source"],vorher=start,nachher=report,vergleich=ref,stabilisiert=a["stabilized"],
        drift=a["unconstrained_shift"],basis_m=k,vorher_mm=raw_mm,nachher_mm=stats))
    print(medium,dict(basis=k,rms=report["gesamt_rms_px"],p95=report["tiefenfehler_prozent_p95"],vorher=raw_mm,nachher=stats),flush=True)
(folder/"Gegenprobe.json").write_text(json.dumps(result,indent=2,ensure_ascii=False,allow_nan=False)+"\n",encoding="utf-8")
