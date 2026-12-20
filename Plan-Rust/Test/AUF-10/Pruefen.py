"""Tiefenkarte gegen den separat berechneten Tiefenpuffer der synthetischen Szene."""
from pathlib import Path
import math,json,sys,zlib,hashlib
from collections import Counter
import csv
source=Path(__file__).resolve().parent
root=source.parents[1]
sys.path.insert(0,str(root/"target/scan-qa"))
import numpy as np
base=root/"Test/AUF-06/Eingang"
read=lambda file:json.loads(file.read_bytes())
truth=read(base/"Sollwerte.json")["truth"]
maps=[np.frombuffer(zlib.decompress((base/(a["file"]+".z")).read_bytes()),"<u2").reshape(540,800).astype(float)/1000 for a in truth]
scale=float(np.linalg.norm(np.array(truth[1]["pos"])-truth[0]["pos"]))
def check(m,original=None):
    k=m["settings"]["pivot"];ds=m["settings"]["step"]
    pose=m["frame"]
    w,h=m["grid"]
    assert m["lens"]["fx"]==700. and m["lens"]["size"]==[800,540]
    valid=[(i,v) for i,v in enumerate(m["cells"])if isinstance(v,dict)]
    holes=Counter(c for c in m["cells"]if isinstance(c,str))
    assert len(valid)+sum(holes.values())==w*h
    assert len(valid)>0
    idx=np.array([i for i,v in valid]);z=np.array([v["z"]for i,v in valid])
    x=idx%w*ds+ds//2
    y=idx//w*ds+ds//2
    refs=np.array([int(v["views"])for i,v in valid],dtype=np.uint64)
    sources=m["sources"]
    mask=sum(1<<int(i)for i in sources)
    assert k not in sources and len(set(sources))==len(sources)
    assert all(int(v).bit_count()>=2 and int(v)&~mask==0 for v in refs)
    assert all(.84<=v["ncc"]<=1.00001 and 0<=v["offset_px"]<=.36 and v["span_px"]>=8.99 for i,v in valid)
    target=maps[k][y,x]
    assert np.min(target)>0 and np.all(z>0)
    dev=np.abs(z*scale/target-1)*100
    stable=np.ptp(np.stack([maps[k][y+j,x+i]for i in range(-2,3)for j in range(-2,3)]),axis=0)<.06
    rays=np.column_stack(((x+.5-400.)/700,(y+.5-270.)/700,np.ones(len(x))))
    # Vergleich im bekannten Kameraraum mit dem tatsächlichen Sichtkegel jeder Stützkamera.
    a=truth[k];known=(target[:,None]*rays)@np.array(a["r"])+a["pos"]
    checks=0;bad=0;verified=np.zeros(len(valid),np.int32)
    for n in sources:
        camera=truth[n]
        uvw=(known-camera["pos"])@np.array(camera["r"]).T
        u,v=(uvw[:,:2]/uvw[:,2,None]*700.+[400.,270.]).T.astype(int)
        eligible=(refs&(1<<n)>0)&stable
        ok=(u>=0)&(u<800)&(v>=0)&(v<540)&(uvw[:,2]>0.)
        ok[ok]=np.abs(maps[n][v[ok],u[ok]]-uvw[ok,2])<.060
        checks+=int(eligible.sum());bad+=int((eligible&~ok).sum())
        verified[ok&eligible]+=1
    result=dict(bild=k,raster=ds,geprueft=w*h,punkte=len(valid),luecken=dict(holes),belegt_prozent=100*len(valid)/(w*h),
            stabile_tiefen=int(stable.sum()),kante=int((~stable).sum()),tiefe_median_prozent=float(np.median(dev[stable])),
            tiefe_p95_prozent=float(np.percentile(dev[stable],95)),tiefe_p95_gesamt=float(np.percentile(dev,95)),
            ueber_5_prozent=int(np.sum(dev[stable]>5)),ueber_5_gesamt=int(np.sum(dev>5)),max_prozent=float(dev.max()),
            stuetzen=checks,abweichende_sichten=bad,weniger_als_zwei_sichtbar=int(np.sum(stable&(verified<2))),
            ncc_median=float(np.median([v["ncc"]for _,v in valid])))
    if original is not None:
        assert pose==original["poses"][k]
    return result

import sqlite3,subprocess,re,shutil,os
import cv2
cv2.setNumThreads(1)
def table(file):
    with open(file,encoding="utf-8-sig",newline="")as f:
        return list(csv.DictReader(f,delimiter=";"))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
label=sys.argv[1] if len(sys.argv)>1 else (source/"Letzte-Probe.txt").read_text(encoding="utf-8").strip()
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",label)
folder=source/label
with sqlite3.connect((folder/"Tiefen.kplan").as_uri()+"?mode=ro",uri=True)as db:
    assert db.execute("pragma integrity_check").fetchone()[0]=="ok"
    log=read(folder/"Pruefung.json")
    assert len(log)==3 and db.execute("select max(number) from revisions").fetchone()[0]==4
    book=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    assert db.execute("select count(*) from objects").fetchone()[0]==116
assert len(book["images"])==3
files={sha(base/n)for n in ["Rundgang.mp4","Rundgang.mov","Unscharf.png"]}|{m["sha"]for m in truth}
assert {h for study in book["media"]for h in study["hashes"].values()}==files
for h in files:assert sha(folder/"Tiefen.kplan.Daten"/(h+".bin"))==h
def rgb(ext,number,record):
    if ext=="fotos":
        src=base/(truth[2]["file"]+".png")
        assert sha(src)==record["file"]
        pix=cv2.imdecode(np.frombuffer(src.read_bytes(),np.uint8),1)[:,:,::-1].copy()
    else:
        src=base/("Rundgang."+ext)
        assert sha(src)==record["file"] and record["time_ms"]==200*(number-1)
        exe=os.environ.get("KIONOV_FFMPEG")or shutil.which("ffmpeg")
        assert exe
        data=subprocess.check_output([exe,"-nostdin","-hide_banner","-v","error","-protocol_whitelist","file,pipe","-i",str(src),
                    "-threads","1","-vf","fps=5:start_time=0","-pix_fmt","rgb24","-f","rawvideo","pipe:1"])
        pix=np.frombuffer(data,np.uint8).reshape((18,540,800,3))[number-1]
    assert hashlib.sha256(pix.tobytes()).hexdigest()==record["rgb_sha"]
    return pix

def audit(sub,a,b,selection,ext):
    poses=selection["depth"]["model"]["poses"]
    p=a["settings"]["pivot"];ds=a["settings"]["step"];w,h=a["grid"]
    number=poses[p]["frame"]["number"]
    assert ds==4 and p==2 and [w,h]==[200,135] and number>3
    pix=rgb(ext,number,selection["frames"][number-1])
    good=np.array([isinstance(v,dict)for v in a["cells"]])
    accepted=np.array([any(v)for v in b["check"]["proof"]])
    mask=np.array(b["interior"])
    assert np.all(~accepted|good) and np.all(~mask|accepted)
    rec=b["recipe"]
    assert rec["points"]==good.sum() and rec["total"]==w*h and rec["verified"]==accepted.sum() and rec["interior"]==mask.sum()
    assert 0<mask.sum()<accepted.sum()<good.sum()
    assert rec["source"]!=b["source"]==selection["depth"]["source"]
    png=cv2.imdecode(np.frombuffer((sub/"Tiefenkarte.png").read_bytes(),dtype=np.uint8),cv2.IMREAD_UNCHANGED)
    assert png.shape==(h,w,4) and np.all(png[:,:,3].ravel()==255*good)
    holes=table(sub/"Luecken.csv")
    assert np.array_equal(np.flatnonzero(~good),[int(l["Zelle"])-1 for l in holes])
    rows=table(sub/"Tiefenpunkte.csv")
    assert np.array_equal(np.flatnonzero(good),[int(l["Zelle"])-1 for l in rows])
    z=np.array([v["z"]if isinstance(v,dict)else -5 for v in a["cells"]])
    radius=range(1,math.ceil(4/ds)+1)
    ids=np.flatnonzero(good);x=ids%w*ds+ds//2;y=ids//w*ds+ds//2
    # Prüfung der geschlossenen Umgebung mit einem umlaufenden Dreierfenster.
    inside=accepted[ids].copy()
    for r in radius:
        grid=np.pad(z.reshape(h,w),r,mode="constant",constant_values=-10)
        values=np.stack([grid[ids//w+r+j*r,ids%w+r+i*r]for i,j in [(-1,0),(-1,1),(0,1),(1,1),(1,0),(1,-1),(0,-1),(-1,-1)]])
        near=np.abs(values/z[ids]-1)<=(.01 if r==1 else .015)
        inside&=(near|np.roll(near,1,axis=0)|np.roll(near,-1,axis=0)).all(axis=0)
    for i in [-1,0,1]:
        for j in [-1,0,1]:
            delta=pix[y+j,x+i].astype(float)-pix[y,x]
            inside&=(delta**2).sum(axis=1)<48*48
    assert np.array_equal(mask[ids],inside)
    rgb_rows=np.array([[int(row[q])for q in "RGB"]for row in rows]);assert np.array_equal(pix[y,x],rgb_rows)
    expected_rays=np.column_stack(((x+.5-400.)/700,(y+.5-270.)/700,np.ones(len(x))))
    pose=poses[p]
    xyz=(z[ids,None]*expected_rays)@np.array(pose["rotation"])+pose["center"]
    csv_xyz=np.array([[float(row[q+"_rel"])for q in "XYZ"]for row in rows])
    assert np.max(np.abs(csv_xyz-xyz))<=1e-8
    assert np.max(np.abs(np.array([float(row["Tiefe_m"])for row in rows])-z[ids]*b["meters"]))<=1e-9
    assert np.array_equal([int(row["Quelle"])for row in rows],np.full(len(ids),number))
    assert np.array_equal([row["Flaecheninneres"]=="ja"for row in rows],inside)
    for i,row in zip(ids,rows):
        views=a["cells"][i]["views"]
        assert {poses[v]["frame"]["number"]for v in a["sources"]if views&(1<<v)}==set(map(int,row["Stuetzbilder"].split()))
        assert {poses[v["pivot"]]["frame"]["number"]for v in b["check"]["proof"][i]if v}==set(map(int,row["Gegenbilder"].split()))
    for index,k in enumerate(b["check"]["others"]):
        cam=poses[k]
        other=(xyz-cam["center"])@np.array(cam["rotation"]).T
        uv=700*other[:,:2]/other[:,2,None]+[400.,270.]
        for j,i in enumerate(ids):
            proof=b["check"]["proof"][i][index]
            if not proof:continue
            u,v=proof["pixel"];sample=proof["neighbor"]
            assert k==proof["pivot"]and 2<=proof["samples"]<=9
            assert (u,v)==(sample%w*ds+ds//2+.5,sample//w*ds+ds//2+.5)
            assert abs(np.linalg.norm(uv[j]-[u,v])-proof["distance"])<1e-5 and proof["distance"]<=1.55*ds
            assert abs((proof["depth"]/other[j,2]-1)*100-proof["difference"])<1e-5 and abs(proof["difference"])<=1.
    cloud=(sub/"Flaechenpunkte.ply").read_text(encoding="ascii").splitlines()
    assert "element vertex "+str(inside.sum())in cloud[:9]
    verts=np.array([list(map(float,line.split()))for line in cloud[cloud.index("end_header")+1:]])
    assert np.max(np.abs(verts[:,:3]-xyz[inside]*b["meters"]))<1e-8
    assert np.array_equal(verts[:,3:],rgb_rows[inside])
    return good,accepted,mask
result={}
for i,ext in enumerate(["fotos","mp4","mov"]):
    sub=folder/ext
    s=read(sub/"Bildfolge.json");a=read(sub/"Tiefenkarte.json");b=read(sub/"Gegenprobe.json")
    assert s==book["images"][i]
    assert log[i]["name"]==ext and log[i]["revision"]==i+2 and log[i]["wiederholt"]
    assert log[i]["rezept"]==s["depth"]["surface"]==b["recipe"]
    assert b["meters"]==read(sub/"Massbelege.json")["pruefung"]["scale"]
    assert a["frame"]==s["depth"]["model"]["poses"][2]
    masks=audit(sub,a,b,s,ext)
    reports={}
    for title,mask in zip(["alle","gegenprobe","innen"],masks):
        data={**a,"cells":[v if k or isinstance(v,str)else "ausgefiltert" for k,v in zip(mask,a["cells"])]}
        value=check(data,s["depth"]["model"])
        reports[title]=value
        if title=="innen":
            assert value["tiefe_p95_gesamt"]<1 and value["punkte"]>300
        print(ext,title,value["punkte"],"/",value["geprueft"],"P95 %.3f %%"%value["tiefe_p95_gesamt"],"> 5 %",value["ueber_5_gesamt"])
    result[ext]=reports
assert result["mp4"]==result["mov"]
(folder/"Gegenrechnung.json").write_text(json.dumps(result,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
