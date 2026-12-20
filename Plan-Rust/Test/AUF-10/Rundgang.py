"""Freie Neuberechnung der Raumübergänge und Abgleich mit den getrennten lokalen Quellprojekten."""
from pathlib import Path
import sys,sqlite3,csv,json,math,hashlib,re
source=Path(__file__).resolve().parent
root=source.parents[1]
sys.path.insert(0,str(root/"target/scan-qa"))
import numpy as np
import laspy
def same(x,y,tol=1.e-8):
    np.testing.assert_allclose(x,y,rtol=0,atol=tol)
def read(p):return json.loads(p.read_bytes())
def table(p):
    with open(p,"r",encoding="utf-8-sig",newline="")as f:return list(csv.DictReader(f,delimiter=";"))
label=sys.argv[1] if len(sys.argv)>1 else (source/"Letzter-Rundgang.txt").read_text().strip()
assert re.fullmatch(r"Rundgang-[a-zA-Z0-9._-]+",label)
folder=source/label
with sqlite3.connect((folder/"Rundgang.kplan").as_uri()+"?mode=ro",uri=True)as db:
    assert db.execute("pragma integrity_check").fetchone()[0]=="ok"
    doc=json.loads(db.execute("select body from project where id=1").fetchone()[0])
    assert db.execute("select max(number) from revisions").fetchone()[0]==4
    assert db.execute("select count(*) from objects").fetchone()[0]==116
def frame(folder):
    obj=read(folder/"Aufnahmebereiche.json")
    s=obj["eingabe"]["nodes"]
    q=obj["lage"];loc=q["locations"]
    xyz=[{p["code"]:np.asarray(p["at"])for p in v["ties"]}for v in s]
    role=[{p["code"]:p["role"]for p in v["ties"]}for v in s]
    def mat(i):
        return np.array(loc[i]["pose"]["rotation"])*loc[i]["scale"],np.array(loc[i]["pose"]["offset"])
    def transform(i,v):
        r,t=mat(i)
        return np.asarray(v)@r.T+t
    for i,station in enumerate(s):
        if loc[i] is None:continue
        parent=loc[i]["via"]
        if i==0:
            assert parent is None
            same(mat(i)[0],np.eye(3));same(mat(i)[1],np.zeros(3))
            continue
        keys=sorted(k for k in set(xyz[i])&set(xyz[parent]) if role[i][k]=="Anchor")
        assert len(keys)>=3
        a=np.array([xyz[i][k]for k in keys]);b=transform(parent,[xyz[parent][k]for k in keys])
        x=a-a.mean(axis=0);y=b-b.mean(axis=0)
        u,v,w=np.linalg.svd(x.T@y)
        assert v[1]>1.e-6
        m=w.T@np.diag([1,1,np.linalg.det(w.T@u.T)])@u.T
        k=((x@m.T*y).sum()/(x*x).sum()) if station["relative"] else 1.
        t=b.mean(axis=0)-m@a.mean(axis=0)*k
        same(mat(i)[0],m*k)
        same(mat(i)[1],t)
        same(loc[i]["fit_mm"],np.max(np.linalg.norm(transform(i,a)-b,axis=1))*1000.,1.e-6)
    count=good=0
    for link in q["links"]:
        i,j=link["left"],link["right"]
        shared=set(xyz[i])&set(xyz[j])
        assert link["anchors"]==sum(role[i][k]=="Anchor"for k in shared)
        assert link["controls"]==len(shared)-link["anchors"]
        if loc[i] is None or loc[j] is None:
            assert not link["deltas"] and link["warning"]
            continue
        assert {d["code"]for d in link["deltas"]}==shared
        for obs in link["deltas"]:
            key=obs["code"]
            diff=(transform(j,xyz[j][key])-transform(i,xyz[i][key]))*1000
            same(obs["delta_mm"],diff);same(obs["mm"],np.linalg.norm(diff))
            if role[i][key]=="Check":count+=1;good+=int(obs["mm"]<=20)
    assert count==q["controls"] and good==q["within"]
    for row in table(folder/"Beobachtungen.csv"):
        n=next(k for k,s0 in enumerate(s)if s0["label"]==row["Bereich"])
        target=[row["Projekt_"+v+"_m"]for v in "XYZ"]
        if loc[n] is None:assert target==["","",""]
        else:same(np.array(target,float),transform(n,xyz[n][row["Marke"]]))
    assert (folder/"Arbeitsstand.ply").exists()==obj["ohne_warnung"]
    return obj,transform
allcases={}
for k in ("Vollstaendig","Luecke","Warnung","Bild","Scan"):
    path=folder/k
    obj,transform=frame(path)
    q=obj["lage"]
    allcases[k]=obj
    print(k,"Bereiche",q["located"],"Kontrollen",q["within"],"/",q["controls"])
    if k not in ["Bild","Scan"]:continue
    rows=table(path/"Punktherkunft.csv")
    cloud=(path/"Arbeitsstand.ply").read_text(encoding="ascii").splitlines()
    pts=np.asarray([list(map(float,row.split()))for row in cloud[cloud.index("end_header")+1:]])
    assert len(pts)==len(rows)
    same(pts[:,:3],np.array([[row["Projekt_"+v+"_m"]for v in "XYZ"]for row in rows],float))
    def part(key):
        ids=np.array([j for j,r in enumerate(rows)if r["Herkunft"]==key])
        return pts[ids],np.array([int(rows[j]["Originalzeile_oder_Zelle"])-1 for j in ids])
    if k=="Scan":
        src=root/"Test/AUF-09/0.9.7-01/Originale/Erdgeschoss.laz"
        assert hashlib.sha256(src.read_bytes()).hexdigest()==obj["eingabe"]["bindings"][1]["Scan"]["hash"]
        raw=laspy.read(src).xyz
        scan,ix=part("Scan")
        assert len(set(ix))==len(raw)==31416
        same(scan[:,:3],transform(1,raw[ix]));print("LAZ",len(raw))
    else:
        d=source/"0.9.7/fotos"
        data=read(d/"Bildfolge.json")["depth"]
        assert obj["eingabe"]["bindings"][1]["Photo"]["id"]==data["source"]
        factor=read(d/"Gegenprobe.json")["meters"]
        raw=np.array([t["xyz"]for t in data["model"]["points"]])*factor
        sparse,ix=part("Bildspur")
        same(sparse[:,:3],transform(1,raw[ix]))
        data=table(d/"Tiefenpunkte.csv")
        pix={int(t["Zelle"])-1:t for t in data if t["Flaecheninneres"]=="ja"}
        dense,ix=part("Tiefenkarte")
        assert set(pix)==set(ix)and len(ix)==len(pix)
        same(dense[:,:3],transform(1,np.asarray([[pix[j][v+"_rel"]for v in "XYZ"]for j in ix],float)*factor))
        same(dense[:,3:],np.asarray([[pix[j][v]for v in "RGB"]for j in ix],float))
        print("Bildspuren",len(sparse),"Flächenpunkte",len(dense))
    for t in obj["eingabe"]["nodes"][1]["ties"]:
        same(t["at"],raw[t["point"]-1])
obj=allcases["Vollstaendig"]
assert obj["eingabe"]==doc["book"]["bridges"]
assert obj["ohne_warnung"]and obj["lage"]["within"]==6
loc=obj["lage"]["locations"]
same([q["scale"]for q in loc],[1,.36,1,1])
same([q["pose"]["offset"]for q in loc],[[0,0,0],[8.4,-5.7,1.52],[5.6,2.1,1.65],[4.1,4.2,-1.7]])
assert [s["via"]for s in loc]==[None,0,1,2]
assert allcases["Warnung"]["lage"]["locations"]==loc
assert allcases["Warnung"]["lage"]["within"]==5
assert allcases["Luecke"]["lage"]["locations"]==loc[:2]+[None,None]
assert allcases["Luecke"]["lage"]["open"]==[2,3]
assert allcases["Bild"]["ohne_warnung"]and allcases["Scan"]["ohne_warnung"]
summary={k:{"kontrollen":doc["lage"]["controls"],"innerhalb":doc["lage"]["within"],"offen":doc["lage"]["open"],"wolke":doc["ohne_warnung"]}for k,doc in allcases.items()}
(folder/"Gegenrechnung.json").write_text(json.dumps(summary,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
