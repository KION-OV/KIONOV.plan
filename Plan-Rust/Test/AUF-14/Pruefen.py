"""Geometrische Gegenprobe aus PLY, SQLite und Kontrollberichten ohne CAD-Funktionen."""
from pathlib import Path
import math, hashlib, sys, re, json, sqlite3, csv
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parents[1]/"target"/"scan-qa"))
import numpy as np
name=sys.argv[1] if len(sys.argv)>1 else (here/"Letzter-Test.txt").read_text(encoding="utf-8").strip()
assert re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*",name)
folder=here/name
raw=(folder/"Wohnung.ply").read_bytes()
sha=hashlib.sha256(raw).hexdigest()
head,b=raw.split(b"end_header\n",1)
order=[(n.split()[2].decode(),"<f8" if b"double" in n else "u1") for n in head.splitlines() if n.startswith(b"property")]
a=np.frombuffer(b,dtype=np.dtype(order))
assert len(a)==int(re.search(rb"element vertex (\d+)",head)[1])==72007
xyz=np.stack([a[s] for s in ("x","y","z")],axis=1)
read=lambda file:json.loads(file.read_text(encoding="utf-8-sig"))
def xy(p):return np.array([p["x"],p["y"]])
def close(a,b,t=1e-6): np.testing.assert_allclose(a,b,rtol=0,atol=t)
def norm(x):return np.linalg.norm(x,axis=-1)
def perp(u):return np.array([u[1],-u[0]])
def stats(v,r):
    close(np.quantile(v*1000,.95,method="inverted_cdf"),r["p95_mm"])
    close(np.max(v)*1000,r["max_mm"])
def inside(xy,pts):
    result=np.zeros(len(xy),bool)
    for a,b in zip(pts,np.roll(pts,1,axis=0)):
        if a[1]==b[1]:continue
        valid=(a[1]>xy[:,1])!=(b[1]>xy[:,1])
        result^=valid&(xy[:,0]<a[0]+(b[0]-a[0])*(xy[:,1]-a[1])/(b[1]-a[1]))
    return result
with sqlite3.connect((folder/"Bestand.kplan").as_uri()+"?mode=ro",uri=True)as db:
    assert db.execute("pragma integrity_check").fetchone()==("ok",)
    rev=list(db.execute("select number,written,removed from revisions order by number"))
    book=json.loads(db.execute("select body from project where id=1").fetchone()[0])["book"]
    obj={n:json.loads(b)["item"] for n,b in db.execute("select local_id,body from objects")}
    identities=dict(db.execute("select local_id,token from objects"))
assert len(obj)==131 and len(rev)==5 and len(book["stock"])==1
assert [r[1]for r in rev]==[116,15,1,2,2],rev
info=read(folder/"Ablauf.json")
receipt=book["stock"][0]
assert receipt["sum"]==info["rezept"]
s=receipt["snapshot"]
for v in s["items"]:
    assert obj[v["item"]["id"]]==v["item"]
    assert v["key"]==identities[v["item"]["id"]]
pack=s["basis"];recipe=s["recipe"];t=recipe["transform"]
assert pack["scan"]["hash"]==sha and pack["scan"]["info"]["points"]==len(a)
assert pack["count"]==len(a) and not pack["ignored"] and not pack["other"]
assert len(s["plates"])==4 and len(s["items"])==15 and t["angle"]==13.0
assert all(v[2]in book["volumes"]["bodies"]for v in s["plates"])
assert [v["item"]["kind"]for v in s["items"]].count("window")==2
assert [v["item"]["kind"]for v in s["items"]].count("door")==1
faces={};rows=set()
for v in pack["selected"]:
    ids=[k for i,j in v["spans"]for k in range(i,j+1)]
    assert min(ids)>=1 and max(ids)<=len(a) and not set(ids)&rows
    assert len(set(ids))==len(ids)
    faces[v["face"]]=xyz[np.array(ids)-1];rows.update(ids)
assert len(faces)==16
def witness(w):close(w["xyz"],xyz[w["row"]-1],1e-10)
rad=math.radians(t["angle"]);cs=math.cos(rad);sn=math.sin(rad)
mat=np.array([[cs,-sn],[-sn,-cs]])*t["scale"]
def project(q):return (np.array(q)[...,:2]-np.array(t["origin"]))@mat+xy(t["at"])
# Unabhängige Sollkontur des synthetischen Testkörpers.
known=[[[0,0],[6.06,.20],[6.28,4.32],[4.32,4.28],[4.32,5.08],[2.97,5.08],[2.97,4.25],[.10,4.17]],
    [[7.70,.45],[11.3,.55],[11.1,3.8],[7.54,3.69]]]
diff=[]
for k,r in enumerate(pack["rooms"]):
    assert r["closed"]and len(r["walls"])==len(known[k])
    close(r["floor"],.13,.001);close(r["height"],[2.85,2.55][k],.001)
    for v in [r["base"],r["ceiling"]]+[a["plane"]for a in r["walls"]]:
        witness(v["reference"])
        pts=faces[v["face"]];assert len(pts)==v["support"]
        center=np.mean(pts,axis=0);_,_,vt=np.linalg.svd(pts-center,full_matrices=False)
        close(abs(vt[-1]@np.array(v["normal"])),1.,1e-7)
        assert np.max(np.abs((pts-v["origin"])@np.array(v["normal"])))<=pack["tolerance"]+1e-8
    for j,w in enumerate(r["walls"]):
        diff.append(min(norm(np.array(known[k])-w["a"]))*1000)
        close(w["b"],r["walls"][(j+1)%len(r["walls"])]["a"],.00001)
        for q in w["ends"]+[w["top"]]:witness(q)
        for g in w["gaps"]:
            for q in g["evidence"]:
                if q:witness(q)
        # Beide Enden der gegehrten Achse liegen genau eine halbe Wandstärke außen.
        m=next(v["item"] for v in s["items"] if (v["room"],v["wall"],v["cut"])==(k,j,None))
        a,b=project(w["a"]),project(w["b"])
        n=perp((b-a)/norm(b-a))
        close(np.array([xy(m["a"])-a,xy(m["b"])-b])@n,m["thick"]/2,1e-7)
assert max(diff)<3
assert sum(q["label"]=="Blocked"for r in recipe["rooms"]for w in r["walls"]for q in w["cuts"])==1
def check(case):
    data=read(folder/case/"Bestandsbeleg.json")
    assert data["beleg"]==receipt
    v=data["vergleich"]
    assert v["count"]==len(rows)and v["verified_original"]and v["frame_current"]and v["original"]==sha
    with (folder/case/"Scanvergleich.csv").open("r",encoding="utf-8-sig",newline="") as f: tab=list(csv.DictReader(f,delimiter=";"))
    assert len(v["lines"])==len(tab)==15
    for l,row in zip(v["lines"],tab):
        i,j,k=l["area"],l["wall"],l["cut"]
        item=l["now"];assert item["id"]==l["item"]==int(row["Objekt"]) and l["exists"]
        r=pack["rooms"][i];w=r["walls"][j];pts=faces[w["plane"]["face"]]
        assert len(pts)==int(row["Punkte"])==l["points"]
        a,b=xy(item["a"]),xy(item["b"])
        u=(b-a)/norm(b-a);ax=(project(pts)-a)@u
        z=pts[:,2]+t["z"]-l["floor"]
        if k is None:
            span=l.get("span_m")
            if span is None:
                low,high=0,norm(b-a)
            else:
                # Gehrungen unabhängig als Schnitt der beiden Innenkanten.
                line_map={q["wall"]:q["now"] for q in v["lines"]if q["area"]==i and q["cut"] is None}
                def crossing(other):
                    c,d=xy(other["a"]),xy(other["b"])
                    n=(d-c)/norm(d-c)
                    start=c-perp(n)*other["thick"]/2
                    end=a-perp(u)*item["thick"]/2
                    return np.linalg.solve(np.column_stack((u,-n)),start-end)[0]
                low=crossing(line_map[(j-1)%len(line_map)])
                high=crossing(line_map[(j+1)%len(line_map)])
                close(span,[low,high],1.e-7)
            delta=np.column_stack(((project(pts)-a)@perp(u)+item["thick"]/2,ax-ax.clip(low,high),z-z.clip(0,item["height"])))
            stats(norm(delta),l)
            close(float(row["P95_mm"].replace(",",".")),l["p95_mm"])
        else:
            keep=(ax>0)&(ax<norm(b-a))&(z>item["sill"])&(z<item["sill"]+item["height"])
            assert int(keep.sum())==int(row["In_Oeffnung"])==l["blocking"]
            o=w["gaps"][recipe["rooms"][i]["walls"][j]["cuts"][k]["source"]]
            delta_start=(a-project(w["a"]))@u
            low=item["sill"]+l["floor"]-r["floor"]-t["z"]
            val=np.array([delta_start,delta_start+norm(b-a),low,low+item["height"]])
            close((val-[o["start"],o["end"],o["sill"],o["head"]])*1000,l["delta_mm"])
            assert [v["row"] if v else None for v in o["evidence"]]==l["edge_rows"]
    for plate in v["plates"]:
        k=plate["area"];kind=plate["top"]
        body=next(b for i,top,b in s["plates"] if k==i and kind==top)
        f=pack["rooms"][k]["ceiling"if kind else"base"]
        q=faces[f["face"]];mask=inside(project(q),np.stack([xy(p)for p in body["ring"]]))
        assert int((~mask).sum())==plate["outside"]
        stats(abs(q[mask,2]+t["z"]-body["z"]-s["elevation"]+(body["depth"]if kind else 0)),plate)
    return {r["item"]:r for r in v["lines"]}
a,b,d,replay=map(check,["Eingepasst","Breiter","Dicker","Ruecknahme"])
assert a==replay
w=info["id"];h=info["host"]
neighbors=sorted(i for i,r in d.items()if r.get("joint_changed")and i!=h)
if "span_m" in a[h]:
    assert max(r["p95_mm"]for r in a.values()if r["cut"]is None)<1.5
    assert len(neighbors)==2
    assert all(d[i]["now"]==a[i]["now"]and d[i]["span_m"]!=a[i]["span_m"]for i in neighbors)
assert a[w]["blocking"]==0 and b[w]["blocking"]>0
close(b[w]["delta_mm"][1]-a[w]["delta_mm"][1],160.)
close(d[h]["p95_mm"]-a[h]["p95_mm"],30.,.2)
out={"sha256":sha,"revisionen":rev,"messpunkte":len(xyz),"verwendet":len(rows),"flaechen":len(faces),"ecken_max_mm":max(diff),
    "passung_p95_mm":[a[h]["p95_mm"],d[h]["p95_mm"]],"punkte_im_fenster":[a[w]["blocking"],b[w]["blocking"]],"fenster_rechts_mm":[a[w]["delta_mm"][1],b[w]["delta_mm"][1]],
    "waende_max_p95_mm":max(r["p95_mm"]for r in a.values()if r["cut"]is None),"nachbarn":neighbors,
    "pruefstaende":4,"wiederhergestellt":True}
(folder/"Gegenrechnung.json").write_text(json.dumps(out,ensure_ascii=False,indent=2)+"\n",encoding="utf8")
print(folder.name,out)
